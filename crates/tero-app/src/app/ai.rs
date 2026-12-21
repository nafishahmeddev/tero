//! AI: the model, questions to it from a session, and the commands its
//! answers suggest. With AI off none of this runs: there is no model, no
//! request and no clock. A command runs only from a press on Run
//! ([`Message::Run`]); nothing a model sends makes one.
use super::{App, Message as AppMessage, Screen};
use crate::assist::{
    self, Ask, Asked, Exchange, Hint, KeyRuns, Offer, Place, Preview, Run, Sent, Stage, StepState,
    Talk, Use, Work,
};
use crate::conversation::Question;
use crate::screen::{ai::ASK_FIELD, settings};
use crate::session::{self, Happened, Session, SessionId};
use iced::Task;
use iced::widget::operation::focus;
use iced::widget::text_editor::Action;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tero_ai::audit::{Outcome, Record};
use tero_ai::provider;
use tero_ai::{
    AiError, AiPolicy, Availability, CancelToken, Event, HostFacts, Provider, ProviderKind, Source,
    TaskKind, TurnId, prepare,
};
use tero_core::keychain::ApiKey;
use tero_core::safe::Lookup;
use tero_core::settings::AiSettings;
use tero_core::shell::Reports;
use tero_term::{BlockId, Prompt, PromptLine, Ran, Select};
use tero_ui::{Tone, tokens};
use uuid::Uuid;

/// How often Settings › AI and an open question look again while the
/// model isn't ready.
pub const RECHECK: Duration = Duration::from_secs(2);

/// Apple Intelligence & Siri, in macOS's System Settings.
const SYSTEM_SETTINGS: &str = "x-apple.systempreferences:com.apple.Siri-Settings.extension";

/// Open the system's settings for its own model. Offered only where that
/// model is (macOS), so `open` is always there.
async fn open_system_settings() {
    let opened = tokio::task::spawn_blocking(|| {
        std::process::Command::new("/usr/bin/open")
            .arg(SYSTEM_SETTINGS)
            .status()
    });
    let _ = opened.await;
}

#[derive(Debug, Clone)]
pub enum Message {
    /// Ask in the session in front, or stop asking (⌘I, the title bar).
    Ask,
    /// Ask in this session (`#` at its prompt).
    AskHere(SessionId),
    /// Something done to the question being typed.
    Question(SessionId, OnQuestion),
    /// Explain, or look for a fix in, the selected text.
    Selected(SessionId, TaskKind),
    /// Look for a fix for the command that failed.
    FixFailed(SessionId),
    /// Something done to an answer.
    Answer(SessionId, BlockId, OnAnswer),
    /// Run the step an answer suggests.
    Run(SessionId, BlockId),
    /// The same, once asked about it.
    RunAnyway(SessionId, BlockId),
    /// ⌘Return: what the newest thing on screen offers.
    RunKey,
    /// Start a conversation that knows nothing of the last.
    Anew(SessionId),
    /// Go on with the conversation kept from before.
    GoOn(SessionId),
    /// Don't: take the line that offers it away.
    NotNow(SessionId),
    /// Scroll to the turn above what is read (`true`), or under it.
    Turn(SessionId, bool),
    /// What request `.1` brought.
    Reply(SessionId, u64, Reply),
    /// Time moved, while something AI moves on screen.
    Frame,
    /// Look whether the model is ready.
    Check,
    /// What the look numbered `.0` found, and what it was for.
    Checked(u64, Availability, Then),
    Tested(u64, Result<Duration, AiError>),
    /// Whether this service's key is in the keychain.
    KeyFound(ApiKey, bool),
    /// A key was saved (`true`) or removed, or couldn't be.
    KeyChanged(Result<(), String>, bool),
}

/// What a look at the model was for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Then {
    Show,
    /// Keep the preview on this answer if it is ready.
    Preview(SessionId, BlockId),
}

/// Whether the chosen service's key is saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KeyState {
    /// Not looked at yet.
    #[default]
    Unknown,
    Missing,
    Saved,
}

/// What can be done to the question being typed.
#[derive(Debug, Clone)]
pub enum OnQuestion {
    Edit(Action),
    Ask,
    /// Give the prompt back.
    Back,
    /// An earlier question (`true`), or a later one.
    Recall(bool),
    /// `#` again: the sign itself, at the prompt.
    Sign,
    /// Let go of the lines selected for it.
    LetGo,
    /// List what the model sees, or close the list.
    List,
    /// Take this out of what the model sees.
    TakeOut(TurnId),
    /// Don't say which folder the shell is in.
    NoFolder,
    /// The host's page, where it is set to never send.
    EditHost,
    /// Settings › AI.
    Settings,
}

/// What can be done to an answer.
#[derive(Debug, Clone)]
pub enum OnAnswer {
    /// Stop it, or don't send it.
    Stop,
    /// Set its step aside, off the prompt.
    Dismiss,
    /// Close the conversation that begins with it to one line, or open it
    /// again.
    Fold,
    /// Send what the preview shows.
    Send,
    Retry,
    Copy(String),
    /// This of its text is selected.
    Picked(Option<String>),
    /// Put its command at the prompt, to change first.
    Edit,
    /// Don't run the command that asks.
    Cancel,
    /// Go to what its command printed.
    Show,
    Settings,
}

#[derive(Debug, Clone)]
pub enum Reply {
    Unready(Availability),
    Event(Event),
}

/// Settings' test of the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Test {
    #[default]
    Untried,
    Running,
    /// How long the first word took, or why none came.
    Ended(Result<Duration, AiError>),
}

pub struct Ai {
    /// The model, made on first use and dropped when AI is switched off.
    pub(super) model: Option<Arc<dyn Provider>>,
    /// Whether it was ready when last looked at.
    pub(super) status: Option<Availability>,
    pub(super) test: Test,
    pub(super) key: KeyState,
    /// The provider `model`, `status`, `test` and `key` are about.
    about: AiSettings,
    /// Raised when they are forgotten, so an answer about an earlier
    /// provider is ignored.
    round: u64,
    born: Instant,
    /// Seconds on the blocks' clock.
    pub(super) t: f32,
}

impl Default for Ai {
    fn default() -> Self {
        Self {
            model: None,
            status: None,
            test: Test::default(),
            key: KeyState::default(),
            about: connection(&AiSettings::default()),
            round: 0,
            born: Instant::now(),
            t: tokens::ai::STILL,
        }
    }
}

impl Ai {
    #[cfg(test)]
    pub(super) fn round(&self) -> u64 {
        self.round
    }

    /// Forget the model and all that was learnt about it.
    fn forget(&mut self) {
        self.model = None;
        self.status = None;
        self.test = Test::default();
        self.key = KeyState::default();
        self.round += 1;
    }
}

/// The part of the settings that says which model is used, and how it is
/// reached.
fn connection(ai: &AiSettings) -> AiSettings {
    AiSettings {
        enabled: false,
        preview_cloud: true,
        remember: true,
        introduced: false,
        ..ai.clone()
    }
}

/// The model the settings choose. Making it connects to nothing.
fn chosen(ai: &AiSettings) -> Arc<dyn Provider> {
    if ai.provider == ProviderKind::OnDevice {
        return provider::system();
    }
    match (ai.address(), ai.model()) {
        (Some(Ok(address)), Some(model)) => provider::http(
            ai.provider,
            address,
            model.to_owned(),
            ai.api_key()
                .map(|k| -> provider::KeySource { Box::new(move || k.load()) }),
        ),
        _ => provider::not_set_up(ai.provider),
    }
}

/// `task` put to `model`, if it is ready.
fn replies(
    model: Arc<dyn Provider>,
    task: tero_ai::Task,
) -> impl iced::futures::Stream<Item = Reply> {
    use iced::futures::{StreamExt, stream};
    stream::once(async move {
        match model.availability().await {
            Availability::Ready => tero_ai::run(model, task, CancelToken::new())
                .map(Reply::Event)
                .boxed(),
            not => stream::iter([Reply::Unready(not)]).boxed(),
        }
    })
    .flatten()
}

/// Where a suggested command runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Open(SessionId),
    /// A saved host with no session open.
    Closed(Uuid),
    /// No saved host has that name.
    Unknown,
}

/// The session a command suggested in `s` is for: `s` itself, or one on
/// the saved host it names.
pub fn target(s: &Session, host: Option<&str>, open: &[Session], safe: Lookup<'_>) -> Target {
    let Some(name) = host else {
        return Target::Open(s.id);
    };
    let same = |h: &&tero_core::Host| h.label.trim().eq_ignore_ascii_case(name.trim());
    let Some(h) = safe.hosts.iter().find(same) else {
        return Target::Unknown;
    };
    let live = |s: &&Session| s.host == Some(h.id) && s.is_live();
    match open.iter().find(live) {
        Some(on) => Target::Open(on.id),
        None => Target::Closed(h.id),
    }
}

/// The line `run` runs, of an answer in session `owner`.
fn owner_line(sessions: &[Session], owner: SessionId, run: Run) -> Option<String> {
    let s = sessions.iter().find(|s| s.id == owner)?;
    let step = s.ai.exchange(run.block)?.step()?;
    Some(step.command.line.clone())
}

/// The answers of `t` that only show what would be sent.
fn previews(t: &Talk) -> impl Iterator<Item = BlockId> + '_ {
    t.exchanges().filter(|e| e.previewing()).map(|e| e.block)
}

/// Every block `t` has in its terminal.
fn blocks_of(t: &Talk) -> impl Iterator<Item = BlockId> + '_ {
    t.exchanges()
        .flat_map(Exchange::blocks)
        .chain(t.ask.as_ref().map(|a| a.block))
        .chain(t.hint.as_ref().map(|h| h.block))
}

/// How long `model` takes to its first word.
async fn time_to_first_word(model: Arc<dyn Provider>) -> Result<Duration, AiError> {
    use iced::futures::StreamExt;
    let words = prepare("print the current folder", Source::Line, AiPolicy::Allow)
        .map_err(|_| AiError::Other)?;
    let task = tero_ai::Task::new(TaskKind::Ask, words, HostFacts::default());
    let start = Instant::now();
    let mut events = tero_ai::run(model, task, CancelToken::new());
    while let Some(event) = events.next().await {
        match event {
            Event::Started => {}
            Event::Text(_) | Event::Done(_) => return Ok(start.elapsed()),
            Event::Failed(e) => return Err(e),
        }
    }
    Err(AiError::Other)
}

impl App {
    /// Whether session `s` may use AI.
    pub(super) fn ai_use(&self, s: &Session) -> Use {
        assist::allowed(self.settings.ai.enabled, s.host, self.lookup())
    }

    /// Keep every session to what the settings and its host allow:
    /// called when either may have changed.
    pub(super) fn settle_ai(&mut self) {
        let now = connection(&self.settings.ai);
        let changed = self.ai.about != now;
        if changed || !self.settings.ai.enabled {
            self.ai.forget();
            self.ai.about = now;
        }
        if changed {
            // What was agreed to, or is shown as going to the one
            // before, says nothing of this one.
            for s in &mut self.sessions {
                s.ai.another_model();
                let shown: Vec<BlockId> = previews(&s.ai).collect();
                for b in shown {
                    s.ai.take(b);
                    s.terminal.remove_block(b);
                }
            }
        }
        let uses: Vec<Use> = self.sessions.iter().map(|s| self.ai_use(s)).collect();
        for (s, used) in self.sessions.iter_mut().zip(uses) {
            if used != Use::Allowed {
                let gone = std::mem::take(&mut s.ai);
                for b in blocks_of(&gone) {
                    s.terminal.remove_block(b);
                }
            }
        }
    }

    /// How the shell of a session on `host` is started.
    pub(super) fn reports(&self, host: Option<Uuid>) -> Reports {
        let plain = host
            .and_then(|h| self.lookup().host(h))
            .is_some_and(|h| h.plain_shell);
        if self.settings.terminal.shell_reports && !plain {
            Reports::Commands
        } else {
            Reports::Nothing
        }
    }

    /// The model, while AI is on.
    fn model(&mut self) -> Option<Arc<dyn Provider>> {
        if !self.settings.ai.enabled {
            return None;
        }
        let demo = self.shooter.is_some();
        let model = self.ai.model.get_or_insert_with(|| {
            if demo {
                crate::shot::demo_model()
            } else {
                chosen(&self.settings.ai)
            }
        });
        Some(model.clone())
    }

    fn check_model(&mut self, then: Then) -> Task<AppMessage> {
        let round = self.ai.round;
        match self.model() {
            Some(m) => Task::perform(async move { m.availability().await }, move |a| {
                AppMessage::Ai(Message::Checked(round, a, then))
            }),
            None => Task::none(),
        }
    }

    /// Look for the chosen service's key, unless that is known.
    fn look_for_key(&self) -> Task<AppMessage> {
        let key = match self.settings.ai.api_key() {
            Some(key) if self.ai.key == KeyState::Unknown && self.shooter.is_none() => key,
            _ => return Task::none(),
        };
        let look = key.clone();
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || look.load().is_some())
                    .await
                    .unwrap_or(false)
            },
            move |found| AppMessage::Ai(Message::KeyFound(key.clone(), found)),
        )
    }

    /// What a look at the model found.
    fn checked(&mut self, a: Availability, then: Then) -> Task<AppMessage> {
        self.ai.status = Some(a);
        if a == Availability::Ready {
            let all: Vec<SessionId> = self.sessions.iter().map(|s| s.id).collect();
            for id in all {
                self.introduce(id);
            }
            return Task::none();
        }
        match then {
            // Nothing can be sent: the answer says why, in its place.
            Then::Preview(id, block) => {
                if let Some(e) = self.exchange_mut(id, block).filter(|e| e.previewing()) {
                    e.stage = Stage::Failed(AiError::Unavailable);
                }
            }
            Then::Show => {}
        }
        Task::none()
    }

    pub(super) fn on_ai(&mut self, msg: Message) -> Task<AppMessage> {
        let task = self.act_on(msg);
        self.settle_sessions();
        task
    }

    /// Put what AI shows where it belongs in every session.
    fn settle_sessions(&mut self) {
        for s in &mut self.sessions {
            s.settle_ai();
        }
    }

    fn act_on(&mut self, msg: Message) -> Task<AppMessage> {
        match msg {
            Message::Ask => return self.ask(),
            Message::AskHere(id) => return self.open_ask(id, ""),
            Message::Question(id, on) => return self.on_question(id, on),
            Message::Selected(id, kind) => return self.about_selection(id, kind),
            Message::FixFailed(id) => return self.fix_failed(id),
            Message::Answer(id, block, on) => return self.on_answer(id, block, on),
            Message::Run(id, block) => return self.run_step(id, block, false),
            Message::RunAnyway(id, block) => return self.run_step(id, block, true),
            Message::RunKey => return self.run_key(),
            Message::Anew(id) => return self.begin_anew(id),
            Message::GoOn(id) => return self.go_on_kept(id),
            Message::NotNow(id) => self.take_hint(id),
            Message::Turn(id, older) => {
                if let Some(s) = self.session_mut(id) {
                    let turns = s.ai.turns();
                    s.terminal.reveal_next(&turns, older);
                }
            }
            Message::Reply(id, run, reply) => return self.on_reply(id, run, reply),
            Message::Frame => self.ai.t = self.ai.born.elapsed().as_secs_f32(),
            Message::Check => {
                return Task::batch([self.check_model(Then::Show), self.look_for_key()]);
            }
            Message::Checked(round, a, then) => {
                // Not if it was switched off, or another was chosen,
                // while it was looking.
                if self.settings.ai.enabled && round == self.ai.round {
                    return self.checked(a, then);
                }
            }
            Message::Tested(round, r) => {
                if round == self.ai.round && self.ai.test == Test::Running {
                    self.ai.test = Test::Ended(r);
                }
            }
            Message::KeyFound(key, found) => {
                if self.settings.ai.api_key() == Some(key) {
                    self.ai.key = if found {
                        KeyState::Saved
                    } else {
                        KeyState::Missing
                    };
                }
            }
            Message::KeyChanged(result, saved) => {
                // Read anew, whatever became of it.
                self.ai.forget();
                let try_it = saved && result.is_ok();
                self.on_keychain_done(result);
                let check = self.on_ai(Message::Check);
                // A key is tried at once, so a wrong one is known here.
                let test = if try_it {
                    self.on_ai_setting(settings::AiAction::Test)
                } else {
                    Task::none()
                };
                return Task::batch([check, test]);
            }
        }
        Task::none()
    }

    // ---- Asking ------------------------------------------------------

    /// ⌘I: ask in the session in front; again, and its prompt is back.
    fn ask(&mut self) -> Task<AppMessage> {
        let Some(s) = self
            .active_session()
            .filter(|s| self.screen == Screen::Sessions && s.is_live())
        else {
            return Task::none();
        };
        let (id, open, full) = (s.id, s.ai.asking(), s.terminal.full_screen());
        if open {
            self.close_ask(id);
            return Task::none();
        }
        if full {
            self.toast(
                Tone::Neutral,
                "A program has the whole screen",
                "Close it to ask about this session.",
            );
            return Task::none();
        }
        self.open_ask(id, "")
    }

    /// Take a question in session `id`, starting from `words`, in place
    /// of its prompt, or under what is typed or runs there.
    fn open_ask(&mut self, id: SessionId, words: &str) -> Task<AppMessage> {
        let Some(s) = self.sessions.iter().find(|s| s.id == id) else {
            return Task::none();
        };
        let used = self.ai_use(s);
        if used == Use::Off || !s.is_live() || s.terminal.full_screen() {
            return Task::none();
        }
        let may = used == Use::Allowed;
        let lines = s.terminal.selection_text().filter(|_| may);
        let folder = s.terminal.folder().map(str::to_owned).filter(|_| may);
        // One question is typed at a time, so the keyboard is never in
        // doubt.
        let others: Vec<SessionId> = self.sessions.iter().map(|s| s.id).collect();
        for other in others {
            self.close_ask(other);
        }
        let _ = self.on_session(id, session::Message::Find(session::Find::Close));
        // Who asks knows how.
        self.introduced();
        if self
            .session_mut(id)
            .is_some_and(|s| matches!(&s.ai.hint, Some(h) if !matches!(h.offers, Offer::Fix(_))))
        {
            self.take_hint(id);
        }
        let block = self.id();
        let Some(s) = self.session_mut(id) else {
            return Task::none();
        };
        s.ai.unask();
        if may {
            // What it would send is listed from here on.
            s.ai.talk.hear(s.terminal.ran(), None);
        }
        let at_prompt = s.terminal.prompt() == Prompt::Empty;
        if at_prompt {
            s.terminal.place_on_prompt(block);
        } else {
            s.terminal.place_at_end(block);
        }
        s.terminal.scroll_to_bottom();
        let mut ask = Ask::new(block, at_prompt, folder, lines);
        if !words.is_empty() {
            ask.fill(words);
        }
        s.ai.ask = Some(ask);
        Task::batch([focus(ASK_FIELD), self.check_model(Then::Show)])
    }

    /// `words` as they are put to the model, from where `s` stands.
    fn question(&self, s: &Session, kind: TaskKind, words: &str) -> Question {
        Question {
            folder: s.terminal.folder().map(str::to_owned),
            ..Question::new(kind, words, self.facts(s))
        }
    }

    /// Bytes the chosen model can be sent.
    fn room(&self) -> usize {
        self.settings.ai.provider.room()
    }

    /// Give session `id` its prompt back, if a question has its place.
    pub(super) fn close_ask(&mut self, id: SessionId) -> Option<Ask> {
        let s = self.session_mut(id)?;
        let ask = s.ai.ask.take()?;
        s.terminal.remove_block(ask.block);
        s.settle_ai();
        Some(ask)
    }

    /// A press in the terminal while a question is typed: it is for the
    /// text above, so the field keeps the keyboard. With nothing typed
    /// yet the prompt comes back.
    pub(super) fn keep_asking(&mut self, id: SessionId) -> Task<AppMessage> {
        let empty = self
            .session_mut(id)
            .and_then(|s| s.ai.ask.as_ref())
            .map(|a| a.text().is_empty());
        match empty {
            Some(true) => {
                self.close_ask(id);
                Task::none()
            }
            Some(false) => focus(ASK_FIELD),
            None => Task::none(),
        }
    }

    fn on_question(&mut self, id: SessionId, on: OnQuestion) -> Task<AppMessage> {
        let Some(s) = self.session_mut(id) else {
            return Task::none();
        };
        let Some(ask) = &mut s.ai.ask else {
            return Task::none();
        };
        match on {
            OnQuestion::Edit(action) => {
                ask.words.perform(action);
                return Task::none();
            }
            OnQuestion::LetGo => {
                ask.lines = None;
                s.terminal.select(Select::Clear);
            }
            OnQuestion::List => ask.listed = !ask.listed,
            OnQuestion::TakeOut(turn) => {
                s.ai.talk.take_out(turn);
                self.keep_talk(id);
                self.save();
            }
            OnQuestion::NoFolder => ask.folder = None,
            OnQuestion::Recall(up) => s.ai.recall(up),
            OnQuestion::Ask => return self.submit_question(id),
            OnQuestion::Back => {
                self.close_ask(id);
                return Task::none();
            }
            OnQuestion::Sign => {
                self.close_ask(id);
                return self.on_session(id, session::Message::Input(b"#".to_vec()));
            }
            OnQuestion::EditHost => {
                let host = s.host;
                self.close_ask(id);
                return match host {
                    Some(h) => self.update(AppMessage::EditHost(h)),
                    None => Task::none(),
                };
            }
            OnQuestion::Settings => return self.show_ai_settings(),
        }
        focus(ASK_FIELD)
    }

    /// Return in the question's field: it becomes an answer in its place.
    fn submit_question(&mut self, id: SessionId) -> Task<AppMessage> {
        if matches!(self.ai.status, Some(Availability::Unavailable(_))) {
            return Task::none();
        }
        let Some(s) = self.asking_session(id) else {
            return Task::none();
        };
        let Some(ask) = &s.ai.ask else {
            return Task::none();
        };
        let words = ask.text();
        if words.is_empty() {
            return Task::none();
        }
        let mut asks = Question {
            lines: ask.lines.clone(),
            folder: ask.folder.clone(),
            ..Question::new(TaskKind::Ask, &*words, self.facts(s))
        };
        asks.host.named = self.named(&words, s.host);
        let block = self.id();
        self.close_ask(id);
        let Some(s) = self.session_mut(id) else {
            return Task::none();
        };
        s.ai.remember(&words);
        s.terminal.place_at_prompt(block);
        self.say(id, block, Some(&words), asks)
    }

    /// Saved hosts but `own` whose labels `words` names.
    pub(super) fn named(&self, words: &str, own: Option<Uuid>) -> Vec<String> {
        let said = |label: &str| {
            let label = label.trim().to_lowercase();
            let inner = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_' | '.');
            !label.is_empty()
                && words.to_lowercase().match_indices(&label).any(|(at, _)| {
                    let words = words.to_lowercase();
                    let before = words[..at].chars().next_back();
                    let mut after = words[at + label.len()..].chars();
                    let next = after.next();
                    // "web-1." ends a sentence; "web-1.old" is another name.
                    let goes_on = next
                        .is_some_and(|c| inner(c) && (c != '.' || after.next().is_some_and(inner)));
                    !before.is_some_and(inner) && !goes_on
                })
        };
        let safe = self.lookup();
        safe.hosts
            .iter()
            .filter(|h| Some(h.id) != own && said(&h.label))
            .map(|h| h.label.clone())
            .collect()
    }

    // ---- Answers -----------------------------------------------------

    /// Put `asks` to the model, its answer going to `block`, which is
    /// placed already. `question`: the words shown for it; `None`: it
    /// goes on from the last command by itself.
    fn say(
        &mut self,
        id: SessionId,
        block: BlockId,
        question: Option<&str>,
        asks: Question,
    ) -> Task<AppMessage> {
        let room = self.room();
        let Some(Session { ai, terminal, .. }) = self.session_mut(id) else {
            return Task::none();
        };
        let free = terminal.prompt() == Prompt::Empty;
        // Who reads further up isn't taken from there by what follows a
        // command.
        let shows = question.is_some() || !terminal.is_scrolled();
        let question = question.map(|words| Asked {
            words: words.to_owned(),
            prompt: free.then(|| PromptLine::of(terminal)).flatten(),
        });
        if !ai.say(block, question, asks, terminal.ran(), room) {
            terminal.remove_block(block);
            return Task::none();
        }
        if let Some(first) = ai.begins() {
            terminal.fold(first, first, false);
        }
        if shows {
            terminal.reveal(block);
        }
        ai.forget(|b| terminal.has_block(b));
        self.submit(id, block)
    }

    fn exchange_mut(&mut self, id: SessionId, block: BlockId) -> Option<&mut Exchange> {
        self.session_mut(id)?.ai.exchange_mut(block)
    }

    /// Send a question (again), or show first what it would send.
    fn submit(&mut self, id: SessionId, block: BlockId) -> Task<AppMessage> {
        let Some(s) = self.asking_session(id) else {
            return Task::none();
        };
        let Some(e) = s.ai.exchange(block).filter(|e| e.work().is_none()) else {
            return Task::none();
        };
        let ai = &self.settings.ai;
        let task = (*e.task).clone();
        if ai.previews() && s.ai.must_show(&task) {
            let to = assist::goes_to(ai).unwrap_or_else(|| assist::source(ai));
            let source = assist::source(ai);
            if let Some(e) = self.exchange_mut(id, block) {
                e.preview(Preview::of(&task, &to));
                e.source = source;
            }
            return self.check_model(Then::Preview(id, block));
        }
        let source = assist::source(ai);
        let Some((work, replies)) = self.send(id, task) else {
            return Task::none();
        };
        if let Some(e) = self.exchange_mut(id, block) {
            e.start(work, source);
        }
        replies
    }

    /// Take an answer away. Words that were typed go back to the prompt.
    fn take_back(&mut self, id: SessionId, e: Exchange) -> Task<AppMessage> {
        let Some(s) = self.session_mut(id) else {
            return Task::none();
        };
        s.terminal.remove_block(e.block);
        let free = s.is_live() && s.terminal.prompt() == Prompt::Empty;
        match e.question {
            Some(q) if e.asks.kind == TaskKind::Ask && free => self.open_ask(id, &q.words),
            _ => Task::none(),
        }
    }

    /// Stop the model answering `block`, or don't send it at all.
    fn stop_answer(&mut self, id: SessionId, block: BlockId) -> Task<AppMessage> {
        let Some(s) = self.session_mut(id) else {
            return Task::none();
        };
        let gone = if let Some((sent, gone)) = s.ai.stop(block) {
            self.record(id, sent, Outcome::Cancelled);
            gone
        } else if s.ai.exchange(block).is_some_and(Exchange::previewing) {
            s.ai.take(block)
        } else {
            None
        };
        match gone {
            Some(e) => self.take_back(id, e),
            None => Task::none(),
        }
    }

    /// Esc while it means the newest answer: one thing at a time.
    pub(super) fn escape(&mut self, id: SessionId) -> Task<AppMessage> {
        let task = self.escape_one(id);
        self.settle_sessions();
        task
    }

    fn escape_one(&mut self, id: SessionId) -> Task<AppMessage> {
        let Some(s) = self.session_mut(id) else {
            return Task::none();
        };
        if s.ai.unask() || s.ai.wait_no_more() {
            return Task::none();
        }
        let out = s.ai.newest();
        let out = out.filter(|e| e.previewing() || e.work().is_some());
        match out.map(|e| e.block) {
            Some(block) => self.stop_answer(id, block),
            None => {
                s.ai.held = false;
                Task::none()
            }
        }
    }

    /// Start a conversation that knows nothing of the last, which stays
    /// in the scrollback, and take its first question.
    fn begin_anew(&mut self, id: SessionId) -> Task<AppMessage> {
        if self.asking_session(id).is_none() {
            return Task::none();
        }
        self.stop_all(id);
        let Some(Session {
            ai, terminal, host, ..
        }) = self.session_mut(id)
        else {
            return Task::none();
        };
        let (host, left) = (*host, ai.talk.keeps().is_some());
        ai.begin_anew(terminal.ran());
        let asking = ai.asking();
        if let Some(host) = host.filter(|_| left) {
            self.safe.forget_talk(host);
            self.save();
        }
        if asking {
            focus(ASK_FIELD)
        } else {
            self.open_ask(id, "")
        }
    }

    /// Stop everything on its way in session `id`, and take away what
    /// nothing came of.
    fn stop_all(&mut self, id: SessionId) {
        let out: Vec<BlockId> = self
            .session_mut(id)
            .map(|s| {
                let out = s.ai.exchanges();
                let out = out.filter(|e| e.previewing() || e.work().is_some());
                out.map(|e| e.block).collect()
            })
            .unwrap_or_default();
        for block in out {
            let Some(s) = self.session_mut(id) else {
                return;
            };
            let sent = match s.ai.stop(block) {
                Some((sent, gone)) => {
                    if gone.is_some() {
                        s.terminal.remove_block(block);
                    }
                    Some(sent)
                }
                None => {
                    s.ai.take(block);
                    s.terminal.remove_block(block);
                    None
                }
            };
            if let Some(sent) = sent {
                self.record(id, sent, Outcome::Cancelled);
            }
        }
    }

    /// Session `id` ended or is closed: what was on its way will not
    /// come, and what was to run in it won't.
    pub(super) fn session_gone_ai(&mut self, id: SessionId) {
        self.close_ask(id);
        self.stop_all(id);
        for s in &mut self.sessions {
            if s.ai.run.is_some_and(|r| r.on == id) {
                s.ai.run_lost();
            }
        }
    }

    /// What Tero knows of the system behind a session. Nothing is
    /// guessed: what isn't known isn't said.
    fn facts(&self, s: &Session) -> HostFacts {
        match s.host {
            Some(h) => HostFacts {
                label: s.label.clone(),
                os: self
                    .lookup()
                    .host(h)
                    .and_then(|h| h.os)
                    .map(|os| crate::screen::os_name(os).to_owned()),
                shell: None,
                named: Vec::new(),
            },
            None => HostFacts {
                label: "this computer".to_owned(),
                os: match std::env::consts::OS {
                    "macos" => Some("macOS".to_owned()),
                    "linux" => Some("Linux".to_owned()),
                    "windows" => Some("Windows".to_owned()),
                    _ => None,
                },
                shell: std::env::var("SHELL")
                    .ok()
                    .and_then(|s| s.rsplit('/').next().map(str::to_owned)),
                named: Vec::new(),
            },
        }
    }

    /// Put `task` to the model for session `id`.
    fn send(&mut self, id: SessionId, task: tero_ai::Task) -> Option<(Work, Task<AppMessage>)> {
        let model = self.model()?;
        let run = self.id();
        let sent = Sent::of(&task, model.kind());
        let (replies, handle) = Task::run(replies(model, task), move |r| {
            AppMessage::Ai(Message::Reply(id, run, r))
        })
        .abortable();
        Some((Work::new(run, sent, handle), replies))
    }

    /// A session that may use AI now.
    fn asking_session(&self, id: SessionId) -> Option<&Session> {
        self.sessions
            .iter()
            .find(|s| s.id == id)
            .filter(|s| self.ai_use(s) == Use::Allowed)
    }

    fn asking_session_mut(&mut self, id: SessionId) -> Option<&mut Session> {
        self.asking_session(id)?;
        self.session_mut(id)
    }

    /// Explain the selected lines, or look for a fix in them.
    fn about_selection(&mut self, id: SessionId, kind: TaskKind) -> Task<AppMessage> {
        let Some(s) = self.asking_session(id) else {
            return Task::none();
        };
        let Some(text) = s.terminal.selection_text() else {
            return Task::none();
        };
        let lines = tero_ui::format::count(text.trim_end().lines().count(), "line");
        let words = match kind {
            TaskKind::Fix => format!("What is wrong in {lines}, and the fix?"),
            TaskKind::Explain | TaskKind::Ask | TaskKind::Next => format!("Explain {lines}"),
        };
        let asks = Question {
            lines: Some(text),
            ..self.question(s, kind, &words)
        };
        let block = self.id();
        self.close_ask(id);
        if let Some(s) = self.session_mut(id) {
            s.terminal.place_at_prompt(block);
        }
        self.say(id, block, Some(&words), asks)
    }

    /// Look for a fix for the command that failed, in place of the line
    /// that offered it.
    fn fix_failed(&mut self, id: SessionId) -> Task<AppMessage> {
        if self.asking_session(id).is_none() {
            return Task::none();
        }
        let hint = self.session_mut(id).and_then(|s| s.ai.hint.take());
        match hint {
            Some(Hint {
                block,
                offers: Offer::Fix(ran),
            }) => self.fix(id, block, &ran),
            other => {
                if let Some(s) = self.session_mut(id) {
                    s.ai.hint = other;
                }
                Task::none()
            }
        }
    }

    /// Look for a fix for `ran`, answering in `block`.
    fn fix(&mut self, id: SessionId, block: BlockId, ran: &Ran) -> Task<AppMessage> {
        let Some(s) = self.asking_session(id) else {
            return Task::none();
        };
        let shown = "Why did this fail?";
        // More may have run since: the model is told which one is meant.
        let words = match &ran.command {
            Some(c) => format!("Why did this fail: {c}"),
            None => shown.to_owned(),
        };
        let asks = self.question(s, TaskKind::Fix, &words);
        self.close_ask(id);
        self.say(id, block, Some(shown), asks)
    }

    /// The command an answer gave has ended: what it printed goes to the
    /// model, which says what it shows and what to do next.
    fn go_on(&mut self, id: SessionId) -> Task<AppMessage> {
        let Some(s) = self.asking_session(id).filter(|s| s.is_live()) else {
            return Task::none();
        };
        if s.terminal.full_screen() {
            return Task::none();
        }
        let asks = self.question(s, TaskKind::Next, "");
        let block = self.id();
        if let Some(s) = self.session_mut(id) {
            s.terminal.place_at_prompt(block);
        }
        self.say(id, block, None, asks)
    }

    fn on_answer(&mut self, id: SessionId, block: BlockId, on: OnAnswer) -> Task<AppMessage> {
        let Some(s) = self.session_mut(id) else {
            return Task::none();
        };
        match on {
            OnAnswer::Stop => return self.stop_answer(id, block),
            OnAnswer::Dismiss => {
                s.ai.unask();
                s.ai.held = false;
            }
            OnAnswer::Fold => {
                // Its step goes under its answer first, and closes with it.
                s.ai.unask();
                s.ai.held = false;
                s.settle_ai();
                if let Some((from, to, closed)) = s.ai.fold(block, id) {
                    s.terminal.fold(from, to, closed);
                }
            }
            OnAnswer::Send => {
                let Some(e) = s.ai.exchange(block).filter(|e| e.previewing()) else {
                    return Task::none();
                };
                let task = (*e.task).clone();
                s.ai.agree(&task);
                return self.submit(id, block);
            }
            OnAnswer::Retry => {
                let room = self.room();
                if let Some(Session { ai, terminal, .. }) = self.asking_session_mut(id) {
                    ai.again(block, terminal.ran(), room);
                }
                return self.submit(id, block);
            }
            OnAnswer::Copy(text) => return self.copy(text, "It is on the clipboard."),
            OnAnswer::Picked(text) => {
                if text.is_some() {
                    s.terminal.select(Select::Clear);
                }
                s.ai.picked = text.clone().map(|t| (block, t));
                if let Some(text) = text.filter(|_| self.settings.terminal.copy_on_select) {
                    return iced::clipboard::write(text);
                }
            }
            OnAnswer::Edit => return self.edit_step(id, block),
            OnAnswer::Cancel => {
                s.ai.unask();
            }
            OnAnswer::Show => {
                let step = s.ai.exchange(block).and_then(Exchange::step);
                if let Some(place) = step.and_then(|s| s.place) {
                    self.bring(place.on);
                    if let Some(s) = self.session_mut(place.on) {
                        s.terminal.reveal(place.mark);
                    }
                }
            }
            OnAnswer::Settings => return self.show_ai_settings(),
        }
        Task::none()
    }

    /// Bring session `id` to the front.
    fn bring(&mut self, id: SessionId) {
        if let Some(tab) = self.tabs.of_session(id).map(|w| w.id) {
            self.tabs.select(tab);
            if let Some(w) = self.tabs.get_mut(tab) {
                w.focus_session(id);
            }
            self.screen = Screen::Sessions;
        }
    }

    /// Type a suggested command at its session's prompt, without Return.
    /// Only there: a broadcast doesn't carry it.
    fn edit_step(&mut self, id: SessionId, block: BlockId) -> Task<AppMessage> {
        let Some(s) = self.sessions.iter().find(|s| s.id == id) else {
            return Task::none();
        };
        let Some(step) = s.ai.exchange(block).and_then(Exchange::step) else {
            return Task::none();
        };
        let typed = assist::at_prompt(&step.command.line);
        let Target::Open(on) = self.target(s, step.command.host.as_deref()) else {
            return Task::none();
        };
        self.close_ask(on);
        self.bring(on);
        if let Some(s) = self.session_mut(on)
            && s.is_live()
            && !s.terminal.full_screen()
        {
            let _ = s.apply(session::Message::Input(typed));
        }
        Task::none()
    }

    // ---- Running -----------------------------------------------------

    /// Where a command suggested in `s` runs: there, or on the saved host
    /// it names.
    fn target(&self, s: &Session, host: Option<&str>) -> Target {
        target(s, host, &self.sessions, self.lookup())
    }

    /// Run was pressed on a command. What can't be undone is asked about
    /// first, in its place, unless that was just answered (`sure`).
    fn run_step(&mut self, id: SessionId, block: BlockId, sure: bool) -> Task<AppMessage> {
        let Some(s) = self.sessions.iter().find(|s| s.id == id) else {
            return Task::none();
        };
        let Some(it) = s.ai.exchange(block).and_then(Exchange::step) else {
            return Task::none();
        };
        let can = match it.state {
            StepState::Ready => true,
            StepState::Confirm(_) => sure,
            _ => false,
        };
        if !can || s.ai.run.is_some() {
            return Task::none();
        }
        let target = self.target(s, it.command.host.as_deref());
        let (name, host) = match target {
            Target::Open(on) => {
                let Some(t) = self.sessions.iter().find(|s| s.id == on) else {
                    return Task::none();
                };
                if assist::blocked(t).is_some() {
                    return Task::none();
                }
                (t.name(&self.sessions), t.host)
            }
            Target::Closed(host) => {
                let Some(h) = self.lookup().host(host) else {
                    return Task::none();
                };
                (h.label.clone(), Some(host))
            }
            Target::Unknown => return Task::none(),
        };
        let asks = host
            .and_then(|h| self.lookup().host(h))
            .is_some_and(tero_core::Host::asks_before_run);
        let asked = assist::question(&it.command, &name, asks).filter(|_| !sure);
        if let Some(words) = asked {
            if let Some(s) = self.session_mut(id) {
                s.ai.unask();
                s.ai.held = true;
                if let Some(it) = s.ai.exchange_mut(block).and_then(Exchange::step_mut) {
                    it.state = StepState::Confirm(words);
                }
            }
            return Task::none();
        }
        let (on, opening) = match target {
            Target::Open(on) => (on, Task::none()),
            Target::Closed(host) => {
                let opening = self.connect(host);
                match self.active_id() {
                    Some(on) => (on, opening),
                    None => return Task::none(),
                }
            }
            Target::Unknown => return Task::none(),
        };
        if let Some(s) = self.session_mut(id) {
            s.ai.run = Some(Run {
                block,
                on,
                since: None,
            });
            s.ai.set_run(StepState::Waiting);
        }
        self.advance(on);
        opening
    }

    /// ⌘Return.
    fn run_key(&mut self) -> Task<AppMessage> {
        let Some(s) = self
            .active_session()
            .filter(|_| self.screen == Screen::Sessions && self.session_cx().keyboard)
        else {
            return Task::none();
        };
        let id = s.id;
        match s.ai.key_runs() {
            Some(KeyRuns::Step(block)) => self.run_step(id, block, false),
            Some(KeyRuns::FixHint) => self.fix_failed(id),
            None => Task::none(),
        }
    }

    /// Start what waits for session `on`'s prompt, if that is free.
    fn advance(&mut self, on: SessionId) {
        let waits = |s: &&Session| s.ai.run.is_some_and(|r| r.on == on && r.since.is_none());
        let Some(owner) = self.sessions.iter().find(waits) else {
            return;
        };
        let (owner, Some(run)) = (owner.id, owner.ai.run) else {
            return;
        };
        let line = owner_line(&self.sessions, owner, run);
        let free = self
            .sessions
            .iter()
            .any(|s| s.id == on && assist::blocked(s).is_none());
        let Some(line) = line.filter(|_| free) else {
            return;
        };
        let mark = self.id();
        self.close_ask(on);
        if let Some(t) = self.session_mut(on) {
            t.terminal.place_on_prompt(mark);
            t.run_line(&line);
        }
        if let Some(s) = self.session_mut(owner) {
            // The keyboard is the program's.
            s.ai.held = false;
            s.ai.run = Some(Run {
                since: Some(Instant::now()),
                ..run
            });
            s.ai.set_run(StepState::Running);
            if let Some(it) = s.ai.exchange_mut(run.block).and_then(Exchange::step_mut) {
                it.place = Some(Place {
                    on,
                    mark,
                    end: None,
                });
            }
        }
    }

    /// Act on what session `id`'s shell did: say how a suggested command
    /// ended and what follows it, offer a fix for one that failed, run what
    /// waited.
    pub(super) fn after_shell(&mut self, id: SessionId) -> Task<AppMessage> {
        // Its commands are followed for its tab's activity too; AI hears
        // of them only where it may.
        let allowed = self
            .sessions
            .iter()
            .find(|s| s.id == id)
            .is_some_and(|s| self.ai_use(s) == Use::Allowed);
        let Some(s) = self.session_mut(id) else {
            return Task::none();
        };
        if !allowed {
            s.happened.clear();
            return Task::none();
        }
        let mut follows = Vec::new();
        for h in std::mem::take(&mut s.happened) {
            match h {
                Happened::Started => self.take_hint(id),
                Happened::Ended => follows.push(self.command_ended(id)),
                Happened::Bell
                | Happened::Notify { .. }
                | Happened::Copy(_)
                | Happened::CopyTooBig => {}
            }
        }
        self.advance(id);
        self.introduce(id);
        // What ended may be for an answer in another session.
        if follows.is_empty() {
            if let Some(s) = self.session_mut(id) {
                s.settle_ai();
            }
        } else {
            self.settle_sessions();
        }
        Task::batch(follows)
    }

    fn take_hint(&mut self, id: SessionId) {
        if let Some(s) = self.session_mut(id)
            && let Some(h) = s.ai.hint.take()
        {
            s.terminal.remove_block(h.block);
        }
    }

    fn command_ended(&mut self, id: SessionId) -> Task<AppMessage> {
        let Some(s) = self.session_mut(id) else {
            return Task::none();
        };
        let ran = s.terminal.ran().next_back().cloned();
        let label = s.label.clone();
        let owner = self
            .sessions
            .iter()
            .find(|s| s.ai.run.is_some_and(|r| r.on == id && r.since.is_some()))
            .map(|s| s.id);
        // Once something was asked here, all that runs is remembered.
        let own = (owner == Some(id))
            .then(|| ran.as_ref().map(|r| r.number))
            .flatten();
        if let Some(Session { ai, terminal, .. }) = self.asking_session_mut(id)
            && (ai.asking() || !ai.talk.is_empty())
        {
            ai.talk.hear(terminal.ran(), own);
        }
        if let Some(owner) = owner {
            // What a host set to never send printed goes to no model.
            let may = self.asking_session(id).is_some();
            let end = self.id();
            let Some(s) = self.session_mut(owner) else {
                return Task::none();
            };
            if owner == id {
                s.terminal.place_at_prompt(end);
                s.ai.set_end(end);
            } else if let Some(ran) = ran.as_ref().filter(|_| may) {
                s.ai.talk.hear_from(label, ran);
            }
            return if s.ai.ended(ran.as_ref()) && may {
                self.go_on(owner)
            } else {
                Task::none()
            };
        }
        let Some(ran) = ran.filter(|r| r.failed.is_some()) else {
            return Task::none();
        };
        self.take_hint(id);
        let block = self.id();
        if let Some(s) = self.session_mut(id) {
            s.terminal.place_at_prompt(block);
            s.ai.hint = Some(Hint {
                block,
                offers: Offer::Fix(ran),
            });
        }
        Task::none()
    }

    /// At a free prompt: offer once to go on with the last conversation on
    /// this host, or say once how to ask.
    fn introduce(&mut self, id: SessionId) {
        let offers = match self.kept(id) {
            Some(offer) => offer,
            None if self.settings.ai.introduced || self.ai.status != Some(Availability::Ready) => {
                return;
            }
            None => Offer::HowToAsk,
        };
        let Some(s) = self.asking_session(id) else {
            return;
        };
        let used = s.ai.asking() || s.ai.hint.is_some() || !s.ai.chats.is_empty();
        if assist::blocked(s).is_some() || used {
            return;
        }
        let block = self.id();
        if let Some(s) = self.session_mut(id) {
            s.terminal.place_at_prompt(block);
            s.ai.offered = true;
            s.ai.hint = Some(Hint { block, offers });
        }
        self.introduced();
    }

    /// The conversation kept for session `id`'s host, while it can be
    /// offered there.
    fn kept(&self, id: SessionId) -> Option<Offer> {
        let s = self.asking_session(id)?;
        if s.ai.offered || s.ai.goes_on() {
            return None;
        }
        let talk = self.safe.talk(s.host?, tero_core::history::now())?;
        let what = talk.thread.began()?.lines().next()?.trim().to_owned();
        Some(Offer::GoOn { what, at: talk.at })
    }

    /// Go on with it: what the model knew it knows again, and the next
    /// question can be typed. Nothing is sent before that.
    fn go_on_kept(&mut self, id: SessionId) -> Task<AppMessage> {
        self.take_hint(id);
        let Some(s) = self.asking_session(id).filter(|s| !s.ai.goes_on()) else {
            return Task::none();
        };
        let now = tero_core::history::now();
        let thread = s.host.and_then(|h| self.safe.talk(h, now));
        let thread = thread.map(|t| t.thread.clone());
        if let (Some(thread), Some(Session { ai, terminal, .. })) = (thread, self.session_mut(id)) {
            ai.talk.go_on_from(thread, terminal.ran());
        }
        self.open_ask(id, "")
    }

    /// Keep the conversation in session `id` with its host, or forget the
    /// one kept when a new one is begun.
    fn keep_talk(&mut self, id: SessionId) {
        let Some(s) = self.sessions.iter().find(|s| s.id == id) else {
            return;
        };
        // Hosts of a safe left since aren't this one's to keep.
        let Some(host) = s.host.filter(|h| self.safe.host(*h).is_some()) else {
            return;
        };
        if let Some(thread) = s.ai.talk.keeps() {
            self.safe.keep_talk(host, thread, tero_core::history::now());
        }
    }

    fn introduced(&mut self) {
        if !self.settings.ai.introduced {
            self.settings.ai.introduced = true;
            self.save_settings();
        }
    }

    /// A session connected: until how to ask was shown, look whether
    /// there is a model to ask.
    pub(super) fn session_up_ai(&mut self) -> Task<AppMessage> {
        if self.settings.ai.introduced {
            return Task::none();
        }
        self.check_model(Then::Show)
    }

    /// Copy the newest answer, while the keys mean it.
    pub(super) fn copy_answer(&mut self, id: SessionId) -> Task<AppMessage> {
        let text = self
            .session_mut(id)
            .filter(|s| s.ai.held)
            .and_then(|s| s.ai.newest())
            .and_then(|e| match &e.stage {
                Stage::Answered { text, .. } => Some(text.clone()),
                _ => None,
            });
        match text {
            Some(text) => self.copy(text, "The answer is on the clipboard."),
            None => Task::none(),
        }
    }

    fn on_reply(&mut self, id: SessionId, run: u64, reply: Reply) -> Task<AppMessage> {
        // Where a step it suggests is offered.
        let step = self.id();
        let Some(s) = self.session_mut(id) else {
            return Task::none();
        };
        match reply {
            Reply::Event(event) => {
                let Some((_, sent, ended)) = s.ai.on_event(run, event, step) else {
                    return Task::none();
                };
                if ended != Err(AiError::Unavailable) {
                    self.ai.status = Some(Availability::Ready);
                }
                let outcome = match ended {
                    Ok(()) => Outcome::Answered,
                    Err(_) => Outcome::Failed,
                };
                self.record(id, sent, outcome);
            }
            // Nothing was sent: no record.
            Reply::Unready(a) => {
                if s.ai
                    .on_event(run, Event::Failed(AiError::Unavailable), step)
                    .is_some()
                {
                    self.ai.status = Some(a);
                }
            }
        }
        Task::none()
    }

    /// Note a request in the open safe: its size and end, never its text.
    fn record(&mut self, id: SessionId, sent: Sent, outcome: Outcome) {
        let Some(host) = self.sessions.iter().find(|s| s.id == id).map(|s| s.host) else {
            return;
        };
        // Hosts of a safe left since aren't this one's to note.
        if host.is_some_and(|h| self.safe.host(h).is_none()) {
            return;
        }
        self.safe.record_ai(Record {
            at: tero_core::history::now(),
            host: host.map_or_else(|| "local".to_owned(), |h| h.to_string()),
            task: sent.kind,
            provider: sent.provider,
            bytes_sent: sent.bytes,
            masked: sent.masked,
            outcome,
        });
        self.keep_talk(id);
        self.save();
    }

    /// Settings › AI, which says why the model can't be used.
    fn show_ai_settings(&mut self) -> Task<AppMessage> {
        let open = self.on_settings(settings::Message::Open);
        let section = self.on_settings(settings::Message::Section(settings::Section::Ai));
        Task::batch([open, section])
    }

    /// What Settings › AI asked for.
    pub(super) fn on_ai_setting(&mut self, a: settings::AiAction) -> Task<AppMessage> {
        match a {
            settings::AiAction::SystemSettings => Task::future(open_system_settings()).discard(),
            settings::AiAction::Test => {
                let Some(m) = self.model() else {
                    return Task::none();
                };
                self.ai.test = Test::Running;
                let round = self.ai.round;
                Task::perform(time_to_first_word(m), move |r| {
                    AppMessage::Ai(Message::Tested(round, r))
                })
            }
            settings::AiAction::SaveKey(typed) => self.change_key(true, move |k| k.store(&typed)),
            settings::AiAction::RemoveKey => self.change_key(false, |k| k.forget()),
            settings::AiAction::ClearRecord => {
                self.safe.ai_requests.clear();
                self.save();
                Task::none()
            }
        }
    }

    /// Do `change` to the chosen service's saved key.
    fn change_key(
        &mut self,
        saves: bool,
        change: impl FnOnce(&ApiKey) -> anyhow::Result<()> + Send + 'static,
    ) -> Task<AppMessage> {
        let Some(key) = self.settings.ai.api_key() else {
            return Task::none();
        };
        self.ai.key = KeyState::Unknown;
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || change(&key))
                    .await
                    .map_err(|e| e.to_string())
                    .and_then(|r| r.map_err(|e| format!("{e:#}")))
            },
            move |r| AppMessage::Ai(Message::KeyChanged(r, saves)),
        )
    }

    /// Whether something AI moves on screen, and needs frames.
    pub(super) fn ai_moves(&self) -> bool {
        !tokens::motion::reduced()
            && self.screen == Screen::Sessions
            && self.tabs.active().is_some_and(|w| {
                w.sessions()
                    .filter_map(|id| self.sessions.iter().find(|s| s.id == id))
                    .any(|s| s.ai.working())
            })
    }

    /// Whether Settings › AI waits for the system to ready its model. The
    /// other providers become ready by what is typed there.
    pub(super) fn awaits_model(&self) -> bool {
        let shown = (self.settings_open() && self.preferences.section == settings::Section::Ai)
            || self.active_session().is_some_and(|s| s.ai.ask.is_some());
        self.settings.ai.enabled
            && self.settings.ai.provider == ProviderKind::OnDevice
            && self.ai.status != Some(Availability::Ready)
            && shown
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::futures::StreamExt;
    use tero_ai::provider::Unready;
    use tero_ai::provider::fake::{Fake, Script};

    fn ask() -> tero_ai::Task {
        let words = prepare("disk space", Source::Line, AiPolicy::Allow).expect("words");
        tero_ai::Task::new(TaskKind::Ask, words, HostFacts::default())
    }

    #[tokio::test]
    async fn a_model_that_is_not_ready_is_sent_nothing() {
        let model = Arc::new(Fake::answering("df -h\nShows it.").unavailable(Unready::Preparing));
        let got: Vec<Reply> = replies(model.clone(), ask()).collect().await;
        assert!(matches!(
            got.as_slice(),
            [Reply::Unready(Availability::Unavailable(
                Unready::Preparing
            ))]
        ));
        assert!(model.prompts.lock().expect("prompts").is_empty());
    }

    #[tokio::test]
    async fn a_test_times_the_first_word_or_says_why_there_was_none() {
        let fine = Arc::new(Fake::answering("pwd\nShows it."));
        assert!(time_to_first_word(fine).await.is_ok());
        let failing = Arc::new(Fake::new(Script::Fail {
            pieces: vec![],
            error: AiError::TooLong,
        }));
        assert_eq!(time_to_first_word(failing).await, Err(AiError::TooLong));
    }
}

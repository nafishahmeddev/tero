//! AI: the model, requests to it from a session, and what is done with
//! an answer. With AI off none of this runs: there is no model, no
//! request and no clock. An answer goes to the clipboard, or to the
//! prompt without Return; nothing here can run one.
use super::{App, Message as AppMessage, Screen};
use crate::assist::{self, About, Block, Chip, Preview, Sent, Stage, Use, Work};
use crate::screen::{ai::ASK_FIELD, settings};
use crate::session::{self, Session, SessionId};
use iced::Task;
use iced::widget::operation::focus;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tero_ai::audit::{Outcome, Record};
use tero_ai::provider;
use tero_ai::{
    AiError, AiPolicy, Availability, CancelToken, Event, HostFacts, Prepared, Provider,
    ProviderKind, Source, TaskKind, prepare,
};
use tero_core::keychain::ApiKey;
use tero_core::settings::AiSettings;
use tero_ui::tokens;

/// How often Settings › AI looks again while the model isn't ready.
pub const RECHECK: Duration = Duration::from_secs(2);

#[derive(Debug, Clone)]
pub enum Message {
    /// Open Ask on the session in front (⌘I, the title bar).
    Ask,
    /// Explain, or look for a fix in, the selected text.
    Selected(SessionId, TaskKind),
    /// Look for a fix for the command that failed.
    FixFailed(SessionId),
    DismissFailed(SessionId),
    /// Something done to a session's block.
    Block(SessionId, On),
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
    /// A key was saved or removed, or couldn't be.
    KeyChanged(Result<(), String>),
}

/// What a look at the model was for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Then {
    Show,
    /// Open Ask if it is ready.
    Ask(SessionId),
    /// Keep the preview on this session if it is ready.
    Preview(SessionId),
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

/// What can be done to a block.
#[derive(Debug, Clone)]
pub enum On {
    Words(String),
    Submit,
    /// Send these words.
    Pick(&'static str),
    Field,
    Stop,
    Retry,
    /// Send what the preview shows.
    Send,
    /// Don't: back to the words, or close.
    Cancel,
    /// Back to the words that were asked.
    Edit,
    Put,
    Copy,
    Close,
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

/// How long `model` takes to its first word.
async fn time_to_first_word(model: Arc<dyn Provider>) -> Result<Duration, AiError> {
    use iced::futures::StreamExt;
    let words = prepare("print the current folder", Source::Line, AiPolicy::Allow)
        .map_err(|_| AiError::Other)?;
    let task = tero_ai::Task::Ask {
        words,
        host: HostFacts::default(),
    };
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
                if let Some(b) = &mut s.ai {
                    b.agreed = false;
                    if b.previewing() && !b.take_back() {
                        s.ai = None;
                    }
                }
            }
        }
        let uses: Vec<Use> = self.sessions.iter().map(|s| self.ai_use(s)).collect();
        for (s, used) in self.sessions.iter_mut().zip(uses) {
            s.terminal.watch(used == Use::Allowed);
            if used != Use::Allowed {
                s.ai = None;
            }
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
        let ready = a == Availability::Ready;
        match then {
            Then::Show => Task::none(),
            Then::Ask(id) if ready => self.open_ask(id),
            Then::Ask(_) => self.show_ai_settings(),
            Then::Preview(id) => {
                let shown = self
                    .session_mut(id)
                    .and_then(|s| s.ai.as_ref())
                    .is_some_and(Block::previewing);
                if ready || !shown {
                    return Task::none();
                }
                self.close_block(id);
                self.show_ai_settings()
            }
        }
    }

    pub(super) fn on_ai(&mut self, msg: Message) -> Task<AppMessage> {
        match msg {
            Message::Ask => return self.ask(),
            Message::Selected(id, kind) => return self.about_selection(id, kind),
            Message::FixFailed(id) => return self.fix_failed(id),
            Message::DismissFailed(id) => {
                if let Some(s) = self.session_mut(id) {
                    s.terminal.dismiss_failed();
                }
            }
            Message::Block(id, on) => return self.on_block(id, on),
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
            Message::KeyChanged(result) => {
                // Read anew, whatever became of it.
                self.ai.forget();
                self.on_keychain_done(result);
                return self.on_ai(Message::Check);
            }
        }
        Task::none()
    }

    /// ⌘I: Ask on the session in front; again, and it closes.
    fn ask(&mut self) -> Task<AppMessage> {
        let Some(s) = self
            .active_session()
            .filter(|s| self.screen == Screen::Sessions && s.is_live())
            .filter(|s| self.ai_use(s) == Use::Allowed)
        else {
            return Task::none();
        };
        let id = s.id;
        if let Some(b) = s.ai.as_ref().filter(|b| b.kind() == TaskKind::Ask) {
            if b.keyboard {
                self.close_block(id);
                return Task::none();
            }
            return self.on_block(id, On::Field);
        }
        // A model known not to be ready is looked at again first; any
        // other opens at once, so the next key typed is already the
        // field's.
        match self.ai.status {
            Some(Availability::Unavailable(_)) => self.check_model(Then::Ask(id)),
            _ => {
                let look = self.check_model(Then::Show);
                Task::batch([self.open_ask(id), look])
            }
        }
    }

    fn open_ask(&mut self, id: SessionId) -> Task<AppMessage> {
        self.open_block(id, Block::ask());
        focus(ASK_FIELD)
    }

    /// Dock `block` under session `id`, in place of the find bar or the
    /// block there. One Ask field shows at a time, so the keyboard is
    /// never in doubt.
    fn open_block(&mut self, id: SessionId, block: Block) {
        let _ = self.on_session(id, session::Message::Find(session::Find::Close));
        self.close_block(id);
        if block.has_field() {
            for s in &mut self.sessions {
                if s.ai.as_ref().is_some_and(Block::has_field) {
                    s.ai = None;
                }
            }
        }
        if let Some(s) = self.session_mut(id) {
            s.ai = Some(block);
        }
    }

    /// Close session `id`'s block, stopping the model if it was working.
    pub(super) fn close_block(&mut self, id: SessionId) {
        let Some(b) = self.session_mut(id).and_then(|s| s.ai.take()) else {
            return;
        };
        if let Some(w) = b.work() {
            self.record(id, w.sent, Outcome::Cancelled);
        }
    }

    /// Session `id` ended: a request of its that was out is over.
    pub(super) fn session_ended_ai(&mut self, id: SessionId) {
        let sent = self
            .session_mut(id)
            .and_then(|s| s.ai.as_ref())
            .and_then(Block::work)
            .map(|w| w.sent);
        if let Some(sent) = sent {
            self.record(id, sent, Outcome::Cancelled);
        }
    }

    /// Esc on session `id`'s block: stop the model, don't send what is
    /// shown, or else close it.
    pub(super) fn escape_block(&mut self, id: SessionId) -> Task<AppMessage> {
        let on = match self.session_mut(id).and_then(|s| s.ai.as_ref()) {
            Some(b) if b.work().is_some() => On::Stop,
            Some(b) if b.previewing() => On::Cancel,
            _ => On::Close,
        };
        self.on_block(id, on)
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

    fn about_selection(&mut self, id: SessionId, kind: TaskKind) -> Task<AppMessage> {
        let Some(s) = self.asking_session(id) else {
            return Task::none();
        };
        let Some(text) = s.terminal.selection_text() else {
            return Task::none();
        };
        let source = match kind {
            TaskKind::Fix => Source::Output,
            _ => Source::Selection,
        };
        let Ok(text_sent) = prepare(&text, source, AiPolicy::Allow) else {
            return Task::none();
        };
        let host = self.facts(s);
        let lines = text.trim_end().lines().count();
        let chip = Chip::Selected(format!(
            "{} of output",
            tero_ui::format::count(lines, "line")
        ));
        let cut = text_sent.cut_note(source);
        let task = match kind {
            TaskKind::Fix => tero_ai::Task::Fix {
                command: None,
                output: text_sent,
                exit: None,
                host,
            },
            _ => tero_ai::Task::Explain {
                text: text_sent,
                host,
            },
        };
        self.open_about(id, chip, cut, task)
    }

    fn fix_failed(&mut self, id: SessionId) -> Task<AppMessage> {
        let Some(s) = self.asking_session(id) else {
            return Task::none();
        };
        let Some(f) = s.terminal.failed() else {
            return Task::none();
        };
        let raw = String::from_utf8_lossy(&f.output);
        let Ok(output) = prepare(&raw, Source::Output, AiPolicy::Allow) else {
            return Task::none();
        };
        let command: Option<Prepared> = f
            .command
            .as_deref()
            .and_then(|c| prepare(c, Source::Line, AiPolicy::Allow).ok());
        let chip = match &f.command {
            Some(c) => Chip::Command(c.lines().next().unwrap_or_default().to_owned()),
            None => Chip::Selected(format!("Exit {}", f.exit)),
        };
        let cut = output.cut_note(Source::Output);
        let task = tero_ai::Task::Fix {
            command,
            output,
            exit: Some(f.exit),
            host: self.facts(s),
        };
        self.open_about(id, chip, cut, task)
    }

    fn open_about(
        &mut self,
        id: SessionId,
        chip: Chip,
        cut: Option<String>,
        task: tero_ai::Task,
    ) -> Task<AppMessage> {
        self.open_block(id, Block::about(chip, cut, task));
        self.submit(id)
    }

    fn on_block(&mut self, id: SessionId, on: On) -> Task<AppMessage> {
        let Some(b) = self.session_mut(id).and_then(|s| s.ai.as_mut()) else {
            return Task::none();
        };
        match on {
            On::Words(w) => {
                if let About::Ask { words } = &mut b.about {
                    *words = w;
                }
            }
            On::Pick(w) => {
                if let About::Ask { words } = &mut b.about {
                    *words = w.to_owned();
                }
                return self.submit(id);
            }
            On::Submit | On::Retry => return self.submit(id),
            On::Send => {
                if b.previewing() {
                    b.agreed = true;
                    return self.submit(id);
                }
            }
            On::Cancel => {
                if b.take_back() {
                    b.keyboard = true;
                    return focus(ASK_FIELD);
                }
                self.close_block(id);
            }
            On::Field => {
                b.keyboard = true;
                if b.has_field() {
                    return focus(ASK_FIELD);
                }
            }
            On::Stop => {
                let sent = b.work().map(|w| w.sent);
                let stays = b.stop();
                let field = b.has_field();
                if let Some(sent) = sent {
                    self.record(id, sent, Outcome::Cancelled);
                }
                if !stays {
                    if let Some(s) = self.session_mut(id) {
                        s.ai = None;
                    }
                } else if field {
                    return focus(ASK_FIELD);
                }
            }
            On::Edit => {
                b.stage = Stage::Typing;
                b.keyboard = true;
                return focus(ASK_FIELD);
            }
            On::Copy => {
                if let Some(text) = b.copied().map(str::to_owned) {
                    return self.copy(text, "The answer is on the clipboard.");
                }
            }
            On::Put => self.put_at_prompt(id),
            On::Close => self.close_block(id),
        }
        Task::none()
    }

    /// Send a block's request (again), or show first what it would send.
    fn submit(&mut self, id: SessionId) -> Task<AppMessage> {
        let Some(s) = self.asking_session(id) else {
            return Task::none();
        };
        let Some(b) = s.ai.as_ref().filter(|b| b.work().is_none()) else {
            return Task::none();
        };
        let task = match &b.about {
            About::Ask { words } => match prepare(words, Source::Line, AiPolicy::Allow) {
                Ok(words) => tero_ai::Task::Ask {
                    words,
                    host: self.facts(s),
                },
                Err(_) => return Task::none(),
            },
            About::Output { task, .. } => (**task).clone(),
        };
        let ai = &self.settings.ai;
        if ai.previews() && !b.agreed {
            let to = assist::goes_to(ai).unwrap_or_else(|| assist::source(ai));
            let sends = Preview::of(&task, &to);
            if let Some(b) = self.session_mut(id).and_then(|s| s.ai.as_mut()) {
                b.preview(sends);
            }
            return self.check_model(Then::Preview(id));
        }
        let source = assist::source(ai);
        let Some((work, replies)) = self.send(id, task) else {
            return Task::none();
        };
        if let Some(b) = self.session_mut(id).and_then(|s| s.ai.as_mut()) {
            b.source = source;
            b.start(work);
        }
        replies
    }

    /// Type the suggested command at its session's prompt, without
    /// Return, and give the terminal the keyboard. Only this session's:
    /// a broadcast doesn't carry it.
    fn put_at_prompt(&mut self, id: SessionId) {
        let Some(s) = self.session_mut(id) else {
            return;
        };
        if assist::prompt_open(s).is_err() {
            return;
        }
        if let Some(c) = s.ai.as_ref().and_then(Block::command) {
            let typed = assist::at_prompt(&c.line);
            s.ai = None;
            let _ = s.apply(session::Message::Input(typed));
        }
    }

    /// Return, where nothing else took it: the preview shown is sent, or
    /// the answer shown goes to the prompt.
    pub(super) fn return_on_block(&mut self) -> Task<AppMessage> {
        let Some(id) = self.block_with_keyboard() else {
            return Task::none();
        };
        let now = Instant::now();
        let Some(b) = self.session_mut(id).and_then(|s| s.ai.as_ref()) else {
            return Task::none();
        };
        if b.return_sends(now) {
            return self.on_block(id, On::Send);
        }
        if b.on_return(now).is_some() {
            self.put_at_prompt(id);
        }
        Task::none()
    }

    /// The session in front, if its block has the keyboard.
    pub(super) fn block_with_keyboard(&self) -> Option<SessionId> {
        let s = self.active_session()?;
        (self.screen == Screen::Sessions
            && self.session_cx().keyboard
            && s.ai.as_ref().is_some_and(|b| b.keyboard))
        .then_some(s.id)
    }

    /// Copy the answer of the block with the keyboard.
    pub(super) fn copy_from_block(&mut self) -> Task<AppMessage> {
        match self.block_with_keyboard() {
            Some(id) => self.on_block(id, On::Copy),
            None => Task::none(),
        }
    }

    fn on_reply(&mut self, id: SessionId, run: u64, reply: Reply) -> Task<AppMessage> {
        let event = match reply {
            Reply::Event(e) => e,
            Reply::Unready(a) => {
                let current = self
                    .session_mut(id)
                    .and_then(|s| s.ai.as_ref())
                    .and_then(Block::work)
                    .is_some_and(|w| w.run == run);
                if !current {
                    return Task::none();
                }
                // Nothing was sent: no record.
                if let Some(s) = self.session_mut(id) {
                    s.ai = None;
                }
                self.ai.status = Some(a);
                return self.show_ai_settings();
            }
        };
        let Some(b) = self.session_mut(id).and_then(|s| s.ai.as_mut()) else {
            return Task::none();
        };
        let sent = b.work().map(|w| w.sent);
        let ended = b.on_event(run, event);
        let field = b.has_field() && b.keyboard;
        let (Some(ended), Some(sent)) = (ended, sent) else {
            return Task::none();
        };
        self.ai.status = Some(Availability::Ready);
        self.record(
            id,
            sent,
            match ended {
                Ok(()) => Outcome::Answered,
                Err(_) => Outcome::Failed,
            },
        );
        if field {
            focus(ASK_FIELD)
        } else {
            Task::none()
        }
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
            settings::AiAction::SaveKey(typed) => self.change_key(move |k| k.store(&typed)),
            settings::AiAction::RemoveKey => self.change_key(|k| k.forget()),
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
            |r| AppMessage::Ai(Message::KeyChanged(r)),
        )
    }

    /// Whether something AI moves on screen, and needs frames.
    pub(super) fn ai_moves(&self) -> bool {
        !tokens::motion::reduced()
            && self.screen == Screen::Sessions
            && self.tabs.active().is_some_and(|w| {
                w.sessions()
                    .filter_map(|id| self.sessions.iter().find(|s| s.id == id))
                    .any(|s| s.ai.as_ref().is_some_and(|b| b.work().is_some()))
            })
    }

    /// Whether Settings › AI waits for the system to ready its model. The
    /// other providers become ready by what is typed there.
    pub(super) fn awaits_model(&self) -> bool {
        self.settings.ai.enabled
            && self.settings.ai.provider == ProviderKind::OnDevice
            && self.settings_open()
            && self.preferences.section == settings::Section::Ai
            && self.ai.status != Some(Availability::Ready)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::futures::StreamExt;
    use tero_ai::provider::Unready;
    use tero_ai::provider::fake::{Fake, Script};

    fn ask() -> tero_ai::Task {
        tero_ai::Task::Ask {
            words: prepare("disk space", Source::Line, AiPolicy::Allow).expect("words"),
            host: HostFacts::default(),
        }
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

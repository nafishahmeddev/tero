//! AI in one session: the question being typed at its prompt, the
//! answers between its lines, the commands they suggest and how those
//! ended. State only: `app/ai.rs` runs the model and the commands, and
//! `screen/ai.rs` draws it; `conversation.rs` is what the model knows. Rules:
//! docs/design/ai-thread.md.
use crate::conversation::{Conversation, Kinds, Question};
use crate::session::{Session, SessionId};
use iced::task::Handle;
use iced::widget::text_editor::{Action, Content};
use std::time::{Duration, Instant};
use tero_ai::provider::address::Address;
use tero_ai::{
    AiError, AiPolicy, Answer, Command, Event, ProviderKind, Task, TaskKind, Turn, TurnId, danger,
};
use tero_core::safe::Lookup;
use tero_core::settings::AiSettings;
use tero_term::{BlockId, Prompt, PromptLine, Rail, Ran, Terminal};
use tero_ui::format::count;
use uuid::Uuid;

/// How long what is sent shows before Return sends it, so the Return
/// that asked never also sends.
pub const READ_FIRST: Duration = Duration::from_millis(500);

/// Whether a session may use AI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    /// AI is switched off: none of it shows.
    Off,
    /// Its host is set to never send: asking says so.
    Never,
    Allowed,
}

/// Whether a session on `host` (`None`: this computer) may use AI. A
/// host that can't be found any more is never sent.
pub fn allowed(enabled: bool, host: Option<Uuid>, safe: Lookup<'_>) -> Use {
    if !enabled {
        return Use::Off;
    }
    let policy = match host {
        None => AiPolicy::Allow,
        Some(h) => safe.host(h).map_or(AiPolicy::NeverSend, |h| h.ai),
    };
    match policy {
        AiPolicy::Allow => Use::Allowed,
        AiPolicy::NeverSend => Use::Never,
    }
}

/// The name of the model's provider, as an answer says where it came
/// from.
pub fn source(ai: &AiSettings) -> String {
    match ai.provider {
        ProviderKind::OnDevice => "On this Mac".to_owned(),
        ProviderKind::LocalServer => "Local server".to_owned(),
        ProviderKind::Anthropic => "Anthropic".to_owned(),
        ProviderKind::CloudCompatible => host(ai).unwrap_or_else(|| "OpenAI-compatible".to_owned()),
    }
}

/// Where requests go, for a provider that isn't on this computer and
/// has an address: "Anthropic", "localhost:11434".
pub fn goes_to(ai: &AiSettings) -> Option<String> {
    match ai.provider {
        ProviderKind::OnDevice => None,
        ProviderKind::Anthropic => Some("Anthropic".to_owned()),
        ProviderKind::LocalServer | ProviderKind::CloudCompatible => host(ai),
    }
}

fn host(ai: &AiSettings) -> Option<String> {
    let at: Address = ai.address()?.ok()?;
    Some(at.authority().to_owned())
}

// ---- The question being typed --------------------------------------------

/// The question being typed.
pub struct Ask {
    pub block: BlockId,
    pub words: Content,
    /// It stands where the prompt was, which is not drawn meanwhile.
    pub at_prompt: bool,
    /// The folder that goes with it.
    pub folder: Option<String>,
    /// The lines selected for it.
    pub lines: Option<String>,
    /// Those as they are said: "3 lines selected".
    pub picked: String,
    /// What the model sees is listed one by one.
    pub listed: bool,
    /// Which of the questions asked before is shown, and what was typed
    /// before it was.
    recalled: Option<(usize, String)>,
}

impl Ask {
    pub fn new(
        block: BlockId,
        at_prompt: bool,
        folder: Option<String>,
        lines: Option<String>,
    ) -> Self {
        let n = lines.as_ref().map_or(0, |l| l.trim_end().lines().count());
        Self {
            block,
            words: Content::new(),
            at_prompt,
            folder,
            lines,
            picked: format!("{} selected", count(n, "line")),
            listed: false,
            recalled: None,
        }
    }

    pub fn text(&self) -> String {
        self.words.text().trim().to_owned()
    }

    /// Put `words` in the field, the cursor after them.
    pub fn fill(&mut self, words: &str) {
        self.words = Content::with_text(words);
        self.words
            .perform(Action::Move(iced::widget::text_editor::Motion::DocumentEnd));
    }

    /// An earlier question (`up`) of those `asked`, or a later one; after
    /// the last comes what was typed.
    fn recall(&mut self, asked: &[String], up: bool) {
        let at = self.recalled.as_ref().map_or(asked.len(), |(i, _)| *i);
        let to = if up {
            at.checked_sub(1)
        } else {
            (at < asked.len()).then_some(at + 1)
        };
        let Some(to) = to else { return };
        let typed = match self.recalled.take() {
            Some((_, typed)) => typed,
            None => self.text(),
        };
        match asked.get(to) {
            Some(q) => {
                self.fill(q);
                self.recalled = Some((to, typed));
            }
            None => self.fill(&typed),
        }
    }
}

fn lower_first(s: &str) -> String {
    let mut chars = s.chars();
    chars
        .next()
        .map(|c| c.to_lowercase().chain(chars).collect())
        .unwrap_or_default()
}

// ---- What is sent --------------------------------------------------------

/// What a request sends, shown before it goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    /// "Sends this to Anthropic".
    pub to: String,
    /// The exact text, with its secrets masked.
    pub text: String,
    /// "5 lines · 1 secret masked".
    pub counts: String,
}

impl Preview {
    pub fn of(task: &Task, to: &str) -> Self {
        let text = tero_ai::prompt::shown(task);
        let masked = match task.masked() {
            0 => "no secrets found".to_owned(),
            n => format!("{} masked", count(n, "secret")),
        };
        Self {
            to: format!("Sends this to {to}"),
            counts: format!("{} · {masked}", count(text.lines().count(), "line")),
            text,
        }
    }
}

/// A request out to the model. Dropping it stops the model.
#[derive(Debug)]
pub struct Work {
    /// Which request this is: a late piece of an earlier one is ignored.
    pub run: u64,
    pub sent: Sent,
    _handle: Handle,
}

impl Work {
    pub fn new(run: u64, sent: Sent, handle: Handle) -> Self {
        Self {
            run,
            sent,
            _handle: handle.abort_on_drop(),
        }
    }
}

/// What a request sent, for the safe's record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sent {
    pub kind: TaskKind,
    pub provider: ProviderKind,
    pub bytes: usize,
    pub masked: usize,
}

impl Sent {
    pub fn of(task: &Task, provider: ProviderKind) -> Self {
        Self {
            kind: task.kind,
            provider,
            bytes: task.len(),
            masked: task.masked(),
        }
    }
}

// ---- Questions and answers -----------------------------------------------

/// A question as the line it was asked on.
#[derive(Debug)]
pub struct Asked {
    pub words: String,
    /// The shell's prompt as it stood there.
    pub prompt: Option<PromptLine>,
}

/// What was put to the model at once, and what came of it: an answer to
/// a question, or the step after a command's output.
#[derive(Debug)]
pub struct Exchange {
    pub block: BlockId,
    /// `None`: it goes on by itself from the command before it.
    pub question: Option<Asked>,
    /// The question as it is put to the model, to ask it again.
    pub asks: Question,
    /// Its place in the conversation, when it is a turn there.
    asked: Option<TurnId>,
    pub task: Box<Task>,
    /// Who answers: the provider its last request went to.
    pub source: String,
    pub stage: Stage,
}

#[derive(Debug)]
pub enum Stage {
    /// Shown what would be sent, and not sent yet.
    Preview {
        sends: Preview,
        since: Instant,
    },
    /// The model is working; `text` is the answer so far.
    Working {
        /// It has been sent.
        started: bool,
        text: String,
        last: Instant,
        work: Work,
    },
    Answered {
        text: String,
        step: Option<Step>,
    },
    Failed(AiError),
}

/// The command an answer suggests, and where it stands.
#[derive(Debug)]
pub struct Step {
    pub command: Command,
    pub state: StepState,
    /// Where it is offered.
    pub block: BlockId,
    /// It waits on the prompt line; else it stands under its answer.
    pub waits: bool,
    /// Where it ran.
    pub place: Option<Place>,
}

/// A command's own lines in a terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub on: SessionId,
    /// Stands at the line it was run on.
    pub mark: BlockId,
    /// Stands after its output, once it ended.
    pub end: Option<BlockId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepState {
    Ready,
    /// Run was pressed, and this is asked first.
    Confirm(String),
    /// For its session's prompt.
    Waiting,
    Running,
    Ended {
        how: String,
        /// `None`: stopped by hand, or its shell doesn't say.
        well: Option<bool>,
    },
}

impl Exchange {
    pub fn preview(&mut self, sends: Preview) {
        self.stage = Stage::Preview {
            sends,
            since: Instant::now(),
        };
    }

    pub fn previewing(&self) -> bool {
        matches!(self.stage, Stage::Preview { .. })
    }

    pub fn start(&mut self, work: Work, source: String) {
        self.source = source;
        self.stage = Stage::Working {
            started: false,
            text: String::new(),
            last: Instant::now(),
            work,
        };
    }

    /// What happened last, but for the question, was a command.
    pub fn reads_a_command(&self) -> bool {
        let back = usize::from(self.question.is_some());
        let before = self.task.thread.turns().nth_back(back);
        matches!(before, Some(Turn::Ran(_)))
    }

    /// The request out now, if one is.
    pub fn work(&self) -> Option<&Work> {
        match &self.stage {
            Stage::Working { work, .. } => Some(work),
            _ => None,
        }
    }

    pub fn step(&self) -> Option<&Step> {
        match &self.stage {
            Stage::Answered { step, .. } => step.as_ref(),
            _ => None,
        }
    }

    pub fn step_mut(&mut self) -> Option<&mut Step> {
        match &mut self.stage {
            Stage::Answered { step, .. } => step.as_mut(),
            _ => None,
        }
    }

    /// Takes what request `run` brought; a step it suggests is offered in
    /// `block`. Returns how it ended, when it has.
    fn on_event(&mut self, run: u64, event: Event, block: BlockId) -> Option<Result<(), AiError>> {
        let Stage::Working {
            started,
            text,
            last,
            work,
        } = &mut self.stage
        else {
            return None;
        };
        if work.run != run {
            return None;
        }
        match event {
            Event::Started => {
                *started = true;
                None
            }
            Event::Text(t) => {
                *text = t;
                *last = Instant::now();
                None
            }
            Event::Done(Answer { text, command }) => {
                let step = command.map(|command| Step {
                    command,
                    state: StepState::Ready,
                    block,
                    waits: false,
                    place: None,
                });
                self.stage = Stage::Answered { text, step };
                Some(Ok(()))
            }
            Event::Failed(e) => {
                self.stage = Stage::Failed(e);
                Some(Err(e))
            }
        }
    }

    /// Stops the model, keeping what came; `false`: nothing had.
    fn stop(&mut self) -> bool {
        let Stage::Working { text, .. } = &mut self.stage else {
            return true;
        };
        let text = std::mem::take(text);
        if text.trim().is_empty() {
            return false;
        }
        self.stage = Stage::Answered { text, step: None };
        true
    }

    /// Every block it has in its terminal.
    pub fn blocks(&self) -> impl Iterator<Item = BlockId> {
        let step = self.step();
        let place = step.and_then(|s| s.place);
        [
            Some(self.block),
            step.map(|s| s.block),
            place.map(|p| p.mark),
            place.and_then(|p| p.end),
        ]
        .into_iter()
        .flatten()
    }
}

/// What is asked before `command` runs on `host`, if anything is.
pub fn question(command: &Command, host: &str, host_asks: bool) -> Option<String> {
    if command.danger.level == danger::Level::Danger {
        let does = command
            .danger
            .reason
            .map_or_else(|| "can't be undone".to_owned(), lower_first);
        return Some(format!("Run on {host}? This {does}."));
    }
    host_asks.then(|| format!("Run on {host}? It asks before every command."))
}

/// One conversation as it stands in the terminal: what a line down its
/// edge joins.
#[derive(Debug, Default)]
pub struct Chat {
    /// Oldest first.
    pub said: Vec<Exchange>,
    /// Closed to its first line.
    pub folded: bool,
    /// Another was started: nothing is added to it.
    over: bool,
}

/// Where a conversation's line ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    At(BlockId),
    /// Its command prints still.
    Open,
}

impl Chat {
    fn end(&self, here: SessionId) -> Option<End> {
        let last = self.said.last()?;
        let Some(step) = last.step() else {
            return Some(End::At(last.block));
        };
        Some(match step.place.filter(|p| p.on == here) {
            Some(Place { end: Some(end), .. }) => End::At(end),
            Some(Place { end: None, .. }) => End::Open,
            None => End::At(step.block),
        })
    }

    /// What came of it, for its one line while it is folded.
    pub fn came_to(&self) -> String {
        let steps: Vec<&Step> = self.said.iter().filter_map(Exchange::step).collect();
        let mut ran = steps.iter().filter_map(|s| match &s.state {
            StepState::Ended { how, .. } => Some(how),
            _ => None,
        });
        let (n, last) = (ran.clone().count(), ran.next_back());
        match (n, last, self.said.last().map(|e| &e.stage)) {
            (_, _, Some(Stage::Failed(e))) => e.short().to_owned(),
            (_, _, Some(Stage::Preview { .. })) => "Not sent".to_owned(),
            (_, _, Some(Stage::Working { .. })) => "Answering".to_owned(),
            (0, _, _) if steps.is_empty() => "Answered".to_owned(),
            (0, _, _) => "Its command was not run".to_owned(),
            // What the last one printed was answered.
            (n, _, Some(Stage::Answered { step: None, .. })) => count(n, "command"),
            (n, Some(how), _) => format!("{}, the last {}", count(n, "command"), lower_first(how)),
            (n, None, _) => count(n, "command"),
        }
    }
}

// ---- Commands that run ---------------------------------------------------

/// A step on its way: waiting for its session's prompt, or running.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Run {
    /// The answer that suggests it.
    pub block: BlockId,
    /// The session it runs in.
    pub on: SessionId,
    pub since: Option<Instant>,
}

/// How a command that ran came out, in words.
fn outcome(ran: Option<&Ran>, took: Duration) -> StepState {
    let ended = |how: String, well| StepState::Ended { how, well };
    let Some(r) = ran else {
        return ended("Ran".to_owned(), None);
    };
    match (r.exit, &r.failed) {
        (Some(0), _) => ended(
            format!("Done in {}", tero_ui::format::seconds(took)),
            Some(true),
        ),
        // Ctrl+C, Ctrl+Z: the person's own doing.
        (Some(130), _) => ended("Stopped".to_owned(), None),
        (Some(148), _) => ended("Paused".to_owned(), None),
        (_, Some(said)) => ended(said.clone(), Some(false)),
        (Some(e), None) => ended(format!("Exit {e}"), Some(false)),
        (None, None) => ended("Ran".to_owned(), None),
    }
}

/// Whether the person stopped it (Ctrl+C, Ctrl+Z).
fn by_hand(ran: &Ran) -> bool {
    matches!(ran.exit, Some(130 | 148))
}

/// Why a command can't run in `s` now.
pub fn blocked(s: &Session) -> Option<&'static str> {
    if !s.is_live() {
        return Some("This session has ended");
    }
    if s.terminal.full_screen() {
        return Some("Close the program that is open first");
    }
    match s.terminal.prompt() {
        Prompt::Empty => None,
        Prompt::Typed => Some("Something is typed at the prompt"),
        Prompt::Busy => Some("A program is running in this session"),
    }
}

/// The bytes that type `line` at a prompt: its own characters and never
/// Return, or any other control key.
pub fn at_prompt(line: &str) -> Vec<u8> {
    line.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .into_bytes()
}

// ---- A session's conversations -------------------------------------------

/// The line under something in the terminal that offers AI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hint {
    pub block: BlockId,
    pub offers: Offer,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Offer {
    /// A fix for the command above it, which failed.
    Fix(Ran),
    /// It says how to ask, the first time.
    HowToAsk,
    /// To go on with the last conversation on this host, which began with
    /// `what` and last went on at `at`.
    GoOn { what: String, at: u64 },
}

/// What the run key does now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyRuns {
    /// The step the answer in this block suggests.
    Step(BlockId),
    /// Look for a fix for the command that failed.
    FixHint,
}

/// All of AI in one session.
#[derive(Default)]
pub struct Talk {
    pub ask: Option<Ask>,
    /// The conversations in its terminal, oldest first. The last one goes
    /// on, unless it is over.
    pub chats: Vec<Chat>,
    pub hint: Option<Hint>,
    pub run: Option<Run>,
    /// Esc and Return mean the newest answer: nothing was typed at the
    /// prompt since it came.
    pub held: bool,
    /// Questions asked, for Up.
    asked: Vec<String>,
    /// What of an answer's text is selected.
    pub picked: Option<(BlockId, String)>,
    /// What was shown before it went, and agreed to.
    agreed: Kinds,
    /// What AI knows of the session.
    pub talk: Conversation,
    /// The last conversation on its host was offered, or is no more.
    pub offered: bool,
}

impl Talk {
    pub fn exchanges(&self) -> impl DoubleEndedIterator<Item = &Exchange> {
        self.chats.iter().flat_map(|c| &c.said)
    }

    pub fn exchanges_mut(&mut self) -> impl Iterator<Item = &mut Exchange> {
        self.chats.iter_mut().flat_map(|c| &mut c.said)
    }

    pub fn exchange(&self, block: BlockId) -> Option<&Exchange> {
        self.exchanges().find(|e| e.block == block)
    }

    pub fn exchange_mut(&mut self, block: BlockId) -> Option<&mut Exchange> {
        self.exchanges_mut().find(|e| e.block == block)
    }

    /// The conversation that goes on.
    fn going(&self) -> Option<&Chat> {
        self.chats.last().filter(|c| !c.over)
    }

    /// The block the conversation that goes on begins at.
    pub fn begins(&self) -> Option<BlockId> {
        self.going()?.said.first().map(|e| e.block)
    }

    /// The last thing said in the conversation that goes on.
    pub fn newest(&self) -> Option<&Exchange> {
        self.going()?.said.last()
    }

    /// The text selected in an answer.
    pub fn picked(&self) -> Option<&str> {
        let (block, text) = self.picked.as_ref()?;
        self.exchange(*block).map(|_| text.as_str())
    }

    /// Whether the question's field has the keyboard.
    pub fn asking(&self) -> bool {
        self.ask.is_some()
    }

    pub fn working(&self) -> bool {
        self.exchanges().any(|e| e.work().is_some())
    }

    /// Put `asks` to the model after all that happened, `ran` included,
    /// its answer going to `block`. `question`: the line it stands on;
    /// `None`: it goes on from the command before it. `false`: there is
    /// nothing to ask.
    pub fn say<'a>(
        &mut self,
        block: BlockId,
        question: Option<Asked>,
        asks: Question,
        ran: impl Iterator<Item = &'a Ran>,
        room: usize,
    ) -> bool {
        self.talk.hear(ran, None);
        let asked = if question.is_some() {
            let Some(turn) = self.talk.ask(&asks) else {
                return false;
            };
            Some(turn)
        } else {
            None
        };
        let task = Box::new(self.talk.task(&asks, room));
        if self.going().is_none() {
            self.chats.push(Chat::default());
        }
        let Some(chat) = self.chats.last_mut() else {
            return false;
        };
        chat.folded = false;
        chat.said.push(Exchange {
            block,
            question,
            asks,
            asked,
            task,
            source: String::new(),
            stage: Stage::Failed(AiError::Cancelled),
        });
        self.held = true;
        true
    }

    /// Ask `block`'s question again, as it failed, after all that
    /// happened since.
    pub fn again<'a>(
        &mut self,
        block: BlockId,
        ran: impl Iterator<Item = &'a Ran>,
        room: usize,
    ) -> Option<()> {
        let all = self.chats.iter_mut().flat_map(|c| &mut c.said);
        let failed = |e: &&mut Exchange| e.block == block && matches!(e.stage, Stage::Failed(_));
        let e = all.into_iter().find(failed)?;
        if let Some(asked) = e.asked {
            self.talk.take_out(asked);
        }
        self.talk.hear(ran, None);
        if e.asked.is_some() {
            e.asked = Some(self.talk.ask(&e.asks)?);
        }
        *e.task = self.talk.task(&e.asks, room);
        self.held = true;
        Some(())
    }

    /// The next question starts a conversation of its own, and knows
    /// nothing of what `ran` so far.
    /// There is a conversation that the next question goes on with.
    pub fn goes_on(&self) -> bool {
        self.begins().is_some() || self.talk.keeps().is_some()
    }

    pub fn begin_anew<'a>(&mut self, ran: impl Iterator<Item = &'a Ran>) {
        self.talk.begin_anew(ran);
        if let Some(c) = self.chats.last_mut() {
            c.over = true;
        }
        self.held = false;
    }

    pub fn remember(&mut self, question: &str) {
        self.asked.retain(|q| q != question);
        self.asked.push(question.to_owned());
    }

    pub fn recall(&mut self, up: bool) {
        if let Some(a) = &mut self.ask {
            a.recall(&self.asked, up);
        }
    }

    /// Whether `task` sends a kind of text not agreed to yet.
    pub fn must_show(&self, task: &Task) -> bool {
        !Kinds::of(task).within(self.agreed)
    }

    pub fn agree(&mut self, task: &Task) {
        self.agreed = self.agreed.or(Kinds::of(task));
    }

    /// Another model is used: what was agreed to said nothing of it.
    pub fn another_model(&mut self) {
        self.agreed = Kinds::default();
    }

    /// Takes what request `run` brought: the answer's block, what it had
    /// sent and how it ended, when it has. A step it suggests is offered
    /// in `step`.
    pub fn on_event(
        &mut self,
        run: u64,
        event: Event,
        step: BlockId,
    ) -> Option<(BlockId, Sent, Result<(), AiError>)> {
        let is_it = |e: &&mut Exchange| e.work().is_some_and(|w| w.run == run);
        let e = self
            .chats
            .iter_mut()
            .flat_map(|c| &mut c.said)
            .find(is_it)?;
        let sent = e.work()?.sent;
        let ended = e.on_event(run, event, step)?;
        if let Stage::Answered { text, step } = &e.stage {
            let line = step.as_ref().map(|s| s.command.line.as_str());
            self.talk.answer(text, line);
        }
        Some((e.block, sent, ended))
    }

    /// Stops the model answering `block`. What it had sent, and the
    /// exchange taken out when nothing had come and there is nothing to
    /// show.
    pub fn stop(&mut self, block: BlockId) -> Option<(Sent, Option<Exchange>)> {
        let e = self.exchange_mut(block)?;
        let sent = e.work()?.sent;
        let came = e.stop();
        if let (true, Stage::Answered { text, .. }) = (came, &e.stage) {
            let text = text.clone();
            self.talk.answer(&text, None);
        }
        let gone = (!came).then(|| self.take(block)).flatten();
        Some((sent, gone))
    }

    /// Take `block`'s exchange out, with its question if it has no answer.
    pub fn take(&mut self, block: BlockId) -> Option<Exchange> {
        let mut gone = None;
        for c in &mut self.chats {
            if let Some(i) = c.said.iter().position(|e| e.block == block) {
                gone = Some(c.said.remove(i));
            }
        }
        self.chats.retain(|c| !c.said.is_empty());
        let e = gone?;
        if let Some(asked) = e.asked
            && !matches!(e.stage, Stage::Answered { .. })
        {
            self.talk.take_out(asked);
        }
        Some(e)
    }

    /// What the run key does: the newest thing on screen goes first.
    pub fn key_runs(&self) -> Option<KeyRuns> {
        if self.ask.is_some() || self.run.is_some() {
            return None;
        }
        if matches!(&self.hint, Some(h) if matches!(h.offers, Offer::Fix(_))) {
            return Some(KeyRuns::FixHint);
        }
        let e = self.newest()?;
        (e.step()?.state == StepState::Ready).then_some(KeyRuns::Step(e.block))
    }

    /// The answer whose step stands on the prompt line, if that is free.
    pub fn waiting(&self) -> Option<BlockId> {
        if !self.held || self.ask.is_some() || self.run.is_some() {
            return None;
        }
        let e = self.newest()?;
        matches!(e.step()?.state, StepState::Ready | StepState::Confirm(_)).then_some(e.block)
    }

    /// Whether Esc means the newest answer, not the shell: there is
    /// something to stop, to take back or to set aside.
    pub fn takes_escape(&self) -> bool {
        self.held
            && (self.waiting().is_some()
                || self.run.is_some_and(|r| r.since.is_none())
                || self
                    .newest()
                    .is_some_and(|e| e.previewing() || e.work().is_some()))
    }

    /// A step that asks first is not run after all.
    pub fn unask(&mut self) -> bool {
        let mut any = false;
        for s in self.exchanges_mut().filter_map(Exchange::step_mut) {
            if matches!(s.state, StepState::Confirm(_)) {
                s.state = StepState::Ready;
                any = true;
            }
        }
        any
    }

    /// The step that runs goes to `state`.
    pub fn set_run(&mut self, state: StepState) {
        if let Some(r) = self.run
            && let Some(s) = self.exchange_mut(r.block).and_then(Exchange::step_mut)
        {
            s.state = state;
        }
    }

    /// The step that runs has printed all it will, down to block `end`.
    pub fn set_end(&mut self, end: BlockId) {
        if let Some(r) = self.run.filter(|r| r.since.is_some())
            && let Some(s) = self.exchange_mut(r.block).and_then(Exchange::step_mut)
            && let Some(place) = &mut s.place
        {
            place.end = Some(end);
        }
    }

    /// The command running ended as `ran` says. `true`: what it printed
    /// is for the model to read, and to say what follows.
    pub fn ended(&mut self, ran: Option<&Ran>) -> bool {
        let Some(r) = self.run.filter(|r| r.since.is_some()) else {
            return false;
        };
        let took = r.since.map(|s| s.elapsed()).unwrap_or_default();
        self.set_run(outcome(ran, took));
        self.run = None;
        let its = |e: &Exchange| e.block == r.block;
        let goes_on = self.going().is_some_and(|c| c.said.iter().any(its));
        goes_on && self.ask.is_none() && !self.working() && ran.is_some_and(|r| !by_hand(r))
    }

    /// The step waiting for a prompt is not run after all. `false`: none
    /// waits.
    pub fn wait_no_more(&mut self) -> bool {
        if self.run.is_none_or(|r| r.since.is_some()) {
            return false;
        }
        self.set_run(StepState::Ready);
        self.run = None;
        true
    }

    /// The session its command runs in is gone.
    pub fn run_lost(&mut self) {
        let Some(r) = self.run else { return };
        self.set_run(if r.since.is_some() {
            StepState::Ended {
                how: "The session ended".to_owned(),
                well: Some(false),
            }
        } else {
            StepState::Ready
        });
        self.run = None;
    }

    /// Something was typed at the prompt: its keys are the shell's.
    pub fn typed(&mut self) {
        self.held = false;
    }

    /// The lines down the edge of session `here`'s terminal, one for each
    /// conversation that is not folded.
    pub fn rails(&self, here: SessionId) -> Vec<Rail> {
        let asks = self.ask.as_ref().filter(|_| self.going().is_some());
        let last = self.chats.len().saturating_sub(1);
        let of = |(i, c): (usize, &Chat)| {
            let from = c.said.first()?.block;
            let to = match (asks, c.end(here)?) {
                (Some(a), _) if i == last => Some(a.block),
                (_, End::At(b)) => Some(b),
                (_, End::Open) => None,
            };
            (!c.folded).then_some(Rail { from, to })
        };
        self.chats.iter().enumerate().filter_map(of).collect()
    }

    /// Close the conversation that begins at `block` to one line, or open
    /// it: from which block to which. `None`: there is none, or it is at
    /// work.
    pub fn fold(&mut self, block: BlockId, here: SessionId) -> Option<(BlockId, BlockId, bool)> {
        let c = self
            .chats
            .iter_mut()
            .find(|c| c.said.first().is_some_and(|e| e.block == block))?;
        let Some(End::At(end)) = c.end(here) else {
            return None;
        };
        let busy = |e: &Exchange| e.work().is_some() || e.previewing();
        if c.said.iter().any(busy) {
            return None;
        }
        c.folded = !c.folded;
        Some((block, end, c.folded))
    }

    /// Where its turns stand in the terminal, in order.
    pub fn turns(&self) -> Vec<BlockId> {
        let open = self.chats.iter().flat_map(|c| {
            let shown = if c.folded { 1 } else { c.said.len() };
            &c.said[..shown]
        });
        open.map(|e| e.block).collect()
    }

    /// Open every conversation that is folded, to find text in it.
    pub fn unfold(&mut self, terminal: &mut Terminal) {
        for c in self.chats.iter_mut().filter(|c| c.folded) {
            c.folded = false;
            if let Some(e) = c.said.first() {
                terminal.fold(e.block, e.block, false);
            }
        }
    }

    /// Put each step where it belongs in session `here`'s terminal: the
    /// newest on the prompt line while that is free and the keys mean it,
    /// any other under its answer, and one that ran here nowhere, since
    /// its own line stands there. The question being typed keeps to the
    /// prompt too.
    pub fn settle(&mut self, here: SessionId, live: bool, terminal: &mut Terminal) {
        let prompt = terminal.prompt();
        // Keys typed ahead are the shell's, and so is what comes next.
        if prompt == Prompt::Typed && self.waiting().is_some() {
            self.held = false;
        }
        let free = live && prompt == Prompt::Empty;
        let waiting = self.waiting().filter(|_| free);
        let mut veiled = false;
        for e in self.chats.iter_mut().flat_map(|c| &mut c.said) {
            let under = e.block;
            let Some(step) = e.step_mut() else { continue };
            if step.place.is_some_and(|p| p.on == here) {
                step.waits = false;
                if terminal.has_block(step.block) {
                    terminal.remove_block(step.block);
                }
                continue;
            }
            // The prompt says whose command it is: not another host's.
            let waits = waiting == Some(under) && step.command.host.is_none();
            if waits {
                veiled = true;
                if !step.waits || !terminal.stands_on_prompt(step.block) {
                    terminal.place_on_prompt(step.block);
                }
            } else if step.waits || !terminal.has_block(step.block) {
                terminal.place_under(step.block, under);
            }
            step.waits = waits;
        }
        if let Some(a) = self.ask.as_ref().filter(|a| a.at_prompt) {
            veiled = true;
            if free && !terminal.stands_on_prompt(a.block) {
                terminal.place_on_prompt(a.block);
            }
        }
        terminal.veil_prompt(veiled);
    }

    /// Forget exchanges whose place in the terminal is gone. What was said
    /// stays in the conversation.
    pub fn forget(&mut self, has: impl Fn(BlockId) -> bool) {
        for c in &mut self.chats {
            c.said.retain(|e| e.work().is_some() || has(e.block));
        }
        let last = self.chats.len().saturating_sub(1);
        let mut i = 0;
        self.chats.retain(|c| {
            i += 1;
            !c.said.is_empty() || i - 1 == last
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation::{ready, tests::ran as ran_with};
    use tero_ai::{HostFacts, Source};
    use tero_core::{Host, Safe};

    fn work(run: u64) -> Work {
        let (_, handle) = iced::Task::<()>::none().abortable();
        let sent = Sent {
            kind: TaskKind::Ask,
            provider: ProviderKind::OnDevice,
            bytes: 0,
            masked: 0,
        };
        Work::new(run, sent, handle)
    }

    fn task(words: &str) -> Task {
        let words = ready(words, Source::Line).expect("words");
        Task::new(TaskKind::Ask, words, HostFacts::default())
    }

    fn command(line: &str) -> Command {
        Command {
            line: line.into(),
            host: None,
            danger: danger::classify(line),
        }
    }

    fn done(text: &str, line: Option<&str>) -> Event {
        Event::Done(Answer {
            text: text.into(),
            command: line.map(command),
        })
    }

    /// The block an answer's step is offered in.
    const STEP: BlockId = 70;
    const HERE: SessionId = 1;

    /// "why?" is out, as `block` and request `run`.
    fn says(t: &mut Talk, block: BlockId, run: u64) {
        let asks = Question::new(TaskKind::Ask, "why?", HostFacts::default());
        let line = Asked {
            words: "why?".into(),
            prompt: None,
        };
        assert!(t.say(block, Some(line), asks, [].iter(), usize::MAX));
        out(t, block, run);
    }

    /// What follows the last command is out.
    fn goes_on(t: &mut Talk, block: BlockId, run: u64) {
        let asks = Question::new(TaskKind::Next, "", HostFacts::default());
        assert!(t.say(block, None, asks, [].iter(), usize::MAX));
        out(t, block, run);
    }

    fn out(t: &mut Talk, block: BlockId, run: u64) {
        let e = t.exchange_mut(block).expect("it");
        e.start(work(run), "On this Mac".into());
    }

    /// A conversation with one question out, as block 7 and request 1.
    fn asked() -> Talk {
        let mut t = Talk::default();
        says(&mut t, 7, 1);
        t
    }

    fn answered(line: Option<&str>) -> Talk {
        let mut t = asked();
        assert!(t.on_event(1, done("So.", line), STEP).is_some());
        t
    }

    fn ran(number: u64, command: &str, exit: i32) -> Ran {
        ran_with(number, command, "out\r\n", exit)
    }

    fn state(t: &Talk) -> &StepState {
        &t.newest().and_then(Exchange::step).expect("a step").state
    }

    fn running(t: &mut Talk) {
        t.run = Some(Run {
            block: 7,
            on: HERE,
            since: Some(Instant::now()),
        });
        t.set_run(StepState::Running);
        let step = t.exchange_mut(7).and_then(Exchange::step_mut);
        step.expect("a step").place = Some(Place {
            on: HERE,
            mark: 71,
            end: None,
        });
    }

    fn ended(how: &str, well: Option<bool>) -> StepState {
        StepState::Ended {
            how: how.into(),
            well,
        }
    }

    #[test]
    fn nothing_put_at_a_prompt_presses_return() {
        for line in ["ls\r", "ls\n", "ls\r\n", "\x03ls\x04", "ls\u{85}"] {
            assert_eq!(at_prompt(line), b"ls", "{line:?}");
        }
        assert_eq!(at_prompt("echo é"), "echo é".as_bytes());
    }

    #[test]
    fn pieces_of_an_earlier_request_are_ignored() {
        let mut t = asked();
        assert!(t.on_event(9, done("late", None), STEP).is_none());
        assert!(t.working());
        assert!(matches!(
            t.on_event(1, done("now", None), STEP),
            Some((7, _, Ok(())))
        ));
        assert!(t.on_event(1, Event::Failed(AiError::Other), STEP).is_none());
        assert!(!t.working());
    }

    #[test]
    fn stopping_keeps_what_came_and_gives_the_question_back_if_nothing_did() {
        let mut t = asked();
        t.on_event(1, Event::Text("It means".into()), STEP);
        let (_, gone) = t.stop(7).expect("stopped");
        assert!(gone.is_none());
        assert!(matches!(&t.newest().expect("it").stage,
            Stage::Answered { text, .. } if text == "It means"));
        let mut t = asked();
        let (_, gone) = t.stop(7).expect("stopped");
        let question = gone.expect("its question").question;
        assert_eq!(question.expect("a line").words, "why?");
        assert!(t.chats.is_empty() && t.talk.is_empty());
    }

    #[test]
    fn what_cannot_be_undone_asks_and_so_does_a_host_set_to() {
        let safe = command("df -h");
        let bad = command("docker system prune -a --volumes");
        assert_eq!(question(&safe, "web", false), None);
        assert_eq!(
            question(&bad, "web", false).as_deref(),
            Some("Run on web? This removes containers or their data for good.")
        );
        assert!(question(&safe, "web", true).is_some());
    }

    #[test]
    fn the_run_key_never_answers_a_question() {
        let mut t = answered(Some("rm -rf /srv"));
        assert_eq!(t.key_runs(), Some(KeyRuns::Step(7)));
        let step = t.exchange_mut(7).and_then(Exchange::step_mut);
        step.expect("step").state = StepState::Confirm("Run?".into());
        assert_eq!(t.key_runs(), None);
        assert!(t.unask());
        assert_eq!(t.key_runs(), Some(KeyRuns::Step(7)));
        assert!(!t.unask());
    }

    #[test]
    fn the_run_key_goes_to_the_newest_thing() {
        let mut t = answered(Some("df -h"));
        t.hint = Some(Hint {
            block: 8,
            offers: Offer::Fix(ran(3, "nope", 127)),
        });
        assert_eq!(t.key_runs(), Some(KeyRuns::FixHint));
        t.hint = None;
        running(&mut t);
        assert_eq!(t.key_runs(), None, "one at a time");
        t.ended(Some(&ran(1, "df -h", 1)));
        assert_eq!(t.key_runs(), None, "it ran");
    }

    /// T12 and T13: what a command printed is read, unless the person
    /// stopped it or went on to something else.
    #[test]
    fn what_a_step_printed_is_read_and_not_when_it_was_stopped() {
        let ends = |before: fn(&mut Talk), exit: i32| {
            let mut t = answered(Some("df -h"));
            running(&mut t);
            before(&mut t);
            t.ended(Some(&ran(1, "df -h", exit)))
        };
        assert!(ends(|_| {}, 0));
        assert!(ends(|_| {}, 1), "a failure is read too");
        assert!(!ends(|_| {}, 130) && !ends(|_| {}, 148));
        assert!(!ends(|t| t.begin_anew([].iter()), 0), "another was begun");
        assert!(!ends(|t| says(t, 9, 2), 0), "another question is out");
        assert!(!ends(|t| t.ask = Some(Ask::new(9, false, None, None)), 0));
        let mut t = answered(Some("df -h"));
        assert!(!t.ended(Some(&ran(1, "ls", 0))), "not a step's");
    }

    #[test]
    fn without_an_exit_code_a_command_ran_and_is_never_done() {
        let mut quiet = ran(1, "ls", 0);
        quiet.exit = None;
        let took = Duration::from_millis(1200);
        assert_eq!(outcome(Some(&quiet), took), ended("Ran", None));
        assert_eq!(
            outcome(Some(&ran(1, "ls", 0)), took),
            ended("Done in 1.2 s", Some(true))
        );
        quiet.failed = Some("Permission denied".into());
        assert_eq!(
            outcome(Some(&quiet), took),
            ended("Permission denied", Some(false))
        );
        assert_eq!(
            outcome(Some(&ran(1, "ls", 130)), took),
            ended("Stopped", None)
        );
    }

    #[test]
    fn a_session_that_ends_takes_its_command_with_it() {
        let mut t = answered(Some("uptime"));
        running(&mut t);
        t.run_lost();
        assert_eq!(state(&t), &ended("The session ended", Some(false)));
        // One that only waited can be tried again.
        let mut t = answered(Some("uptime"));
        t.run = Some(Run {
            block: 7,
            on: HERE,
            since: None,
        });
        t.set_run(StepState::Waiting);
        t.run_lost();
        assert_eq!(state(&t), &StepState::Ready);
    }

    fn shown(t: &Talk) -> String {
        tero_ai::prompt::shown(&t.newest().expect("it").task)
    }

    #[test]
    fn the_conversation_holds_what_was_answered_and_not_what_was_taken_back() {
        let mut t = answered(Some("df -h"));
        says(&mut t, 8, 2);
        assert!(shown(&t).contains("So.") && shown(&t).contains("df -h"));
        // Stopped before a word came: it never was asked.
        t.stop(8).expect("stopped");
        says(&mut t, 9, 3);
        assert_eq!(shown(&t).matches("why?").count(), 2);
        // Stopped halfway: what came was said.
        t.on_event(3, Event::Text("Half of".into()), STEP);
        t.stop(9).expect("stopped");
        says(&mut t, 10, 4);
        assert!(shown(&t).contains("Half of"));
    }

    #[test]
    fn asked_again_it_stands_after_what_ran_since() {
        let mut t = asked();
        t.on_event(1, Event::Failed(AiError::Offline), STEP);
        t.again(7, [ran(1, "ping x", 0)].iter(), usize::MAX)
            .expect("again");
        let shown = shown(&t);
        assert_eq!(shown.matches("why?").count(), 1);
        assert!(shown.find("ping x") < shown.find("why?"), "{shown}");
    }

    #[test]
    fn a_step_that_follows_is_asked_again_without_a_question() {
        let mut t = answered(Some("df -h"));
        goes_on(&mut t, 8, 2);
        t.on_event(2, Event::Failed(AiError::Offline), STEP);
        t.again(8, [ran(1, "ping x", 0)].iter(), usize::MAX)
            .expect("again");
        let shown = shown(&t);
        assert_eq!(shown.matches("why?").count(), 1);
        assert!(shown.contains("ping x"));
    }

    const PROMPT: &str = "\x1b]133;A\x07web$ \x1b]133;B\x07";

    fn terminal() -> Terminal {
        let mut t = Terminal::new(60, 20, tero_term::Options::default());
        t.watch(true);
        t.feed(PROMPT.as_bytes());
        t
    }

    /// A step stands on the prompt line only while that is free and the
    /// keys mean it; its place is under its answer else.
    #[test]
    fn the_newest_step_waits_on_the_prompt_until_something_is_typed() {
        let mut term = terminal();
        let mut t = answered(Some("df -h"));
        term.place_at_prompt(7);
        let waits = |t: &Talk| {
            let step = t.newest().and_then(Exchange::step);
            step.expect("a step").waits
        };
        t.settle(HERE, true, &mut term);
        assert!(waits(&t) && term.stands_on_prompt(STEP));
        t.settle(HERE, false, &mut term);
        assert!(!waits(&t), "a session that ended has no prompt");
        t.settle(HERE, true, &mut term);
        assert!(waits(&t));
        // Typed ahead: the keys are the shell's, and stay so.
        term.feed(b"ls");
        t.settle(HERE, true, &mut term);
        assert!(!waits(&t) && !t.held && term.has_block(STEP));
        term.feed(b"\x08 \x08\x08 \x08");
        t.settle(HERE, true, &mut term);
        assert!(!waits(&t), "set aside, it stays there");
        assert_eq!(t.key_runs(), Some(KeyRuns::Step(7)), "and still runs");
        // A question takes the prompt from it.
        t.held = true;
        term.place_on_prompt(9);
        t.ask = Some(Ask::new(9, true, None, None));
        t.settle(HERE, true, &mut term);
        assert!(!waits(&t) && term.stands_on_prompt(9));
        t.ask = None;
        // Once it ran, its own line stands there instead.
        running(&mut t);
        t.settle(HERE, true, &mut term);
        assert!(!term.has_block(STEP));
    }

    #[test]
    fn another_hosts_step_never_stands_at_this_ones_prompt() {
        let mut term = terminal();
        let mut t = answered(Some("df -h"));
        term.place_at_prompt(7);
        let step = t.exchange_mut(7).and_then(Exchange::step_mut);
        step.expect("a step").command.host = Some("db-1".into());
        t.settle(HERE, true, &mut term);
        let step = t.newest().and_then(Exchange::step).expect("a step");
        assert!(!step.waits && term.has_block(STEP));
    }

    #[test]
    fn one_line_joins_a_conversation_and_ends_where_it_does() {
        let to = |t: &Talk| t.rails(HERE).last().map(|r| (r.from, r.to));
        let mut t = asked();
        assert_eq!(to(&t), Some((7, Some(7))));
        t.on_event(1, done("So.", Some("df -h")), STEP);
        assert_eq!(to(&t), Some((7, Some(STEP))));
        running(&mut t);
        assert_eq!(to(&t), Some((7, None)), "it prints still");
        t.set_end(72);
        t.ended(Some(&ran(1, "df -h", 0)));
        assert_eq!(to(&t), Some((7, Some(72))));
        goes_on(&mut t, 8, 2);
        t.on_event(2, done("Fine.", None), STEP);
        assert_eq!(to(&t), Some((7, Some(8))));
        // A question being typed goes on from it; after a new start it
        // doesn't.
        t.ask = Some(Ask::new(9, true, None, None));
        assert_eq!(to(&t), Some((7, Some(9))));
        t.begin_anew([].iter());
        assert_eq!(to(&t), Some((7, Some(8))));
        t.ask = None;
        says(&mut t, 10, 3);
        assert_eq!(t.rails(HERE).len(), 2);
        assert_eq!(to(&t), Some((10, Some(10))));
        assert!(!shown(&t).contains("So."), "and knows nothing of it");
    }

    #[test]
    fn a_conversation_folds_to_its_first_line_but_not_at_work() {
        let mut t = asked();
        assert_eq!(t.fold(7, HERE), None, "it is answering");
        t.on_event(1, done("So.", Some("df -h")), STEP);
        assert_eq!(t.fold(8, HERE), None, "there is none there");
        assert_eq!(t.fold(7, HERE), Some((7, STEP, true)));
        assert!(t.rails(HERE).is_empty());
        assert_eq!(t.turns(), [7]);
        assert_eq!(t.fold(7, HERE), Some((7, STEP, false)));
        t.fold(7, HERE);
        goes_on(&mut t, 8, 2);
        assert!(!t.chats[0].folded, "what comes is seen");
        assert_eq!(t.turns(), [7, 8]);
    }

    #[test]
    fn earlier_questions_come_back_and_so_does_what_was_typed() {
        let mut t = Talk::default();
        for q in ["one", "two", "one"] {
            t.remember(q);
        }
        t.ask = Some(Ask::new(1, true, None, None));
        let at = |t: &mut Talk, up: bool| {
            t.recall(up);
            t.ask.as_ref().expect("ask").text()
        };
        t.ask.as_mut().expect("ask").fill("draft");
        assert_eq!(at(&mut t, true), "one");
        assert_eq!(at(&mut t, true), "two");
        assert_eq!(at(&mut t, true), "two", "the first");
        assert_eq!(at(&mut t, false), "one");
        assert_eq!(at(&mut t, false), "draft");
        assert_eq!(at(&mut t, false), "draft");
    }

    #[test]
    fn what_goes_is_shown_again_only_when_a_new_kind_goes() {
        let mut t = Talk::default();
        let plain = task("disk space");
        assert!(t.must_show(&plain));
        t.agree(&plain);
        assert!(!t.must_show(&task("another")));
        let mut more = task("disk space");
        more.folder = ready("/srv", Source::Line);
        assert!(t.must_show(&more));
        t.agree(&more);
        assert!(!t.must_show(&more) && !t.must_show(&plain));
        t.another_model();
        assert!(t.must_show(&plain));
    }

    #[test]
    fn a_preview_shows_all_that_goes_with_its_secrets_masked() {
        let mut t = Talk::default();
        let r = ran_with(1, "deploy --token=abcdefgh1234", "denied", 5);
        let asks = Question::new(TaskKind::Ask, "why?", HostFacts::default());
        assert!(t.say(1, None, asks, [r].iter(), usize::MAX));
        let p = Preview::of(&t.newest().expect("it").task, "Anthropic");
        assert_eq!(p.to, "Sends this to Anthropic");
        assert!(p.text.contains("deploy --token=‹secret›"), "{}", p.text);
        assert!(p.text.contains("denied"));
        assert!(p.counts.ends_with("· 1 secret masked"), "{}", p.counts);
    }

    #[test]
    fn a_folded_conversation_says_what_came_of_it() {
        let came = |t: &Talk| t.chats[0].came_to();
        assert_eq!(came(&asked()), "Answering");
        assert_eq!(came(&answered(None)), "Answered");
        let mut t = answered(Some("sudo systemctl restart nginx"));
        assert_eq!(came(&t), "Its command was not run");
        running(&mut t);
        t.ended(Some(&ran(1, "x", 5)));
        assert_eq!(came(&t), "1 command, the last exit 5");
        goes_on(&mut t, 8, 2);
        t.on_event(2, done("It is fixed.", None), STEP);
        assert_eq!(came(&t), "1 command");
    }

    #[test]
    fn an_answer_is_remembered_after_its_place_is_gone() {
        let mut t = answered(Some("df -h"));
        t.forget(|_| false);
        assert!(t.newest().is_none());
        says(&mut t, 8, 2);
        assert!(shown(&t).contains("df -h"));
    }

    #[test]
    fn a_never_send_host_and_a_lost_one_are_never_sent() {
        let mut open = Safe::default();
        let mut never = Host::new("a", "a", "u");
        never.ai = AiPolicy::NeverSend;
        let fine = Host::new("b", "b", "u");
        let (n, f) = (never.id, fine.id);
        open.hosts = vec![never, fine];
        let away = Safe::default();
        let safe = Lookup {
            open: &open,
            away: &away,
        };
        assert_eq!(allowed(true, Some(n), safe), Use::Never);
        assert_eq!(allowed(true, Some(f), safe), Use::Allowed);
        assert_eq!(allowed(true, Some(Uuid::nil()), safe), Use::Never);
        assert_eq!(allowed(true, None, safe), Use::Allowed);
        assert_eq!(allowed(false, Some(f), safe), Use::Off);
    }
}

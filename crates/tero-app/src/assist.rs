//! AI in one session: the question being typed at its prompt, the
//! answers between its lines, the commands they suggest and how those
//! ended. State only: `app/ai.rs` runs the model and the commands, and
//! `screen/ai.rs` draws it. Rules: docs/design/ai-v0.3.md.
use crate::session::{Session, SessionId};
use iced::task::Handle;
use iced::widget::text_editor::{Action, Content};
use std::time::{Duration, Instant};
use tero_ai::provider::address::Address;
use tero_ai::{
    AiError, AiPolicy, Answer, CARRIED, Command, Event, HostFacts, Prepared, ProviderKind, Source,
    Task, TaskKind, danger, prepare,
};
use tero_core::safe::Lookup;
use tero_core::settings::AiSettings;
use tero_term::{BlockId, Prompt, Ran};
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

// ---- What goes with a question -------------------------------------------

/// Something that goes with a question, as a chip that can be taken off.
#[derive(Debug, Clone)]
pub struct Chip {
    pub label: String,
    pub what: With,
}

#[derive(Debug, Clone)]
pub enum With {
    Folder(String),
    /// Commands that ran, oldest first.
    Ran(Vec<Ran>),
    Selection(String),
    /// The exchanges before it.
    Earlier,
}

/// `command` short enough for a chip.
fn short(command: &str) -> String {
    const LONGEST: usize = 40;
    let line = command.lines().next().unwrap_or_default().trim();
    if line.chars().count() <= LONGEST {
        return line.to_owned();
    }
    let cut: String = line.chars().take(LONGEST).collect();
    format!("{}…", cut.trim_end())
}

impl Chip {
    /// What goes with a question by itself: the folder, what ran since
    /// the last question (or the last command), the lines selected and
    /// the answers before it.
    pub fn all(
        folder: Option<&str>,
        ran: Vec<Ran>,
        selection: Option<String>,
        earlier: Option<&str>,
    ) -> Vec<Self> {
        let mut chips = Vec::new();
        if let Some(f) = folder {
            chips.push(Chip {
                label: f.to_owned(),
                what: With::Folder(f.to_owned()),
            });
        }
        if let Some(q) = earlier {
            chips.push(Chip {
                label: format!("After \"{}\"", short(q)),
                what: With::Earlier,
            });
        }
        if let Some(text) = selection {
            let n = text.trim_end().lines().count();
            chips.push(Chip {
                label: format!("{} selected", count(n, "line")),
                what: With::Selection(text),
            });
        } else if let Some(last) = ran.last() {
            let label = match (ran.len(), &last.command) {
                (1, Some(c)) => {
                    let how = last
                        .failed
                        .as_ref()
                        .map(|f| format!(", {}", lower_first(f)));
                    format!("{}{}", short(c), how.unwrap_or_default())
                }
                (n, _) => format!("Last {}", count(n, "command")),
            };
            chips.push(Chip {
                label,
                what: With::Ran(ran),
            });
        }
        chips
    }
}

fn lower_first(s: &str) -> String {
    let mut chars = s.chars();
    chars
        .next()
        .map(|c| c.to_lowercase().chain(chars).collect())
        .unwrap_or_default()
}

/// The question being typed.
pub struct Ask {
    pub block: BlockId,
    pub words: Content,
    /// It stands where the prompt was, which is not drawn meanwhile.
    pub at_prompt: bool,
    pub chips: Vec<Chip>,
    /// The host as its chip says it.
    pub host: String,
    /// Which of the questions asked before is shown, and what was typed
    /// before it was.
    recalled: Option<(usize, String)>,
}

impl Ask {
    pub fn new(block: BlockId, at_prompt: bool, host: String, chips: Vec<Chip>) -> Self {
        Self {
            block,
            words: Content::new(),
            at_prompt,
            chips,
            host,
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

/// `text` ready to be sent, unless nothing is left of it.
fn ready(text: &str, source: Source) -> Option<Prepared> {
    prepare(text, source, AiPolicy::Allow).ok()
}

/// `r` as it is sent.
fn sent(r: &Ran) -> tero_ai::Ran {
    tero_ai::Ran {
        command: r.command.as_deref().and_then(|c| ready(c, Source::Line)),
        output: ready(&String::from_utf8_lossy(&r.output), Source::Output),
        exit: r.exit,
    }
}

// ---- What is sent --------------------------------------------------------

/// The kinds of text a request sends. Agreeing to one kind says nothing
/// of another.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Kinds {
    words: bool,
    folder: bool,
    ran: bool,
    selection: bool,
    earlier: bool,
}

impl Kinds {
    pub fn of(task: &Task) -> Self {
        Self {
            words: true,
            folder: task.folder.is_some(),
            ran: !task.ran.is_empty(),
            selection: task.selection.is_some(),
            earlier: !task.earlier.is_empty(),
        }
    }

    fn within(self, agreed: Self) -> bool {
        self.and(agreed) == self
    }

    fn and(self, o: Self) -> Self {
        Self {
            words: self.words && o.words,
            folder: self.folder && o.folder,
            ran: self.ran && o.ran,
            selection: self.selection && o.selection,
            earlier: self.earlier && o.earlier,
        }
    }

    fn or(self, o: Self) -> Self {
        Self {
            words: self.words || o.words,
            folder: self.folder || o.folder,
            ran: self.ran || o.ran,
            selection: self.selection || o.selection,
            earlier: self.earlier || o.earlier,
        }
    }
}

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

/// A question and what came of it.
#[derive(Debug)]
pub struct Exchange {
    pub block: BlockId,
    pub question: String,
    pub task: Box<Task>,
    /// Who answers: the provider its last request went to.
    pub source: String,
    pub stage: Stage,
    /// The number of the last command that had ended when it was asked.
    after: u64,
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
        steps: Vec<Step>,
        /// The step the keys are for.
        at: usize,
    },
    Failed(AiError),
}

/// A command an answer suggests, and where it stands.
#[derive(Debug)]
pub struct Step {
    pub command: Command,
    pub state: StepState,
    /// Where it ran: the session, and the mark on its line there.
    pub place: Option<(SessionId, BlockId)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepState {
    Ready,
    /// Run was pressed, and this is asked first.
    Confirm(String),
    /// For its session's prompt.
    Waiting,
    Running,
    Ran(String),
    Failed {
        said: String,
        ran: Option<Ran>,
    },
    NotRun,
}

impl Exchange {
    pub fn new(block: BlockId, question: String, task: Task, after: u64) -> Self {
        Self {
            block,
            question,
            task: Box::new(task),
            source: String::new(),
            stage: Stage::Failed(AiError::Cancelled),
            after,
        }
    }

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

    /// The request out now, if one is.
    pub fn work(&self) -> Option<&Work> {
        match &self.stage {
            Stage::Working { work, .. } => Some(work),
            _ => None,
        }
    }

    pub fn steps(&self) -> &[Step] {
        match &self.stage {
            Stage::Answered { steps, .. } => steps,
            _ => &[],
        }
    }

    pub fn step_mut(&mut self, i: usize) -> Option<&mut Step> {
        match &mut self.stage {
            Stage::Answered { steps, .. } => steps.get_mut(i),
            _ => None,
        }
    }

    /// Takes what request `run` brought. Returns how it ended, when it
    /// has.
    fn on_event(&mut self, run: u64, event: Event) -> Option<Result<(), AiError>> {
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
            Event::Done(Answer { text, commands }) => {
                let steps = commands.into_iter().map(Step::new).collect();
                self.stage = Stage::Answered { text, steps, at: 0 };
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
        self.stage = Stage::Answered {
            text,
            steps: Vec::new(),
            at: 0,
        };
        true
    }

    /// The step the keys run: the one chosen, or else the first that can
    /// be.
    pub fn key_step(&self) -> Option<usize> {
        let Stage::Answered { steps, at, .. } = &self.stage else {
            return None;
        };
        let ready = |i: &usize| steps.get(*i).is_some_and(|s| s.state == StepState::Ready);
        Some(*at)
            .filter(ready)
            .or_else(|| (0..steps.len()).find(ready))
    }

    /// The keys go to the next step that can be run, or the one before.
    fn choose(&mut self, forward: bool) {
        let Some(now) = self.key_step() else { return };
        let Stage::Answered { steps, at, .. } = &mut self.stage else {
            return;
        };
        let n = steps.len();
        let next = (1..=n)
            .map(|d| (if forward { now + d } else { now + n - d }) % n)
            .find(|i| steps[*i].state == StepState::Ready);
        *at = next.unwrap_or(now);
    }

    /// Whether every step can run in turn, on a host that doesn't ask
    /// before each: more than one, all still to run here, and none that changes anything.
    pub fn can_run_all(&self) -> bool {
        let steps = self.steps();
        steps.len() > 1
            && steps.iter().all(|s| {
                s.state == StepState::Ready
                    && s.command.host.is_none()
                    && s.command.danger.level == danger::Level::Safe
            })
    }

    /// Its commands, as the follow-up's model is told of them, after its
    /// words.
    fn whole(&self) -> String {
        let Stage::Answered { text, steps, .. } = &self.stage else {
            return String::new();
        };
        let mut out = text.clone();
        for s in steps {
            out.push_str(&format!("\n\n```sh\n{}\n```", s.command.line));
        }
        out
    }

    /// What became of it, for its one line once it is closed.
    pub fn came_to(&self) -> String {
        match &self.stage {
            Stage::Failed(e) => return e.short().to_owned(),
            Stage::Preview { .. } => return "Not sent".to_owned(),
            Stage::Working { .. } => return "Answering".to_owned(),
            Stage::Answered { .. } => {}
        }
        let steps = self.steps();
        let ran = |s: &&Step| matches!(s.state, StepState::Ran(_) | StepState::Failed { .. });
        let Some(last) = steps.iter().rfind(ran) else {
            return match steps.len() {
                0 => "Answered".to_owned(),
                n => format!("{}, not run", count(n, "command")),
            };
        };
        let how = match &last.state {
            StepState::Ran(said) | StepState::Failed { said, .. } => lower_first(said),
            _ => String::new(),
        };
        match steps.iter().filter(ran).count() {
            1 => format!("{}, {how}", short(&last.command.line)),
            n => format!("{} ran, the last {how}", count(n, "command")),
        }
    }

    /// Questions that follow from its commands.
    pub fn next(&self) -> &'static [&'static str] {
        let harmful = self.steps().iter().any(|s| {
            s.command.danger.level == danger::Level::Danger
                && matches!(s.state, StepState::Ready | StepState::Confirm(_))
        });
        if harmful {
            &["Show what it would change first"]
        } else {
            &[]
        }
    }
}

impl Step {
    fn new(command: Command) -> Self {
        Self {
            command,
            state: StepState::Ready,
            place: None,
        }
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

// ---- Commands that run ---------------------------------------------------

/// A step on its way: waiting for its session's prompt, or running.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Run {
    pub block: BlockId,
    pub step: usize,
    /// The session it runs in.
    pub on: SessionId,
    /// The steps after it follow.
    pub all: bool,
    pub since: Option<Instant>,
}

/// How a command that ran came out, in words.
fn outcome(ran: Option<&Ran>, took: Duration) -> StepState {
    let Some(r) = ran else {
        return StepState::Ran("Ran".to_owned());
    };
    let failed = |said: String| StepState::Failed {
        said,
        ran: Some(r.clone()),
    };
    match (r.exit, &r.failed) {
        (Some(0), _) => StepState::Ran(format!("Done in {}", tero_ui::format::seconds(took))),
        // Ctrl+C, Ctrl+Z: the person's own doing.
        (Some(130), _) => StepState::Ran("Stopped".to_owned()),
        (Some(148), _) => StepState::Ran("Paused".to_owned()),
        (_, Some(said)) => failed(said.clone()),
        (Some(e), None) => failed(format!("Exit {e}")),
        (None, None) => StepState::Ran("Ran".to_owned()),
    }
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

// ---- A session's conversation --------------------------------------------

/// The line under something in the terminal that offers AI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hint {
    pub block: BlockId,
    /// How the command above it failed. `None`: it says how to ask, the
    /// first time.
    pub failed: Option<Ran>,
}

/// What the run key does now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyRuns {
    Step(BlockId, usize),
    /// Look for a fix for the step that failed.
    FixStep(BlockId, usize),
    /// Look for a fix for the command that failed.
    FixHint,
}

/// All of AI in one session.
#[derive(Default)]
pub struct Talk {
    pub ask: Option<Ask>,
    /// Oldest first.
    pub said: Vec<Exchange>,
    /// The one answer that is open.
    pub open: Option<BlockId>,
    pub hint: Option<Hint>,
    pub run: Option<Run>,
    /// Esc, Tab and Return mean the open answer: nothing was typed at the
    /// prompt since it opened.
    pub held: bool,
    /// Questions asked, for Up.
    asked: Vec<String>,
    /// What of an answer's text is selected.
    pub picked: Option<(BlockId, String)>,
    /// What was shown before it went, and agreed to.
    agreed: Kinds,
}

impl Talk {
    pub fn exchange(&self, block: BlockId) -> Option<&Exchange> {
        self.said.iter().find(|e| e.block == block)
    }

    pub fn exchange_mut(&mut self, block: BlockId) -> Option<&mut Exchange> {
        self.said.iter_mut().find(|e| e.block == block)
    }

    pub fn opened(&self) -> Option<&Exchange> {
        self.open.and_then(|b| self.exchange(b))
    }

    /// The text selected in the open answer.
    pub fn picked(&self) -> Option<&str> {
        let (block, text) = self.picked.as_ref()?;
        (self.open == Some(*block)).then_some(text.as_str())
    }

    /// Whether the question's field has the keyboard.
    pub fn asking(&self) -> bool {
        self.ask.is_some()
    }

    pub fn working(&self) -> bool {
        self.said.iter().any(|e| e.work().is_some())
    }

    /// Show `e`, in place of the one open.
    pub fn say(&mut self, e: Exchange) {
        self.open = Some(e.block);
        self.held = true;
        self.said.push(e);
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

    /// The last question that was answered.
    pub fn last_question(&self) -> Option<&str> {
        let answered = |e: &&Exchange| matches!(e.stage, Stage::Answered { .. });
        self.said
            .iter()
            .rfind(answered)
            .map(|e| e.question.as_str())
    }

    /// Of `ran`, what goes with the next question: all since the last
    /// one, or else the last command.
    pub fn since<'a>(&self, ran: impl Iterator<Item = &'a Ran>) -> Vec<Ran> {
        let after = self.said.last().map_or(0, |e| e.after);
        let all: Vec<&Ran> = ran.collect();
        let new: Vec<Ran> = all
            .iter()
            .filter(|r| !self.said.is_empty() && r.number > after)
            .map(|r| (*r).clone())
            .collect();
        if new.is_empty() {
            all.last().map(|r| (*r).clone()).into_iter().collect()
        } else {
            new
        }
    }

    /// The last exchanges, as a follow-up carries them.
    fn carried(&self) -> Vec<tero_ai::Exchange> {
        let mut out: Vec<_> = self
            .said
            .iter()
            .rev()
            .filter_map(|e| {
                Some(tero_ai::Exchange {
                    question: ready(&e.question, Source::Line)?,
                    answer: ready(&e.whole(), Source::Selection)?,
                })
            })
            .take(CARRIED)
            .collect();
        out.reverse();
        out
    }

    /// `words` as a task, with what `chips` says goes with it.
    pub fn task(&self, words: &str, chips: &[Chip], host: HostFacts) -> Option<Task> {
        let mut task = Task::new(TaskKind::Ask, ready(words, Source::Line)?, host);
        for chip in chips {
            match &chip.what {
                With::Folder(f) => task.folder = ready(f, Source::Line),
                With::Ran(all) => task.ran = all.iter().map(sent).collect(),
                With::Selection(s) => task.selection = ready(s, Source::Selection),
                With::Earlier => task.earlier = self.carried(),
            }
        }
        Some(task)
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

    /// Takes what request `run` brought: what it had sent and how it
    /// ended, when it has.
    pub fn on_event(&mut self, run: u64, event: Event) -> Option<(Sent, Result<(), AiError>)> {
        let is_it = |e: &&mut Exchange| e.work().is_some_and(|w| w.run == run);
        let e = self.said.iter_mut().find(is_it)?;
        let sent = e.work()?.sent;
        Some((sent, e.on_event(run, event)?))
    }

    /// Stops the model answering `block`. What it had sent, and its
    /// question when nothing had come and there is nothing to show.
    pub fn stop(&mut self, block: BlockId) -> Option<(Sent, Option<Exchange>)> {
        let e = self.exchange_mut(block)?;
        let sent = e.work()?.sent;
        let gone = (!e.stop()).then(|| self.take(block)).flatten();
        Some((sent, gone))
    }

    /// Take `block`'s exchange out.
    pub fn take(&mut self, block: BlockId) -> Option<Exchange> {
        let i = self.said.iter().position(|e| e.block == block)?;
        if self.open == Some(block) {
            self.open = None;
        }
        Some(self.said.remove(i))
    }

    /// What the run key does: the newest thing on screen goes first.
    pub fn key_runs(&self) -> Option<KeyRuns> {
        if self.ask.is_some() || self.run.is_some() {
            return None;
        }
        if self.hint.as_ref().is_some_and(|h| h.failed.is_some()) {
            return Some(KeyRuns::FixHint);
        }
        let e = self.opened()?;
        let confirming = |s: &Step| matches!(s.state, StepState::Confirm(_));
        if e.steps().iter().any(confirming) {
            return None;
        }
        if let Some(i) = e.key_step() {
            return Some(KeyRuns::Step(e.block, i));
        }
        let failed = |s: &Step| matches!(s.state, StepState::Failed { .. });
        let i = e.steps().iter().position(failed)?;
        Some(KeyRuns::FixStep(e.block, i))
    }

    /// Whether Esc means the answer, not the shell.
    pub fn takes_escape(&self) -> bool {
        self.held && (self.opened().is_some() || self.run.is_some())
    }

    pub fn choose(&mut self, forward: bool) {
        if let Some(e) = self.open.and_then(|b| self.exchange_mut(b)) {
            e.choose(forward);
        }
    }

    /// A step that asks first is not run after all.
    pub fn unask(&mut self) -> bool {
        let steps = self.said.iter_mut().flat_map(|e| match &mut e.stage {
            Stage::Answered { steps, .. } => steps.iter_mut(),
            _ => [].iter_mut(),
        });
        let mut any = false;
        for s in steps.filter(|s| matches!(s.state, StepState::Confirm(_))) {
            s.state = StepState::Ready;
            any = true;
        }
        any
    }

    /// The step that runs goes to `state`.
    pub fn set_run(&mut self, state: StepState) {
        if let Some(r) = self.run
            && let Some(s) = self.exchange_mut(r.block).and_then(|e| e.step_mut(r.step))
        {
            s.state = state;
        }
    }

    /// The command running ended as `ran` says. The next step follows if
    /// all are to run and it went well; else those left are not run.
    pub fn ended(&mut self, ran: Option<&Ran>) {
        let Some(r) = self.run.filter(|r| r.since.is_some()) else {
            return;
        };
        let took = r.since.map(|s| s.elapsed()).unwrap_or_default();
        let state = outcome(ran, took);
        let went_well = ran.is_some_and(|r| r.exit == Some(0));
        self.set_run(state);
        self.run = None;
        self.held = true;
        if !r.all {
            return;
        }
        let next = Run {
            step: r.step + 1,
            since: None,
            ..r
        };
        let more = self
            .exchange(r.block)
            .is_some_and(|e| next.step < e.steps().len());
        if more && went_well {
            self.run = Some(next);
            self.set_run(StepState::Waiting);
        } else {
            self.leave(r.block, next.step);
        }
    }

    /// Steps of `block` from `from` on are not run.
    fn leave(&mut self, block: BlockId, from: usize) {
        if let Some(Stage::Answered { steps, .. }) = self.exchange_mut(block).map(|e| &mut e.stage)
        {
            for s in steps.iter_mut().skip(from) {
                s.state = StepState::NotRun;
            }
        }
    }

    /// Run nothing more after the step that is running. `false`: nothing
    /// was to follow.
    pub fn run_no_more(&mut self) -> bool {
        let Some(r) = &mut self.run else { return false };
        let (block, step, waits) = (r.block, r.step, r.since.is_none());
        if !r.all && !waits {
            return false;
        }
        r.all = false;
        if waits {
            self.run = None;
            self.leave(block, step);
        } else {
            self.leave(block, step + 1);
        }
        true
    }

    /// The session its command runs in is gone.
    pub fn run_lost(&mut self) {
        let Some(r) = self.run else { return };
        self.set_run(if r.since.is_some() {
            StepState::Failed {
                said: "The session ended".to_owned(),
                ran: None,
            }
        } else {
            StepState::Ready
        });
        self.run = None;
        if r.all {
            self.leave(r.block, r.step + 1);
        }
    }

    /// Something was typed at the prompt: its keys are the shell's.
    pub fn typed(&mut self) {
        self.held = false;
    }

    /// Forget exchanges whose place in the terminal is gone, but for those
    /// a follow-up carries.
    pub fn forget(&mut self, has: impl Fn(BlockId) -> bool) {
        let keep = self.said.len().saturating_sub(CARRIED);
        let mut i = 0;
        self.said.retain(|e| {
            i += 1;
            i > keep || e.work().is_some() || has(e.block)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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

    fn done(text: &str, lines: &[&str]) -> Event {
        Event::Done(Answer {
            text: text.into(),
            commands: lines.iter().map(|l| command(l)).collect(),
        })
    }

    /// A conversation with one question out, as block 7 and request 1.
    fn asked() -> Talk {
        let mut t = Talk::default();
        let mut e = Exchange::new(7, "why?".into(), task("why?"), 0);
        e.start(work(1), "On this Mac".into());
        t.say(e);
        t
    }

    fn answered(lines: &[&str]) -> Talk {
        let mut t = asked();
        assert!(t.on_event(1, done("So.", lines)).is_some());
        t
    }

    fn ran(number: u64, command: &str, exit: i32) -> Ran {
        Ran {
            number,
            command: Some(command.into()),
            output: b"out\r\n".to_vec(),
            exit: Some(exit),
            failed: (exit != 0).then(|| format!("Exit {exit}")),
        }
    }

    fn states(t: &Talk) -> Vec<&StepState> {
        t.opened()
            .expect("open")
            .steps()
            .iter()
            .map(|s| &s.state)
            .collect()
    }

    fn running(t: &mut Talk, step: usize, all: bool) {
        t.run = Some(Run {
            block: 7,
            step,
            on: 1,
            all,
            since: Some(Instant::now()),
        });
        t.set_run(StepState::Running);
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
        assert!(t.on_event(9, done("late", &[])).is_none());
        assert!(t.working());
        assert!(matches!(t.on_event(1, done("now", &[])), Some((_, Ok(())))));
        assert!(t.on_event(1, Event::Failed(AiError::Other)).is_none());
        assert!(!t.working());
    }

    #[test]
    fn stopping_keeps_what_came_and_gives_the_question_back_if_nothing_did() {
        let mut t = asked();
        t.on_event(1, Event::Text("It means".into()));
        let (_, gone) = t.stop(7).expect("stopped");
        assert!(gone.is_none());
        assert!(matches!(&t.opened().expect("open").stage,
            Stage::Answered { text, .. } if text == "It means"));
        let mut t = asked();
        let (_, gone) = t.stop(7).expect("stopped");
        assert_eq!(gone.expect("its question").question, "why?");
        assert!(t.open.is_none() && t.said.is_empty());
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
        let mut t = answered(&["df -h", "rm -rf /srv"]);
        assert_eq!(t.key_runs(), Some(KeyRuns::Step(7, 0)));
        t.choose(true);
        assert_eq!(t.key_runs(), Some(KeyRuns::Step(7, 1)));
        t.exchange_mut(7)
            .expect("it")
            .step_mut(1)
            .expect("step")
            .state = StepState::Confirm("Run?".into());
        assert_eq!(t.key_runs(), None);
        assert!(t.unask());
        assert_eq!(t.key_runs(), Some(KeyRuns::Step(7, 1)));
        assert!(!t.unask());
    }

    #[test]
    fn the_run_key_goes_to_the_newest_thing() {
        let mut t = answered(&["df -h"]);
        t.hint = Some(Hint {
            block: 8,
            failed: Some(ran(3, "nope", 127)),
        });
        assert_eq!(t.key_runs(), Some(KeyRuns::FixHint));
        t.hint = None;
        running(&mut t, 0, false);
        assert_eq!(t.key_runs(), None, "one at a time");
        t.ended(Some(&ran(1, "df -h", 1)));
        assert_eq!(t.key_runs(), Some(KeyRuns::FixStep(7, 0)));
    }

    #[test]
    fn all_run_in_turn_and_stop_at_the_first_that_fails() {
        let mut t = answered(&["uptime", "df -h", "free"]);
        assert!(t.opened().expect("open").can_run_all());
        running(&mut t, 0, true);
        t.ended(Some(&ran(1, "uptime", 0)));
        assert_eq!(t.run.map(|r| (r.step, r.since)), Some((1, None)));
        assert_eq!(states(&t)[1], &StepState::Waiting);
        running(&mut t, 1, true);
        t.ended(Some(&ran(2, "df -h", 1)));
        assert!(t.run.is_none());
        assert!(matches!(states(&t)[1], StepState::Failed { said, .. } if said == "Exit 1"));
        assert_eq!(states(&t)[2], &StepState::NotRun);
    }

    #[test]
    fn escape_lets_the_running_step_end_and_runs_no_more() {
        let mut t = answered(&["uptime", "df -h", "free"]);
        running(&mut t, 0, true);
        assert!(t.run_no_more());
        assert_eq!(states(&t)[0], &StepState::Running);
        assert_eq!(states(&t)[1], &StepState::NotRun);
        t.ended(Some(&ran(1, "uptime", 0)));
        assert!(t.run.is_none());
        assert!(matches!(states(&t)[0], StepState::Ran(_)));
        assert!(!t.run_no_more());
    }

    #[test]
    fn all_run_only_when_none_changes_anything_and_there_are_several() {
        let all = |l: &[&str]| answered(l).opened().expect("open").can_run_all();
        assert!(!all(&["df -h"]));
        assert!(!all(&["df -h", "systemctl restart nginx"]));
        assert!(all(&["df -h", "uptime"]));
    }

    #[test]
    fn without_an_exit_code_a_command_ran_and_is_never_done() {
        let mut quiet = ran(1, "ls", 0);
        quiet.exit = None;
        let took = Duration::from_millis(1200);
        assert_eq!(outcome(Some(&quiet), took), StepState::Ran("Ran".into()));
        assert_eq!(
            outcome(Some(&ran(1, "ls", 0)), took),
            StepState::Ran("Done in 1.2 s".into())
        );
        quiet.failed = Some("Permission denied".into());
        assert!(matches!(outcome(Some(&quiet), took),
            StepState::Failed { said, .. } if said == "Permission denied"));
        assert_eq!(
            outcome(Some(&ran(1, "ls", 130)), took),
            StepState::Ran("Stopped".into())
        );
    }

    #[test]
    fn a_session_that_ends_takes_its_command_with_it() {
        let mut t = answered(&["uptime", "df -h"]);
        running(&mut t, 0, true);
        t.run_lost();
        assert!(matches!(states(&t)[0], StepState::Failed { ran: None, .. }));
        assert_eq!(states(&t)[1], &StepState::NotRun);
        // One that only waited can be tried again.
        let mut t = answered(&["uptime"]);
        t.run = Some(Run {
            block: 7,
            step: 0,
            on: 1,
            all: false,
            since: None,
        });
        t.set_run(StepState::Waiting);
        t.run_lost();
        assert_eq!(states(&t)[0], &StepState::Ready);
    }

    #[test]
    fn a_follow_up_carries_the_last_answers_and_what_ran_since() {
        let mut t = Talk::default();
        assert_eq!(t.since([].iter()).len(), 0);
        let all: Vec<Ran> = (1..=4).map(|n| ran(n, "ls", 0)).collect();
        assert_eq!(t.since(all.iter()).len(), 1, "the last, at first");
        for n in 0..5_u64 {
            let mut e = Exchange::new(n, format!("q{n}"), task("q"), 2);
            e.start(work(n), String::new());
            t.say(e);
            t.on_event(n, done(&format!("a{n}"), &["df -h"]));
        }
        let since = t.since(all.iter());
        assert_eq!(since.iter().map(|r| r.number).collect::<Vec<_>>(), [3, 4]);
        let chips = Chip::all(Some("~/app"), since, None, t.last_question());
        let labels: Vec<_> = chips.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(labels, ["~/app", "After \"q4\"", "Last 2 commands"]);
        let task = t
            .task("and now?", &chips, HostFacts::default())
            .expect("task");
        assert_eq!(task.earlier.len(), CARRIED);
        assert_eq!(task.earlier[0].question.text(), "q2");
        assert!(task.earlier[0].answer.text().contains("df -h"));
        assert_eq!(task.ran.len(), 2);
        assert!(task.folder.is_some());
        let bare = t.task("and now?", &[], HostFacts::default()).expect("task");
        assert!(bare.earlier.is_empty() && bare.ran.is_empty() && bare.folder.is_none());
    }

    #[test]
    fn selected_lines_go_instead_of_the_last_command() {
        let chips = Chip::all(None, vec![ran(1, "ls", 0)], Some("one\ntwo\n".into()), None);
        assert_eq!(chips.len(), 1);
        assert_eq!(chips[0].label, "2 lines selected");
        let failed = Chip::all(None, vec![ran(1, "systemctl restart x", 5)], None, None);
        assert_eq!(failed[0].label, "systemctl restart x, exit 5");
    }

    #[test]
    fn earlier_questions_come_back_and_so_does_what_was_typed() {
        let mut t = Talk::default();
        for q in ["one", "two", "one"] {
            t.remember(q);
        }
        t.ask = Some(Ask::new(1, true, String::new(), vec![]));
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
        more.selection = ready("lines", Source::Selection);
        assert!(t.must_show(&more));
        t.agree(&more);
        assert!(!t.must_show(&more) && !t.must_show(&plain));
        t.another_model();
        assert!(t.must_show(&plain));
    }

    #[test]
    fn a_preview_shows_all_that_goes_with_its_secrets_masked() {
        let mut t = task("why?");
        t.ran = vec![sent(&Ran {
            number: 1,
            command: Some("deploy --token=abcdefgh1234".into()),
            output: b"denied".to_vec(),
            exit: Some(5),
            failed: None,
        })];
        let p = Preview::of(&t, "Anthropic");
        assert_eq!(p.to, "Sends this to Anthropic");
        assert!(p.text.contains("deploy --token=‹secret›"), "{}", p.text);
        assert!(p.text.contains("denied") && p.text.contains("why?"));
        assert!(p.counts.ends_with("· 1 secret masked"), "{}", p.counts);
    }

    #[test]
    fn a_closed_answer_says_what_came_of_it() {
        let mut t = answered(&["sudo systemctl restart nginx"]);
        let came = |t: &Talk| t.opened().expect("open").came_to();
        assert_eq!(came(&t), "1 command, not run");
        running(&mut t, 0, false);
        t.ended(Some(&ran(1, "x", 5)));
        assert_eq!(came(&t), "sudo systemctl restart nginx, exit 5");
        assert_eq!(came(&answered(&[])), "Answered");
    }

    #[test]
    fn an_answer_is_kept_for_follow_ups_after_its_place_is_gone() {
        let mut t = Talk::default();
        for n in 0..5 {
            t.say(Exchange::new(n, "q".into(), task("q"), 0));
        }
        t.forget(|b| b == 0);
        let left: Vec<_> = t.said.iter().map(|e| e.block).collect();
        assert_eq!(left, [0, 2, 3, 4]);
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

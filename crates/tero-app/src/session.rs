//! One terminal tab and its connection lifecycle.
use crate::assist::{Talk, at_prompt};
use crate::net::{ConnectError, Step, Transport};
use iced::Task;
use std::time::Instant;
use tero_core::Lost;
use tero_core::reconnect::{Retry, Stop};
use tero_core::shell::{Ending, ShellEvent, ShellInput};
use tero_term::{BlockId, Options, Output, Select, Terminal};
use tero_ui::components::Presence;
use uuid::Uuid;

pub type SessionId = u64;

/// How text starts that a shell takes as pasted, not typed.
const PASTED: &[u8] = b"\x1b[200~";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Connecting,
    Connected,
    /// Waiting for the user (password / passphrase).
    NeedsInput,
    Failed(String),
    Closed(Ending),
    /// Its connection was lost and is being tried again; the terminal
    /// stays as it was.
    Away(Away),
}

/// A session whose connection was lost, while it is tried again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Away {
    pub retry: Retry,
    /// How it was lost.
    pub lost: Lost,
    pub now: Phase,
}

/// Where tries for a lost connection stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// The next try starts at this moment.
    Waiting(Instant),
    /// A try is under way.
    Trying,
    /// Waiting for you to type a secret.
    AskingYou,
    /// No more tries until you ask.
    Stopped(Stop),
}

impl Away {
    pub fn new(lost: Lost, since: Instant) -> Self {
        Self {
            retry: Retry::new(since),
            lost,
            now: Phase::Trying,
        }
    }

    /// What the foot says, at `now`, about the host named `host`.
    pub fn words(&self, host: &str, now: Instant) -> String {
        match self.now {
            Phase::Waiting(_) if self.retry.local => {
                "No network. Reconnecting when it's back".into()
            }
            Phase::Waiting(at) => {
                let left = at
                    .saturating_duration_since(now)
                    .as_secs_f32()
                    .ceil()
                    .max(1.0);
                format!("Connection lost. Reconnecting in {left:.0} s")
            }
            Phase::Trying => "Reconnecting…".into(),
            Phase::AskingYou => "Enter the password to reconnect.".into(),
            Phase::Stopped(stop) => stop.words(host),
        }
    }
}

impl Status {
    /// The dot shown for this session in tabs, panes and host tiles.
    pub fn presence(&self) -> Presence {
        match self {
            Status::Connecting => Presence::Working,
            Status::NeedsInput => Presence::NeedsYou,
            Status::Connected => Presence::Live,
            Status::Failed(_) => Presence::Failed,
            Status::Closed(_) => Presence::Idle,
            Status::Away(a) => match a.now {
                Phase::Waiting(_) | Phase::Trying => Presence::Working,
                Phase::AskingYou => Presence::NeedsYou,
                Phase::Stopped(_) => Presence::Failed,
            },
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    Connected(Result<Transport, ConnectError>),
    /// A step of connecting started.
    Step(Step),
    /// What the shell of connection number `.0` said: one that was
    /// replaced by a reconnect is no longer heard.
    Shell(u32, ShellEvent),
    Input(Vec<u8>),
    Resize(u16, u16),
    Scroll(i32),
    Select(Select),
    /// Clipboard text to paste (`None`: the clipboard held no text).
    Paste(Option<String>),
    SelectAll,
    /// A screen up (`true`) or down.
    ScrollPage(bool),
    /// The top (`true`) or the live bottom.
    ScrollEdge(bool),
    /// Drop the scrollback and clear the screen, keeping the prompt.
    Clear,
    /// Text size steps from the look's size (0: as set).
    Zoom(Zoom),
    Find(Find),
    /// A block came out this many rows high.
    Measured(BlockId, f32),
}

/// What a session's shell did, for the app to act on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Happened {
    /// A command started.
    Started,
    /// The last of `terminal.ran()` ended.
    Ended,
    /// The bell rang.
    Bell,
    /// A program asks for a notification.
    Notify { title: Option<String>, body: String },
    /// A program asks to put text on the clipboard.
    Copy(String),
    /// A program asked to copy more than Tero takes.
    CopyTooBig,
}

/// A text-size change for one session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zoom {
    In,
    Out,
    Reset,
}

/// The find bar of a session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Find {
    Open,
    Query(String),
    /// The next (`true`) or previous match.
    Step(bool),
    /// The keyboard went to the field (`true`) or back to the terminal.
    Typing(bool),
    Close,
}

/// The find bar's state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Finding {
    pub query: String,
    /// Whether the last search found something (`None`: nothing looked
    /// for yet).
    pub found: Option<bool>,
    /// The field has the keyboard; otherwise the terminal under it has,
    /// with the bar left open on its matches.
    pub typing: bool,
}

/// The text size a session shows: the look's size moved by `steps`
/// points, kept inside the sizes a look allows.
pub fn zoomed(size: u16, steps: i8) -> u16 {
    let range = tero_core::appearance::TerminalLook::FONT_SIZES;
    let moved = i32::from(size) + i32::from(steps);
    moved.clamp(i32::from(*range.start()), i32::from(*range.end())) as u16
}

pub struct Session {
    pub id: SessionId,
    /// The host it is for; `None` is a shell on this computer.
    pub host: Option<Uuid>,
    pub label: String,
    /// Its place among open sessions with the same label, from 1: shown
    /// as "label (n)" while another of them is open.
    pub number: u32,
    pub title: Option<String>,
    pub status: Status,
    pub terminal: Terminal,
    pub link: Option<Transport>,
    pub started: Instant,
    /// The steps of the current connection attempt so far, in order.
    pub steps: Vec<(Step, Instant)>,
    /// This session's entry in the connection log.
    pub log: Option<uuid::Uuid>,
    /// Whether it runs its host's saved tunnels. A local port can be
    /// bound once, so only one open session of a host does: the first.
    pub tunnels: bool,
    /// Text size steps from the look's size, for this session only.
    pub zoom: i8,
    /// The find bar, while open.
    pub find: Option<Finding>,
    /// The questions asked in it, and their answers.
    pub ai: Talk,
    /// What its shell did since the app last looked.
    pub happened: Vec<Happened>,
    /// It signed in at least once: a later loss may be tried again.
    pub signed_in: bool,
    /// Which of its connections is the live one, counted from 1.
    pub generation: u32,
    /// The lines a reconnect left between old output and new.
    pub dividers: Vec<(BlockId, String)>,
    /// When its connection was lost, on the wall clock, while away.
    pub away_since: Option<std::time::SystemTime>,
    /// What happened while it was out of sight.
    pub marks: crate::activity::Marks,
    /// When its shell last sent output.
    pub last_output: Instant,
    /// When the command running now started.
    pub command_started: Option<Instant>,
    /// The pace of its notifications.
    pub notify_gate: crate::notify::Gate,
    /// Text a program asked to copy, waiting for your answer.
    pub copy_ask: Option<String>,
    /// The link under the pointer while ⌘ is held.
    pub link_hover: Option<tero_term::Link>,
    /// The link the terminal's menu opened over.
    pub menu_link: Option<tero_term::Link>,
}

impl Session {
    /// A session named `label`, numbered after the open `others`.
    pub fn new(
        id: SessionId,
        host: Option<Uuid>,
        label: String,
        others: &[Session],
        options: Options,
    ) -> Self {
        let number = next_number(others.iter().filter(|s| s.label == label).map(|s| s.number));
        let tunnels = runs_tunnels(host, others.iter().map(|s| (s.host, s.tunnels)));
        // Its commands are followed whenever its shell reports them.
        let mut terminal = Terminal::new(100, 30, options);
        terminal.watch(true);
        Self {
            id,
            host,
            label,
            number,
            title: None,
            status: Status::Connecting,
            terminal,
            link: None,
            started: Instant::now(),
            log: None,
            steps: Vec::new(),
            tunnels,
            zoom: 0,
            find: None,
            ai: Talk::default(),
            happened: Vec::new(),
            signed_in: false,
            generation: 0,
            dividers: Vec::new(),
            away_since: None,
            marks: crate::activity::Marks::default(),
            last_output: Instant::now(),
            command_started: None,
            notify_gate: crate::notify::Gate::default(),
            copy_ask: None,
            link_hover: None,
            menu_link: None,
        }
    }

    /// Its name among the open `sessions`: the label, numbered while
    /// another open session has the same one: "api · 2".
    pub fn name(&self, sessions: &[Session]) -> String {
        numbered(&self.label, self.number, self.shares_label(sessions))
    }

    /// "· n" while another open session has the same label.
    pub fn tag(&self, sessions: &[Session]) -> Option<String> {
        self.shares_label(sessions)
            .then(|| format!("· {}", self.number))
    }

    fn shares_label(&self, sessions: &[Session]) -> bool {
        sessions
            .iter()
            .any(|s| s.id != self.id && s.label == self.label)
    }

    /// A shell on this computer rather than a server.
    pub fn is_local(&self) -> bool {
        self.host.is_none()
    }

    pub fn is_live(&self) -> bool {
        matches!(self.status, Status::Connected)
    }

    /// Its connection was lost and tries are under way or stopped.
    pub fn is_away(&self) -> bool {
        matches!(self.status, Status::Away(_))
    }

    /// Whether its terminal takes typing when it is the pane in front:
    /// live, and neither the find bar's field nor a question's holding
    /// the keyboard.
    pub fn takes_keys(&self) -> bool {
        self.is_live() && !self.find.as_ref().is_some_and(|f| f.typing) && !self.ai.asking()
    }

    /// The terminal takes the keyboard back from the find bar.
    pub fn give_keys(&mut self) {
        if let Some(f) = &mut self.find {
            f.typing = false;
        }
    }

    /// The connection was lost at `at`: tries begin, the terminal stays.
    pub fn go_away(&mut self, lost: Lost, at: Instant) {
        self.link = None;
        self.copy_ask = None;
        self.terminal.clear_progress();
        self.status = Status::Away(Away::new(lost, at));
    }

    /// A try starts now, keeping the terminal.
    pub fn try_again(&mut self) {
        if let Status::Away(a) = &mut self.status {
            a.now = Phase::Trying;
        }
        self.steps.clear();
    }

    /// Back after a reconnect: the screen is made ready for the new
    /// shell, and `divider` (its block) is left between old and new with
    /// `words`.
    pub fn came_back(&mut self, divider: BlockId, words: String) {
        self.terminal.fresh_shell();
        self.terminal.place_before_cursor(divider);
        self.dividers.push((divider, words));
    }

    /// Reset for a reconnect attempt.
    pub fn restart(&mut self) {
        self.status = Status::Connecting;
        self.link = None;
        self.steps.clear();
        self.started = Instant::now();
    }

    pub fn send(&self, bytes: Vec<u8>) {
        if let Some(link) = &self.link {
            link.send(ShellInput::Data(bytes));
        }
    }

    /// What the terminal reported: answers to the server go out, the rest
    /// is kept for the app.
    fn reported(&mut self, all: Vec<Output>) {
        for out in all {
            match out {
                Output::Write(b) => self.send(b),
                Output::Title(t) => self.title = (!t.is_empty()).then_some(t),
                Output::Bell => self.happened.push(Happened::Bell),
                Output::Notify { title, body } => {
                    self.happened.push(Happened::Notify { title, body })
                }
                Output::Copy(text) => self.happened.push(Happened::Copy(text)),
                Output::CopyTooBig => self.happened.push(Happened::CopyTooBig),
                Output::Started => self.happened.push(Happened::Started),
                Output::Ended => self.happened.push(Happened::Ended),
            }
        }
    }

    /// What is selected: lines of the terminal, or text in an answer.
    pub fn selected(&self) -> Option<String> {
        let picked = || self.ai.picked().map(str::to_owned);
        self.terminal.selection_text().or_else(picked)
    }

    /// Run `line` at its empty prompt. This is the one place that sends a
    /// Return nobody typed, and only a press on Run leads here.
    pub fn run_line(&mut self, line: &str) {
        let reported = self.terminal.sending(line);
        self.reported(reported);
        self.terminal.select(Select::Clear);
        self.terminal.scroll_to_bottom();
        let mut bytes = at_prompt(line);
        bytes.push(b'\r');
        self.send(bytes);
    }

    /// Apply a message to this session. Most are pure state changes; the
    /// file browser may hand back work to run.
    fn on_find(&mut self, f: Find) {
        match f {
            Find::Open => {
                self.ai.unfold(&mut self.terminal);
                self.find.get_or_insert_with(Finding::default).typing = true;
            }
            Find::Typing(typing) => {
                if let Some(f) = &mut self.find {
                    f.typing = typing;
                }
            }
            Find::Query(query) => {
                // Each change looks again from the prompt upward: the
                // newest output that matches is the first shown.
                self.terminal.select(Select::Clear);
                let found = self.terminal.find(&query, false);
                self.find = Some(Finding {
                    found: (!query.is_empty()).then_some(found),
                    query,
                    typing: true,
                });
            }
            Find::Step(forward) => {
                if let Some(f) = &mut self.find {
                    f.found = (!f.query.is_empty()).then(|| self.terminal.find(&f.query, forward));
                }
            }
            Find::Close => {
                self.find = None;
                self.terminal.select(Select::Clear);
                self.terminal.scroll_to_bottom();
            }
        }
    }

    /// Put what AI shows where it belongs, after anything that may have
    /// changed the prompt or the answers.
    pub fn settle_ai(&mut self) {
        let live = self.is_live();
        self.ai.settle(self.id, live, &mut self.terminal);
    }

    pub fn apply(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::Connected(Ok(link)) => {
                link.send(ShellInput::Resize {
                    cols: self.terminal.columns() as u32,
                    rows: self.terminal.lines() as u32,
                });
                self.link = Some(link);
                self.generation += 1;
                self.signed_in = true;
                self.status = Status::Connected;
            }
            // While away, the app decides what a failed try leads to.
            Message::Connected(Err(_)) if matches!(self.status, Status::Away(_)) => {}
            Message::Connected(Err(
                ConnectError::NeedPassword(_) | ConnectError::NeedPassphrase(_),
            )) => {
                self.status = Status::NeedsInput;
            }
            Message::Connected(Err(ConnectError::Failed(e) | ConnectError::Refused(e))) => {
                self.status = Status::Failed(e);
            }
            Message::Connected(Err(ConnectError::Cancelled)) => {
                self.status = Status::Failed("Cancelled".into());
            }
            Message::Shell(n, _) if n != self.generation => {}
            Message::Shell(_, ShellEvent::Output(bytes)) => {
                let reported = self.terminal.feed(&bytes);
                self.reported(reported);
            }
            Message::Shell(_, ShellEvent::Ended(ending)) => {
                self.copy_ask = None;
                self.status = Status::Closed(ending);
                self.link = None;
            }
            Message::Input(bytes) => {
                self.ai.typed();
                // Return runs what is typed; inside pasted text it doesn't.
                if bytes.contains(&b'\r') && !bytes.starts_with(PASTED) {
                    let reported = self.terminal.entered();
                    self.reported(reported);
                }
                self.terminal.select(Select::Clear);
                self.terminal.scroll_to_bottom();
                self.send(bytes);
            }
            Message::Resize(cols, rows) => {
                if self.terminal.resize(cols, rows)
                    && let Some(link) = &self.link
                {
                    link.send(ShellInput::Resize {
                        cols: cols as u32,
                        rows: rows as u32,
                    });
                }
            }
            Message::Scroll(lines) => self.terminal.scroll(lines),
            Message::Paste(Some(text)) => {
                let bytes = self.terminal.paste_bytes(&text);
                return self.apply(Message::Input(bytes));
            }
            Message::Paste(None) => {}
            Message::SelectAll => self.terminal.select_all(),
            Message::ScrollPage(up) => {
                // A screen less a line, so one line stays in view to read on from.
                let page = i32::from(self.terminal.lines().saturating_sub(1).max(1));
                self.terminal.scroll(if up { page } else { -page });
            }
            Message::ScrollEdge(true) => self.terminal.scroll_to_top(),
            Message::ScrollEdge(false) => self.terminal.scroll_to_bottom(),
            Message::Clear => self.terminal.clear_scrollback(),
            Message::Zoom(z) => {
                self.zoom = match z {
                    Zoom::In => self.zoom.saturating_add(1),
                    Zoom::Out => self.zoom.saturating_sub(1),
                    Zoom::Reset => 0,
                }
            }
            Message::Find(f) => self.on_find(f),
            Message::Measured(block, rows) => self.terminal.set_block_rows(block, rows),
            Message::Select(change) => {
                // A press in the terminal gives it the keyboard back.
                if matches!(change, Select::Start { .. }) {
                    self.give_keys();
                }
                self.terminal.select(change);
            }
            Message::Step(step) => {
                if self.steps.last().map(|(s, _)| s) != Some(&step) {
                    self.steps.push((step, Instant::now()));
                }
            }
        }
        Task::none()
    }
}

/// The smallest number from 1 that no open session of the same label has.
pub fn next_number(taken: impl Iterator<Item = u32>) -> u32 {
    let mut taken: Vec<u32> = taken.collect();
    taken.sort_unstable();
    taken.dedup();
    let mut n = 1;
    for t in taken {
        if t == n {
            n += 1;
        } else if t > n {
            break;
        }
    }
    n
}

/// `label`, or "label (n)" when another open session shares it.
pub fn numbered(label: &str, number: u32, shared: bool) -> String {
    if shared {
        format!("{label} · {number}")
    } else {
        label.to_owned()
    }
}

/// Whether a new session for `host` runs the host's saved tunnels, given
/// each open session's host and whether it runs them: only when it is for
/// a host and no open session of that host already does.
fn runs_tunnels(host: Option<Uuid>, open: impl Iterator<Item = (Option<Uuid>, bool)>) -> bool {
    host.is_some() && !open.into_iter().any(|(h, runs)| runs && h == host)
}

#[cfg(test)]
mod tests {
    use super::{next_number, numbered, runs_tunnels};
    use uuid::Uuid;

    #[test]
    fn only_the_first_open_session_of_a_host_runs_its_tunnels() {
        let (a, b) = (Some(Uuid::from_u128(1)), Some(Uuid::from_u128(2)));
        assert!(runs_tunnels(a, [].into_iter()));
        // A second session of the same host would bind the same ports.
        assert!(!runs_tunnels(a, [(a, true)].into_iter()));
        // Another host's tunnels are no reason to skip.
        assert!(runs_tunnels(a, [(b, true)].into_iter()));
        // The one that ran them was closed: the next session takes over.
        assert!(runs_tunnels(a, [(a, false)].into_iter()));
        // A local shell has no tunnels.
        assert!(!runs_tunnels(None, [].into_iter()));
    }

    #[test]
    fn a_new_session_takes_the_lowest_free_number() {
        assert_eq!(next_number([].into_iter()), 1);
        assert_eq!(next_number([1, 2].into_iter()), 3);
        // The first was closed: its number is free again.
        assert_eq!(next_number([2, 3].into_iter()), 1);
        assert_eq!(next_number([3, 1].into_iter()), 2);
    }

    #[test]
    fn only_sessions_that_share_a_label_show_their_number() {
        assert_eq!(numbered("api-prod-01", 1, false), "api-prod-01");
        assert_eq!(numbered("api-prod-01", 2, true), "api-prod-01 · 2");
    }
}

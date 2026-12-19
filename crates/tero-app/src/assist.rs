//! AI in one session: the block docked under its terminal, from the
//! request to its answer. State only: `app/ai.rs` runs the model and
//! `screen/ai.rs` draws it. Rules: docs/design/ai-v0.2.md.
use crate::session::Session;
use iced::task::Handle;
use std::time::{Duration, Instant};
use tero_ai::{AiError, AiPolicy, Answer, Event, Task, TaskKind, danger};
use tero_core::safe::Lookup;
use uuid::Uuid;

/// How long an answer shows before Return acts on it, so a Return
/// pressed while waiting never takes an answer nobody has read.
pub const READ_FIRST: Duration = Duration::from_millis(500);

/// Whether a session may use AI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    /// AI is switched off: none of it shows.
    Off,
    /// Its host is set to never send: shown, and never pressable.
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

/// What a block is about.
#[derive(Debug)]
pub enum About {
    /// A command asked for in words.
    Ask { words: String },
    /// Output explained, or a failure looked into.
    Output {
        chip: Chip,
        /// Said when the text was cut to fit.
        cut: Option<String>,
        task: Box<Task>,
    },
}

/// The chip after an Explain or Fix request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Chip {
    Command(String),
    /// "4 lines of output".
    Selected(String),
}

/// A command a model suggested, rated by Tero's rules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    pub why: Option<String>,
    pub line: String,
    pub note: String,
    pub danger: danger::Verdict,
}

#[derive(Debug)]
pub enum Stage {
    /// Writing the request (Ask).
    Typing,
    /// The model is working; `text` is the answer so far.
    Working {
        text: String,
        last: Instant,
        work: Work,
    },
    Suggested {
        command: Suggestion,
        since: Instant,
    },
    Explained(String),
    Failed(AiError),
    /// The session closed before the answer came.
    Closed,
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
    pub bytes: usize,
    pub masked: usize,
}

impl Sent {
    pub fn of(task: &Task) -> Self {
        Self {
            kind: task.kind(),
            bytes: task.len(),
            masked: task.masked(),
        }
    }
}

#[derive(Debug)]
pub struct Block {
    pub about: About,
    pub stage: Stage,
    /// The block has the keyboard, not the terminal above it.
    pub keyboard: bool,
}

impl Block {
    pub fn ask() -> Self {
        Self {
            about: About::Ask {
                words: String::new(),
            },
            stage: Stage::Typing,
            keyboard: true,
        }
    }

    pub fn about(chip: Chip, cut: Option<String>, task: Task, work: Work) -> Self {
        Self {
            about: About::Output {
                chip,
                cut,
                task: Box::new(task),
            },
            stage: Stage::Typing,
            keyboard: true,
        }
        .working(work)
    }

    pub fn kind(&self) -> TaskKind {
        match &self.about {
            About::Ask { .. } => TaskKind::Ask,
            About::Output { task, .. } => task.kind(),
        }
    }

    /// Whether its field is on screen.
    pub fn has_field(&self) -> bool {
        self.kind() == TaskKind::Ask && matches!(self.stage, Stage::Typing | Stage::Failed(_))
    }

    /// The request out now, if one is.
    pub fn work(&self) -> Option<&Work> {
        match &self.stage {
            Stage::Working { work, .. } => Some(work),
            _ => None,
        }
    }

    pub fn working(mut self, work: Work) -> Self {
        self.start(work);
        self
    }

    pub fn start(&mut self, work: Work) {
        self.keyboard = true;
        self.stage = Stage::Working {
            text: String::new(),
            last: Instant::now(),
            work,
        };
    }

    /// Takes what request `run` brought. Returns how it ended, when it
    /// has.
    pub fn on_event(&mut self, run: u64, event: Event) -> Option<Result<(), AiError>> {
        let kind = self.kind();
        let Stage::Working { text, last, work } = &mut self.stage else {
            return None;
        };
        if work.run != run {
            return None;
        }
        match event {
            Event::Started => None,
            Event::Text(t) => {
                *text = match kind {
                    TaskKind::Explain => t,
                    // The command shows only when it is whole and rated.
                    TaskKind::Fix => tero_ai::fix_so_far(&t).to_owned(),
                    TaskKind::Ask => String::new(),
                };
                *last = Instant::now();
                None
            }
            Event::Done(Answer::Explanation { text }) => {
                self.stage = Stage::Explained(text);
                Some(Ok(()))
            }
            Event::Done(Answer::Command {
                why,
                line,
                note,
                danger,
            }) => {
                self.stage = Stage::Suggested {
                    command: Suggestion {
                        why,
                        line,
                        note,
                        danger,
                    },
                    since: Instant::now(),
                };
                Some(Ok(()))
            }
            Event::Failed(e) => {
                self.stage = Stage::Failed(e);
                Some(Err(e))
            }
        }
    }

    /// Stops the model. Ask goes back to its words and an explanation
    /// keeps what came; `false`: nothing is left to show.
    pub fn stop(&mut self) -> bool {
        let kind = self.kind();
        let Stage::Working { text, .. } = &mut self.stage else {
            return true;
        };
        self.stage = match (kind, std::mem::take(text)) {
            (TaskKind::Ask, _) => Stage::Typing,
            (TaskKind::Explain, t) if !t.trim().is_empty() => Stage::Explained(t),
            _ => return false,
        };
        true
    }

    /// The session ended: a request out is given up, an answer stays, and
    /// a field with nowhere to put a command goes.
    pub fn session_closed(mut self) -> Option<Self> {
        self.keyboard = false;
        match &self.stage {
            _ if self.has_field() => None,
            Stage::Working { .. } if self.kind() == TaskKind::Ask => None,
            Stage::Working { .. } => {
                self.stage = Stage::Closed;
                Some(self)
            }
            _ => Some(self),
        }
    }

    /// The suggested command.
    pub fn command(&self) -> Option<&Suggestion> {
        match &self.stage {
            Stage::Suggested { command, .. } => Some(command),
            _ => None,
        }
    }

    /// The command Return puts at the prompt: one that has shown long
    /// enough to be read by `now`, and never one that can't be undone,
    /// which takes a press on its button.
    pub fn on_return(&self, now: Instant) -> Option<&Suggestion> {
        match &self.stage {
            Stage::Suggested { command, since }
                if command.danger.level != danger::Level::Danger
                    && now.saturating_duration_since(*since) >= READ_FIRST =>
            {
                Some(command)
            }
            _ => None,
        }
    }

    /// What Copy copies.
    pub fn copied(&self) -> Option<&str> {
        match &self.stage {
            Stage::Suggested { command, .. } => Some(&command.line),
            Stage::Explained(text) => Some(text),
            _ => None,
        }
    }
}

/// Whether a command can go to the session's prompt now, or why not.
pub fn prompt_open(s: &Session) -> Result<(), &'static str> {
    if !s.is_live() {
        Err("This session has ended")
    } else if s.terminal.full_screen() {
        Err("A full-screen program is open. Close it first")
    } else {
        Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;
    use tero_ai::{HostFacts, Source, prepare};
    use tero_core::{Host, Safe};

    fn work(run: u64) -> Work {
        let (_, handle) = iced::Task::<()>::none().abortable();
        let sent = Sent {
            kind: TaskKind::Ask,
            bytes: 0,
            masked: 0,
        };
        Work::new(run, sent, handle)
    }

    fn output(fix: bool) -> Block {
        let text = prepare("x: not found", Source::Output, AiPolicy::Allow).expect("prepared");
        let host = HostFacts::default();
        let task = if fix {
            Task::Fix {
                command: None,
                output: text,
                exit: None,
                host,
            }
        } else {
            Task::Explain { text, host }
        };
        Block::about(Chip::Selected("1 line".into()), None, task, work(1))
    }

    fn command(line: &str) -> Event {
        Event::Done(Answer::Command {
            why: None,
            line: line.into(),
            note: "n".into(),
            danger: danger::classify(line),
        })
    }

    #[test]
    fn nothing_a_model_writes_presses_return() {
        for line in ["ls\r", "ls\n", "ls\r\n", "\x03ls\x04", "ls\u{85}"] {
            assert_eq!(at_prompt(line), b"ls", "{line:?}");
        }
        assert_eq!(at_prompt("echo é"), "echo é".as_bytes());
    }

    #[test]
    fn return_waits_for_the_answer_to_be_read_and_never_takes_a_dangerous_one() {
        let mut b = Block::ask().working(work(1));
        b.on_event(1, command("df -h"));
        let now = Instant::now();
        assert!(b.on_return(now).is_none(), "it has only just come");
        assert!(b.on_return(now + READ_FIRST).is_some());
        let mut b = Block::ask().working(work(1));
        b.on_event(1, command("rm -rf /srv"));
        assert!(b.on_return(now + READ_FIRST * 10).is_none());
        assert!(b.command().is_some(), "its button still offers it");
    }

    #[test]
    fn pieces_of_an_earlier_request_are_ignored() {
        let mut b = Block::ask().working(work(2));
        assert_eq!(b.on_event(1, command("ls")), None);
        assert!(b.work().is_some());
        assert_eq!(b.on_event(2, command("ls")), Some(Ok(())));
        // And nothing comes after the end.
        assert_eq!(b.on_event(2, Event::Failed(AiError::Other)), None);
        assert!(b.command().is_some());
    }

    #[test]
    fn a_fix_shows_why_while_it_streams_and_never_half_a_command() {
        let mut b = output(true);
        b.on_event(1, Event::Text("The unit is misspelled.\nsudo rm".into()));
        let Stage::Working { text, .. } = &b.stage else {
            panic!("working")
        };
        assert_eq!(text, "The unit is misspelled.");
    }

    #[test]
    fn stopping_keeps_what_is_worth_keeping() {
        let mut ask = Block::ask().working(work(1));
        assert!(ask.stop());
        assert!(matches!(ask.stage, Stage::Typing), "back to the words");
        let mut explain = output(false);
        explain.on_event(1, Event::Text("It means".into()));
        assert!(explain.stop());
        assert!(matches!(&explain.stage, Stage::Explained(t) if t == "It means"));
        assert!(!output(false).stop(), "nothing had come");
        let mut fix = output(true);
        fix.on_event(1, Event::Text("Why".into()));
        assert!(!fix.stop(), "a fix without its command is no fix");
    }

    #[test]
    fn a_session_that_ends_gives_up_the_request_and_keeps_an_answer() {
        let closed = output(true).session_closed().expect("says so");
        assert!(matches!(closed.stage, Stage::Closed));
        assert!(closed.work().is_none(), "the model is stopped");
        assert!(Block::ask().session_closed().is_none());
        assert!(Block::ask().working(work(1)).session_closed().is_none());
        let mut answered = output(false);
        answered.on_event(
            1,
            Event::Done(Answer::Explanation {
                text: "It means".into(),
            }),
        );
        assert!(answered.session_closed().is_some());
    }

    #[test]
    fn a_failed_ask_keeps_its_field_to_reword() {
        let mut b = Block::ask().working(work(1));
        assert!(!b.has_field());
        b.on_event(1, Event::Failed(AiError::Refused));
        assert!(b.has_field());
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

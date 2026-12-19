//! Tero's AI layer, with no UI: what may leave this computer and in what
//! form ([`context`], [`clean`], [`mask`]), how a suggested command is
//! rated ([`danger`]), what the model is told ([`prompt`]) and how its
//! answer is read ([`parse`]), and the providers that run a model
//! ([`provider`]). [`run`] ties them together into one stream of
//! [`Event`]s. The plan and its rules: docs/design/ai-v0.2.md.
//!
//! The rules this crate keeps, each tested:
//! - Nothing a model writes runs by itself: an answer is text, and this
//!   crate has no way to press Enter.
//! - Only a [`context::Prepared`] reaches a prompt, and only
//!   [`context::prepare`] makes one: cleaned, masked, and refused for a
//!   host set to never send.
//! - The danger rating comes from [`danger::classify`], never from the
//!   model.
//! - Server text is fenced as data in every prompt.

pub mod audit;
pub mod clean;
pub mod context;
pub mod danger;
pub mod mask;
pub mod parse;
pub mod prompt;
pub mod provider;
mod run;

pub use context::{AiPolicy, Blocked, Prepared, Source, prepare};
pub use provider::{Availability, CancelToken, Provider, ProviderKind};
pub use run::run;

/// What the person asked, and all that goes with it. Every text in it is
/// [`Prepared`]: nothing else reaches a model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub kind: TaskKind,
    /// The question, in the person's words or a button's.
    pub words: Prepared,
    /// The lines it is about, when some were selected.
    pub selection: Option<Prepared>,
    /// Commands that ran, oldest first. A fix is about the last.
    pub ran: Vec<Ran>,
    /// Questions answered before in this session, oldest first.
    pub earlier: Vec<Exchange>,
    /// The folder the shell is in.
    pub folder: Option<Prepared>,
    pub host: HostFacts,
}

/// A command that ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ran {
    pub command: Option<Prepared>,
    pub output: Option<Prepared>,
    pub exit: Option<i32>,
}

/// An earlier question and its answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exchange {
    pub question: Prepared,
    pub answer: Prepared,
}

/// How many earlier exchanges a question carries.
pub const CARRIED: usize = 3;

/// The least that is kept of a text when it must be cut to fit.
const LEAST: usize = 1024;

impl Task {
    /// A question with nothing but the host to go with it.
    pub fn new(kind: TaskKind, words: Prepared, host: HostFacts) -> Self {
        Self {
            kind,
            words,
            selection: None,
            ran: Vec::new(),
            earlier: Vec::new(),
            folder: None,
            host,
        }
    }

    /// Every text it sends.
    fn texts(&self) -> impl Iterator<Item = &Prepared> {
        let ran = self.ran.iter().flat_map(|r| [&r.command, &r.output]);
        std::iter::once(&self.words)
            .chain(&self.selection)
            .chain(&self.folder)
            .chain(ran.flatten())
            .chain(self.earlier.iter().flat_map(|e| [&e.question, &e.answer]))
    }

    /// Secrets masked across everything it sends.
    pub fn masked(&self) -> usize {
        self.texts().map(Prepared::masked).sum()
    }

    /// Bytes of text it sends.
    pub fn len(&self) -> usize {
        self.texts().map(Prepared::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Made to fit `room` bytes: the oldest exchanges go first, then the
    /// oldest commands, then the start of the longest text left. The
    /// question is never touched.
    pub fn fit(mut self, room: usize) -> Self {
        while self.len() > room {
            if !self.earlier.is_empty() {
                self.earlier.remove(0);
            } else if self.ran.len() > 1 {
                self.ran.remove(0);
            } else {
                let over = self.len() - room;
                let outputs = self.ran.iter_mut().filter_map(|r| r.output.as_mut());
                let longest = outputs.chain(&mut self.selection).max_by_key(|p| p.len());
                match longest {
                    Some(p) if p.len() > LEAST => {
                        p.keep_end(p.len().saturating_sub(over).max(LEAST));
                    }
                    _ => break,
                }
            }
        }
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskKind {
    Explain,
    Fix,
    Ask,
}

/// What Tero knows about the host from the session itself. A model never
/// fills these in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HostFacts {
    /// The name the person gave the host, shown in the fence.
    pub label: String,
    /// The system seen at sign-in, such as "Ubuntu 24.04".
    pub os: Option<String>,
    /// The remote login shell, such as "bash", when known.
    pub shell: Option<String>,
    /// Other saved hosts the question names.
    pub named: Vec<String>,
}

/// One step of a running task, in order: `Started`, any number of `Text`,
/// then `Done` or `Failed`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Started,
    /// The answer so far, whole (not a piece to append).
    Text(String),
    Done(Answer),
    Failed(AiError),
}

/// A finished answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// Its Markdown, without the commands below.
    pub text: String,
    /// The commands it suggests, in order. Each is one line with nothing
    /// hidden in it; none is ever run by this crate.
    pub commands: Vec<Command>,
}

/// A command an answer suggests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub line: String,
    /// The other host it is for, as the question named it.
    pub host: Option<String>,
    pub danger: danger::Verdict,
}

/// Why a task did not finish. Each has one fixed sentence for the UI
/// ([`AiError::words`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AiError {
    #[error("This model isn't available right now.")]
    Unavailable,
    #[error("Can't reach the model. Check the connection or the server address.")]
    Offline,
    #[error("The model's service refused the key. Check it in Settings › AI.")]
    Auth,
    #[error("The service has no such model or address. Check them in Settings › AI.")]
    NotFound,
    #[error("The service isn't taking more requests now. Check your plan, or try again later.")]
    Limit,
    #[error("The model took too long. Try again.")]
    Slow,
    #[error("The model didn't answer. Try rewording.")]
    Refused,
    #[error("This is too long to send. Select less and try again.")]
    TooLong,
    #[error("Stopped.")]
    Cancelled,
    #[error("Something went wrong with the model. Try again.")]
    Other,
}

impl AiError {
    /// In a few words, beside Settings' test of the model: the rows
    /// around it are where it is put right.
    pub fn short(self) -> &'static str {
        match self {
            AiError::Unavailable => "Not available",
            AiError::Offline => "Can't reach it",
            AiError::Auth => "Key refused",
            AiError::NotFound => "No such model or address",
            AiError::Limit => "Over its limit",
            AiError::Slow => "Took too long",
            AiError::Refused => "Didn't answer",
            AiError::TooLong => "Too long to send",
            AiError::Cancelled => "Stopped",
            AiError::Other => "Something went wrong",
        }
    }

    /// The sentence shown for it under a request of `kind`.
    pub fn words(self, kind: TaskKind) -> String {
        match (self, kind) {
            (AiError::Refused, TaskKind::Explain) => {
                "The model didn't explain this. Try other lines.".to_owned()
            }
            (AiError::Refused, TaskKind::Fix) => "The model didn't find a fix.".to_owned(),
            (AiError::TooLong, TaskKind::Ask) => {
                "That's more than the model can read at once. Use fewer words.".to_owned()
            }
            _ => self.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> Prepared {
        prepare(s, Source::Output, AiPolicy::Allow).expect("prepared")
    }

    #[test]
    fn what_is_too_long_loses_its_oldest_first_and_never_the_question() {
        let long = "x1 y2\n".repeat(100);
        let mut task = Task::new(TaskKind::Ask, p("why is it slow?"), HostFacts::default());
        for i in 0..3 {
            task.earlier.push(Exchange {
                question: p(&format!("question {i}")),
                answer: p(&long),
            });
        }
        let ran = |c: &str, out: &str| Ran {
            command: Some(p(c)),
            output: Some(p(out)),
            exit: Some(1),
        };
        task.ran = vec![
            ran("old", &long),
            ran("new", &format!("{}\n", "z3 w4 ".repeat(8)).repeat(119)),
        ];
        let whole = task.clone().fit(usize::MAX);
        assert_eq!(whole, task);
        let some = task.clone().fit(task.len() - 100);
        assert_eq!(some.earlier.len(), 2);
        assert_eq!(some.earlier[0].question.text(), "question 1");
        let least = task.fit(1500);
        assert!(least.earlier.is_empty() && least.ran.len() == 1);
        assert!(least.len() <= 1500, "{}", least.len());
        assert_eq!(
            least.ran[0].command.as_ref().map(Prepared::text),
            Some("new")
        );
        assert_eq!(least.words.text(), "why is it slow?");
        assert!(
            least.ran[0]
                .output
                .as_ref()
                .is_some_and(|o| o.lines_left_out() > 0)
        );
    }
}

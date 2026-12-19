//! Tero's AI layer, with no UI: what may leave this computer and in what
//! form ([`context`], [`clean`], [`mask`]), how a suggested command is
//! rated ([`danger`]), what the model is told ([`prompt`]) and how its
//! answer is read ([`parse`]), and the providers that run a model
//! ([`provider`]). [`run`] ties them together into one stream of
//! [`Event`]s. The plan and its rules: docs/design/ai-v0.3.md
//! and docs/design/ai-thread.md.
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
pub mod thread;

pub use context::{AiPolicy, Blocked, Prepared, Source, prepare};
pub use provider::{Availability, CancelToken, Provider, ProviderKind};
pub use run::run;
pub use thread::{Part, Ran, Sight, Thread, Turn, TurnId};

use std::borrow::Cow;

/// What a model is asked: all that happened in the session, ending in
/// the question. Every text in it is [`Prepared`]: nothing else reaches a
/// model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub kind: TaskKind,
    pub thread: Thread,
    /// The folder the shell is in.
    pub folder: Option<Prepared>,
    pub host: HostFacts,
}

impl Task {
    /// A question with nothing but the host to go with it.
    pub fn new(kind: TaskKind, words: Prepared, host: HostFacts) -> Self {
        let mut thread = Thread::default();
        thread.push(Turn::Asked {
            words,
            lines: Part::None,
        });
        Self {
            kind,
            thread,
            folder: None,
            host,
        }
    }

    /// Every text it sends.
    fn texts(&self) -> impl Iterator<Item = &Prepared> {
        self.folder
            .iter()
            .chain(self.thread.turns().flat_map(Turn::texts))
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

    /// Made to fit `room` bytes, as [`Thread::fit`] says.
    pub fn fit(mut self, room: usize) -> Self {
        let folder = self.folder.as_ref().map_or(0, Prepared::len);
        if let Cow::Owned(cut) = self.thread.fit(room.saturating_sub(folder)) {
            self.thread = cut;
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
    /// What the command an answer gave printed, and the step after it.
    Next,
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
    /// Its Markdown, without the command below.
    pub text: String,
    /// The next step it suggests: one line with nothing hidden in it,
    /// never run by this crate.
    pub command: Option<Command>,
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

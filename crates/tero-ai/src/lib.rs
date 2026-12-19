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

/// What the person asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Task {
    /// What a selection of output or a command means.
    Explain { text: Prepared, host: HostFacts },
    /// A command for one that failed, from its output.
    Fix {
        /// The command, when the shell reported it; otherwise it is in
        /// `output`, with the prompt it was typed at.
        command: Option<Prepared>,
        output: Prepared,
        exit: Option<i32>,
        host: HostFacts,
    },
    /// Plain words in, one command out.
    Ask { words: Prepared, host: HostFacts },
}

impl Task {
    pub fn kind(&self) -> TaskKind {
        match self {
            Task::Explain { .. } => TaskKind::Explain,
            Task::Fix { .. } => TaskKind::Fix,
            Task::Ask { .. } => TaskKind::Ask,
        }
    }

    pub fn host(&self) -> &HostFacts {
        match self {
            Task::Explain { host, .. } | Task::Fix { host, .. } | Task::Ask { host, .. } => host,
        }
    }

    /// Secrets masked across everything the task sends.
    pub fn masked(&self) -> usize {
        match self {
            Task::Explain { text, .. } => text.masked(),
            Task::Fix {
                command, output, ..
            } => command.as_ref().map_or(0, Prepared::masked) + output.masked(),
            Task::Ask { words, .. } => words.masked(),
        }
    }

    /// Bytes of the person's text it sends.
    pub fn len(&self) -> usize {
        match self {
            Task::Explain { text, .. } => text.len(),
            Task::Fix {
                command, output, ..
            } => command.as_ref().map_or(0, Prepared::len) + output.len(),
            Task::Ask { words, .. } => words.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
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
pub enum Answer {
    Explanation {
        text: String,
    },
    /// A command to place at the prompt, typed but never entered.
    Command {
        /// Why the command before it failed (a fix only).
        why: Option<String>,
        line: String,
        note: String,
        danger: danger::Verdict,
    },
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
    #[error("The model didn't return a command. Try rewording.")]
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
                "The model didn't explain this. Try a different selection.".to_owned()
            }
            (AiError::Refused, TaskKind::Fix) => {
                "The model didn't find a fix. Try Explain on the output instead.".to_owned()
            }
            (AiError::TooLong, TaskKind::Ask) => {
                "That's more than the model can read at once. Use fewer words.".to_owned()
            }
            _ => self.to_string(),
        }
    }
}

/// What a fix has said so far, for showing while it streams: why the
/// command failed, which comes before the command itself.
pub fn fix_so_far(text: &str) -> &str {
    text.trim_start().lines().next().unwrap_or_default()
}

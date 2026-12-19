//! A provider that answers from a script: for tests, the gallery and
//! screenshots. It never reaches a model.

use super::{Availability, Provider, ProviderKind};
use crate::AiError;
use crate::prompt::Prompt;
use futures::StreamExt;
use futures::stream::{self, BoxStream};
use std::sync::Mutex;
use std::time::Duration;

/// What the fake does when asked.
#[derive(Debug, Clone)]
pub enum Script {
    /// Sends `pieces` one after another, `gap` apart.
    Answer { pieces: Vec<String>, gap: Duration },
    /// Sends `pieces`, then fails with `error`.
    Fail { pieces: Vec<String>, error: AiError },
    /// Sends what the function makes of the prompt, word by word.
    By {
        answer: fn(&Prompt) -> String,
        gap: Duration,
    },
    /// Never sends anything (to test timeouts).
    Silent,
}

pub struct Fake {
    kind: ProviderKind,
    availability: Availability,
    script: Script,
    /// Every prompt it was given, to check what was sent.
    pub prompts: Mutex<Vec<Prompt>>,
}

fn words(text: &str) -> Vec<String> {
    text.split_inclusive(' ').map(str::to_string).collect()
}

impl Fake {
    pub fn new(script: Script) -> Self {
        Self {
            kind: ProviderKind::OnDevice,
            availability: Availability::Ready,
            script,
            prompts: Mutex::new(Vec::new()),
        }
    }

    /// Answers `text` split into words, at once.
    pub fn answering(text: &str) -> Self {
        Self::new(Script::Answer {
            pieces: words(text),
            gap: Duration::ZERO,
        })
    }

    pub fn kind(mut self, kind: ProviderKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn unavailable(mut self, why: super::Unready) -> Self {
        self.availability = Availability::Unavailable(why);
        self
    }
}

#[async_trait::async_trait]
impl Provider for Fake {
    fn kind(&self) -> ProviderKind {
        self.kind
    }

    async fn availability(&self) -> Availability {
        self.availability
    }

    fn generate(&self, prompt: Prompt) -> BoxStream<'static, Result<String, AiError>> {
        let asked = prompt.clone();
        self.prompts
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(prompt);
        let script = match self.script.clone() {
            Script::By { answer, gap } => Script::Answer {
                pieces: words(&answer(&asked)),
                gap,
            },
            other => other,
        };
        match script {
            Script::Answer { pieces, gap } => stream::iter(pieces)
                .then(move |p| async move {
                    if !gap.is_zero() {
                        tokio::time::sleep(gap).await;
                    }
                    Ok(p)
                })
                .boxed(),
            Script::Fail { pieces, error } => stream::iter(pieces.into_iter().map(Ok))
                .chain(stream::once(async move { Err(error) }))
                .boxed(),
            Script::By { .. } | Script::Silent => stream::pending().boxed(),
        }
    }
}

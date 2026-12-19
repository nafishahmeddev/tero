//! The models Tero can use. A provider turns a [`Prompt`] into a stream of
//! text; everything else (what is sent, how the answer is read and rated)
//! is [`crate::run`]'s, so every provider keeps the same rules.

pub mod address;
mod anthropic;
pub mod fake;
mod http;
#[cfg(target_os = "macos")]
pub mod on_device;
mod openai;
mod sse;

use crate::AiError;
use crate::prompt::Prompt;
use futures::stream::BoxStream;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    /// The system's own model, on this computer.
    OnDevice,
    /// An OpenAI-compatible server on this computer or network.
    LocalServer,
    Anthropic,
    /// An OpenAI-compatible service in the cloud.
    CloudCompatible,
}

impl ProviderKind {
    /// Bytes of text a question may carry, so that it and its answer fit
    /// the smallest model of the kind.
    pub fn room(self) -> usize {
        match self {
            ProviderKind::OnDevice => 6 * 1024,
            ProviderKind::LocalServer => 16 * 1024,
            ProviderKind::Anthropic | ProviderKind::CloudCompatible => 64 * 1024,
        }
    }

    /// Whether text leaves this computer (the send preview is shown).
    pub fn is_cloud(self) -> bool {
        matches!(
            self,
            ProviderKind::Anthropic | ProviderKind::CloudCompatible
        )
    }

    /// How long to wait for the first text, and for the whole answer.
    pub fn timeouts(self) -> (Duration, Duration) {
        match self {
            ProviderKind::OnDevice => (Duration::from_secs(5), Duration::from_secs(30)),
            ProviderKind::LocalServer => (Duration::from_secs(15), Duration::from_secs(60)),
            ProviderKind::Anthropic | ProviderKind::CloudCompatible => {
                (Duration::from_secs(20), Duration::from_secs(60))
            }
        }
    }
}

/// Whether a provider can answer now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Availability {
    Ready,
    Unavailable(Unready),
}

/// Why a provider cannot answer, each shown in Settings › AI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unready {
    /// This computer cannot run the system model.
    NotSupported,
    /// The system's AI is turned off in its settings.
    TurnedOff,
    /// The system model is on but not set up yet: downloading, or
    /// waiting for something only the system's settings can say.
    Preparing,
    /// The system says no, and gives no reason Tero knows.
    Unknown,
    /// No key, or no server address, is set.
    NotSetUp,
    /// The server or service did not answer.
    Unreachable,
}

/// Stops a running task. Cheap to clone; every clone stops the same task.
#[derive(Debug, Clone, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Whether this kind of computer can have a model of its own. Whether it
/// has one is [`Provider::availability`]'s to say.
pub const HAS_SYSTEM_MODEL: bool = cfg!(all(target_os = "macos", target_arch = "aarch64"));

/// The model AI uses on this computer: the system's own, where there is
/// one. Making it loads nothing; the first question to it does.
pub fn system() -> Arc<dyn Provider> {
    #[cfg(target_os = "macos")]
    return Arc::new(on_device::OnDevice);
    #[cfg(not(target_os = "macos"))]
    Arc::new(NoModel)
}

/// Reads a provider's API key when a request needs it. It may block.
pub type KeySource = Box<dyn Fn() -> Option<String> + Send + Sync>;

/// A model reached over HTTP: `model` at `address`. The key is read when
/// first needed; nothing connects until the first question.
pub fn http(
    kind: ProviderKind,
    address: address::Address,
    model: String,
    key: Option<KeySource>,
) -> Arc<dyn Provider> {
    Arc::new(http::Http::new(kind, address, model, key))
}

/// Stands in where a provider still lacks an address or a model.
pub fn not_set_up(kind: ProviderKind) -> Arc<dyn Provider> {
    Arc::new(NotSetUp(kind))
}

struct NotSetUp(ProviderKind);

#[async_trait::async_trait]
impl Provider for NotSetUp {
    fn kind(&self) -> ProviderKind {
        self.0
    }
    async fn availability(&self) -> Availability {
        Availability::Unavailable(Unready::NotSetUp)
    }
    fn generate(&self, _: Prompt) -> BoxStream<'static, Result<String, AiError>> {
        use futures::StreamExt;
        futures::stream::iter([Err(AiError::Unavailable)]).boxed()
    }
}

/// Stands in on a system that has no model of its own.
#[cfg(not(target_os = "macos"))]
struct NoModel;

#[cfg(not(target_os = "macos"))]
#[async_trait::async_trait]
impl Provider for NoModel {
    fn kind(&self) -> ProviderKind {
        ProviderKind::OnDevice
    }
    async fn availability(&self) -> Availability {
        Availability::Unavailable(Unready::NotSupported)
    }
    fn generate(&self, _: Prompt) -> BoxStream<'static, Result<String, AiError>> {
        use futures::StreamExt;
        futures::stream::iter([Err(AiError::Unavailable)]).boxed()
    }
}

/// A model. Built on first use, never at start.
#[async_trait::async_trait]
pub trait Provider: Send + Sync {
    fn kind(&self) -> ProviderKind;
    async fn availability(&self) -> Availability;
    /// The answer's text in pieces, as they arrive. Dropping the stream
    /// stops the request.
    fn generate(&self, prompt: Prompt) -> BoxStream<'static, Result<String, AiError>>;
}

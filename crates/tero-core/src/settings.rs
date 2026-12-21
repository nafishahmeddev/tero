//! App preferences and the list of safes, stored as JSON in Tero's folder
//! (`settings.json`).
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub use crate::appearance::{CursorStyle, TerminalLook};
use crate::keychain::ApiKey;
use tero_ai::ProviderKind;
use tero_ai::provider::HAS_SYSTEM_MODEL;
use tero_ai::provider::address::{self, Address, BadAddress};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    /// Follow the operating system's light or dark setting.
    #[default]
    System,
    Night,
    Day,
}

impl Appearance {
    /// Whether the interface is dark, given the system's own setting.
    pub fn is_dark(self, system_dark: bool) -> bool {
        match self {
            Appearance::System => system_dark,
            Appearance::Night => true,
            Appearance::Day => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TerminalSettings {
    /// The look every terminal gets unless its host overrides it.
    #[serde(flatten)]
    pub look: TerminalLook,
    /// Lines of history kept per session.
    pub scrollback: usize,
    /// Copy a mouse selection to the clipboard as soon as it is made.
    pub copy_on_select: bool,
    /// Try a lost connection again by itself, unless its host says not.
    #[serde(default = "yes")]
    pub reconnect: bool,
    /// Start shells so that they say where each command starts and how it
    /// ends: its tab's activity, notifications and AI read it.
    #[serde(default = "yes")]
    pub shell_reports: bool,
}

fn yes() -> bool {
    true
}

impl TerminalSettings {
    pub const SCROLLBACK: [usize; 4] = [1_000, 10_000, 50_000, 100_000];
}

impl Default for TerminalSettings {
    fn default() -> Self {
        Self {
            look: TerminalLook::default(),
            scrollback: 10_000,
            copy_on_select: false,
            reconnect: true,
            shell_reports: true,
        }
    }
}

/// The model Anthropic is asked for until another is named.
pub const ANTHROPIC_MODEL: &str = "claude-opus-5-5";

/// AI assistance: off until it is switched on. Each provider keeps its
/// own address and model, so trying another loses nothing. API keys are
/// never here: they are in the system keychain ([`crate::keychain`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AiSettings {
    pub enabled: bool,
    pub provider: ProviderKind,
    pub local: AiServer,
    pub anthropic_model: String,
    pub cloud: AiServer,
    /// Show what is sent before it leaves this computer's network.
    pub preview_cloud: bool,
    /// Keep the last conversation on each host, sealed in its safe.
    pub remember: bool,
    /// How to ask was shown at a prompt, once.
    pub introduced: bool,
}

/// A server that speaks the chat completions API, as typed.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AiServer {
    pub address: String,
    pub model: String,
}

impl Default for AiSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            provider: if HAS_SYSTEM_MODEL {
                ProviderKind::OnDevice
            } else {
                ProviderKind::LocalServer
            },
            local: AiServer::default(),
            anthropic_model: ANTHROPIC_MODEL.to_owned(),
            cloud: AiServer::default(),
            preview_cloud: true,
            remember: true,
            introduced: false,
        }
    }
}

impl AiSettings {
    /// The chosen provider's server, for the kinds whose address is
    /// typed.
    pub fn server(&self) -> Option<&AiServer> {
        match self.provider {
            ProviderKind::LocalServer => Some(&self.local),
            ProviderKind::CloudCompatible => Some(&self.cloud),
            ProviderKind::OnDevice | ProviderKind::Anthropic => None,
        }
    }

    pub fn server_mut(&mut self) -> Option<&mut AiServer> {
        match self.provider {
            ProviderKind::LocalServer => Some(&mut self.local),
            ProviderKind::CloudCompatible => Some(&mut self.cloud),
            ProviderKind::OnDevice | ProviderKind::Anthropic => None,
        }
    }

    /// The model's name, for every provider but this computer's own.
    pub fn model(&self) -> Option<&str> {
        match self.provider {
            ProviderKind::OnDevice => None,
            ProviderKind::Anthropic => Some(&self.anthropic_model),
            ProviderKind::LocalServer | ProviderKind::CloudCompatible => {
                self.server().map(|s| s.model.as_str())
            }
        }
    }

    pub fn set_model(&mut self, name: String) {
        if self.provider == ProviderKind::Anthropic {
            self.anthropic_model = name;
        } else if let Some(s) = self.server_mut() {
            s.model = name;
        }
    }

    /// Where the chosen provider is. `None`: on this computer, with no
    /// address.
    pub fn address(&self) -> Option<Result<Address, BadAddress>> {
        match self.provider {
            ProviderKind::OnDevice => None,
            ProviderKind::Anthropic => Some(Address::parse(address::ANTHROPIC)),
            ProviderKind::LocalServer | ProviderKind::CloudCompatible => {
                self.server().map(|s| Address::parse(&s.address))
            }
        }
    }

    /// Whether what is sent crosses the internet. A local server at an
    /// address outside this network counts, whatever it is called.
    pub fn leaves_network(&self) -> bool {
        self.provider.is_cloud() || matches!(self.address(), Some(Ok(a)) if !a.is_local())
    }

    /// Whether a request is shown before it is sent.
    pub fn previews(&self) -> bool {
        self.preview_cloud && self.leaves_network()
    }

    /// Where the API key of the chosen provider is kept, for one that
    /// takes a key and has an address.
    pub fn api_key(&self) -> Option<ApiKey> {
        match self.provider {
            ProviderKind::OnDevice | ProviderKind::LocalServer => None,
            ProviderKind::Anthropic | ProviderKind::CloudCompatible => {
                let at = self.address()?.ok()?;
                Some(ApiKey::of(at.authority()))
            }
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub appearance: Appearance,
    pub terminal: TerminalSettings,
    pub ai: AiSettings,
    /// When a system notification is raised.
    pub notify: NotifySettings,
    /// Checking for a newer Tero.
    pub updates: crate::updates::UpdateSettings,
    /// Every safe this computer knows, and the one open last.
    pub shelf: crate::safe::shelf::Shelf,
}

/// What raises a system notification, for a tab out of sight.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NotifySettings {
    /// A command that ran 10 s or more ended.
    pub long_commands: bool,
    /// A command is waiting for you.
    pub waiting: bool,
    /// The bell rang, or a program sent a notification.
    pub bell: bool,
}

impl Default for NotifySettings {
    fn default() -> Self {
        Self {
            long_commands: true,
            waiting: true,
            bell: true,
        }
    }
}

impl Settings {
    pub fn default_path() -> Result<PathBuf> {
        Ok(crate::home::Home::current()?.settings())
    }

    /// Missing file means defaults; unknown or missing fields fall back too.
    pub fn load(path: &Path) -> Result<Self> {
        match std::fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .with_context(|| format!("parsing {}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        crate::safe::write_atomic(path, &serde_json::to_vec_pretty(self)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_files_keep_defaults() {
        let s: Settings = serde_json::from_str(r#"{"terminal":{"font_size":15}}"#).unwrap();
        assert_eq!(s.terminal.look.font_size, 15);
        assert_eq!(s.terminal.look.scheme, crate::appearance::MATCH_APP);
        assert_eq!(s.terminal.scrollback, 10_000);
        assert_eq!(s.appearance, Appearance::System);
    }

    #[test]
    fn ai_is_off_until_switched_on() {
        assert!(!Settings::default().ai.enabled);
        let old: Settings = serde_json::from_str(r#"{"appearance":"day"}"#).unwrap();
        assert!(!old.ai.enabled);
        // Switched on before there was a choice: the preview is on.
        let old: Settings = serde_json::from_str(r#"{"ai":{"enabled":true}}"#).unwrap();
        assert!(old.ai.enabled && old.ai.preview_cloud);
    }

    fn at(provider: ProviderKind, address: &str) -> AiSettings {
        let mut ai = AiSettings {
            provider,
            ..AiSettings::default()
        };
        if let Some(s) = ai.server_mut() {
            s.address = address.into();
        }
        ai
    }

    #[test]
    fn what_crosses_the_internet_is_shown_first() {
        use ProviderKind::{Anthropic, CloudCompatible, LocalServer, OnDevice};
        assert!(!at(OnDevice, "").previews());
        assert!(!at(LocalServer, "http://localhost:11434/v1").previews());
        assert!(!at(LocalServer, "").previews(), "nowhere to send yet");
        assert!(at(LocalServer, "https://models.example.com/v1").previews());
        assert!(at(Anthropic, "").previews());
        assert!(at(CloudCompatible, "").previews());
        let mut off = at(Anthropic, "");
        off.preview_cloud = false;
        assert!(!off.previews() && off.leaves_network());
    }

    /// A key typed for one service is never sent to another.
    #[test]
    fn a_key_belongs_to_one_address() {
        use ProviderKind::{Anthropic, CloudCompatible, LocalServer};
        let key = |a: &str| at(CloudCompatible, a).api_key();
        assert_eq!(key("https://a.example/v1"), key("https://a.example/v2"));
        assert_ne!(key("https://a.example/v1"), key("https://b.example/v1"));
        assert_ne!(key("https://a.example/v1"), at(Anthropic, "").api_key());
        assert_eq!(key("not an address"), None);
        assert_eq!(at(LocalServer, "http://localhost:1/v1").api_key(), None);
    }

    #[test]
    fn each_provider_keeps_its_own_model() {
        let mut ai = at(ProviderKind::LocalServer, "");
        ai.set_model("llama3.2".into());
        ai.provider = ProviderKind::Anthropic;
        assert_eq!(ai.model(), Some(ANTHROPIC_MODEL));
        ai.provider = ProviderKind::LocalServer;
        assert_eq!(ai.model(), Some("llama3.2"));
        ai.provider = ProviderKind::OnDevice;
        assert_eq!(ai.model(), None);
    }

    #[test]
    fn appearance_follows_the_system_only_when_asked() {
        assert!(Appearance::System.is_dark(true));
        assert!(!Appearance::System.is_dark(false));
        assert!(Appearance::Night.is_dark(false));
        assert!(!Appearance::Day.is_dark(true));
        let old: Settings = serde_json::from_str(r#"{"appearance":"day"}"#).unwrap();
        assert_eq!(old.appearance, Appearance::Day);
    }

    #[test]
    fn roundtrip() {
        let dir = std::env::temp_dir().join(format!("tero-settings-{}", uuid::Uuid::new_v4()));
        let path = dir.join("settings.json");
        assert_eq!(Settings::load(&path).unwrap(), Settings::default());
        let s = Settings {
            appearance: Appearance::Day,
            terminal: TerminalSettings {
                look: TerminalLook {
                    cursor: CursorStyle::Beam,
                    scheme: "nord".into(),
                    ..TerminalLook::default()
                },
                ..TerminalSettings::default()
            },
            notify: NotifySettings {
                waiting: false,
                ..NotifySettings::default()
            },
            updates: crate::updates::UpdateSettings {
                checked: Some(1_700_000_000),
                etag: Some("\"abc\"".into()),
                latest: Some("0.3.1".into()),
                ..crate::updates::UpdateSettings::default()
            },
            ai: AiSettings {
                enabled: true,
                provider: ProviderKind::CloudCompatible,
                cloud: AiServer {
                    address: "https://api.example.com/v1".into(),
                    model: "m".into(),
                },
                preview_cloud: false,
                ..AiSettings::default()
            },
            shelf: crate::safe::shelf::Shelf {
                current: Some(uuid::Uuid::new_v4()),
                ..Default::default()
            },
        };
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path).unwrap(), s);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

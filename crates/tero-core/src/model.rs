use crate::appearance::LookOverride;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tero_ai::AiPolicy;
use uuid::Uuid;

/// A saved server.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Host {
    pub id: Uuid,
    pub label: String,
    pub hostname: String,
    #[serde(default = "default_port")]
    pub port: u16,
    pub username: String,
    pub auth: Auth,
    /// Optional jump host (another saved host). Chains are followed
    /// recursively, so A -> B -> C works.
    #[serde(default)]
    pub jump_via: Option<Uuid>,
    #[serde(default)]
    pub group: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    /// Tunnels that start automatically when this host connects.
    #[serde(default)]
    pub tunnels: Vec<Tunnel>,
    /// Seconds between keepalive pings (0 = off).
    #[serde(default = "default_keepalive")]
    pub keepalive_secs: u64,
    /// Terminal look for this host; unset fields follow the app settings.
    #[serde(default, skip_serializing_if = "LookOverride::is_empty")]
    pub appearance: LookOverride,
    /// The operating system seen at the last login; `None` until then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub os: Option<crate::os::Os>,
    /// Whether this host's output may go to AI; only "never" is saved.
    #[serde(default, skip_serializing_if = "AiPolicy::is_allow")]
    pub ai: AiPolicy,
}

fn default_port() -> u16 {
    22
}
fn default_keepalive() -> u64 {
    30
}

impl Host {
    pub fn new(
        label: impl Into<String>,
        hostname: impl Into<String>,
        username: impl Into<String>,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            label: label.into(),
            hostname: hostname.into(),
            port: 22,
            username: username.into(),
            auth: Auth::Agent,
            jump_via: None,
            group: None,
            tags: vec![],
            tunnels: vec![],
            keepalive_secs: 30,
            appearance: LookOverride::default(),
            os: None,
            ai: AiPolicy::Allow,
        }
    }
}

/// How to authenticate. Secrets are never stored in the plain safe file;
/// passwords and passphrases are supplied at connect time (from the OS
/// keychain or a prompt in the UI).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Auth {
    Password,
    /// A key from the safe's identity list.
    Key {
        identity: Uuid,
    },
    /// ssh-agent (Unix socket / Pageant / Windows named pipe).
    Agent,
}

/// A private key on disk, registered in the safe.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Identity {
    pub id: Uuid,
    pub label: String,
    pub private_key_path: PathBuf,
    #[serde(default)]
    pub has_passphrase: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Tunnel {
    /// `ssh -L bind:bind_port:dest:dest_port`
    Local {
        bind: String,
        bind_port: u16,
        dest_host: String,
        dest_port: u16,
    },
    /// `ssh -R remote_bind:remote_port:local_host:local_port`
    Remote {
        remote_bind: String,
        remote_port: u16,
        local_host: String,
        local_port: u16,
    },
    /// `ssh -D bind:bind_port` (SOCKS5 proxy)
    Dynamic { bind: String, bind_port: u16 },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Snippet {
    pub id: Uuid,
    pub label: String,
    pub command: String,
}

/// Secrets supplied at connect time, keyed by host / identity id.
#[derive(Default, Clone)]
pub struct Secrets {
    pub passwords: std::collections::HashMap<Uuid, String>,
    pub passphrases: std::collections::HashMap<Uuid, String>,
}

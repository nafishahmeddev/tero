//! tero-core: the UI-agnostic engine behind Tero.
//!
//! Everything a GUI needs lives here: the host/key/snippet safe, SSH
//! connections (with jump-host chains), interactive shells, port-forwarding
//! tunnels (local, remote, dynamic SOCKS5) and SFTP.

pub mod appearance;
pub mod client;
pub mod history;
pub mod home;
pub mod keychain;
pub mod keys;
pub mod known_hosts;
pub mod layout;
#[cfg(unix)]
pub mod local;
pub mod model;
pub mod os;
pub mod password;
pub mod reconnect;
pub mod safe;
pub mod settings;
pub mod sftp;
pub mod shell;
pub mod socks5;
pub mod ssh_config;
mod start;
pub mod tunnel;
pub mod updates;

pub use client::{
    Challenge, ChallengePrompt, Connection, HostKeyDecision, HostKeyVerifier, Lost, SignInMethod,
    Stage, TofuVerifier, connect, connect_reporting,
};
pub use model::*;
/// Server public key type used by [`HostKeyVerifier`].
pub use russh::keys::PublicKey;
pub use safe::Safe;

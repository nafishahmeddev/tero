//! Saved secrets in the operating system's credential store.
//!
//! Passwords and key passphrases are never written to the safe file. When
//! the user ticks "Remember", they go to the macOS Keychain, the Windows
//! Credential Manager, or the Secret Service (GNOME Keyring, KWallet) on
//! Linux. Calls block, so run them off the UI thread
//! (`tokio::task::spawn_blocking`).
use anyhow::{Context, Result};
use uuid::Uuid;

/// Release builds keep secrets under one service; debug builds (`cargo
/// run`) under their own, so a dev build never reads the release app's
/// items, and the keychain never asks the release app again because a
/// differently signed dev binary touched them.
#[cfg(not(debug_assertions))]
const SERVICE: &str = "dev.tero.ssh";
#[cfg(debug_assertions)]
const SERVICE: &str = "dev.tero.ssh.dev";

/// What a saved secret unlocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SecretKind {
    /// Password of a host.
    Password(Uuid),
    /// Passphrase of a private key.
    Passphrase(Uuid),
}

impl SecretKind {
    fn account(self) -> String {
        match self {
            SecretKind::Password(id) => format!("password:{id}"),
            SecretKind::Passphrase(id) => format!("passphrase:{id}"),
        }
    }
}

/// The saved API key of a model's service. It belongs to the service's
/// address, so a key is never sent to another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiKey {
    account: String,
}

impl ApiKey {
    /// The key for the service at `authority` (host and port).
    pub fn of(authority: &str) -> Self {
        Self {
            account: format!("ai:{authority}"),
        }
    }
    pub fn load(&self) -> Option<String> {
        load_account(&self.account)
    }
    pub fn store(&self, key: &str) -> Result<()> {
        store_account(&self.account, key)
    }
    pub fn forget(&self) -> Result<()> {
        forget_account(&self.account)
    }
}

/// The keychain account of the key that seals safe `id`.
pub(crate) fn safe_key_account(id: Uuid) -> String {
    format!("safe:{id}")
}

fn entry(account: &str) -> Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, account).context("system keychain unavailable")
}

/// The saved secret, if there is one. A missing keychain reads as "none".
pub fn load(kind: SecretKind) -> Option<String> {
    load_account(&kind.account())
}

pub fn store(kind: SecretKind, secret: &str) -> Result<()> {
    store_account(&kind.account(), secret)
}

/// Forget a saved secret. Forgetting one that was never saved is fine.
pub fn forget(kind: SecretKind) -> Result<()> {
    forget_account(&kind.account())
}

pub(crate) fn load_account(account: &str) -> Option<String> {
    match entry(account).and_then(|e| Ok(e.get_password()?)) {
        Ok(v) => Some(v),
        Err(e) => {
            if !matches!(e.downcast_ref(), Some(keyring::Error::NoEntry)) {
                tracing::debug!("keychain read {account}: {e:#}");
            }
            None
        }
    }
}

pub(crate) fn store_account(account: &str, secret: &str) -> Result<()> {
    entry(account)?
        .set_password(secret)
        .context("couldn't save to the system keychain")
}

pub(crate) fn forget_account(account: &str) -> Result<()> {
    match entry(account)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e).context("couldn't remove from the system keychain"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs a running keychain (desktop session); skipped in CI containers.
    #[tokio::test]
    #[ignore]
    async fn roundtrip() {
        let kind = SecretKind::Password(Uuid::new_v4());
        tokio::task::spawn_blocking(move || {
            store(kind, "s3cret").unwrap();
            assert_eq!(load(kind).as_deref(), Some("s3cret"));
            forget(kind).unwrap();
            assert_eq!(load(kind), None);
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn missing_keychain_reads_as_none() {
        let kind = SecretKind::Passphrase(Uuid::new_v4());
        let got = tokio::task::spawn_blocking(move || load(kind))
            .await
            .unwrap();
        assert_eq!(got, None);
    }
}

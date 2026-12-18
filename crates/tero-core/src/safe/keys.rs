//! Each safe's key: 32 random bytes that seal it.
//!
//! On a person's own computer the key lives in the system keychain
//! (account `safe:<id>`), so their safes open without a password. A
//! profile (`TERO_HOME`, for demos and QA) keeps its keys in its own
//! `keys.json` instead, so test runs never touch the keychain; a profile
//! is not where anyone's real hosts live. A safe can also carry a password
//! (see [`super::sealed`]) to open it on another computer.
use crate::keychain;
use anyhow::{Context, Result};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use uuid::Uuid;

pub const KEY_LEN: usize = 32;

/// A safe's key. Never printed.
#[derive(Clone, PartialEq, Eq)]
pub struct SafeKey(pub(crate) [u8; KEY_LEN]);

impl std::fmt::Debug for SafeKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SafeKey(…)")
    }
}

impl SafeKey {
    /// A new random key.
    pub fn generate() -> Result<Self> {
        let mut k = [0u8; KEY_LEN];
        getrandom::fill(&mut k).map_err(|e| anyhow::anyhow!("no randomness: {e}"))?;
        Ok(Self(k))
    }

    fn to_hex(&self) -> String {
        self.0.iter().map(|b| format!("{b:02x}")).collect()
    }

    fn from_hex(s: &str) -> Option<Self> {
        let bytes: Vec<u8> = (0..s.len())
            .step_by(2)
            .map(|i| s.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok()))
            .collect::<Option<_>>()?;
        Some(Self(bytes.try_into().ok()?))
    }
}

/// Where safe keys are kept. Calls may block (the keychain): run them off
/// the UI thread.
pub trait KeyStore: Send + Sync {
    fn get(&self, safe: Uuid) -> Option<SafeKey>;
    fn put(&self, safe: Uuid, key: &SafeKey) -> Result<()>;
    fn forget(&self, safe: Uuid) -> Result<()>;
}

/// The system keychain.
pub struct SystemKeys;

impl KeyStore for SystemKeys {
    fn get(&self, safe: Uuid) -> Option<SafeKey> {
        keychain::load_account(&keychain::safe_key_account(safe))
            .and_then(|h| SafeKey::from_hex(&h))
    }
    fn put(&self, safe: Uuid, key: &SafeKey) -> Result<()> {
        keychain::store_account(&keychain::safe_key_account(safe), &key.to_hex())
    }
    fn forget(&self, safe: Uuid) -> Result<()> {
        keychain::forget_account(&keychain::safe_key_account(safe))
    }
}

/// A profile's `keys.json` (demos and QA only).
pub struct ProfileKeys {
    path: PathBuf,
    lock: Mutex<()>,
}

impl ProfileKeys {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            lock: Mutex::new(()),
        }
    }

    fn read(&self) -> HashMap<Uuid, String> {
        std::fs::read(&self.path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    fn write(&self, map: &HashMap<Uuid, String>) -> Result<()> {
        super::write_atomic(&self.path, &serde_json::to_vec_pretty(map)?)
            .with_context(|| format!("writing {}", self.path.display()))
    }
}

impl KeyStore for ProfileKeys {
    fn get(&self, safe: Uuid) -> Option<SafeKey> {
        let _g = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        self.read().get(&safe).and_then(|h| SafeKey::from_hex(h))
    }
    fn put(&self, safe: Uuid, key: &SafeKey) -> Result<()> {
        let _g = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        let mut map = self.read();
        map.insert(safe, key.to_hex());
        self.write(&map)
    }
    fn forget(&self, safe: Uuid) -> Result<()> {
        let _g = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        let mut map = self.read();
        if map.remove(&safe).is_some() {
            self.write(&map)?;
        }
        Ok(())
    }
}

/// Keys held only in memory (tests).
#[derive(Default)]
pub struct MemoryKeys(Mutex<HashMap<Uuid, SafeKey>>);

impl KeyStore for MemoryKeys {
    fn get(&self, safe: Uuid) -> Option<SafeKey> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&safe)
            .cloned()
    }
    fn put(&self, safe: Uuid, key: &SafeKey) -> Result<()> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(safe, key.clone());
        Ok(())
    }
    fn forget(&self, safe: Uuid) -> Result<()> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&safe);
        Ok(())
    }
}

/// The key store for `home`: a profile's own file, else the keychain.
pub fn for_home(home: &crate::home::Home) -> std::sync::Arc<dyn KeyStore> {
    if home.profile {
        std::sync::Arc::new(ProfileKeys::new(home.dir.join("keys.json")))
    } else {
        std::sync::Arc::new(SystemKeys)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_random_and_survive_hex() {
        let a = SafeKey::generate().unwrap();
        let b = SafeKey::generate().unwrap();
        assert_ne!(a, b);
        assert_eq!(SafeKey::from_hex(&a.to_hex()), Some(a.clone()));
        assert_eq!(SafeKey::from_hex("zz"), None);
        assert_eq!(SafeKey::from_hex("00ff"), None, "too short");
        assert_eq!(format!("{a:?}"), "SafeKey(…)");
    }

    #[test]
    fn a_profile_keeps_its_keys_in_its_own_file() {
        let dir = std::env::temp_dir().join(format!("tero-keys-{}", Uuid::new_v4()));
        let store = ProfileKeys::new(dir.join("keys.json"));
        let id = Uuid::new_v4();
        assert_eq!(store.get(id), None);
        let k = SafeKey::generate().unwrap();
        store.put(id, &k).unwrap();
        assert_eq!(ProfileKeys::new(dir.join("keys.json")).get(id), Some(k));
        store.forget(id).unwrap();
        assert_eq!(store.get(id), None);
        std::fs::remove_dir_all(dir).ok();
    }
}

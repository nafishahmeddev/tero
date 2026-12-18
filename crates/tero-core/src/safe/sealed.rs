//! The safe file: a small JSON envelope around the sealed contents.
//!
//! ```json
//! { "format": "tero-safe", "version": 1, "id": "…", "name": "Work",
//!   "nonce": "…", "data": "…",
//!   "password": { "salt": "…", "m_cost": 19456, "t_cost": 2, "p_cost": 1,
//!                 "nonce": "…", "key": "…" } }
//! ```
//!
//! `data` is the safe's JSON sealed with AES-256-GCM under the safe's
//! key, with a fresh random nonce every save and the safe's id as
//! associated data (so one safe's contents cannot be passed off as
//! another's). The name is outside, so a locked safe can be listed. When
//! the safe has a password, `password` holds the safe's key sealed under
//! a key stretched from the password with Argon2id, so the file alone and
//! the password open it anywhere (a synced folder, git).
use super::Safe;
use super::keys::{KEY_LEN, SafeKey};
use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use anyhow::{Context, Result, anyhow, bail};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

const FORMAT: &str = "tero-safe";
const VERSION: u32 = 1;
const NONCE_LEN: usize = 12;
const SALT_LEN: usize = 16;

/// The parts of a safe file readable without its key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Header {
    pub id: Uuid,
    pub name: String,
}

/// The safe's key sealed under its password.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Password {
    salt: String,
    m_cost: u32,
    t_cost: u32,
    p_cost: u32,
    nonce: String,
    key: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct Envelope {
    format: String,
    version: u32,
    #[serde(flatten)]
    header: Header,
    nonce: String,
    data: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    password: Option<Password>,
}

fn random<const N: usize>() -> Result<[u8; N]> {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).map_err(|e| anyhow!("no randomness: {e}"))?;
    Ok(b)
}

fn cipher(key: &[u8; KEY_LEN]) -> Result<Aes256Gcm> {
    Aes256Gcm::new_from_slice(key).map_err(|_| anyhow!("bad key length"))
}

fn seal_bytes(key: &[u8; KEY_LEN], aad: &[u8], plain: &[u8]) -> Result<(String, String)> {
    let nonce: [u8; NONCE_LEN] = random()?;
    let out = cipher(key)?
        .encrypt(&Nonce::from(nonce), Payload { msg: plain, aad })
        .map_err(|_| anyhow!("couldn't seal the safe"))?;
    Ok((B64.encode(nonce), B64.encode(out)))
}

fn open_bytes(key: &[u8; KEY_LEN], aad: &[u8], nonce: &str, data: &str) -> Result<Vec<u8>> {
    let nonce: [u8; NONCE_LEN] = B64
        .decode(nonce)?
        .try_into()
        .map_err(|_| anyhow!("damaged safe file"))?;
    let data = B64.decode(data).context("damaged safe file")?;
    cipher(key)?
        .decrypt(&Nonce::from(nonce), Payload { msg: &data, aad })
        .map_err(|_| anyhow!("wrong key or a damaged safe file"))
}

fn stretch(password: &str, salt: &[u8], m: u32, t: u32, p: u32) -> Result<[u8; KEY_LEN]> {
    let params = argon2::Params::new(m, t, p, Some(KEY_LEN)).map_err(|e| anyhow!("{e}"))?;
    let argon = argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);
    let mut out = [0u8; KEY_LEN];
    argon
        .hash_password_into(password.as_bytes(), salt, &mut out)
        .map_err(|e| anyhow!("{e}"))?;
    Ok(out)
}

impl Password {
    /// `key` sealed under `password` (Argon2id, the crate's recommended
    /// cost: 19 MiB, 2 passes).
    pub fn wrap(key: &SafeKey, password: &str) -> Result<Self> {
        if password.is_empty() {
            bail!("a safe's password cannot be empty");
        }
        let salt: [u8; SALT_LEN] = random()?;
        let (m, t, p) = (
            argon2::Params::DEFAULT_M_COST,
            argon2::Params::DEFAULT_T_COST,
            argon2::Params::DEFAULT_P_COST,
        );
        let stretched = stretch(password, &salt, m, t, p)?;
        let (nonce, sealed) = seal_bytes(&stretched, &salt, &key.0)?;
        Ok(Self {
            salt: B64.encode(salt),
            m_cost: m,
            t_cost: t,
            p_cost: p,
            nonce,
            key: sealed,
        })
    }

    /// The safe's key, if `password` is right.
    pub fn unwrap_key(&self, password: &str) -> Result<SafeKey> {
        let salt = B64.decode(&self.salt).context("damaged safe file")?;
        let stretched = stretch(password, &salt, self.m_cost, self.t_cost, self.p_cost)?;
        let key = open_bytes(&stretched, &salt, &self.nonce, &self.key)
            .map_err(|_| anyhow!("wrong password"))?;
        Ok(SafeKey(
            key.try_into().map_err(|_| anyhow!("damaged safe file"))?,
        ))
    }
}

/// A safe file's bytes for `safe`.
pub fn seal(
    header: &Header,
    safe: &Safe,
    key: &SafeKey,
    password: Option<&Password>,
) -> Result<Vec<u8>> {
    let plain = serde_json::to_vec(safe)?;
    let (nonce, data) = seal_bytes(&key.0, header.id.as_bytes(), &plain)?;
    let env = Envelope {
        format: FORMAT.into(),
        version: VERSION,
        header: header.clone(),
        nonce,
        data,
        password: password.cloned(),
    };
    Ok(serde_json::to_vec_pretty(&env)?)
}

/// What a safe file says about itself without its key: its header and
/// its password lock, if it has one.
pub fn peek(bytes: &[u8]) -> Result<(Header, Option<Password>)> {
    let env = envelope(bytes)?;
    Ok((env.header, env.password))
}

/// The safe in `bytes`, opened with `key`.
pub fn open(bytes: &[u8], key: &SafeKey) -> Result<Safe> {
    let env = envelope(bytes)?;
    let plain = open_bytes(&key.0, env.header.id.as_bytes(), &env.nonce, &env.data)?;
    serde_json::from_slice(&plain).context("damaged safe contents")
}

fn envelope(bytes: &[u8]) -> Result<Envelope> {
    let env: Envelope = serde_json::from_slice(bytes).context("not a Tero safe")?;
    if env.format != FORMAT {
        bail!("not a Tero safe");
    }
    if env.version > VERSION {
        bail!("made by a newer Tero (safe format {})", env.version);
    }
    Ok(env)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Host;

    fn sample() -> (Header, Safe) {
        let mut s = Safe::default();
        s.hosts.push(Host::new("web", "10.0.0.1", "deploy"));
        (
            Header {
                id: Uuid::new_v4(),
                name: "Work".into(),
            },
            s,
        )
    }

    #[test]
    fn a_sealed_safe_opens_with_its_key_and_only_its_key() {
        let (h, s) = sample();
        let key = SafeKey::generate().unwrap();
        let bytes = seal(&h, &s, &key, None).unwrap();
        assert_eq!(open(&bytes, &key).unwrap(), s);
        assert!(open(&bytes, &SafeKey::generate().unwrap()).is_err());
        // Nothing readable leaks: the host's name is sealed.
        assert!(!String::from_utf8_lossy(&bytes).contains("10.0.0.1"));
        assert_eq!(peek(&bytes).unwrap(), (h, None));
    }

    #[test]
    fn every_save_uses_a_new_nonce() {
        let (h, s) = sample();
        let key = SafeKey::generate().unwrap();
        assert_ne!(
            seal(&h, &s, &key, None).unwrap(),
            seal(&h, &s, &key, None).unwrap()
        );
    }

    #[test]
    fn contents_cannot_be_moved_under_another_safes_id() {
        let (h, s) = sample();
        let key = SafeKey::generate().unwrap();
        let bytes = seal(&h, &s, &key, None).unwrap();
        let other = String::from_utf8(bytes)
            .unwrap()
            .replace(&h.id.to_string(), &Uuid::new_v4().to_string());
        assert!(open(other.as_bytes(), &key).is_err());
    }

    #[test]
    fn a_password_opens_the_safe_anywhere() {
        let (h, s) = sample();
        let key = SafeKey::generate().unwrap();
        let lock = Password::wrap(&key, "correct horse").unwrap();
        let bytes = seal(&h, &s, &key, Some(&lock)).unwrap();
        let (_, found) = peek(&bytes).unwrap();
        let found = found.unwrap();
        let back = found.unwrap_key("correct horse").unwrap();
        assert_eq!(open(&bytes, &back).unwrap(), s);
        assert!(found.unwrap_key("wrong").is_err());
        assert!(Password::wrap(&key, "").is_err());
    }

    #[test]
    fn other_files_are_refused() {
        assert!(peek(b"{\"hosts\": []}").is_err());
        assert!(peek(b"not json").is_err());
        let newer = br#"{"format":"tero-safe","version":99,"id":"00000000-0000-0000-0000-000000000000","name":"x","nonce":"","data":""}"#;
        assert!(peek(newer).unwrap_err().to_string().contains("newer"));
    }
}

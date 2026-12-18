//! Inspecting and discovering private keys.
use crate::model::Identity;
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// Public facts about a private key, read without its passphrase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyInfo {
    /// e.g. "ED25519", "RSA", "ECDSA".
    pub algorithm: String,
    /// `SHA256:...`
    pub fingerprint: String,
    pub encrypted: bool,
}

/// Read algorithm and fingerprint from `<path>.pub` (or the private key
/// itself when it is unencrypted).
pub fn inspect(path: &Path) -> Option<KeyInfo> {
    let pub_path = PathBuf::from(format!("{}.pub", path.display()));
    let encrypted = std::fs::read_to_string(path)
        .map(|s| russh::keys::decode_secret_key(&s, None).is_err())
        .unwrap_or(false);
    let public = russh::keys::load_public_key(&pub_path).ok().or_else(|| {
        let s = std::fs::read_to_string(path).ok()?;
        russh::keys::decode_secret_key(&s, None)
            .ok()
            .map(|k| k.public_key().clone())
    })?;
    let algorithm = match public.algorithm() {
        russh::keys::Algorithm::Ed25519 => "ED25519".to_string(),
        russh::keys::Algorithm::Rsa { .. } => "RSA".to_string(),
        russh::keys::Algorithm::Ecdsa { .. } => "ECDSA".to_string(),
        other => other.as_str().to_uppercase(),
    };
    Some(KeyInfo {
        algorithm,
        fingerprint: public.fingerprint(Default::default()).to_string(),
        encrypted,
    })
}

/// The OpenSSH certificate beside a private key (`<key>-cert.pub`), if
/// there is one and it certifies `public`.
pub fn certificate_for(
    path: &Path,
    public: &russh::keys::PublicKey,
) -> Option<russh::keys::Certificate> {
    let cert = russh::keys::load_openssh_certificate(cert_path(path)).ok()?;
    (cert.public_key() == public.key_data()).then_some(cert)
}

/// Where OpenSSH keeps a key's certificate: `<key>-cert.pub`.
pub fn cert_path(path: &Path) -> PathBuf {
    PathBuf::from(format!("{}-cert.pub", path.display()))
}

/// What a key's certificate allows: who it signs in as, and until when
/// (Unix seconds; `u64::MAX` for no end).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertInfo {
    pub principals: Vec<String>,
    pub valid_before: u64,
}

/// The certificate beside a key, read without the key's passphrase.
pub fn certificate_info(path: &Path) -> Option<CertInfo> {
    let cert = russh::keys::load_openssh_certificate(cert_path(path)).ok()?;
    let public = russh::keys::load_public_key(format!("{}.pub", path.display())).ok()?;
    (cert.public_key() == public.key_data()).then(|| CertInfo {
        principals: cert.valid_principals().to_vec(),
        valid_before: cert.valid_before(),
    })
}

/// Private keys in `~/.ssh` (a profile's own, under `TERO_HOME`): files
/// with a matching `.pub`.
pub fn discover() -> Vec<Identity> {
    match crate::home::Home::current().and_then(|h| h.ssh_dir()) {
        Ok(dir) => discover_in(&dir),
        Err(_) => vec![],
    }
}

/// Private keys in `dir` with a matching `.pub`, by name.
pub fn discover_in(dir: &Path) -> Vec<Identity> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return vec![];
    };
    let mut found: Vec<Identity> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "pub"))
        .map(|p| p.with_extension(""))
        .filter(|p| p.is_file())
        .map(|p| Identity {
            id: Uuid::new_v4(),
            label: p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            has_passphrase: inspect(&p).is_some_and(|i| i.encrypted),
            private_key_path: p,
        })
        .collect();
    found.sort_by(|a, b| a.label.cmp(&b.label));
    found
}

/// Why a new key could not be made.
#[derive(Debug, thiserror::Error)]
pub enum GenerateError {
    #[error("There is already a file called {0}")]
    Exists(String),
    #[error("A key name is one file name, without folders")]
    BadName,
    #[error("{0}")]
    Other(String),
}

/// The file name a new key gets by default in `dir`: `id_ed25519`, then
/// `id_ed25519_2`, … — never one that is taken, nor one whose `.pub` is.
pub fn free_key_name(dir: &Path) -> String {
    let taken = |n: &str| dir.join(n).exists() || dir.join(format!("{n}.pub")).exists();
    let base = "id_ed25519";
    if !taken(base) {
        return base.into();
    }
    (2..)
        .map(|i| format!("{base}_{i}"))
        .find(|n| !taken(n))
        .unwrap_or_else(|| base.into())
}

/// Make a new Ed25519 key at `dir/name` (private, mode 0600) and
/// `dir/name.pub`, OpenSSH format, encrypted when a passphrase is given
/// (bcrypt-pbkdf, AES-256-CTR, as `ssh-keygen` does). Never writes over a
/// file. Returns the private key's path.
pub fn generate(
    dir: &Path,
    name: &str,
    comment: &str,
    passphrase: Option<&str>,
) -> Result<PathBuf, GenerateError> {
    use russh::keys::ssh_key::{LineEnding, PrivateKey, private::Ed25519Keypair};
    let name = name.trim();
    if name.is_empty()
        || name.contains(['/', '\\'])
        || name.starts_with('.')
        || Path::new(name).components().count() != 1
    {
        return Err(GenerateError::BadName);
    }
    let path = dir.join(name);
    let public_path = dir.join(format!("{name}.pub"));
    for p in [&path, &public_path] {
        if p.exists() {
            return Err(GenerateError::Exists(
                p.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            ));
        }
    }
    let other = |e: &dyn std::fmt::Display| GenerateError::Other(e.to_string());
    let mut seed = [0u8; 32];
    getrandom::fill(&mut seed).map_err(|e| other(&e))?;
    let mut key = PrivateKey::from(Ed25519Keypair::from_seed(&seed));
    seed.fill(0);
    key.set_comment(comment.trim());
    let public = key.public_key().to_openssh().map_err(|e| other(&e))?;
    if let Some(pass) = passphrase.filter(|p| !p.is_empty()) {
        key = key
            .encrypt(&mut getrandom::SysRng, pass)
            .map_err(|e| other(&e))?;
    }
    let private = key.to_openssh(LineEnding::LF).map_err(|e| other(&e))?;
    std::fs::create_dir_all(dir).map_err(|e| other(&e))?;
    write_new(&path, private.as_bytes(), true).map_err(|e| other(&e))?;
    if let Err(e) = write_new(&public_path, format!("{public}\n").as_bytes(), false) {
        let _ = std::fs::remove_file(&path);
        return Err(other(&e));
    }
    Ok(path)
}

/// Create `path` (failing if it exists) with `bytes`; owner-only when
/// `private`.
fn write_new(path: &Path, bytes: &[u8], private: bool) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(if private { 0o600 } else { 0o644 });
    }
    #[cfg(not(unix))]
    let _ = private;
    options.open(path)?.write_all(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tero-keys-{name}-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn a_new_key_reads_back_with_its_passphrase_only() {
        let dir = temp("gen");
        let path = generate(&dir, "work", "me@laptop", Some("hunter2")).expect("made");
        let text = std::fs::read_to_string(&path).expect("read");
        assert!(russh::keys::decode_secret_key(&text, None).is_err());
        let key = russh::keys::decode_secret_key(&text, Some("hunter2")).expect("opens");
        let info = inspect(&path).expect("inspect");
        assert_eq!(info.algorithm, "ED25519");
        assert!(info.encrypted);
        assert_eq!(
            info.fingerprint,
            key.public_key().fingerprint(Default::default()).to_string()
        );
        let public = std::fs::read_to_string(dir.join("work.pub")).expect("pub");
        assert!(public.starts_with("ssh-ed25519 ") && public.trim_end().ends_with("me@laptop"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).expect("meta").permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_new_key_never_writes_over_a_file_and_names_stay_in_the_folder() {
        let dir = temp("names");
        assert_eq!(free_key_name(&dir), "id_ed25519");
        let path = generate(&dir, "id_ed25519", "", None).expect("made");
        assert!(inspect(&path).is_some_and(|i| !i.encrypted));
        assert_eq!(free_key_name(&dir), "id_ed25519_2");
        assert!(matches!(
            generate(&dir, "id_ed25519", "", None),
            Err(GenerateError::Exists(_))
        ));
        std::fs::write(dir.join("solo.pub"), "x").expect("write");
        assert!(matches!(
            generate(&dir, "solo", "", None),
            Err(GenerateError::Exists(_))
        ));
        assert!(!dir.join("solo").exists());
        for bad in ["", "../x", "a/b", ".hidden"] {
            assert!(matches!(
                generate(&dir, bad, "", None),
                Err(GenerateError::BadName)
            ));
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// HMAC-SHA-256 with an empty key, as PPK v3 uses for unencrypted keys.
    fn hmac_empty(msg: &[u8]) -> Vec<u8> {
        use sha2::{Digest, Sha256};
        let inner: Vec<u8> = [0x36u8; 64]
            .iter()
            .copied()
            .chain(msg.iter().copied())
            .collect();
        let inner = Sha256::digest(&inner);
        let outer: Vec<u8> = [0x5cu8; 64].iter().copied().chain(inner).collect();
        Sha256::digest(&outer).to_vec()
    }

    fn ssh_string(out: &mut Vec<u8>, b: &[u8]) {
        out.extend((b.len() as u32).to_be_bytes());
        out.extend(b);
    }

    #[test]
    fn a_putty_key_is_read_like_an_openssh_one() {
        use base64::Engine;
        use russh::keys::ssh_key::private::Ed25519Keypair;
        let pair = Ed25519Keypair::from_seed(&[7u8; 32]);
        let mut public = Vec::new();
        ssh_string(&mut public, b"ssh-ed25519");
        ssh_string(&mut public, pair.public.as_ref());
        let mut private = Vec::new();
        ssh_string(&mut private, pair.private.as_ref());
        let comment = "from putty";
        let mut mac = Vec::new();
        for part in [
            &b"ssh-ed25519"[..],
            b"none",
            comment.as_bytes(),
            &public,
            &private,
        ] {
            ssh_string(&mut mac, part);
        }
        let b64 = base64::engine::general_purpose::STANDARD;
        let hex: String = hmac_empty(&mac)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let ppk = format!(
            "PuTTY-User-Key-File-3: ssh-ed25519\nEncryption: none\nComment: {comment}\nPublic-Lines: 1\n{}\nPrivate-Lines: 1\n{}\nPrivate-MAC: {hex}\n",
            b64.encode(&public),
            b64.encode(&private)
        );
        let dir = temp("ppk");
        let path = dir.join("putty.ppk");
        std::fs::write(&path, &ppk).expect("write");
        let info = inspect(&path).expect("a PPK file is a key");
        assert_eq!(info.algorithm, "ED25519");
        assert!(!info.encrypted);
        let key = russh::keys::decode_secret_key(&ppk, None).expect("opens");
        assert_eq!(key.public_key().key_data().ed25519(), Some(&pair.public));
        let _ = std::fs::remove_dir_all(dir);
    }
}

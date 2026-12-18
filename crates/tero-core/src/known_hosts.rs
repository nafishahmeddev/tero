//! Trusted host keys.
//!
//! Tero records the keys it trusts in its own `known_hosts` file, next to
//! the safe, and also reads (never writes) OpenSSH's `~/.ssh/known_hosts`
//! so trust set up with `ssh` carries over.
use anyhow::{Context, Result, bail};
use russh::keys::{HashAlg, parse_public_key_base64};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Source {
    /// Keys trusted from inside Tero. Editable.
    Tero,
    /// OpenSSH's file. Shown for reference only.
    OpenSsh,
}

impl Source {
    pub fn path(self) -> Result<PathBuf> {
        match self {
            Source::Tero => Ok(crate::home::Home::current()?.known_hosts()),
            Source::OpenSsh => Ok(crate::home::Home::current()?.ssh_dir()?.join("known_hosts")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Zero-based line in the file.
    pub line: usize,
    /// The line as written, used to make sure a removal hits the same entry.
    pub raw: String,
    /// Host patterns, or `None` when OpenSSH stored them hashed.
    pub hosts: Option<String>,
    pub algorithm: String,
    /// `SHA256:…`
    pub fingerprint: String,
    /// `@revoked` or `@cert-authority`.
    pub marker: Option<String>,
}

/// Parse one known_hosts line. Comments, blank and malformed lines are `None`.
pub fn parse_line(line: usize, raw: &str) -> Option<Entry> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return None;
    }
    let mut fields = trimmed.split_whitespace();
    let mut first = fields.next()?;
    let marker = if first.starts_with('@') {
        let m = first.to_owned();
        first = fields.next()?;
        Some(m)
    } else {
        None
    };
    let algorithm = fields.next()?.to_owned();
    let key = parse_public_key_base64(fields.next()?).ok()?;
    Some(Entry {
        line,
        raw: raw.to_owned(),
        hosts: (!first.starts_with("|1|")).then(|| first.to_owned()),
        algorithm,
        fingerprint: key.fingerprint(HashAlg::Sha256).to_string(),
        marker,
    })
}

/// Every key in `path`. A missing file has none.
pub fn list(path: &Path) -> Result<Vec<Entry>> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
    };
    Ok(text
        .lines()
        .enumerate()
        .filter_map(|(i, l)| parse_line(i, l))
        .collect())
}

/// Remove `entry` from `path`. Fails if the file changed underneath it.
pub fn remove(path: &Path, entry: &Entry) -> Result<()> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let mut lines: Vec<&str> = text.lines().collect();
    if lines.get(entry.line) != Some(&entry.raw.as_str()) {
        bail!(
            "{} changed since it was read; reload and try again",
            path.display()
        );
    }
    lines.remove(entry.line);
    let mut out = lines.join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    crate::safe::write_atomic(path, out.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ED25519: &str = "AAAAC3NzaC1lZDI1NTE5AAAAIOMqqnkVzrm0SdG6UOoqKLsabgH5C9okWi0dh2l9GKJl";

    #[test]
    fn parses_plain_hashed_and_marked_lines() {
        let plain = parse_line(0, &format!("[db.internal]:2222 ssh-ed25519 {ED25519}")).unwrap();
        assert_eq!(plain.hosts.as_deref(), Some("[db.internal]:2222"));
        assert_eq!(plain.algorithm, "ssh-ed25519");
        assert!(plain.fingerprint.starts_with("SHA256:"));

        let hashed = parse_line(1, &format!("|1|abc=|def= ssh-ed25519 {ED25519}")).unwrap();
        assert_eq!(hashed.hosts, None);

        let ca = parse_line(2, &format!("@cert-authority *.corp ssh-ed25519 {ED25519}")).unwrap();
        assert_eq!(ca.marker.as_deref(), Some("@cert-authority"));
        assert_eq!(ca.hosts.as_deref(), Some("*.corp"));

        assert!(parse_line(3, "# comment").is_none());
        assert!(parse_line(4, "host ssh-ed25519 not-base64!").is_none());
    }

    #[test]
    fn removes_only_the_matching_line() {
        let dir = std::env::temp_dir().join(format!("tero-kh-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("known_hosts");
        let a = format!("a.example ssh-ed25519 {ED25519}");
        let b = format!("b.example ssh-ed25519 {ED25519}");
        std::fs::write(&path, format!("{a}\n# note\n{b}\n")).unwrap();

        let entries = list(&path).unwrap();
        assert_eq!(entries.len(), 2);
        remove(&path, &entries[0]).unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            format!("# note\n{b}\n")
        );
        // A stale entry is refused rather than deleting the wrong line.
        assert!(remove(&path, &entries[1]).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}

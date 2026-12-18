//! Import hosts from an OpenSSH `~/.ssh/config`.
//!
//! Supports the directives that map onto Tero's model: `Host`, `HostName`,
//! `User`, `Port`, `IdentityFile` and `ProxyJump` (first hop). Wildcard
//! patterns are skipped.
use crate::model::{Auth, Host, Identity};
use crate::safe::Safe;
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Clone, PartialEq)]
struct Entry {
    alias: String,
    hostname: Option<String>,
    user: Option<String>,
    port: Option<u16>,
    identity: Option<String>,
    proxy_jump: Option<String>,
}

fn parse(text: &str) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    let mut current: Vec<Entry> = Vec::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = match line.split_once(|c: char| c.is_whitespace() || c == '=') {
            Some((k, v)) => (
                k.to_ascii_lowercase(),
                v.trim()
                    .trim_start_matches('=')
                    .trim()
                    .trim_matches('"')
                    .to_string(),
            ),
            None => continue,
        };
        match key.as_str() {
            "host" => {
                out.append(&mut current);
                current = value
                    .split_whitespace()
                    .filter(|a| !a.contains(['*', '?', '!']))
                    .map(|a| Entry {
                        alias: a.to_string(),
                        ..Entry::default()
                    })
                    .collect();
            }
            "match" => out.append(&mut current),
            _ => {
                for e in current.iter_mut() {
                    match key.as_str() {
                        "hostname" => e.hostname.get_or_insert(value.clone()),
                        "user" => e.user.get_or_insert(value.clone()),
                        "identityfile" => e.identity.get_or_insert(value.clone()),
                        "proxyjump" => e
                            .proxy_jump
                            .get_or_insert(value.split(',').next().unwrap_or_default().to_string()),
                        "port" => {
                            if let Ok(p) = value.parse() {
                                e.port.get_or_insert(p);
                            }
                            continue;
                        }
                        _ => continue,
                    };
                }
            }
        }
    }
    out.append(&mut current);
    out
}

fn expand(path: &str) -> PathBuf {
    match (path.strip_prefix("~/"), directories::BaseDirs::new()) {
        (Some(rest), Some(b)) => b.home_dir().join(rest),
        _ => PathBuf::from(path),
    }
}

/// A host the config names, as it would be added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigHost {
    pub alias: String,
    pub user: String,
    pub hostname: String,
    pub port: u16,
}

fn default_user() -> String {
    std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_else(|_| "root".into())
}

/// The hosts in `path` that are not in `safe` yet, in the file's order:
/// what [`import`] would add.
pub fn list(safe: &Safe, path: &Path) -> std::io::Result<Vec<ConfigHost>> {
    let text = std::fs::read_to_string(path)?;
    let user = default_user();
    Ok(parse(&text)
        .into_iter()
        .filter(|e| !safe.hosts.iter().any(|h| h.label == e.alias))
        .map(|e| ConfigHost {
            hostname: e.hostname.unwrap_or_else(|| e.alias.clone()),
            user: e.user.unwrap_or_else(|| user.clone()),
            port: e.port.unwrap_or(22),
            alias: e.alias,
        })
        .collect())
}

/// Merge hosts from `path` into `safe`, skipping labels that already exist.
/// Returns how many hosts were added.
pub fn import(safe: &mut Safe, path: &Path) -> std::io::Result<usize> {
    import_only(safe, path, |_| true)
}

/// [`import`], of only the hosts whose alias `keep` says yes to.
pub fn import_only(
    safe: &mut Safe,
    path: &Path,
    keep: impl Fn(&str) -> bool,
) -> std::io::Result<usize> {
    let text = std::fs::read_to_string(path)?;
    let default_user = default_user();
    let entries: Vec<Entry> = parse(&text)
        .into_iter()
        .filter(|e| keep(&e.alias))
        .collect();
    let mut added = 0;
    let mut by_alias = std::collections::HashMap::new();

    for e in &entries {
        if safe.hosts.iter().any(|h| h.label == e.alias) {
            continue;
        }
        let mut host = Host::new(
            &e.alias,
            e.hostname.clone().unwrap_or_else(|| e.alias.clone()),
            e.user.clone().unwrap_or_else(|| default_user.clone()),
        );
        host.port = e.port.unwrap_or(22);
        if let Some(file) = &e.identity {
            let p = expand(file);
            let id = match safe.identities.iter().find(|i| i.private_key_path == p) {
                Some(i) => i.id,
                None => {
                    let ident = Identity {
                        id: uuid::Uuid::new_v4(),
                        label: p
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| file.clone()),
                        has_passphrase: crate::keys::inspect(&p).is_some_and(|i| i.encrypted),
                        private_key_path: p,
                    };
                    let id = ident.id;
                    safe.identities.push(ident);
                    id
                }
            };
            host.auth = Auth::Key { identity: id };
        }
        host.group = Some("Imported".into());
        by_alias.insert(e.alias.clone(), host.id);
        safe.hosts.push(host);
        added += 1;
    }

    // Second pass: resolve ProxyJump aliases now that all hosts exist.
    for e in entries.iter().filter(|e| e.proxy_jump.is_some()) {
        let jump = e.proxy_jump.as_deref().unwrap_or_default();
        let jump_alias = jump
            .rsplit('@')
            .next()
            .unwrap_or(jump)
            .split(':')
            .next()
            .unwrap_or(jump);
        let jump_id = safe
            .hosts
            .iter()
            .find(|h| h.label == jump_alias)
            .map(|h| h.id);
        if let (Some(&id), Some(jid)) = (by_alias.get(&e.alias), jump_id)
            && let Some(h) = safe.hosts.iter_mut().find(|h| h.id == id)
        {
            h.jump_via = Some(jid);
        }
    }
    Ok(added)
}

/// `~/.ssh/config` (a profile's own, under `TERO_HOME`), if it exists.
pub fn default_path() -> Option<PathBuf> {
    let p = crate::home::Home::current()
        .and_then(|h| h.ssh_dir())
        .ok()?
        .join("config");
    p.exists().then_some(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "
# comment
Host bastion
    HostName bastion.example.com
    User ops
    IdentityFile ~/.ssh/id_ed25519

Host db prod-db
    HostName 10.0.1.9
    Port 2222
    ProxyJump ops@bastion

Host *
    ServerAliveInterval 30
";

    #[test]
    fn parses_entries() {
        let e = parse(SAMPLE);
        assert_eq!(e.len(), 3);
        assert_eq!(e[0].hostname.as_deref(), Some("bastion.example.com"));
        assert_eq!(e[1].alias, "db");
        assert_eq!(e[2].alias, "prod-db");
        assert_eq!(e[1].port, Some(2222));
        assert_eq!(e[1].proxy_jump.as_deref(), Some("ops@bastion"));
    }

    #[test]
    fn imports_with_jump_links() {
        let dir = std::env::temp_dir().join(format!("tero-cfg-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("config");
        std::fs::write(&p, SAMPLE).unwrap();
        let mut v = Safe::default();
        assert_eq!(import(&mut v, &p).unwrap(), 3);
        let bastion = v.hosts.iter().find(|h| h.label == "bastion").unwrap().id;
        let db = v.hosts.iter().find(|h| h.label == "db").unwrap();
        assert_eq!(db.jump_via, Some(bastion));
        assert_eq!(db.port, 2222);
        assert_eq!(import(&mut v, &p).unwrap(), 0, "second import adds nothing");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_listed_host_is_added_only_when_picked() {
        let dir = std::env::temp_dir().join(format!("tero-cfg-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("config");
        std::fs::write(&p, SAMPLE).unwrap();
        let mut v = Safe::default();
        let found = list(&v, &p).unwrap();
        let aliases: Vec<&str> = found.iter().map(|h| h.alias.as_str()).collect();
        assert_eq!(aliases, ["bastion", "db", "prod-db"]);
        assert_eq!(found[0].user, "ops");
        assert_eq!(found[1].hostname, "10.0.1.9");
        assert_eq!(found[1].port, 2222);

        assert_eq!(import_only(&mut v, &p, |a| a == "db").unwrap(), 1);
        assert_eq!(v.hosts.len(), 1);
        assert_eq!(v.hosts[0].jump_via, None, "its jump host was not picked");
        let left: Vec<String> = list(&v, &p).unwrap().into_iter().map(|h| h.alias).collect();
        assert_eq!(
            left,
            ["bastion", "prod-db"],
            "what is in the safe is not listed again"
        );
        assert_eq!(
            std::fs::read_to_string(&p).unwrap(),
            SAMPLE,
            "the file is untouched"
        );
        std::fs::remove_dir_all(dir).ok();
    }
}

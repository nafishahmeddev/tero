//! Safes: the encrypted files that hold what the user saves.
//!
//! A [`Safe`] is the contents (hosts with their port forwards, keys,
//! snippets); [`sealed`] is the file format and its encryption; [`keys`]
//! keeps each safe's key (the system keychain, or a profile's own file);
//! [`shelf`] is the list of safes, opening, making, renaming and removing
//! them, and moving hosts between them. Design: docs/research/safes.md.
use crate::model::*;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub mod kept;
pub mod keys;
pub mod sealed;
pub mod shelf;

/// What a safe holds: hosts (with their port forwards), keys and
/// snippets. Saved only sealed (see [`sealed`]).
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Safe {
    #[serde(default)]
    pub hosts: Vec<Host>,
    #[serde(default)]
    pub identities: Vec<Identity>,
    #[serde(default)]
    pub snippets: Vec<Snippet>,
    /// Saved tab layouts.
    #[serde(default)]
    pub workspaces: Vec<crate::layout::SavedWorkspace>,
    /// Groups made by name. A group exists while a host is in it or while
    /// it is named here, so one can be made before any host moves in.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub named_groups: Vec<String>,
    /// One record per AI request, oldest first: its size and time, never
    /// its text.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ai_requests: Vec<tero_ai::audit::Record>,
    /// The last conversation with AI on each host ([`kept`]).
    #[serde(
        default,
        deserialize_with = "kept::readable",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub ai_talks: Vec<kept::Talk>,
}

impl Safe {
    /// Migration: the plain JSON file hosts were kept in before safes.
    pub fn load_legacy(path: &Path) -> Result<Option<Self>> {
        match std::fs::read(path) {
            Ok(bytes) => Ok(Some(
                serde_json::from_slice(&bytes)
                    .with_context(|| format!("parsing {}", path.display()))?,
            )),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
        }
    }

    /// How many AI requests a safe remembers.
    pub const AI_REQUESTS: usize = 1000;

    /// Add an AI request to the record, dropping the oldest past
    /// [`Self::AI_REQUESTS`].
    pub fn record_ai(&mut self, r: tero_ai::audit::Record) {
        self.ai_requests.push(r);
        let over = self.ai_requests.len().saturating_sub(Self::AI_REQUESTS);
        self.ai_requests.drain(..over);
    }

    pub fn host(&self, id: Uuid) -> Option<&Host> {
        self.hosts.iter().find(|h| h.id == id)
    }

    /// Put hosts `ids` in group `group` (trimmed; empty or `None` takes
    /// them out of any group). Returns how many changed.
    pub fn set_group(&mut self, ids: &[Uuid], group: Option<&str>) -> usize {
        let group = group.map(str::trim).filter(|g| !g.is_empty());
        let mut changed = 0;
        for h in self.hosts.iter_mut().filter(|h| ids.contains(&h.id)) {
            if h.group.as_deref() != group {
                h.group = group.map(str::to_owned);
                changed += 1;
            }
        }
        changed
    }

    /// Every group, once, sorted ignoring case: those hosts are in and
    /// those made by name.
    pub fn groups(&self) -> Vec<&str> {
        self.group_counts().into_iter().map(|(g, _)| g).collect()
    }

    /// Every group with how many hosts are in it (0 for one made by name
    /// that no host is in yet). The one place groups are worked out:
    /// every view reads them from here.
    pub fn group_counts(&self) -> Vec<(&str, usize)> {
        let mut all: Vec<(&str, usize)> = Vec::new();
        let named = self.named_groups.iter().map(|g| (g.as_str(), 0));
        let used = self
            .hosts
            .iter()
            .filter_map(|h| h.group.as_deref())
            .map(|g| (g, 1));
        for (g, n) in named.chain(used) {
            match all.iter_mut().find(|(have, _)| *have == g) {
                Some((_, count)) => *count += n,
                None => all.push((g, n)),
            }
        }
        all.sort_by_key(|(g, _)| g.to_lowercase());
        all
    }

    /// Make group `name` (trimmed). A name that differs from an existing
    /// group only in case is that group. Returns the group's name, or
    /// `None` for an empty name.
    pub fn add_group(&mut self, name: &str) -> Option<String> {
        let name = name.trim();
        if name.is_empty() {
            return None;
        }
        if let Some(have) = self
            .groups()
            .into_iter()
            .find(|g| g.to_lowercase() == name.to_lowercase())
        {
            let have = have.to_owned();
            if !self.named_groups.contains(&have) {
                self.named_groups.push(have.clone());
            }
            return Some(have);
        }
        self.named_groups.push(name.to_owned());
        Some(name.to_owned())
    }

    /// Remove group `name`: its hosts stay, out of any group. Returns how
    /// many hosts were in it.
    pub fn remove_group(&mut self, name: &str) -> usize {
        self.named_groups.retain(|g| g != name);
        let ids: Vec<Uuid> = self
            .hosts
            .iter()
            .filter(|h| h.group.as_deref() == Some(name))
            .map(|h| h.id)
            .collect();
        self.set_group(&ids, None)
    }

    /// Take hosts `ids` out of the safe; a host that jumped through one
    /// goes direct. Returns the labels of those taken.
    pub fn remove_hosts(&mut self, ids: &[Uuid]) -> Vec<String> {
        let mut gone = Vec::new();
        self.hosts.retain(|h| {
            let keep = !ids.contains(&h.id);
            if !keep {
                gone.push(h.label.clone());
            }
            keep
        });
        for h in &mut self.hosts {
            if h.jump_via.is_some_and(|j| ids.contains(&j)) {
                h.jump_via = None;
            }
        }
        gone
    }

    /// Copy a host under a new id, placed right after it, named
    /// "<label> copy" (then "copy 2", "copy 3" while the name is taken).
    /// Returns the copy's id.
    pub fn duplicate_host(&mut self, id: Uuid) -> Option<Uuid> {
        let at = self.hosts.iter().position(|h| h.id == id)?;
        let mut copy = self.hosts[at].clone();
        copy.id = Uuid::new_v4();
        let taken = |label: &str| self.hosts.iter().any(|h| h.label == label);
        let base = format!("{} copy", copy.label);
        copy.label = (1..)
            .map(|n| match n {
                1 => base.clone(),
                n => format!("{base} {n}"),
            })
            .find(|l| !taken(l))
            .unwrap_or(base);
        let new = copy.id;
        self.hosts.insert(at + 1, copy);
        Some(new)
    }

    pub fn identity(&self, id: Uuid) -> Option<&Identity> {
        self.identities.iter().find(|i| i.id == id)
    }

    /// Take host `id` out of this safe into `to`, or copy it there when
    /// `copy` (under a new id). The key it signs in with goes along (the
    /// same key, by id, if `to` lacks it); a jump host goes along by
    /// reference only if `to` holds it, else the copy connects directly.
    /// Returns the host's id in `to`.
    pub fn move_host(&mut self, id: Uuid, to: &mut Safe, copy: bool) -> Option<Uuid> {
        let at = self.hosts.iter().position(|h| h.id == id)?;
        let mut host = if copy {
            let mut h = self.hosts[at].clone();
            h.id = Uuid::new_v4();
            h
        } else {
            if let Some(i) = self.ai_talks.iter().position(|t| t.host == id) {
                to.ai_talks.push(self.ai_talks.remove(i));
            }
            self.hosts.remove(at)
        };
        if let Auth::Key { identity } = &host.auth
            && to.identity(*identity).is_none()
            && let Some(key) = self.identity(*identity)
        {
            to.identities.push(key.clone());
        }
        if host.jump_via.is_some_and(|j| to.host(j).is_none()) {
            host.jump_via = None;
        }
        let new = host.id;
        to.hosts.push(host);
        Some(new)
    }

    /// Resolve the jump chain for a host, outermost hop first, target last.
    pub fn chain(&self, target: Uuid) -> Result<Vec<Host>> {
        let mut chain = Vec::new();
        let mut cur = Some(target);
        while let Some(id) = cur {
            if chain.iter().any(|h: &Host| h.id == id) {
                anyhow::bail!("jump host loop detected");
            }
            let h = self
                .host(id)
                .with_context(|| format!("unknown host {id}"))?
                .clone();
            cur = h.jump_via;
            chain.push(h);
        }
        chain.reverse();
        Ok(chain)
    }
}

/// Write `bytes` to `path` through a temp file and a rename, so a crash never
/// leaves a half-written file. The file is private to the user on Unix.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
    }
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// Where open sessions look their hosts up: the safe in use, then hosts
/// kept from a safe left while their sessions were open (`away`), so a
/// session keeps its name, look and jump hosts after a switch. Reads as
/// the safe in use for everything else (snippets, the host list).
#[derive(Debug, Clone, Copy)]
pub struct Lookup<'a> {
    pub open: &'a Safe,
    pub away: &'a Safe,
}

impl<'a> Lookup<'a> {
    pub fn host(&self, id: Uuid) -> Option<&'a Host> {
        self.open.host(id).or_else(|| self.away.host(id))
    }

    pub fn identity(&self, id: Uuid) -> Option<&'a Identity> {
        self.open.identity(id).or_else(|| self.away.identity(id))
    }

    pub fn chain(&self, target: Uuid) -> Result<Vec<Host>> {
        if self.open.host(target).is_some() {
            self.open.chain(target)
        } else {
            self.away.chain(target)
        }
    }
}

impl std::ops::Deref for Lookup<'_> {
    type Target = Safe;
    fn deref(&self) -> &Safe {
        self.open
    }
}

impl Safe {
    /// Keep host `id` (with its jump hosts and their keys) for open
    /// sessions, when leaving this safe for another. Already kept ones are
    /// replaced, so the copy is the latest.
    pub fn keep_for_sessions(&self, id: Uuid, away: &mut Safe) {
        let Ok(chain) = self.chain(id) else {
            return;
        };
        for h in chain {
            if let Auth::Key { identity } = h.auth
                && let Some(k) = self.identity(identity)
            {
                away.identities.retain(|i| i.id != identity);
                away.identities.push(k.clone());
            }
            away.hosts.retain(|x| x.id != h.id);
            away.hosts.push(h);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_host_says_never_send_only_when_it_is_set() {
        let mut h = Host::new("web", "10.0.0.1", "deploy");
        let plain = serde_json::to_string(&h).unwrap();
        assert!(!plain.contains("\"ai\""), "{plain}");
        h.ai = tero_ai::AiPolicy::NeverSend;
        let set = serde_json::to_string(&h).unwrap();
        assert!(set.contains(r#""ai":"never_send""#), "{set}");
        assert_eq!(serde_json::from_str::<Host>(&set).unwrap(), h);
    }

    #[test]
    fn the_ai_record_keeps_the_newest_requests() {
        let mut safe = Safe::default();
        for at in 0..Safe::AI_REQUESTS as u64 + 5 {
            safe.record_ai(tero_ai::audit::Record {
                at,
                host: "h".into(),
                task: tero_ai::TaskKind::Ask,
                provider: tero_ai::ProviderKind::OnDevice,
                bytes_sent: 1,
                masked: 0,
                outcome: tero_ai::audit::Outcome::Answered,
            });
        }
        assert_eq!(safe.ai_requests.len(), Safe::AI_REQUESTS);
        assert_eq!(safe.ai_requests[0].at, 5);
    }

    #[test]
    fn hosts_move_into_a_group_and_out_of_it() {
        let mut v = Safe::default();
        let mut a = Host::new("a", "10.0.0.1", "u");
        a.group = Some("Web".into());
        let b = Host::new("b", "10.0.0.2", "u");
        let c = Host::new("c", "10.0.0.3", "u");
        let ids = [a.id, b.id];
        let c_id = c.id;
        v.hosts = vec![a, b, c];
        assert_eq!(v.set_group(&ids, Some("  Web ")), 1);
        assert_eq!(v.groups(), vec!["Web"]);
        assert_eq!(v.set_group(&[c_id], Some("db")), 1);
        assert_eq!(v.groups(), vec!["db", "Web"]);
        assert_eq!(v.set_group(&ids, Some("   ")), 2);
        assert!(v.hosts[0].group.is_none() && v.hosts[1].group.is_none());
        assert_eq!(v.set_group(&ids, None), 0);
    }

    #[test]
    fn removing_hosts_frees_those_that_jumped_through_them() {
        let mut v = Safe::default();
        let bastion = Host::new("bastion", "10.0.0.1", "u");
        let web = Host::new("web", "10.0.0.2", "u");
        let mut db = Host::new("db", "10.0.0.3", "u");
        db.jump_via = Some(bastion.id);
        let gone = [bastion.id, web.id];
        v.hosts = vec![bastion, web, db];
        assert_eq!(v.remove_hosts(&gone), vec!["bastion", "web"]);
        assert_eq!(v.hosts.len(), 1);
        assert!(v.hosts[0].jump_via.is_none());
    }

    #[test]
    fn a_duplicate_sits_after_its_host_with_a_free_name() {
        let mut v = Safe::default();
        let web = Host::new("web", "10.0.0.1", "deploy");
        let db = Host::new("db", "10.0.0.2", "deploy");
        let web_id = web.id;
        v.hosts = vec![web, db];
        let first = v.duplicate_host(web_id).unwrap();
        let second = v.duplicate_host(web_id).unwrap();
        let labels: Vec<&str> = v.hosts.iter().map(|h| h.label.as_str()).collect();
        assert_eq!(labels, ["web", "web copy 2", "web copy", "db"]);
        assert_ne!(first, web_id);
        assert_ne!(first, second);
        assert_eq!(v.host(first).unwrap().hostname, "10.0.0.1");
        assert!(v.duplicate_host(Uuid::new_v4()).is_none());
    }

    #[test]
    fn chain_resolves_in_order_and_detects_loops() {
        let mut v = Safe::default();
        let a = Host::new("bastion", "bastion.example", "me");
        let mut b = Host::new("inner", "10.0.0.5", "me");
        b.jump_via = Some(a.id);
        let mut c = Host::new("db", "10.0.1.9", "me");
        c.jump_via = Some(b.id);
        v.hosts = vec![a.clone(), b.clone(), c.clone()];
        let ch = v.chain(c.id).unwrap();
        assert_eq!(
            ch.iter().map(|h| h.label.as_str()).collect::<Vec<_>>(),
            ["bastion", "inner", "db"]
        );

        v.hosts[0].jump_via = Some(c.id);
        assert!(v.chain(c.id).is_err());
    }

    #[test]
    fn a_legacy_plain_file_still_reads() {
        let dir = std::env::temp_dir().join(format!("tero-test-{}", Uuid::new_v4()));
        let p = dir.join(crate::home::LEGACY_FILE);
        assert_eq!(Safe::load_legacy(&p).unwrap(), None);
        let mut v = Safe::default();
        let mut h = Host::new("x", "example.com", "root");
        h.tunnels.push(Tunnel::Dynamic {
            bind: "127.0.0.1".into(),
            bind_port: 1080,
        });
        v.hosts.push(h);
        write_atomic(&p, &serde_json::to_vec_pretty(&v).unwrap()).unwrap();
        assert_eq!(Safe::load_legacy(&p).unwrap(), Some(v));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn sessions_still_find_their_host_after_a_switch() {
        let mut left = Safe::default();
        let bastion = Host::new("bastion", "b", "me");
        let mut web = Host::new("web", "w", "me");
        web.jump_via = Some(bastion.id);
        let (b, w) = (bastion.id, web.id);
        left.hosts = vec![bastion, web];
        let mut away = Safe::default();
        left.keep_for_sessions(w, &mut away);
        left.keep_for_sessions(w, &mut away);
        assert_eq!(away.hosts.len(), 2, "kept once, with its jump host");

        let now = Safe::default();
        let look = Lookup {
            open: &now,
            away: &away,
        };
        assert_eq!(look.host(w).map(|h| h.label.as_str()), Some("web"));
        assert_eq!(
            look.chain(w)
                .unwrap()
                .iter()
                .map(|h| h.id)
                .collect::<Vec<_>>(),
            vec![b, w]
        );
        assert!(look.host(Uuid::new_v4()).is_none());
    }

    #[test]
    fn moving_a_host_takes_its_key_and_drops_a_jump_host_left_behind() {
        let mut from = Safe::default();
        let key = Identity {
            id: Uuid::new_v4(),
            label: "deploy".into(),
            private_key_path: "/k".into(),
            has_passphrase: false,
        };
        let bastion = Host::new("bastion", "b", "me");
        let mut web = Host::new("web", "w", "me");
        web.auth = Auth::Key { identity: key.id };
        web.jump_via = Some(bastion.id);
        let web_id = web.id;
        from.identities.push(key.clone());
        from.hosts = vec![bastion, web];
        let mut to = Safe::default();

        let copied = from.move_host(web_id, &mut to, true).unwrap();
        assert_ne!(copied, web_id);
        assert_eq!(from.hosts.len(), 2, "a copy leaves the host");
        assert_eq!(to.identities, vec![key.clone()]);
        assert_eq!(to.host(copied).unwrap().jump_via, None);

        let moved = from.move_host(web_id, &mut to, false).unwrap();
        assert_eq!(moved, web_id);
        assert!(from.host(web_id).is_none());
        assert_eq!(to.identities.len(), 1, "the key is not doubled");
        assert!(from.move_host(Uuid::new_v4(), &mut to, false).is_none());
    }

    #[test]
    fn a_group_made_by_name_lasts_with_no_hosts_in_it() {
        let mut safe = Safe::default();
        let mut web = Host::new("web", "10.0.0.1", "deploy");
        web.group = Some("Prod".into());
        let web_id = web.id;
        safe.hosts.push(web);
        assert_eq!(safe.add_group("  Staging "), Some("Staging".into()));
        // The same name in another case is the group there is.
        assert_eq!(safe.add_group("prod"), Some("Prod".into()));
        assert_eq!(safe.add_group("   "), None);
        assert_eq!(safe.group_counts(), vec![("Prod", 1), ("Staging", 0)]);
        // Hosts moving in and out never lose a named group.
        safe.set_group(&[web_id], Some("Staging"));
        assert_eq!(safe.group_counts(), vec![("Prod", 0), ("Staging", 1)]);
        // Removing a group keeps its hosts, out of any group.
        assert_eq!(safe.remove_group("Staging"), 1);
        assert_eq!(safe.groups(), vec!["Prod"]);
        assert_eq!(safe.host(web_id).and_then(|h| h.group.clone()), None);
        assert_eq!(safe.remove_group("Prod"), 0);
        assert!(safe.groups().is_empty());
    }

    #[test]
    fn a_safe_without_named_groups_reads_and_writes_as_before() {
        let safe: Safe = serde_json::from_str("{}").unwrap();
        assert!(safe.named_groups.is_empty());
        assert!(
            !serde_json::to_string(&safe)
                .unwrap()
                .contains("named_groups")
        );
    }
}

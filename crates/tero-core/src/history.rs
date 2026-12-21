//! The connection log: every session opened, when, for how long and how
//! it ended (the Logs page). Kept beside the safe as
//! `history.json`, newest first, at most [`KEEP`] entries besides the
//! bookmarked ones, which are kept until unmarked or removed.
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// Entries kept; older ones fall off the end.
pub const KEEP: usize = 500;

/// How a logged session ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "detail", rename_all = "lowercase")]
pub enum Outcome {
    /// Still connecting.
    Connecting,
    /// Signed in; `ended` says when it closed, if it has.
    Connected,
    /// Never signed in, with the reason.
    Failed(String),
    /// The user stopped it while it was connecting.
    Cancelled,
}

/// One session in the log. Times are Unix seconds (UTC).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub id: Uuid,
    pub host: Uuid,
    /// The host's label and address when it was opened, so the log reads
    /// the same after the host is renamed or deleted.
    pub label: String,
    pub user: String,
    pub address: String,
    pub started: u64,
    #[serde(default)]
    pub ended: Option<u64>,
    pub outcome: Outcome,
    /// Marked to find again, with a note (empty for none).
    #[serde(default)]
    pub bookmark: Option<String>,
    /// The safe the host was opened from.
    #[serde(default)]
    pub safe: Option<Uuid>,
    /// Drops and returns while it was open, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<Event>,
}

/// Something that happened to a logged session while it was open.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Event {
    /// The connection was lost, and why ("no answer to keepalive").
    Dropped { at: u64, why: String },
    /// It came back.
    Reconnected { at: u64 },
}

impl Event {
    pub fn at(&self) -> u64 {
        match self {
            Event::Dropped { at, .. } | Event::Reconnected { at } => *at,
        }
    }
}

impl Entry {
    /// Seconds it was open, once it has ended.
    pub fn duration(&self) -> Option<u64> {
        Some(self.ended?.saturating_sub(self.started))
    }

    /// It ended dropped: the last thing that happened was a drop that
    /// never came back.
    pub fn ended_dropped(&self) -> bool {
        self.ended.is_some() && matches!(self.events.last(), Some(Event::Dropped { .. }))
    }
}

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct History {
    /// Newest first.
    #[serde(default)]
    pub entries: Vec<Entry>,
}

impl History {
    /// `history.json` beside the safe (honours `TERO_HOME`).
    pub fn default_path() -> Result<PathBuf> {
        Ok(crate::home::Home::current()?.history())
    }

    pub fn load(path: &Path) -> Result<Self> {
        match std::fs::read(path) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)
                .with_context(|| format!("parsing {}", path.display()))?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        crate::safe::write_atomic(path, &serde_json::to_vec(self)?)
    }

    /// Log a session that starts connecting now; returns its entry's id.
    pub fn start(&mut self, host: &crate::Host, safe: Option<Uuid>, now: u64) -> Uuid {
        let id = Uuid::new_v4();
        self.entries.insert(
            0,
            Entry {
                id,
                host: host.id,
                label: host.label.clone(),
                user: host.username.clone(),
                address: if host.port == 22 {
                    host.hostname.clone()
                } else {
                    format!("{}:{}", host.hostname, host.port)
                },
                started: now,
                ended: None,
                outcome: Outcome::Connecting,
                bookmark: None,
                safe,
                events: Vec::new(),
            },
        );
        self.trim();
        id
    }

    /// Drop the oldest entries past [`KEEP`], never a bookmarked one.
    fn trim(&mut self) {
        let mut plain = 0;
        self.entries.retain(|e| {
            if e.bookmark.is_some() {
                return true;
            }
            plain += 1;
            plain <= KEEP
        });
    }

    /// Mark an entry with a note (trimmed), or unmark it with `None`.
    pub fn bookmark(&mut self, id: Uuid, note: Option<&str>) {
        if let Some(e) = self.get_mut(id) {
            e.bookmark = note.map(|n| n.trim().to_owned());
        }
        self.trim();
    }

    /// The session signed in.
    pub fn connected(&mut self, id: Uuid) {
        if let Some(e) = self.get_mut(id) {
            e.outcome = Outcome::Connected;
        }
    }

    /// The session's connection was lost at `now`.
    pub fn dropped(&mut self, id: Uuid, now: u64, why: String) {
        if let Some(e) = self.get_mut(id).filter(|e| e.ended.is_none()) {
            e.events.push(Event::Dropped { at: now, why });
        }
    }

    /// The session's connection came back at `now`.
    pub fn reconnected(&mut self, id: Uuid, now: u64) {
        if let Some(e) = self.get_mut(id).filter(|e| e.ended.is_none()) {
            e.events.push(Event::Reconnected { at: now });
        }
    }

    /// The session ended: closed after signing in, failed or cancelled
    /// before. Only the first end counts.
    pub fn end(&mut self, id: Uuid, now: u64, failure: Option<Outcome>) {
        let Some(e) = self.get_mut(id) else { return };
        if e.ended.is_some() {
            return;
        }
        e.ended = Some(now);
        if e.outcome == Outcome::Connecting {
            e.outcome = failure.unwrap_or(Outcome::Cancelled);
        }
    }

    pub fn remove(&mut self, id: Uuid) {
        self.entries.retain(|e| e.id != id);
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Sessions a previous run left open (the app quit): ended when last
    /// seen is unknown, so they end where they started.
    pub fn close_dangling(&mut self) {
        for e in self.entries.iter_mut().filter(|e| e.ended.is_none()) {
            e.ended = Some(e.started);
            if e.outcome == Outcome::Connecting {
                e.outcome = Outcome::Cancelled;
            }
        }
    }

    fn get_mut(&mut self, id: Uuid) -> Option<&mut Entry> {
        self.entries.iter_mut().find(|e| e.id == id)
    }
}

/// Now, in Unix seconds.
pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Host;

    fn host(port: u16) -> Host {
        let mut h = Host::new("web", "web.example", "deploy");
        h.port = port;
        h
    }

    #[test]
    fn a_session_is_logged_newest_first_with_its_address() {
        let mut h = History::default();
        let a = h.start(&host(22), None, 100);
        let b = h.start(&host(2222), None, 200);
        assert_eq!(h.entries[0].id, b);
        assert_eq!(h.entries[0].address, "web.example:2222");
        assert_eq!(h.entries[1].id, a);
        assert_eq!(h.entries[1].address, "web.example");
        assert_eq!(h.entries[1].outcome, Outcome::Connecting);
    }

    #[test]
    fn drops_and_returns_are_kept_in_order_while_it_is_open() {
        let mut h = History::default();
        let e = h.start(&host(22), None, 100);
        h.connected(e);
        h.dropped(e, 200, "no answer to keepalive".into());
        h.reconnected(e, 230);
        assert!(!h.entries[0].ended_dropped());
        h.dropped(e, 300, "network error".into());
        h.end(e, 400, None);
        // Nothing is added once it has ended.
        h.reconnected(e, 500);
        let entry = &h.entries[0];
        assert_eq!(
            entry.events,
            vec![
                Event::Dropped {
                    at: 200,
                    why: "no answer to keepalive".into()
                },
                Event::Reconnected { at: 230 },
                Event::Dropped {
                    at: 300,
                    why: "network error".into()
                },
            ]
        );
        assert!(entry.ended_dropped());
    }

    #[test]
    fn an_entry_without_events_reads_and_writes_as_before() {
        let mut h = History::default();
        let e = h.start(&host(22), None, 100);
        let json = serde_json::to_string(&h).unwrap_or_default();
        assert!(!json.contains("events"));
        let back: History = serde_json::from_str(&json).unwrap_or_default();
        assert_eq!(back.entries[0].id, e);
        assert!(back.entries[0].events.is_empty());
    }

    #[test]
    fn a_session_ends_once_with_its_outcome_and_duration() {
        let mut h = History::default();
        let ok = h.start(&host(22), None, 100);
        h.connected(ok);
        h.end(ok, 160, None);
        h.end(ok, 999, Some(Outcome::Failed("late".into())));
        assert_eq!(h.entries[0].outcome, Outcome::Connected);
        assert_eq!(h.entries[0].duration(), Some(60));

        let bad = h.start(&host(22), None, 200);
        h.end(bad, 203, Some(Outcome::Failed("refused".into())));
        assert_eq!(h.entries[0].outcome, Outcome::Failed("refused".into()));

        let left = h.start(&host(22), None, 300);
        h.end(left, 301, None);
        assert_eq!(h.entries[0].outcome, Outcome::Cancelled);
    }

    #[test]
    fn the_log_keeps_the_newest_entries_only() {
        let mut h = History::default();
        for t in 0..(KEEP as u64 + 10) {
            h.start(&host(22), None, t);
        }
        assert_eq!(h.entries.len(), KEEP);
        assert_eq!(h.entries[0].started, KEEP as u64 + 9);
    }

    #[test]
    fn a_bookmarked_entry_outlives_the_limit_and_keeps_its_note() {
        let mut h = History::default();
        let marked = h.start(&host(22), None, 0);
        h.bookmark(marked, Some("  the migration  "));
        for t in 1..=(KEEP as u64 + 10) {
            h.start(&host(22), None, t);
        }
        assert_eq!(h.entries.len(), KEEP + 1);
        let kept = h.entries.iter().find(|e| e.id == marked).expect("kept");
        assert_eq!(kept.bookmark.as_deref(), Some("the migration"));
        h.bookmark(marked, None);
        assert_eq!(h.entries.len(), KEEP);
        assert!(h.entries.iter().all(|e| e.id != marked));
    }

    #[test]
    fn an_old_log_without_bookmarks_still_reads() {
        let old = r#"{"entries":[{"id":"6f1c2a3e-1d2b-4c5d-8e9f-0a1b2c3d4e5f","host":"6f1c2a3e-1d2b-4c5d-8e9f-0a1b2c3d4e50","label":"web","user":"deploy","address":"web.example","started":5,"outcome":{"kind":"cancelled"}}]}"#;
        let h: History = serde_json::from_str(old).expect("reads");
        assert!(h.entries[0].bookmark.is_none() && h.entries[0].safe.is_none());
    }

    #[test]
    fn sessions_left_open_by_a_quit_are_closed_on_the_next_start() {
        let mut h = History::default();
        let open = h.start(&host(22), None, 100);
        h.connected(open);
        let connecting = h.start(&host(22), None, 200);
        h.close_dangling();
        assert_eq!(h.entries[1].ended, Some(100));
        assert_eq!(h.entries[1].outcome, Outcome::Connected);
        assert_eq!(h.entries[0].outcome, Outcome::Cancelled);
        assert_eq!(h.entries[0].id, connecting);
    }

    #[test]
    fn the_log_reads_back_what_it_wrote() {
        let mut h = History::default();
        let id = h.start(&host(22), None, 100);
        h.end(id, 101, Some(Outcome::Failed("no route".into())));
        let back: History = serde_json::from_slice(&serde_json::to_vec(&h).unwrap()).unwrap();
        assert_eq!(back, h);
    }
}

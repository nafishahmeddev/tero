//! The last conversation with AI on each host, kept in its safe so that it
//! can go on after a restart. Rules T9 and T10: docs/design/ai-thread.md.
use super::Safe;
use serde::{Deserialize, Deserializer, Serialize};
use tero_ai::{AiPolicy, Thread};
use uuid::Uuid;

/// The most that is kept of one, in bytes of text.
pub const ROOM: usize = 64 * 1024;
/// How long one is kept, in seconds: 7 days.
pub const FOR: u64 = 7 * 24 * 60 * 60;

/// One conversation. Its texts are masked already.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Talk {
    pub host: Uuid,
    /// When it last went on, in Unix seconds.
    pub at: u64,
    pub thread: Thread,
}

/// Those that can be read: one of another version's making is let go and
/// never keeps the safe from opening.
pub(super) fn readable<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Talk>, D::Error> {
    let all = Vec::<serde_json::Value>::deserialize(d)?;
    let read = |v| serde_json::from_value(v).ok();
    Ok(all.into_iter().filter_map(read).collect())
}

impl Safe {
    /// Keep `thread` as the conversation on `host`, in place of the last.
    pub fn keep_talk(&mut self, host: Uuid, thread: &Thread, now: u64) {
        self.forget_talk(host);
        self.ai_talks.push(Talk {
            host,
            at: now,
            thread: thread.fit(ROOM).into_owned(),
        });
    }

    /// The conversation on `host`, unless it is too old.
    pub fn talk(&self, host: Uuid, now: u64) -> Option<&Talk> {
        let fresh = |t: &&Talk| t.host == host && now.saturating_sub(t.at) <= FOR;
        self.ai_talks.iter().find(fresh)
    }

    pub fn forget_talk(&mut self, host: Uuid) {
        self.ai_talks.retain(|t| t.host != host);
    }

    /// Let go of what may not be kept: everything unless `remember`, what
    /// is too old, and all from a host that is gone or never sends to AI.
    pub fn prune_talks(&mut self, remember: bool, now: u64) {
        let hosts = &self.hosts;
        let sends = |id| {
            let host = hosts.iter().find(|h| h.id == id);
            host.is_some_and(|h| h.ai == AiPolicy::Allow)
        };
        self.ai_talks
            .retain(|t| remember && now.saturating_sub(t.at) <= FOR && sends(t.host));
        let never = hosts.iter().filter(|h| h.ai != AiPolicy::Allow);
        for h in never {
            for t in &mut self.ai_talks {
                t.thread.take_host(&h.label);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Host;
    use tero_ai::{Part, Prepared, Ran, Source, Turn, prepare};

    fn p(text: &str) -> Prepared {
        prepare(text, Source::Output, AiPolicy::Allow).expect("prepared")
    }

    fn ran(output: &str, on: Option<&str>) -> Turn {
        Turn::Ran(Ran {
            command: Some(p("df -h")),
            folder: None,
            output: Part::Whole(p(output)),
            exit: Some(0),
            suggested: true,
            on: on.map(Into::into),
        })
    }

    fn thread(output: &str) -> Thread {
        let mut t = Thread::default();
        t.push(Turn::Asked {
            words: p("is it full?"),
            lines: Part::None,
        });
        t.push(ran(output, None));
        t
    }

    fn safe() -> (Safe, Uuid) {
        let h = Host::new("web", "10.0.0.1", "deploy");
        let id = h.id;
        let hosts = vec![h];
        (
            Safe {
                hosts,
                ..Safe::default()
            },
            id,
        )
    }

    #[test]
    fn a_conversation_comes_back_as_it_was_and_only_the_newest() {
        let (mut s, host) = safe();
        s.keep_talk(host, &thread("old"), 100);
        s.keep_talk(host, &thread("DB_PASSWORD=correct-horse"), 200);
        let json = serde_json::to_vec(&s).expect("written");
        assert!(!String::from_utf8_lossy(&json).contains("correct-horse"));
        let back: Safe = serde_json::from_slice(&json).expect("read");
        assert_eq!(back, s);
        assert_eq!(back.ai_talks.len(), 1);
        let talk = back.talk(host, 200).expect("kept");
        assert_eq!(talk.thread.began(), Some("is it full?"));
    }

    #[test]
    fn at_most_64_kb_is_kept() {
        let (mut s, host) = safe();
        s.keep_talk(host, &thread(&"x1 y2 z3\n".repeat(20_000)), 1);
        assert!(s.ai_talks[0].thread.len() <= ROOM);
        assert_eq!(s.ai_talks[0].thread.began(), Some("is it full?"));
    }

    #[test]
    fn it_is_let_go_after_7_days_with_its_host_or_when_told_to() {
        let kept = |change: fn(&mut Safe), remember, now| {
            let (mut s, host) = safe();
            s.keep_talk(host, &thread("a"), 100);
            change(&mut s);
            s.prune_talks(remember, now);
            s.ai_talks.len()
        };
        assert_eq!(kept(|_| {}, true, 100 + FOR), 1);
        assert_eq!(kept(|_| {}, true, 101 + FOR), 0);
        assert_eq!(kept(|_| {}, false, 100), 0);
        assert_eq!(kept(|s| s.hosts[0].ai = AiPolicy::NeverSend, true, 100), 0);
        assert_eq!(kept(|s| s.hosts.clear(), true, 100), 0);
        let (mut s, host) = safe();
        s.keep_talk(host, &thread("a"), 100);
        assert!(s.talk(host, 101 + FOR).is_none(), "nor offered before that");
    }

    #[test]
    fn what_another_host_printed_goes_when_that_one_never_sends() {
        let (mut s, host) = safe();
        let mut db = Host::new("db", "10.0.0.2", "deploy");
        db.ai = AiPolicy::NeverSend;
        s.hosts.push(db);
        let mut t = thread("mine");
        t.push(ran("theirs", Some("db")));
        s.keep_talk(host, &t, 1);
        s.prune_talks(true, 1);
        assert_eq!(s.ai_talks[0].thread, {
            let mut left = t;
            left.take_host("db");
            left
        });
        assert_eq!(s.ai_talks[0].thread.turns().len(), 2);
    }

    #[test]
    fn one_that_cannot_be_read_never_locks_the_safe() {
        let json = r#"{"hosts":[],"ai_talks":[{"host":"?","thread":7}]}"#;
        let s: Safe = serde_json::from_str(json).expect("opens");
        assert!(s.ai_talks.is_empty());
    }

    #[test]
    fn it_moves_with_its_host_and_a_copy_starts_without() {
        let (mut s, host) = safe();
        s.keep_talk(host, &thread("a"), 1);
        let mut to = Safe::default();
        s.move_host(host, &mut to, true);
        assert!(to.ai_talks.is_empty());
        let mut to = Safe::default();
        s.move_host(host, &mut to, false);
        assert!(s.ai_talks.is_empty() && to.talk(host, 1).is_some());
    }
}

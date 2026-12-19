//! What AI knows of a session: its thread, fed with every question,
//! answer and command as they happen. Rules T1–T7:
//! docs/design/ai-thread.md.
use tero_ai::{
    AiPolicy, HostFacts, Part, Prepared, Sight, Source, Task, TaskKind, Thread, Turn, TurnId,
    prepare,
};
use tero_term::Ran;
use tero_ui::components::first_words;

/// `text` ready to be sent, unless nothing is left of it.
pub fn ready(text: &str, source: Source) -> Option<Prepared> {
    prepare(text, source, AiPolicy::Allow).ok()
}

/// A question, and what the person lets go with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub kind: TaskKind,
    pub words: String,
    /// The lines it is about, when some were selected.
    pub lines: Option<String>,
    /// The folder the shell is in.
    pub folder: Option<String>,
    pub host: HostFacts,
}

impl Question {
    pub fn new(kind: TaskKind, words: impl Into<String>, host: HostFacts) -> Self {
        Self {
            kind,
            words: words.into(),
            lines: None,
            folder: None,
            host,
        }
    }

    fn turn(&self) -> Option<Turn> {
        let lines = self.lines.as_deref();
        Some(Turn::Asked {
            words: ready(&self.words, Source::Line)?,
            lines: lines.and_then(|l| ready(l, Source::Selection)).into(),
        })
    }
}

/// `r` as the thread keeps it.
fn turn(r: &Ran, suggested: bool, on: Option<String>) -> Turn {
    let mut output = String::from_utf8_lossy(&r.output).into_owned();
    if r.cut {
        output.insert_str(0, "‹the start was left out›\r\n");
    }
    Turn::Ran(tero_ai::Ran {
        command: r.command.as_deref().and_then(|c| ready(c, Source::Line)),
        folder: r.folder.as_deref().and_then(|f| ready(f, Source::Line)),
        output: ready(&output, Source::Output).into(),
        exit: r.exit,
        suggested,
        on,
    })
}

/// What one of the things a model sees is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Question,
    Answer,
    Command,
}

/// One thing a model sees, for the list of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: TurnId,
    pub kind: Kind,
    /// Its first words, or the command.
    pub what: String,
    pub size: usize,
    /// Its text was left out to make room.
    pub left_out: bool,
    /// It always goes: the question it all began with.
    pub stays: bool,
}

fn entry(id: TurnId, turn: &Turn, stays: bool) -> Entry {
    let first = |p: &Prepared| {
        let line = p.text().lines().find(|l| !l.trim().is_empty());
        line.unwrap_or_default().trim().to_owned()
    };
    let (kind, what, part) = match turn {
        Turn::Asked { words, lines } => (Kind::Question, first(words), lines),
        Turn::Said { text, .. } => {
            let what = text.text().map(|p| first_words(p.text()));
            (Kind::Answer, what.unwrap_or_default(), text)
        }
        Turn::Ran(r) => {
            let what = r.command.as_ref().map(first);
            (Kind::Command, what.unwrap_or_default(), &r.output)
        }
    };
    let what = match kind {
        _ if !what.is_empty() => what,
        Kind::Question => "A question".to_owned(),
        Kind::Answer => "An answer".to_owned(),
        Kind::Command => "A command".to_owned(),
    };
    Entry {
        id,
        kind,
        what,
        size: turn.len(),
        left_out: *part == Part::LeftOut,
        stays,
    }
}

#[derive(Debug, Clone, Default)]
pub struct Conversation {
    thread: Thread,
    /// The number of the last command in it.
    heard: u64,
}

impl Conversation {
    /// Take in the commands of `ran` that ended since. The one numbered
    /// `suggested` was an answer's.
    pub fn hear<'a>(&mut self, ran: impl Iterator<Item = &'a Ran>, suggested: Option<u64>) {
        for r in ran.filter(|r| r.number > self.heard).collect::<Vec<_>>() {
            self.heard = r.number;
            self.thread.push(turn(r, suggested == Some(r.number), None));
        }
    }

    /// Take in an answer's command that ran in a session on `host`.
    pub fn hear_from(&mut self, host: String, ran: &Ran) {
        self.thread.push(turn(ran, true, Some(host)));
    }

    /// Nothing was asked yet, so nothing that runs is taken in.
    pub fn is_empty(&self) -> bool {
        self.thread.is_empty()
    }

    /// Add `q`, unless nothing is left of its words.
    pub fn ask(&mut self, q: &Question) -> Option<TurnId> {
        q.turn().map(|t| self.thread.push(t))
    }

    /// `q`, the last thing asked or what follows the last command, as the
    /// model is given it: at most `room` bytes.
    pub fn task(&self, q: &Question, room: usize) -> Task {
        Task {
            kind: q.kind,
            thread: self.thread.clone(),
            folder: q.folder.as_deref().and_then(|f| ready(f, Source::Line)),
            host: q.host.clone(),
        }
        .fit(room)
    }

    /// Add what the model said, with the `command` it gave.
    pub fn answer(&mut self, text: &str, command: Option<&str>) {
        let command = command.and_then(|c| ready(c, Source::Line));
        self.thread.push(Turn::Said {
            text: ready(text, Source::Selection).into(),
            commands: command.into_iter().collect(),
        });
    }

    /// Take a turn out: a question that was never sent or is asked again,
    /// or what the person doesn't want sent.
    pub fn take_out(&mut self, turn: TurnId) {
        self.thread.take(turn);
    }

    /// Start anew: nothing that happened so far, `ran` included, is sent
    /// again.
    pub fn begin_anew<'a>(&mut self, ran: impl Iterator<Item = &'a Ran>) {
        self.hear(ran, None);
        self.thread = Thread::default();
    }

    /// Go on from `thread`, kept from before: nothing `ran` so far in this
    /// session is part of it.
    pub fn go_on_from<'a>(&mut self, thread: Thread, ran: impl Iterator<Item = &'a Ran>) {
        self.begin_anew(ran);
        self.thread = thread;
    }

    /// What is worth keeping of it: nothing before the first answer.
    pub fn keeps(&self) -> Option<&Thread> {
        let said = |t: &Turn| matches!(t, Turn::Said { .. });
        self.thread.turns().any(said).then_some(&self.thread)
    }

    /// What a model with `room` sees of it.
    pub fn sight(&self, room: usize) -> Sight {
        self.thread.fit(room).sight()
    }

    /// The same one by one, oldest first.
    pub fn entries(&self, room: usize) -> Vec<Entry> {
        let all = self.thread.fit(room);
        let asked = |(id, t): (TurnId, &Turn)| matches!(t, Turn::Asked { .. }).then_some(id);
        let first = all.entries().find_map(asked);
        let of = |(id, t)| entry(id, t, Some(id) == first);
        all.entries().map(of).collect()
    }
}

/// The kinds of text a request sends. Agreeing to one kind says nothing
/// of another. What was said before is of the same kinds, agreed to when
/// it went.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Kinds {
    words: bool,
    folder: bool,
    ran: bool,
    selection: bool,
}

impl Kinds {
    pub fn of(task: &Task) -> Self {
        let any = |f: fn(&Turn) -> bool| task.thread.turns().any(f);
        Self {
            words: true,
            folder: task.folder.is_some(),
            ran: any(|t| matches!(t, Turn::Ran(_))),
            selection: any(|t| {
                matches!(
                    t,
                    Turn::Asked {
                        lines: Part::Whole(_),
                        ..
                    }
                )
            }),
        }
    }

    pub fn within(self, o: Self) -> bool {
        (!self.words || o.words)
            && (!self.folder || o.folder)
            && (!self.ran || o.ran)
            && (!self.selection || o.selection)
    }

    pub fn or(self, o: Self) -> Self {
        Self {
            words: self.words || o.words,
            folder: self.folder || o.folder,
            ran: self.ran || o.ran,
            selection: self.selection || o.selection,
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn ran(number: u64, command: &str, output: &str, exit: i32) -> Ran {
        Ran {
            number,
            command: Some(command.into()),
            folder: Some("/srv".into()),
            output: output.into(),
            cut: false,
            exit: Some(exit),
            failed: (exit != 0).then(|| format!("Exit {exit}")),
        }
    }

    fn ask(words: &str) -> Question {
        Question::new(TaskKind::Ask, words, HostFacts::default())
    }

    fn sent(c: &Conversation, q: &Question) -> String {
        tero_ai::prompt::shown(&c.task(q, usize::MAX))
    }

    #[test]
    fn every_question_sends_all_that_happened_in_order() {
        let mut c = Conversation::default();
        let mut all = vec![ran(1, "curl localhost", "502\n", 0)];
        c.hear(all.iter(), None);
        c.ask(&ask("why 502?"));
        c.answer("Look at it.", Some("systemctl status api"));
        all.push(ran(2, "systemctl status api", "failed\n", 3));
        c.hear(all.iter(), Some(2));
        all.push(ran(3, "ls", "a b\n", 0));
        for kind in [TaskKind::Ask, TaskKind::Fix, TaskKind::Explain] {
            let mut c = c.clone();
            c.hear(all.iter(), None);
            let q = Question {
                kind,
                ..ask("next?")
            };
            c.ask(&q);
            let shown = sent(&c, &q);
            let mut at = 0;
            for s in [
                "The person ran a command in /srv:",
                "curl localhost",
                "502",
                "why 502?",
                "Look at it.",
                "Your command was run",
                "failed",
                "The person ran a command",
                "a b",
                "Question: next?",
            ] {
                at += shown[at..]
                    .find(s)
                    .unwrap_or_else(|| panic!("{s} in {shown}"));
            }
            assert_eq!(shown.matches("curl localhost").count(), 1, "once each");
        }
    }

    #[test]
    fn what_is_taken_out_is_not_sent() {
        let mut c = Conversation::default();
        c.hear([ran(1, "ls", "a b", 0)].iter(), None);
        let id = c.ask(&ask("what is a cron job?")).expect("asked");
        c.take_out(id);
        let q = ask("and?");
        c.ask(&q);
        assert!(!sent(&c, &q).contains("cron") && sent(&c, &q).contains("a b"));
        c.take_out(c.entries(usize::MAX)[0].id);
        assert!(!sent(&c, &q).contains("a b"));
        assert!(c.ask(&ask("  ")).is_none());
    }

    #[test]
    fn nothing_is_kept_unmasked_and_a_cut_start_is_said() {
        let mut c = Conversation::default();
        let mut r = ran(1, "deploy --token=abcdefgh1234", "API_KEY=abcdefgh1234", 1);
        r.cut = true;
        c.hear([r].iter(), None);
        assert!(!format!("{c:?}").contains("abcdefgh1234"));
        assert!(format!("{c:?}").contains("the start was left out"));
    }

    #[test]
    fn what_it_sees_is_what_is_sent() {
        let mut c = Conversation::default();
        let q = ask("why?");
        c.ask(&q);
        c.answer("\nSo.\nMore.", None);
        let much = "x y z\n".repeat(70);
        let all: Vec<Ran> = (1..=6).map(|n| ran(n, "make", &much, 0)).collect();
        c.hear(all.iter(), None);
        let s = c.sight(usize::MAX);
        assert_eq!((s.commands, s.answers, s.left_out), (6, 1, 0));
        let s = c.sight(2500);
        assert!(s.left_out > 0 && s.size <= 2500);
        assert_eq!(s, c.task(&q, 2500).thread.sight());
        let list = c.entries(2500);
        let kinds: Vec<_> = list.iter().take(3).map(|e| e.kind).collect();
        assert_eq!(kinds, [Kind::Question, Kind::Answer, Kind::Command]);
        assert!(list[0].stays && list[1..].iter().all(|e| !e.stays));
        assert_eq!(list.iter().filter(|e| e.left_out).count(), s.left_out);
    }

    #[test]
    fn a_new_conversation_knows_nothing_of_what_came_before() {
        let mut c = Conversation::default();
        let mut all = vec![ran(1, "ls", "a b", 0)];
        c.hear(all.iter(), None);
        c.ask(&ask("what is this?"));
        all.push(ran(2, "cat old", "secret plans", 0));
        c.begin_anew(all.iter());
        assert!(c.is_empty());
        all.push(ran(3, "uptime", "up 3 days", 0));
        c.hear(all.iter(), None);
        let q = ask("and now?");
        c.ask(&q);
        let shown = sent(&c, &q);
        assert!(shown.contains("up 3 days"));
        for old in ["a b", "what is this", "secret plans"] {
            assert!(!shown.contains(old), "{old} in {shown}");
        }
    }

    #[test]
    fn only_a_new_kind_of_text_is_new() {
        let q = ask("why?");
        let mut c = Conversation::default();
        c.ask(&q);
        let words = Kinds::of(&c.task(&q, usize::MAX));
        assert!(!words.within(Kinds::default()) && words.within(words));
        c.hear([ran(1, "ls", "a", 0)].iter(), None);
        let more = Kinds::of(&c.task(&q, usize::MAX));
        assert!(!more.within(words) && words.within(more));
        assert_eq!(words.or(more), more);
    }
}

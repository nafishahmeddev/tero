//! What AI knows of a session: its thread, fed with every question,
//! answer and command as they happen. Rules T1–T7:
//! docs/design/ai-thread.md.
use tero_ai::{
    AiPolicy, HostFacts, Part, Prepared, Sight, Source, Task, TaskKind, Thread, Turn, TurnId,
    prepare,
};
use tero_term::Ran;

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
    /// All that happened before goes with it.
    pub goes_on: bool,
}

impl Question {
    pub fn new(kind: TaskKind, words: impl Into<String>, host: HostFacts) -> Self {
        Self {
            kind,
            words: words.into(),
            lines: None,
            folder: None,
            host,
            goes_on: true,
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

    /// `q`, the last thing asked, as the model is given it: at most
    /// `room` bytes.
    pub fn task(&self, q: &Question, room: usize) -> Option<Task> {
        let thread = if q.goes_on {
            self.thread.clone()
        } else {
            let mut alone = Thread::default();
            alone.push(q.turn()?);
            alone
        };
        let folder = q.folder.as_deref().and_then(|f| ready(f, Source::Line));
        Some(
            Task {
                kind: q.kind,
                thread,
                folder,
                host: q.host.clone(),
            }
            .fit(room),
        )
    }

    /// Add what the model said, with its `commands`.
    pub fn answer<'a>(&mut self, text: &str, commands: impl Iterator<Item = &'a str>) {
        self.thread.push(Turn::Said {
            text: ready(text, Source::Selection).into(),
            commands: commands.filter_map(|c| ready(c, Source::Line)).collect(),
        });
    }

    /// A question was never sent, or is asked again.
    pub fn take_back(&mut self, asked: TurnId) {
        self.thread.take(asked);
    }

    /// What a model with `room` would see of it, with `ran`.
    pub fn sight<'a>(&self, ran: impl Iterator<Item = &'a Ran>, room: usize) -> Sight {
        let mut now = self.clone();
        now.hear(ran, None);
        now.thread.fit(room).sight()
    }
}

/// The kinds of text a request sends. Agreeing to one kind says nothing
/// of another.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Kinds {
    words: bool,
    folder: bool,
    ran: bool,
    selection: bool,
    earlier: bool,
}

impl Kinds {
    pub fn of(task: &Task) -> Self {
        let any = |f: fn(&Turn) -> bool| task.thread.turns().any(f);
        let asked = |t: &&Turn| matches!(t, Turn::Asked { .. });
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
            earlier: task.thread.turns().filter(asked).count() > 1,
        }
    }

    pub fn within(self, o: Self) -> bool {
        (!self.words || o.words)
            && (!self.folder || o.folder)
            && (!self.ran || o.ran)
            && (!self.selection || o.selection)
            && (!self.earlier || o.earlier)
    }

    pub fn or(self, o: Self) -> Self {
        Self {
            words: self.words || o.words,
            folder: self.folder || o.folder,
            ran: self.ran || o.ran,
            selection: self.selection || o.selection,
            earlier: self.earlier || o.earlier,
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
        let task = c.task(q, usize::MAX).expect("task");
        tero_ai::prompt::shown(&task)
    }

    #[test]
    fn every_question_sends_all_that_happened_in_order() {
        let mut c = Conversation::default();
        let mut all = vec![ran(1, "curl localhost", "502\n", 0)];
        c.hear(all.iter(), None);
        c.ask(&ask("why 502?"));
        c.answer("Look at it.", ["systemctl status api"].into_iter());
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
    fn a_question_can_go_alone_and_one_taken_back_is_not_remembered() {
        let mut c = Conversation::default();
        c.hear([ran(1, "ls", "a b", 0)].iter(), None);
        let alone = Question {
            goes_on: false,
            ..ask("what is a cron job?")
        };
        let id = c.ask(&alone).expect("asked");
        assert!(!sent(&c, &alone).contains("a b"));
        c.take_back(id);
        let q = ask("and?");
        c.ask(&q);
        assert!(!sent(&c, &q).contains("cron"));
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
        c.ask(&ask("why?"));
        c.answer("So.", [].into_iter());
        let much = "x y z\n".repeat(70);
        let all: Vec<Ran> = (1..=6).map(|n| ran(n, "make", &much, 0)).collect();
        let s = c.sight(all.iter(), usize::MAX);
        assert_eq!((s.commands, s.answers, s.left_out), (6, 1, 0));
        let s = c.sight(all.iter(), 2500);
        assert!(s.left_out > 0 && s.size <= 2500);
        assert!(!format!("{c:?}").contains("make"), "only looked at");
    }

    #[test]
    fn only_a_new_kind_of_text_is_new() {
        let q = ask("why?");
        let mut c = Conversation::default();
        c.ask(&q);
        let words = Kinds::of(&c.task(&q, usize::MAX).expect("task"));
        assert!(!words.within(Kinds::default()) && words.within(words));
        c.hear([ran(1, "ls", "a", 0)].iter(), None);
        let more = Kinds::of(&c.task(&q, usize::MAX).expect("task"));
        assert!(!more.within(words) && words.within(more));
        assert_eq!(words.or(more), more);
    }
}

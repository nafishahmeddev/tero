//! The conversation a session has with AI: every question, answer and
//! command in the order it happened, and the part of it a model has room
//! for. Rules T1–T7: docs/design/ai-thread.md.

use crate::Prepared;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

/// Which turn, for as long as the thread lives.
pub type TurnId = u64;

/// One thing that happened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Turn {
    Asked {
        words: Prepared,
        /// The lines it is about, when some were selected.
        lines: Part,
    },
    Said {
        text: Part,
        /// The commands it gave, each one line.
        commands: Vec<Prepared>,
    },
    Ran(Ran),
}

/// A command that ran.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ran {
    pub command: Option<Prepared>,
    pub folder: Option<Prepared>,
    pub output: Part,
    pub exit: Option<i32>,
    /// An answer gave it; else the person typed it.
    pub suggested: bool,
    /// The other host it ran on.
    pub on: Option<String>,
}

/// A text that can be left out to make room.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Part {
    #[default]
    None,
    Whole(Prepared),
    /// There was one, and the model is told so.
    LeftOut,
}

impl From<Option<Prepared>> for Part {
    fn from(p: Option<Prepared>) -> Self {
        p.map_or(Part::None, Part::Whole)
    }
}

impl Part {
    pub fn text(&self) -> Option<&Prepared> {
        match self {
            Part::Whole(p) => Some(p),
            Part::None | Part::LeftOut => None,
        }
    }

    fn leave_out(&mut self) {
        if matches!(self, Part::Whole(_)) {
            *self = Part::LeftOut;
        }
    }
}

impl Turn {
    /// Every text in it.
    pub fn texts(&self) -> impl Iterator<Item = &Prepared> {
        let (a, b, many): (Option<&Prepared>, Option<&Prepared>, &[Prepared]) = match self {
            Turn::Asked { words, lines } => (Some(words), lines.text(), &[]),
            Turn::Said { text, commands } => (text.text(), None, commands),
            Turn::Ran(r) => (r.command.as_ref(), r.output.text(), r.folder.as_slice()),
        };
        a.into_iter().chain(b).chain(many)
    }

    pub fn len(&self) -> usize {
        self.texts().map(Prepared::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The server's text in it, which goes first when room is short.
    fn printed(&mut self) -> Option<&mut Part> {
        match self {
            Turn::Asked { lines, .. } => Some(lines),
            Turn::Ran(r) => Some(&mut r.output),
            Turn::Said { .. } => None,
        }
    }
}

/// Newest commands whose output goes last.
const NEWEST: usize = 3;
/// What a turn takes in a prompt besides its texts: its tags and names.
const FRAME: usize = 96;
/// The least that is kept of a text when it must be cut to fit.
const LEAST: usize = 1024;
/// The most a thread holds, whatever the model: above what any is sent.
pub const HELD: usize = 256 * 1024;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Thread {
    turns: Vec<(TurnId, Turn)>,
    next: TurnId,
    /// Turns that went whole to make room.
    gone: usize,
}

/// How much of a thread a model can see.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Sight {
    pub commands: usize,
    pub answers: usize,
    /// Texts and turns that were left out.
    pub left_out: usize,
    /// Bytes it takes of the room there is.
    pub size: usize,
}

impl Thread {
    /// Add what happened last.
    pub fn push(&mut self, turn: Turn) -> TurnId {
        let id = self.next;
        self.next += 1;
        self.turns.push((id, turn));
        if self.size() > HELD {
            self.make_room(HELD);
        }
        id
    }

    /// Take a turn out, as if it never happened.
    pub fn take(&mut self, id: TurnId) -> Option<Turn> {
        let i = self.turns.iter().position(|(t, _)| *t == id)?;
        Some(self.turns.remove(i).1)
    }

    /// Take out every command that ran on another host called `host`.
    pub fn take_host(&mut self, host: &str) {
        let there = |t: &Turn| matches!(t, Turn::Ran(r) if r.on.as_deref() == Some(host));
        self.turns.retain(|(_, t)| !there(t));
    }

    /// The first words it began with.
    pub fn began(&self) -> Option<&str> {
        self.turns().find_map(|t| match t {
            Turn::Asked { words, .. } => Some(words.text()),
            _ => None,
        })
    }

    pub fn turns(&self) -> impl DoubleEndedIterator<Item = &Turn> + ExactSizeIterator {
        self.turns.iter().map(|(_, t)| t)
    }

    /// Its turns with what they are known by.
    pub fn entries(&self) -> impl Iterator<Item = (TurnId, &Turn)> {
        self.turns.iter().map(|(id, t)| (*id, t))
    }

    pub fn is_empty(&self) -> bool {
        self.turns.is_empty()
    }

    /// Turns that went whole to make room.
    pub fn gone(&self) -> usize {
        self.gone
    }

    /// Bytes of text in it.
    pub fn len(&self) -> usize {
        self.turns().map(Turn::len).sum()
    }

    /// What it takes of a model's room.
    fn size(&self) -> usize {
        self.len() + FRAME * self.turns.len()
    }

    /// What a model sees of it as it stands.
    pub fn sight(&self) -> Sight {
        let part = |p: &Part| usize::from(*p == Part::LeftOut);
        let mut s = Sight {
            left_out: self.gone,
            size: self.size(),
            ..Sight::default()
        };
        for t in self.turns() {
            match t {
                Turn::Asked { lines, .. } => s.left_out += part(lines),
                Turn::Said { text, .. } => {
                    s.answers += 1;
                    s.left_out += part(text);
                }
                Turn::Ran(r) => {
                    s.commands += 1;
                    s.left_out += part(&r.output);
                }
            }
        }
        s
    }

    /// The part of it that takes at most `room` bytes.
    pub fn fit(&self, room: usize) -> Cow<'_, Self> {
        if self.size() <= room {
            return Cow::Borrowed(self);
        }
        let mut cut = self.clone();
        cut.make_room(room);
        Cow::Owned(cut)
    }

    /// Cut to `room`, the least useful first: old output, then the words
    /// of old answers, then the oldest turns, then the newest output but
    /// the last. The question it began with and the newest stay.
    fn make_room(&mut self, room: usize) {
        let asked = |(id, t): &(TurnId, Turn)| matches!(t, Turn::Asked { .. }).then_some(*id);
        let first = self.turns.iter().find_map(asked);
        let last = self.turns.iter().rev().find_map(asked);
        let ran = |(id, t): &(TurnId, Turn)| matches!(t, Turn::Ran(_)).then_some(*id);
        let mut newest: Vec<TurnId> = self.turns.iter().rev().filter_map(ran).collect();
        newest.truncate(NEWEST);
        newest.reverse();

        let quiet = |t: &mut Turn| {
            if let Some(p) = t.printed() {
                p.leave_out();
            }
        };
        let brief = |t: &mut Turn| {
            if let Turn::Said { text, .. } = t {
                text.leave_out();
            }
        };
        let pinned = |id: TurnId| Some(id) == first || Some(id) == last;
        let recent = |id: TurnId| newest.contains(&id);
        let older = |id: TurnId| recent(id) && newest.last() != Some(&id);
        self.empty_oldest(room, |id| Some(id) != last && !recent(id), quiet);
        self.empty_oldest(room, |_| true, brief);
        self.drop_oldest(room, |id| !pinned(id) && !recent(id));
        self.empty_oldest(room, older, quiet);
        self.drop_oldest(room, older);
        self.shorten(room);
    }

    /// `empty` the turns `may` names, oldest first, until it takes `room`.
    fn empty_oldest(
        &mut self,
        room: usize,
        may: impl Fn(TurnId) -> bool,
        empty: impl Fn(&mut Turn),
    ) {
        let mut over = self.size().saturating_sub(room);
        for (_, t) in self.turns.iter_mut().filter(|(id, _)| may(*id)) {
            if over == 0 {
                return;
            }
            let was = t.len();
            empty(t);
            over = over.saturating_sub(was - t.len());
        }
    }

    /// Drop turns `may` names, oldest first, until it takes `room`.
    fn drop_oldest(&mut self, room: usize, may: impl Fn(TurnId) -> bool) {
        let mut over = self.size().saturating_sub(room);
        let before = self.turns.len();
        self.turns.retain(|(id, t)| {
            if over == 0 || !may(*id) {
                return true;
            }
            over = over.saturating_sub(t.len() + FRAME);
            false
        });
        self.gone += before - self.turns.len();
    }

    /// Cut the start of the longest output left, until it takes `room`.
    fn shorten(&mut self, room: usize) {
        loop {
            let over = self.size().saturating_sub(room);
            let parts = self.turns.iter_mut().filter_map(|(_, t)| t.printed());
            let texts = parts.filter_map(|p| match p {
                Part::Whole(p) => Some(p),
                Part::None | Part::LeftOut => None,
            });
            match texts.max_by_key(|p| p.len()) {
                Some(p) if over > 0 && p.len() > LEAST => {
                    p.keep_end(p.len().saturating_sub(over).max(LEAST));
                }
                _ => return,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AiPolicy, Source, prepare};

    fn p(s: &str) -> Prepared {
        prepare(s, Source::Output, AiPolicy::Allow).expect("prepared")
    }

    fn asked(words: &str) -> Turn {
        Turn::Asked {
            words: p(words),
            lines: Part::None,
        }
    }

    fn said(text: &str, command: &str) -> Turn {
        Turn::Said {
            text: Part::Whole(p(text)),
            commands: vec![p(command)],
        }
    }

    fn ran(command: &str, output: &str) -> Turn {
        Turn::Ran(Ran {
            command: Some(p(command)),
            folder: None,
            output: Part::Whole(p(output)),
            exit: Some(1),
            suggested: true,
            on: None,
        })
    }

    /// Five rounds of question, answer and command, and a last question.
    fn long() -> Thread {
        let mut t = Thread::default();
        let much = "x1 y2\n".repeat(50);
        for i in 0..5 {
            t.push(asked(&format!("question {i}")));
            t.push(said(&format!("answer {i} {much}"), &format!("given {i}")));
            t.push(ran(&format!("ran {i}"), &format!("{much}printed {i}")));
        }
        t.push(asked("and now?"));
        t
    }

    fn all(t: &Thread) -> String {
        let texts = t.turns().flat_map(Turn::texts);
        texts.map(Prepared::text).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn what_fits_is_whole_and_in_the_order_it_happened() {
        let t = long();
        assert!(matches!(t.fit(t.size()), Cow::Borrowed(_)));
        let text = all(&t);
        let at = |s: &str| text.find(s).unwrap_or_else(|| panic!("{s}"));
        assert!(at("question 0") < at("answer 0"));
        assert!(at("answer 0") < at("given 0"));
        assert!(at("ran 0") < at("question 1"));
        assert!(at("ran 4") < at("and now?"));
        assert_eq!(t.sight().left_out, 0);
    }

    #[test]
    fn each_kind_of_text_goes_in_its_turn() {
        let t = long();
        // A little over: the oldest output alone, and it says so.
        let a = t.fit(t.size() - 1);
        let text = all(&a);
        assert!(!text.contains("printed 0") && text.contains("printed 1"));
        assert!(text.contains("ran 0") && text.contains("answer 0"));
        assert_eq!((a.sight().left_out, a.sight().commands), (1, 5));
        // The outputs of all but the newest three, then old answers.
        let b = t.fit(t.size() - 900);
        let text = all(&b);
        assert!(!text.contains("printed 1") && text.contains("printed 2"));
        assert!(!text.contains("answer 0") && text.contains("given 0"));
        assert!(text.contains("answer 2"));
        // Every answer's words, then the oldest turns.
        let c = t.fit(2000);
        let text = all(&c);
        assert!(!text.contains("answer 4") && text.contains("given 4"));
        assert!(!text.contains("ran 0") && text.contains("question 0"));
        assert!(text.contains("printed 2"), "the newest three stay longest");
        assert!(c.gone() > 0);
        // At last only the two questions and the last command.
        let d = t.fit(700);
        let text = all(&d);
        assert!(text.contains("question 0") && text.contains("and now?"));
        assert!(text.contains("printed 4") && !text.contains("ran 3"));
        assert_eq!(d.turns().len() + d.gone(), t.turns().len());
        for (room, cut) in [(t.size() - 1, a), (2000, c), (700, d)] {
            assert!(cut.size() <= room, "{} in {room}", cut.size());
        }
    }

    #[test]
    fn the_two_questions_stay_however_small_the_room() {
        let t = long();
        let text = all(&t.fit(0));
        assert!(text.contains("question 0") && text.contains("and now?"));
        let mut one = Thread::default();
        one.push(asked("only"));
        assert_eq!(all(&one.fit(0)), "only");
    }

    #[test]
    fn the_lines_asked_about_now_are_shortened_and_not_left_out() {
        let mut t = Thread::default();
        let lines = "a b c d\n".repeat(1000);
        for _ in 0..2 {
            t.push(Turn::Asked {
                words: p("what is this?"),
                lines: Part::Whole(
                    prepare(&lines, Source::Selection, AiPolicy::Allow).expect("lines"),
                ),
            });
        }
        let cut = t.fit(LEAST + 600);
        let parts: Vec<_> = cut
            .turns()
            .map(|t| match t {
                Turn::Asked { lines, .. } => lines,
                _ => panic!(),
            })
            .collect();
        assert_eq!(parts[0], &Part::LeftOut);
        assert!(parts[1].text().is_some_and(|p| p.lines_left_out() > 0));
    }

    #[test]
    fn a_turn_taken_out_is_not_there_and_a_long_thread_is_held_to_a_size() {
        let mut t = Thread::default();
        let first = t.push(asked("first"));
        let wrong = t.push(asked("never mind"));
        assert!(t.take(wrong).is_some() && t.take(wrong).is_none());
        assert!(!all(&t).contains("never mind"));
        assert_ne!(t.push(asked("next")), wrong, "ids are not used again");
        let big = "some words here\n".repeat(60);
        for _ in 0..400 {
            t.push(ran("make", &big));
        }
        assert!(t.size() <= HELD);
        assert!(all(&t).starts_with("first"), "{first}");
        assert!(t.sight().left_out > 0);
    }
}

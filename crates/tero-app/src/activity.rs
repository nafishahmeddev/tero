//! What a session did while it was out of sight, for its tab's mark:
//! rings are what is still going on, dots are what happened. "Out of
//! sight" is its tab not in front, or Tero not the app in front; looking
//! at it clears what happened.
use std::time::Duration;
use tero_term::Terminal;
use tero_ui::components::{Activity, Progress};

/// How long a running command must be quiet before a line that asks is
/// taken as waiting for you.
pub const QUIET: Duration = Duration::from_secs(3);

/// What happened in a session since it was last seen.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Marks {
    pub waiting: bool,
    /// The newest command that failed, with its exit code.
    pub failed: Option<i32>,
    pub rang: bool,
    pub done: bool,
    pub output: bool,
}

impl Marks {
    /// Output arrived: it is new if unseen, and a command that was asking
    /// has moved on.
    pub fn output(&mut self, in_sight: bool) {
        self.waiting = false;
        self.output |= !in_sight;
    }

    pub fn bell(&mut self, in_sight: bool) {
        self.rang |= !in_sight;
    }

    /// A command ended with `exit` (none: the shell didn't say).
    pub fn ended(&mut self, exit: Option<i32>, in_sight: bool) {
        self.waiting = false;
        if in_sight {
            return;
        }
        match exit {
            Some(code) if code != 0 => self.failed = Some(code),
            _ => self.done = true,
        }
    }

    /// A running command looks like it asks something.
    pub fn asks(&mut self, in_sight: bool) {
        self.waiting |= !in_sight;
    }

    /// Looked at: what happened is known now.
    pub fn seen(&mut self) {
        *self = Marks::default();
    }

    /// The mark to show: the most pressing of what happened, else a ring
    /// while a command runs (`running`, with its progress if it says).
    pub fn shown(&self, running: Option<Option<Progress>>) -> Option<Activity> {
        let happened = [
            self.waiting.then_some(Activity::Waiting),
            self.failed.map(Activity::Failed),
            self.rang.then_some(Activity::Rang),
            self.done.then_some(Activity::Done),
            self.output.then_some(Activity::NewOutput),
            running.map(Activity::Running),
        ];
        Activity::first(happened.into_iter().flatten())
    }
}

/// A program's progress as the design system draws it.
pub fn progress(p: tero_term::Progress) -> Progress {
    match p {
        tero_term::Progress::Value(n) => Progress::Value(n),
        tero_term::Progress::Error(n) => Progress::Error(n),
        tero_term::Progress::Busy => Progress::Busy,
        tero_term::Progress::Paused(n) => Progress::Paused(n),
    }
}

/// What runs in `t`, for its ring: a command the shell reported, or a
/// program reporting progress; with that progress if there is one.
pub fn running(t: &Terminal) -> Option<Option<Progress>> {
    let shown = t.progress().map(progress);
    (t.running().is_some() || shown.is_some()).then_some(shown)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_marked_while_it_is_in_sight() {
        let mut m = Marks::default();
        m.output(true);
        m.bell(true);
        m.ended(Some(2), true);
        m.asks(true);
        assert_eq!(m, Marks::default());
        assert_eq!(m.shown(None), None);
    }

    #[test]
    fn the_most_pressing_of_what_happened_out_of_sight_shows() {
        let mut m = Marks::default();
        m.output(false);
        assert_eq!(m.shown(Some(None)), Some(Activity::NewOutput));
        m.ended(Some(0), false);
        assert_eq!(m.shown(None), Some(Activity::Done));
        m.bell(false);
        assert_eq!(m.shown(None), Some(Activity::Rang));
        m.ended(Some(2), false);
        assert_eq!(m.shown(None), Some(Activity::Failed(2)));
        m.asks(false);
        assert_eq!(m.shown(None), Some(Activity::Waiting));
    }

    #[test]
    fn output_moving_on_ends_waiting_and_a_look_clears_the_rest() {
        let mut m = Marks::default();
        m.asks(false);
        m.output(false);
        assert!(!m.waiting);
        assert_eq!(m.shown(None), Some(Activity::NewOutput));
        m.seen();
        assert_eq!(m.shown(None), None);
    }

    #[test]
    fn a_running_command_is_a_ring_until_something_happens() {
        let m = Marks::default();
        assert_eq!(m.shown(Some(None)), Some(Activity::Running(None)));
        assert_eq!(
            m.shown(Some(Some(Progress::Value(64)))),
            Some(Activity::Running(Some(Progress::Value(64))))
        );
    }

    #[test]
    fn a_program_reporting_progress_runs_even_without_command_marks() {
        let mut t = Terminal::new(40, 6, tero_term::Options::default());
        t.watch(true);
        assert_eq!(running(&t), None);
        t.feed(b"\x1b]9;4;1;64\x07");
        assert_eq!(running(&t), Some(Some(Progress::Value(64))));
        t.feed(b"\x1b]9;4;0\x07");
        assert_eq!(running(&t), None);
    }

    #[test]
    fn a_command_without_an_exit_code_is_done() {
        let mut m = Marks::default();
        m.ended(None, false);
        assert_eq!(m.shown(None), Some(Activity::Done));
    }
}

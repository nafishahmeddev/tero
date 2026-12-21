//! Watching sessions out of sight: what they did while unseen (their
//! tab's activity mark), cleared once they are looked at.
use super::{App, Message, Screen};
use crate::activity::QUIET;
use crate::session::{Happened, SessionId};
use std::time::Duration;

/// How often a running command is looked at for a question.
pub const LOOK: Duration = Duration::from_secs(1);

/// Tero becoming, or no longer being, the app in front.
pub fn window_focus(
    event: iced::Event,
    _status: iced::event::Status,
    _window: iced::window::Id,
) -> Option<Message> {
    match event {
        iced::Event::Window(iced::window::Event::Focused) => Some(Message::WindowFocus(true)),
        iced::Event::Window(iced::window::Event::Unfocused) => Some(Message::WindowFocus(false)),
        _ => None,
    }
}

impl App {
    /// Whether session `id` is being looked at: its tab in front, on the
    /// sessions screen, with Tero the app in front.
    pub(super) fn in_sight(&self, id: SessionId) -> bool {
        self.window_focused
            && self.screen == Screen::Sessions
            && self
                .tabs
                .active()
                .is_some_and(|w| w.sessions().any(|s| s == id))
    }

    /// Session `id` sent output, and may have rung or ended a command.
    pub(super) fn noted_output(&mut self, id: SessionId) {
        let in_sight = self.in_sight(id);
        let Some(s) = self.session_mut(id) else {
            return;
        };
        s.last_output = std::time::Instant::now();
        s.marks.output(in_sight);
        for h in &s.happened {
            match h {
                Happened::Bell => s.marks.bell(in_sight),
                Happened::Ended => {
                    let exit = s.terminal.ran().next_back().and_then(|r| r.exit);
                    s.marks.ended(exit, in_sight);
                }
                Happened::Started => {}
            }
        }
    }

    /// A running command quiet for a while, on a line that asks, is
    /// waiting for you.
    pub(super) fn look_for_questions(&mut self) {
        let ids: Vec<SessionId> = self
            .sessions
            .iter()
            .filter(|s| s.last_output.elapsed() >= QUIET && s.terminal.asks())
            .map(|s| s.id)
            .collect();
        for id in ids {
            let in_sight = self.in_sight(id);
            if let Some(s) = self.session_mut(id) {
                s.marks.asks(in_sight);
            }
        }
    }

    /// What is looked at now has been seen.
    pub(super) fn clear_seen(&mut self) {
        if !self.window_focused || self.screen != Screen::Sessions {
            return;
        }
        let Some(ids) = self.tabs.active().map(|w| w.sessions().collect::<Vec<_>>()) else {
            return;
        };
        for s in self.sessions.iter_mut().filter(|s| ids.contains(&s.id)) {
            s.marks.seen();
        }
    }
}

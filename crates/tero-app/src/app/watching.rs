//! Watching sessions out of sight: what they did while unseen (their
//! tab's activity mark), cleared once they are looked at.
use super::{App, Message, Screen};
use crate::activity::QUIET;
use crate::notify::{self, Notice};
use crate::platform::notify as system;
use crate::session::{Happened, SessionId};
use iced::Task;
use iced::futures::{Stream, StreamExt};
use std::time::{Duration, Instant};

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

/// Clicks on Tero's notifications, as messages.
pub fn notification_clicks() -> impl Stream<Item = Message> {
    system::clicks().map(Message::NotificationClicked)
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

    /// Session `id` sent output, and may have rung or ended a command,
    /// or a program in it asked to copy.
    pub(super) fn noted_output(&mut self, id: SessionId) -> Task<Message> {
        let in_sight = self.in_sight(id);
        let Some(s) = self.session_mut(id) else {
            return Task::none();
        };
        let now = Instant::now();
        s.last_output = now;
        s.marks.output(in_sight);
        let tab = s.label.clone();
        let mut notices = Vec::new();
        let (mut copies, mut too_big) = (Vec::new(), false);
        for h in &s.happened {
            match h {
                Happened::Bell => {
                    s.marks.bell(in_sight);
                    notices.push(notify::bell(&tab));
                }
                Happened::Ended => {
                    let ran = s.terminal.ran().next_back();
                    let exit = ran.and_then(|r| r.exit);
                    s.marks.ended(exit, in_sight);
                    let took = s
                        .command_started
                        .take()
                        .map(|t| now.saturating_duration_since(t));
                    let command = ran.and_then(|r| r.command.as_deref());
                    notices.extend(took.and_then(|d| notify::ended(&tab, command, exit, d)));
                }
                Happened::Started => s.command_started = Some(now),
                Happened::Notify { title, body } => {
                    notices.push(notify::program(&tab, title.as_deref(), body));
                }
                Happened::Copy(text) => copies.push(text.clone()),
                Happened::CopyTooBig => too_big = true,
            }
        }
        if !in_sight {
            for n in notices {
                self.raise(id, n);
            }
        }
        if too_big {
            self.copy_too_big(id);
        }
        let copied: Vec<Task<Message>> = copies
            .into_iter()
            .map(|text| self.copy_asked(id, text))
            .collect();
        Task::batch(copied)
    }

    /// Raise `n` for session `id`, if Settings and its host want it and
    /// its tab hasn't had one just before.
    fn raise(&mut self, id: SessionId, n: Notice) {
        let host = self
            .sessions
            .iter()
            .find(|s| s.id == id)
            .and_then(|s| s.host)
            .and_then(|h| self.lookup().host(h))
            .and_then(|h| h.notify);
        if !notify::wanted(n.kind, &self.settings.notify, host) {
            return;
        }
        let Some(s) = self.session_mut(id) else {
            return;
        };
        if s.notify_gate.pass(n.kind, Instant::now()) {
            system::show(id, &n.title, &n.body);
        }
    }

    /// Tero came to the front or left it; on coming back, Settings ›
    /// General looks again at whether notifications are allowed, as they
    /// may have just been changed in the system's settings.
    pub(super) fn window_focus(&mut self, on: bool) -> Task<Message> {
        self.window_focused = on;
        if on {
            return self.check_notifications();
        }
        Task::none()
    }

    /// While Settings › General is open: ask the system whether Tero may
    /// show notifications.
    pub(super) fn check_notifications(&self) -> Task<Message> {
        let general = self.preferences.open
            && self.preferences.section == crate::screen::settings::Section::General;
        if !general {
            return Task::none();
        }
        let asked = async { tokio::task::spawn_blocking(system::permission).await };
        Task::perform(asked, |p| {
            Message::NotifyPermission(p.unwrap_or(system::Permission::Unavailable))
        })
    }

    /// A notification was clicked: Tero and its session's tab come to
    /// the front.
    pub(super) fn notification_clicked(&mut self, id: SessionId) -> Task<Message> {
        let Some(tab) = self.tabs.of_session(id).map(|w| w.id) else {
            return Task::none();
        };
        self.screen = Screen::Sessions;
        self.select_tab(tab);
        iced::window::latest().and_then(iced::window::gain_focus)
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
            let Some(s) = self.session_mut(id) else {
                continue;
            };
            let before = s.marks.waiting;
            s.marks.asks(in_sight);
            if s.marks.waiting && !before {
                let command = s.terminal.running().flatten().map(str::to_owned);
                let n = notify::waiting(&s.label, command.as_deref());
                self.raise(id, n);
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

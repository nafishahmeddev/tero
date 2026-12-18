//! The connection log: each session's entry, kept as it connects, signs
//! in and ends (see `tero_core::history`), and the Logs page's actions.
use super::{App, MenuFor, Message};
use crate::screen::{hosts, logs};
use crate::session::SessionId;
use iced::Task;
use tero_core::history::{self, Outcome};
use tero_ui::Tone;

impl App {
    /// A session starts (or retries) connecting. A retry after a
    /// password or passphrase keeps the entry it already has.
    pub(super) fn log_start(&mut self, id: SessionId) {
        let Some(s) = self.sessions.iter().find(|s| s.id == id) else {
            return;
        };
        let open = s.log.is_some_and(|e| {
            self.history
                .entries
                .iter()
                .any(|x| x.id == e && x.ended.is_none())
        });
        if open {
            return;
        }
        let Some(host) = s.host.and_then(|h| self.lookup().host(h)).cloned() else {
            return;
        };
        // The safe it was opened from, while it is the one open.
        let from = self.safe.host(host.id).and(self.settings.shelf.current);
        let entry = self.history.start(&host, from, history::now());
        if let Some(s) = self.session_mut(id) {
            s.log = Some(entry);
        }
        self.save_history();
    }

    pub(super) fn log_connected(&mut self, id: SessionId) {
        if let Some(e) = self.log_of(id) {
            self.history.connected(e);
            self.save_history();
        }
    }

    /// The session ended; `failure` when it never signed in.
    pub(super) fn log_end(&mut self, id: SessionId, failure: Option<Outcome>) {
        if let Some(e) = self.log_of(id) {
            self.history.end(e, history::now(), failure);
            self.save_history();
        }
    }

    fn log_of(&self, id: SessionId) -> Option<uuid::Uuid> {
        self.sessions.iter().find(|s| s.id == id)?.log
    }

    pub(super) fn on_logs(&mut self, msg: logs::Message) -> Task<Message> {
        if let logs::Message::List(m) = msg {
            return self.on_listing(crate::screen::listing::Page::Logs, m);
        }
        match logs::update(&mut self.logs, &self.history, msg) {
            logs::Action::None => Task::none(),
            logs::Action::OrderMenu(at) => {
                self.open_menu(MenuFor::LogOrder, at);
                Task::none()
            }
            logs::Action::SafeMenu(at) => {
                self.open_menu(MenuFor::LogSafe, at);
                Task::none()
            }
            logs::Action::Bookmark(id, note) => {
                self.history.bookmark(id, note.as_deref());
                self.save_history();
                Task::none()
            }
            logs::Action::Connect(host) => {
                self.update(Message::Hosts(hosts::Message::Connect(host)))
            }
            logs::Action::Menu(id, at) => {
                self.open_menu(MenuFor::LogEntry(id), at);
                Task::none()
            }
        }
    }

    pub(super) fn remove_log_entry(&mut self, id: uuid::Uuid) {
        self.history.remove(id);
        if self.logs.selected == Some(id) {
            self.logs.selected = None;
        }
        self.save_history();
    }

    /// Whether an entry is bookmarked.
    pub(super) fn log_marked(&self, entry: uuid::Uuid) -> bool {
        self.history
            .entries
            .iter()
            .any(|e| e.id == entry && e.bookmark.is_some())
    }

    /// The host an entry was for, while it is still in the safe.
    pub(super) fn log_host(&self, entry: uuid::Uuid) -> Option<uuid::Uuid> {
        let e = self.history.entries.iter().find(|e| e.id == entry)?;
        self.safe.host(e.host).map(|h| h.id)
    }

    pub(super) fn save_history(&mut self) {
        if let Err(e) = self.history.save(&self.history_path) {
            self.toast(Tone::Warning, "Couldn't save the log", format!("{e:#}"));
        }
    }
}

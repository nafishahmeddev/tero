//! Copy from programs (OSC 52): a program on the server asks to put text
//! on the clipboard, and its host's setting says whether Tero asks you,
//! copies, or refuses. Reading the clipboard is always refused (the
//! terminal never passes such a request on).
use super::{App, Message};
use crate::session::SessionId;
use iced::Task;
use tero_core::model::CopyPolicy;
use tero_ui::Tone;

/// An answer to a program's request to copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyAnswer {
    Allow,
    /// Allow, and set the host to allow from now on.
    AlwaysAllow,
    Refuse,
}

/// What to do with a request, by the host's setting (`None`: a local
/// terminal, which asks).
pub fn decide(policy: Option<CopyPolicy>) -> CopyPolicy {
    policy.unwrap_or(CopyPolicy::Ask)
}

impl App {
    /// A program in session `id` asked to copy `text`.
    pub(super) fn copy_asked(&mut self, id: SessionId, text: String) -> Task<Message> {
        let Some(s) = self.sessions.iter().find(|s| s.id == id) else {
            return Task::none();
        };
        let policy = s.host.and_then(|h| self.lookup().host(h)).map(|h| h.copy);
        match decide(policy) {
            CopyPolicy::Never => Task::none(),
            CopyPolicy::Allow => self.copied_from(id, text),
            CopyPolicy::Ask => {
                // A newer request takes the place of one still open.
                if let Some(s) = self.session_mut(id) {
                    s.copy_ask = Some(text);
                }
                Task::none()
            }
        }
    }

    /// A program in session `id` asked to copy more than Tero takes.
    pub(super) fn copy_too_big(&mut self, id: SessionId) {
        let Some(label) = self
            .sessions
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.label.clone())
        else {
            return;
        };
        let mb = tero_term::COPY_MAX / (1024 * 1024);
        self.toast(
            Tone::Warning,
            "Copy refused",
            format!("{label} tried to copy more than {mb} MB."),
        );
    }

    /// Your answer to the request open in session `id`.
    pub(super) fn copy_answered(&mut self, id: SessionId, answer: CopyAnswer) -> Task<Message> {
        let Some(text) = self.session_mut(id).and_then(|s| s.copy_ask.take()) else {
            return Task::none();
        };
        match answer {
            CopyAnswer::Refuse => Task::none(),
            CopyAnswer::Allow => self.copied_from(id, text),
            CopyAnswer::AlwaysAllow => {
                let host = self
                    .sessions
                    .iter()
                    .find(|s| s.id == id)
                    .and_then(|s| s.host);
                if let Some(h) = host {
                    self.set_copy_policy(h, CopyPolicy::Allow);
                }
                self.copied_from(id, text)
            }
        }
    }

    /// Set whether programs on `host` may copy, there and in its open
    /// editor.
    fn set_copy_policy(&mut self, host: uuid::Uuid, policy: CopyPolicy) {
        if let Some(h) = self.safe.hosts.iter_mut().find(|h| h.id == host) {
            h.copy = policy;
            self.save();
        }
        if let Some(form) = self.editor.as_mut().filter(|f| f.id == Some(host)) {
            form.copy = policy;
        }
    }

    fn copied_from(&mut self, id: SessionId, text: String) -> Task<Message> {
        let label = self
            .sessions
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.label.clone())
            .unwrap_or_default();
        let size = tero_ui::format::bytes(text.len() as u64);
        self.toast(Tone::Success, format!("Copied from {label}"), size);
        iced::clipboard::write(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_local_terminal_asks_and_a_host_goes_by_its_setting() {
        assert_eq!(decide(None), CopyPolicy::Ask);
        for p in CopyPolicy::ALL {
            assert_eq!(decide(Some(p)), p);
        }
    }
}

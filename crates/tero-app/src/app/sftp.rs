//! The SFTP tab: its browser and the connection behind its remote side.
//!
//! The remote side has its own connection, made like a session's (host-key
//! and password prompts included) but with no shell. Prompts and saved
//! secrets are keyed by the attempt's id, from the same counter as
//! sessions, so the shared prompt flow serves both.
use super::{App, Message, Screen};
use crate::net::{self, ConnectError, UiVerifier};
use crate::screen::files;
use crate::session::SessionId;
use iced::Task;
use std::sync::Arc;
use tero_core::Connection;
use tero_core::keychain::SecretKind;
use tokio::sync::mpsc;
use uuid::Uuid;

/// The connection attempt the remote side waits on.
#[derive(Debug, Clone, Copy)]
pub(super) struct SftpLink {
    pub id: SessionId,
    pub host: Uuid,
}

impl App {
    /// Show the SFTP tab, starting its browser the first time.
    pub(super) fn open_sftp_tab(&mut self) -> Task<Message> {
        self.screen = Screen::Sftp;
        if self.sftp.is_some() {
            return Task::none();
        }
        let (browser, task) = files::Browser::new();
        self.sftp = Some(browser);
        task.map(Message::Sftp)
    }

    pub(super) fn on_sftp(&mut self, msg: files::Message) -> Task<Message> {
        match msg {
            files::Message::PickHost(host) => {
                let id = self.id();
                self.sftp_start(id, host)
            }
            files::Message::Menu(side, name, at) => {
                if let Some(b) = &mut self.sftp {
                    let _ = b.update(files::Message::Menu(side, name, at));
                }
                self.open_menu(super::MenuFor::File(side), at);
                Task::none()
            }
            files::Message::Disconnect => {
                self.sftp_link = None;
                if let Some(b) = &mut self.sftp {
                    b.disconnect();
                }
                Task::none()
            }
            msg => match &mut self.sftp {
                Some(b) => b.update(msg).map(Message::Sftp),
                None => Task::none(),
            },
        }
    }

    /// Whether `id` is the SFTP tab's connection attempt.
    pub(super) fn is_sftp_link(&self, id: SessionId) -> bool {
        self.sftp_link.is_some_and(|l| l.id == id)
    }

    /// Connect the remote side to `host` as attempt `id` (a retry after a
    /// password keeps its id).
    pub(super) fn sftp_start(&mut self, id: SessionId, host: Uuid) -> Task<Message> {
        let Some(label) = self.lookup().host(host).map(|h| h.label.clone()) else {
            return Task::none();
        };
        let open = self.open_sftp_tab();
        self.sftp_link = Some(SftpLink { id, host });
        if let Some(b) = &mut self.sftp {
            b.connecting(label);
        }
        let (tx, rx) = mpsc::unbounded_channel();
        // The SFTP side shows "Connecting" only; its steps are not drawn.
        let (steps, _) = mpsc::unbounded_channel();
        let connect = net::connect(
            self.safe_holding(host),
            host,
            self.secrets.clone(),
            Arc::new(UiVerifier(tx)),
            steps,
        );
        Task::batch([
            open,
            Task::perform(connect, move |r| Message::SftpConnected(id, r)),
            Task::run(net::receiver_stream(rx), move |ask| Message::Ask(id, ask)),
        ])
    }

    pub(super) fn on_sftp_connected(
        &mut self,
        id: SessionId,
        result: Result<net::Link, ConnectError>,
    ) -> Task<Message> {
        let Some(link) = self.sftp_link.filter(|l| l.id == id) else {
            return Task::none(); // an attempt the user already left
        };
        match result {
            Ok(net::Link(conn)) => {
                let saved = self.signed_in(id);
                let attach = self.attach_sftp(conn);
                Task::batch([saved, attach])
            }
            Err(ConnectError::NeedPassword(host)) => {
                self.find_secret(id, SecretKind::Password(host))
            }
            Err(ConnectError::NeedPassphrase(identity)) => {
                self.find_secret(id, SecretKind::Passphrase(identity))
            }
            Err(ConnectError::Cancelled) => {
                self.sftp_cancelled();
                Task::none()
            }
            Err(ConnectError::Refused(e)) => {
                if let Some(b) = &mut self.sftp {
                    b.connect_failed(e);
                }
                self.sign_in_failed(id, link.host)
            }
            Err(ConnectError::Failed(e)) => {
                if let Some(b) = &mut self.sftp {
                    b.connect_failed(e);
                }
                Task::none()
            }
        }
    }

    /// Browse the files of a session's server over its own connection.
    pub(super) fn sftp_from_session(&mut self, session: SessionId) -> Task<Message> {
        let Some((host, conn)) = self
            .sessions
            .iter()
            .find(|s| s.id == session)
            .and_then(|s| Some((s.host?, s.link.as_ref()?.ssh()?.conn.clone())))
        else {
            return Task::none();
        };
        let open = self.open_sftp_tab();
        let id = self.id();
        self.sftp_link = Some(SftpLink { id, host });
        Task::batch([open, self.attach_sftp(conn)])
    }

    fn attach_sftp(&mut self, conn: Arc<Connection>) -> Task<Message> {
        match &mut self.sftp {
            Some(b) => b.attach(conn).map(Message::Sftp),
            None => Task::none(),
        }
    }

    /// The user cancelled the password prompt of the SFTP connection.
    pub(super) fn sftp_cancelled(&mut self) {
        if let Some(b) = &mut self.sftp {
            b.connect_failed("Cancelled".into());
        }
    }
}

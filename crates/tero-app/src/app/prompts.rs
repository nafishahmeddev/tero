//! Questions only the user can answer: host keys, passwords, deletes.
use super::{App, Message, SafeMessage};
use crate::net::{Ask, ChallengeRequest, HostKeyRequest};
use crate::screen::{hosts, sessions};
use crate::session::{SessionId, Status};
use iced::widget::{column, row};
use iced::{Length, Task, alignment};
use std::sync::Arc;
use tero_core::keychain::{self as os_keychain, SecretKind};
use tero_ui::components::{
    AvatarSize, Button, TextField, avatar, check, code_block, dialog, typography,
};
use tero_ui::style::text::Class as TextClass;
use tero_ui::{Element, Icon, Tone, tokens};
use uuid::Uuid;

/// Something only the user can answer, shown one at a time.
pub(super) enum Prompt {
    HostKey {
        session: SessionId,
        req: Arc<HostKeyRequest>,
    },
    Secret {
        session: SessionId,
        target: SecretKind,
        remember: bool,
        value: String,
    },
    /// A server's sign-in question (keyboard-interactive), one answer per
    /// prompt.
    Challenge {
        session: SessionId,
        req: Arc<ChallengeRequest>,
        answers: Vec<String>,
    },
    DeleteHosts(Vec<Uuid>),
    /// Take a safe off the list.
    RemoveSafe(Uuid),
    /// The safe changed on disk after it was read, and a change of this
    /// window's is not saved yet.
    SafeChanged,
}

/// Run a blocking keychain operation off the UI thread.
pub(super) fn keychain_task(
    op: impl FnOnce() -> anyhow::Result<()> + Send + 'static,
) -> Task<Message> {
    Task::perform(
        async move {
            tokio::task::spawn_blocking(op)
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| format!("{e:#}")))
        },
        Message::KeychainDone,
    )
}

impl App {
    pub(super) fn push_ask(&mut self, session: SessionId, ask: Ask) {
        self.prompts.push_back(match ask {
            Ask::HostKey(req) => Prompt::HostKey { session, req },
            Ask::Challenge(req) => Prompt::Challenge {
                session,
                answers: vec![String::new(); req.challenge.prompts.len()],
                req,
            },
        })
    }

    pub(super) fn set_challenge_input(&mut self, i: usize, v: String) {
        if let Some(Prompt::Challenge { answers, .. }) = self.prompts.front_mut()
            && let Some(a) = answers.get_mut(i)
        {
            *a = v;
        }
    }

    /// Send the answers; the connection goes on (or the server asks
    /// another round).
    pub(super) fn submit_challenge(&mut self) {
        if matches!(self.prompts.front(), Some(Prompt::Challenge { .. }))
            && let Some(Prompt::Challenge { req, answers, .. }) = self.prompts.pop_front()
        {
            req.answer(Some(answers));
        }
    }

    pub(super) fn answer_host_key(&mut self, trust: bool) {
        if let Some(Prompt::HostKey { req, .. }) = self.prompts.front() {
            req.answer(trust);
            self.prompts.pop_front();
        }
    }

    pub(super) fn set_remember(&mut self, on: bool) {
        if let Some(Prompt::Secret { remember, .. }) = self.prompts.front_mut() {
            *remember = on;
        }
    }

    pub(super) fn on_saved_secret(
        &mut self,
        session: SessionId,
        kind: SecretKind,
        found: Option<String>,
    ) -> Task<Message> {
        match found {
            Some(value) => {
                self.from_keychain.entry(session).or_default().insert(kind);
                self.use_secret(kind, value);
                return self.update(Message::Reconnect(session));
            }
            None => self.ask_secret(session, kind),
        }
        Task::none()
    }

    pub(super) fn on_keychain_done(&mut self, result: Result<(), String>) {
        if let Err(e) = result {
            self.toast(Tone::Warning, "Keychain", e);
        }
    }

    pub(super) fn set_secret_input(&mut self, v: String) {
        if let Some(Prompt::Secret { value, .. }) = self.prompts.front_mut() {
            *value = v;
        }
    }

    pub(super) fn submit_secret(&mut self) -> Task<Message> {
        if let Some(Prompt::Secret {
            session,
            target,
            value,
            remember,
        }) = self.prompts.pop_front()
        {
            if remember {
                self.to_remember
                    .entry(session)
                    .or_default()
                    .push((target, value.clone()));
            }
            self.use_secret(target, value);
            return self.update(Message::Reconnect(session));
        }
        Task::none()
    }

    pub(super) fn cancel_prompt(&mut self) {
        match self.prompts.pop_front() {
            Some(Prompt::HostKey { req, .. }) => req.answer(false),
            Some(Prompt::Challenge { req, .. }) => req.answer(None),
            Some(Prompt::Secret { session, .. }) => {
                if self.is_sftp_link(session) {
                    self.sftp_cancelled();
                } else if self.sessions.iter().any(|s| s.id == session && s.is_away()) {
                    let _ = self.stop_trying(session, tero_core::reconnect::Stop::ByYou);
                } else if let Some(s) = self.session_mut(session) {
                    s.status = Status::Failed("Cancelled".into());
                }
            }
            _ => {}
        }
    }

    pub(super) fn confirm_delete(&mut self, yes: bool) -> Task<Message> {
        match self.prompts.pop_front() {
            Some(Prompt::DeleteHosts(ids)) if yes => {
                self.delete_hosts(&ids);
                for id in &ids {
                    self.secrets.passwords.remove(id);
                }
                keychain_task(move || {
                    for id in ids {
                        os_keychain::forget(SecretKind::Password(id))?;
                    }
                    Ok(())
                })
            }
            Some(Prompt::RemoveSafe(id)) if yes => self.remove_safe(id),
            _ => Task::none(),
        }
    }

    pub(super) fn use_secret(&mut self, kind: SecretKind, value: String) {
        match kind {
            SecretKind::Password(h) => self.secrets.passwords.insert(h, value),
            SecretKind::Passphrase(i) => self.secrets.passphrases.insert(i, value),
        };
    }

    pub(super) fn ask_secret(&mut self, session: SessionId, target: SecretKind) {
        self.prompts.push_back(Prompt::Secret {
            session,
            target,
            value: String::new(),
            remember: true,
        });
    }

    /// Try the system keychain first; prompt if nothing usable is saved.
    pub(super) fn find_secret(&mut self, session: SessionId, kind: SecretKind) -> Task<Message> {
        let tried = self
            .from_keychain
            .get(&session)
            .is_some_and(|t| t.contains(&kind));
        if tried {
            // The saved one didn't work: forget it and ask.
            self.ask_secret(session, kind);
            return keychain_task(move || os_keychain::forget(kind));
        }
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || os_keychain::load(kind))
                    .await
                    .ok()
                    .flatten()
            },
            move |found| Message::SavedSecret(session, kind, found),
        )
    }

    /// The question in front, when it belongs to a session on screen: it
    /// is asked inside that session's pane rather than in a dialog. (The
    /// SFTP tab's connection and deletes still ask in a dialog.)
    pub(super) fn asking(&self) -> Option<sessions::Asking<'_>> {
        let (session, question) = match self.prompts.front()? {
            Prompt::HostKey { session, req } => (
                *session,
                sessions::Question::HostKey {
                    host: req.host.as_str(),
                    port: req.port,
                    algorithm: req.algorithm.as_str(),
                    fingerprint: req.fingerprint.as_str(),
                    changed: req.changed,
                },
            ),
            Prompt::Secret {
                session,
                target,
                value,
                remember,
            } => {
                let (what, whose) = match target {
                    SecretKind::Password(_) => ("Password", self.secret_owner(*session)),
                    SecretKind::Passphrase(i) => (
                        "Passphrase",
                        self.safe
                            .identity(*i)
                            .and_then(|i| i.private_key_path.to_str())
                            .unwrap_or_default(),
                    ),
                };
                (
                    *session,
                    sessions::Question::Secret {
                        what,
                        whose,
                        value: value.as_str(),
                        remember: *remember,
                    },
                )
            }
            Prompt::Challenge {
                session,
                req,
                answers,
            } => (
                *session,
                sessions::Question::Challenge {
                    challenge: &req.challenge,
                    answers,
                },
            ),
            Prompt::DeleteHosts(_) | Prompt::RemoveSafe(_) | Prompt::SafeChanged => return None,
        };
        let shown = self
            .tabs
            .active()
            .is_some_and(|t| t.sessions().any(|s| s == session));
        shown.then_some(sessions::Asking { session, question })
    }

    /// "deploy@10.0.4.12": who a password is for, from the session's host.
    fn secret_owner(&self, session: SessionId) -> &str {
        self.sessions
            .iter()
            .find(|s| s.id == session)
            .and_then(|s| s.host.and_then(|h| self.lookup().host(h)))
            .map_or("", |h| h.hostname.as_str())
    }

    pub(super) fn prompt_view<'a>(&'a self, p: &'a Prompt) -> Element<'a, Message> {
        match p {
            Prompt::HostKey { req, .. } => {
                let (title, note, tone, icon) = if req.changed {
                    (
                        "Host key changed",
                        "The server presented a DIFFERENT key than last time. This can mean someone is intercepting the connection.",
                        Tone::Danger,
                        Icon::Warning,
                    )
                } else {
                    (
                        "Verify host key",
                        "First connection to this server. Check the fingerprint with its administrator if you can.",
                        Tone::Warning,
                        Icon::HostKey,
                    )
                };
                dialog(
                    title,
                    column![
                        row![
                            avatar(icon, tone, AvatarSize::Md),
                            column![
                                typography::label(format!("{}:{}", req.host, req.port))
                                    .class(TextClass::Primary),
                                typography::small(note)
                                    .wrapping(iced::widget::text::Wrapping::Word),
                            ]
                            .spacing(tokens::space::XXS)
                            .width(Length::Fill),
                        ]
                        .spacing(tokens::space::MD)
                        .align_y(alignment::Vertical::Center),
                        code_block(
                            column![
                                typography::caption(format!(
                                    "{} FINGERPRINT",
                                    req.algorithm.to_uppercase()
                                )),
                                typography::mono(req.fingerprint.as_str())
                                    .class(TextClass::Primary)
                                    .wrapping(iced::widget::text::Wrapping::Glyph),
                            ]
                            .spacing(tokens::space::SM)
                        ),
                    ]
                    .spacing(tokens::form::FIELD_GAP),
                    vec![
                        Button::secondary("Cancel")
                            .on_press(Message::HostKeyAnswer(false))
                            .into(),
                        if req.changed {
                            Button::danger("Connect anyway")
                                .on_press(Message::HostKeyAnswer(true))
                                .into()
                        } else {
                            Button::primary("Trust & connect")
                                .icon(Icon::Verified)
                                .on_press(Message::HostKeyAnswer(true))
                                .into()
                        },
                    ],
                    Message::PromptCancel,
                )
                .into()
            }
            Prompt::Secret {
                target,
                value,
                remember,
                ..
            } => {
                let (title, label, who) = match target {
                    SecretKind::Password(h) => {
                        let h = self.lookup().host(*h);
                        (
                            "Password",
                            "Password",
                            h.map(hosts::address).unwrap_or_default(),
                        )
                    }
                    SecretKind::Passphrase(i) => (
                        "Key passphrase",
                        "Passphrase",
                        self.safe
                            .identity(*i)
                            .map(|i| i.private_key_path.display().to_string())
                            .unwrap_or_default(),
                    ),
                };
                dialog(
                    title,
                    column![
                        typography::small(format!("For {who}.")),
                        TextField::new("", value)
                            .label(label)
                            .icon(Icon::Lock)
                            .secure(true)
                            .on_input(Message::SecretInput)
                            .on_submit(Message::SecretSubmit),
                        check(
                            "Remember in the system keychain",
                            *remember,
                            Message::SecretRemember
                        ),
                    ]
                    .spacing(tokens::form::FIELD_GAP),
                    vec![
                        Button::secondary("Cancel")
                            .on_press(Message::PromptCancel)
                            .into(),
                        Button::primary("Connect")
                            .icon(Icon::Connect)
                            .on_press(Message::SecretSubmit)
                            .into(),
                    ],
                    Message::PromptCancel,
                )
                .into()
            }
            Prompt::Challenge { req, answers, .. } => {
                let c = &req.challenge;
                let mut body = column![typography::small(format!("For {}.", c.host))]
                    .spacing(tokens::form::FIELD_GAP);
                if !c.instructions.trim().is_empty() {
                    body = body.push(
                        typography::small(c.instructions.trim())
                            .wrapping(iced::widget::text::Wrapping::Word),
                    );
                }
                for (i, p) in c.prompts.iter().enumerate() {
                    body = body.push(
                        TextField::new("", answers.get(i).map_or("", String::as_str))
                            .label(p.text.trim().trim_end_matches(':'))
                            .icon(if p.echo { Icon::User } else { Icon::Lock })
                            .secure(!p.echo)
                            .on_input(move |v| Message::ChallengeInput(i, v))
                            .on_submit(Message::ChallengeSubmit),
                    );
                }
                dialog(
                    if c.name.trim().is_empty() {
                        "Verification needed"
                    } else {
                        c.name.trim()
                    },
                    body,
                    vec![
                        Button::secondary("Cancel")
                            .on_press(Message::PromptCancel)
                            .into(),
                        Button::primary("Verify")
                            .icon(Icon::Connect)
                            .on_press(Message::ChallengeSubmit)
                            .into(),
                    ],
                    Message::PromptCancel,
                )
                .into()
            }
            Prompt::RemoveSafe(id) => {
                let entry = self.settings.shelf.entry(*id);
                let name = entry.map_or("this safe", |e| e.name.as_str());
                let made_here = entry.is_some_and(|e| e.file.is_relative());
                let body = if made_here {
                    format!(
                        "{name} leaves the list. Its file moves to the “removed” folder in Tero’s folder, so nothing is lost."
                    )
                } else {
                    format!("{name} leaves the list. Its file stays where it is.")
                };
                dialog(
                    "Remove safe",
                    typography::body(body),
                    vec![
                        Button::secondary("Cancel")
                            .on_press(Message::ConfirmDelete(false))
                            .into(),
                        Button::danger("Remove")
                            .icon(Icon::Delete)
                            .on_press(Message::ConfirmDelete(true))
                            .into(),
                    ],
                    Message::ConfirmDelete(false),
                )
                .into()
            }
            Prompt::SafeChanged => {
                let resolve = |keep| Message::Safe(SafeMessage::Resolve(keep));
                dialog(
                    "This safe changed on disk",
                    typography::body(format!(
                        "{} was saved somewhere else (a sync, or Tero on another computer) after this window read it. Use the saved version, or keep this window’s and save it over that one.",
                        self.safe_name()
                    )),
                    vec![
                        Button::secondary("Keep mine").on_press(resolve(true)).into(),
                        Button::primary("Use the saved one").on_press(resolve(false)).into(),
                    ],
                    resolve(false),
                )
                .into()
            }
            Prompt::DeleteHosts(ids) => {
                let (title, body) = match ids.as_slice() {
                    [one] => (
                        "Delete host",
                        format!(
                            "Delete {}? Its tunnels go with it. Keys and other hosts are not touched.",
                            self.safe
                                .host(*one)
                                .map(|h| h.label.as_str())
                                .unwrap_or("this host")
                        ),
                    ),
                    many => (
                        "Delete hosts",
                        format!(
                            "Delete these {} hosts? Their tunnels go with them. Keys and other hosts are not touched.",
                            many.len()
                        ),
                    ),
                };
                dialog(
                    title,
                    typography::body(body),
                    vec![
                        Button::secondary("Cancel")
                            .on_press(Message::ConfirmDelete(false))
                            .into(),
                        Button::danger("Delete")
                            .icon(Icon::Delete)
                            .on_press(Message::ConfirmDelete(true))
                            .into(),
                    ],
                    Message::ConfirmDelete(false),
                )
                .into()
            }
        }
    }
}

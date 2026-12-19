//! The window's keys: Esc and Tab, and every shortcut in
//! [`crate::keymap`], routed by where the keyboard is.
use super::{App, Message, Screen};
use crate::keymap::{self, Action, Chord, Platform};
use crate::screen::{hosts, settings};
use crate::session::{self, Find, Session, Zoom};
use iced::{Task, keyboard};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shortcut {
    /// Escape: drop a drag, close a menu, the find bar or the side pane.
    Dismiss,
    /// Tab (forward) or ⇧Tab: the next field, inside a dialog.
    NextField(bool),
    /// A key the keymap binds (with the digit typed, for the 1–9 row).
    /// What it does depends on where the keyboard is.
    Key(Chord, u8),
    /// Return, where no field took it (first run: the step's main
    /// button).
    Enter,
    /// Esc that a field or a terminal took (see [`escape_taken`]).
    EscapeTaken,
}

/// A key press no widget took, as a message. Only keys the keymap binds
/// become [`Shortcut::Key`]; the rest are dropped here.
pub(super) fn shortcut(event: keyboard::Event) -> Option<Message> {
    use keyboard::key::Named;
    let keyboard::Event::KeyPressed {
        key,
        modifiers,
        repeat,
        ..
    } = event
    else {
        // A click on a host reads the keys held (⌘ and ⇧ add to the pick).
        return match event {
            keyboard::Event::ModifiersChanged(m) => {
                Some(Message::Hosts(hosts::Message::Modifiers(m)))
            }
            _ => None,
        };
    };
    if key == keyboard::Key::Named(Named::Escape) && modifiers.is_empty() {
        return Some(Message::Shortcut(Shortcut::Dismiss));
    }
    if key == keyboard::Key::Named(Named::Enter) && modifiers.is_empty() {
        // Held down it acts once: what it did may have moved the
        // keyboard to something it must not press.
        if repeat {
            return None;
        }
        return Some(Message::Shortcut(Shortcut::Enter));
    }
    // Tab reaches here only when no field or terminal took it.
    if key == keyboard::Key::Named(Named::Tab)
        && (modifiers.is_empty() || modifiers == keyboard::Modifiers::SHIFT)
    {
        return Some(Message::Shortcut(Shortcut::NextField(!modifiers.shift())));
    }
    let (chord, digit) = Chord::from_iced(&key, modifiers)?;
    keymap::resolve(Platform::CURRENT, chord, digit, true)?;
    Some(Message::Shortcut(Shortcut::Key(chord, digit)))
}

/// Esc that a widget took for itself (a field, which lets go of the
/// keyboard, or a terminal, which types it).
pub fn escape_taken(
    event: iced::Event,
    status: iced::event::Status,
    _window: iced::window::Id,
) -> Option<Message> {
    match (event, status) {
        (
            iced::Event::Keyboard(keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(keyboard::key::Named::Escape),
                modifiers,
                ..
            }),
            iced::event::Status::Captured,
        ) if modifiers.is_empty() => Some(Message::Shortcut(Shortcut::EscapeTaken)),
        _ => None,
    }
}

impl App {
    /// The session whose terminal has the keyboard, if one has.
    pub(super) fn typing_into(&self) -> Option<session::SessionId> {
        let s = self.active_session()?;
        (self.screen == Screen::Sessions && self.session_cx().keyboard && s.takes_keys())
            .then_some(s.id)
    }

    pub(super) fn on_shortcut(&mut self, s: Shortcut) -> Task<Message> {
        // First run owns the window: Tab goes round its card, Return is
        // its main button, and nothing else (Esc included) does anything.
        if self.onboarding.is_some() {
            return match s {
                Shortcut::NextField(forward) => tero_ui::focus::cycle(forward),
                Shortcut::Enter => self.on_onboarding(crate::screen::onboarding::Message::Enter),
                Shortcut::Dismiss | Shortcut::EscapeTaken | Shortcut::Key(..) => Task::none(),
            };
        }
        match s {
            Shortcut::Enter => Task::none(),
            // A terminal types Esc (for the program in it); a field lets
            // go of the keyboard, and what holds the field closes too.
            Shortcut::EscapeTaken if self.typing_into().is_some() => Task::none(),
            Shortcut::EscapeTaken => self.dismiss(),
            Shortcut::Key(chord, digit) => {
                let terminal = self.typing_into().is_some();
                match keymap::resolve(Platform::CURRENT, chord, digit, terminal) {
                    Some(action) => self.on_action(action),
                    None => Task::none(),
                }
            }
            // Inside the dialog Tab goes round its fields.
            Shortcut::NextField(forward) => {
                if self.settings_open() {
                    return tero_ui::focus::cycle(forward);
                }
                Task::none()
            }
            Shortcut::Dismiss => self.dismiss(),
        }
    }

    /// Esc: one layer at a time: what is in motion, then a menu, then
    /// Settings, the find bar, a question to AI or its answer, a path being typed, a pick of hosts, the
    /// side pane.
    fn dismiss(&mut self) -> Task<Message> {
        // The top layer goes first, in the order the window stacks them:
        // a menu, then a modal (a question, the split picker, a file
        // dialog, a safe form, Settings), then what is on the page.
        if self.drag.is_some() || self.menu.is_some() {
            self.drag = None;
            self.menu = None;
        } else if !self.prompts.is_empty() && self.asking().is_none() {
            return self.update(Message::PromptCancel);
        } else if self.split_picker.is_some() {
            return self.update(Message::SplitCancel);
        } else if self.files_dialog().is_some() {
            return self.update(Message::Sftp(crate::screen::files::Message::DialogCancel));
        } else if self.safe_form.is_some() {
            return self.update(Message::Safe(super::SafeMessage::FormClose));
        } else if self.settings_open() {
            return self.on_settings(settings::Message::Close);
        } else if let Some(id) = self
            .active_session()
            .filter(|s| s.find.is_some())
            .map(|s| s.id)
        {
            let _ = self.on_session(id, session::Message::Find(Find::Close));
        } else if let Some(id) = self
            .active_session()
            .filter(|s| self.screen == Screen::Sessions && s.ai.asking())
            .map(|s| s.id)
        {
            self.close_ask(id);
        } else if let Some(id) = self
            .active_session()
            .filter(|s| self.screen == Screen::Sessions && s.ai.takes_escape())
            .map(|s| s.id)
        {
            return self.escape(id);
        } else if let Some(b) = self.sftp.as_mut().filter(|b| b.is_typing()) {
            let _ = b.update(crate::screen::files::Message::PathCancel);
        } else if self.screen == Screen::Hosts
            && self.hosts.picked.len() > 1
            && self.hosts.group_form.is_none()
        {
            self.hosts.clear_pick();
        } else {
            self.close_side_pane();
        }
        Task::none()
    }

    /// Do what a bound key asks.
    pub(super) fn on_action(&mut self, action: Action) -> Task<Message> {
        let on_sessions = self.screen == Screen::Sessions;
        let terminal = self.typing_into();
        // What the terminal with the keyboard is told.
        let tell = |app: &mut Self, m: session::Message| match terminal {
            Some(id) => app.on_session(id, m),
            None => Task::none(),
        };
        match action {
            Action::NewTab => return self.new_tab(),
            Action::LocalTerminal => return self.open_local(),
            Action::Settings => {
                let m = if self.settings_open() {
                    settings::Message::Close
                } else {
                    settings::Message::Open
                };
                return self.on_settings(m);
            }
            Action::Broadcast if on_sessions => self.toggle_broadcast(),
            Action::ClosePane => {
                if let (true, Some(id)) = (on_sessions, self.focused()) {
                    self.close_session(id);
                }
            }
            Action::Split(axis) if on_sessions => self.open_split_picker(axis),
            Action::ShowTab(n) => {
                if n > 0 && self.tabs.select_index(usize::from(n) - 1) {
                    self.screen = Screen::Sessions;
                }
            }
            Action::NextTab | Action::PreviousTab => {
                if self.tabs.select_next(action == Action::NextTab) {
                    self.screen = Screen::Sessions;
                }
            }
            Action::FocusToward(d) if on_sessions => {
                if let Some(w) = self.tabs.active_mut() {
                    w.focus_toward(d);
                }
            }
            Action::CyclePane(forward) if on_sessions => {
                if let Some(w) = self.tabs.active_mut() {
                    w.focus_cycle(forward);
                }
            }
            Action::SaveWorkspace if on_sessions => {
                return self.update(Message::Workspace(super::WorkspaceMessage::Save));
            }
            Action::Maximize if on_sessions => self.toggle_maximize(),
            Action::SidePanel if on_sessions => self.toggle_side_panel(),
            Action::Find => {
                if let Some(id) = self.focused().filter(|_| on_sessions) {
                    let _ = self.on_session(id, session::Message::Find(Find::Open));
                    return iced::widget::operation::focus(crate::screen::sessions::FIND_FIELD);
                }
                if self.screen == Screen::Hosts {
                    return iced::widget::operation::focus(hosts::QUICK_CONNECT);
                }
            }
            Action::Ask => return self.on_ai(super::AiMessage::Ask),
            Action::AskAnew => {
                if let Some(id) = self.active_id().filter(|_| on_sessions) {
                    return self.on_ai(super::AiMessage::Anew(id));
                }
            }
            Action::Run => return self.on_ai(super::AiMessage::RunKey),
            Action::Copy => {
                if let Some(text) = terminal
                    .and_then(|id| self.sessions.iter().find(|s| s.id == id))
                    .and_then(Session::selected)
                {
                    return iced::clipboard::write(text);
                }
                // With nothing selected it is the open answer's.
                if let Some(id) = terminal {
                    return self.copy_answer(id);
                }
            }
            Action::Paste => {
                if let Some(id) = terminal {
                    return iced::clipboard::read()
                        .map(move |t| Message::Session(id, session::Message::Paste(t)));
                }
            }
            Action::SelectAll => return tell(self, session::Message::SelectAll),
            Action::Clear => return tell(self, session::Message::Clear),
            Action::ZoomIn => return tell(self, session::Message::Zoom(Zoom::In)),
            Action::ZoomOut => return tell(self, session::Message::Zoom(Zoom::Out)),
            Action::ZoomReset => return tell(self, session::Message::Zoom(Zoom::Reset)),
            Action::ScrollPage(up) => return tell(self, session::Message::ScrollPage(up)),
            Action::ScrollEdge(top) => return tell(self, session::Message::ScrollEdge(top)),
            Action::FindStep(forward) => {
                if let Some(id) = self
                    .active_session()
                    .filter(|s| s.find.is_some())
                    .map(|s| s.id)
                {
                    // Next goes where Return in the bar goes: to older output.
                    return self.on_session(id, session::Message::Find(Find::Step(!forward)));
                }
            }
            Action::Minimize => {
                return iced::window::latest().and_then(|id| iced::window::minimize(id, true));
            }
            Action::FullScreen => {
                return iced::window::latest().and_then(|id| {
                    iced::window::mode(id).then(move |mode| {
                        iced::window::set_mode(
                            id,
                            if mode == iced::window::Mode::Fullscreen {
                                iced::window::Mode::Windowed
                            } else {
                                iced::window::Mode::Fullscreen
                            },
                        )
                    })
                });
            }
            Action::Send(bytes) => return tell(self, session::Message::Input(bytes.to_vec())),
            Action::Broadcast
            | Action::Split(_)
            | Action::FocusToward(_)
            | Action::CyclePane(_)
            | Action::SaveWorkspace
            | Action::Maximize
            | Action::SidePanel => {}
        }
        Task::none()
    }
}

impl App {
    /// Close whatever the side pane is showing.
    pub(super) fn close_side_pane(&mut self) {
        if self.editor.is_some() {
            self.editor = None;
            self.hosts.selected = None;
            return;
        }
        match self.screen {
            // A key being made keeps its pane until it is done.
            Screen::Keychain => self.keychain.adding &= self.keychain.busy,
            Screen::Hosts => {
                self.hosts.group_form = None;
                self.rename = None;
            }
            Screen::Logs => self.logs.selected = None,
            Screen::Snippets => self.snippets.draft = None,
            Screen::Tunnels => self.tunnels.draft = None,
            _ => {}
        }
    }
}

impl App {
    /// A new session starts from the hosts: show them with the quick
    /// connect field ready for typing.
    pub(super) fn new_tab(&mut self) -> Task<Message> {
        self.screen = Screen::Hosts;
        iced::widget::operation::focus(hosts::QUICK_CONNECT)
    }
}

#[cfg(test)]
mod tests {
    use super::{Message, Shortcut, shortcut};
    use crate::keymap::{Action, BINDINGS, Platform, resolve};
    use iced::keyboard::{self, Key, Location, Modifiers};

    fn press(key: Key, modifiers: Modifiers) -> Option<Message> {
        shortcut(keyboard::Event::KeyPressed {
            modified_key: key.clone(),
            key,
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: Location::Standard,
            modifiers,
            text: None,
            repeat: false,
        })
    }

    #[test]
    fn bound_keys_become_shortcuts_and_others_are_dropped() {
        let primary = if cfg!(target_os = "macos") {
            Modifiers::LOGO
        } else {
            Modifiers::CTRL | Modifiers::SHIFT
        };
        let is_key = |m: Option<Message>| matches!(m, Some(Message::Shortcut(Shortcut::Key(..))));
        assert!(is_key(press(Key::Character("t".into()), primary)));
        assert!(!is_key(press(Key::Character("x".into()), primary)));
        assert!(press(Key::Character(",".into()), Modifiers::empty()).is_none());
    }

    #[test]
    fn every_listed_key_reaches_its_action() {
        for p in [Platform::Mac, Platform::Other] {
            for b in BINDINGS {
                for c in b.chords(p) {
                    let got = resolve(p, *c, 1, true);
                    let want = match b.action {
                        Action::ShowTab(_) => Action::ShowTab(1),
                        a => a,
                    };
                    assert_eq!(got, Some(want), "{p:?} {}", b.name);
                }
            }
        }
    }
}

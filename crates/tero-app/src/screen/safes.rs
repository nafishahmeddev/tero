//! Drawing the safes: the list behind the safe tab's caret,
//! the safe forms (modals: a safe is not an item of the page's list, so a
//! side pane beside that list would mix two contexts), and a safe that
//! cannot be shown (locked, or open elsewhere) in place of its pages.
use crate::app::{SafeForm, SafeMessage as Message, SafeState};
use iced::widget::column;
use tero_core::safe::shelf::Shelf;
use tero_ui::components::{
    Button, MenuEntry, MenuItem, TextField, Unlock, dialog, empty_state, menu, segment_meter,
    typography,
};
use tero_ui::{Element, Icon, tokens};
use uuid::Uuid;

/// The safe tab's list: every safe (the one in use ticked), then making
/// and opening safes, then what can be done to the one in use.
pub fn list<'a, M: Clone + 'a>(
    shelf: &'a Shelf,
    open: bool,
    has_password: bool,
    wrap: impl Fn(Message) -> M,
) -> Element<'a, M> {
    let mut entries: Vec<MenuEntry<'a, M>> = shelf
        .safes
        .iter()
        .map(|s| {
            MenuItem::new(Icon::Safe, s.name.as_str())
                .checked(shelf.current == Some(s.id))
                .on_press(wrap(Message::Switch(s.id)))
                .into()
        })
        .collect();
    if !entries.is_empty() {
        entries.push(MenuEntry::Separator);
    }
    entries.push(
        MenuItem::new(Icon::Add, "New safe…")
            .on_press(wrap(Message::Form(SafeForm::New {
                name: String::new(),
            })))
            .into(),
    );
    entries.push(
        MenuItem::new(Icon::Files, "Open safe from file…")
            .on_press(wrap(Message::Form(SafeForm::OpenFile {
                path: String::new(),
                error: None,
            })))
            .into(),
    );
    if let Some(current) = shelf.current.and_then(|id| shelf.entry(id)) {
        entries.push(MenuEntry::Separator);
        entries.push(
            MenuItem::new(Icon::Edit, "Rename…")
                .on_press(wrap(Message::Form(SafeForm::Rename {
                    id: current.id,
                    name: current.name.clone(),
                })))
                .into(),
        );
        // A password is put on an open safe: its key seals the password.
        entries.push(
            MenuItem::new(
                Icon::Lock,
                if has_password {
                    "Change password…"
                } else {
                    "Set password…"
                },
            )
            .on_press_maybe(open.then(|| {
                wrap(Message::Form(SafeForm::Password {
                    password: String::new(),
                    again: String::new(),
                    busy: false,
                }))
            }))
            .into(),
        );
        // The last safe stays: Tero always has one.
        entries.push(
            MenuItem::new(Icon::Delete, "Remove from list…")
                .danger()
                .on_press_maybe((shelf.safes.len() > 1).then(|| wrap(Message::Remove(current.id))))
                .into(),
        );
    }
    menu(entries)
}

/// "Move to Work", one per other safe, for a host's menu.
pub fn move_entries<'a, M: Clone + 'a>(
    shelf: &'a Shelf,
    host: Uuid,
    wrap: impl Fn(Message) -> M,
) -> Vec<MenuEntry<'a, M>> {
    shelf
        .safes
        .iter()
        .filter(|s| shelf.current != Some(s.id))
        .map(|s| {
            MenuItem::new(Icon::Safe, format!("Move to {}", s.name))
                .on_press(wrap(Message::MoveHost(host, s.id)))
                .into()
        })
        .collect()
}

/// The modal for a safe form.
pub fn form_modal(form: &SafeForm, has_password: bool) -> Element<'_, Message> {
    let ready = form.ready();
    let (title, body, action): (&str, Element<'_, Message>, &str) = match form {
        SafeForm::New { name } => (
            "New safe",
            TextField::new("Work", name)
                .label("Name")
                .icon(Icon::Safe)
                .help("A safe is its own encrypted file, with its own hosts, keys and snippets. Its key is kept in this computer’s keychain.")
                .on_input(Message::FormInput)
                .on_submit(Message::FormSave)
                .into(),
            "Make safe",
        ),
        SafeForm::Rename { name, .. } => (
            "Rename safe",
            TextField::new("Name", name)
                .label("Name")
                .icon(Icon::Safe)
                .help("Shown on the safe tab in the title bar.")
                .on_input(Message::FormInput)
                .on_submit(Message::FormSave)
                .into(),
            "Rename",
        ),
        SafeForm::Password {
            password,
            again,
            busy,
        } => {
            let differ = !again.is_empty() && password != again;
            let (lit, tone, words) =
                super::onboarding::meter(tero_core::password::Strength::of(password));
            let mut fields = column![
                column![
                    TextField::new("12 characters at least", password)
                        .label("Password")
                        .icon(Icon::Key)
                        .secure(true)
                        .on_input(Message::FormInput),
                    segment_meter(lit, 4, tone, words),
                ]
                .spacing(tokens::form::LABEL_GAP),
                TextField::new("Type it once more", again)
                    .label("Again")
                    .icon(Icon::Key)
                    .secure(true)
                    .error(differ.then_some("The two don’t match"))
                    .on_input(Message::FormAgain)
                    .on_submit(Message::FormSave),
                typography::small(
                    "With the password, this safe’s file opens on any computer: put it in a synced folder or a git repository to share it. Tero cannot recover a forgotten password."
                ),
            ]
            .spacing(tokens::form::FIELD_GAP);
            if has_password && !busy {
                fields = fields.push(
                    Button::ghost("Remove password")
                        .icon(Icon::Delete)
                        .on_press(Message::RemovePassword),
                );
            }
            (
                if has_password {
                    "Change password"
                } else {
                    "Set password"
                },
                fields.into(),
                if *busy { "Sealing…" } else { "Save password" },
            )
        }
        SafeForm::OpenFile { path, error } => (
            "Open safe from file",
            TextField::new("~/Sync/work.safe", path)
                .label("Safe file")
                .icon(Icon::File)
                .mono()
                .error(error.as_deref())
                .help("The file stays where it is, so a synced folder or a git checkout keeps working. A safe made on another computer asks for its password once.")
                .on_input(Message::FormInput)
                .on_submit(Message::FormSave)
                .into(),
            "Open safe",
        ),
    };
    dialog(
        title,
        body,
        vec![
            Button::secondary("Cancel")
                .on_press(Message::FormClose)
                .into(),
            Button::primary(action)
                .on_press_maybe(ready.then_some(Message::FormSave))
                .into(),
        ],
        Message::FormClose,
    )
    .into()
}

/// A safe that cannot be shown, in place of its pages. `None` while it is
/// open (or opening: a moment, with nothing to say).
pub fn blocked<'a>(name: &'a str, state: &'a SafeState) -> Option<Element<'a, Message>> {
    match state {
        SafeState::Open | SafeState::Opening => None,
        SafeState::Locked(u) => Some(
            Unlock {
                title: name,
                password: &u.password,
                remember: u.remember,
                busy: u.busy,
                error: u.error.as_deref(),
                on_input: Box::new(Message::UnlockInput),
                on_remember: Box::new(Message::UnlockRemember),
                on_submit: Message::Unlock,
            }
            .into(),
        ),
        SafeState::Unavailable(why) => Some(empty_state(
            Icon::Safe,
            name,
            why,
            Some(
                Button::secondary("Try again")
                    .icon(Icon::Connect)
                    .on_press(Message::Retry)
                    .into(),
            ),
        )),
    }
}

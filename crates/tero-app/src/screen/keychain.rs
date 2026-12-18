//! Private keys used for authentication.
use super::listing::{self, Listing, Page};
use iced::widget::column;
use std::collections::HashMap;
use std::path::PathBuf;
use tero_core::keys::{self, KeyInfo};
use tero_core::{Identity, Safe};
use tero_ui::components::library;
use tero_ui::components::{
    Button, SidePane, TextField, empty_state, field_row, form, form_section, scroll_padded,
    segmented, typography,
};
use tero_ui::style::button::Class as Btn;
use tero_ui::style::text::Class as TextClass;
use tero_ui::{Element, Icon, Tone, tokens};
use uuid::Uuid;

/// How the New key pane adds a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Source {
    /// Make a new Ed25519 key in ~/.ssh.
    #[default]
    Generate,
    /// Point at a key file that already exists (OpenSSH or PuTTY).
    File,
}

/// A key to make off the UI thread.
#[derive(Debug, Clone)]
pub struct NewKey {
    pub dir: PathBuf,
    pub name: String,
    pub comment: String,
    pub passphrase: Option<String>,
}

#[derive(Debug, Default)]
pub struct State {
    /// The New key pane is open.
    pub adding: bool,
    pub source: Source,
    pub path: String,
    /// Generate: the file name in ~/.ssh, a comment, a passphrase twice.
    pub name: String,
    pub comment: String,
    pub passphrase: String,
    pub again: String,
    /// The key is being made.
    pub busy: bool,
    pub error: Option<String>,
    /// The key whose details show in the side pane.
    pub selected: Option<Uuid>,
    pub listing: Listing,
    /// Cached `inspect` results so rendering never touches the disk.
    info: HashMap<Uuid, Option<KeyInfo>>,
    /// Each key's certificate (`<key>-cert.pub`), read with `info`.
    certs: HashMap<Uuid, keys::CertInfo>,
}

impl State {
    pub fn refresh(&mut self, safe: &Safe) {
        self.info = safe
            .identities
            .iter()
            .map(|i| (i.id, keys::inspect(&i.private_key_path)))
            .collect();
        self.certs = safe
            .identities
            .iter()
            .filter_map(|i| Some((i.id, keys::certificate_info(&i.private_key_path)?)))
            .collect();
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    /// Open or close the New key pane.
    Adding(bool),
    Source(Source),
    Path(String),
    Name(String),
    Comment(String),
    Passphrase(String),
    Again(String),
    Add,
    /// A key was made (its path) or could not be.
    Made(Result<PathBuf, String>),
    Discover,
    Remove(Uuid),
    Select(Option<Uuid>),
    /// Search, view and sort, shared with every safe page.
    List(listing::Message),
    /// Right-click on a key: select it and open its menu here.
    Menu(Uuid, iced::Point),
}

pub enum Action {
    None,
    Add(Identity),
    /// Make this key, then answer with `Message::Made`.
    Generate(NewKey),
    AddMany(Vec<Identity>),
    Remove(Uuid),
    Menu(Uuid, iced::Point),
    /// Nothing to add: say so.
    Nothing(&'static str),
}

/// Who a certificate signs in as, and until when.
fn certificate_line(c: &keys::CertInfo) -> String {
    let who = if c.principals.is_empty() {
        "Any user".to_string()
    } else {
        c.principals.join(", ")
    };
    if c.valid_before == u64::MAX {
        who
    } else {
        format!("{who}, until {}", tero_ui::format::date(c.valid_before))
    }
}

/// Where new keys go: ~/.ssh (a profile's own under `TERO_HOME`).
fn ssh_dir() -> PathBuf {
    tero_core::home::Home::current()
        .and_then(|h| h.ssh_dir())
        .unwrap_or_else(|_| expand("~/.ssh"))
}

/// The pane's passphrase pair: why it can't be used yet, if it can't.
fn passphrase_problem(state: &State) -> Option<&'static str> {
    (!state.again.is_empty() && state.passphrase != state.again).then_some("The two don’t match")
}

/// The Generate form can be sent.
fn can_generate(state: &State) -> bool {
    !state.busy && !state.name.trim().is_empty() && state.passphrase == state.again
}

fn expand(p: &str) -> PathBuf {
    let p = p.trim();
    match p
        .strip_prefix("~/")
        .zip(std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")))
    {
        Some((rest, home)) => PathBuf::from(home).join(rest),
        None => PathBuf::from(p),
    }
}

pub fn update(state: &mut State, safe: &Safe, msg: Message) -> Action {
    match msg {
        Message::Adding(open) => {
            if state.busy {
                return Action::None;
            }
            state.adding = open;
            state.selected = None;
            state.error = None;
            state.path.clear();
            state.passphrase.clear();
            state.again.clear();
            state.comment.clear();
            state.name = keys::free_key_name(&ssh_dir());
        }
        Message::Source(source) => {
            state.source = source;
            state.error = None;
        }
        Message::Path(p) => {
            state.path = p;
            state.error = None;
        }
        Message::Name(n) => {
            state.name = n;
            state.error = None;
        }
        Message::Comment(c) => state.comment = c,
        Message::Passphrase(p) => state.passphrase = p,
        Message::Again(p) => state.again = p,
        Message::Add if state.source == Source::Generate => {
            if !can_generate(state) {
                return Action::None;
            }
            state.busy = true;
            state.error = None;
            return Action::Generate(NewKey {
                dir: ssh_dir(),
                name: state.name.trim().to_string(),
                comment: state.comment.trim().to_string(),
                passphrase: Some(state.passphrase.clone()).filter(|p| !p.is_empty()),
            });
        }
        Message::Made(result) => {
            state.busy = false;
            match result {
                Err(e) => state.error = Some(e),
                Ok(path) => {
                    state.adding = false;
                    let encrypted = !state.passphrase.is_empty();
                    state.passphrase.clear();
                    state.again.clear();
                    return Action::Add(Identity {
                        id: Uuid::new_v4(),
                        label: state.name.trim().to_string(),
                        private_key_path: path,
                        has_passphrase: encrypted,
                    });
                }
            }
        }
        Message::Add => {
            let path = expand(&state.path);
            if !path.is_file() {
                state.error = Some(format!("No file at {}", path.display()));
                return Action::None;
            }
            if safe.identities.iter().any(|i| i.private_key_path == path) {
                state.error = Some("That key is already in your keychain".into());
                return Action::None;
            }
            let Some(info) = keys::inspect(&path) else {
                state.error = Some("That doesn't look like an OpenSSH or PuTTY private key".into());
                return Action::None;
            };
            state.path.clear();
            state.adding = false;
            return Action::Add(Identity {
                id: Uuid::new_v4(),
                label: path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                private_key_path: path,
                has_passphrase: info.encrypted,
            });
        }
        Message::Discover => {
            let new: Vec<Identity> = keys::discover()
                .into_iter()
                .filter(|d| {
                    !safe
                        .identities
                        .iter()
                        .any(|i| i.private_key_path == d.private_key_path)
                })
                .collect();
            if new.is_empty() {
                return Action::Nothing("No new keys found in ~/.ssh");
            }
            return Action::AddMany(new);
        }
        Message::Remove(id) => {
            state.selected = None;
            return Action::Remove(id);
        }
        Message::Menu(id, at) => {
            state.selected = Some(id);
            return Action::Menu(id, at);
        }
        Message::Select(id) => {
            state.adding = false;
            state.selected = id;
        }
        // The app handles the list's messages for every page alike.
        Message::List(_) => {}
    }
    Action::None
}

pub fn view<'a>(state: &'a State, safe: &'a Safe) -> Element<'a, Message> {
    let bar = listing::bar(
        Page::Keychain,
        &state.listing,
        Some("Find a key…"),
        |labelled| {
            let (new, import) = if labelled {
                (
                    Button::secondary("New key"),
                    Button::ghost("Import from ~/.ssh"),
                )
            } else {
                (
                    Button::icon_only(Icon::Add).class(Btn::Secondary),
                    Button::icon_only(Icon::Import).class(Btn::Ghost),
                )
            };
            vec![
                new.icon(Icon::Add).on_press(Message::Adding(true)).into(),
                import.icon(Icon::Import).on_press(Message::Discover).into(),
            ]
        },
        Vec::new,
        Message::List,
    );
    let body: Element<'a, Message> = if safe.identities.is_empty() {
        empty_state(
            Icon::Key,
            "Add a key",
            "Keys sign you in to servers without a password. Add one by path, or import the keys in ~/.ssh.",
            Some(
                Button::secondary("Import from ~/.ssh")
                    .icon(Icon::Import)
                    .on_press(Message::Discover)
                    .into(),
            ),
        )
    } else {
        let q = state.listing.query();
        let found: Vec<&Identity> = safe
            .identities
            .iter()
            .filter(|i| {
                let algorithm = state
                    .info
                    .get(&i.id)
                    .cloned()
                    .flatten()
                    .map(|k| k.algorithm);
                listing::finds(&q, [i.label.as_str(), algorithm.as_deref().unwrap_or("")])
            })
            .collect();
        let found = listing::ordered(&state.listing, found, |i| i.label.clone());
        if found.is_empty() {
            return column![bar, listing::no_matches(Message::List)].into();
        }
        let cards = found
            .into_iter()
            .map(|i| {
                let id = i.id;
                let info = state.info.get(&i.id).cloned().flatten();
                let subtitle = match &info {
                    Some(k) => format!("Type {}", k.algorithm),
                    None => "Unreadable".to_owned(),
                };
                library::Item::new(
                    Icon::Key,
                    if info.is_some() {
                        Tone::Accent
                    } else {
                        Tone::Danger
                    },
                    &i.label,
                    subtitle,
                )
                .selected(state.selected == Some(i.id))
                .on_select(Message::Select(Some(i.id)))
                .on_menu(move |at| Message::Menu(id, at))
                .view(state.listing.view)
            })
            .collect();
        scroll_padded(
            library::section("Keys", None, library::items(state.listing.view, cards)),
            tokens::inset::SCREEN,
        )
        .into()
    };
    column![bar, body].into()
}

/// The side pane: adding a key by its path, or the selected key.
pub fn pane<'a>(state: &'a State, safe: &'a Safe) -> Option<Element<'a, Message>> {
    if state.adding {
        return Some(add_pane(state));
    }
    let id = state.selected?;
    let key = safe.identity(id)?;
    let info = state.info.get(&id).cloned().flatten();
    let used: Vec<&str> = safe
        .hosts
        .iter()
        .filter(|h| matches!(h.auth, tero_core::Auth::Key { identity } if identity == id))
        .map(|h| h.label.as_str())
        .collect();
    let mut facts = column![field_row(
        "File",
        typography::mono_fit(
            key.private_key_path.display().to_string(),
            tokens::text::SMALL,
            TextClass::Secondary
        )
    )]
    .spacing(tokens::form::ROW_GAP);
    if let Some(k) = &info {
        facts = facts
            .push(field_row("Type", typography::small(k.algorithm.clone())))
            .push(field_row(
                "Passphrase",
                typography::small(if k.encrypted {
                    "Yes, asked when used"
                } else {
                    "None"
                }),
            ))
            .push(
                state
                    .certs
                    .get(&id)
                    .map(|c| field_row("Certificate", typography::small(certificate_line(c)))),
            )
            .push(
                column![
                    typography::small("Fingerprint").class(TextClass::Muted),
                    typography::mono_small(k.fingerprint.clone()).class(TextClass::Secondary),
                ]
                .spacing(tokens::space::XS),
            );
    }
    let hosts = if used.is_empty() {
        typography::small("No host uses this key yet").class(TextClass::Muted)
    } else {
        typography::small(used.join(", "))
    };
    let body = column![
        form_section(Some("Key"), facts),
        form_section(Some("Used by"), hosts),
    ]
    .spacing(tokens::form::GROUP_GAP);
    Some(
        SidePane {
            title: &key.label,
            actions: vec![],
            on_close: Message::Select(None),
            body: body.into(),
            footer: Some(
                Button::danger("Remove key")
                    .icon(Icon::Delete)
                    .fill()
                    .on_press(Message::Remove(id))
                    .into(),
            ),
        }
        .into(),
    )
}

fn add_pane(state: &State) -> Element<'_, Message> {
    let source = segmented(
        &[
            (Source::Generate, "Generate"),
            (Source::File, "From a file"),
        ],
        state.source,
        Message::Source,
    );
    let (body, footer): (Element<'_, Message>, Element<'_, Message>) = match state.source {
        Source::Generate => {
            let key = form_section(
                Some("Ed25519 key"),
                form([
                    TextField::new("id_ed25519", &state.name)
                        .label("File name in ~/.ssh")
                        .icon(Icon::Key)
                        .mono()
                        .tall()
                        .error(state.error.as_deref())
                        .on_input_maybe((!state.busy).then_some(Message::Name))
                        .into(),
                    TextField::new("me@laptop", &state.comment)
                        .label("Comment")
                        .icon(Icon::Tag)
                        .tall()
                        .on_input_maybe((!state.busy).then_some(Message::Comment))
                        .into(),
                ]),
            );
            let passphrase = form_section(
                Some("Passphrase"),
                form([
                    TextField::new("Passphrase (optional)", &state.passphrase)
                        .icon(Icon::Lock)
                        .secure(true)
                        .tall()
                        .on_input_maybe((!state.busy).then_some(Message::Passphrase))
                        .into(),
                    TextField::new("Again", &state.again)
                        .icon(Icon::Lock)
                        .secure(true)
                        .tall()
                        .error(passphrase_problem(state))
                        .on_input_maybe((!state.busy).then_some(Message::Again))
                        .on_submit(Message::Add)
                        .into(),
                    typography::small(
                        "Asked for each time the key is used, unless the keychain keeps it. Leave empty for a key without one.",
                    )
                    .into(),
                ]),
            );
            let button = if state.busy {
                Button::primary("Making the key…").icon(Icon::Spinner).fill()
            } else {
                Button::primary("Generate key")
                    .icon(Icon::Key)
                    .fill()
                    .on_press_maybe(can_generate(state).then_some(Message::Add))
            };
            (
                column![key, passphrase]
                    .spacing(tokens::form::GROUP_GAP)
                    .into(),
                button.into(),
            )
        }
        Source::File => (
            form_section(
                Some("Private key"),
                form([
                    TextField::new("~/.ssh/id_ed25519", &state.path)
                        .icon(Icon::Key)
                        .mono()
                        .tall()
                        .error(state.error.as_deref())
                        .on_input(Message::Path)
                        .on_submit(Message::Add)
                        .into(),
                    typography::small(
                        "OpenSSH or PuTTY (.ppk). Tero keeps only the path. The key never leaves this computer, and its passphrase is asked for when needed.",
                    )
                    .into(),
                ]),
            ),
            Button::primary("Add key")
                .fill()
                .on_press_maybe((!state.path.trim().is_empty()).then_some(Message::Add))
                .into(),
        ),
    };
    SidePane {
        title: "New key",
        actions: vec![],
        on_close: Message::Adding(false),
        body: column![source, body]
            .spacing(tokens::form::GROUP_GAP)
            .into(),
        footer: Some(footer),
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_generated_only_with_a_name_and_matching_passphrases() {
        let safe = Safe::default();
        let mut state = State {
            adding: true,
            name: "work".into(),
            passphrase: "a".into(),
            again: "b".into(),
            ..State::default()
        };
        assert_eq!(passphrase_problem(&state), Some("The two don’t match"));
        assert!(matches!(
            update(&mut state, &safe, Message::Add),
            Action::None
        ));
        assert!(!state.busy);
        state.again = "a".into();
        let Action::Generate(new) = update(&mut state, &safe, Message::Add) else {
            panic!("expected a key to be made");
        };
        assert_eq!(
            (new.name.as_str(), new.passphrase.as_deref()),
            ("work", Some("a"))
        );
        assert!(state.busy);
        // Closing while the key is made is refused; a second Add does nothing.
        assert!(matches!(
            update(&mut state, &safe, Message::Adding(false)),
            Action::None
        ));
        assert!(state.adding);
        assert!(matches!(
            update(&mut state, &safe, Message::Add),
            Action::None
        ));
        let made = update(
            &mut state,
            &safe,
            Message::Made(Ok(PathBuf::from("/k/work"))),
        );
        let Action::Add(identity) = made else {
            panic!("expected the key to be added");
        };
        assert!(identity.has_passphrase && !state.adding && !state.busy);
        assert!(state.passphrase.is_empty() && state.again.is_empty());
    }

    #[test]
    fn a_failed_key_keeps_the_pane_open_with_why() {
        let safe = Safe::default();
        let mut state = State {
            adding: true,
            busy: true,
            name: "id_ed25519".into(),
            ..State::default()
        };
        update(
            &mut state,
            &safe,
            Message::Made(Err("There is already a file called id_ed25519".into())),
        );
        assert!(state.adding && !state.busy);
        assert!(state.error.is_some());
    }
}

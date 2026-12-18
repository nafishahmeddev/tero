//! Known Hosts: the server keys Tero trusts, and OpenSSH's (read only).
//! One card per server; its keys, with their fingerprints, open in the
//! side pane, where a key Tero trusts can be forgotten.
use super::listing::{self, Listing, Page};
use iced::widget::{column, row};
use iced::{Length, alignment};
use tero_core::known_hosts::{self, Entry, Source};
use tero_ui::components::library::{self, Item};
use tero_ui::components::{
    Button, SidePane, Size, badge, empty_state, form_section, scroll_padded, tip, typography,
};
use tero_ui::style::text::Class as TextClass;
use tero_ui::{Element, Icon, Tone, tokens};

#[derive(Debug, Default)]
pub struct State {
    /// Search, view and sort.
    pub listing: Listing,
    /// The server whose keys show in the side pane.
    pub selected: Option<String>,
    /// The key waiting for "Forget" to be confirmed.
    pub confirm: Option<Entry>,
    /// Loaded when the screen opens, so rendering never reads the disk.
    known: Vec<(Source, Entry)>,
    load_error: Option<String>,
}

impl State {
    pub fn reload(&mut self) {
        self.known.clear();
        self.load_error = None;
        for source in [Source::Tero, Source::OpenSsh] {
            match source.path().and_then(|p| known_hosts::list(&p)) {
                Ok(entries) => self.known.extend(entries.into_iter().map(|e| (source, e))),
                Err(e) => self.load_error = Some(format!("{e:#}")),
            }
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    /// Search, view and sort, shared with every safe page.
    List(listing::Message),
    Select(Option<String>),
    /// Ask to forget a key (`None`: never mind).
    Confirm(Option<Entry>),
    Forget(Entry),
    Copy(String),
}

pub enum Action {
    None,
    Notify(Tone, String, String),
    Copy(String),
}

pub fn update(state: &mut State, msg: Message) -> Action {
    match msg {
        // The app handles the list's messages for every page alike.
        Message::List(_) => {}
        Message::Select(s) => {
            state.confirm = None;
            state.selected = s;
        }
        Message::Confirm(e) => state.confirm = e,
        Message::Copy(s) => return Action::Copy(s),
        Message::Forget(entry) => {
            state.confirm = None;
            let result = Source::Tero
                .path()
                .and_then(|p| known_hosts::remove(&p, &entry));
            state.reload();
            if servers(state)
                .iter()
                .all(|s| Some(&s.name) != state.selected.as_ref())
            {
                state.selected = None;
            }
            let who = entry.hosts.unwrap_or_else(|| "The server".into());
            return match result {
                Ok(()) => Action::Notify(
                    Tone::Success,
                    "Host key forgotten".into(),
                    format!("{who} will be checked again on the next connection."),
                ),
                Err(e) => {
                    Action::Notify(Tone::Danger, "Couldn't forget key".into(), format!("{e:#}"))
                }
            };
        }
    }
    Action::None
}

/// One server and the keys known for it.
#[derive(Debug, PartialEq)]
pub struct Server<'a> {
    pub name: String,
    pub keys: Vec<(Source, &'a Entry)>,
}

/// Name a server goes by: its host patterns, or its fingerprint when
/// OpenSSH stored the name hashed (a hashed entry can't be grouped).
fn name_of(e: &Entry) -> String {
    e.hosts
        .clone()
        .unwrap_or_else(|| format!("Hashed host · {}", short_fingerprint(&e.fingerprint)))
}

/// The keys grouped by server, in the order they were first seen.
pub fn servers(state: &State) -> Vec<Server<'_>> {
    let mut out: Vec<Server<'_>> = Vec::new();
    for (source, e) in &state.known {
        let name = name_of(e);
        match out.iter_mut().find(|s| s.name == name) {
            Some(s) => s.keys.push((*source, e)),
            None => out.push(Server {
                name,
                keys: vec![(*source, e)],
            }),
        }
    }
    out
}

fn matches(s: &Server<'_>, q: &str) -> bool {
    q.is_empty()
        || s.name.to_ascii_lowercase().contains(q)
        || s.keys
            .iter()
            .any(|(_, e)| e.fingerprint.to_ascii_lowercase().contains(q))
}

/// `ssh-ed25519` → `ED25519`, `ecdsa-sha2-nistp256` → `ECDSA`.
pub fn short_algorithm(a: &str) -> String {
    let a = a.trim_start_matches("ssh-");
    a.split('-').next().unwrap_or(a).to_ascii_uppercase()
}

/// The start of a fingerprint, enough to tell keys apart at a glance.
fn short_fingerprint(f: &str) -> String {
    let f = f.trim_start_matches("SHA256:");
    f.chars().take(12).collect()
}

/// "ED25519, RSA · Tero" for a card's quiet line.
fn summary(s: &Server<'_>) -> String {
    let mut algs: Vec<String> = s
        .keys
        .iter()
        .map(|(_, e)| short_algorithm(&e.algorithm))
        .collect();
    algs.dedup();
    let from = if s.keys.iter().any(|(src, _)| *src == Source::Tero) {
        "Tero"
    } else {
        "OpenSSH"
    };
    format!("{} · {from}", algs.join(", "))
}

pub fn view(state: &State) -> Element<'_, Message> {
    let bar = listing::bar(
        Page::KnownHosts,
        &state.listing,
        Some("Find a host or fingerprint…"),
        |_| Vec::new(),
        Vec::new,
        Message::List,
    );
    let q = state.listing.query();
    let all = servers(state);
    let shown: Vec<&Server<'_>> = listing::ordered(
        &state.listing,
        all.iter().filter(|s| matches(s, &q)).collect(),
        |s| s.name.clone(),
    );
    let body: Element<'_, Message> = if shown.is_empty() {
        let (title, note) = if all.is_empty() {
            (
                "No known hosts yet",
                "A server's key is kept here once you trust it on the first connection.",
            )
        } else {
            ("No matches", "Try part of a host name or a fingerprint.")
        };
        empty_state(Icon::HostKey, title, note, None)
    } else {
        let mut sections = column![].spacing(tokens::space::SECTION_GAP);
        if let Some(e) = &state.load_error {
            sections =
                sections.push(typography::small(e.clone()).class(TextClass::Tone(Tone::Danger)));
        }
        let cards = shown
            .iter()
            .map(|s| {
                Item::new(Icon::HostKey, Tone::Accent, s.name.clone(), summary(s))
                    .selected(state.selected.as_deref() == Some(s.name.as_str()))
                    .on_select(Message::Select(Some(s.name.clone())))
                    .view(state.listing.view)
            })
            .collect();
        sections = sections.push(library::section(
            "Known Hosts",
            None,
            library::items(state.listing.view, cards),
        ));
        scroll_padded(sections, tokens::inset::SCREEN).into()
    };
    column![bar, body].into()
}

/// The selected server's keys in the side pane.
pub fn pane(state: &State) -> Option<Element<'_, Message>> {
    let name = state.selected.as_ref()?;
    let all = servers(state);
    let server = all.into_iter().find(|s| &s.name == name)?;
    let keys = column(
        server
            .keys
            .into_iter()
            .map(|(source, e)| key_row(state, source, e)),
    )
    .spacing(tokens::space::MD);
    Some(
        SidePane {
            title: name.as_str(),
            actions: vec![],
            on_close: Message::Select(None),
            body: column![
                form_section(Some("Keys"), keys),
                typography::small(
                    "Tero checks these before signing in. Forget a key only when the server was rebuilt on purpose; you'll be asked to trust the new one."
                )
                .class(TextClass::Muted),
            ]
            .spacing(tokens::space::LG)
            .into(),
            footer: None,
        }
        .into(),
    )
}

fn key_row<'a>(state: &'a State, source: Source, e: &'a Entry) -> Element<'a, Message> {
    let mut head = row![
        badge(short_algorithm(&e.algorithm), Tone::Neutral),
        badge(
            match source {
                Source::Tero => "TERO",
                Source::OpenSsh => "OPENSSH",
            },
            match source {
                Source::Tero => Tone::Accent,
                Source::OpenSsh => Tone::Neutral,
            },
        ),
    ]
    .spacing(tokens::space::XS)
    .align_y(alignment::Vertical::Center);
    if let Some(m) = &e.marker {
        head = head.push(badge(
            m.trim_start_matches('@').to_ascii_uppercase(),
            Tone::Warning,
        ));
    }
    head = head.push(iced::widget::space::horizontal()).push(tip(
        Button::icon_only(Icon::Copy)
            .size(Size::Sm)
            .class(tero_ui::style::button::Class::Ghost)
            .on_press(Message::Copy(e.fingerprint.clone())),
        "Copy fingerprint",
        iced::widget::tooltip::Position::Bottom,
    ));
    let mut col = column![
        head,
        typography::mono_fit(
            e.fingerprint.clone(),
            tokens::text::SMALL,
            TextClass::Secondary
        ),
    ]
    .spacing(tokens::space::XS)
    .width(Length::Fill);
    if source == Source::Tero {
        col = col.push(if state.confirm.as_ref() == Some(e) {
            Element::from(
                row![
                    typography::small("Forget this key?").class(TextClass::Tone(Tone::Danger)),
                    iced::widget::space::horizontal(),
                    Button::ghost("Cancel")
                        .size(Size::Sm)
                        .on_press(Message::Confirm(None)),
                    Button::danger("Forget")
                        .size(Size::Sm)
                        .on_press(Message::Forget(e.clone())),
                ]
                .spacing(tokens::form::BUTTON_GAP)
                .align_y(alignment::Vertical::Center),
            )
        } else {
            Button::ghost("Forget key")
                .size(Size::Sm)
                .icon(Icon::Delete)
                .on_press(Message::Confirm(Some(e.clone())))
                .into()
        });
    }
    col.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(hosts: Option<&str>, alg: &str, fp: &str) -> Entry {
        Entry {
            line: 0,
            raw: String::new(),
            hosts: hosts.map(str::to_owned),
            algorithm: alg.into(),
            fingerprint: fp.into(),
            marker: None,
        }
    }

    #[test]
    fn keys_group_by_server_and_hashed_names_stay_apart() {
        let s = State {
            known: vec![
                (
                    Source::OpenSsh,
                    entry(Some("github.com"), "ssh-ed25519", "SHA256:a"),
                ),
                (
                    Source::OpenSsh,
                    entry(Some("github.com"), "ssh-rsa", "SHA256:b"),
                ),
                (
                    Source::Tero,
                    entry(Some("[127.0.0.1]:2222"), "ssh-ed25519", "SHA256:c"),
                ),
                (Source::OpenSsh, entry(None, "ssh-rsa", "SHA256:d")),
                (Source::OpenSsh, entry(None, "ssh-rsa", "SHA256:e")),
            ],
            ..State::default()
        };
        let g = servers(&s);
        assert_eq!(g.len(), 4);
        assert_eq!(g[0].name, "github.com");
        assert_eq!(g[0].keys.len(), 2);
        assert_eq!(summary(&g[0]), "ED25519, RSA · OpenSSH");
        assert_eq!(summary(&g[1]), "ED25519 · Tero");
        assert_ne!(g[2].name, g[3].name);
    }

    #[test]
    fn search_matches_names_and_fingerprints() {
        let s = State {
            known: vec![(
                Source::OpenSsh,
                entry(Some("db.internal"), "ssh-rsa", "SHA256:XyZ"),
            )],
            ..State::default()
        };
        let g = servers(&s);
        assert!(matches(&g[0], "db."));
        assert!(matches(&g[0], "xyz"));
        assert!(!matches(&g[0], "web"));
    }

    #[test]
    fn algorithms_read_short() {
        assert_eq!(short_algorithm("ssh-ed25519"), "ED25519");
        assert_eq!(short_algorithm("ecdsa-sha2-nistp256"), "ECDSA");
        assert_eq!(short_algorithm("ssh-rsa"), "RSA");
    }
}

//! Port-forwarding rules (local, remote, dynamic SOCKS5) per host.
use super::editor::Choice;
use super::listing::{self, Listing, Page};
use crate::net::TunnelStatus;
use iced::widget::{column, container, row};
use iced::{Length, alignment};
use std::collections::HashMap;
use tero_core::{Safe, Tunnel};
use tero_ui::components::library::{self, Item};
use tero_ui::components::{
    Button, ListRow, Presence, SidePane, TextField, badge, empty_state, field_row, field_rows,
    form, form_section, scroll_padded, segmented, select, typography,
};
use tero_ui::style::button::Class as Btn;
use tero_ui::style::text::Class as TextClass;
use tero_ui::{Element, Icon, Tone, tokens};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    Local,
    Remote,
    Dynamic,
}

#[derive(Debug, Clone, Default)]
pub struct Draft {
    pub host: Option<Uuid>,
    pub kind: Kind,
    pub listen_port: String,
    pub target_host: String,
    pub target_port: String,
    pub error: Option<String>,
}

#[derive(Debug, Default)]
pub struct State {
    pub draft: Option<Draft>,
    /// The rule (host, index) whose details show in the side pane.
    pub selected: Option<(Uuid, usize)>,
    pub listing: Listing,
}

#[derive(Debug, Clone)]
pub enum Message {
    New,
    Host(Choice),
    Kind(Kind),
    ListenPort(String),
    TargetHost(String),
    TargetPort(String),
    Save,
    Cancel,
    Delete(Uuid, usize),
    Select(Option<(Uuid, usize)>),
    /// Search, view and sort, shared with every safe page.
    List(listing::Message),
    /// Right-click on a forward: select it and open its menu here.
    Menu(Uuid, usize, iced::Point),
}

pub enum Action {
    None,
    Add(Uuid, Tunnel),
    Delete(Uuid, usize),
    Menu(Uuid, usize, iced::Point),
}

fn port(s: &str, what: &str) -> Result<u16, String> {
    s.trim()
        .parse::<u16>()
        .ok()
        .filter(|p| *p > 0)
        .ok_or_else(|| format!("{what} must be a port between 1 and 65535"))
}

impl Draft {
    fn build(&self) -> Result<(Uuid, Tunnel), String> {
        let host = self
            .host
            .ok_or("Choose the host this tunnel goes through")?;
        let lp = port(&self.listen_port, "Listen port")?;
        let target = || -> Result<(String, u16), String> {
            let h = self.target_host.trim();
            if h.is_empty() {
                return Err("Target host is required".into());
            }
            Ok((h.to_string(), port(&self.target_port, "Target port")?))
        };
        let t = match self.kind {
            Kind::Local => {
                let (dest_host, dest_port) = target()?;
                Tunnel::Local {
                    bind: "127.0.0.1".into(),
                    bind_port: lp,
                    dest_host,
                    dest_port,
                }
            }
            Kind::Remote => {
                let (local_host, local_port) = target()?;
                Tunnel::Remote {
                    remote_bind: "127.0.0.1".into(),
                    remote_port: lp,
                    local_host,
                    local_port,
                }
            }
            Kind::Dynamic => Tunnel::Dynamic {
                bind: "127.0.0.1".into(),
                bind_port: lp,
            },
        };
        Ok((host, t))
    }
}

pub fn update(state: &mut State, safe: &Safe, msg: Message) -> Action {
    let digits = |v: String| {
        v.chars()
            .filter(char::is_ascii_digit)
            .take(5)
            .collect::<String>()
    };
    match msg {
        Message::New => {
            state.selected = None;
            state.draft = Some(Draft {
                host: safe.hosts.first().map(|h| h.id),
                target_host: "localhost".into(),
                ..Draft::default()
            })
        }
        Message::Cancel => state.draft = None,
        Message::Delete(h, i) => {
            state.selected = None;
            return Action::Delete(h, i);
        }
        Message::Menu(h, i, at) => {
            state.selected = Some((h, i));
            return Action::Menu(h, i, at);
        }
        Message::Select(r) => {
            state.draft = None;
            state.selected = r;
        }
        // The app handles the list's messages for every page alike.
        Message::List(_) => {}
        Message::Save => {
            if let Some(d) = &mut state.draft {
                match d.build() {
                    Ok((h, t)) => {
                        state.draft = None;
                        return Action::Add(h, t);
                    }
                    Err(e) => d.error = Some(e),
                }
            }
        }
        other => {
            if let Some(d) = &mut state.draft {
                match other {
                    Message::Host(c) => d.host = c.id,
                    Message::Kind(k) => d.kind = k,
                    Message::ListenPort(v) => d.listen_port = digits(v),
                    Message::TargetHost(v) => d.target_host = v,
                    Message::TargetPort(v) => d.target_port = digits(v),
                    _ => {}
                }
                d.error = None;
            }
        }
    }
    Action::None
}

/// Short description and glyph for a rule.
pub fn describe(t: &Tunnel) -> (Icon, Tone, String, &'static str) {
    match t {
        Tunnel::Local {
            bind_port,
            dest_host,
            dest_port,
            ..
        } => (
            Icon::Tunnel,
            Tone::Success,
            format!("localhost:{bind_port} to {dest_host}:{dest_port}"),
            "Local",
        ),
        Tunnel::Remote {
            remote_port,
            local_host,
            local_port,
            ..
        } => (
            Icon::RemoteTunnel,
            Tone::Warning,
            format!("remote:{remote_port} to {local_host}:{local_port}"),
            "Remote",
        ),
        Tunnel::Dynamic { bind_port, .. } => (
            Icon::Globe,
            Tone::Info,
            format!("SOCKS5 on localhost:{bind_port}"),
            "Dynamic",
        ),
    }
}

/// Compact row used in the host inspector and the session side panel.
pub fn rule_row<'a, M: Clone + 'a>(t: &Tunnel) -> Element<'a, M> {
    let (icon, tone, text, kind) = describe(t);
    ListRow::new(icon, text)
        .icon_class(TextClass::Tone(tone))
        .subtitle(kind)
        .trailing(badge(&kind[..1], tone))
        .into()
}

pub fn view<'a>(
    state: &'a State,
    safe: &'a Safe,
    running: &HashMap<Uuid, Vec<TunnelStatus>>,
) -> Element<'a, Message> {
    let bar = listing::bar(
        Page::Tunnels,
        &state.listing,
        Some("Find a port or host…"),
        |labelled| {
            let new = if labelled {
                Button::secondary("New forwarding")
            } else {
                Button::icon_only(Icon::Add).class(Btn::Secondary)
            };
            vec![new.icon(Icon::Add).on_press(Message::New).into()]
        },
        Vec::new,
        Message::List,
    );
    let rules: Vec<_> = safe
        .hosts
        .iter()
        .flat_map(|h| h.tunnels.iter().enumerate().map(move |(i, t)| (h, i, t)))
        .collect();
    let body: Element<'a, Message> = if rules.is_empty() {
        empty_state(
            Icon::Tunnel,
            "Set up port forwarding",
            "Reach a remote database on localhost, expose a local port, or browse through a SOCKS5 proxy.",
            Some(
                Button::secondary("New forwarding")
                    .icon(Icon::Add)
                    .on_press(Message::New)
                    .into(),
            ),
        )
    } else {
        let q = state.listing.query();
        let found: Vec<_> = rules
            .into_iter()
            .filter(|(h, _, t)| {
                let (_, _, text, kind) = describe(t);
                listing::finds(&q, [text.as_str(), kind, h.label.as_str()])
            })
            .collect();
        let found = listing::ordered(&state.listing, found, |(_, _, t)| describe(t).2);
        if found.is_empty() {
            return column![bar, listing::no_matches(Message::List)].into();
        }
        let cards = found
            .into_iter()
            .map(|(h, i, t)| {
                let host_id = h.id;
                let (icon, tone, text, kind) = describe(t);
                let presence = match running
                    .get(&h.id)
                    .and_then(|s| s.iter().find(|s| &s.spec == t))
                {
                    Some(TunnelStatus { result: Ok(_), .. }) => Presence::Live,
                    Some(TunnelStatus { result: Err(_), .. }) => Presence::Failed,
                    None => Presence::Idle,
                };
                Item::new(icon, tone, text, format!("{kind} · through {}", h.label))
                    .presence(presence)
                    .selected(state.selected == Some((h.id, i)))
                    .on_select(Message::Select(Some((h.id, i))))
                    .on_menu(move |at| Message::Menu(host_id, i, at))
                    .view(state.listing.view)
            })
            .collect();
        scroll_padded(
            library::section(
                "Port Forwarding",
                None,
                library::items(state.listing.view, cards),
            ),
            tokens::inset::SCREEN,
        )
        .into()
    };
    column![bar, body].into()
}

/// The tunnel being made, in the side pane.
pub fn pane<'a>(state: &'a State, safe: &'a Safe) -> Option<Element<'a, Message>> {
    if let Some(d) = &state.draft {
        return Some(draft_view(d, safe));
    }
    let (host_id, i) = state.selected?;
    let host = safe.host(host_id)?;
    let rule = host.tunnels.get(i)?;
    let (_, _, text, kind) = describe(rule);
    let body = form_section(
        Some("Rule"),
        form([
            field_rows([
                field_row("Kind", typography::small(kind)),
                field_row("Through", typography::small(host.label.as_str())),
                field_row(
                    "Forwards",
                    typography::mono_fit(text, tokens::text::SMALL, TextClass::Secondary),
                ),
            ]),
            typography::small("It starts when its host connects, and stops with it.")
                .class(TextClass::Muted)
                .into(),
        ]),
    );
    Some(
        SidePane {
            title: "Port forwarding",
            actions: vec![],
            on_close: Message::Select(None),
            body,
            footer: Some(
                Button::danger("Delete rule")
                    .icon(Icon::Delete)
                    .fill()
                    .on_press(Message::Delete(host_id, i))
                    .into(),
            ),
        }
        .into(),
    )
}

fn draft_view<'a>(d: &'a Draft, safe: &'a Safe) -> Element<'a, Message> {
    let hosts: Vec<Choice> = safe
        .hosts
        .iter()
        .map(|h| Choice {
            id: Some(h.id),
            label: h.label.clone(),
        })
        .collect();
    let selected = hosts.iter().find(|c| c.id == d.host).cloned();
    let (listen, target, hint) = match d.kind {
        Kind::Local => (
            "Local port",
            "Destination",
            "Connections to localhost:<port> reach the destination as the server sees it.",
        ),
        Kind::Remote => (
            "Port on the server",
            "Forward to",
            "Connections to the server's port come back to this machine, to the address below.",
        ),
        Kind::Dynamic => (
            "SOCKS5 port",
            "",
            "Point a browser or tool at localhost:<port> as a SOCKS5 proxy.",
        ),
    };
    let route = form_section(
        Some("Through"),
        column![
            select(hosts, selected, Message::Host)
                .placeholder("Choose a host")
                .width(Length::Fill),
            segmented(
                &[
                    (Kind::Local, "Local"),
                    (Kind::Remote, "Remote"),
                    (Kind::Dynamic, "SOCKS5")
                ],
                d.kind,
                Message::Kind
            ),
            typography::small(hint),
        ]
        .spacing(tokens::form::FIELD_GAP),
    );
    let mut ports = column![
        TextField::new("5432", &d.listen_port)
            .label(listen)
            .mono()
            .tall()
            .on_input(Message::ListenPort)
    ]
    .spacing(tokens::form::FIELD_GAP);
    if d.kind != Kind::Dynamic {
        ports = ports.push(
            row![
                container(
                    TextField::new("localhost", &d.target_host)
                        .label(target)
                        .icon(Icon::Globe)
                        .mono()
                        .tall()
                        .on_input(Message::TargetHost),
                )
                .width(Length::Fill),
                container(
                    TextField::new("5432", &d.target_port)
                        .label("Port")
                        .mono()
                        .tall()
                        .on_input(Message::TargetPort),
                )
                .width(tokens::field::PORT),
            ]
            .spacing(tokens::form::FIELD_GAP)
            .align_y(alignment::Vertical::Bottom),
        );
    }
    let mut footer = column![].spacing(tokens::form::FIELD_GAP);
    if let Some(e) = &d.error {
        footer = footer.push(typography::small(e.as_str()).class(TextClass::Tone(Tone::Danger)));
    }
    SidePane {
        title: "New forwarding",
        actions: vec![],
        on_close: Message::Cancel,
        body: column![route, form_section(Some("Ports"), ports)]
            .spacing(tokens::form::GROUP_GAP)
            .into(),
        footer: Some(
            footer
                .push(
                    Button::primary("Add forwarding")
                        .fill()
                        .on_press(Message::Save),
                )
                .into(),
        ),
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::{Action, Message, State, update};
    use tero_core::Safe;

    #[test]
    fn a_right_click_selects_the_forward_and_asks_for_its_menu() {
        let safe = Safe::default();
        let host = uuid::Uuid::new_v4();
        let at = iced::Point::new(4.0, 8.0);
        let mut s = State::default();
        let action = update(&mut s, &safe, Message::Menu(host, 2, at));
        assert_eq!(s.selected, Some((host, 2)));
        assert!(matches!(action, Action::Menu(h, 2, p) if h == host && p == at));
    }
}

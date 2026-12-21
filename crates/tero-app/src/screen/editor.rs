//! The host editor: the side pane where a host is made or changed. Changes
//! to a saved host are kept as they are typed (when they are valid); a
//! new host is saved with Save or Connect.
use super::appearance;
use crate::look::LookEdit;
use iced::widget::{column, container, row, rule};
use iced::{Length, alignment};
use std::fmt;
use tero_ai::AiPolicy;
use tero_core::appearance::{LookOverride, TerminalLook};
use tero_core::model::{CopyPolicy, asks_in};
use tero_core::{Auth, Host, Safe};
use tero_ui::components::{
    Button, SidePane, TextField, TileSize, add_tags, form_section, form_setting, inline_field,
    menu_button, segmented, select, switch, tag_input, tile, typography,
};
use tero_ui::style::text::Class as TextClass;
use tero_ui::{Element, Icon, Theme, Tone, tokens};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthKind {
    Agent,
    Key,
    Password,
}

/// An option in a pick list: an id with a display label.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub id: Option<Uuid>,
    pub label: String,
}

impl fmt::Display for Choice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label)
    }
}

/// The editor's two pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    #[default]
    Connection,
    Appearance,
}

#[derive(Debug, Clone)]
pub struct Form {
    pub page: Page,
    /// This host's own terminal look.
    pub appearance: LookOverride,
    /// The word being typed into Highlight words.
    pub word: String,
    /// Whether its output may go to AI.
    pub ai: AiPolicy,
    /// See [`Host::ai_asks`].
    pub ai_asks: Option<bool>,
    pub plain_shell: bool,
    /// See [`Host::reconnect`].
    pub reconnect: Option<bool>,
    /// See [`Host::notify`].
    pub notify: Option<bool>,
    /// See [`Host::copy`].
    pub copy: CopyPolicy,
    pub id: Option<Uuid>,
    pub label: String,
    pub hostname: String,
    pub port: String,
    pub username: String,
    pub auth: AuthKind,
    pub identity: Option<Uuid>,
    pub jump: Option<Uuid>,
    pub group: String,
    pub tags: Vec<String>,
    /// The tag being typed, not yet a chip.
    pub tag_draft: String,
    pub error: Option<String>,
    /// Fields of the original host we do not edit here (tunnels, keepalive).
    base: Option<Host>,
}

#[derive(Debug, Clone)]
pub enum Message {
    Label(String),
    Hostname(String),
    Port(String),
    Username(String),
    Auth(AuthKind),
    Identity(Choice),
    Jump(Choice),
    Group(String),
    TagDraft(String),
    AddTag,
    RemoveTag(usize),
    Page(Page),
    Look(LookEdit),
    /// The word being typed into Highlight words.
    HighlightWord(String),
    /// Keep this host's output from AI, or let it go there.
    NeverSend(bool),
    /// Ask before every command AI suggests runs here, or only before
    /// one that can do harm.
    AsksBeforeRun(bool),
    /// Whether its shell is asked to report its commands.
    ShellReports(bool),
    /// Whether a lost connection is tried again, and what Settings says.
    Reconnect {
        on: bool,
        by_default: bool,
    },
    /// Whether programs here may put text on the clipboard.
    Copy(CopyPolicy),
    /// Whether its sessions raise notifications, and what Settings says.
    Notify {
        on: bool,
        by_default: bool,
    },
    /// Save a new host; `connect` opens a session to it too.
    Create {
        connect: bool,
    },
    Connect,
    Close,
    /// ⋯ pressed: open the host's menu at this point.
    Menu(iced::Point),
}

pub enum Action {
    None,
    /// A saved host changed and is still valid: keep it.
    Changed(Box<Host>),
    /// A new host to save, and connect to when `connect`.
    Create {
        host: Box<Host>,
        connect: bool,
    },
    Connect(Uuid),
    Close,
    /// Open this host's menu at the point.
    Menu(Uuid, iced::Point),
}

impl Form {
    pub fn new(safe: &Safe) -> Self {
        let user = std::env::var("USER")
            .or_else(|_| std::env::var("USERNAME"))
            .unwrap_or_default();
        let (auth, identity) = match safe.identities.first() {
            Some(i) => (AuthKind::Key, Some(i.id)),
            None => (AuthKind::Agent, None),
        };
        Self {
            page: Page::Connection,
            appearance: LookOverride::default(),
            word: String::new(),
            ai: AiPolicy::Allow,
            ai_asks: None,
            plain_shell: false,
            reconnect: None,
            notify: None,
            copy: CopyPolicy::Ask,
            id: None,
            label: String::new(),
            hostname: String::new(),
            port: "22".into(),
            username: user,
            auth,
            identity,
            jump: None,
            group: String::new(),
            tags: Vec::new(),
            tag_draft: String::new(),
            error: None,
            base: None,
        }
    }

    pub fn edit(h: &Host) -> Self {
        let (auth, identity) = match &h.auth {
            Auth::Agent => (AuthKind::Agent, None),
            Auth::Password => (AuthKind::Password, None),
            Auth::Key { identity } => (AuthKind::Key, Some(*identity)),
        };
        Self {
            page: Page::Connection,
            appearance: h.appearance.clone(),
            word: String::new(),
            id: Some(h.id),
            label: h.label.clone(),
            hostname: h.hostname.clone(),
            port: h.port.to_string(),
            username: h.username.clone(),
            auth,
            identity,
            jump: h.jump_via,
            group: h.group.clone().unwrap_or_default(),
            tags: h.tags.clone(),
            tag_draft: String::new(),
            error: None,
            base: Some(h.clone()),
            ai: h.ai,
            ai_asks: h.ai_asks,
            plain_shell: h.plain_shell,
            reconnect: h.reconnect,
            notify: h.notify,
            copy: h.copy,
        }
    }

    fn build(&self) -> Result<Host, String> {
        let hostname = self.hostname.trim();
        if hostname.is_empty() {
            return Err("Hostname is required".into());
        }
        let port: u16 = self
            .port
            .trim()
            .parse()
            .ok()
            .filter(|p| *p > 0)
            .ok_or("Port must be a number between 1 and 65535")?;
        let username = self.username.trim();
        if username.is_empty() {
            return Err("Username is required".into());
        }
        let auth = match self.auth {
            AuthKind::Agent => Auth::Agent,
            AuthKind::Password => Auth::Password,
            AuthKind::Key => Auth::Key {
                identity: self
                    .identity
                    .ok_or("Choose a key, or add one in Keychain first")?,
            },
        };
        let mut host = self.base.clone().unwrap_or_else(|| Host::new("", "", ""));
        if self.jump == Some(host.id) {
            return Err("A host can't jump through itself".into());
        }
        host.label = if self.label.trim().is_empty() {
            hostname.to_string()
        } else {
            self.label.trim().to_string()
        };
        host.hostname = hostname.to_string();
        host.port = port;
        host.username = username.to_string();
        host.auth = auth;
        host.jump_via = self.jump;
        host.group = Some(self.group.trim().to_string()).filter(|g| !g.is_empty());
        let mut tags = self.tags.clone();
        add_tags(&mut tags, &self.tag_draft);
        host.tags = tags;
        host.appearance = self.appearance.clone();
        host.ai = self.ai;
        host.ai_asks = self.ai_asks;
        host.plain_shell = self.plain_shell;
        host.reconnect = self.reconnect;
        host.notify = self.notify;
        host.copy = self.copy;
        Ok(host)
    }
}

pub fn update(form: &mut Form, msg: Message) -> Action {
    match msg {
        Message::Label(v) => form.label = v,
        Message::Hostname(v) => form.hostname = v,
        Message::Port(v) => form.port = v.chars().filter(char::is_ascii_digit).take(5).collect(),
        Message::Username(v) => form.username = v,
        Message::Auth(a) => form.auth = a,
        Message::Identity(c) => form.identity = c.id,
        Message::Jump(c) => form.jump = c.id,
        Message::Group(v) => form.group = v,
        Message::HighlightWord(v) => form.word = v,
        Message::TagDraft(v) => {
            // A comma ends a tag.
            if v.contains(',') {
                add_tags(&mut form.tags, &v);
                form.tag_draft.clear();
            } else {
                form.tag_draft = v;
            }
        }
        Message::AddTag => {
            add_tags(&mut form.tags, &form.tag_draft);
            form.tag_draft.clear();
        }
        Message::RemoveTag(i) => {
            if i < form.tags.len() {
                form.tags.remove(i);
            }
        }
        Message::Page(p) => {
            form.page = p;
            return Action::None;
        }
        Message::NeverSend(on) => {
            form.ai = if on {
                AiPolicy::NeverSend
            } else {
                AiPolicy::Allow
            }
        }
        Message::AsksBeforeRun(on) => {
            // As its group says is not a choice of its own: it follows
            // when the group changes.
            form.ai_asks = (on != asks_in(Some(&form.group))).then_some(on);
        }
        Message::ShellReports(on) => form.plain_shell = !on,
        // As Settings says is not a choice of its own: it follows when
        // Settings change.
        Message::Reconnect { on, by_default } => form.reconnect = (on != by_default).then_some(on),
        Message::Notify { on, by_default } => form.notify = (on != by_default).then_some(on),
        Message::Copy(p) => form.copy = p,
        Message::Look(edit) => {
            // A word added leaves the field empty for the next.
            if matches!(edit, LookEdit::Highlights(_)) {
                form.word.clear();
            }
            edit.apply_to(&mut form.appearance);
        }
        Message::Close => return Action::Close,
        Message::Menu(at) => {
            return match form.id {
                Some(id) => Action::Menu(id, at),
                None => Action::None,
            };
        }
        Message::Connect => {
            if let Some(id) = form.id {
                return Action::Connect(id);
            }
            return create(form, true);
        }
        Message::Create { connect } => return create(form, connect),
    }
    // A saved host keeps every valid change; a new one waits for Save.
    // A saved host's change that can't be kept says why at once: it is
    // never dropped without a word.
    match form.build() {
        Ok(host) => {
            form.error = None;
            if form.id.is_some() {
                return Action::Changed(Box::new(host));
            }
        }
        Err(e) if form.id.is_some() => form.error = Some(e),
        Err(_) => {}
    }
    Action::None
}

fn create(form: &mut Form, connect: bool) -> Action {
    match form.build() {
        Ok(host) => Action::Create {
            host: Box::new(host),
            connect,
        },
        Err(e) => {
            form.error = Some(e);
            Action::None
        }
    }
}

/// What the Appearance page needs from the app.
pub struct LookContext<'a> {
    /// The app-wide look this host falls back to.
    pub below: &'a TerminalLook,
    pub installed: &'a [String],
    pub theme: &'a Theme,
}

/// What Settings says, for the switches that follow it until changed.
#[derive(Debug, Clone, Copy)]
pub struct Defaults {
    /// Lost connections are tried again.
    pub reconnects: bool,
    /// Some kind of notification is on.
    pub notifies: bool,
}

pub fn view<'a>(
    form: &'a Form,
    safe: &'a Safe,
    defaults: Defaults,
    lx: LookContext<'a>,
) -> Element<'a, Message> {
    let pages = segmented(
        &[
            (Page::Connection, "Connection"),
            (Page::Appearance, "Appearance"),
        ],
        form.page,
        Message::Page,
    );
    let body: Element<'a, Message> = match form.page {
        Page::Connection => connection(form, safe, defaults),
        Page::Appearance => appearance::full(
            appearance::Look {
                effective: tero_core::appearance::resolve(lx.below, [&form.appearance]),
                host: Some(&form.appearance),
                below: lx.below,
                installed: lx.installed,
                theme: lx.theme,
                picker: appearance::Picker::List,
                word: &form.word,
            },
            Message::Look,
            Message::HighlightWord,
        ),
    };

    let mut footer = column![].spacing(tokens::form::FIELD_GAP);
    if let Some(e) = &form.error {
        footer = footer.push(typography::small(e.as_str()).class(TextClass::Tone(Tone::Danger)));
    }
    let footer = footer.push(match form.id {
        Some(_) => Element::from(Button::primary("Connect").fill().on_press(Message::Connect)),
        None => row![
            Button::secondary("Save")
                .fill()
                .on_press(Message::Create { connect: false }),
            Button::primary("Connect")
                .fill()
                .on_press(Message::Create { connect: true }),
        ]
        .spacing(tokens::form::BUTTON_GAP)
        .into(),
    });

    SidePane {
        title: if form.id.is_some() {
            "Edit host"
        } else {
            "New host"
        },
        // The host's less frequent actions sit behind ⋯.
        actions: form
            .id
            .map(|_| menu_button(Icon::More, "More", Message::Menu))
            .into_iter()
            .collect(),
        on_close: Message::Close,
        body: column![pages, body].spacing(tokens::form::GROUP_GAP).into(),
        footer: Some(footer.into()),
    }
    .into()
}

/// Where the host is, what it is called, and how to sign in.
fn connection<'a>(form: &'a Form, safe: &'a Safe, defaults: Defaults) -> Element<'a, Message> {
    let identities: Vec<Choice> = safe
        .identities
        .iter()
        .map(|i| Choice {
            id: Some(i.id),
            label: i.label.clone(),
        })
        .collect();
    let selected_identity = identities.iter().find(|c| c.id == form.identity).cloned();
    let mut jumps = vec![Choice {
        id: None,
        label: "Direct (no jump host)".into(),
    }];
    jumps.extend(
        safe.hosts
            .iter()
            .filter(|h| Some(h.id) != form.id)
            .map(|h| Choice {
                id: Some(h.id),
                label: h.label.clone(),
            }),
    );
    let selected_jump = jumps.iter().find(|c| c.id == form.jump).cloned();

    let auth_detail: Element<'a, Message> = match form.auth {
        AuthKind::Key if identities.is_empty() => {
            typography::small("No keys yet. Add one in Keychain, or use the SSH agent.").into()
        }
        AuthKind::Key => select(identities, selected_identity, Message::Identity)
            .placeholder("Choose a key")
            .width(Length::Fill)
            .into(),
        AuthKind::Agent => typography::small("Uses the keys loaded in your SSH agent.").into(),
        AuthKind::Password => typography::small(
            "Asked for when connecting, and kept in the system keychain if you choose.",
        )
        .into(),
    };

    // The tile shows what the host is, once a session has seen its OS.
    let glyph = form
        .base
        .as_ref()
        .map(super::host_glyph)
        .unwrap_or_else(|| Icon::Host.into());
    let tone = form
        .base
        .as_ref()
        .map(super::host_tone)
        .unwrap_or(Tone::Accent);
    let address = form_section(
        Some("Address"),
        row![
            tile(glyph, tone, TileSize::Md),
            TextField::new("IP or hostname", &form.hostname)
                .mono()
                .on_input(Message::Hostname),
        ]
        .spacing(tokens::form::FIELD_GAP)
        .align_y(alignment::Vertical::Center),
    );
    let general = form_section(
        Some("General"),
        column![
            TextField::new("Label", &form.label)
                .icon(Icon::Tag)
                .on_input(Message::Label),
            TextField::new("Group", &form.group)
                .icon(Icon::Folder)
                .on_input(Message::Group),
            tag_input(
                &form.tags,
                &form.tag_draft,
                super::tag_tone,
                Message::TagDraft,
                Message::AddTag,
                Message::RemoveTag,
            ),
        ]
        .spacing(tokens::form::FIELD_GAP),
    );
    let ssh = form_section(
        None,
        column![
            inline_field("SSH on", &form.port, "port", Message::Port),
            rule::horizontal(1),
            typography::label("Credentials").class(TextClass::Primary),
            TextField::new("Username", &form.username)
                .icon(Icon::User)
                .on_input(Message::Username),
            segmented(
                &[
                    (AuthKind::Key, "Key"),
                    (AuthKind::Agent, "Agent"),
                    (AuthKind::Password, "Password")
                ],
                form.auth,
                Message::Auth
            ),
            auth_detail,
        ]
        .spacing(tokens::form::FIELD_GAP),
    );
    let jump = form_section(
        Some("Jump host"),
        select(jumps, selected_jump, Message::Jump).width(Length::Fill),
    );
    let staying = form_section(
        Some("Session"),
        column![
            form_setting(
                "Reconnect by itself",
                Some(follows(form.reconnect)),
                switch(form.reconnect.unwrap_or(defaults.reconnects), move |on| {
                    Message::Reconnect {
                        on,
                        by_default: defaults.reconnects,
                    }
                }),
            ),
            form_setting(
                "Shell reports its commands",
                Some("Turn off if this host's shell doesn't start properly."),
                switch(!form.plain_shell, Message::ShellReports),
            ),
        ]
        .spacing(tokens::form::FIELD_GAP),
    );
    let terminal = form_section(
        Some("Terminal"),
        column![
            form_setting(
                "Notifications",
                Some(follows(form.notify)),
                switch(form.notify.unwrap_or(defaults.notifies), move |on| {
                    Message::Notify {
                        on,
                        by_default: defaults.notifies,
                    }
                }),
            ),
            form_setting(
                "Copy from programs",
                Some("Programs here may put text on your clipboard. They can never read it."),
                container(select(
                    CopyPolicy::ALL.to_vec(),
                    Some(form.copy),
                    Message::Copy,
                ))
                .width(tokens::field::SHORT),
            ),
        ]
        .spacing(tokens::form::FIELD_GAP),
    );
    let mut sections =
        column![address, general, ssh, jump, staying, terminal].spacing(tokens::form::GROUP_GAP);
    let never = form.ai == AiPolicy::NeverSend;
    let mut ai = column![form_setting(
        "Never send to AI",
        Some("Nothing from this host reaches a model."),
        switch(never, Message::NeverSend),
    )]
    .spacing(tokens::form::FIELD_GAP);
    // What follows matters only to a host AI works with.
    if !never {
        let by_group = asks_in(Some(&form.group));
        ai = ai.push(form_setting(
            "Ask before every run",
            Some(if by_group {
                "On by itself for the Production group."
            } else {
                "Otherwise only commands that can do harm ask."
            }),
            switch(form.ai_asks.unwrap_or(by_group), Message::AsksBeforeRun),
        ));
    }
    sections = sections.push(form_section(Some("AI"), ai));
    if let Some(base) = form.base.as_ref().filter(|h| !h.tunnels.is_empty()) {
        sections = sections.push(form_section(
            Some("Port forwarding"),
            column(base.tunnels.iter().map(super::tunnels::rule_row)).spacing(tokens::space::XS),
        ));
    }
    sections.into()
}

/// Under a switch that follows Settings until changed.
fn follows(set: Option<bool>) -> &'static str {
    match set {
        None => "As in Settings until you change it.",
        Some(_) => "Set for this host.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_host_says_why_a_change_cannot_be_kept() {
        let h = Host::new("web", "10.0.0.1", "deploy");
        let mut form = Form::edit(&h);
        assert!(matches!(
            update(&mut form, Message::Username(String::new())),
            Action::None
        ));
        assert_eq!(form.error.as_deref(), Some("Username is required"));
        assert!(matches!(
            update(&mut form, Message::Username("ops".into())),
            Action::Changed(_)
        ));
        assert!(form.error.is_none());
    }

    #[test]
    fn the_ai_switches_are_kept_and_asking_follows_the_group_until_set() {
        let mut form = Form::edit(&Host::new("web", "10.0.0.1", "deploy"));
        let kept = |form: &mut Form, m| match update(form, m) {
            Action::Changed(h) => h,
            _ => panic!("not kept"),
        };
        let h = kept(&mut form, Message::Group("Production".into()));
        assert_eq!((h.ai_asks, h.asks_before_run()), (None, true));
        let h = kept(&mut form, Message::AsksBeforeRun(false));
        assert!(!h.asks_before_run());
        // Set back to what the group says, it follows the group again.
        let h = kept(&mut form, Message::AsksBeforeRun(true));
        assert_eq!(h.ai_asks, None);
        let h = kept(&mut form, Message::NeverSend(true));
        assert_eq!(h.ai, tero_ai::AiPolicy::NeverSend);
    }

    #[test]
    fn reconnecting_follows_settings_until_set_for_the_host() {
        let mut form = Form::edit(&Host::new("web", "10.0.0.1", "deploy"));
        let kept = |form: &mut Form, m| match update(form, m) {
            Action::Changed(h) => h,
            _ => panic!("not kept"),
        };
        let off = Message::Reconnect {
            on: false,
            by_default: true,
        };
        let h = kept(&mut form, off);
        assert_eq!(h.reconnect, Some(false));
        assert!(!h.reconnects(true));
        // Set back to what Settings says, it follows Settings again.
        let h = kept(
            &mut form,
            Message::Reconnect {
                on: true,
                by_default: true,
            },
        );
        assert_eq!(h.reconnect, None);
        assert!(!h.reconnects(false));
    }

    #[test]
    fn notifications_follow_settings_until_set_for_the_host() {
        let mut form = Form::edit(&Host::new("web", "10.0.0.1", "deploy"));
        let kept = |form: &mut Form, on| match update(
            form,
            Message::Notify {
                on,
                by_default: true,
            },
        ) {
            Action::Changed(h) => h.notify,
            _ => panic!("not kept"),
        };
        assert_eq!(kept(&mut form, false), Some(false));
        assert_eq!(kept(&mut form, true), None);
    }
}

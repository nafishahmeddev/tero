use super::listing::{self, Listing, Page};
use super::{host_glyph, host_tone, os_name};
use crate::session::Status;
use iced::widget::{column, row, tooltip};
use iced::{Point, keyboard};
use tero_core::{Auth, Host, Safe};
use tero_ui::components::library::{self, Item};
use tero_ui::components::{
    Button, Presence, SidePane, Size, TextField, chip, empty_state, form, form_section,
    header_band, menu_area, menu_button, menu_picker, quick_connect, scroll_padded, split_button,
    tip, typography,
};
use tero_ui::drag::{self, Zones};
use tero_ui::format;
use tero_ui::style::button::Class as Btn;
use tero_ui::{Element, Glyph, Icon, Tone, tokens};
use uuid::Uuid;

pub use tero_ui::components::library::ViewMode;

#[derive(Debug, Default)]
pub struct State {
    /// What is typed in the quick-connect bar: a filter, or an address.
    pub search: String,
    /// Grid or list and sort order (its search is quick connect's).
    pub listing: Listing,
    /// The host whose details are open.
    pub selected: Option<Uuid>,
    pub group: Option<String>,
    /// Only hosts with this tag show.
    pub tag: Option<String>,
    /// Hosts picked together (⌘-click, ⇧-click), in the order picked;
    /// empty while one host or none is selected. `selected` is one of them.
    pub picked: Vec<Uuid>,
    /// The keys held now, so a click knows if it adds to the pick.
    pub modifiers: keyboard::Modifiers,
    /// Hosts being dragged onto a group, and where the pointer is.
    pub dragging: Option<Vec<Uuid>>,
    pub drag_at: Point,
    /// The Move to group pane.
    pub group_form: Option<GroupForm>,
    /// The group whose card menu is open.
    pub menu_group: Option<String>,
}

/// Naming a group for hosts: a new one, or any name typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupForm {
    pub ids: Vec<Uuid>,
    pub name: String,
}

impl State {
    /// The hosts an action applies to: every picked host, else the one
    /// selected.
    pub fn chosen(&self) -> Vec<Uuid> {
        if self.picked.len() > 1 {
            self.picked.clone()
        } else {
            self.selected.into_iter().collect()
        }
    }

    pub fn is_picked(&self, id: Uuid) -> bool {
        self.selected == Some(id) || self.picked.contains(&id)
    }

    /// Clear the pick, keeping nothing selected.
    pub fn clear_pick(&mut self) {
        self.picked.clear();
        self.selected = None;
    }

    /// A click on `id`, with the keys held now: alone it selects; with ⌘
    /// (Ctrl elsewhere) it adds or takes away; with ⇧ it picks the run
    /// from the selected host to it, in the order `shown`.
    pub fn pick(&mut self, id: Uuid, shown: &[Uuid]) {
        let m = self.modifiers;
        let toggle = if cfg!(target_os = "macos") {
            m.logo()
        } else {
            m.control()
        };
        let at = |x: Uuid| shown.iter().position(|s| *s == x);
        if m.shift()
            && let Some((a, b)) = self.selected.and_then(at).zip(at(id))
        {
            self.picked = shown[a.min(b)..=a.max(b)].to_vec();
            if self.picked.len() < 2 {
                self.picked.clear();
            }
            return;
        }
        if toggle {
            if self.picked.is_empty() {
                self.picked.extend(self.selected);
            }
            match self.picked.iter().position(|p| *p == id) {
                Some(i) => {
                    self.picked.remove(i);
                    self.selected = self.picked.last().copied();
                }
                None => {
                    self.picked.push(id);
                    self.selected = Some(id);
                }
            }
            if self.picked.len() < 2 {
                self.picked.clear();
            }
            return;
        }
        self.picked.clear();
        self.selected = Some(id);
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    /// View and sort, shared with every safe page.
    List(listing::Message),
    Search(String),
    /// Return in the quick-connect bar.
    Submit,
    Select(Uuid),
    Edit(Uuid),
    Connect(Uuid),
    Group(Option<String>),
    New,
    /// Bring in the hosts of ~/.ssh/config.
    Import,
    /// A shell on this computer.
    LocalTerminal,
    Menu(iced::Point),
    /// A host was right-clicked here.
    HostMenu(Uuid, iced::Point),
    /// The Tags button: the menu of tags to filter by.
    TagMenu(iced::Point),
    Tag(Option<String>),
    ClearFilter,
    /// Esc or the selection bar's ×.
    ClearPick,
    /// The keys held changed.
    Modifiers(keyboard::Modifiers),
    /// Hosts dragged (all the picked ones when a picked host is held).
    Drag(drag::Event<Vec<Uuid>>),
    /// Hosts dropped on a group (`None`: out of any group).
    Drop(Vec<Uuid>, Option<String>),
    /// The selection bar's Move to group button.
    MoveMenu(Point),
    /// The New group pane, for these hosts (none: an empty group).
    NewGroup(Vec<Uuid>),
    /// A group card was right-clicked here.
    GroupMenu(String, Point),
    /// Remove a group; its hosts stay, out of any group.
    RemoveGroup(String),
    /// A right click on the page's free space.
    PageMenu(Point),
    GroupName(String),
    GroupSave,
    GroupClose,
    ConnectPicked,
    RemovePicked,
    /// A saved workspace: double-click opens it, right-click its menu.
    OpenWorkspace(Uuid),
    WorkspaceMenu(Uuid, Point),
}

/// The New host split button, by its layout id.
pub const NEW_MENU: &str = "new-host";

/// The quick-connect bar, for ⌘K.
pub const QUICK_CONNECT: &str = "quick-connect";

/// A typed `user@host[:port]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub username: String,
    pub hostname: String,
    pub port: u16,
}

impl Target {
    /// `user@host` or `user@host:port`; anything else is a search.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text
            .trim()
            .strip_prefix("ssh ")
            .unwrap_or(text.trim())
            .trim();
        let (user, rest) = text.split_once('@')?;
        let (host, port) = match rest.rsplit_once(':') {
            Some((h, p)) => (h, p.parse().ok().filter(|p| *p > 0)?),
            None => (rest, 22),
        };
        let valid = |s: &str| !s.is_empty() && !s.contains(char::is_whitespace);
        (valid(user) && valid(host)).then(|| Self {
            username: user.into(),
            hostname: host.into(),
            port,
        })
    }
}

/// What the app should do after a hosts-screen message.
pub enum Action {
    None,
    Connect(Uuid),
    QuickConnect(Target),
    New,
    Import,
    LocalTerminal,
    Edit(Uuid),
    /// A host was picked: its details follow if they are open.
    Selected(Uuid),
    Menu(iced::Point),
    HostMenu(Uuid, iced::Point),
    TagMenu(iced::Point),
    /// Put these hosts in a group (`None`: out of any group).
    Group(Vec<Uuid>, Option<String>),
    /// Make group `name` and put these hosts (maybe none) in it.
    MakeGroup(Vec<Uuid>, String),
    GroupMenu(String, Point),
    RemoveGroup(String),
    ConnectMany(Vec<Uuid>),
    RemoveMany(Vec<Uuid>),
    /// The groups menu for the chosen hosts.
    MoveMenu(iced::Point),
    /// Several hosts are picked: the side pane gives way.
    Picked,
    OpenWorkspace(Uuid),
    WorkspaceMenu(Uuid, Point),
}

/// Every host on the page now, in its order.
pub fn shown<'a>(state: &State, safe: &'a Safe) -> Vec<&'a Host> {
    listing::ordered(
        &state.listing,
        safe.hosts.iter().filter(|h| matches(h, state)).collect(),
        |h: &&Host| h.label.clone(),
    )
}

pub fn update(state: &mut State, safe: &Safe, msg: Message) -> Action {
    match msg {
        Message::Search(q) => state.search = q,
        Message::Submit => {
            if let Some(t) = Target::parse(&state.search) {
                return Action::QuickConnect(t);
            }
        }
        Message::Select(id) => {
            let order: Vec<Uuid> = shown(state, safe).iter().map(|h| h.id).collect();
            state.pick(id, &order);
            return if state.picked.len() > 1 {
                Action::Picked
            } else {
                Action::Selected(id)
            };
        }
        Message::ClearPick => state.clear_pick(),
        Message::Modifiers(m) => state.modifiers = m,
        Message::Drag(drag::Event::Picked(ids)) => state.dragging = Some(ids),
        Message::Drag(drag::Event::Moved(at)) => state.drag_at = at,
        Message::Drag(drag::Event::Released) => state.dragging = None,
        Message::Drop(ids, group) => {
            state.dragging = None;
            return Action::Group(ids, group);
        }
        Message::MoveMenu(at) => return Action::MoveMenu(at),
        Message::GroupMenu(name, at) => return Action::GroupMenu(name, at),
        Message::RemoveGroup(name) => {
            if state.group.as_deref() == Some(name.as_str()) {
                state.group = None;
            }
            return Action::RemoveGroup(name);
        }
        Message::PageMenu(at) => return Action::Menu(at),
        Message::NewGroup(ids) => {
            state.group_form = Some(GroupForm {
                ids,
                name: String::new(),
            });
        }
        Message::GroupName(name) => {
            if let Some(f) = &mut state.group_form {
                f.name = name;
            }
        }
        Message::GroupSave => {
            if let Some(f) = state.group_form.take_if(|f| !f.name.trim().is_empty()) {
                return Action::MakeGroup(f.ids, f.name.trim().to_string());
            }
        }
        Message::GroupClose => state.group_form = None,
        Message::ConnectPicked => return Action::ConnectMany(state.chosen()),
        Message::OpenWorkspace(id) => return Action::OpenWorkspace(id),
        Message::WorkspaceMenu(id, at) => return Action::WorkspaceMenu(id, at),
        Message::RemovePicked => return Action::RemoveMany(state.chosen()),
        Message::Edit(id) => return Action::Edit(id),
        Message::Group(g) => state.group = g,
        Message::Tag(t) => state.tag = t,
        Message::TagMenu(at) => return Action::TagMenu(at),
        // The app handles the list's messages for every page alike.
        Message::List(_) => {}
        Message::ClearFilter => {
            state.group = None;
            state.tag = None;
            state.search.clear();
        }
        Message::Connect(id) => return Action::Connect(id),
        Message::New => return Action::New,
        Message::Import => return Action::Import,
        Message::LocalTerminal => return Action::LocalTerminal,
        Message::Menu(at) => return Action::Menu(at),
        Message::HostMenu(id, at) => return Action::HostMenu(id, at),
    }
    Action::None
}

/// Live status of each host, derived from open sessions.
pub type Statuses = std::collections::HashMap<Uuid, Status>;

/// What the hosts page knows about each host's use: its best open
/// session, how many are open, and when it was last opened.
#[derive(Debug, Default)]
pub struct Activity {
    pub status: Statuses,
    pub open: std::collections::HashMap<Uuid, usize>,
    pub last_used: std::collections::HashMap<Uuid, u64>,
    /// Unix seconds, for "Used 3 h ago".
    pub now: u64,
}

/// A host's status line and its dot: what is happening now, else when it
/// was last used.
pub fn status_line(a: &Activity, id: Uuid) -> (Presence, String) {
    let open = a.open.get(&id).copied().unwrap_or(0);
    match a.status.get(&id) {
        Some(Status::Connected) => (
            Presence::Live,
            match open {
                0 | 1 => "Connected".to_owned(),
                n => format!("Connected · {n} sessions"),
            },
        ),
        Some(Status::Connecting) => (Presence::Working, "Connecting…".to_owned()),
        Some(Status::NeedsInput) => (Presence::NeedsYou, "Waiting for you".to_owned()),
        Some(Status::Failed(_)) => (Presence::Failed, "Couldn't connect".to_owned()),
        Some(st @ Status::Away(away)) => (
            st.presence(),
            match away.now {
                crate::session::Phase::Stopped(_) => "Connection lost".to_owned(),
                crate::session::Phase::AskingYou => "Waiting for you".to_owned(),
                _ => "Reconnecting…".to_owned(),
            },
        ),
        Some(Status::Closed(_)) | None => (
            Presence::Idle,
            match a.last_used.get(&id) {
                Some(&then) => format!("Used {}", lower_first(&format::ago(then, a.now))),
                None => "Not used yet".to_owned(),
            },
        ),
    }
}

/// "Just now" → "just now", so it reads inside a sentence; dates and
/// numbers stay as they are.
fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) if f.is_alphabetic() => f.to_lowercase().chain(c).collect(),
        _ => s.to_owned(),
    }
}

fn matches(h: &Host, state: &State) -> bool {
    if let Some(g) = &state.group
        && h.group.as_deref() != Some(g.as_str())
    {
        return false;
    }
    if let Some(t) = &state.tag
        && !h.tags.contains(t)
    {
        return false;
    }
    matches_query(h, &state.search)
}

/// Every tag in the safe, once, in order.
pub fn tags(safe: &Safe) -> Vec<&str> {
    let mut all: Vec<&str> = safe
        .hosts
        .iter()
        .flat_map(|h| h.tags.iter().map(String::as_str))
        .collect();
    all.sort_unstable_by_key(|t| t.to_ascii_lowercase());
    all.dedup();
    all
}

/// Whether a search box's text finds this host: by name, address, user or
/// tag, ignoring case. Every host search in the app uses it.
pub fn matches_query(h: &Host, query: &str) -> bool {
    let q = query.trim().to_ascii_lowercase();
    q.is_empty()
        || h.label.to_ascii_lowercase().contains(&q)
        || h.hostname.to_ascii_lowercase().contains(&q)
        || h.username.to_ascii_lowercase().contains(&q)
        || h.tags.iter().any(|t| t.to_ascii_lowercase().contains(&q))
}

pub fn address(h: &Host) -> String {
    if h.port == 22 {
        format!("{}@{}", h.username, h.hostname)
    } else {
        format!("{}@{}:{}", h.username, h.hostname, h.port)
    }
}

pub fn view<'a>(state: &'a State, safe: &'a Safe, activity: &Activity) -> Element<'a, Message> {
    let target = Target::parse(&state.search);
    let bar = quick_connect(
        QUICK_CONNECT,
        "Search hosts, or type user@address to connect",
        &state.search,
        Message::Search,
        Some(Message::Submit),
        ("Connect", target.is_some().then_some(Message::Submit)),
    );
    let toolbar = if state.picked.len() > 1 {
        selection(state)
    } else {
        toolbar(state, !tags(safe).is_empty())
    };

    let visible = shown(state, safe);
    let mut sections = column![].spacing(tokens::space::SECTION_GAP);

    if safe.hosts.is_empty() {
        sections = sections.push(empty_state(
            Icon::Host,
            "No hosts yet",
            "Add your first server, or import the hosts you already have in ~/.ssh/config.",
            Some(
                row![
                    Button::secondary("Import ssh config")
                        .icon(Icon::Import)
                        .on_press(Message::Import),
                    Button::primary("New host")
                        .icon(Icon::Add)
                        .on_press(Message::New),
                ]
                .spacing(tokens::space::SM)
                .into(),
            ),
        ));
    } else {
        // Workspaces and groups, while no group is open and nothing is
        // typed.
        if state.group.is_none() && state.tag.is_none() && state.search.trim().is_empty() {
            if !safe.workspaces.is_empty() {
                let cards = safe
                    .workspaces
                    .iter()
                    .map(|w| {
                        let id = w.id;
                        Item::new(
                            Glyph::Plain(Icon::Workspace),
                            Tone::Accent,
                            w.name.as_str(),
                            workspace_line(w, safe),
                        )
                        .on_open(Message::OpenWorkspace(id))
                        .on_go(Icon::Connect, "Open", Message::OpenWorkspace(id))
                        .on_menu(move |at| Message::WorkspaceMenu(id, at))
                        .view(state.listing.view)
                    })
                    .collect();
                sections = sections.push(library::section(
                    "Workspaces",
                    None,
                    library::items(state.listing.view, cards),
                ));
            }
            let groups = safe.group_counts();
            if !groups.is_empty() {
                let cards = groups
                    .into_iter()
                    .map(|(name, n)| {
                        let card = Item::new(
                            Glyph::Plain(Icon::Group),
                            Tone::Neutral,
                            name,
                            match n {
                                0 => "Empty".to_owned(),
                                n => format::count(n, "host"),
                            },
                        )
                        .on_select(Message::Group(Some(name.to_string())))
                        .on_menu(move |at| Message::GroupMenu(name.to_string(), at))
                        .view(state.listing.view);
                        group_target(card, state, Some(name))
                    })
                    .collect();
                sections = sections.push(library::section(
                    "Groups",
                    None,
                    library::items(state.listing.view, cards),
                ));
            }
        }
        let title = state.group.as_deref().unwrap_or("Hosts");
        // Inside a group, "All hosts" also takes hosts dropped on it out
        // of the group.
        let back = state.group.as_ref().map(|_| {
            group_target(
                Button::ghost("All hosts")
                    .icon(Icon::ParentFolder)
                    .size(Size::Sm)
                    .on_press(Message::Group(None))
                    .into(),
                state,
                None,
            )
        });
        let items: Element<'a, Message> = if visible.is_empty() {
            empty_state(
                Icon::Search,
                "No matches",
                "Nothing matches this search. Type user@address to connect to it.",
                Some(
                    Button::secondary("Clear filters")
                        .on_press(Message::ClearFilter)
                        .into(),
                ),
            )
        } else {
            library::items(
                state.listing.view,
                visible
                    .into_iter()
                    .map(|h| item(h, state, activity))
                    .collect(),
            )
        };
        sections = sections.push(library::section(title, back, items));
    }

    column![
        header_band(bar, toolbar),
        // A right click on free space: the New menu (host, group, import).
        menu_area(
            scroll_padded(sections, tokens::inset::SCREEN),
            Message::PageMenu
        )
    ]
    .into()
}

/// "3 panes · web, db, This computer": what a saved workspace opens.
fn workspace_line(w: &tero_core::layout::SavedWorkspace, safe: &Safe) -> String {
    let panes = w.layout.panes();
    let names: Vec<&str> = panes
        .iter()
        .filter_map(|p| match p {
            None => Some("This computer"),
            Some(h) => safe.host(*h).map(|h| h.label.as_str()),
        })
        .collect();
    format!(
        "{} · {}",
        format::count(panes.len(), "pane"),
        names.join(", ")
    )
}

/// A group card (or "All hosts", `group: None`) that takes hosts dropped
/// on it while a drag is on.
fn group_target<'a>(
    content: Element<'a, Message>,
    state: &State,
    group: Option<&str>,
) -> Element<'a, Message> {
    let group = group.map(str::to_owned);
    let hint = match &group {
        Some(g) => format!("Move to {g}"),
        None => "Take out of the group".to_owned(),
    };
    drag::target(
        content,
        state.dragging.clone(),
        Zones::Whole,
        move |ids, _| Message::Drop(ids, group.clone()),
    )
    .hint(move |_| hint.clone())
    .into()
}

/// The band while several hosts are picked: connect to all of them, move
/// them to a group, or delete them.
fn selection(state: &State) -> Element<'_, Message> {
    library::selection_bar(
        format!("{} selected", format::count(state.picked.len(), "host")),
        vec![
            Button::secondary("Connect all")
                .icon(Icon::Connect)
                .size(Size::Sm)
                .on_press(Message::ConnectPicked)
                .into(),
            menu_picker(Icon::Group, "Move to group", Message::MoveMenu),
            Button::ghost("Delete…")
                .icon(Icon::Delete)
                .size(Size::Sm)
                .on_press(Message::RemovePicked)
                .into(),
        ],
        Message::ClearPick,
    )
}

/// The Move to group pane: a name for a new group.
pub fn group_pane(f: &GroupForm) -> Element<'_, Message> {
    let n = f.ids.len();
    SidePane {
        title: "New group",
        actions: vec![],
        on_close: Message::GroupClose,
        body: form_section(
            Some("Group"),
            form([
                TextField::new("Production", &f.name)
                    .icon(Icon::Group)
                    .tall()
                    .on_input(Message::GroupName)
                    .on_submit(Message::GroupSave)
                    .into(),
                typography::small(match n {
                    0 => "Drag hosts onto it, or pick them and choose Move to group.".to_owned(),
                    1 => "The host moves into it.".to_owned(),
                    n => format!("The {n} hosts move into it."),
                })
                .into(),
            ]),
        ),
        footer: Some(
            Button::primary(if n == 0 {
                "Make group"
            } else {
                "Move to group"
            })
            .fill()
            .on_press_maybe((!f.name.trim().is_empty()).then_some(Message::GroupSave))
            .into(),
        ),
    }
    .into()
}

/// The band under the quick-connect bar: new host, the local terminal
/// and the tag in force on the left; tag filter, sort and view on the
/// right, folding as the band narrows (`library::Bar`).
fn toolbar(state: &State, has_tags: bool) -> Element<'_, Message> {
    let actions = move |labelled: bool| -> Vec<Element<'_, Message>> {
        let terminal = if labelled {
            Button::secondary("Terminal")
        } else {
            Button::icon_only(Icon::Terminal).class(Btn::Secondary)
        };
        let mut lead = vec![
            iced::widget::container(split_button(
                "New host",
                Icon::Add,
                Message::New,
                Message::Menu,
            ))
            .id(NEW_MENU)
            .into(),
            tip(
                terminal
                    .icon(Icon::Terminal)
                    .on_press(Message::LocalTerminal),
                "A shell on this computer  ⌘L",
                tooltip::Position::Bottom,
            ),
        ];
        if let Some(t) = &state.tag {
            lead.push(chip(t.as_str(), Tone::Accent, Message::Tag(None)));
        }
        lead
    };
    let extra = move || -> Vec<Element<'_, Message>> {
        if has_tags {
            vec![menu_button(Icon::Tag, "Filter by tag", Message::TagMenu)]
        } else {
            vec![]
        }
    };
    listing::bar(
        Page::Hosts,
        &state.listing,
        None,
        actions,
        extra,
        Message::List,
    )
    .strip()
}

/// Who and where: "deploy@10.0.4.12", the port only when it is not 22.
fn subtitle(h: &Host) -> String {
    let at = if h.username.is_empty() {
        h.hostname.clone()
    } else {
        format!("{}@{}", h.username, h.hostname)
    };
    if h.port == 22 {
        at
    } else {
        format!("{at}:{}", h.port)
    }
}

/// A host on the page: its OS tile, name, [`subtitle`] and
/// [`status_line`]; Connect and Edit under the pointer.
fn item<'a>(h: &'a Host, state: &State, activity: &Activity) -> Element<'a, Message> {
    let (presence, line) = status_line(activity, h.id);
    // Holding a picked host drags every picked host.
    let carried = if state.picked.contains(&h.id) {
        state.picked.clone()
    } else {
        vec![h.id]
    };
    let card = Item::new(host_glyph(h), host_tone(h), &h.label, subtitle(h))
        .presence(presence)
        .status(line)
        .selected(state.is_picked(h.id))
        .on_select(Message::Select(h.id))
        .on_open(Message::Connect(h.id))
        .on_go(Icon::Connect, "Connect", Message::Connect(h.id))
        .on_edit(Message::Edit(h.id))
        .on_menu(move |at| Message::HostMenu(h.id, at))
        .view(state.listing.view);
    drag::source(card, carried, Message::Drag).into()
}

/// How a host signs in, for its card: `SSH agent`, the key's name or
/// `Password`, with the OS (once seen) in front. `key` finds a key by id.
pub(super) fn sign_in<'k>(
    h: &Host,
    key: impl Fn(Uuid) -> Option<&'k tero_core::Identity>,
) -> (Icon, String) {
    let (icon, how) = match &h.auth {
        Auth::Agent => (Icon::HostKey, "SSH agent".to_string()),
        Auth::Password => (Icon::Lock, "Password".to_string()),
        Auth::Key { identity } => (
            Icon::Key,
            key(*identity)
                .map(|i| i.label.clone())
                .unwrap_or_else(|| "Missing key".into()),
        ),
    };
    match h.os {
        Some(os) => (icon, format!("{} · {how}", os_name(os))),
        None => (icon, how),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_hosts_status_line_says_what_is_happening_else_when_it_was_used() {
        use super::{Activity, status_line};
        use crate::session::Status;
        use tero_ui::components::Presence;
        let (a, b, c) = (
            uuid::Uuid::new_v4(),
            uuid::Uuid::new_v4(),
            uuid::Uuid::new_v4(),
        );
        let mut act = Activity {
            now: 100_000,
            ..Activity::default()
        };
        act.status.insert(a, Status::Connected);
        act.open.insert(a, 2);
        act.last_used.insert(b, 100_000 - 3 * 3_600);
        assert_eq!(
            status_line(&act, a),
            (Presence::Live, "Connected · 2 sessions".to_owned())
        );
        act.open.insert(a, 1);
        assert_eq!(status_line(&act, a).1, "Connected");
        assert_eq!(
            status_line(&act, b),
            (Presence::Idle, "Used 3 h ago".to_owned())
        );
        act.last_used.insert(b, 100_000);
        assert_eq!(status_line(&act, b).1, "Used just now");
        assert_eq!(status_line(&act, c).1, "Not used yet");
        act.status.insert(c, Status::Failed("x".into()));
        assert_eq!(status_line(&act, c).0, Presence::Failed);
    }

    #[test]
    fn a_hosts_subtitle_is_user_at_address_with_a_port_only_when_unusual() {
        use super::subtitle;
        let mut h = tero_core::Host::new("web", "10.0.4.12", "deploy");
        assert_eq!(subtitle(&h), "deploy@10.0.4.12");
        h.port = 2222;
        assert_eq!(subtitle(&h), "deploy@10.0.4.12:2222");
        h.username.clear();
        assert_eq!(subtitle(&h), "10.0.4.12:2222");
    }

    use super::{Action, Message, State, Target, matches, tags, update};
    use tero_core::{Host, Safe};

    #[test]
    fn a_click_picks_a_host_and_only_the_pencil_edits_it() {
        let id = uuid::Uuid::new_v4();
        let mut s = State::default();
        assert!(
            matches!(update(&mut s, &Safe::default(), Message::Select(id)), Action::Selected(x) if x == id)
        );
        assert_eq!(s.selected, Some(id));
        assert!(
            matches!(update(&mut s, &Safe::default(), Message::Edit(id)), Action::Edit(x) if x == id)
        );
        assert!(
            matches!(update(&mut s, &Safe::default(), Message::Connect(id)), Action::Connect(x) if x == id)
        );
    }

    #[test]
    fn user_at_host_is_a_target() {
        let t = Target::parse("deploy@10.0.4.12").unwrap();
        assert_eq!(
            (t.username.as_str(), t.hostname.as_str(), t.port),
            ("deploy", "10.0.4.12", 22)
        );
        let t = Target::parse(" ssh root@db.internal:2222 ").unwrap();
        assert_eq!((t.hostname.as_str(), t.port), ("db.internal", 2222));
    }

    #[test]
    fn anything_else_is_a_search() {
        for s in [
            "prod", "@host", "user@", "a b@host", "u@host:0", "u@host:x", "",
        ] {
            assert_eq!(Target::parse(s), None, "{s}");
        }
    }

    #[test]
    fn a_tag_filter_shows_only_its_hosts_and_clears_with_the_rest() {
        let mut safe = Safe::default();
        let mut web = Host::new("web", "10.0.0.1", "deploy");
        web.tags = vec!["prod".into(), "eu".into()];
        let mut db = Host::new("db", "10.0.0.2", "pg");
        db.tags = vec!["staging".into(), "eu".into()];
        safe.hosts = vec![web.clone(), db.clone()];
        assert_eq!(tags(&safe), vec!["eu", "prod", "staging"]);

        let mut s = State::default();
        update(&mut s, &Safe::default(), Message::Tag(Some("prod".into())));
        assert!(matches(&web, &s) && !matches(&db, &s));
        update(&mut s, &Safe::default(), Message::Tag(Some("eu".into())));
        assert!(matches(&web, &s) && matches(&db, &s));
        s.search = "db".into();
        assert!(!matches(&web, &s) && matches(&db, &s));
        update(&mut s, &Safe::default(), Message::ClearFilter);
        assert!(s.tag.is_none() && s.search.is_empty());
    }

    fn ids(n: usize) -> Vec<Uuid> {
        (0..n).map(|_| Uuid::new_v4()).collect()
    }

    fn held(primary: bool, shift: bool) -> keyboard::Modifiers {
        let mut m = keyboard::Modifiers::empty();
        if primary {
            m |= if cfg!(target_os = "macos") {
                keyboard::Modifiers::LOGO
            } else {
                keyboard::Modifiers::CTRL
            };
        }
        if shift {
            m |= keyboard::Modifiers::SHIFT;
        }
        m
    }

    #[test]
    fn a_plain_click_selects_one_and_a_command_click_adds_or_takes_away() {
        let shown = ids(4);
        let mut s = State::default();
        s.pick(shown[1], &shown);
        assert_eq!((s.selected, s.chosen()), (Some(shown[1]), vec![shown[1]]));
        s.modifiers = held(true, false);
        s.pick(shown[3], &shown);
        assert_eq!(s.picked, vec![shown[1], shown[3]]);
        assert!(s.is_picked(shown[1]) && s.is_picked(shown[3]) && !s.is_picked(shown[2]));
        s.pick(shown[1], &shown);
        // Back to one: a plain selection again.
        assert!(s.picked.is_empty());
        assert_eq!(s.selected, Some(shown[3]));
        s.modifiers = held(false, false);
        s.pick(shown[0], &shown);
        assert_eq!((s.selected, s.picked.len()), (Some(shown[0]), 0));
    }

    #[test]
    fn a_shift_click_picks_the_run_from_the_selected_host_either_way() {
        let shown = ids(5);
        let mut s = State::default();
        s.pick(shown[3], &shown);
        s.modifiers = held(false, true);
        s.pick(shown[1], &shown);
        assert_eq!(s.picked, shown[1..=3].to_vec());
        assert_eq!(s.selected, Some(shown[3]), "the anchor stays");
        s.pick(shown[4], &shown);
        assert_eq!(s.picked, shown[3..=4].to_vec());
        s.clear_pick();
        assert!(s.chosen().is_empty());
    }

    #[test]
    fn picked_hosts_drop_on_a_group_and_a_typed_group_needs_a_name() {
        let shown = ids(2);
        let safe = Safe::default();
        let mut s = State {
            picked: shown.clone(),
            selected: Some(shown[1]),
            ..State::default()
        };
        update(
            &mut s,
            &safe,
            Message::Drag(drag::Event::Picked(shown.clone())),
        );
        assert_eq!(s.dragging.as_ref(), Some(&shown));
        let dropped = update(
            &mut s,
            &safe,
            Message::Drop(shown.clone(), Some("Web".into())),
        );
        assert!(matches!(dropped, Action::Group(ids, Some(g)) if ids == shown && g == "Web"));
        assert!(s.dragging.is_none());
        update(&mut s, &safe, Message::NewGroup(shown.clone()));
        update(&mut s, &safe, Message::GroupName("  ".into()));
        assert!(matches!(
            update(&mut s, &safe, Message::GroupSave),
            Action::None
        ));
        assert!(s.group_form.is_some());
        update(&mut s, &safe, Message::GroupName(" db ".into()));
        let saved = update(&mut s, &safe, Message::GroupSave);
        assert!(matches!(saved, Action::MakeGroup(_, g) if g == "db"));
        assert!(s.group_form.is_none());
        assert!(
            matches!(update(&mut s, &safe, Message::ConnectPicked), Action::ConnectMany(v) if v.len() == 2)
        );
    }
}

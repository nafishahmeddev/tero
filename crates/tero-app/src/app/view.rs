//! Drawing the window: sidebar, screens and the layers above them.
use super::MenuFor;
use super::WorkspaceMessage;
use super::library::list_message;
use super::tabs::TAB_STRIP;
use super::{App, Message, Screen};
use crate::net::{self};
use crate::screen::listing::{self, Listing, Page};
use crate::screen::{
    editor, files, hosts, keychain, known_hosts, logs, safes, sessions, settings, snippets, tunnels,
};
use crate::session::Session;
use iced::widget::{column, container, mouse_area, responsive, row, rule, space, stack};
use iced::{Length, Padding, alignment};
use std::collections::HashMap;
use std::rc::Rc;
use tero_ui::components::library::{Sort, ViewMode};
use tero_ui::components::{
    Button, ChromeBar, ChromeTab, MenuEntry, MenuItem, SidePane, Strip, TextField,
    chrome_toggle_noted, drag_ghost, form_section, layers, logo, menu, nav_icon, nav_item,
    scroll_padded, toast,
};
use tero_ui::style::container::Class as Box_;
use tero_ui::{Breakpoint, Element, Icon, tokens};
use uuid::Uuid;

/// The gear in the title bar, by its layout id.
pub const SETTINGS_BUTTON: &str = "settings-button";

impl App {
    pub fn view(&self) -> Element<'_, Message> {
        if let Some(flow) = &self.onboarding {
            return self.onboarding_view(flow);
        }
        let body = responsive(move |size| self.shell(Breakpoint::of(size.width)));
        self.layers(column![self.chrome(), body].into())
    }

    /// What the sessions screen and its chrome tabs draw from.
    pub(super) fn session_cx(&self) -> sessions::Context<'_> {
        sessions::Context {
            sessions: &self.sessions,
            safe: self.lookup(),
            side_panel: self.side_panel,
            side_tab: self.side_tab,
            snippet_query: &self.snippet_query,
            keyboard: (self.prompts.is_empty() || self.asking().is_some())
                && self.editor.is_none()
                && self.split_picker.is_none()
                && self.menu.is_none()
                && self.drag.is_none()
                && !self.settings_open(),
            settings: &self.settings,
            theme: &self.theme,
            installed_fonts: &self.installed_fonts,
            drag: self.drag.map(|d| d.item),
            asking: self.asking(),
            ai_on: self.settings.ai.enabled,
            ai_t: self.ai.t,
            ai_status: self.ai.status,
        }
    }

    /// The band across the top: the safe tab, then a tab per session.
    /// While a session is in front, the band wears its terminal's colours.
    fn chrome(&self) -> Element<'_, Message> {
        let in_session = self.screen == Screen::Sessions;
        // On macOS the traffic lights sit at the left of the band.
        let lead: Element<'_, Message> = if tokens::layout::TITLEBAR_HEIGHT > 0.0 {
            space().width(tokens::layout::TRAFFIC_LIGHTS_WIDTH).into()
        } else {
            logo(tokens::size::LOGO_SIDEBAR)
        };
        let cx = self.session_cx();
        let on_sftp = self.screen == Screen::Sftp;
        // The safe tab is also where safes are switched: its caret opens
        // the list of safes under it, from any screen.
        let safe = ChromeTab::new(self.safe_name(), Message::Navigate(Screen::Hosts))
            .icon(Icon::Safe)
            .active(!in_session && !on_sftp)
            .menu(
                |at| Message::Safe(super::SafeMessage::Menu(at)),
                matches!(self.menu, Some((MenuFor::Safes, _))),
            )
            .into();
        let sftp = ChromeTab::new("SFTP", Message::Navigate(Screen::Sftp))
            .icon(Icon::Files)
            .active(on_sftp)
            .into();
        let (ids, tabs): (Vec<_>, Vec<_>) = sessions::chrome_tabs(&self.tabs, cx, in_session)
            .into_iter()
            .unzip();
        let all = &self.tabs;
        let bar: Element<'_, Message> = ChromeBar {
            lead,
            fixed: vec![safe, sftp],
            tabs,
            decorate: Box::new(move |i, item| match ids.get(i) {
                Some(&id) => sessions::tab_handle(all, cx, id, item),
                None => item,
            }),
            new_tab: Message::NewTab,
            filler: Box::new(sessions::new_tab_drop(all, cx)),
            trailing: Some(self.chrome_trailing(in_session)),
            on_drag: Message::DragWindow,
            on_zoom: Message::ZoomWindow,
            strip: Strip {
                id: TAB_STRIP.into(),
                view: self.tab_strip,
                on_scroll: Rc::new(Message::TabStrip),
            },
            on_list: Rc::new(|at| Message::OpenMenu(MenuFor::AllTabs, at)),
        }
        .into();
        match self.session_theme().filter(|_| in_session) {
            Some(theme) => tero_ui::wear(theme, bar),
            None => bar,
        }
    }

    /// The app theme worn by the session in front: its terminal scheme
    /// tints the chrome, panel and frames.
    fn session_theme(&self) -> Option<tero_ui::Theme> {
        let s = self.active_session()?;
        let look =
            crate::look::for_host(&self.settings, s.host.and_then(|h| self.lookup().host(h)));
        Some(
            self.theme
                .for_session(&crate::look::style(&look, &self.theme).colors),
        )
    }

    /// Sidebar, screen and side pane, laid out for the window's width.
    fn shell(&self, bp: Breakpoint) -> Element<'_, Message> {
        // A safe that cannot be shown stands in for its pages.
        let library = matches!(
            self.screen,
            Screen::Hosts | Screen::Keychain | Screen::Tunnels | Screen::Snippets
        );
        let blocked = library
            .then(|| safes::blocked(self.safe_name(), &self.safe_state))
            .flatten();
        let content: Element<'_, Message> = if let Some(b) = blocked {
            b.map(Message::Safe)
        } else {
            match self.screen {
                Screen::Hosts => {
                    hosts::view(&self.hosts, &self.safe, &self.activity()).map(Message::Hosts)
                }
                Screen::Sessions => {
                    let view = container(sessions::view(&self.tabs, self.session_cx()))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .class(Box_::App);
                    return match self.session_theme() {
                        Some(theme) => tero_ui::wear(theme, view),
                        None => view.into(),
                    };
                }
                Screen::Sftp => {
                    // Full width: two file panes need the room.
                    let body: Element<'_, Message> = match &self.sftp {
                        Some(b) => b.view(&self.safe).map(Message::Sftp),
                        None => space().into(),
                    };
                    return container(body)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .class(Box_::App)
                        .into();
                }
                Screen::Keychain => {
                    keychain::view(&self.keychain, &self.safe).map(Message::Keychain)
                }
                Screen::Tunnels => {
                    tunnels::view(&self.tunnels, &self.safe, &self.running_tunnels())
                        .map(Message::Tunnels)
                }
                Screen::Snippets => snippets::view(
                    &self.snippets,
                    &self.safe,
                    self.active_session().is_some_and(Session::is_live),
                )
                .map(Message::Snippets),
                Screen::KnownHosts => known_hosts::view(&self.known_hosts).map(Message::KnownHosts),
                Screen::Logs => logs::view(
                    &self.logs,
                    &self.history,
                    &self.safe,
                    &self.settings.shelf,
                    &self.time_zone,
                    tero_core::history::now(),
                )
                .map(Message::Logs),
            }
        };

        let screen = row![
            self.sidebar(bp),
            rule::vertical(1),
            container(content).width(Length::Fill).height(Length::Fill)
        ];
        let screen = container(screen)
            .width(Length::Fill)
            .height(Length::Fill)
            .class(Box_::App);
        // The screen keeps one place in the widget tree (the first cell of
        // a row in a stack) with or without the pane, so opening the pane
        // never resets the screen's state (scroll, a drag, focus). Wide
        // windows give the pane its own column, the window's full height;
        // narrower ones float it over the screen, which a click beside it
        // closes.
        let pane = self.side_pane();
        let docked = bp.docked_pane();
        let mut columns = row![screen];
        let mut over = None;
        match pane {
            Some(p) if docked => columns = columns.push(p),
            Some(p) => over = Some(p),
            None => {}
        }
        let mut shell = stack![columns];
        if let Some(p) = over {
            shell = shell
                .push(
                    mouse_area(
                        container(space())
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .class(Box_::Scrim),
                    )
                    .on_press(Message::CloseSidePane),
                )
                .push(container(p).align_right(Length::Fill).height(Length::Fill));
        }
        shell.into()
    }

    /// Dialogs, menus, the drag ghost and toasts above the shell.
    fn layers<'a>(&'a self, base: Element<'a, Message>) -> Element<'a, Message> {
        // Settings over the window, which goes on running under it; any
        // prompt, menu or toast comes above it.
        let preferences = self.settings_open().then(|| {
            settings::view(
                &self.preferences,
                &self.settings,
                settings::Safes {
                    shelf: &self.settings.shelf,
                    open: self.file.is_some(),
                    has_password: self.file.as_ref().is_some_and(|f| f.has_password()),
                },
                settings::Ai {
                    status: self.ai.status,
                    test: self.ai.test,
                    key: self.ai.key,
                    requests: self.safe.ai_requests.len(),
                },
                settings::Updates {
                    check: &self.update,
                    zone: &self.time_zone,
                },
                &self.installed_fonts,
                &self.theme,
            )
            .map(Message::Settings)
        });
        // One flat stack: the body stays its first layer, so nothing that
        // opens over it resets its state.
        let mut layered = layers(base);
        if let Some(p) = preferences {
            layered = layered.modal(p, Message::Settings(settings::Message::Close));
        }
        if let Some(f) = &self.safe_form {
            let has_password = self.file.as_ref().is_some_and(|f| f.has_password());
            layered = layered.modal(
                safes::form_modal(f, has_password).map(Message::Safe),
                Message::Safe(super::SafeMessage::FormClose),
            );
        }
        if let Some(p) = self.prompts.front()
            && self.asking().is_none()
        {
            layered = layered.modal(self.prompt_view(p), Message::PromptCancel);
        } else if let Some(picker) = &self.split_picker {
            layered = layered.modal(
                sessions::split_picker(picker, &self.safe, self.active_session()),
                Message::SplitCancel,
            );
        } else if let Some(d) = self.files_dialog() {
            let cancel = Message::Sftp(crate::screen::files::Message::DialogCancel);
            layered = layered.modal(d.map(Message::Sftp), cancel);
        } else if let Some((target, at)) = self.menu
            && let Some(menu) = match target {
                MenuFor::NewHost => Some(new_host_menu()),
                MenuFor::Tags => Some(tag_menu(&self.safe, self.hosts.tag.as_deref())),
                MenuFor::AllTabs => Some(self.all_tabs_menu()),
                MenuFor::Sort(page) => Some(menu(sort_entries(page, self.listing(page).sort))),
                MenuFor::More(page) => Some(more_menu(
                    page,
                    self.listing(page),
                    !hosts::tags(&self.safe).is_empty(),
                    at,
                )),
                MenuFor::Host(id) => Some(host_menu(id, &self.settings.shelf)),
                MenuFor::Group => Some(group_menu(&self.safe, self.hosts.chosen())),
                MenuFor::GroupCard => self.hosts.menu_group.as_deref().map(group_card_menu),
                MenuFor::Workspace(id) => Some(workspace_menu(id)),
                MenuFor::File(side) => self.sftp.as_ref().map(|b| file_menu(b, side)),
                MenuFor::Safes => Some(safes::list(
                    &self.settings.shelf,
                    self.file.is_some(),
                    self.file.as_ref().is_some_and(|f| f.has_password()),
                    |m| Message::FromMenu(Box::new(Message::Safe(m))),
                )),
                MenuFor::Key(id) => Some(key_menu(id)),
                MenuFor::Snippet(id) => Some(snippet_menu(
                    id,
                    self.active_session().is_some_and(Session::is_live),
                )),
                MenuFor::Forward(h, i) => Some(forward_menu(h, i)),
                MenuFor::LogEntry(id) => Some(log_menu(id, self.log_host(id), self.log_marked(id))),
                MenuFor::LogOrder => Some(log_order_menu(self.logs.order)),
                MenuFor::LogSafe => Some(log_safe_menu(
                    logs::safes_in_log(&self.history, &self.settings.shelf),
                    self.logs.safe,
                )),
                _ => sessions::menu(target, &self.tabs, self.session_cx()),
            }
        {
            layered = layered.menu(menu, at, Message::CloseMenu);
        }
        if let Some(d) = self.drag
            && let Some((tone, label)) = sessions::ghost(d.item, &self.tabs, &self.sessions)
        {
            layered = layered.ghost(drag_ghost(tone, label), d.at);
        }
        if let Some(ids) = &self.hosts.dragging {
            let label = match ids.as_slice() {
                [one] => self
                    .safe
                    .host(*one)
                    .map(|h| h.label.clone())
                    .unwrap_or_default(),
                many => tero_ui::format::count(many.len(), "host"),
            };
            layered = layered.ghost(
                drag_ghost(tero_ui::components::Presence::Idle, label),
                self.hosts.drag_at,
            );
        }
        if self.toasts.is_empty() {
            return layered.into();
        }
        let toasts = column(self.toasts.iter().map(|t| {
            toast(
                t.tone,
                &t.title,
                &t.body,
                t.action.as_ref().map(|(l, m)| (l.as_str(), m.clone())),
                Some(Message::DismissToast(t.id)),
            )
        }))
        .spacing(tokens::space::SM);
        // Toasts keep clear of a pane at the right, so they never cover
        // its buttons.
        let beside = if self.screen == Screen::Sessions {
            if self.side_panel {
                tokens::layout::SIDE_PANEL_WIDTH
            } else {
                0.0
            }
        } else if self.side_pane().is_some() {
            tokens::layout::SIDE_PANE_WIDTH
        } else {
            0.0
        };
        layered
            .push(
                container(toasts)
                    .padding(Padding::new(tokens::space::XL).right(tokens::space::XL + beside))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(alignment::Horizontal::Right)
                    .align_y(alignment::Vertical::Bottom),
            )
            .into()
    }

    /// The pane at the right where something is being made or edited.
    pub(super) fn side_pane(&self) -> Option<Element<'_, Message>> {
        if !matches!(self.safe_state, super::SafeState::Open) {
            return None;
        }
        let Some(form) = self.editor.as_ref() else {
            return match self.screen {
                Screen::Keychain => {
                    keychain::pane(&self.keychain, &self.safe).map(|p| p.map(Message::Keychain))
                }
                Screen::Snippets => snippets::pane(
                    &self.snippets,
                    self.active_session().is_some_and(Session::is_live),
                )
                .map(|p| p.map(Message::Snippets)),
                Screen::Tunnels => {
                    tunnels::pane(&self.tunnels, &self.safe).map(|p| p.map(Message::Tunnels))
                }
                Screen::KnownHosts => {
                    known_hosts::pane(&self.known_hosts).map(|p| p.map(Message::KnownHosts))
                }
                Screen::Logs => logs::pane(
                    &self.logs,
                    &self.history,
                    &self.safe,
                    &self.time_zone,
                    tero_core::history::now(),
                )
                .map(|p| p.map(Message::Logs)),
                Screen::Hosts => match &self.rename {
                    Some(r) => Some(rename_pane(r)),
                    None => self
                        .hosts
                        .group_form
                        .as_ref()
                        .map(|f| hosts::group_pane(f).map(Message::Hosts)),
                },
                _ => None,
            };
        };
        Some(
            editor::view(
                form,
                &self.safe,
                editor::Defaults {
                    reconnects: self.settings.terminal.reconnect,
                    notifies: {
                        let n = &self.settings.notify;
                        n.long_commands || n.waiting || n.bell
                    },
                },
                editor::LookContext {
                    below: &self.settings.terminal.look,
                    installed: &self.installed_fonts,
                    theme: &self.theme,
                },
            )
            .map(Message::Editor),
        )
    }

    /// A dialog raised by the SFTP tab, if it is in front.
    pub(super) fn files_dialog(&self) -> Option<Element<'_, crate::screen::files::Message>> {
        if self.screen != Screen::Sftp {
            return None;
        }
        self.sftp.as_ref()?.dialog_view()
    }

    pub(super) fn running_tunnels(&self) -> HashMap<Uuid, Vec<net::TunnelStatus>> {
        let mut map: HashMap<Uuid, Vec<net::TunnelStatus>> = HashMap::new();
        for s in &self.sessions {
            if let (Some(host), Some(live)) =
                (s.host, s.link.as_ref().and_then(net::Transport::ssh))
            {
                map.entry(host)
                    .or_default()
                    .extend(live.tunnels.iter().cloned());
            }
        }
        map
    }

    /// The title bar's right end: the session's tools when one is in
    /// front, then Settings (kept out of the sidebar, which lists data).
    fn chrome_trailing(&self, in_session: bool) -> Element<'_, Message> {
        let mut r = row![]
            .spacing(tokens::space::XS)
            .align_y(alignment::Vertical::Center);
        if in_session && let Some(tools) = sessions::chrome_tools(&self.tabs, self.session_cx()) {
            r = r.push(tools);
        }
        let gear = chrome_toggle_noted(
            Icon::Settings,
            "Settings  ⌘,",
            self.settings_open(),
            self.update.newer().is_some(),
            Message::Settings(if self.settings_open() {
                settings::Message::Close
            } else {
                settings::Message::Open
            }),
        );
        r.push(container(gear).id(SETTINGS_BUTTON)).into()
    }

    /// How many things a safe page holds, for its sidebar row; none for
    /// pages that are a record (Known Hosts, Logs).
    fn page_count(&self, screen: Screen) -> Option<usize> {
        let v = &self.safe;
        match screen {
            Screen::Hosts => Some(v.hosts.len()),
            Screen::Keychain => Some(v.identities.len()),
            Screen::Tunnels => Some(v.hosts.iter().map(|h| h.tunnels.len()).sum()),
            Screen::Snippets => Some(v.snippets.len()),
            _ => None,
        }
    }

    pub(super) fn sidebar(&self, bp: Breakpoint) -> Element<'_, Message> {
        let labelled = bp.labelled_sidebar();
        let pages = [
            (Icon::Host, "Hosts", Screen::Hosts),
            (Icon::Key, "Keychain", Screen::Keychain),
            (Icon::Tunnel, "Port Forwarding", Screen::Tunnels),
            (Icon::Snippet, "Snippets", Screen::Snippets),
            (Icon::HostKey, "Known Hosts", Screen::KnownHosts),
            (Icon::History, "Logs", Screen::Logs),
        ];
        let nav: Element<'_, Message> = column(pages.map(|(icon, label, screen)| {
            let active = self.screen == screen;
            let go = Message::Navigate(screen);
            if !labelled {
                return nav_icon(icon, label, active, go);
            }
            let item = nav_item(icon, label, active, go);
            match self.page_count(screen) {
                Some(n) => item.count(n).into(),
                None => item.into(),
            }
        }))
        .spacing(tokens::layout::NAV_SPACING)
        .into();

        // The scrollbar sits in the sidebar's right inset.
        let inset = Padding::ZERO
            .left(tokens::inset::SIDEBAR_X)
            .right(tokens::inset::SIDEBAR_X);
        container(scroll_padded(nav, inset))
            .padding(
                Padding::ZERO
                    .top(tokens::inset::SIDEBAR_Y)
                    .bottom(tokens::inset::SIDEBAR_Y),
            )
            .width(if labelled {
                tokens::layout::SIDEBAR_WIDTH
            } else {
                tokens::layout::SIDEBAR_COMPACT_WIDTH
            })
            .height(Length::Fill)
            .class(Box_::Panel)
            .into()
    }
}

/// Behind the chevron of New host: the other ways to add hosts.
/// A host's right-click menu: Connect, Edit, Duplicate, Remove.
fn host_menu(id: Uuid, shelf: &tero_core::safe::shelf::Shelf) -> Element<'_, Message> {
    let pick = |m: Message| Message::FromMenu(Box::new(m));
    let moves = safes::move_entries(shelf, id, |m| pick(Message::Safe(m)));
    let mut entries = vec![
        MenuItem::new(Icon::Connect, "Connect")
            .on_press(pick(Message::Hosts(hosts::Message::Connect(id))))
            .into(),
        MenuItem::new(Icon::Edit, "Edit")
            .on_press(pick(Message::EditHost(id)))
            .into(),
        MenuItem::new(Icon::Copy, "Duplicate")
            .on_press(pick(Message::DuplicateHost(id)))
            .into(),
    ];
    if !moves.is_empty() {
        entries.push(MenuEntry::Separator);
        entries.extend(moves);
    }
    entries.push(MenuEntry::Separator);
    entries.push(
        MenuItem::new(Icon::Delete, "Remove")
            .danger()
            .on_press(pick(Message::RemoveHost(id)))
            .into(),
    );
    menu(entries)
}

fn key_menu<'a>(id: Uuid) -> Element<'a, Message> {
    let pick = |m: Message| Message::FromMenu(Box::new(m));
    menu(vec![
        MenuItem::new(Icon::Info, "Details")
            .on_press(pick(Message::Keychain(keychain::Message::Select(Some(id)))))
            .into(),
        MenuEntry::Separator,
        MenuItem::new(Icon::Delete, "Remove")
            .danger()
            .on_press(pick(Message::Keychain(keychain::Message::Remove(id))))
            .into(),
    ])
}

fn snippet_menu<'a>(id: Uuid, can_run: bool) -> Element<'a, Message> {
    let pick = |m: Message| Message::FromMenu(Box::new(m));
    let mut run = MenuItem::new(Icon::Run, "Run in the active session");
    if can_run {
        run = run.on_press(pick(Message::Snippets(snippets::Message::Run(id))));
    }
    menu(vec![
        run.into(),
        MenuItem::new(Icon::Edit, "Edit")
            .on_press(pick(Message::Snippets(snippets::Message::Edit(id))))
            .into(),
        MenuEntry::Separator,
        MenuItem::new(Icon::Delete, "Remove")
            .danger()
            .on_press(pick(Message::Snippets(snippets::Message::Delete(id))))
            .into(),
    ])
}

fn forward_menu<'a>(host: Uuid, i: usize) -> Element<'a, Message> {
    let pick = |m: Message| Message::FromMenu(Box::new(m));
    menu(vec![
        MenuItem::new(Icon::Info, "Details")
            .on_press(pick(Message::Tunnels(tunnels::Message::Select(Some((
                host, i,
            ))))))
            .into(),
        MenuEntry::Separator,
        MenuItem::new(Icon::Delete, "Remove")
            .danger()
            .on_press(pick(Message::Tunnels(tunnels::Message::Delete(host, i))))
            .into(),
    ])
}

fn log_menu<'a>(id: Uuid, host: Option<Uuid>, marked: bool) -> Element<'a, Message> {
    let pick = |m: Message| Message::FromMenu(Box::new(m));
    let mut connect = MenuItem::new(Icon::Connect, "Connect");
    if let Some(h) = host {
        connect = connect.on_press(pick(Message::Hosts(hosts::Message::Connect(h))));
    }
    let bookmark = if marked {
        MenuItem::new(Icon::Bookmark, "Remove bookmark")
            .on_press(pick(Message::Logs(logs::Message::Unbookmark(id))))
    } else {
        MenuItem::new(Icon::Bookmark, "Bookmark")
            .on_press(pick(Message::Logs(logs::Message::Bookmark(id))))
    };
    menu(vec![
        connect.into(),
        bookmark.into(),
        MenuEntry::Separator,
        MenuItem::new(Icon::Delete, "Remove from log")
            .danger()
            .on_press(pick(Message::RemoveLogEntry(id)))
            .into(),
    ])
}

/// An SFTP row's menu: open a folder, copy to the other side, rename,
/// delete.
fn file_menu<'a>(b: &files::Browser, side: files::Side) -> Element<'a, Message> {
    let pick = |m: files::Message| Message::FromMenu(Box::new(Message::Sftp(m)));
    let copy = match side {
        files::Side::Local => "Upload to the server",
        files::Side::Remote => "Download to this computer",
    };
    let mut entries: Vec<MenuEntry<'a, Message>> = Vec::new();
    if b.selected_is_folder(side) {
        entries.push(
            MenuItem::new(Icon::Files, "Open")
                .on_press(pick(files::Message::OpenSelected(side)))
                .into(),
        );
    }
    entries.push(
        MenuItem::new(
            match side {
                files::Side::Local => Icon::Upload,
                files::Side::Remote => Icon::Download,
            },
            copy,
        )
        .on_press_maybe(b.is_ready().then(|| pick(files::Message::Send(side))))
        .into(),
    );
    entries.push(MenuEntry::Separator);
    entries.push(
        MenuItem::new(Icon::Edit, "Rename…")
            .on_press(pick(files::Message::Ask(side, files::Ask::Rename)))
            .into(),
    );
    entries.push(
        MenuItem::new(Icon::Delete, "Delete…")
            .danger()
            .on_press(pick(files::Message::Ask(side, files::Ask::Delete)))
            .into(),
    );
    menu(entries)
}

/// A saved workspace's menu.
fn workspace_menu<'a>(id: Uuid) -> Element<'a, Message> {
    let pick = |m: WorkspaceMessage| Message::FromMenu(Box::new(Message::Workspace(m)));
    menu(vec![
        MenuItem::new(Icon::Connect, "Open")
            .on_press(pick(WorkspaceMessage::Open(id)))
            .into(),
        MenuItem::new(Icon::Edit, "Rename…")
            .on_press(pick(WorkspaceMessage::Rename(id)))
            .into(),
        MenuEntry::Separator,
        MenuItem::new(Icon::Delete, "Delete")
            .danger()
            .on_press(pick(WorkspaceMessage::Delete(id)))
            .into(),
    ])
}

/// Renaming a saved workspace.
fn rename_pane(r: &super::Rename) -> Element<'_, Message> {
    let msg = |m: WorkspaceMessage| Message::Workspace(m);
    SidePane {
        title: "Rename workspace",
        actions: vec![],
        on_close: msg(WorkspaceMessage::CloseRename),
        body: form_section(
            Some("Name"),
            TextField::new("Deploy day", &r.name)
                .icon(Icon::Workspace)
                .tall()
                .on_input(move |n| msg(WorkspaceMessage::Name(n)))
                .on_submit(msg(WorkspaceMessage::SaveName)),
        ),
        footer: Some(
            Button::primary("Save")
                .fill()
                .on_press_maybe(
                    (!r.name.trim().is_empty()).then_some(msg(WorkspaceMessage::SaveName)),
                )
                .into(),
        ),
    }
    .into()
}

/// The log's orders, the one in force checked.
fn log_order_menu<'a>(current: logs::Order) -> Element<'a, Message> {
    menu(
        logs::Order::ALL
            .into_iter()
            .map(|o| {
                MenuItem::new(Icon::Sort, o.label())
                    .checked(o == current)
                    .on_press(Message::FromMenu(Box::new(Message::Logs(
                        logs::Message::Order(o),
                    ))))
                    .into()
            })
            .collect(),
    )
}

/// Every safe the log has sessions from, and all of them.
fn log_safe_menu<'a>(safes: Vec<(Uuid, &'a str)>, current: Option<Uuid>) -> Element<'a, Message> {
    let pick = |s: Option<Uuid>| Message::FromMenu(Box::new(Message::Logs(logs::Message::Safe(s))));
    let mut entries: Vec<MenuEntry<'a, Message>> = vec![
        MenuItem::new(Icon::Safe, "All safes")
            .checked(current.is_none())
            .on_press(pick(None))
            .into(),
        MenuEntry::Separator,
    ];
    entries.extend(safes.into_iter().map(|(id, name)| {
        MenuItem::new(Icon::Safe, name)
            .checked(current == Some(id))
            .on_press(pick(Some(id)))
            .into()
    }));
    menu(entries)
}

impl App {
    /// Every tab, by its title; the one in front checked.
    fn all_tabs_menu(&self) -> Element<'_, Message> {
        let pick = |m: Message| Message::FromMenu(Box::new(m));
        let front = self.tabs.active().map(|w| w.id);
        let entries = self
            .tabs
            .iter()
            .filter_map(|w| {
                let lead = w.focused()?;
                let s = self.sessions.iter().find(|s| s.id == lead)?;
                let label = sessions::tab_title_line(w, &self.sessions)?;
                Some(
                    MenuItem::new(
                        if s.is_local() {
                            Icon::Terminal
                        } else {
                            Icon::Host
                        },
                        label,
                    )
                    .checked(front == Some(w.id))
                    .on_press(pick(Message::SelectTab(w.id)))
                    .into(),
                )
            })
            .collect();
        menu(entries)
    }
}

/// Every tag, the one in force checked; picking it again clears it.
fn tag_menu<'a>(safe: &'a tero_core::Safe, current: Option<&str>) -> Element<'a, Message> {
    let pick = |m: Message| Message::FromMenu(Box::new(m));
    let mut entries: Vec<MenuEntry<'a, Message>> = vec![
        MenuItem::new(Icon::Host, "All hosts")
            .checked(current.is_none())
            .on_press(pick(Message::Hosts(hosts::Message::Tag(None))))
            .into(),
        MenuEntry::Separator,
    ];
    for t in hosts::tags(safe) {
        let on = current == Some(t);
        entries.push(
            MenuItem::new(Icon::Tag, t)
                .checked(on)
                .on_press(pick(Message::Hosts(hosts::Message::Tag(
                    (!on).then(|| t.to_owned()),
                ))))
                .into(),
        );
    }
    menu(entries)
}

/// A group card's menu: open it, or remove it (its hosts stay).
fn group_card_menu<'a>(name: &str) -> Element<'a, Message> {
    let pick = |m: hosts::Message| Message::FromMenu(Box::new(Message::Hosts(m)));
    menu(vec![
        MenuItem::new(Icon::Folder, "Open")
            .on_press(pick(hosts::Message::Group(Some(name.to_owned()))))
            .into(),
        MenuItem::new(Icon::Close, "Remove group")
            .on_press(pick(hosts::Message::RemoveGroup(name.to_owned())))
            .into(),
    ])
}

/// Where picked hosts can go: each group (the one they all share
/// checked), out of any group, or a new one.
fn group_menu<'a>(safe: &'a tero_core::Safe, ids: Vec<Uuid>) -> Element<'a, Message> {
    let pick = |m: hosts::Message| Message::FromMenu(Box::new(Message::Hosts(m)));
    let mut shared = ids
        .iter()
        .filter_map(|id| safe.host(*id))
        .map(|h| h.group.as_deref());
    let first = shared.next().flatten();
    let common = shared.all(|g| g == first).then_some(first).flatten();
    let mut entries: Vec<MenuEntry<'a, Message>> = safe
        .groups()
        .into_iter()
        .map(|g| {
            MenuItem::new(Icon::Group, g)
                .checked(common == Some(g))
                .on_press(pick(hosts::Message::Drop(ids.clone(), Some(g.to_owned()))))
                .into()
        })
        .collect();
    if !entries.is_empty() {
        entries.push(MenuEntry::Separator);
    }
    entries.push(
        MenuItem::new(Icon::Add, "New group…")
            .on_press(pick(hosts::Message::NewGroup(ids.clone())))
            .into(),
    );
    if ids
        .iter()
        .any(|id| safe.host(*id).is_some_and(|h| h.group.is_some()))
    {
        entries.push(
            MenuItem::new(Icon::Close, "Out of the group")
                .on_press(pick(hosts::Message::Drop(ids, None)))
                .into(),
        );
    }
    menu(entries)
}

/// A safe page's sort orders, the one in force checked.
fn sort_entries<'a>(page: Page, current: Sort) -> Vec<MenuEntry<'a, Message>> {
    Sort::ALL
        .into_iter()
        .map(|s| {
            MenuItem::new(Icon::Sort, s.label())
                .checked(s == current)
                .on_press(Message::FromMenu(Box::new(list_message(
                    page,
                    listing::Message::Sort(s),
                ))))
                .into()
        })
        .collect()
}

/// A narrow safe band's ⋯ menu: the view, the sort orders, and on the
/// hosts page the tag filter (its own menu, opened where this one was).
fn more_menu<'a>(page: Page, l: &Listing, has_tags: bool, at: iced::Point) -> Element<'a, Message> {
    let pick = |m: listing::Message| Message::FromMenu(Box::new(list_message(page, m)));
    let mut entries: Vec<MenuEntry<'a, Message>> = Vec::new();
    if page.has_views() {
        entries.push(
            MenuItem::new(Icon::Grid, "Grid")
                .checked(l.view == ViewMode::Grid)
                .on_press(pick(listing::Message::View(ViewMode::Grid)))
                .into(),
        );
        entries.push(
            MenuItem::new(Icon::List, "List")
                .checked(l.view == ViewMode::List)
                .on_press(pick(listing::Message::View(ViewMode::List)))
                .into(),
        );
    }
    if page.sorts() {
        if !entries.is_empty() {
            entries.push(MenuEntry::Separator);
        }
        entries.extend(sort_entries(page, l.sort));
    }
    if page == Page::Hosts && has_tags {
        entries.push(MenuEntry::Separator);
        entries.push(
            MenuItem::new(Icon::Tag, "Filter by tag…")
                .on_press(Message::FromMenu(Box::new(Message::Hosts(
                    hosts::Message::TagMenu(at),
                ))))
                .into(),
        );
    }
    menu(entries)
}

fn new_host_menu<'a>() -> Element<'a, Message> {
    let pick = |m: Message| Message::FromMenu(Box::new(m));
    menu(vec![
        MenuItem::new(Icon::Add, "New host")
            .on_press(pick(Message::Hosts(hosts::Message::New)))
            .into(),
        MenuItem::new(Icon::Group, "New group…")
            .on_press(pick(Message::Hosts(hosts::Message::NewGroup(Vec::new()))))
            .into(),
        MenuItem::new(Icon::Import, "Import ~/.ssh/config")
            .on_press(pick(Message::ImportSshConfig))
            .into(),
    ])
}

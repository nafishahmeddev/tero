//! Sessions, tabs and panes: connecting, splitting, drag and drop, menus.
use super::prompts::keychain_task;
use super::{App, Message, Prompt, Screen};
use crate::look;
use crate::net::{self, ConnectError, Transport, UiVerifier};
use crate::screen::listing::Page;
use crate::screen::sessions::SideTab;
use crate::screen::tunnels;
use crate::session::{self, Session, SessionId};
use crate::workspace::{Dragged, DropAt, TabId};
use iced::widget::pane_grid;
use iced::{Point, Task};
use std::sync::Arc;
use tero_core::history::Outcome;
use tero_core::keychain::{self as os_keychain, SecretKind};
use tero_core::shell::{ShellEvent, ShellInput};
use tero_term::Select;
use tero_ui::Tone;
use tero_ui::drag;
use tokio::sync::mpsc;
use uuid::Uuid;

/// What a new pane from the split picker opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitTo {
    /// Another session like the focused one.
    Same,
    Host(Uuid),
    /// A shell on this computer.
    Local,
}

/// The scrolling tab strip, to scroll a tab into view.
pub const TAB_STRIP: &str = "tab-strip";

/// A local terminal's tab and pane title.
pub const LOCAL_LABEL: &str = "Local Terminal";

/// What a context menu belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuFor {
    Tab(TabId),
    Pane(SessionId),
    /// A terminal's right-click menu.
    Terminal(SessionId),
    /// The menu of the New host button.
    NewHost,
    /// A host's right-click menu.
    Host(Uuid),
    /// The groups the picked hosts can move to.
    Group,
    /// A group card's menu (the group is `hosts.menu_group`).
    GroupCard,
    /// A saved workspace's menu.
    Workspace(Uuid),
    /// The selected row of an SFTP side.
    File(crate::screen::files::Side),
    /// The log's order, and its safe filter.
    LogOrder,
    LogSafe,
    /// A key's, a snippet's, a port forward's (host, index) menu.
    Key(Uuid),
    Snippet(Uuid),
    Forward(Uuid, usize),
    /// The hosts page's tag filter.
    Tags,
    /// Every tab, from the tab strip's ⌄ button.
    AllTabs,
    /// A safe page's sort orders.
    Sort(Page),
    /// A narrow safe band's ⋯: view and sort (and tags on Hosts).
    More(Page),
    /// A connection log entry's menu.
    LogEntry(Uuid),
    /// The safe switcher's list of safes.
    Safes,
}

/// A drag in progress.
#[derive(Debug, Clone, Copy)]
pub struct Drag {
    pub item: Dragged,
    /// Pointer position, for the ghost.
    pub at: Point,
}

/// Choosing what goes into a new split pane.
pub struct SplitPicker {
    pub axis: pane_grid::Axis,
    pub search: String,
}

impl App {
    /// A menu row was chosen: the menu closes, then the row's action runs.
    pub(super) fn choose_from_menu(&mut self, action: Message) -> Task<Message> {
        self.menu = None;
        self.update(action)
    }

    pub(super) fn open_menu(&mut self, target: MenuFor, at: Point) {
        self.drag = None;
        match target {
            MenuFor::Tab(tab) => self.tabs.select(tab),
            MenuFor::Pane(s) | MenuFor::Terminal(s) => {
                // What the terminal's menu does is done in the terminal.
                if matches!(target, MenuFor::Terminal(_))
                    && let Some(x) = self.session_mut(s)
                {
                    x.give_keys();
                }
                if let Some(tab) = self.tabs.of_session(s).map(|t| t.id)
                    && let Some(w) = self.tabs.get_mut(tab)
                {
                    w.focus_session(s);
                }
            }
            MenuFor::NewHost
            | MenuFor::Tags
            | MenuFor::AllTabs
            | MenuFor::Sort(_)
            | MenuFor::More(_)
            | MenuFor::Host(_)
            | MenuFor::Key(_)
            | MenuFor::Snippet(_)
            | MenuFor::Forward(..)
            | MenuFor::LogEntry(_)
            | MenuFor::Safes
            | MenuFor::Group
            | MenuFor::GroupCard
            | MenuFor::LogOrder
            | MenuFor::LogSafe
            | MenuFor::Workspace(_)
            | MenuFor::File(_) => {}
        }
        self.menu = Some((target, at));
    }

    pub(super) fn close_menu(&mut self) {
        self.menu = None;
    }

    pub(super) fn on_drag(&mut self, ev: drag::Event<Dragged>) {
        match ev {
            drag::Event::Picked(item) => {
                self.menu = None;
                self.drag = Some(Drag {
                    item,
                    at: Point::ORIGIN,
                });
            }
            drag::Event::Moved(at) => {
                if let Some(d) = &mut self.drag {
                    d.at = at;
                }
            }
            drag::Event::Released => self.drag = None,
        }
    }

    pub(super) fn on_drop(&mut self, item: Dragged, at: DropAt) {
        self.drag = None;
        let fresh = self.id();
        if self.tabs.drop(item, at, || fresh) {
            self.screen = Screen::Sessions;
        }
    }

    /// What a session is for: its host, or `None` for this computer.
    /// `None` outside when there is no such session.
    fn host_of(&self, s: SessionId) -> Option<Option<Uuid>> {
        self.sessions.iter().find(|x| x.id == s).map(|x| x.host)
    }

    /// Another session like `s` (its host, or a local shell), in a new
    /// pane to its right.
    pub(super) fn duplicate(&mut self, s: SessionId) -> Task<Message> {
        let Some(host) = self.host_of(s) else {
            return Task::none();
        };
        if let Some(tab) = self.tabs.of_session(s).map(|t| t.id) {
            self.tabs.select(tab);
            if let Some(w) = self.tabs.get_mut(tab) {
                w.focus_session(s);
            }
        }
        self.open_split(host, pane_grid::Axis::Vertical)
    }

    /// Another session like `s`, in a tab of its own.
    pub(super) fn duplicate_in_new_tab(&mut self, s: SessionId) -> Task<Message> {
        match self.host_of(s) {
            Some(host) => self.open_tab(host),
            None => Task::none(),
        }
    }

    pub(super) fn move_to_new_tab(&mut self, s: SessionId) {
        self.on_drop(Dragged::Pane(s), DropAt::NewTab);
    }

    pub(super) fn equalize_panes(&mut self) {
        if let Some(w) = self.tabs.active_mut() {
            w.equalize();
        }
    }

    pub(super) fn close_other_tabs(&mut self, keep: TabId) {
        for id in self.tabs.close_others(keep) {
            self.close_session(id);
        }
    }

    /// Send a snippet to the focused terminal; `run` presses Return too.
    pub(super) fn run_snippet(&mut self, id: Uuid, run: bool) -> Task<Message> {
        let cmd = self
            .safe
            .snippets
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.command.clone());
        if let (Some(cmd), Some(active)) = (cmd, self.focused()) {
            self.screen = Screen::Sessions;
            return self.on_session(active, session::Message::Input(snippet_input(&cmd, run)));
        }
        Task::none()
    }

    pub(super) fn select_tab(&mut self, id: TabId) {
        self.tabs.select(id);
        self.screen = Screen::Sessions;
    }

    pub(super) fn focus_pane(&mut self, tab: TabId, pane: pane_grid::Pane) {
        if let Some(w) = self.tabs.get_mut(tab) {
            w.focus = pane;
        }
    }

    pub(super) fn resize_pane(&mut self, tab: TabId, ev: pane_grid::ResizeEvent) {
        if let Some(w) = self.tabs.get_mut(tab) {
            w.panes.resize(ev.split, ev.ratio);
        }
    }

    pub(super) fn open_split_picker(&mut self, axis: pane_grid::Axis) {
        if self.tabs.active().is_some() {
            self.split_picker = Some(SplitPicker {
                axis,
                search: String::new(),
            });
        }
    }

    pub(super) fn split_search(&mut self, q: String) {
        if let Some(p) = &mut self.split_picker {
            p.search = q;
        }
    }

    pub(super) fn split_cancel(&mut self) {
        self.split_picker = None;
    }

    pub(super) fn split_with(&mut self, to: SplitTo) -> Task<Message> {
        let Some(picker) = self.split_picker.take() else {
            return Task::none();
        };
        let target = match to {
            SplitTo::Same => match self.active_session() {
                Some(s) => s.host,
                None => return Task::none(),
            },
            SplitTo::Host(h) => Some(h),
            SplitTo::Local => None,
        };
        self.open_split(target, picker.axis)
    }

    /// A double-click on the title bar's empty space: zoom, minimize or
    /// nothing, as the system is set.
    pub(super) fn title_bar_double_click(&self) -> Task<Message> {
        use crate::platform::DoubleClick;
        match DoubleClick::current() {
            DoubleClick::Zoom => iced::window::latest().and_then(iced::window::toggle_maximize),
            #[cfg(target_os = "macos")]
            DoubleClick::Minimize => {
                iced::window::latest().and_then(|id| iced::window::minimize(id, true))
            }
            #[cfg(target_os = "macos")]
            DoubleClick::Nothing => Task::none(),
        }
    }

    /// Scroll the tab strip so the tab in front shows, if it scrolls.
    pub(super) fn reveal_active_tab(&self) -> Task<Message> {
        let Some(active) = self.tabs.active().map(|w| w.id) else {
            return Task::none();
        };
        let Some(i) = self.tabs.iter().position(|w| w.id == active) else {
            return Task::none();
        };
        match self.tab_strip.reveal(i) {
            Some(x) => iced::widget::operation::scroll_to(
                TAB_STRIP,
                iced::widget::scrollable::AbsoluteOffset { x, y: 0.0 },
            ),
            None => Task::none(),
        }
    }

    pub(super) fn toggle_broadcast(&mut self) {
        if let Some(w) = self.tabs.active_mut()
            && w.is_split()
        {
            w.broadcast = !w.broadcast;
        }
    }

    pub(super) fn focus_on_pane(&mut self, tab: TabId, pane: pane_grid::Pane) {
        if let Some(w) = self.tabs.get_mut(tab) {
            w.focus_on(pane);
        }
    }

    pub(super) fn toggle_maximize(&mut self) {
        if let Some(w) = self.tabs.active_mut() {
            w.toggle_maximize();
        }
    }

    pub(super) fn reconnect(&mut self, id: SessionId) -> Task<Message> {
        if let Some(link) = self.sftp_link.filter(|l| l.id == id) {
            return self.sftp_start(id, link.host);
        }
        if self.sessions.iter().any(|s| s.id == id && s.is_away()) {
            return self.try_now(id);
        }
        if let Some(s) = self.session_mut(id) {
            s.restart();
            return self.start(id);
        }
        Task::none()
    }

    pub(super) fn show_side_tab(&mut self, tab: SideTab) {
        self.side_tab = tab;
        self.side_panel = true;
    }

    pub(super) fn toggle_side_panel(&mut self) {
        self.side_panel = !self.side_panel;
    }

    /// A session for `host`, or a local shell for `None`.
    pub(super) fn new_session(&mut self, host: Option<Uuid>) -> Option<SessionId> {
        let (label, look) = match host {
            Some(h) => (self.lookup().host(h)?.label.clone(), self.look_of(h)),
            None => (LOCAL_LABEL.to_owned(), look::for_host(&self.settings, None)),
        };
        let options = look::options(&self.settings, &look);
        let id = self.id();
        let mut session = Session::new(id, host, label, &self.sessions, options);
        session.terminal.set_highlights(look::highlights(&look));
        self.sessions.push(session);
        self.settle_ai();
        Some(id)
    }

    /// Open a new tab for `host` and start connecting.
    pub(super) fn connect(&mut self, host: Uuid) -> Task<Message> {
        self.open_tab(Some(host))
    }

    /// A shell on this computer, in a tab of its own.
    pub(super) fn open_local(&mut self) -> Task<Message> {
        self.open_tab(None)
    }

    /// A new tab for `host` (`None`: this computer), started.
    fn open_tab(&mut self, host: Option<Uuid>) -> Task<Message> {
        let Some(id) = self.new_session(host) else {
            return Task::none();
        };
        let tab = self.id();
        self.tabs.open(tab, id);
        self.screen = Screen::Sessions;
        self.start(id)
    }

    /// A new pane for `host` (`None`: this computer) next to the focused
    /// one, started.
    fn open_split(&mut self, host: Option<Uuid>, axis: pane_grid::Axis) -> Task<Message> {
        if self.tabs.active().is_none() {
            return self.open_tab(host);
        }
        let Some(id) = self.new_session(host) else {
            return Task::none();
        };
        if let Some(w) = self.tabs.active_mut() {
            w.split(axis, id);
        }
        self.screen = Screen::Sessions;
        self.start(id)
    }

    pub(super) fn start(&mut self, id: SessionId) -> Task<Message> {
        let Some(s) = self.sessions.iter().find(|s| s.id == id) else {
            return Task::none();
        };
        let (host, runs_tunnels, away) = (s.host, s.tunnels, s.is_away());
        let (cols, rows) = (s.terminal.columns(), s.terminal.lines());
        let reports = self.reports(host);
        let Some(host_id) = host else {
            return Task::perform(net::open_local(cols, rows, reports), move |r| {
                Message::Session(id, session::Message::Connected(r.map(Transport::Local)))
            });
        };
        self.log_start(id);
        let (tx, rx) = mpsc::unbounded_channel();
        let (steps, step_rx) = mpsc::unbounded_channel();
        let open = net::open(
            self.safe_holding(host_id),
            host_id,
            self.secrets.clone(),
            Arc::new(UiVerifier(tx)),
            steps,
            net::Opens {
                size: (cols, rows),
                tunnels: runs_tunnels,
                reports,
            },
        );
        // A try for a lost connection gives up after a while; a first
        // connection waits as long as its questions do.
        let limit = away.then_some(tero_core::reconnect::TRY_FOR);
        let open = net::within(limit, open);
        Task::batch([
            Task::run(net::receiver_stream(step_rx), move |step| {
                Message::Session(id, session::Message::Step(step))
            }),
            Task::perform(open, move |r| {
                Message::Session(id, session::Message::Connected(r.map(Transport::Ssh)))
            }),
            Task::run(net::receiver_stream(rx), move |ask| Message::Ask(id, ask)),
        ])
    }

    /// Close every session of a tab.
    pub(super) fn close_tab(&mut self, tab: TabId) {
        let ids: Vec<SessionId> = match self.tabs.get(tab) {
            Some(w) => w.sessions().collect(),
            None => return,
        };
        for id in ids {
            self.close_session(id);
        }
    }

    /// Close one session; its pane goes, and the tab with it if it was the last.
    pub(super) fn close_session(&mut self, id: SessionId) {
        self.log_end(id, None);
        self.session_gone_ai(id);
        self.tabs.remove_session(id);
        let Some(pos) = self.sessions.iter().position(|s| s.id == id) else {
            return;
        };
        let s = self.sessions.remove(pos);
        self.to_remember.remove(&id);
        self.from_keychain.remove(&id);
        if let Some(link) = &s.link {
            link.send(ShellInput::Close);
        }
        self.prompts.retain(|p| match p {
            Prompt::HostKey { session, req } if *session == id => {
                req.answer(false);
                false
            }
            Prompt::Secret { session, .. } => *session != id,
            _ => true,
        });
    }

    pub(super) fn on_session(&mut self, id: SessionId, msg: session::Message) -> Task<Message> {
        let mut task = Task::none();
        // Broadcast: what is typed in one pane goes to every live pane of the tab.
        if let session::Message::Input(bytes) = &msg
            && let Some(w) = self.tabs.of_session(id)
            && w.broadcast
        {
            let others: Vec<SessionId> = w.sessions().filter(|s| *s != id).collect();
            for other in others {
                if let Some(s) = self.session_mut(other)
                    && s.is_live()
                {
                    let _ = s.apply(session::Message::Input(bytes.clone()));
                }
                // What is typed there must be seen there.
                self.close_ask(other);
            }
        }
        let away = self.sessions.iter().any(|s| s.id == id && s.is_away());
        if away {
            match &msg {
                session::Message::Connected(Ok(_)) => self.came_back(id),
                session::Message::Connected(Err(e)) => return self.try_failed(id, e),
                _ => {}
            }
        }
        let current = self
            .sessions
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.generation);
        if let session::Message::Shell(n, ShellEvent::Ended(ending)) = &msg
            && Some(*n) == current
            && let Some(t) = self.on_ended(id, ending)
        {
            return t;
        }
        match &msg {
            session::Message::Connected(Ok(_)) => self.log_connected(id),
            session::Message::Connected(Err(
                ConnectError::Failed(e) | ConnectError::Refused(e),
            )) => {
                self.log_end(id, Some(Outcome::Failed(e.clone())));
            }
            session::Message::Connected(Err(ConnectError::Cancelled)) => {
                self.log_end(id, Some(Outcome::Cancelled));
            }
            session::Message::Shell(n, ShellEvent::Ended(_)) if Some(*n) == current => {
                self.log_end(id, None);
                self.session_gone_ai(id);
            }
            // One field has the keyboard: the find bar's.
            session::Message::Find(session::Find::Open) => {
                self.close_ask(id);
            }
            _ => {}
        }
        match &msg {
            session::Message::Connected(Ok(link)) => {
                if let Some(rx) = link.take_events() {
                    // The connection this one makes live, once applied.
                    let n = current.unwrap_or_default() + 1;
                    task = Task::run(net::receiver_stream(rx), move |ev| {
                        Message::Session(id, session::Message::Shell(n, ev))
                    });
                }
                task = Task::batch([task, self.session_up_ai()]);
                if let Some(live) = link.ssh() {
                    self.remember_os(id, live.os);
                    task = Task::batch([task, self.signed_in(id)]);
                }
                for t in link.ssh().map(|l| l.tunnels.as_slice()).unwrap_or_default() {
                    if let Err(e) = &t.result {
                        let (_, _, text, _) = tunnels::describe(&t.spec);
                        self.toast(Tone::Danger, "Tunnel failed", format!("{text}: {e}"));
                    }
                }
            }
            session::Message::Connected(Err(ConnectError::NeedPassword(host))) => {
                task = self.find_secret(id, SecretKind::Password(*host));
            }
            session::Message::Connected(Err(ConnectError::NeedPassphrase(identity))) => {
                task = self.find_secret(id, SecretKind::Passphrase(*identity));
            }
            _ => {}
        }
        if let session::Message::Connected(Err(ConnectError::Refused(_))) = &msg
            && let Some(host) = self
                .sessions
                .iter()
                .find(|s| s.id == id)
                .and_then(|s| s.host)
        {
            task = Task::batch([task, self.sign_in_failed(id, host)]);
        }
        let output = matches!(&msg, session::Message::Shell(n, ShellEvent::Output(_)) if Some(*n) == current);
        let finished_selection = matches!(msg, session::Message::Select(Select::Finish));
        let pressed = matches!(msg, session::Message::Select(Select::Start { .. }));
        let copy_on_select = self.settings.terminal.copy_on_select;
        if let Some(s) = self.session_mut(id) {
            let follow = s.apply(msg).map(move |m| Message::Session(id, m));
            let copied = if output {
                self.noted_output(id)
            } else {
                Task::none()
            };
            let Some(s) = self.session_mut(id) else {
                return Task::batch([task, follow]);
            };
            let copy = match s.terminal.selection_text() {
                Some(text) if finished_selection && copy_on_select => iced::clipboard::write(text),
                _ => Task::none(),
            };
            let asking = if pressed {
                self.keep_asking(id)
            } else {
                Task::none()
            };
            return Task::batch([task, follow, copy, copied, self.after_shell(id), asking]);
        }
        task
    }
}

impl App {
    /// Attempt `id` signed in: save the secrets typed with "Remember".
    pub(super) fn signed_in(&mut self, id: SessionId) -> Task<Message> {
        self.from_keychain.remove(&id);
        match self.to_remember.remove(&id) {
            Some(list) => keychain_task(move || {
                for (kind, secret) in &list {
                    os_keychain::store(*kind, secret)?;
                }
                Ok(())
            }),
            None => Task::none(),
        }
    }

    /// Attempt `id` failed: a rejected password is asked again next time,
    /// and a saved copy of it is forgotten.
    pub(super) fn sign_in_failed(&mut self, id: SessionId, host: Uuid) -> Task<Message> {
        self.to_remember.remove(&id);
        self.from_keychain.remove(&id);
        if self.secrets.passwords.remove(&host).is_some() {
            keychain_task(move || os_keychain::forget(SecretKind::Password(host)))
        } else {
            Task::none()
        }
    }
}

/// The bytes a snippet types: the command, then Return when it should run.
fn snippet_input(command: &str, run: bool) -> Vec<u8> {
    let mut bytes = command.as_bytes().to_vec();
    if run {
        bytes.push(b'\r');
    }
    bytes
}

#[cfg(test)]
mod snippet_tests {
    use super::snippet_input;

    #[test]
    fn run_presses_return_paste_does_not() {
        assert_eq!(snippet_input("df -h", true), b"df -h\r");
        assert_eq!(snippet_input("df -h", false), b"df -h");
    }
}

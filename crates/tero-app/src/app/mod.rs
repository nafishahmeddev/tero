//! Application state, routing and side effects.
//!
//! * `mod.rs`: the [`App`] state, [`Message`], boot and shared helpers.
//! * `update`: routes each message to its handler.
//! * `tabs`: sessions, tabs and panes (connect, split, drag, menus).
//! * `prompts`: host keys, secrets and delete confirmations.
//! * `ai`: the model, requests to it and what is done with answers.
//! * `library`: hosts, keys, snippets, tunnels and settings.
//! * `safes`: the safes: opening, switching, forms, moving hosts.
//! * `log_book`: the connection log and the Logs page.
//! * `workspaces`: saved tab layouts.
//! * `shortcuts`: app-wide keys.
//! * `view`: the window.
mod ai;
mod copying;
mod library;
mod links;
mod log_book;
mod onboarding;
mod prompts;
mod reconnect;
mod safes;
mod updates;
mod watching;
pub use safes::{SafeForm, SafeMessage, SafeState};
#[cfg(test)]
mod input_tests;
mod sftp;
mod shortcuts;
mod tabs;
mod update;
mod view;
mod workspaces;
pub use ai::{
    KeyState as AiKey, Message as AiMessage, OnAnswer, OnQuestion, Target as AiTarget,
    Test as AiTest, target as ai_target,
};
pub use copying::CopyAnswer;
pub use links::{icon as link_icon, opening, words as link_words};
pub use reconnect::AwayMessage;
pub use updates::{Check, RUNNING, UpdateMessage};
pub use workspaces::{Rename, WorkspaceMessage};

use crate::look::{self, LookEdit};
use crate::net;
use crate::screen::sessions::SideTab;
use crate::screen::{editor, hosts, keychain, known_hosts, logs, settings, snippets, tunnels};
use crate::session::{self, Session, SessionId, Status};
use crate::shot;
use crate::workspace::{Dragged, DropAt, TabId, Tabs};
use iced::widget::pane_grid;
use iced::{Point, Subscription, Task, keyboard, time};
use prompts::Prompt;
pub use shortcuts::Shortcut;
use shortcuts::shortcut;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::time::{Duration, Instant};
pub use tabs::{Drag, LOCAL_LABEL, MenuFor, SplitPicker, SplitTo};
use tero_core::appearance::TerminalLook;
use tero_core::history::History;
use tero_core::keychain::SecretKind;
use tero_core::settings::{Appearance, Settings};
use tero_core::{Safe, Secrets};
use tero_ui::drag;
use tero_ui::{Theme, Tone};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Hosts,
    Sessions,
    Keychain,
    Tunnels,
    Snippets,
    KnownHosts,
    /// The connection log.
    Logs,
    /// The SFTP tab beside the safe.
    Sftp,
}

#[derive(Debug, Clone)]
pub enum Message {
    /// A step of first run.
    Onboarding(crate::screen::onboarding::Message),
    /// The first safe came back from being sealed.
    FirstSafe(safes::Handoff<safes::Opened>),
    Navigate(Screen),
    Hosts(hosts::Message),
    Editor(editor::Message),
    EditHost(Uuid),
    /// Copy a host under a new name, and open the copy's details.
    DuplicateHost(Uuid),
    /// Ask before removing a host.
    RemoveHost(Uuid),
    /// Close the side pane (Esc, or a click beside a floating pane).
    CloseSidePane,
    /// Add the hosts in ~/.ssh/config.
    ImportSshConfig,
    Keychain(keychain::Message),
    Snippets(snippets::Message),
    Tunnels(tunnels::Message),
    Settings(settings::Message),
    KnownHosts(known_hosts::Message),
    Logs(logs::Message),
    /// The tab strip scrolled.
    TabStrip(tero_ui::components::StripView),
    /// Take one session off the connection log.
    RemoveLogEntry(Uuid),
    /// Put text on the clipboard (`.1` names it in the toast).
    Copy(String, &'static str),
    Session(SessionId, session::Message),
    SelectTab(TabId),
    CloseTab(TabId),
    ClosePane(SessionId),
    FocusPane(TabId, pane_grid::Pane),
    ResizePane(TabId, pane_grid::ResizeEvent),
    /// A tab or pane header is being dragged.
    Drag(drag::Event<Dragged>),
    Drop(Dragged, DropAt),
    OpenMenu(MenuFor, Point),
    CloseMenu,
    /// A menu row was chosen: close the menu, then do it.
    FromMenu(Box<Message>),
    /// Open another session to the same host, in a pane to the right.
    Duplicate(SessionId),
    /// Open another session to the same host in a new tab.
    DuplicateTab(SessionId),
    MoveToNewTab(SessionId),
    EqualizePanes,
    CloseOtherTabs(TabId),
    /// Open the host picker to split the focused pane.
    Split(pane_grid::Axis),
    /// Picked a host for the new pane (`None`: same host as the focused pane).
    SplitWith(SplitTo),
    SplitSearch(String),
    SplitCancel,
    ToggleBroadcast,
    ToggleMaximize,
    /// Focus mode: show this pane large instead.
    FocusOnPane(TabId, pane_grid::Pane),
    Workspace(WorkspaceMessage),
    Reconnect(SessionId),
    /// Tries for a lost connection.
    Away(reconnect::AwayMessage),
    /// Tero became the app in front (`true`) or stopped being it.
    WindowFocus(bool),
    /// Look whether a quiet running command is asking something.
    Quiet,
    /// Something happened to a link in a terminal.
    Link(SessionId, tero_term::LinkEvent),
    /// Open, or copy, the link the terminal's menu opened over.
    OpenMenuLink(SessionId),
    CopyMenuLink(SessionId),
    /// Checking for a newer Tero.
    Update(UpdateMessage),
    /// Your answer to a program's request to copy.
    CopyAnswer(SessionId, copying::CopyAnswer),
    /// A notification about this session was clicked.
    NotificationClicked(SessionId),
    /// Whether the system lets Tero show notifications.
    NotifyPermission(crate::platform::notify::Permission),
    Sftp(crate::screen::files::Message),
    SftpConnected(
        SessionId,
        Result<crate::net::Link, crate::net::ConnectError>,
    ),
    /// Browse a session's server in the SFTP tab.
    OpenSftp(SessionId),
    RunSnippet(Uuid),
    /// Type a snippet into the focused terminal without running it.
    PasteSnippet(Uuid),
    ToggleSidePanel,
    /// Show a page of the session side panel.
    SideTab(SideTab),
    /// Filter the side panel's snippets.
    SnippetQuery(String),
    /// Connecting asks something of the user.
    Ask(SessionId, net::Ask),
    /// An answer typed into a sign-in question's field (prompt index).
    ChallengeInput(usize, String),
    ChallengeSubmit,
    HostKeyAnswer(bool),
    SecretInput(String),
    SecretRemember(bool),
    /// A saved secret was looked up in the system keychain.
    SavedSecret(SessionId, SecretKind, Option<String>),
    /// A keychain write or delete finished.
    KeychainDone(Result<(), String>),
    SecretSubmit,
    PromptCancel,
    ConfirmDelete(bool),
    /// The + on the chrome: pick a host for a new session tab.
    NewTab,
    /// The operating system switched between light and dark.
    SystemTheme(iced::theme::Mode),
    /// The window opened: put its system buttons in the chrome band.
    PlaceWindowButtons,
    /// Move the window (a press on the title band).
    DragWindow,
    /// Zoom the window (a double click on the title band).
    ZoomWindow,
    /// Monospace fonts installed on this computer, listed in the background.
    FontsLoaded(Vec<String>),
    /// A change to one host's terminal look (session side panel).
    HostLook(Uuid, LookEdit),
    DismissToast(u64),
    Tick,
    Shortcut(Shortcut),
    /// Do what a shortcut does, from a menu.
    Action(crate::keymap::Action),
    /// Ask, Explain and Suggest a fix.
    Ai(AiMessage),
    Shot(shot::Event),
    /// The safes: switching, making, unlocking, moving hosts.
    Safe(SafeMessage),
}

struct Toast {
    id: u64,
    tone: Tone,
    title: String,
    body: String,
    born: Instant,
    /// One thing to do about it. A toast with one stays until closed.
    action: Option<(String, Message)>,
}

/// How often a due update check is looked for.
const UPDATE_LOOK: Duration = Duration::from_secs(60 * 60);

pub struct App {
    /// What the safe in use holds (empty while none is open).
    safe: Safe,
    /// The safe in use's file: its key and lock. `None` while none is open.
    file: Option<tero_core::safe::shelf::SafeFile>,
    safe_state: SafeState,
    /// Hosts of open sessions from a safe left since (see
    /// [`tero_core::safe::Lookup`]).
    away: Safe,
    /// A safe being made, renamed, given a password or opened from a file.
    safe_form: Option<SafeForm>,
    /// The rename pane of a saved workspace.
    rename: Option<Rename>,
    /// Tero's folder.
    home: tero_core::home::Home,
    keys: std::sync::Arc<dyn tero_core::safe::keys::KeyStore>,
    settings: Settings,
    settings_path: PathBuf,
    ai: ai::Ai,
    /// The connection log (the Logs page).
    history: History,
    history_path: PathBuf,
    secrets: Secrets,
    theme: Theme,
    screen: Screen,
    hosts: hosts::State,
    editor: Option<editor::Form>,
    keychain: keychain::State,
    snippets: snippets::State,
    tunnels: tunnels::State,
    /// The Settings dialog: open or not, and its section.
    preferences: settings::State,
    known_hosts: known_hosts::State,
    logs: logs::State,
    /// Where the scrolling tab strip is, to keep the tab in front in view.
    tab_strip: tero_ui::components::StripView,
    /// The zone the log's days and times are shown in.
    time_zone: tero_ui::format::TimeZone,
    sessions: Vec<Session>,
    tabs: Tabs,
    /// The SFTP tab's browser, made the first time the tab opens.
    sftp: Option<crate::screen::files::Browser>,
    sftp_link: Option<sftp::SftpLink>,
    drag: Option<Drag>,
    menu: Option<(MenuFor, Point)>,
    split_picker: Option<SplitPicker>,
    /// The session side panel. Closed until asked for (⌘. or a tab
    /// strip button): a new session gets the whole width.
    side_panel: bool,
    side_tab: SideTab,
    snippet_query: String,
    /// Monospace families installed on this computer (font pickers).
    installed_fonts: Vec<String>,
    prompts: VecDeque<Prompt>,
    /// Secrets typed with "Remember" ticked, saved once the session connects.
    to_remember: HashMap<SessionId, Vec<(SecretKind, String)>>,
    /// Secrets already filled from the keychain per session, so a stale one
    /// leads to a prompt instead of a loop.
    from_keychain: HashMap<SessionId, HashSet<SecretKind>>,
    toasts: Vec<Toast>,
    /// Where checking for a newer Tero stands.
    update: Check,
    /// Where it stood before the check now out, for a quiet one that fails.
    update_before: Option<Check>,
    next_id: u64,
    /// The wall clock at the last tick of the sleep watch.
    last_tick: Option<std::time::SystemTime>,
    /// Tero is the app in front.
    window_focused: bool,
    shooter: Option<shot::Shooter>,
    /// The screenshot script waits for the first safe to open.
    shot_started: bool,
    /// First run, while it lasts: no safe yet.
    onboarding: Option<crate::screen::onboarding::Flow>,
    /// The operating system's own setting, for [`Appearance::System`].
    system_dark: bool,
}

impl App {
    pub fn boot() -> (Self, Task<Message>) {
        match tero_core::home::Home::current() {
            Ok(h) => Self::boot_in(h, None),
            // No config folder: a profile in the working folder.
            Err(e) => Self::boot_in(
                tero_core::home::Home::profile(PathBuf::from("tero-home")),
                Some(format!("{e:#}")),
            ),
        }
    }

    /// Start on the files in `home` (`home_error`: why it is not the
    /// usual folder). Tests start here, on a folder of their own.
    pub(crate) fn boot_in(
        home: tero_core::home::Home,
        home_error: Option<String>,
    ) -> (Self, Task<Message>) {
        let keys: std::sync::Arc<dyn tero_core::safe::keys::KeyStore> =
            tero_core::safe::keys::for_home(&home);
        let safe = Safe::default();
        let settings_path = home.settings();
        let (settings, settings_error) = match Settings::load(&settings_path) {
            Ok(s) => (s, None),
            Err(e) => (Settings::default(), Some(format!("{e:#}"))),
        };
        let history_path = home.history();
        let mut history = History::load(&history_path).unwrap_or_default();
        history.close_dangling();
        let mut keychain = keychain::State::default();
        keychain.refresh(&safe);
        let mut app = Self {
            hosts: hosts::State {
                selected: safe.hosts.first().map(|h| h.id),
                ..Default::default()
            },
            safe,
            file: None,
            safe_state: SafeState::Opening,
            away: Safe::default(),
            safe_form: None,
            rename: None,
            home,
            keys,
            theme: theme_for(settings.appearance, true),
            system_dark: true,
            settings,
            settings_path,
            ai: ai::Ai::default(),
            history,
            history_path,
            secrets: Secrets::default(),
            screen: Screen::Hosts,
            editor: None,
            keychain,
            snippets: Default::default(),
            tunnels: Default::default(),
            preferences: Default::default(),
            known_hosts: Default::default(),
            logs: Default::default(),
            tab_strip: Default::default(),
            time_zone: tero_ui::format::TimeZone::system(),
            sessions: Vec::new(),
            tabs: Tabs::default(),
            sftp: None,
            sftp_link: None,
            drag: None,
            menu: None,
            split_picker: None,
            side_panel: false,
            side_tab: SideTab::default(),
            snippet_query: String::new(),
            installed_fonts: Vec::new(),
            prompts: VecDeque::new(),
            to_remember: HashMap::new(),
            from_keychain: HashMap::new(),
            toasts: Vec::new(),
            update: Check::Never,
            update_before: None,
            next_id: 1,
            last_tick: None,
            window_focused: true,
            shooter: shot::Shooter::from_args(),
            shot_started: false,
            onboarding: None,
        };
        app.update = Check::from_kept(&app.settings.updates);
        if let Some(e) = home_error {
            app.toast(Tone::Warning, "Using a folder here for Tero's files", e);
        }
        let open = app.open_safe(None);
        if let Some(e) = settings_error {
            app.toast(Tone::Warning, "Using default settings", e);
        }
        let fonts = Task::perform(
            async {
                tokio::task::spawn_blocking(tero_ui::fonts::installed_mono)
                    .await
                    .unwrap_or_default()
            },
            Message::FontsLoaded,
        );
        let system = iced::system::theme().map(Message::SystemTheme);
        let buttons = Task::done(Message::PlaceWindowButtons);
        (
            app,
            Task::batch([open, fonts, system, buttons, updates::after_start()]),
        )
    }

    pub fn title(&self) -> String {
        match (self.screen, self.active_session()) {
            (Screen::Sessions, Some(s)) => {
                format!("{} · Tero", s.title.as_deref().unwrap_or(&s.label))
            }
            _ => "Tero".into(),
        }
    }

    pub fn theme(&self) -> Theme {
        self.theme.clone()
    }

    fn id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    /// Put `text` on the clipboard and say so.
    fn copy(&mut self, text: String, what: &'static str) -> Task<Message> {
        self.toast(Tone::Neutral, "Copied", what);
        iced::clipboard::write(text)
    }

    fn toast(&mut self, tone: Tone, title: impl Into<String>, body: impl Into<String>) {
        self.push_toast(tone, title.into(), body.into(), None);
    }

    /// A toast with one thing to do about it; it stays until closed.
    fn toast_with(
        &mut self,
        tone: Tone,
        title: impl Into<String>,
        body: impl Into<String>,
        (label, m): (&str, Message),
    ) {
        self.push_toast(tone, title.into(), body.into(), Some((label.to_owned(), m)));
    }

    fn push_toast(
        &mut self,
        tone: Tone,
        title: String,
        body: String,
        action: Option<(String, Message)>,
    ) {
        let id = self.id();
        self.toasts.push(Toast {
            id,
            tone,
            title,
            body,
            born: Instant::now(),
            action,
        });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    /// Adopt new preferences: restyle, update open terminals, persist.
    fn apply_settings(&mut self, next: Settings) {
        self.theme = theme_for(next.appearance, self.system_dark);
        // The list of safes is kept by the app, not the settings screen.
        let shelf = std::mem::take(&mut self.settings.shelf);
        self.settings = Settings { shelf, ..next };
        self.restyle_terminals();
        self.save_settings();
    }

    fn save_settings(&mut self) {
        if let Err(e) = self.settings.save(&self.settings_path) {
            self.toast(Tone::Danger, "Couldn't save settings", format!("{e:#}"));
        }
    }

    /// The safe that holds `host` (the one in use, or the hosts kept for
    /// sessions from one left), for connecting to it.
    fn safe_holding(&self, host: Uuid) -> Safe {
        if self.safe.host(host).is_some() {
            self.safe.clone()
        } else {
            self.away.clone()
        }
    }

    /// Where sessions look their hosts up.
    fn lookup(&self) -> tero_core::safe::Lookup<'_> {
        tero_core::safe::Lookup {
            open: &self.safe,
            away: &self.away,
        }
    }

    /// The terminal look of sessions to `host`.
    fn look_of(&self, host: Uuid) -> TerminalLook {
        look::for_host(&self.settings, self.lookup().host(host))
    }

    /// Give every open terminal the emulator options of its host's look
    /// (cursor, scrollback), and what its host allows AI. Colours and
    /// fonts are read at draw time.
    fn restyle_terminals(&mut self) {
        let lookup = tero_core::safe::Lookup {
            open: &self.safe,
            away: &self.away,
        };
        for s in &mut self.sessions {
            let l = look::for_host(&self.settings, s.host.and_then(|h| lookup.host(h)));
            s.terminal.set_options(look::options(&self.settings, &l));
            s.terminal.set_highlights(look::highlights(&l));
        }
        self.settle_ai();
    }

    /// The focused session of the visible tab.
    fn focused(&self) -> Option<SessionId> {
        self.tabs.focused()
    }

    pub(crate) fn active_session(&self) -> Option<&Session> {
        self.focused()
            .and_then(|id| self.sessions.iter().find(|s| s.id == id))
    }

    fn session_mut(&mut self, id: SessionId) -> Option<&mut Session> {
        self.sessions.iter_mut().find(|s| s.id == id)
    }

    /// What the hosts page shows about each host's use.
    fn activity(&self) -> hosts::Activity {
        let mut open = HashMap::new();
        for s in &self.sessions {
            if let Some(h) = s.host {
                *open.entry(h).or_insert(0) += 1;
            }
        }
        let mut last_used: HashMap<uuid::Uuid, u64> = HashMap::new();
        for e in &self.history.entries {
            let t = last_used.entry(e.host).or_insert(e.started);
            *t = (*t).max(e.started);
        }
        hosts::Activity {
            status: self.statuses(),
            open,
            last_used,
            now: tero_core::history::now(),
        }
    }

    fn statuses(&self) -> hosts::Statuses {
        let mut map = HashMap::new();
        for s in &self.sessions {
            let Some(host) = s.host else { continue };
            let better = match (map.get(&host), &s.status) {
                (None, _) => true,
                (Some(Status::Connected), _) => false,
                (_, Status::Connected) => true,
                _ => false,
            };
            if better {
                map.insert(host, s.status.clone());
            }
        }
        map
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![
            keyboard::listen().filter_map(shortcut),
            // Esc that a field took (it lets go of the keyboard): the
            // window still closes what is in front, in one press.
            iced::event::listen_with(shortcuts::escape_taken),
            iced::system::theme_changes().map(Message::SystemTheme),
            iced::event::listen_with(watching::window_focus),
            Subscription::run(watching::notification_clicks),
        ];
        if self.sessions.iter().any(|s| s.terminal.running().is_some()) {
            subs.push(time::every(watching::LOOK).map(|_| Message::Quiet));
        }
        // A clock only while something on screen counts: toasts fading, or
        // the time connected on the side panel's Host page.
        let live_clock = self.screen == Screen::Sessions
            && self.side_panel
            && self.side_tab == SideTab::Host
            && self.active_session().is_some_and(Session::is_live);
        // A toast with an action waits to be closed: it needs no clock.
        let fading = self.toasts.iter().any(|t| t.action.is_none());
        if fading || live_clock {
            subs.push(time::every(Duration::from_millis(500)).map(|_| Message::Tick));
        }
        // A quiet check is looked for every hour: due once a day.
        subs.push(time::every(UPDATE_LOOK).map(|_| Message::Update(UpdateMessage::Due)));
        if let Some(every) = self.away_clock() {
            subs.push(time::every(every).map(|_| Message::Away(reconnect::AwayMessage::Tick)));
        }
        if self.ai_moves() {
            subs.push(
                time::every(Duration::from_secs_f32(1.0 / tero_ui::tokens::ai::FPS))
                    .map(|_| Message::Ai(AiMessage::Frame)),
            );
        }
        if self.awaits_model() {
            subs.push(time::every(ai::RECHECK).map(|_| Message::Ai(AiMessage::Check)));
        }
        // First run's safe step: any key may have turned Caps Lock on or
        // off, typed into a field or not.
        if self
            .onboarding
            .as_ref()
            .is_some_and(|f| f.step == crate::screen::onboarding::Step::Safe)
        {
            subs.push(iced::event::listen_with(|event, _, _| match event {
                iced::Event::Keyboard(_) => Some(Message::Onboarding(
                    crate::screen::onboarding::Message::Keys,
                )),
                _ => None,
            }));
        }
        // A change to the safe's file made elsewhere (a sync).
        if self.file.is_some() {
            subs.push(time::every(safes::POLL).map(|_| Message::Safe(SafeMessage::Poll)));
        }
        Subscription::batch(subs)
    }

    // Accessors used by the screenshot script.
    pub(crate) fn first_host(&self) -> Option<Uuid> {
        self.safe.hosts.first().map(|h| h.id)
    }
    /// The first `n` hosts as the hosts page orders them.
    pub(crate) fn shown_hosts(&self, n: usize) -> Vec<Uuid> {
        crate::screen::hosts::shown(&self.hosts, &self.safe)
            .into_iter()
            .take(n)
            .map(|h| h.id)
            .collect()
    }
    pub(crate) fn first_workspace(&self) -> Option<Uuid> {
        self.safe.workspaces.first().map(|w| w.id)
    }
    pub(crate) fn first_log_entry(&self) -> Option<Uuid> {
        self.history.entries.first().map(|e| e.id)
    }
    pub(crate) fn picked_hosts(&self) -> Vec<Uuid> {
        self.hosts.chosen()
    }
    pub(crate) fn first_safe(&self) -> Option<Uuid> {
        self.settings.shelf.safes.first().map(|s| s.id)
    }
    pub(crate) fn first_snippet(&self) -> Option<Uuid> {
        self.safe.snippets.first().map(|s| s.id)
    }
    pub(crate) fn host_by_label(&self, label: &str) -> Option<Uuid> {
        self.safe
            .hosts
            .iter()
            .find(|h| h.label == label)
            .map(|h| h.id)
    }
    pub(crate) fn shooter_mut(&mut self) -> Option<&mut shot::Shooter> {
        self.shooter.as_mut()
    }
    /// The first pane of the active tab (to return focus after a split).
    pub(crate) fn first_tab_left_pane(&self) -> Option<(TabId, pane_grid::Pane)> {
        let w = self.tabs.active()?;
        let first = w.panes.iter().map(|(p, _)| *p).min()?;
        Some((w.id, first))
    }

    pub(crate) fn active_id(&self) -> Option<SessionId> {
        self.focused()
    }
    /// Every tab, in strip order.
    pub(crate) fn tab_ids(&self) -> Vec<TabId> {
        self.tabs.iter().map(|w| w.id).collect()
    }
}

fn theme_for(a: Appearance, system_dark: bool) -> Theme {
    Theme::new(a.is_dark(system_dark))
}

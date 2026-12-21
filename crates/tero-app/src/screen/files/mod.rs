//! The SFTP tab: this computer and a server side by side, with transfers.
//!
//! The browser starts with only the local side. The app connects the remote
//! side to a host the user picks (or to a session's live connection) and
//! hands the connection over with [`Browser::attach`]; the browser then
//! opens its own SFTP channel on it.
use iced::{Task, task};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use tero_core::Connection;
use tero_core::sftp::{self, Entry, Kind, Sftp};
use tero_ui::components::Direction;

mod ops;
mod view;

use ops::{Op, run_transfer, valid_name};

/// The typed-path field, focused when it opens.
pub const PATH_FIELD: &str = "sftp-path";

/// Two presses on the same row within this window open it.
const DOUBLE_CLICK_MS: u128 = 400;
/// Progress updates are coalesced to at most one per this many ms.
const PROGRESS_MS: u128 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Local,
    Remote,
}

impl Side {
    pub fn other(self) -> Self {
        match self {
            Side::Local => Side::Remote,
            Side::Remote => Side::Local,
        }
    }
}

/// A directory on one side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Location {
    Local(PathBuf),
    Remote(String),
}

impl Location {
    fn side(&self) -> Side {
        match self {
            Location::Local(_) => Side::Local,
            Location::Remote(_) => Side::Remote,
        }
    }

    fn join(&self, name: &str) -> Location {
        match self {
            Location::Local(p) => Location::Local(p.join(name)),
            Location::Remote(p) => Location::Remote(sftp::join(p, name)),
        }
    }

    fn parent(&self) -> Option<Location> {
        match self {
            Location::Local(p) => p.parent().map(|p| Location::Local(p.into())),
            Location::Remote(p) => sftp::parent(p).map(Location::Remote),
        }
    }

    fn display(&self) -> String {
        match self {
            Location::Local(p) => p.display().to_string(),
            Location::Remote(p) => p.clone(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Ask {
    NewFolder,
    Rename,
    Delete,
}

#[derive(Debug, Clone)]
pub enum TransferEvent {
    Sized(u64),
    Progress(u64),
    Finished(Result<(), String>),
}

#[derive(Debug, Clone)]
pub enum Message {
    Opened(Result<(Sftp, String), String>),
    Listed(Location, Result<Vec<Entry>, String>),
    Press(Side, String),
    Navigate(Location),
    Up(Side),
    Home(Side),
    Refresh(Side),
    ToggleHidden,
    Send(Side),
    Transfer(u64, TransferEvent),
    Dismiss(u64),
    ClearFinished,
    Ask(Side, Ask),
    DialogInput(String),
    DialogSubmit,
    DialogCancel,
    Changed(Side, Result<(), String>),
    /// Filter the host picker of the remote side.
    HostQuery(String),
    /// Connect the remote side to this host (the app does the connecting).
    PickHost(uuid::Uuid),
    /// Close the remote side's connection and pick again.
    Disconnect,
    /// Type a folder's path instead of clicking to it.
    EditPath(Side),
    PathInput(String),
    PathSubmit,
    PathCancel,
    /// A row is dragged (to the other side).
    Drag(tero_ui::drag::Event<(Side, String)>),
    /// A row from `Side` was dropped on the other side: copy it there.
    Dropped((Side, String)),
    /// Right-click on a row: select it; the app opens its menu.
    Menu(Side, String, iced::Point),
    /// Open the selected folder (its menu's Open).
    OpenSelected(Side),
}

/// A folder path typed on one side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedPath {
    pub side: Side,
    pub text: String,
}

/// Where a typed path leads: `~` and `~/…` start at the side's home; a
/// path not starting at the root is taken from the folder shown.
pub fn resolve(
    text: &str,
    side: Side,
    home: Option<&Location>,
    here: Option<&Location>,
) -> Option<Location> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let from_home = text == "~" || text.starts_with("~/");
    let rest = text
        .strip_prefix('~')
        .unwrap_or(text)
        .trim_start_matches('/');
    let base = if from_home {
        home
    } else if text.starts_with('/') {
        None
    } else {
        here
    };
    Some(match (side, base) {
        (_, Some(b)) if rest.is_empty() => b.clone(),
        (_, Some(b)) => rest
            .split('/')
            .filter(|p| !p.is_empty())
            .fold(b.clone(), |at, part| match part {
                "." => at,
                ".." => at.parent().unwrap_or(at),
                p => at.join(p),
            }),
        (Side::Local, None) => Location::Local(PathBuf::from(text)),
        (Side::Remote, None) => Location::Remote(text.to_owned()),
    })
}

#[derive(Default)]
struct Pane {
    location: Option<Location>,
    home: Option<Location>,
    entries: Vec<Entry>,
    selected: Option<String>,
    loading: bool,
    error: Option<String>,
    last_press: Option<(String, Instant)>,
}

impl Pane {
    fn selected_entry(&self) -> Option<&Entry> {
        let name = self.selected.as_deref()?;
        self.entries.iter().find(|e| e.name == name)
    }
}

enum Remote {
    /// No server yet: the remote side shows the host picker.
    Picking,
    /// The app is connecting to this host.
    Connecting(String),
    Opening,
    Ready(Sftp),
    Failed(String),
}

enum Dialog {
    NewFolder {
        side: Side,
        name: String,
    },
    Rename {
        side: Side,
        from: String,
        name: String,
    },
    Delete {
        side: Side,
        entry: Entry,
    },
}

enum Progress {
    Running,
    Done,
    Failed(String),
}

struct Job {
    id: u64,
    direction: Direction,
    name: String,
    dest: Location,
    total: Option<u64>,
    done: u64,
    started: Instant,
    progress: Progress,
    handle: task::Handle,
}

pub struct Browser {
    host: String,
    host_query: String,
    remote: Remote,
    local: Pane,
    server: Pane,
    show_hidden: bool,
    jobs: Vec<Job>,
    dialog: Option<Dialog>,
    next_job: u64,
    /// A folder path being typed.
    typing: Option<TypedPath>,
    /// A row being dragged, and from which side.
    dragging: Option<(Side, String)>,
    /// A server path to show once its folder is listed (a link opened
    /// from a terminal): a folder is opened, a file selected.
    reveal: Option<String>,
}

/// Where a path a link asked for lands, once a folder is listed.
#[derive(Debug, PartialEq, Eq)]
enum Landing {
    /// It is a folder: open it.
    Open(String),
    /// It is in this folder: select it, if it is there.
    Select(Option<String>),
}

/// Where `path` lands when the folder `here`, holding `entries`, is
/// listed; `None` while `here` is not the folder it is in.
fn landing(path: &str, here: &str, entries: &[Entry]) -> Option<Landing> {
    let (parent, name) = split_path(path)?;
    if parent != here {
        return None;
    }
    let found = entries.iter().find(|e| e.name == name);
    Some(match found {
        Some(e) if e.is_dir() => Landing::Open(format!("{}/{name}", here.trim_end_matches('/'))),
        found => Landing::Select(found.map(|e| e.name.clone())),
    })
}

/// The folder `path` is in, and its name there; `None` for `/`.
pub fn split_path(path: &str) -> Option<(String, String)> {
    let path = path.trim_end_matches('/');
    let (parent, name) = path.rsplit_once('/')?;
    (!name.is_empty()).then(|| {
        let parent = if parent.is_empty() { "/" } else { parent };
        (parent.to_owned(), name.to_owned())
    })
}

impl Browser {
    /// A path is being typed (Esc puts the crumbs back).
    pub fn is_typing(&self) -> bool {
        self.typing.is_some()
    }

    /// Whether the remote side can take and give files now.
    pub fn is_ready(&self) -> bool {
        self.sftp().is_some()
    }

    /// The selected row of `side`, if it is a folder.
    pub fn selected_is_folder(&self, side: Side) -> bool {
        self.pane(side)
            .selected_entry()
            .is_some_and(|e| e.kind == Kind::Dir)
    }

    /// A browser with the local home folder listed and no server yet.
    pub fn new() -> (Self, Task<Message>) {
        let home = std::env::home_dir()
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_else(|| PathBuf::from("/"));
        let home = Location::Local(home);
        let mut browser = Self {
            host: String::new(),
            host_query: String::new(),
            remote: Remote::Picking,
            local: Pane {
                home: Some(home.clone()),
                ..Default::default()
            },
            server: Pane::default(),
            show_hidden: false,
            jobs: Vec::new(),
            dialog: None,
            next_job: 0,
            typing: None,
            dragging: None,
            reveal: None,
        };
        let list = browser.navigate(home);
        (browser, list)
    }

    /// The app started connecting the remote side to `host`.
    pub fn connecting(&mut self, host: String) {
        self.server = Pane::default();
        self.remote = Remote::Connecting(host);
    }

    /// The connection could not be made.
    pub fn connect_failed(&mut self, error: String) {
        self.remote = Remote::Failed(error);
    }

    /// Open SFTP over `conn` for the remote side.
    pub fn attach(&mut self, conn: Arc<Connection>) -> Task<Message> {
        self.host = conn.host.label.clone();
        self.server = Pane::default();
        self.remote = Remote::Opening;
        Task::perform(
            async move {
                let s = conn.sftp().await?;
                let home = s.home().await?;
                anyhow::Ok((s, home))
            },
            |r| Message::Opened(r.map_err(|e| format!("{e:#}"))),
        )
    }

    /// Back to the host picker. Running transfers keep their own channel
    /// handle and finish.
    pub fn disconnect(&mut self) {
        self.host.clear();
        self.server = Pane::default();
        self.remote = Remote::Picking;
    }

    /// Whether the remote side is connected or on its way.
    pub fn is_connected(&self) -> bool {
        !matches!(self.remote, Remote::Picking | Remote::Failed(_))
    }

    fn pane(&self, side: Side) -> &Pane {
        match side {
            Side::Local => &self.local,
            Side::Remote => &self.server,
        }
    }

    fn pane_mut(&mut self, side: Side) -> &mut Pane {
        match side {
            Side::Local => &mut self.local,
            Side::Remote => &mut self.server,
        }
    }

    fn sftp(&self) -> Option<Sftp> {
        match &self.remote {
            Remote::Ready(s) => Some(s.clone()),
            _ => None,
        }
    }

    pub fn running(&self) -> usize {
        self.jobs
            .iter()
            .filter(|j| matches!(j.progress, Progress::Running))
            .count()
    }

    /// Show the server's `path`: its folder listed with it selected, or
    /// opened if it is a folder. Waits for the connection if it is still
    /// opening.
    pub fn reveal(&mut self, path: String) -> Task<Message> {
        let Some((parent, _)) = split_path(&path) else {
            self.reveal = None;
            return self.navigate(Location::Remote("/".into()));
        };
        self.reveal = Some(path);
        if self.sftp().is_some() {
            return self.navigate(Location::Remote(parent));
        }
        Task::none()
    }

    fn navigate(&mut self, to: Location) -> Task<Message> {
        let side = to.side();
        let pane = self.pane_mut(side);
        if pane.location.as_ref() != Some(&to) {
            pane.selected = None;
        }
        pane.location = Some(to.clone());
        pane.loading = true;
        self.list(to)
    }

    fn list(&self, at: Location) -> Task<Message> {
        match &at {
            Location::Local(p) => {
                let p = p.clone();
                Task::perform(async move { sftp::list_local(&p).await }, move |r| {
                    Message::Listed(at.clone(), r.map_err(|e| format!("{e:#}")))
                })
            }
            Location::Remote(p) => {
                let Some(s) = self.sftp() else {
                    return Task::none();
                };
                let p = p.clone();
                Task::perform(async move { s.list(&p).await }, move |r| {
                    Message::Listed(at.clone(), r.map_err(|e| format!("{e:#}")))
                })
            }
        }
    }

    fn refresh(&mut self, side: Side) -> Task<Message> {
        match self.pane(side).location.clone() {
            Some(at) => self.navigate(at),
            None => Task::none(),
        }
    }

    pub fn update(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::Opened(Ok((s, home))) => {
                self.remote = Remote::Ready(s);
                let home = Location::Remote(home);
                self.server.home = Some(home.clone());
                let first = match self.reveal.as_deref().and_then(split_path) {
                    Some((parent, _)) => Location::Remote(parent),
                    None => home,
                };
                return self.navigate(first);
            }
            Message::Opened(Err(e)) => self.remote = Remote::Failed(e),
            Message::Listed(at, result) => {
                let pane = self.pane_mut(at.side());
                // Ignore answers for a folder the user already left.
                if pane.location.as_ref() == Some(&at) {
                    pane.loading = false;
                    match result {
                        Ok(entries) => {
                            if let Some(sel) = &pane.selected
                                && !entries.iter().any(|e| &e.name == sel)
                            {
                                pane.selected = None;
                            }
                            pane.entries = entries;
                            pane.error = None;
                            // A path a link asked for: its folder is here.
                            let landing = match (&self.reveal, &at) {
                                (Some(path), Location::Remote(here)) => {
                                    landing(path, here, &self.server.entries)
                                }
                                _ => None,
                            };
                            if landing.is_some() {
                                self.reveal = None;
                            }
                            match landing {
                                Some(Landing::Open(folder)) => {
                                    return self.navigate(Location::Remote(folder));
                                }
                                Some(Landing::Select(name)) => self.server.selected = name,
                                None => {}
                            }
                        }
                        Err(e) => {
                            pane.entries.clear();
                            pane.error = Some(e);
                        }
                    }
                }
            }
            Message::Press(side, name) => {
                let pane = self.pane_mut(side);
                let double = pane.last_press.as_ref().is_some_and(|(n, at)| {
                    *n == name && at.elapsed().as_millis() < DOUBLE_CLICK_MS
                });
                pane.selected = Some(name.clone());
                pane.last_press = (!double).then(|| (name.clone(), Instant::now()));
                if double {
                    return self.activate(side, &name);
                }
            }
            Message::Navigate(at) => return self.navigate(at),
            Message::Up(side) => {
                if let Some(up) = self.pane(side).location.as_ref().and_then(Location::parent) {
                    return self.navigate(up);
                }
            }
            Message::Home(side) => {
                if let Some(home) = self.pane(side).home.clone() {
                    return self.navigate(home);
                }
            }
            Message::Refresh(side) => return self.refresh(side),
            Message::ToggleHidden => self.show_hidden = !self.show_hidden,
            Message::EditPath(side) => {
                let pane = self.pane(side);
                let text = pane
                    .location
                    .as_ref()
                    .map(Location::display)
                    .unwrap_or_default();
                self.typing = Some(TypedPath { side, text });
                return iced::widget::operation::focus(PATH_FIELD);
            }
            Message::PathInput(t) => {
                if let Some(p) = &mut self.typing {
                    p.text = t;
                }
            }
            Message::PathCancel => self.typing = None,
            Message::PathSubmit => {
                let Some(typed) = self.typing.take() else {
                    return Task::none();
                };
                let pane = self.pane(typed.side);
                if let Some(at) = resolve(
                    &typed.text,
                    typed.side,
                    pane.home.as_ref(),
                    pane.location.as_ref(),
                ) {
                    return self.navigate(at);
                }
            }
            Message::Drag(tero_ui::drag::Event::Picked(row)) => self.dragging = Some(row),
            Message::Drag(tero_ui::drag::Event::Moved(_)) => {}
            Message::Drag(tero_ui::drag::Event::Released) => self.dragging = None,
            Message::Dropped((side, name)) => {
                self.dragging = None;
                if self.sftp().is_some() {
                    self.pane_mut(side).selected = Some(name.clone());
                    return self.transfer(side, &name);
                }
            }
            // The app opens the menu; the row it is for is selected here.
            Message::Menu(side, name, _) => self.pane_mut(side).selected = Some(name),
            Message::OpenSelected(side) => {
                if let Some(name) = self.pane(side).selected.clone() {
                    return self.activate(side, &name);
                }
            }
            Message::Send(side) => {
                if let Some(name) = self.pane(side).selected.clone() {
                    return self.transfer(side, &name);
                }
            }
            Message::Transfer(id, ev) => return self.on_transfer(id, ev),
            Message::Dismiss(id) => {
                if let Some(pos) = self.jobs.iter().position(|j| j.id == id) {
                    let job = self.jobs.remove(pos);
                    if matches!(job.progress, Progress::Running) {
                        job.handle.abort();
                        let side = job.dest.side();
                        return self.refresh(side);
                    }
                }
            }
            Message::ClearFinished => self
                .jobs
                .retain(|j| matches!(j.progress, Progress::Running)),
            Message::Ask(side, ask) => {
                let selected = self.pane(side).selected_entry().cloned();
                self.dialog = match (ask, selected) {
                    (Ask::NewFolder, _) => Some(Dialog::NewFolder {
                        side,
                        name: String::new(),
                    }),
                    (Ask::Rename, Some(e)) => Some(Dialog::Rename {
                        side,
                        name: e.name.clone(),
                        from: e.name,
                    }),
                    (Ask::Delete, Some(entry)) => Some(Dialog::Delete { side, entry }),
                    _ => None,
                };
            }
            Message::DialogInput(v) => {
                if let Some(Dialog::NewFolder { name, .. } | Dialog::Rename { name, .. }) =
                    &mut self.dialog
                {
                    *name = v;
                }
            }
            Message::DialogCancel => self.dialog = None,
            Message::DialogSubmit => return self.submit(),
            Message::Changed(side, result) => {
                if let Err(e) = result {
                    self.pane_mut(side).error = Some(e);
                }
                return self.refresh(side);
            }
            Message::HostQuery(q) => self.host_query = q,
            // The app handles these before the browser sees them.
            Message::PickHost(_) | Message::Disconnect => {}
        }
        Task::none()
    }

    /// Double-click: open folders, send files to the other side.
    fn activate(&mut self, side: Side, name: &str) -> Task<Message> {
        let Some(entry) = self.pane(side).entries.iter().find(|e| e.name == name) else {
            return Task::none();
        };
        let opens = entry.is_dir() || entry.kind == Kind::Symlink;
        match (opens, self.pane(side).location.clone()) {
            (true, Some(at)) => self.navigate(at.join(name)),
            (false, Some(_)) => self.transfer(side, name),
            _ => Task::none(),
        }
    }

    /// Copy `name` from `from`'s folder into the other pane's folder. A name
    /// that already exists there gets a numbered copy instead of being
    /// overwritten.
    fn transfer(&mut self, from: Side, name: &str) -> Task<Message> {
        let to = from.other();
        let (Some(src_dir), Some(dst_dir), Some(s)) = (
            self.pane(from).location.clone(),
            self.pane(to).location.clone(),
            self.sftp(),
        ) else {
            return Task::none();
        };
        let Ok(target) = sftp::unique_name(name, &self.pane(to).entries) else {
            return Task::none();
        };
        let src = src_dir.join(name);
        let dst = dst_dir.join(&target);

        self.next_job += 1;
        let id = self.next_job;
        let direction = match from {
            Side::Local => Direction::Upload,
            Side::Remote => Direction::Download,
        };
        let (task, handle) = Task::run(run_transfer(s, src, dst), move |ev| {
            Message::Transfer(id, ev)
        })
        .abortable();
        self.jobs.push(Job {
            id,
            direction,
            name: target,
            dest: dst_dir,
            total: None,
            done: 0,
            started: Instant::now(),
            progress: Progress::Running,
            handle,
        });
        task
    }

    fn on_transfer(&mut self, id: u64, ev: TransferEvent) -> Task<Message> {
        let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) else {
            return Task::none();
        };
        match ev {
            TransferEvent::Sized(total) => job.total = Some(total),
            TransferEvent::Progress(done) => job.done = done,
            TransferEvent::Finished(result) => {
                job.progress = match result {
                    Ok(()) => {
                        if let Some(t) = job.total {
                            job.done = t;
                        }
                        Progress::Done
                    }
                    Err(e) => Progress::Failed(e),
                };
                let dest = job.dest.clone();
                // Show the new file if the user is still looking at that folder.
                if self.pane(dest.side()).location.as_ref() == Some(&dest) {
                    return self.list(dest);
                }
            }
        }
        Task::none()
    }

    fn submit(&mut self) -> Task<Message> {
        let Some(dialog) = self.dialog.take() else {
            return Task::none();
        };
        let (side, op) = match dialog {
            Dialog::NewFolder { side, name } => {
                let name = name.trim().to_string();
                if !valid_name(&name) {
                    self.dialog = Some(Dialog::NewFolder { side, name });
                    return Task::none();
                }
                (side, Op::Mkdir(name))
            }
            Dialog::Rename { side, from, name } => {
                let name = name.trim().to_string();
                if name == from {
                    return Task::none(); // nothing to do
                }
                if !valid_name(&name) {
                    self.dialog = Some(Dialog::Rename { side, from, name });
                    return Task::none();
                }
                (side, Op::Rename(from, name))
            }
            Dialog::Delete { side, entry } => (side, Op::Delete(entry.name)),
        };
        let Some(dir) = self.pane(side).location.clone() else {
            return Task::none();
        };
        let sftp = self.sftp();
        Task::perform(op.run(dir, sftp), move |r| {
            Message::Changed(side, r.map_err(|e| format!("{e:#}")))
        })
    }

    // ---- view -------------------------------------------------------------
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, kind: Kind) -> Entry {
        Entry {
            name: name.into(),
            kind,
            size: 0,
            modified: None,
            permissions: None,
        }
    }

    #[test]
    fn a_path_splits_into_its_folder_and_name() {
        assert_eq!(
            split_path("/var/log/syslog"),
            Some(("/var/log".into(), "syslog".into()))
        );
        assert_eq!(split_path("/etc/"), Some(("/".into(), "etc".into())));
        assert_eq!(split_path("/"), None);
    }

    #[test]
    fn a_linked_path_opens_a_folder_or_selects_a_file_where_it_is() {
        let listed = [entry("syslog", Kind::File), entry("nginx", Kind::Dir)];
        assert_eq!(
            landing("/var/log/syslog", "/var/log", &listed),
            Some(Landing::Select(Some("syslog".into())))
        );
        assert_eq!(
            landing("/var/log/nginx", "/var/log", &listed),
            Some(Landing::Open("/var/log/nginx".into()))
        );
        assert_eq!(
            landing("/var/log/gone", "/var/log", &listed),
            Some(Landing::Select(None)),
            "the folder still shows"
        );
        assert_eq!(landing("/var/log/syslog", "/home", &listed), None);
        assert_eq!(
            landing("/etc", "/", &[entry("etc", Kind::Dir)]),
            Some(Landing::Open("/etc".into()))
        );
    }

    #[test]
    fn a_typed_path_starts_at_home_the_root_or_the_folder_shown() {
        let home = Location::Remote("/home/deploy".into());
        let here = Location::Remote("/srv/app".into());
        let go = |t: &str| resolve(t, Side::Remote, Some(&home), Some(&here));
        assert_eq!(go("~"), Some(home.clone()));
        assert_eq!(
            go("~/logs"),
            Some(Location::Remote("/home/deploy/logs".into()))
        );
        assert_eq!(
            go("/etc/nginx"),
            Some(Location::Remote("/etc/nginx".into()))
        );
        assert_eq!(
            go("releases/42"),
            Some(Location::Remote("/srv/app/releases/42".into()))
        );
        assert_eq!(
            go("../shared"),
            Some(Location::Remote("/srv/shared".into()))
        );
        assert_eq!(go("  "), None);
        let local_home = Location::Local(PathBuf::from("/Users/me"));
        assert_eq!(
            resolve("~/Downloads", Side::Local, Some(&local_home), None),
            Some(Location::Local(PathBuf::from("/Users/me/Downloads")))
        );
    }
}

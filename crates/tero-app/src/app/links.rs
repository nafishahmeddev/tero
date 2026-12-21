//! Links in terminals: what one under the pointer opens, the words that
//! say so while ⌘ is held, and opening it (⌘-click, or the menu).
use super::{App, Message, Screen};
use crate::session::SessionId;
use iced::Task;
use tero_term::{Link, LinkEvent, Target};
use tero_ui::Icon;

/// What a link opens, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opening {
    /// A web address or mail link, in the system's browser or mail app.
    Browser(String),
    /// A path on the server, in Files.
    Files(String),
    /// A path on this computer, in the system's file manager.
    FileManager(String),
}

/// Schemes Tero opens from a link. `file` only for a local terminal.
const SCHEMES: [&str; 3] = ["http://", "https://", "mailto:"];

/// What `target` opens from a terminal that is `local` or on a server;
/// `None` when Tero won't open it.
pub fn opening(target: &Target, local: bool) -> Option<Opening> {
    match target {
        Target::Url(url) => {
            let lower = url.to_ascii_lowercase();
            if SCHEMES.iter().any(|s| lower.starts_with(s)) {
                return Some(Opening::Browser(url.clone()));
            }
            let rest = lower.strip_prefix("file://").filter(|_| local)?;
            // file://host/path: the path starts at the first slash.
            let at = rest.find('/')?;
            Some(Opening::FileManager(url["file://".len() + at..].to_owned()))
        }
        Target::Path(p) if local => Some(Opening::FileManager(p.clone())),
        Target::Path(p) => Some(Opening::Files(p.clone())),
    }
}

/// The name of this system's file manager.
fn file_manager() -> &'static str {
    if cfg!(target_os = "macos") {
        "Finder"
    } else {
        "the file manager"
    }
}

/// The longest place shown in the words; longer ones keep both ends.
const SHOWN: usize = 64;

/// What the terminal's corner says while ⌘ is held over the link.
pub fn words(o: &Opening) -> String {
    let short = |s: &str| tero_ui::format::middle_ellipsis(s, SHOWN);
    match o {
        Opening::Browser(u) => format!("Opens {}", short(u)),
        Opening::Files(p) => format!("Opens {} in Files", short(p)),
        Opening::FileManager(p) => format!("Opens {} in {}", short(p), file_manager()),
    }
}

/// The kind of place, as an icon.
pub fn icon(o: &Opening) -> Icon {
    match o {
        Opening::Browser(_) => Icon::Globe,
        Opening::Files(_) | Opening::FileManager(_) => Icon::Folder,
    }
}

/// Hand an address to the system: its browser, or its mail app.
pub(super) fn open_address(url: String) -> Task<Message> {
    run(move || {
        #[cfg(target_os = "macos")]
        let mut c = std::process::Command::new("/usr/bin/open");
        #[cfg(target_os = "windows")]
        let mut c = std::process::Command::new("explorer");
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let mut c = std::process::Command::new("xdg-open");
        c.arg(url);
        c
    })
}

/// Show a path in the system's file manager: a file selected in its
/// folder, never opened in another app.
fn reveal_path(path: String) -> Task<Message> {
    run(move || {
        #[cfg(target_os = "macos")]
        let c = {
            let mut c = std::process::Command::new("/usr/bin/open");
            c.arg("-R").arg(path);
            c
        };
        #[cfg(target_os = "windows")]
        let c = {
            let mut c = std::process::Command::new("explorer");
            c.arg(format!("/select,{path}"));
            c
        };
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let c = {
            // The folder: the desktop's own file manager opens it.
            let p = std::path::Path::new(&path);
            let folder = if p.is_dir() {
                p
            } else {
                p.parent().unwrap_or(p)
            };
            let mut c = std::process::Command::new("xdg-open");
            c.arg(folder);
            c
        };
        c
    })
}

/// Run a command made by `make` off the UI thread.
fn run(make: impl FnOnce() -> std::process::Command + Send + 'static) -> Task<Message> {
    let done = async move {
        let _ = tokio::task::spawn_blocking(move || make().status()).await;
    };
    Task::future(done).discard()
}

impl App {
    /// Something happened to a link in session `id`'s terminal.
    pub(super) fn on_link(&mut self, id: SessionId, event: LinkEvent) -> Task<Message> {
        match event {
            LinkEvent::Hover(link) => {
                if let Some(s) = self.session_mut(id) {
                    s.link_hover = link;
                }
                Task::none()
            }
            LinkEvent::Menu(link) => {
                if let Some(s) = self.session_mut(id) {
                    s.menu_link = link;
                }
                Task::none()
            }
            LinkEvent::Open(link) => self.open_link(id, &link),
        }
    }

    /// What `link` in session `id` opens, if Tero opens it.
    pub(crate) fn opening_of(&self, id: SessionId, link: &Link) -> Option<Opening> {
        let s = self.sessions.iter().find(|s| s.id == id)?;
        opening(&link.target, s.is_local())
    }

    pub(super) fn open_link(&mut self, id: SessionId, link: &Link) -> Task<Message> {
        match self.opening_of(id, link) {
            None => Task::none(),
            Some(Opening::Browser(u)) => open_address(u),
            Some(Opening::FileManager(p)) => reveal_path(p),
            Some(Opening::Files(p)) => self.files_at(id, p),
        }
    }

    /// Files, on session `id`'s server, at `path`.
    fn files_at(&mut self, id: SessionId, path: String) -> Task<Message> {
        let host = self
            .sessions
            .iter()
            .find(|s| s.id == id)
            .and_then(|s| s.host);
        let here = self.sftp_link.as_ref().map(|l| l.host) == host && host.is_some();
        let opened = if here {
            self.screen = Screen::Sftp;
            Task::none()
        } else {
            self.sftp_from_session(id)
        };
        let shown = match &mut self.sftp {
            Some(b) => b.reveal(path).map(Message::Sftp),
            None => Task::none(),
        };
        Task::batch([opened, shown])
    }

    /// Open the link the terminal's menu opened over.
    pub(super) fn open_menu_link(&mut self, id: SessionId) -> Task<Message> {
        let link = self.session_mut(id).and_then(|s| s.menu_link.take());
        link.map_or_else(Task::none, |l| self.open_link(id, &l))
    }

    /// Copy where the menu's link goes.
    pub(super) fn copy_menu_link(&mut self, id: SessionId) -> Task<Message> {
        let link = self.session_mut(id).and_then(|s| s.menu_link.take());
        link.map_or_else(Task::none, |l| {
            self.copy(target_text(&l.target), "The link")
        })
    }
}

/// Where a link goes, as text.
fn target_text(t: &Target) -> String {
    match t {
        Target::Url(u) | Target::Path(u) => u.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(s: &str) -> Target {
        Target::Url(s.into())
    }

    #[test]
    fn web_and_mail_open_in_the_system_and_other_schemes_do_not() {
        for u in ["https://tero.dev", "HTTP://a.io", "mailto:ops@example.com"] {
            assert_eq!(opening(&url(u), false), Some(Opening::Browser(u.into())));
        }
        assert_eq!(opening(&url("ssh://evil"), false), None);
        assert_eq!(opening(&url("javascript:alert(1)"), true), None);
    }

    #[test]
    fn file_links_open_only_from_a_local_terminal() {
        assert_eq!(opening(&url("file:///etc/hosts"), false), None);
        assert_eq!(
            opening(&url("file://mac/Users/me/a.txt"), true),
            Some(Opening::FileManager("/Users/me/a.txt".into()))
        );
    }

    #[test]
    fn paths_open_in_files_on_a_server_and_the_file_manager_here() {
        let p = Target::Path("/var/log/syslog".into());
        assert_eq!(
            opening(&p, false),
            Some(Opening::Files("/var/log/syslog".into()))
        );
        assert_eq!(
            opening(&p, true),
            Some(Opening::FileManager("/var/log/syslog".into()))
        );
    }

    #[test]
    fn the_words_say_where_and_keep_long_places_short() {
        assert_eq!(
            words(&Opening::Files("/var/log/syslog".into())),
            "Opens /var/log/syslog in Files"
        );
        let long = format!("https://example.com/{}", "a".repeat(200));
        assert!(words(&Opening::Browser(long)).chars().count() <= "Opens ".len() + SHOWN);
    }
}

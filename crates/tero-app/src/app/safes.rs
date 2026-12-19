//! Safes in the app: opening the one in use at start, switching, making,
//! renaming, giving one a password, taking one off the list, moving hosts
//! between safes, and noticing a safe changed on disk.
//!
//! Opening and unlocking read the keychain and stretch passwords, so they
//! run off the UI thread; saving holds the key already and stays here.
use super::prompts::Prompt;
use super::{App, MenuFor, Message};
use iced::{Point, Task};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use tero_core::Safe;
use tero_core::home::Home;
use tero_core::safe::keys::KeyStore;
use tero_core::safe::sealed::Password;
use tero_core::safe::shelf::{OpenError, SafeFile, SaveError, Shelf};
use tero_ui::Tone;
use uuid::Uuid;

/// How often the safe's file is checked for a change made elsewhere.
pub(super) const POLL: std::time::Duration = std::time::Duration::from_secs(2);

/// A value that cannot be cloned, carried by a message that must be: the
/// first to take it gets it.
pub struct Handoff<T>(Arc<Mutex<Option<T>>>);

impl<T> Handoff<T> {
    pub fn new(v: T) -> Self {
        Self(Arc::new(Mutex::new(Some(v))))
    }
    pub fn take(&self) -> Option<T> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

impl<T> Clone for Handoff<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T> std::fmt::Debug for Handoff<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Handoff(…)")
    }
}

/// Whether the safe in use can be shown.
#[derive(Debug)]
pub enum SafeState {
    Opening,
    Open,
    /// Its key is not on this computer; its password opens it.
    Locked(Unlocking),
    /// It cannot open here, and why.
    Unavailable(String),
}

#[derive(Debug, Default)]
pub struct Unlocking {
    pub password: String,
    pub remember: bool,
    pub busy: bool,
    pub error: Option<String>,
}

/// The side pane's safe forms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SafeForm {
    New {
        name: String,
    },
    Rename {
        id: Uuid,
        name: String,
    },
    /// Give the safe in use a password, change it, or take it away.
    Password {
        password: String,
        again: String,
        busy: bool,
    },
    /// Put a safe file from elsewhere (a synced folder) on the list.
    OpenFile {
        path: String,
        error: Option<String>,
    },
}

impl SafeForm {
    /// The message the form's main button sends, when it can be sent.
    pub fn ready(&self) -> bool {
        match self {
            SafeForm::New { name } | SafeForm::Rename { name, .. } => !name.trim().is_empty(),
            SafeForm::Password {
                password,
                again,
                busy,
            } => {
                !busy
                    && tero_core::password::Strength::of(password).acceptable()
                    && password == again
            }
            SafeForm::OpenFile { path, .. } => !path.trim().is_empty(),
        }
    }
}

/// What opening a safe came to, with the list it changed.
pub struct Opened {
    shelf: Shelf,
    /// Where the plain file from before safes was kept, when it was moved
    /// into a safe just now.
    migrated: bool,
    result: Result<(SafeFile, Safe), OpenError>,
}

#[derive(Debug, Clone)]
pub enum SafeMessage {
    Opened(Handoff<Opened>),
    Menu(Point),
    Switch(Uuid),
    Form(SafeForm),
    /// The form's first field (name, path, password).
    FormInput(String),
    /// The password form's second field.
    FormAgain(String),
    FormSave,
    FormClose,
    PasswordMade(Handoff<Result<Option<Password>, String>>),
    RemovePassword,
    Remove(Uuid),
    UnlockInput(String),
    UnlockRemember(bool),
    Unlock,
    /// Try opening the safe in use again.
    Retry,
    /// Check the safe's file for a change made elsewhere.
    Poll,
    /// "Changed on disk": keep this window's version (`true`) or the
    /// saved one.
    Resolve(bool),
    MoveHost(Uuid, Uuid),
    Moved(Uuid, Result<String, String>),
}

/// Open safe `id` (or the one in use, else the first). With no safe yet,
/// the plain file from before safes becomes the first; with no such file
/// either, nothing opens and first run begins.
pub(super) fn open_blocking(
    home: &Home,
    keys: &dyn KeyStore,
    mut shelf: Shelf,
    id: Option<Uuid>,
) -> Opened {
    let migrated = match shelf.migrate_legacy(home, keys) {
        Ok(m) => m,
        Err(e) => {
            return Opened {
                shelf,
                migrated: false,
                result: Err(e.into()),
            };
        }
    };
    match shelf.erase_plain_leftovers(home) {
        Ok(0) => {}
        Ok(n) => tracing::info!(files = n, "erased plain host files left by an older Tero"),
        Err(e) => tracing::warn!("could not erase a plain host file left by an older Tero: {e:#}"),
    }
    let id = id
        .or(shelf.current)
        .or_else(|| shelf.safes.first().map(|s| s.id));
    let result = match id {
        Some(id) => shelf.open(home, keys, id),
        None => Err(OpenError::NoKey),
    };
    if let Some(id) = id {
        shelf.current = Some(id);
    }
    Opened {
        shelf,
        migrated,
        result,
    }
}

/// The first safe, sealed with `password` from the start (slow: run off
/// the UI thread). The password is dropped here.
pub(super) fn seal_first_safe(
    home: &Home,
    keys: &dyn KeyStore,
    mut shelf: Shelf,
    name: &str,
    password: String,
    remember: bool,
) -> Opened {
    let result = tero_core::safe::shelf::NewKey::make(&password)
        .and_then(|key| shelf.create_locked(home, keys, name, key, remember))
        .map_err(OpenError::from);
    drop(password);
    if let Ok((f, _)) = &result {
        shelf.current = Some(f.id);
    }
    Opened {
        shelf,
        migrated: false,
        result,
    }
}

fn blocking<T: Send + 'static>(
    job: impl FnOnce() -> T + Send + 'static,
    done: impl Fn(Handoff<T>) -> SafeMessage + Send + 'static,
) -> Task<Message> {
    Task::perform(
        async move { tokio::task::spawn_blocking(job).await.ok() },
        move |r| match r {
            Some(v) => Message::Safe(done(Handoff::new(v))),
            None => Message::Tick,
        },
    )
}

impl App {
    /// The safe in use, opened in the background.
    pub(super) fn open_safe(&mut self, id: Option<Uuid>) -> Task<Message> {
        self.leave_safe();
        self.safe_state = SafeState::Opening;
        let (home, keys, shelf) = (
            self.home.clone(),
            Arc::clone(&self.keys),
            self.settings.shelf.clone(),
        );
        blocking(
            move || open_blocking(&home, keys.as_ref(), shelf, id),
            SafeMessage::Opened,
        )
    }

    pub(super) fn on_safe(&mut self, msg: SafeMessage) -> Task<Message> {
        match msg {
            SafeMessage::Opened(h) => {
                if let Some(o) = h.take() {
                    return self.opened(o);
                }
            }
            SafeMessage::Menu(at) => self.open_menu(MenuFor::Safes, at),
            SafeMessage::Switch(id) => {
                if self.settings.shelf.current != Some(id)
                    || !matches!(self.safe_state, SafeState::Open)
                {
                    return self.open_safe(Some(id));
                }
            }
            SafeMessage::Form(f) => {
                self.editor = None;
                self.safe_form = Some(f);
            }
            SafeMessage::FormInput(v) => match &mut self.safe_form {
                Some(SafeForm::New { name } | SafeForm::Rename { name, .. }) => *name = v,
                Some(SafeForm::Password { password, .. }) => *password = v,
                Some(SafeForm::OpenFile { path, error }) => {
                    *path = v;
                    *error = None;
                }
                None => {}
            },
            SafeMessage::FormAgain(v) => {
                if let Some(SafeForm::Password { again, .. }) = &mut self.safe_form {
                    *again = v;
                }
            }
            SafeMessage::FormClose => self.safe_form = None,
            SafeMessage::FormSave => return self.save_safe_form(),
            SafeMessage::PasswordMade(h) => {
                if let Some(r) = h.take() {
                    self.password_made(r);
                }
            }
            SafeMessage::RemovePassword => self.password_made(Ok(None)),
            SafeMessage::Remove(id) => self.prompts.push_back(Prompt::RemoveSafe(id)),
            SafeMessage::UnlockInput(v) => {
                if let SafeState::Locked(u) = &mut self.safe_state {
                    u.password = v;
                    u.error = None;
                }
            }
            SafeMessage::UnlockRemember(on) => {
                if let SafeState::Locked(u) = &mut self.safe_state {
                    u.remember = on;
                }
            }
            SafeMessage::Unlock => return self.unlock(),
            SafeMessage::Poll => self.poll_safe(),
            SafeMessage::Retry => return self.open_safe(self.settings.shelf.current),
            SafeMessage::Resolve(keep_mine) => self.resolve_safe_change(keep_mine),
            SafeMessage::MoveHost(host, to) => return self.move_host(host, to),
            SafeMessage::Moved(host, r) => match r {
                Ok(to) => {
                    let label = self.safe.host(host).map(|h| h.label.clone());
                    self.keep_for_sessions(host);
                    self.delete_hosts_quietly(&[host]);
                    self.toast(
                        Tone::Success,
                        format!("Moved to {to}"),
                        label.unwrap_or_default(),
                    );
                }
                Err(e) => self.toast(Tone::Danger, "Couldn't move the host", e),
            },
        }
        Task::none()
    }

    fn opened(&mut self, o: Opened) -> Task<Message> {
        self.settings.shelf = o.shelf;
        // No safe and nothing to move into one: a first start.
        if self.settings.shelf.safes.is_empty() {
            self.safe_state = SafeState::Opening;
            return self.begin_onboarding();
        }
        self.save_settings();
        if o.migrated {
            self.toast(
                Tone::Info,
                "Your hosts are in the Personal safe",
                "It is encrypted now, and the old plain file is erased.",
            );
        }
        match o.result {
            Ok((file, safe)) => {
                self.enter_safe(file, safe);
                self.safe_state = SafeState::Open;
            }
            Err(OpenError::NeedsPassword) => {
                self.safe_state = SafeState::Locked(Unlocking {
                    remember: true,
                    ..Unlocking::default()
                });
            }
            Err(OpenError::WrongPassword) => {
                let password = match &mut self.safe_state {
                    SafeState::Locked(u) => std::mem::take(&mut u.password),
                    _ => String::new(),
                };
                let remember = matches!(&self.safe_state, SafeState::Locked(u) if u.remember);
                self.safe_state = SafeState::Locked(Unlocking {
                    password,
                    remember,
                    busy: false,
                    error: Some(OpenError::WrongPassword.to_string()),
                });
            }
            Err(e) => self.safe_state = SafeState::Unavailable(e.to_string()),
        }
        // The screenshot script starts once there is something to show.
        if self.shooter.is_some() && !self.shot_started {
            self.shot_started = true;
            return crate::shot::start();
        }
        Task::none()
    }

    /// Make the first safe, sealed with `password` from the start (first
    /// run). Stretching the password and writing the file run off the UI
    /// thread; the password is dropped there.
    pub(super) fn make_first_safe(
        &mut self,
        name: String,
        password: String,
        remember: bool,
    ) -> Task<Message> {
        let (home, keys, shelf) = (
            self.home.clone(),
            Arc::clone(&self.keys),
            self.settings.shelf.clone(),
        );
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    seal_first_safe(&home, keys.as_ref(), shelf, &name, password, remember)
                })
                .await
                .ok()
            },
            |r| match r {
                Some(o) => Message::FirstSafe(Handoff::new(o)),
                None => Message::Tick,
            },
        )
    }

    /// The first safe was made (or not: why, for the form to show).
    pub(super) fn first_safe_made(&mut self, o: Opened) -> Result<(), String> {
        match o.result {
            Ok((file, safe)) => {
                self.settings.shelf = o.shelf;
                self.save_settings();
                self.enter_safe(file, safe);
                self.safe_state = SafeState::Open;
                Ok(())
            }
            Err(e) => Err(e.to_string()),
        }
    }

    /// Close the safe in use: its file is released, and hosts of open
    /// sessions are kept so those sessions carry on.
    fn leave_safe(&mut self) {
        for s in &self.sessions {
            if let Some(h) = s.host {
                self.safe.keep_for_sessions(h, &mut self.away);
            }
        }
        self.file = None;
        self.safe = Safe::default();
        self.safe_form = None;
        self.editor = None;
    }

    fn enter_safe(&mut self, file: SafeFile, safe: Safe) {
        // Hosts this safe holds are read from it again, not the kept copy.
        // Only hosts open sessions still reach (with their jump hosts)
        // are kept.
        let mut away = Safe::default();
        for s in &self.sessions {
            if let Some(h) = s.host.filter(|h| safe.host(*h).is_none()) {
                self.away.keep_for_sessions(h, &mut away);
            }
        }
        self.away = away;
        self.file = Some(file);
        self.safe = safe;
        self.fit_to_safe();
    }

    /// Selections and open forms that point at things the safe no longer
    /// holds are let go.
    fn fit_to_safe(&mut self) {
        if self
            .hosts
            .selected
            .is_none_or(|h| self.safe.host(h).is_none())
        {
            self.hosts.selected = self.safe.hosts.first().map(|h| h.id);
        }
        if self
            .editor
            .as_ref()
            .and_then(|f| f.id)
            .is_some_and(|h| self.safe.host(h).is_none())
        {
            self.editor = None;
        }
        self.keychain.refresh(&self.safe);
    }

    fn keep_for_sessions(&mut self, host: Uuid) {
        if self.sessions.iter().any(|s| s.host == Some(host)) {
            self.safe.keep_for_sessions(host, &mut self.away);
        }
    }

    /// Save the safe in use. A change made elsewhere since it was read is
    /// never written over without asking.
    pub(super) fn save(&mut self) {
        let now = tero_core::history::now();
        self.safe.prune_talks(self.settings.ai.remember, now);
        let Some(file) = self.file.as_mut() else {
            return;
        };
        match file.save(&self.safe) {
            Ok(()) => {}
            Err(SaveError::Changed) => {
                if !self
                    .prompts
                    .iter()
                    .any(|p| matches!(p, Prompt::SafeChanged))
                {
                    self.prompts.push_back(Prompt::SafeChanged);
                }
            }
            Err(SaveError::Other(e)) => {
                self.toast(Tone::Danger, "Couldn't save", format!("{e:#}"));
            }
        }
    }

    /// The answer to "changed on disk": keep what is on disk, or save
    /// this window's version over it.
    pub(super) fn resolve_safe_change(&mut self, keep_mine: bool) {
        if let Some(i) = self
            .prompts
            .iter()
            .position(|p| matches!(p, Prompt::SafeChanged))
        {
            self.prompts.remove(i);
        }
        let Some(file) = self.file.as_mut() else {
            return;
        };
        let result = if keep_mine {
            file.save_over(&self.safe)
        } else {
            file.reload().map(|safe| self.safe = safe)
        };
        match result {
            Ok(()) => self.fit_to_safe(),
            Err(e) => self.toast(Tone::Danger, "Couldn't read the safe", format!("{e:#}")),
        }
    }

    /// A change made elsewhere (a sync, another computer) is shown at
    /// once. Tero saves every change as it is made, so there is nothing
    /// of this window's to lose.
    fn poll_safe(&mut self) {
        let Some(file) = self.file.as_mut() else {
            return;
        };
        if !file.changed_on_disk() {
            return;
        }
        // A read that fails is a sync mid-write: the next look reads it
        // whole.
        let Ok(safe) = file.reload() else {
            return;
        };
        let (id, name) = (file.id, file.name.clone());
        self.safe = safe;
        self.fit_to_safe();
        if let Some(e) = self.settings.shelf.safes.iter_mut().find(|e| e.id == id)
            && e.name != name
        {
            e.name = name.clone();
            self.save_settings();
        }
        self.toast(
            Tone::Info,
            format!("{name} was updated"),
            "It changed on disk.",
        );
    }

    fn unlock(&mut self) -> Task<Message> {
        let SafeState::Locked(u) = &mut self.safe_state else {
            return Task::none();
        };
        let Some(id) = self.settings.shelf.current else {
            return Task::none();
        };
        if u.password.is_empty() || u.busy {
            return Task::none();
        }
        u.busy = true;
        let (password, remember) = (u.password.clone(), u.remember);
        let (home, keys, mut shelf) = (
            self.home.clone(),
            Arc::clone(&self.keys),
            self.settings.shelf.clone(),
        );
        blocking(
            move || {
                let result = shelf.unlock(&home, keys.as_ref(), id, &password, remember);
                Opened {
                    shelf,
                    migrated: false,
                    result,
                }
            },
            SafeMessage::Opened,
        )
    }

    fn save_safe_form(&mut self) -> Task<Message> {
        let Some(form) = self.safe_form.clone() else {
            return Task::none();
        };
        if !form.ready() {
            return Task::none();
        }
        match form {
            SafeForm::New { name } => {
                let (home, keys, mut shelf) = (
                    self.home.clone(),
                    Arc::clone(&self.keys),
                    self.settings.shelf.clone(),
                );
                self.leave_safe();
                self.safe_state = SafeState::Opening;
                return blocking(
                    move || {
                        let result = shelf
                            .create(&home, keys.as_ref(), &name)
                            .map_err(OpenError::from);
                        let id = result.as_ref().ok().map(|(f, _)| f.id);
                        if id.is_some() {
                            shelf.current = id;
                        }
                        Opened {
                            shelf,
                            migrated: false,
                            result,
                        }
                    },
                    SafeMessage::Opened,
                );
            }
            SafeForm::Rename { id, name } => {
                let open = self.file.as_mut().map(|f| (f, &self.safe));
                if let Err(e) = self.settings.shelf.rename(id, &name, open) {
                    self.toast(Tone::Danger, "Couldn't rename the safe", format!("{e:#}"));
                    return Task::none();
                }
                self.save_settings();
                self.safe_form = None;
            }
            SafeForm::Password { password, .. } => {
                let Some(file) = self.file.as_ref() else {
                    return Task::none();
                };
                let lock = file.password_lock();
                if let Some(SafeForm::Password { busy, .. }) = &mut self.safe_form {
                    *busy = true;
                }
                return blocking(
                    move || lock(&password).map(Some).map_err(|e| format!("{e:#}")),
                    SafeMessage::PasswordMade,
                );
            }
            SafeForm::OpenFile { path, .. } => {
                let path = PathBuf::from(expand_home(path.trim()));
                match self.settings.shelf.add_file(&path) {
                    Ok(id) => {
                        self.save_settings();
                        self.safe_form = None;
                        return self.open_safe(Some(id));
                    }
                    Err(e) => {
                        if let Some(SafeForm::OpenFile { error, .. }) = &mut self.safe_form {
                            *error = Some(format!("{e:#}"));
                        }
                    }
                }
            }
        }
        Task::none()
    }

    fn password_made(&mut self, r: Result<Option<Password>, String>) {
        let had = self.file.as_ref().is_some_and(SafeFile::has_password);
        let Some(file) = self.file.as_mut() else {
            return;
        };
        let lock = match r {
            Ok(l) => l,
            Err(e) => {
                self.toast(Tone::Danger, "Couldn't set the password", e);
                return;
            }
        };
        let removing = lock.is_none();
        match file.set_password(lock, &self.safe) {
            Ok(()) => {
                self.safe_form = None;
                let title = match (had, removing) {
                    (_, true) => "Password removed",
                    (true, false) => "Password changed",
                    (false, false) => "Password set",
                };
                let body = if removing {
                    "Only computers that already have its key can open it."
                } else {
                    "With it, this safe opens on any computer."
                };
                self.toast(Tone::Success, title, body);
            }
            Err(SaveError::Changed) => self.prompts.push_back(Prompt::SafeChanged),
            Err(SaveError::Other(e)) => {
                self.toast(Tone::Danger, "Couldn't set the password", format!("{e:#}"));
            }
        }
        if let Some(SafeForm::Password { busy, .. }) = &mut self.safe_form {
            *busy = false;
        }
    }

    /// Take safe `id` off the list (after the user said yes).
    pub(super) fn remove_safe(&mut self, id: Uuid) -> Task<Message> {
        let was_current = self.settings.shelf.current == Some(id);
        if was_current {
            self.leave_safe();
        }
        let name = self
            .settings
            .shelf
            .entry(id)
            .map(|e| e.name.clone())
            .unwrap_or_default();
        match self.settings.shelf.remove(&self.home, id) {
            Ok(kept) => {
                self.save_settings();
                self.toast(
                    Tone::Neutral,
                    format!("{name} removed from the list"),
                    format!("Its file is kept at {}", kept.display()),
                );
            }
            Err(e) => self.toast(Tone::Danger, "Couldn't remove the safe", format!("{e:#}")),
        }
        if was_current {
            return self.open_safe(None);
        }
        Task::none()
    }

    /// Move a host into another safe: it is saved there first, then taken
    /// out of this one.
    fn move_host(&mut self, host: Uuid, to: Uuid) -> Task<Message> {
        if self.safe.host(host).is_none() {
            return Task::none();
        }
        let (home, keys, mut shelf, from) = (
            self.home.clone(),
            Arc::clone(&self.keys),
            self.settings.shelf.clone(),
            self.safe.clone(),
        );
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    let (mut file, mut there) =
                        shelf.open(&home, keys.as_ref(), to).map_err(|e| match e {
                            OpenError::NeedsPassword => {
                                "That safe is locked: open it once with its password first."
                                    .to_owned()
                            }
                            e => e.to_string(),
                        })?;
                    let mut from = from;
                    from.move_host(host, &mut there, false)
                        .ok_or_else(|| "The host is gone".to_owned())?;
                    file.save(&there).map_err(|e| e.to_string())?;
                    Ok(file.name.clone())
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()))
            },
            move |r| Message::Safe(SafeMessage::Moved(host, r)),
        )
    }

    pub(super) fn safe_name(&self) -> &str {
        self.settings
            .shelf
            .current
            .and_then(|id| self.settings.shelf.entry(id))
            .map_or("Safe", |e| e.name.as_str())
    }
}

/// `~/x` as a path in the home folder.
fn expand_home(p: &str) -> String {
    match (p.strip_prefix("~/"), std::env::var_os("HOME")) {
        (Some(rest), Some(home)) => PathBuf::from(home).join(rest).display().to_string(),
        _ => p.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_safe_form_is_ready_only_when_it_can_be_saved() {
        assert!(!SafeForm::New { name: "  ".into() }.ready());
        assert!(
            SafeForm::New {
                name: "Work".into()
            }
            .ready()
        );
        let pw = |a: &str, b: &str, busy| SafeForm::Password {
            password: a.into(),
            again: b.into(),
            busy,
        };
        assert!(!pw("", "", false).ready());
        const GOOD: &str = "quiet harbour lights 42";
        assert!(
            !pw(GOOD, "quiet harbour lights 4", false).ready(),
            "the two must match"
        );
        assert!(
            !pw("short", "short", false).ready(),
            "12 characters at least"
        );
        assert!(
            !pw("password1234", "password1234", false).ready(),
            "not one that is easy to guess"
        );
        assert!(!pw(GOOD, GOOD, true).ready(), "not while it is being made");
        assert!(pw(GOOD, GOOD, false).ready());
        assert!(
            !SafeForm::OpenFile {
                path: " ".into(),
                error: None
            }
            .ready()
        );
    }

    #[test]
    fn a_handoff_is_taken_once() {
        let h = Handoff::new(5);
        let copy = h.clone();
        assert_eq!(copy.take(), Some(5));
        assert_eq!(h.take(), None);
    }
}

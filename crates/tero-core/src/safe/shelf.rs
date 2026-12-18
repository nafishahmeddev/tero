//! The shelf: every safe this computer knows, and the one that is open.
//!
//! The list lives in settings.json (`safes`); each safe is its own sealed
//! file, made in `<Tero folder>/safes/` or opened from anywhere ("Open safe
//! from file…", for a safe in a synced folder or a git checkout).
//!
//! While a safe is open, Tero holds a lock beside its file
//! (`<file>.lock`), so a second Tero cannot write it at the same time; and
//! it remembers what the file looked like when read, so a change made
//! elsewhere (a sync, a pull) is noticed and offered as a reload instead
//! of being written over.
use super::keys::{KeyStore, SafeKey};
use super::sealed::{self, Header, Password};
use super::{Safe, write_atomic};
use crate::home::Home;
use anyhow::{Context, Result, anyhow};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use uuid::Uuid;

/// The safe made first, and the one the old plain file becomes.
pub const FIRST_SAFE: &str = "Personal";
/// Where a removed safe's file is kept (inside `safes/`), until the user
/// empties it.
pub const REMOVED: &str = "removed";

/// One safe on the shelf.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SafeEntry {
    pub id: Uuid,
    pub name: String,
    /// The file: relative to the Tero folder when inside it, else
    /// absolute.
    pub file: PathBuf,
    /// Unix seconds.
    #[serde(default)]
    pub last_opened: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shelf {
    #[serde(default)]
    pub safes: Vec<SafeEntry>,
    /// The safe open last; opened again at start.
    #[serde(default)]
    pub current: Option<Uuid>,
}

/// Why a safe did not open.
#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    /// Its key is not on this computer, but its password opens it.
    #[error("This safe is locked with a password.")]
    NeedsPassword,
    /// Its key is not on this computer and it has no password.
    #[error("This computer has no key for this safe, and it has no password to open it with.")]
    NoKey,
    /// Another Tero has it open.
    #[error("Another Tero window has this safe open. Close it there, then try again.")]
    Busy,
    #[error("That password doesn’t open this safe.")]
    WrongPassword,
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

/// Why a safe did not save.
#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    /// The file changed on disk after it was read (another computer, a
    /// sync): reload it, or save over it on purpose.
    #[error("This safe changed on disk.")]
    Changed,
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

/// What a file looked like when read, to notice it change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Print {
    len: u64,
    modified: Option<SystemTime>,
    hash: [u8; 32],
}

impl Print {
    fn of(bytes: &[u8], path: &Path) -> Self {
        let meta = std::fs::metadata(path).ok();
        Self {
            len: bytes.len() as u64,
            modified: meta.and_then(|m| m.modified().ok()),
            hash: Sha256::digest(bytes).into(),
        }
    }
}

/// A safe's file, open: its key, its lock, and what it looked like when
/// read. The contents ([`Safe`]) are held by whoever opened it.
#[derive(Debug)]
pub struct SafeFile {
    pub id: Uuid,
    pub name: String,
    pub path: PathBuf,
    key: SafeKey,
    password: Option<Password>,
    print: Print,
    _lock: File,
}

impl SafeFile {
    fn header(&self) -> Header {
        Header {
            id: self.id,
            name: self.name.clone(),
        }
    }

    /// Whether a password opens this safe elsewhere.
    pub fn has_password(&self) -> bool {
        self.password.is_some()
    }

    /// Save, unless the file changed on disk since it was read.
    pub fn save(&mut self, safe: &Safe) -> Result<(), SaveError> {
        if self.changed_on_disk() {
            return Err(SaveError::Changed);
        }
        self.save_over(safe)?;
        Ok(())
    }

    /// Save whatever the file holds now ("Keep mine").
    pub fn save_over(&mut self, safe: &Safe) -> Result<()> {
        let bytes = sealed::seal(&self.header(), safe, &self.key, self.password.as_ref())?;
        write_atomic(&self.path, &bytes)
            .with_context(|| format!("writing {}", self.path.display()))?;
        self.print = Print::of(&bytes, &self.path);
        Ok(())
    }

    /// Whether the file differs from what this safe read or last wrote.
    /// Cheap while nothing changed: the hash is read only when the size or
    /// the time moved.
    pub fn changed_on_disk(&self) -> bool {
        let Ok(meta) = std::fs::metadata(&self.path) else {
            return true;
        };
        if meta.len() == self.print.len && meta.modified().ok() == self.print.modified {
            return false;
        }
        match std::fs::read(&self.path) {
            Ok(bytes) => <[u8; 32]>::from(Sha256::digest(&bytes)) != self.print.hash,
            Err(_) => true,
        }
    }

    /// Read the file again, dropping unsaved changes ("Reload").
    pub fn reload(&mut self) -> Result<Safe> {
        let bytes = std::fs::read(&self.path)
            .with_context(|| format!("reading {}", self.path.display()))?;
        let (header, password) = sealed::peek(&bytes)?;
        let safe = sealed::open(&bytes, &self.key)?;
        self.name = header.name;
        self.password = password;
        self.print = Print::of(&bytes, &self.path);
        Ok(safe)
    }

    /// The lock a password would put on this safe: slow on purpose
    /// (Argon2id), so make it off the UI thread, then [`Self::set_password`].
    pub fn password_lock(&self) -> impl FnOnce(&str) -> Result<Password> + Send + 'static {
        let key = self.key.clone();
        move |password| Password::wrap(&key, password)
    }

    /// Give the safe a password (to open it on another computer), change
    /// it, or take it away (`None`). Saved at once.
    pub fn set_password(&mut self, lock: Option<Password>, safe: &Safe) -> Result<(), SaveError> {
        self.password = lock;
        self.save(safe)
    }
}

/// A new safe's key and the lock its password puts on it: slow on
/// purpose (Argon2id), so made off the UI thread. The password itself is
/// not kept.
pub struct NewKey {
    key: SafeKey,
    lock: Password,
}

impl std::fmt::Debug for NewKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("NewKey(..)")
    }
}

impl NewKey {
    pub fn make(password: &str) -> Result<Self> {
        let key = SafeKey::generate()?;
        let lock = Password::wrap(&key, password)?;
        Ok(Self { key, lock })
    }
}

impl Shelf {
    pub fn entry(&self, id: Uuid) -> Option<&SafeEntry> {
        self.safes.iter().find(|s| s.id == id)
    }

    fn path(home: &Home, entry: &SafeEntry) -> PathBuf {
        home.dir.join(&entry.file)
    }

    /// The old plain file from before safes becomes "Personal" (once,
    /// while there is no safe). The new safe is read back and compared
    /// first; only then is the plain file erased ([`erase`]), so no copy
    /// of the hosts is left unencrypted. Returns whether it migrated. With
    /// no safe and no old file nothing is made: that is a first start,
    /// and the first safe is made by the person, with its password.
    pub fn migrate_legacy(&mut self, home: &Home, keys: &dyn KeyStore) -> Result<bool> {
        if !self.safes.is_empty() {
            return Ok(false);
        }
        let Some(legacy) = Safe::load_legacy(&home.legacy)? else {
            return Ok(false);
        };
        let (open, safe) = self.create_with(home, keys, FIRST_SAFE, legacy, None)?;
        // Read it back before the old file is touched.
        let bytes = std::fs::read(&open.path)?;
        if sealed::open(&bytes, &open.key)? != safe {
            return Err(anyhow!("the new safe did not read back the same"));
        }
        self.current = Some(open.id);
        erase(&home.legacy).with_context(|| format!("erasing {}", home.legacy.display()))?;
        Ok(true)
    }

    /// Erase the plain copies an older Tero kept beside the legacy file
    /// after moving it into a safe (`vault.json.migrated`,
    /// `vault-2.json.migrated`…). Only once a safe file exists, so the
    /// hosts are never left without a copy. Returns how many were erased.
    pub fn erase_plain_leftovers(&self, home: &Home) -> Result<usize> {
        let has_safe = self
            .safes
            .iter()
            .any(|entry| Self::path(home, entry).is_file());
        if !has_safe {
            return Ok(0);
        }
        let (Some(dir), Some(stem)) = (home.legacy.parent(), home.legacy.file_stem()) else {
            return Ok(0);
        };
        let stem = stem.to_string_lossy();
        let Ok(entries) = std::fs::read_dir(dir) else {
            return Ok(0);
        };
        let mut erased = 0;
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if is_plain_leftover(&name, &stem) && entry.path().is_file() {
                erase(&entry.path())?;
                erased += 1;
            }
        }
        Ok(erased)
    }

    /// A new, empty safe named `name`, open.
    pub fn create(
        &mut self,
        home: &Home,
        keys: &dyn KeyStore,
        name: &str,
    ) -> Result<(SafeFile, Safe)> {
        self.create_with(home, keys, name, Safe::default(), None)
    }

    /// A new, empty safe named `name`, open, with a password from the
    /// start (`key`, made off the UI thread by [`NewKey::make`]). This
    /// computer keeps the key only when `remember`; otherwise the safe
    /// asks for its password the next time it opens.
    pub fn create_locked(
        &mut self,
        home: &Home,
        keys: &dyn KeyStore,
        name: &str,
        key: NewKey,
        remember: bool,
    ) -> Result<(SafeFile, Safe)> {
        let NewKey { key, lock } = key;
        self.create_with(
            home,
            keys,
            name,
            Safe::default(),
            Some((key, lock, remember)),
        )
    }

    /// `locked`: a key and its password lock, made already, and whether
    /// this computer keeps the key. `None`: a new key, kept here.
    fn create_with(
        &mut self,
        home: &Home,
        keys: &dyn KeyStore,
        name: &str,
        contents: Safe,
        locked: Option<(SafeKey, Password, bool)>,
    ) -> Result<(SafeFile, Safe)> {
        let name = name.trim();
        if name.is_empty() {
            return Err(anyhow!("a safe needs a name"));
        }
        let id = Uuid::new_v4();
        let (key, password, remember) = match locked {
            Some((key, lock, remember)) => (key, Some(lock), remember),
            None => (SafeKey::generate()?, None, true),
        };
        let dir = home.safes();
        std::fs::create_dir_all(&dir)?;
        let path = free_name(&dir.join(format!("{}.safe", slug(name))), "");
        let header = Header {
            id,
            name: name.to_owned(),
        };
        let bytes = sealed::seal(&header, &contents, &key, password.as_ref())?;
        if remember {
            keys.put(id, &key)?;
        }
        write_atomic(&path, &bytes)?;
        let file = path
            .strip_prefix(&home.dir)
            .map(Path::to_path_buf)
            .unwrap_or_else(|_| path.clone());
        self.safes.push(SafeEntry {
            id,
            name: header.name.clone(),
            file,
            last_opened: Some(crate::history::now()),
        });
        let file = SafeFile {
            id,
            name: header.name,
            print: Print::of(&bytes, &path),
            _lock: lock(&path)?,
            path,
            key,
            password,
        };
        Ok((file, contents))
    }

    /// Open safe `id` with the key this computer keeps for it.
    pub fn open(
        &mut self,
        home: &Home,
        keys: &dyn KeyStore,
        id: Uuid,
    ) -> Result<(SafeFile, Safe), OpenError> {
        let entry = self
            .entry(id)
            .ok_or_else(|| anyhow!("no such safe"))?
            .clone();
        let path = Self::path(home, &entry);
        let bytes = std::fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
        let (header, password) = sealed::peek(&bytes)?;
        let Some(key) = keys.get(id) else {
            return Err(if password.is_some() {
                OpenError::NeedsPassword
            } else {
                OpenError::NoKey
            });
        };
        self.finish_open(path, &bytes, header, password, key)
    }

    /// Open safe `id` with its password; with `remember`, this computer
    /// keeps its key so it opens without the password next time.
    pub fn unlock(
        &mut self,
        home: &Home,
        keys: &dyn KeyStore,
        id: Uuid,
        password: &str,
        remember: bool,
    ) -> Result<(SafeFile, Safe), OpenError> {
        let entry = self
            .entry(id)
            .ok_or_else(|| anyhow!("no such safe"))?
            .clone();
        let path = Self::path(home, &entry);
        let bytes = std::fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
        let (header, lock) = sealed::peek(&bytes)?;
        let lock_ = lock.clone().ok_or(OpenError::NoKey)?;
        let key = lock_
            .unwrap_key(password)
            .map_err(|_| OpenError::WrongPassword)?;
        if remember {
            keys.put(id, &key)?;
        }
        self.finish_open(path, &bytes, header, lock, key)
    }

    fn finish_open(
        &mut self,
        path: PathBuf,
        bytes: &[u8],
        header: Header,
        password: Option<Password>,
        key: SafeKey,
    ) -> Result<(SafeFile, Safe), OpenError> {
        let lock = lock(&path)?;
        let safe = sealed::open(bytes, &key)?;
        if let Some(e) = self.safes.iter_mut().find(|e| e.id == header.id) {
            e.name.clone_from(&header.name);
            e.last_opened = Some(crate::history::now());
        }
        self.current = Some(header.id);
        let file = SafeFile {
            id: header.id,
            name: header.name,
            print: Print::of(bytes, &path),
            path,
            key,
            password,
            _lock: lock,
        };
        Ok((file, safe))
    }

    /// Put a safe file from elsewhere on the shelf (it stays where it
    /// is). Returns its id.
    pub fn add_file(&mut self, path: &Path) -> Result<Uuid> {
        let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
        let (header, _) = sealed::peek(&bytes)?;
        if let Some(e) = self.entry(header.id) {
            return Err(anyhow!("“{}” is already on your list", e.name));
        }
        let file = std::path::absolute(path)?;
        self.safes.push(SafeEntry {
            id: header.id,
            name: header.name,
            file,
            last_opened: None,
        });
        Ok(header.id)
    }

    /// Rename safe `id` on the list; `open` (the safe itself, when it is
    /// the one open) takes the name into its file.
    pub fn rename(
        &mut self,
        id: Uuid,
        name: &str,
        open: Option<(&mut SafeFile, &Safe)>,
    ) -> Result<(), SaveError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(anyhow!("a safe needs a name").into());
        }
        if let Some(e) = self.safes.iter_mut().find(|e| e.id == id) {
            e.name = name.to_owned();
        }
        if let Some((o, safe)) = open.filter(|(o, _)| o.id == id) {
            o.name = name.to_owned();
            o.save(safe)?;
        }
        Ok(())
    }

    /// Take safe `id` off the list. A file Tero made is moved into
    /// `safes/removed/` (and its key kept), so nothing is lost until the
    /// user empties that folder; a file opened from elsewhere is left
    /// where it is. Returns where the file now is.
    pub fn remove(&mut self, home: &Home, id: Uuid) -> Result<PathBuf> {
        let at = self
            .safes
            .iter()
            .position(|e| e.id == id)
            .ok_or_else(|| anyhow!("no such safe"))?;
        let entry = self.safes.remove(at);
        if self.current == Some(id) {
            self.current = self.safes.first().map(|e| e.id);
        }
        let path = Self::path(home, &entry);
        if !path.starts_with(home.safes()) || !path.exists() {
            return Ok(path);
        }
        let dir = home.safes().join(REMOVED);
        std::fs::create_dir_all(&dir)?;
        let name = path.file_name().map(PathBuf::from).unwrap_or_default();
        let to = free_name(&dir.join(name), "");
        std::fs::rename(&path, &to)?;
        Ok(to)
    }
}

/// Hold `<file>.lock` for as long as the returned file lives.
fn lock(path: &Path) -> Result<File, OpenError> {
    let mut name = path.as_os_str().to_owned();
    name.push(".lock");
    let f = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(PathBuf::from(name))
        .context("couldn't lock the safe")?;
    // A lock just let go can stay held for a moment: a process this one
    // starts (a local shell) shares the lock's file until it runs its
    // program. So "busy" is only believed after a short wait.
    for attempt in 0..=LOCK_RETRIES {
        match f.try_lock() {
            Ok(()) => return Ok(f),
            Err(std::fs::TryLockError::WouldBlock) if attempt < LOCK_RETRIES => {
                std::thread::sleep(LOCK_WAIT);
            }
            Err(std::fs::TryLockError::WouldBlock) => return Err(OpenError::Busy),
            Err(std::fs::TryLockError::Error(e)) => return Err(anyhow::Error::from(e).into()),
        }
    }
    Err(OpenError::Busy)
}

/// How often, and how long apart, a held lock is tried again before the
/// safe counts as open elsewhere (about a fifth of a second in all).
const LOCK_RETRIES: u32 = 8;
const LOCK_WAIT: std::time::Duration = std::time::Duration::from_millis(25);

/// A file name for `name`: lowercase words joined by dashes.
fn slug(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let s = s
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if s.is_empty() { "safe".into() } else { s }
}

/// `path` if free, else with `.<tag>` / ` 2`, ` 3`… added before the
/// extension until it is.
/// `name` is a plain copy kept by migration: `<stem>[-n].<ext>.migrated`.
fn is_plain_leftover(name: &str, stem: &str) -> bool {
    let Some(rest) = name.strip_suffix(".migrated") else {
        return false;
    };
    let Some(rest) = rest.strip_prefix(stem) else {
        return false;
    };
    let rest = rest.split('.').next().unwrap_or_default();
    rest.is_empty()
        || rest
            .strip_prefix('-')
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Overwrite a plain file with zeros, flush it to disk, then delete it,
/// so its contents do not stay readable in the old blocks of a hard disk.
/// On an SSD or a copy-on-write file system (APFS, Btrfs) the old blocks
/// may survive until the drive reuses them; the file is still gone from
/// every folder and backup made after this.
fn erase(path: &Path) -> Result<()> {
    use std::io::Write;
    let len = std::fs::metadata(path)?.len();
    let mut file = std::fs::OpenOptions::new().write(true).open(path)?;
    let zeros = [0u8; 4096];
    let mut left = len;
    while left > 0 {
        let n = left.min(zeros.len() as u64) as usize;
        file.write_all(&zeros[..n])?;
        left -= n as u64;
    }
    file.sync_all()?;
    drop(file);
    std::fs::remove_file(path)?;
    Ok(())
}

fn free_name(path: &Path, tag: &str) -> PathBuf {
    let with = |n: usize| {
        let mut name = path.file_stem().unwrap_or_default().to_os_string();
        if n > 1 {
            name.push(format!("-{n}"));
        }
        if let Some(ext) = path.extension() {
            name.push(".");
            name.push(ext);
        }
        if !tag.is_empty() {
            name.push(".");
            name.push(tag);
        }
        path.with_file_name(name)
    };
    let first = if tag.is_empty() {
        path.to_path_buf()
    } else {
        with(1)
    };
    if !first.exists() {
        return first;
    }
    (2..).map(with).find(|p| !p.exists()).unwrap_or(first)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Host;
    use crate::safe::keys::MemoryKeys;

    fn home() -> Home {
        let dir = std::env::temp_dir().join(format!("tero-shelf-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        Home::from_vars(Some(dir.into_os_string()), None).unwrap()
    }

    #[test]
    fn the_old_plain_file_becomes_personal_without_losing_anything() {
        let h = home();
        let mut old = Safe::default();
        old.hosts.push(Host::new("web", "10.0.0.1", "deploy"));
        write_atomic(&h.legacy, &serde_json::to_vec(&old).unwrap()).unwrap();
        let keys = MemoryKeys::default();
        let mut shelf = Shelf::default();

        assert!(shelf.migrate_legacy(&h, &keys).unwrap());
        assert!(!h.legacy.exists(), "the plain file is erased");
        assert!(
            std::fs::read_dir(&h.dir)
                .unwrap()
                .flatten()
                .all(|e| !e.file_name().to_string_lossy().contains("vault")),
            "no plain copy is left beside it"
        );
        assert_eq!(shelf.safes.len(), 1);
        assert_eq!(shelf.safes[0].name, FIRST_SAFE);
        assert_eq!(shelf.safes[0].file, PathBuf::from("safes/personal.safe"));
        // It is sealed: the old file's contents are not readable in it.
        let sealed_bytes = std::fs::read(h.dir.join("safes/personal.safe")).unwrap();
        assert!(!String::from_utf8_lossy(&sealed_bytes).contains("10.0.0.1"));

        let id = shelf.safes[0].id;
        drop(shelf.open(&h, &keys, id)); // released at once
        let (_file, opened) = shelf.open(&h, &keys, id).unwrap();
        assert_eq!(opened, old);
        // Once there is a safe, nothing migrates again.
        assert!(!shelf.migrate_legacy(&h, &keys).unwrap());
        std::fs::remove_dir_all(&h.dir).ok();
    }

    #[test]
    fn plain_copies_left_by_an_older_tero_are_erased_once_a_safe_exists() {
        let h = home();
        let keys = MemoryKeys::default();
        let mut shelf = Shelf::default();
        let old = h.dir.join("vault.json.migrated");
        let older = h.dir.join("vault-2.json.migrated");
        let unrelated = h.dir.join("vaulted.json.migrated");
        for f in [&old, &older, &unrelated] {
            std::fs::write(f, b"{\"hosts\":[]}").unwrap();
        }
        // No safe yet: the plain copies are the only copies, so they stay.
        assert_eq!(shelf.erase_plain_leftovers(&h).unwrap(), 0);
        assert!(old.exists() && older.exists());

        shelf.create(&h, &keys, "Personal").unwrap();
        assert_eq!(shelf.erase_plain_leftovers(&h).unwrap(), 2);
        assert!(!old.exists() && !older.exists());
        assert!(unrelated.exists(), "another file's name is not touched");
        std::fs::remove_dir_all(&h.dir).ok();
    }

    #[test]
    fn erasing_overwrites_before_it_deletes() {
        let h = home();
        let f = h.dir.join("plain.json");
        std::fs::write(&f, b"secret host list").unwrap();
        // A second handle sees the blocks the file had (on Unix the data
        // stays reachable through it after the name is gone).
        #[cfg(unix)]
        let mut held = std::fs::File::open(&f).unwrap();
        erase(&f).unwrap();
        assert!(!f.exists());
        #[cfg(unix)]
        {
            use std::io::Read;
            let mut left = Vec::new();
            held.read_to_end(&mut left).unwrap();
            assert_eq!(left, vec![0u8; 16], "zeros, not the old contents");
        }
        std::fs::remove_dir_all(&h.dir).ok();
    }

    #[test]
    fn a_leftover_name_is_the_legacy_name_with_migrated() {
        assert!(is_plain_leftover("vault.json.migrated", "vault"));
        assert!(is_plain_leftover("vault-3.json.migrated", "vault"));
        assert!(!is_plain_leftover("vault.json", "vault"));
        assert!(!is_plain_leftover("vaulted.json.migrated", "vault"));
        assert!(!is_plain_leftover("vault-x.json.migrated", "vault"));
    }

    #[test]
    fn a_first_start_makes_no_safe_until_the_person_does() {
        let h = home();
        let keys = MemoryKeys::default();
        let mut shelf = Shelf::default();
        assert!(!shelf.migrate_legacy(&h, &keys).unwrap());
        assert!(shelf.safes.is_empty() && shelf.current.is_none());
        assert!(!h.safes().exists(), "no file is made either");
        std::fs::remove_dir_all(&h.dir).ok();
    }

    #[test]
    fn a_safe_made_with_a_password_is_remembered_only_when_asked() {
        let h = home();
        let pw = "quiet harbour lights 42";
        for remember in [true, false] {
            let keys = MemoryKeys::default();
            let mut shelf = Shelf::default();
            let key = NewKey::make(pw).unwrap();
            let (file, _) = shelf
                .create_locked(&h, &keys, "Personal", key, remember)
                .unwrap();
            let id = file.id;
            assert!(file.has_password());
            drop(file);
            let bytes = std::fs::read(h.dir.join(&shelf.entry(id).unwrap().file)).unwrap();
            assert!(
                !String::from_utf8_lossy(&bytes).contains(pw),
                "the password is never written"
            );
            match shelf.open(&h, &keys, id) {
                Ok(_) => assert!(remember, "opens by itself only when remembered"),
                Err(OpenError::NeedsPassword) => assert!(!remember),
                Err(e) => panic!("{e}"),
            }
            assert!(matches!(
                shelf.unlock(&h, &keys, id, "wrong one", false),
                Err(OpenError::WrongPassword)
            ));
            assert!(shelf.unlock(&h, &keys, id, pw, false).is_ok());
        }
        std::fs::remove_dir_all(&h.dir).ok();
    }

    #[test]
    fn a_change_made_elsewhere_is_never_written_over_silently() {
        let h = home();
        let keys = MemoryKeys::default();
        let mut shelf = Shelf::default();
        let (mut mine, mut safe) = shelf.create(&h, &keys, "Work").unwrap();
        let id = mine.id;
        let path = mine.path.clone();
        assert!(!mine.changed_on_disk());

        // Another computer saves the same safe (a synced folder).
        let theirs_safe = {
            let mut s = Safe::default();
            s.hosts.push(Host::new("theirs", "10.9.9.9", "ops"));
            s
        };
        let key = keys.get(id).unwrap();
        let header = Header {
            id,
            name: "Work".into(),
        };
        std::thread::sleep(std::time::Duration::from_millis(10));
        write_atomic(
            &path,
            &sealed::seal(&header, &theirs_safe, &key, None).unwrap(),
        )
        .unwrap();

        safe.hosts.push(Host::new("mine", "10.0.0.2", "me"));
        assert!(mine.changed_on_disk());
        assert!(matches!(mine.save(&safe), Err(SaveError::Changed)));
        // Reload takes theirs; then saving works again.
        safe = mine.reload().unwrap();
        assert_eq!(safe, theirs_safe);
        safe.hosts.push(Host::new("mine", "10.0.0.2", "me"));
        mine.save(&safe).unwrap();
        assert!(!mine.changed_on_disk());
        std::fs::remove_dir_all(&h.dir).ok();
    }

    #[test]
    fn a_safe_open_in_one_tero_is_busy_for_another() {
        let h = home();
        let keys = MemoryKeys::default();
        let mut shelf = Shelf::default();
        let (first, _) = shelf.create(&h, &keys, "Work").unwrap();
        let mut other = shelf.clone();
        assert!(matches!(
            other.open(&h, &keys, first.id),
            Err(OpenError::Busy)
        ));
        let id = first.id;
        drop(first);
        let reopened = other.open(&h, &keys, id);
        assert!(reopened.is_ok(), "{:?}", reopened.err());
        std::fs::remove_dir_all(&h.dir).ok();
    }

    #[test]
    fn a_safe_with_a_password_opens_on_a_computer_without_its_key() {
        let h = home();
        let here = MemoryKeys::default();
        let mut shelf = Shelf::default();
        let (mut s, mut contents) = shelf.create(&h, &here, "Shared").unwrap();
        contents.hosts.push(Host::new("web", "10.0.0.1", "deploy"));
        let lock = s.password_lock()("s3cret pass").unwrap();
        s.set_password(Some(lock), &contents).unwrap();
        let (id, path) = (s.id, s.path.clone());
        drop(s);

        // Another computer: the file arrives, no key.
        let there = MemoryKeys::default();
        let mut theirs = Shelf::default();
        assert_eq!(theirs.add_file(&path).unwrap(), id);
        assert!(theirs.add_file(&path).is_err(), "listed once");
        assert!(matches!(
            theirs.open(&h, &there, id),
            Err(OpenError::NeedsPassword)
        ));
        assert!(matches!(
            theirs.unlock(&h, &there, id, "wrong", true),
            Err(OpenError::WrongPassword)
        ));
        let opened = theirs.unlock(&h, &there, id, "s3cret pass", true).unwrap();
        assert_eq!(opened.1.hosts.len(), 1);
        drop(opened);
        // Remembered: no password the second time.
        assert!(theirs.open(&h, &there, id).is_ok());
        std::fs::remove_dir_all(&h.dir).ok();
    }

    #[test]
    fn renaming_and_removing_keep_the_file_safe() {
        let h = home();
        let keys = MemoryKeys::default();
        let mut shelf = Shelf::default();
        drop(shelf.create(&h, &keys, FIRST_SAFE).unwrap());
        let (mut work, contents) = shelf.create(&h, &keys, "Work").unwrap();
        let id = work.id;
        shelf
            .rename(id, "  Clients ", Some((&mut work, &contents)))
            .unwrap();
        assert_eq!(shelf.entry(id).unwrap().name, "Clients");
        let bytes = std::fs::read(&work.path).unwrap();
        assert_eq!(sealed::peek(&bytes).unwrap().0.name, "Clients");
        assert!(shelf.rename(id, " ", None).is_err());
        drop(work);

        let kept = shelf.remove(&h, id).unwrap();
        assert!(kept.starts_with(h.safes().join(REMOVED)) && kept.exists());
        assert!(shelf.entry(id).is_none());
        assert_eq!(shelf.safes.len(), 1);
        std::fs::remove_dir_all(&h.dir).ok();
    }

    #[test]
    fn file_names_follow_the_safe_name_and_never_collide() {
        assert_eq!(slug("Work · Clients"), "work-clients");
        assert_eq!(slug("···"), "safe");
        let h = home();
        let keys = MemoryKeys::default();
        let mut shelf = Shelf::default();
        let (a, _) = shelf.create(&h, &keys, "Work").unwrap();
        let (b, _) = shelf.create(&h, &keys, "work").unwrap();
        assert_ne!(a.path, b.path);
        assert!(shelf.create(&h, &keys, "  ").is_err());
        std::fs::remove_dir_all(&h.dir).ok();
    }
}

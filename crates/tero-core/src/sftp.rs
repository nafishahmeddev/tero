//! SFTP file operations on top of a [`Connection`].
//!
//! [`Sftp`] is a cheap, cloneable handle that can be shared between UI tasks.
//! Remote paths are always POSIX (`/`-separated); local paths use [`Path`].
use crate::client::Connection;
use anyhow::{Context, Result, bail};
use russh_sftp::client::SftpSession;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;
use tokio::fs;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const CHUNK: usize = 64 * 1024;

/// One directory entry, local or remote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub kind: Kind,
    pub size: u64,
    /// Seconds since the Unix epoch.
    pub modified: Option<u64>,
    /// Unix mode bits, when known.
    pub permissions: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Dir,
    File,
    Symlink,
}

impl Entry {
    pub fn is_dir(&self) -> bool {
        self.kind == Kind::Dir
    }

    /// Hidden by Unix convention.
    pub fn is_hidden(&self) -> bool {
        self.name.starts_with('.')
    }
}

/// Folders first, then case-insensitive by name.
pub fn sort(entries: &mut [Entry]) {
    entries.sort_by(|a, b| {
        b.is_dir()
            .cmp(&a.is_dir())
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
}

/// Join a POSIX remote directory and a name.
pub fn join(dir: &str, name: &str) -> String {
    if dir.ends_with('/') {
        format!("{dir}{name}")
    } else {
        format!("{dir}/{name}")
    }
}

/// The parent of a POSIX remote path; `None` at the root.
pub fn parent(path: &str) -> Option<String> {
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() {
        return None;
    }
    match trimmed.rfind('/') {
        Some(0) => Some("/".into()),
        Some(i) => Some(trimmed[..i].into()),
        None => None,
    }
}

/// An open SFTP subsystem.
#[derive(Clone)]
pub struct Sftp {
    session: Arc<SftpSession>,
}

impl std::fmt::Debug for Sftp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Sftp")
    }
}

impl Connection {
    /// Open an SFTP session on its own channel.
    pub async fn sftp(&self) -> Result<Sftp> {
        let ch = self.handle.channel_open_session().await?;
        ch.request_subsystem(true, "sftp").await?;
        let session = SftpSession::new(ch.into_stream())
            .await
            .context("server refused the SFTP subsystem")?;
        Ok(Sftp {
            session: Arc::new(session),
        })
    }
}

impl Sftp {
    /// The low-level session, for operations not wrapped here.
    pub fn session(&self) -> &SftpSession {
        &self.session
    }

    /// The login directory, as an absolute path.
    pub async fn home(&self) -> Result<String> {
        Ok(self.session.canonicalize(".").await?)
    }

    /// List a directory, sorted with [`sort`]. `.` and `..` are left out.
    pub async fn list(&self, path: &str) -> Result<Vec<Entry>> {
        let mut out: Vec<Entry> = self
            .session
            .read_dir(path)
            .await
            .with_context(|| format!("cannot list {path}"))?
            .filter(|e| !matches!(e.file_name().as_str(), "." | ".."))
            .map(|e| {
                let m = e.metadata();
                let ft = m.file_type();
                Entry {
                    name: e.file_name(),
                    kind: if ft.is_dir() {
                        Kind::Dir
                    } else if ft.is_symlink() {
                        Kind::Symlink
                    } else {
                        Kind::File
                    },
                    size: m.size.unwrap_or(0),
                    modified: m.mtime.map(u64::from),
                    permissions: m.permissions,
                }
            })
            .collect();
        sort(&mut out);
        Ok(out)
    }

    pub async fn mkdir(&self, path: &str) -> Result<()> {
        self.session
            .create_dir(path)
            .await
            .with_context(|| format!("cannot create {path}"))
    }

    pub async fn rename(&self, from: &str, to: &str) -> Result<()> {
        self.session
            .rename(from, to)
            .await
            .with_context(|| format!("cannot rename {from}"))
    }

    /// Delete a file, or a directory and everything in it.
    pub async fn remove(&self, path: &str) -> Result<()> {
        let meta = self.session.symlink_metadata(path).await?;
        if !meta.file_type().is_dir() {
            return Ok(self.session.remove_file(path).await?);
        }
        // Depth-first without recursion: collect, then delete deepest first.
        let mut dirs = vec![path.to_string()];
        let mut i = 0;
        while i < dirs.len() {
            let dir = dirs[i].clone();
            for e in self.list(&dir).await? {
                let p = join(&dir, &e.name);
                if e.is_dir() {
                    dirs.push(p);
                } else {
                    self.session.remove_file(&p).await?;
                }
            }
            i += 1;
        }
        for dir in dirs.iter().rev() {
            self.session
                .remove_dir(dir.as_str())
                .await
                .with_context(|| format!("cannot remove {dir}"))?;
        }
        Ok(())
    }

    /// Total bytes under a remote path (a file's own size for files).
    pub async fn remote_size(&self, path: &str) -> Result<u64> {
        let meta = self.session.metadata(path).await?;
        if !meta.file_type().is_dir() {
            return Ok(meta.size.unwrap_or(0));
        }
        let mut total = 0;
        let mut stack = vec![path.to_string()];
        while let Some(dir) = stack.pop() {
            for e in self.list(&dir).await? {
                match e.kind {
                    Kind::Dir => stack.push(join(&dir, &e.name)),
                    _ => total += e.size,
                }
            }
        }
        Ok(total)
    }

    /// Copy a remote file or directory into `local` (the destination path
    /// itself, not its parent). `progress` receives bytes as they arrive.
    pub async fn download(
        &self,
        remote: &str,
        local: &Path,
        progress: &(dyn Fn(u64) + Send + Sync),
    ) -> Result<()> {
        let meta = self.session.metadata(remote).await?;
        if !meta.file_type().is_dir() {
            return self.download_file(remote, local, progress).await;
        }
        let mut stack = vec![(remote.to_string(), local.to_path_buf())];
        while let Some((rdir, ldir)) = stack.pop() {
            fs::create_dir_all(&ldir)
                .await
                .with_context(|| format!("cannot create {}", ldir.display()))?;
            for e in self.list(&rdir).await? {
                let (r, l) = (join(&rdir, &e.name), ldir.join(&e.name));
                match e.kind {
                    Kind::Dir => stack.push((r, l)),
                    Kind::File => self.download_file(&r, &l, progress).await?,
                    Kind::Symlink => {}
                }
            }
        }
        Ok(())
    }

    async fn download_file(
        &self,
        remote: &str,
        local: &Path,
        progress: &(dyn Fn(u64) + Send + Sync),
    ) -> Result<()> {
        let mut src = self
            .session
            .open(remote)
            .await
            .with_context(|| format!("cannot open {remote}"))?;
        let mut dst = fs::File::create(local)
            .await
            .with_context(|| format!("cannot write {}", local.display()))?;
        let mut buf = vec![0; CHUNK];
        loop {
            let n = src.read(&mut buf).await?;
            if n == 0 {
                break;
            }
            dst.write_all(&buf[..n]).await?;
            progress(n as u64);
        }
        dst.flush().await?;
        Ok(())
    }

    /// Copy a local file or directory to `remote` (the destination path
    /// itself, not its parent). `progress` receives bytes as they are sent.
    pub async fn upload(
        &self,
        local: &Path,
        remote: &str,
        progress: &(dyn Fn(u64) + Send + Sync),
    ) -> Result<()> {
        if !fs::metadata(local).await?.is_dir() {
            return self.upload_file(local, remote, progress).await;
        }
        let mut stack = vec![(local.to_path_buf(), remote.to_string())];
        while let Some((ldir, rdir)) = stack.pop() {
            if !self.session.try_exists(rdir.as_str()).await? {
                self.mkdir(&rdir).await?;
            }
            for e in list_local(&ldir).await? {
                let (l, r) = (ldir.join(&e.name), join(&rdir, &e.name));
                match e.kind {
                    Kind::Dir => stack.push((l, r)),
                    Kind::File => self.upload_file(&l, &r, progress).await?,
                    Kind::Symlink => {}
                }
            }
        }
        Ok(())
    }

    async fn upload_file(
        &self,
        local: &Path,
        remote: &str,
        progress: &(dyn Fn(u64) + Send + Sync),
    ) -> Result<()> {
        let mut src = fs::File::open(local)
            .await
            .with_context(|| format!("cannot read {}", local.display()))?;
        let mut dst = self
            .session
            .create(remote)
            .await
            .with_context(|| format!("cannot write {remote}"))?;
        let mut buf = vec![0; CHUNK];
        loop {
            let n = src.read(&mut buf).await?;
            if n == 0 {
                break;
            }
            dst.write_all(&buf[..n]).await?;
            progress(n as u64);
        }
        dst.shutdown().await?;
        Ok(())
    }
}

/// List a local directory, sorted with [`sort`]. Symlinks are followed for
/// the kind, so a link to a folder can be opened like one.
pub async fn list_local(path: &Path) -> Result<Vec<Entry>> {
    let mut rd = fs::read_dir(path)
        .await
        .with_context(|| format!("cannot list {}", path.display()))?;
    let mut out = Vec::new();
    while let Some(e) = rd.next_entry().await? {
        let Ok(meta) = fs::metadata(e.path()).await else {
            continue; // dangling link or no permission
        };
        out.push(Entry {
            name: e.file_name().to_string_lossy().into_owned(),
            kind: if meta.is_dir() { Kind::Dir } else { Kind::File },
            size: meta.len(),
            modified: meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
                .map(|d| d.as_secs()),
            permissions: mode(&meta),
        });
    }
    sort(&mut out);
    Ok(out)
}

/// Total bytes under a local path.
pub async fn local_size(path: &Path) -> Result<u64> {
    let meta = fs::metadata(path).await?;
    if !meta.is_dir() {
        return Ok(meta.len());
    }
    let mut total = 0;
    let mut stack: Vec<PathBuf> = vec![path.into()];
    while let Some(dir) = stack.pop() {
        for e in list_local(&dir).await? {
            match e.kind {
                Kind::Dir => stack.push(dir.join(&e.name)),
                _ => total += e.size,
            }
        }
    }
    Ok(total)
}

/// Pick a name in `taken` that doesn't collide: `a.txt`, `a (1).txt`, ...
/// A tar archive keeps its two extensions together: `r (1).tar.gz`.
pub fn unique_name(name: &str, taken: &[Entry]) -> Result<String> {
    let exists = |n: &str| taken.iter().any(|e| e.name == n);
    if !exists(name) {
        return Ok(name.into());
    }
    let (stem, ext) = split_extension(name);
    for i in 1..1000 {
        let candidate = format!("{stem} ({i}){ext}");
        if !exists(&candidate) {
            return Ok(candidate);
        }
    }
    bail!("too many copies of {name}")
}

/// `name` as stem and extension (with its dot). A leading dot is part of
/// the stem (`.bashrc`), and `.tar` before the last extension belongs to
/// it (`release.tar.gz`).
fn split_extension(name: &str) -> (&str, &str) {
    let Some(i) = name.rfind('.').filter(|&i| i > 0) else {
        return (name, "");
    };
    let stem = &name[..i];
    let tar = stem
        .len()
        .checked_sub(".tar".len())
        .filter(|&t| t > 0 && stem.is_char_boundary(t) && stem[t..].eq_ignore_ascii_case(".tar"));
    match tar {
        Some(t) => (&name[..t], &name[t..]),
        None => (stem, &name[i..]),
    }
}

#[cfg(unix)]
fn mode(meta: &std::fs::Metadata) -> Option<u32> {
    use std::os::unix::fs::PermissionsExt;
    Some(meta.permissions().mode())
}

#[cfg(not(unix))]
fn mode(_: &std::fs::Metadata) -> Option<u32> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_paths() {
        assert_eq!(join("/", "etc"), "/etc");
        assert_eq!(join("/home/a", "b"), "/home/a/b");
        assert_eq!(parent("/home/a"), Some("/home".into()));
        assert_eq!(parent("/home"), Some("/".into()));
        assert_eq!(parent("/"), None);
    }

    #[test]
    fn unique_names() {
        let e = |n: &str| Entry {
            name: n.into(),
            kind: Kind::File,
            size: 0,
            modified: None,
            permissions: None,
        };
        let taken = [e("a.txt"), e("a (1).txt"), e("Makefile")];
        assert_eq!(unique_name("b.txt", &taken).unwrap(), "b.txt");
        assert_eq!(unique_name("a.txt", &taken).unwrap(), "a (2).txt");
        assert_eq!(unique_name("Makefile", &taken).unwrap(), "Makefile (1)");
        let archives = [e("release.tar.gz"), e("data.TAR.xz"), e(".tar.gz")];
        assert_eq!(
            unique_name("release.tar.gz", &archives).unwrap(),
            "release (1).tar.gz"
        );
        assert_eq!(
            unique_name("data.TAR.xz", &archives).unwrap(),
            "data (1).TAR.xz"
        );
        // A hidden file named like an archive keeps its leading dot.
        assert_eq!(unique_name(".tar.gz", &archives).unwrap(), ".tar (1).gz");
    }

    #[tokio::test]
    async fn local_listing_sorts_dirs_first() {
        let dir = std::env::temp_dir().join(format!("tero-ls-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(dir.join("zeta")).await.unwrap();
        fs::write(dir.join("alpha.txt"), b"12345").await.unwrap();
        let list = list_local(&dir).await.unwrap();
        assert_eq!(list[0].name, "zeta");
        assert!(list[0].is_dir());
        assert_eq!(list[1].size, 5);
        assert_eq!(local_size(&dir).await.unwrap(), 5);
        fs::remove_dir_all(&dir).await.unwrap();
    }
}

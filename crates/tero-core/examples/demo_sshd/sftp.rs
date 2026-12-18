//! The demo server's SFTP: a folder on this computer served as the
//! server's whole disk, so the file browser has something believable to
//! show. Paths are kept inside that folder; `..` never leaves it.
use russh_sftp::protocol::{
    Attrs, Data, File, FileAttributes, Handle, Name, OpenFlags, SftpHandle, Status, StatusCode,
    Version,
};
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Where a session starts, as `realpath(".")` reports it.
pub const HOME: &str = "/home/deploy";

/// Fill `root` with the demo server's files, unless it already has them.
pub fn seed(root: &Path) -> std::io::Result<()> {
    if root.join("home").exists() {
        return Ok(());
    }
    let now = SystemTime::now();
    let ago = |hours: u64| now - Duration::from_secs(hours * 3600);
    // (path, contents, hours ago); a trailing slash is a folder.
    let files: &[(&str, &str, u64)] = &[
        ("home/deploy/app/", "", 3),
        (
            "home/deploy/app/server.ts",
            "export const port = 8080;\n",
            3,
        ),
        ("home/deploy/app/routes/", "", 26),
        ("home/deploy/app/routes/hosts.ts", "export {};\n", 26),
        ("home/deploy/backups/", "", 50),
        (
            "home/deploy/backups/db-2026-12-15.sql",
            &"-- demo dump\n".repeat(4000),
            50,
        ),
        (
            "home/deploy/backups/db-2026-12-16.sql",
            &"-- demo dump\n".repeat(4200),
            26,
        ),
        ("home/deploy/logs/", "", 1),
        (
            "home/deploy/logs/app.log",
            &"GET /health 200 2ms\n".repeat(900),
            1,
        ),
        (
            "home/deploy/deploy.sh",
            "#!/bin/sh\nset -e\ndocker compose up -d\n",
            72,
        ),
        (
            "home/deploy/docker-compose.yml",
            "services:\n  app:\n    image: app:4.2\n",
            72,
        ),
        (
            "home/deploy/README.md",
            "# api\n\nDeployed with deploy.sh.\n",
            400,
        ),
        ("home/deploy/.env.example", "PORT=8080\n", 400),
        ("etc/", "", 900),
        ("etc/hostname", "api-prod-01\n", 900),
        ("etc/nginx/", "", 900),
        ("etc/nginx/nginx.conf", "events {}\n", 900),
        ("var/", "", 900),
        ("var/log/", "", 2),
        (
            "var/log/syslog",
            &"api-prod-01 systemd[1]: Started app.\n".repeat(300),
            2,
        ),
    ];
    for (path, body, hours) in files {
        let at = root.join(path.trim_end_matches('/'));
        if path.ends_with('/') {
            std::fs::create_dir_all(&at)?;
        } else {
            std::fs::write(&at, body)?;
            std::fs::File::options()
                .write(true)
                .open(&at)?
                .set_modified(ago(*hours))?;
        }
    }
    Ok(())
}

/// One SFTP session over the folder `root`.
pub struct Session {
    root: PathBuf,
    next: u64,
    files: HashMap<String, std::fs::File>,
    /// Open folders: the listing still to send, or `None` once sent.
    dirs: HashMap<String, Option<Vec<File>>>,
}

impl Session {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            next: 0,
            files: HashMap::new(),
            dirs: HashMap::new(),
        }
    }

    /// The server path `path` (absolute, or relative to [`HOME`]) with
    /// `.` and `..` resolved, never above `/`.
    fn normal(path: &str) -> String {
        let joined = if path.starts_with('/') {
            PathBuf::from(path)
        } else {
            Path::new(HOME).join(path)
        };
        let mut parts: Vec<String> = Vec::new();
        for c in joined.components() {
            match c {
                Component::Normal(p) => parts.push(p.to_string_lossy().into_owned()),
                Component::ParentDir => {
                    parts.pop();
                }
                _ => {}
            }
        }
        format!("/{}", parts.join("/"))
    }

    /// Where the server path `path` is on this computer.
    fn local(&self, path: &str) -> PathBuf {
        self.root.join(Self::normal(path).trim_start_matches('/'))
    }

    fn handle(&mut self) -> String {
        self.next += 1;
        self.next.to_string()
    }
}

fn attrs(meta: &std::fs::Metadata) -> FileAttributes {
    let mut a = FileAttributes::from(meta);
    a.user = Some("deploy".into());
    a.group = Some("deploy".into());
    a
}

fn ok(id: u32) -> Status {
    Status {
        id,
        status_code: StatusCode::Ok,
        error_message: "Ok".into(),
        language_tag: "en-US".into(),
    }
}

fn io(e: std::io::Error) -> StatusCode {
    match e.kind() {
        std::io::ErrorKind::NotFound => StatusCode::NoSuchFile,
        std::io::ErrorKind::PermissionDenied => StatusCode::PermissionDenied,
        _ => StatusCode::Failure,
    }
}

impl russh_sftp::server::Handler for Session {
    type Error = StatusCode;

    fn unimplemented(&self) -> Self::Error {
        StatusCode::OpUnsupported
    }

    async fn init(
        &mut self,
        _version: u32,
        _extensions: HashMap<String, String>,
    ) -> Result<Version, Self::Error> {
        Ok(Version::new())
    }

    async fn realpath(&mut self, id: u32, path: String) -> Result<Name, Self::Error> {
        Ok(Name {
            id,
            files: vec![File::dummy(Self::normal(&path))],
        })
    }

    async fn stat(&mut self, id: u32, path: String) -> Result<Attrs, Self::Error> {
        let meta = std::fs::metadata(self.local(&path)).map_err(io)?;
        Ok(Attrs {
            id,
            attrs: attrs(&meta),
        })
    }

    async fn lstat(&mut self, id: u32, path: String) -> Result<Attrs, Self::Error> {
        self.stat(id, path).await
    }

    async fn fstat(&mut self, id: u32, handle: SftpHandle) -> Result<Attrs, Self::Error> {
        let key = String::from_utf8_lossy(handle.as_bytes()).into_owned();
        let file = self.files.get(&key).ok_or(StatusCode::Failure)?;
        let meta = file.metadata().map_err(io)?;
        Ok(Attrs {
            id,
            attrs: attrs(&meta),
        })
    }

    async fn setstat(
        &mut self,
        id: u32,
        _path: String,
        _attrs: FileAttributes,
    ) -> Result<Status, Self::Error> {
        Ok(ok(id))
    }

    async fn fsetstat(
        &mut self,
        id: u32,
        _handle: SftpHandle,
        _attrs: FileAttributes,
    ) -> Result<Status, Self::Error> {
        Ok(ok(id))
    }

    async fn opendir(&mut self, id: u32, path: String) -> Result<Handle, Self::Error> {
        let dir = self.local(&path);
        let mut listing = Vec::new();
        for entry in std::fs::read_dir(&dir).map_err(io)?.flatten() {
            if let Ok(meta) = entry.metadata() {
                listing.push(File::new(
                    entry.file_name().to_string_lossy().into_owned(),
                    attrs(&meta),
                ));
            }
        }
        let key = self.handle();
        self.dirs.insert(key.clone(), Some(listing));
        Ok(Handle {
            id,
            handle: key.into(),
        })
    }

    async fn readdir(&mut self, id: u32, handle: SftpHandle) -> Result<Name, Self::Error> {
        let key = String::from_utf8_lossy(handle.as_bytes()).into_owned();
        match self.dirs.get_mut(&key).and_then(Option::take) {
            Some(files) => Ok(Name { id, files }),
            None => Err(StatusCode::Eof),
        }
    }

    async fn open(
        &mut self,
        id: u32,
        filename: String,
        flags: OpenFlags,
        _attrs: FileAttributes,
    ) -> Result<Handle, Self::Error> {
        let options: std::fs::OpenOptions = flags.into();
        let file = options.open(self.local(&filename)).map_err(io)?;
        let key = self.handle();
        self.files.insert(key.clone(), file);
        Ok(Handle {
            id,
            handle: key.into(),
        })
    }

    async fn read(
        &mut self,
        id: u32,
        handle: SftpHandle,
        offset: u64,
        len: u32,
    ) -> Result<Data, Self::Error> {
        let key = String::from_utf8_lossy(handle.as_bytes()).into_owned();
        let file = self.files.get_mut(&key).ok_or(StatusCode::Failure)?;
        file.seek(SeekFrom::Start(offset)).map_err(io)?;
        let mut data = vec![0; len as usize];
        let n = file.read(&mut data).map_err(io)?;
        if n == 0 {
            return Err(StatusCode::Eof);
        }
        data.truncate(n);
        Ok(Data { id, data })
    }

    async fn write(
        &mut self,
        id: u32,
        handle: SftpHandle,
        offset: u64,
        data: Vec<u8>,
    ) -> Result<Status, Self::Error> {
        let key = String::from_utf8_lossy(handle.as_bytes()).into_owned();
        let file = self.files.get_mut(&key).ok_or(StatusCode::Failure)?;
        file.seek(SeekFrom::Start(offset)).map_err(io)?;
        file.write_all(&data).map_err(io)?;
        Ok(ok(id))
    }

    async fn close(&mut self, id: u32, handle: SftpHandle) -> Result<Status, Self::Error> {
        let key = String::from_utf8_lossy(handle.as_bytes()).into_owned();
        self.files.remove(&key);
        self.dirs.remove(&key);
        Ok(ok(id))
    }

    async fn mkdir(
        &mut self,
        id: u32,
        path: String,
        _attrs: FileAttributes,
    ) -> Result<Status, Self::Error> {
        std::fs::create_dir(self.local(&path)).map_err(io)?;
        Ok(ok(id))
    }

    async fn rmdir(&mut self, id: u32, path: String) -> Result<Status, Self::Error> {
        std::fs::remove_dir(self.local(&path)).map_err(io)?;
        Ok(ok(id))
    }

    async fn remove(&mut self, id: u32, filename: String) -> Result<Status, Self::Error> {
        std::fs::remove_file(self.local(&filename)).map_err(io)?;
        Ok(ok(id))
    }

    async fn rename(
        &mut self,
        id: u32,
        oldpath: String,
        newpath: String,
    ) -> Result<Status, Self::Error> {
        std::fs::rename(self.local(&oldpath), self.local(&newpath)).map_err(io)?;
        Ok(ok(id))
    }
}

#[cfg(test)]
mod tests {
    use super::Session;

    #[test]
    fn paths_stay_inside_the_served_folder() {
        assert_eq!(Session::normal("."), "/home/deploy");
        assert_eq!(Session::normal("logs/../app"), "/home/deploy/app");
        assert_eq!(Session::normal("/../../etc"), "/etc");
        assert_eq!(Session::normal("../../../.."), "/");
    }
}

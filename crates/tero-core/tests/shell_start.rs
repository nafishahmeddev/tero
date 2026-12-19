//! How a server's shell is started, against in-process servers that take
//! the request each in their own way: one runs it in a real terminal with
//! bash, the others refuse it, fail at it, or answer with a program of
//! their own.
#![cfg(unix)]
use alacritty_terminal::event::WindowSize;
use alacritty_terminal::tty::{self, Options, Shell as Program};
use russh::ChannelId;
use russh::keys::PrivateKey;
use russh::keys::ssh_key::private::{Ed25519Keypair, KeypairData};
use russh::server::{Auth, Msg, Server as _, Session};
use std::fs::File;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tero_core::shell::{Reports, Shell, ShellEvent, ShellInput};
use tero_core::{Challenge, HostKeyDecision, HostKeyVerifier, PublicKey, Safe, model::*};

struct Trusting;

#[async_trait::async_trait]
impl HostKeyVerifier for Trusting {
    async fn confirm(&self, _: &str, _: u16, _: &PublicKey, _: HostKeyDecision) -> bool {
        true
    }

    async fn answer(&self, _: Challenge) -> Option<Vec<String>> {
        None
    }
}

/// A profile of its own, so learning the test key touches no real file.
fn isolate() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let dir = std::env::temp_dir().join(format!("tero-start-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // SAFETY: every test of this file comes here before it does
        // anything that reads the environment.
        unsafe { std::env::set_var(tero_core::home::HOME_VAR, &dir) };
    });
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// Runs what it is asked, as OpenSSH does.
    Runs,
    /// Doesn't run commands.
    Refuses,
    /// Tries, and its shell can't.
    Fails,
    /// Runs a program of its own, whatever is asked.
    Own,
}

struct Server {
    kind: Kind,
    home: PathBuf,
    pty: Option<File>,
}

impl russh::server::Server for Server {
    type Handler = Self;
    fn new_client(&mut self, _: Option<std::net::SocketAddr>) -> Self {
        Server {
            kind: self.kind,
            home: self.home.clone(),
            pty: None,
        }
    }
}

impl russh::server::Handler for Server {
    type Error = russh::Error;

    async fn auth_password(&mut self, _: &str, _: &str) -> Result<Auth, Self::Error> {
        Ok(Auth::Accept)
    }

    async fn channel_open_session(
        &mut self,
        _: russh::Channel<Msg>,
        reply: russh::server::ChannelOpenHandle,
        _: &mut Session,
    ) -> Result<(), Self::Error> {
        reply.accept().await;
        Ok(())
    }

    async fn shell_request(
        &mut self,
        channel: ChannelId,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        session.channel_success(channel)?;
        session.data(channel, b"plain$ ".to_vec())
    }

    async fn exec_request(
        &mut self,
        channel: ChannelId,
        command: &[u8],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        match self.kind {
            Kind::Refuses => return session.channel_failure(channel),
            Kind::Fails => {
                session.channel_success(channel)?;
                session.data(channel, b"exec: unknown command\r\n".to_vec())?;
                session.exit_status_request(channel, 1)?;
                return session.close(channel);
            }
            Kind::Own => {
                session.channel_success(channel)?;
                return session.data(channel, b"Menu: 1) status  2) leave\r\n".to_vec());
            }
            Kind::Runs => session.channel_success(channel)?,
        }
        let command = String::from_utf8(command.to_vec()).expect("text");
        let env = [
            ("SHELL", "/bin/bash"),
            ("HOME", self.home.to_str().expect("path")),
            ("TERM", "xterm-256color"),
        ];
        let options = Options {
            shell: Some(Program::new(
                "/bin/bash".to_owned(),
                vec!["-c".to_owned(), command],
            )),
            working_directory: Some(self.home.clone()),
            drain_on_exit: false,
            env: env.map(|(k, v)| (k.to_owned(), v.to_owned())).into(),
        };
        let size = WindowSize {
            num_lines: 24,
            num_cols: 80,
            cell_width: 1,
            cell_height: 1,
        };
        let pty = tty::new(&options, size, 0)?;
        let mut out = pty.file().try_clone()?;
        self.pty = Some(pty.file().try_clone()?);
        let handle = session.handle();
        let runtime = tokio::runtime::Handle::current();
        std::thread::spawn(move || {
            let mut buf = [0; 4096];
            loop {
                match out.read(&mut buf) {
                    Ok(n) if n > 0 => {
                        let sent = handle.data(channel, buf[..n].to_vec());
                        if runtime.block_on(sent).is_err() {
                            break;
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    _ => break,
                }
            }
            drop(pty);
            let _ = runtime.block_on(handle.close(channel));
        });
        Ok(())
    }

    async fn data(
        &mut self,
        _: ChannelId,
        data: &[u8],
        _: &mut Session,
    ) -> Result<(), Self::Error> {
        if let Some(pty) = &mut self.pty {
            pty.write_all(data)?;
        }
        Ok(())
    }
}

/// A shell from a server of `kind`, and the folder that is its home.
async fn shell(kind: Kind, reports: Reports) -> (tero_core::Connection, Shell, PathBuf) {
    isolate();
    let dir = std::env::temp_dir().join(format!(
        "tero-shell-start-{}-{}",
        std::process::id(),
        uuid::Uuid::new_v4()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(".bash_profile"), "PS1='web$ '\n").unwrap();
    let key = KeypairData::Ed25519(Ed25519Keypair::from_seed(&[9; 32]));
    let config = Arc::new(russh::server::Config {
        keys: vec![PrivateKey::new(key, "tero test").unwrap()],
        ..Default::default()
    });
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let mut host = Host::new("web", "127.0.0.1", "ops");
    host.port = listener.local_addr().unwrap().port();
    host.auth = tero_core::model::Auth::Password;
    let mut server = Server {
        kind,
        home: dir.clone(),
        pty: None,
    };
    tokio::spawn(async move {
        let _ = server.run_on_socket(config, &listener).await;
    });
    let mut secrets = Secrets::default();
    secrets.passwords.insert(host.id, "pw".into());
    let id = host.id;
    let safe = Safe {
        hosts: vec![host],
        ..Safe::default()
    };
    let conn = tero_core::connect(&safe, id, &secrets, Arc::new(Trusting))
        .await
        .unwrap();
    let shell = conn.open_shell("xterm", 80, 24, reports).await.unwrap();
    (conn, shell, dir)
}

/// What comes until `want` does, or ten seconds pass.
async fn until(s: &mut Shell, want: &str) -> String {
    let mut seen = String::new();
    let end = tokio::time::Instant::now() + Duration::from_secs(10);
    while !seen.contains(want) {
        match tokio::time::timeout_at(end, s.events.recv()).await {
            Ok(Some(ShellEvent::Output(b))) => seen.push_str(&String::from_utf8_lossy(&b)),
            _ => break,
        }
    }
    seen
}

fn typed(s: &Shell, text: &str) {
    s.input
        .send(ShellInput::Data(text.as_bytes().to_vec()))
        .unwrap();
}

#[tokio::test]
async fn bash_on_a_server_reports_its_commands_and_leaves_no_file() {
    let (_conn, mut s, dir) = shell(Kind::Runs, Reports::Commands).await;
    let start = until(&mut s, "\x1b]133;B").await;
    assert!(start.contains("\x1b]7;file://"), "{start:?}");
    assert!(start.contains("web$ "), "its own files are read: {start:?}");
    typed(&s, "ls /nope\n");
    let seen = until(&mut s, "\x1b]133;D").await;
    assert!(seen.contains("\x1b]133;C"), "{seen:?}");
    assert!(seen.contains("No such file"), "{seen:?}");
    assert!(!seen.contains("\x1b]133;D;0"), "{seen:?}");
    typed(&s, "true\n");
    let seen = until(&mut s, "\x1b]133;D").await;
    assert!(seen.contains("\x1b]133;D;0"), "{seen:?}");
    let mut left: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|f| f.unwrap().file_name().into_string().unwrap())
        .collect();
    left.sort();
    assert_eq!(left, [".bash_profile"]);
    typed(&s, "exit\n");
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn a_server_that_cant_gives_its_plain_shell_and_says_nothing_of_it() {
    for kind in [Kind::Refuses, Kind::Fails] {
        let (_conn, mut s, dir) = shell(kind, Reports::Commands).await;
        assert_eq!(until(&mut s, "$ ").await, "plain$ ");
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[tokio::test]
async fn a_program_of_the_servers_own_is_shown() {
    let (_conn, mut s, dir) = shell(Kind::Own, Reports::Commands).await;
    assert!(until(&mut s, "leave").await.starts_with("Menu: "));
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn nothing_is_asked_of_a_host_that_is_set_not_to_report() {
    let (_conn, mut s, dir) = shell(Kind::Own, Reports::Nothing).await;
    assert_eq!(until(&mut s, "$ ").await, "plain$ ");
    std::fs::remove_dir_all(dir).unwrap();
}

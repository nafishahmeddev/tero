//! A local SSH server with a scripted shell, for looking at Tero's session
//! screens without a real server: design review, screenshots, QA.
//!
//! ```text
//! cargo run -p tero-core --example demo_sshd -- [port] [--trust <profile>] [--files <dir>]
//! ```
//!
//! `--trust <profile>` writes the server's key to that Tero profile's
//! `known_hosts` first (see `scripts/demo-profile.sh`), so connecting
//! does not stop at the host-key prompt.
//!
//! Listens on 127.0.0.1 only. Accepts any key or password; user `otp`
//! then asks for a one-time code (424242), to show 2FA. The shell does
//! not run anything: it prints a login banner, echoes what is typed and
//! answers some commands with fixed, coloured output (`script.rs`). Asked
//! to, it reports its commands as Tero has a real shell do; user `plain`
//! gets a shell that doesn't. `uname`/os-release queries report Ubuntu.
//!
//! SFTP serves `--files <dir>` (default: `tero-demo-files` in the temp
//! folder) as the server's disk, seeded with a small demo tree; sessions
//! start in `/home/deploy`.
mod script;
mod sftp;

use russh::keys::ssh_key::private::{Ed25519Keypair, KeypairData};
use russh::keys::{PrivateKey, PublicKey};
use russh::server::{Auth, Msg, Server as _, Session};
use russh::{Channel, ChannelId};
use std::sync::Arc;

const BANNER: &str = "Welcome to Ubuntu 24.04.1 LTS (GNU/Linux 6.8.0-45-generic x86_64)\r\n\
\r\n\
  System load:  0.08               Processes:             142\r\n\
  Usage of /:   41.3% of 77.39GB   Users logged in:       1\r\n\
  Memory usage: 23%                IPv4 address for eth0: 10.0.4.12\r\n\
\r\n\
\x1b[1m3 updates\x1b[0m can be applied immediately.\r\n\
\r\n\
Last login: Tue Dec 16 21:04:11 2026 from 203.0.113.20\r\n";

const OS_RELEASE: &str =
    "Linux\nPRETTY_NAME=\"Ubuntu 24.04.1 LTS\"\nNAME=\"Ubuntu\"\nID=ubuntu\nID_LIKE=debian\n";

#[derive(Default)]
struct Demo {
    /// The folder SFTP serves as `/`.
    files: std::path::PathBuf,
    /// Session channels not yet claimed by a subsystem.
    channels: std::collections::HashMap<ChannelId, Channel<Msg>>,
    user: String,
    line: String,
    /// Channels running the scripted shell; forwarded channels are piped
    /// elsewhere and must not be echoed.
    shells: std::collections::HashSet<ChannelId>,
    /// The shell says where its commands begin and how they end.
    reports: bool,
}

/// The code user `otp` signs in with after the first factor.
const OTP: &str = "424242";

/// Any key or password is accepted; user `otp` still owes a code.
fn first_factor(user: &str) -> Auth {
    if user == "otp" {
        Auth::Reject {
            proceed_with_methods: Some(russh::MethodSet::from(
                &[russh::MethodKind::KeyboardInteractive][..],
            )),
            partial_success: true,
        }
    } else {
        Auth::Accept
    }
}

impl Demo {
    fn prompt(&self) -> String {
        let prompt = format!(
            "\x1b[1;32m{}@api-prod-01\x1b[0m:\x1b[1;34m~/app\x1b[0m$ ",
            self.user
        );
        if self.reports {
            format!("\x1b]7;file:///home/deploy/app\x07\x1b]133;A\x07{prompt}\x1b]133;B\x07")
        } else {
            prompt
        }
    }

    /// What the line typed prints, up to the next prompt.
    fn run(&mut self) -> String {
        let line = std::mem::take(&mut self.line);
        let (out, exit) = script::answer(&line);
        let ran = self.reports && !line.trim().is_empty();
        let (start, end) = if ran {
            ("\x1b]133;C\x07", format!("\x1b]133;D;{exit}\x07"))
        } else {
            ("", String::new())
        };
        format!("\r\n{start}{out}{end}{}", self.prompt())
    }
}

impl russh::server::Server for Demo {
    type Handler = Self;
    fn new_client(&mut self, _: Option<std::net::SocketAddr>) -> Self {
        Demo {
            files: self.files.clone(),
            ..Demo::default()
        }
    }
}

impl russh::server::Handler for Demo {
    type Error = russh::Error;

    async fn auth_publickey(
        &mut self,
        user: &str,
        _: russh::server::VerifiedPublicKey<'_>,
    ) -> Result<Auth, Self::Error> {
        self.user = user.into();
        Ok(first_factor(user))
    }

    async fn auth_password(&mut self, user: &str, _: &str) -> Result<Auth, Self::Error> {
        self.user = user.into();
        Ok(first_factor(user))
    }

    /// User `otp`: a one-time code after the key or password ([`OTP`]).
    async fn auth_keyboard_interactive<'a>(
        &'a mut self,
        user: &str,
        _: &str,
        response: Option<russh::server::Response<'a>>,
    ) -> Result<Auth, Self::Error> {
        if user != "otp" {
            return Ok(Auth::reject());
        }
        Ok(match response {
            None => Auth::Partial {
                name: "Two-factor".into(),
                instructions: "Open your authenticator app.".into(),
                prompts: vec![("Verification code: ".into(), false)].into(),
            },
            Some(mut r) => match r.next() {
                Some(code) if code.as_ref() == OTP.as_bytes() => Auth::Accept,
                _ => Auth::reject(),
            },
        })
    }

    async fn channel_open_session(
        &mut self,
        channel: Channel<Msg>,
        reply: russh::server::ChannelOpenHandle,
        _: &mut Session,
    ) -> Result<(), Self::Error> {
        self.channels.insert(channel.id(), channel);
        reply.accept().await;
        Ok(())
    }

    async fn subsystem_request(
        &mut self,
        channel: ChannelId,
        name: &str,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        match self.channels.remove(&channel) {
            Some(c) if name == "sftp" => {
                session.channel_success(channel)?;
                let files = sftp::Session::new(self.files.clone());
                russh_sftp::server::run(c.into_stream(), files).await;
            }
            _ => session.channel_failure(channel)?,
        }
        Ok(())
    }

    /// Jump hosts: open the onward connection and pipe it both ways.
    async fn channel_open_direct_tcpip(
        &mut self,
        channel: Channel<Msg>,
        host: &str,
        port: u32,
        _: &str,
        _: u32,
        reply: russh::server::ChannelOpenHandle,
        _: &mut Session,
    ) -> Result<(), Self::Error> {
        let target = format!("{host}:{port}");
        match tokio::net::TcpStream::connect(&target).await {
            Ok(mut tcp) => {
                reply.accept().await;
                tokio::spawn(async move {
                    let mut stream = channel.into_stream();
                    let _ = tokio::io::copy_bidirectional(&mut stream, &mut tcp).await;
                });
            }
            Err(_) => reply.reject(russh::ChannelOpenFailure::ConnectFailed).await,
        }
        Ok(())
    }

    async fn shell_request(
        &mut self,
        channel: ChannelId,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        session.channel_success(channel)?;
        self.shells.insert(channel);
        session.data(channel, format!("{BANNER}{}", self.prompt()).into_bytes())?;
        Ok(())
    }

    async fn exec_request(
        &mut self,
        channel: ChannelId,
        data: &[u8],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        let command = String::from_utf8_lossy(data);
        // Tero asking for a shell that reports its commands.
        if command.contains("133;T") {
            if self.user == "plain" {
                session.channel_failure(channel)?;
                return Ok(());
            }
            session.channel_success(channel)?;
            self.shells.insert(channel);
            self.reports = true;
            let first = format!("\x1b]133;T\x07{BANNER}{}", self.prompt());
            session.data(channel, first.into_bytes())?;
            return Ok(());
        }
        session.channel_success(channel)?;
        let (out, exit) = if command.starts_with("uname") {
            (OS_RELEASE.to_string(), 0)
        } else {
            script::answer(&command)
        };
        session.data(channel, out.into_bytes())?;
        session.exit_status_request(channel, exit)?;
        session.eof(channel)?;
        session.close(channel)?;
        Ok(())
    }

    async fn data(
        &mut self,
        channel: ChannelId,
        data: &[u8],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        if !self.shells.contains(&channel) {
            return Ok(());
        }
        let mut out = String::new();
        for &b in data {
            match b {
                b'\r' | b'\n' => {
                    out.push_str(&self.run());
                }
                0x7f | 0x08 => {
                    if self.line.pop().is_some() {
                        out.push_str("\x08 \x08");
                    }
                }
                0x03 => {
                    out.push_str("^C\r\n");
                    out.push_str(&self.prompt());
                    self.line.clear();
                }
                0x20..=0x7e => {
                    self.line.push(b as char);
                    out.push(b as char);
                }
                _ => {}
            }
        }
        session.data(channel, out.into_bytes())?;
        Ok(())
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let port: u16 = args.iter().find_map(|a| a.parse().ok()).unwrap_or(2222);
    let trust = args
        .iter()
        .position(|a| a == "--trust")
        .and_then(|i| args.get(i + 1));
    // A fixed host key, so the demo host's fingerprint stays the same
    // between runs (Tero remembers it like any other host's).
    let key = PrivateKey::new(
        KeypairData::Ed25519(Ed25519Keypair::from_seed(&[7; 32])),
        "tero demo",
    )?;
    let public = PublicKey::from(&key);
    let fingerprint = public.fingerprint(Default::default());
    if let Some(profile) = trust {
        let line = format!("[127.0.0.1]:{port} {}\n", public.to_openssh()?);
        let path = std::path::Path::new(profile).join("known_hosts");
        let known = std::fs::read_to_string(&path).unwrap_or_default();
        if !known.contains(line.trim_end()) {
            std::fs::write(&path, known + &line)?;
        }
    }
    let files = args
        .iter()
        .position(|a| a == "--files")
        .and_then(|i| args.get(i + 1))
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("tero-demo-files"));
    sftp::seed(&files)?;
    let config = Arc::new(russh::server::Config {
        keys: vec![key],
        auth_rejection_time: std::time::Duration::from_millis(0),
        ..Default::default()
    });
    println!("demo sshd on 127.0.0.1:{port} ({fingerprint})");
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    let mut demo = Demo {
        files,
        ..Demo::default()
    };
    demo.run_on_socket(config, &listener).await?;
    Ok(())
}

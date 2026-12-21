//! How a shell ends, against in-process servers that each end it their
//! own way: an exit status, a signal, a bare close, a disconnect with
//! words, and a connection cut under it. Only the last two are a lost
//! connection, the one kind Tero tries again.
use russh::keys::PrivateKey;
use russh::keys::ssh_key::private::{Ed25519Keypair, KeypairData};
use russh::server::{Auth, Msg, Server as _, Session};
use russh::{ChannelId, Sig};
use std::sync::Arc;
use std::time::Duration;
use tero_core::shell::{Ending, Reports, Shell, ShellEvent, ShellInput};
use tero_core::{Challenge, HostKeyDecision, HostKeyVerifier, Lost, PublicKey, Safe, model::*};
use tokio::io::AsyncWriteExt;
use tokio::net::{TcpListener, TcpStream};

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
        let dir = std::env::temp_dir().join(format!("tero-endings-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // SAFETY: every test of this file comes here before it does
        // anything that reads the environment.
        unsafe { std::env::set_var(tero_core::home::HOME_VAR, &dir) };
    });
}

/// How the server ends the shell, once it is asked for one.
#[derive(Clone, Copy, PartialEq)]
enum Ends {
    Exits,
    Signals,
    Closes,
    Disconnects,
    /// Keeps it open: the test cuts the connection.
    Stays,
}

#[derive(Clone, Copy)]
struct Server(Ends);

impl russh::server::Server for Server {
    type Handler = Self;
    fn new_client(&mut self, _: Option<std::net::SocketAddr>) -> Self {
        *self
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
        session.data(channel, b"web$ ".to_vec())?;
        match self.0 {
            Ends::Exits => {
                session.exit_status_request(channel, 3)?;
                session.close(channel)
            }
            Ends::Signals => {
                session.exit_signal_request(channel, Sig::TERM, false, "", "")?;
                session.close(channel)
            }
            Ends::Closes => session.close(channel),
            Ends::Disconnects => {
                let handle = session.handle();
                tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    let _ = handle
                        .disconnect(
                            russh::Disconnect::ByApplication,
                            "going down".into(),
                            "en".into(),
                        )
                        .await;
                });
                Ok(())
            }
            Ends::Stays => Ok(()),
        }
    }
}

/// Bytes passed both ways between a client and `to`, until the returned
/// sender is told to cut every connection.
async fn cuttable(to: u16) -> (u16, tokio::sync::watch::Sender<bool>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let (cut, watch) = tokio::sync::watch::channel(false);
    tokio::spawn(async move {
        while let Ok((mut client, _)) = listener.accept().await {
            let mut watch = watch.clone();
            tokio::spawn(async move {
                let Ok(mut server) = TcpStream::connect(("127.0.0.1", to)).await else {
                    return;
                };
                tokio::select! {
                    _ = tokio::io::copy_bidirectional(&mut client, &mut server) => {}
                    _ = watch.changed() => {
                        let _ = client.shutdown().await;
                    }
                }
            });
        }
    });
    (port, cut)
}

/// A shell from a server that ends it as `ends`, reached through a
/// connection the test can cut.
async fn shell(
    ends: Ends,
) -> (
    tero_core::Connection,
    Shell,
    tokio::sync::watch::Sender<bool>,
) {
    isolate();
    let key = KeypairData::Ed25519(Ed25519Keypair::from_seed(&[7; 32]));
    let config = Arc::new(russh::server::Config {
        keys: vec![PrivateKey::new(key, "tero test").unwrap()],
        ..Default::default()
    });
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let server_port = listener.local_addr().unwrap().port();
    let mut server = Server(ends);
    tokio::spawn(async move {
        let _ = server.run_on_socket(config, &listener).await;
    });
    let (port, cut) = cuttable(server_port).await;
    let mut host = Host::new("web", "127.0.0.1", "ops");
    host.port = port;
    host.auth = tero_core::model::Auth::Password;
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
    let shell = conn
        .open_shell("xterm", 80, 24, Reports::Nothing)
        .await
        .unwrap();
    (conn, shell, cut)
}

/// How the shell ended, within ten seconds.
async fn ending(s: &mut Shell) -> Option<Ending> {
    let end = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        match tokio::time::timeout_at(end, s.events.recv()).await {
            Ok(Some(ShellEvent::Ended(e))) => return Some(e),
            Ok(Some(ShellEvent::Output(_))) => {}
            _ => return None,
        }
    }
}

#[tokio::test]
async fn an_exit_status_is_an_exit() {
    let (_c, mut s, _cut) = shell(Ends::Exits).await;
    assert_eq!(ending(&mut s).await, Some(Ending::Exited(3)));
}

#[tokio::test]
async fn a_signal_is_named() {
    let (_c, mut s, _cut) = shell(Ends::Signals).await;
    assert_eq!(ending(&mut s).await, Some(Ending::Signal("TERM".into())));
}

#[tokio::test]
async fn a_close_with_the_connection_up_is_a_bare_close() {
    let (_c, mut s, _cut) = shell(Ends::Closes).await;
    assert_eq!(ending(&mut s).await, Some(Ending::ChannelClosed));
}

#[tokio::test]
async fn a_disconnect_is_lost_with_the_servers_words() {
    let (_c, mut s, _cut) = shell(Ends::Disconnects).await;
    assert_eq!(
        ending(&mut s).await,
        Some(Ending::Lost(Lost::ServerClosed("going down".into())))
    );
}

#[tokio::test]
async fn a_cut_connection_is_lost() {
    let (_c, mut s, cut) = shell(Ends::Stays).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    cut.send(true).unwrap();
    let e = ending(&mut s).await;
    assert!(matches!(e, Some(Ending::Lost(_))), "{e:?}");
}

#[tokio::test]
async fn closing_it_yourself_is_yours() {
    let (_c, mut s, _cut) = shell(Ends::Stays).await;
    s.input.send(ShellInput::Close).unwrap();
    assert_eq!(ending(&mut s).await, Some(Ending::ClosedByYou));
}

#[tokio::test]
async fn the_wake_check_hears_a_server_that_answers() {
    let (c, _s, cut) = shell(Ends::Stays).await;
    assert!(c.probe(Duration::from_secs(5)).await);
    cut.send(true).unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(!c.probe(Duration::from_secs(2)).await);
}

#[tokio::test]
async fn giving_up_after_sleep_ends_the_shell_as_lost_after_sleep() {
    let (c, mut s, _cut) = shell(Ends::Stays).await;
    c.give_up().await;
    assert_eq!(ending(&mut s).await, Some(Ending::Lost(Lost::Slept)));
}

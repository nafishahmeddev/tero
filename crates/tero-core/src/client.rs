use crate::known_hosts;
use crate::model::*;
use crate::safe::Safe;
use anyhow::{Context, Result, anyhow, bail};
use async_trait::async_trait;
use russh::Channel;
use russh::client::{self, Handle, KeyboardInteractiveAuthResponse, Msg};
use russh::keys::{self, PrivateKeyWithHashAlg, PublicKey, PublicKeyOrCertificate};
use russh::{MethodKind, MethodSet, client::AuthResult};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite};

/// What we know about the key a server presented.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostKeyDecision {
    /// Matches a known_hosts entry.
    Known,
    /// Never seen before (first connection).
    Unknown,
    /// DIFFERENT from the recorded key: possible MITM.
    Changed,
}

/// One question of a keyboard-interactive round ("Verification code:").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChallengePrompt {
    pub text: String,
    /// False for secrets: the answer is not shown as it is typed.
    pub echo: bool,
}

/// A round of keyboard-interactive sign-in (2FA codes, PAM prompts).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Challenge {
    /// The host being signed in to (its label).
    pub host: String,
    pub name: String,
    pub instructions: String,
    pub prompts: Vec<ChallengePrompt>,
}

/// The UI's side of connecting: "trust this host?" and the questions a
/// server asks while signing in.
#[async_trait]
pub trait HostKeyVerifier: Send + Sync {
    /// Return true to continue connecting. Only called for Unknown / Changed.
    async fn confirm(
        &self,
        host: &str,
        port: u16,
        key: &PublicKey,
        status: HostKeyDecision,
    ) -> bool;

    /// Answer one keyboard-interactive round, one answer per prompt in
    /// order; `None` cancels signing in. Without a UI nothing can be
    /// answered.
    async fn answer(&self, _challenge: Challenge) -> Option<Vec<String>> {
        None
    }
}

/// Trust-on-first-use: accept and remember new keys, refuse changed keys.
pub struct TofuVerifier;

#[async_trait]
impl HostKeyVerifier for TofuVerifier {
    async fn confirm(
        &self,
        host: &str,
        port: u16,
        key: &PublicKey,
        status: HostKeyDecision,
    ) -> bool {
        match status {
            HostKeyDecision::Known => true,
            HostKeyDecision::Unknown => {
                tracing::info!(host, port, fp = %key.fingerprint(Default::default()), "trusting new host key");
                true
            }
            HostKeyDecision::Changed => false,
        }
    }
}

fn classify(host: &str, port: u16, key: &PublicKey) -> HostKeyDecision {
    let files = [known_hosts::Source::Tero, known_hosts::Source::OpenSsh]
        .into_iter()
        .filter_map(|s| s.path().ok());
    for f in files.filter(|f| f.exists()) {
        match keys::check_known_hosts_path(host, port, key, &f) {
            Ok(true) => return HostKeyDecision::Known,
            Ok(false) => {}
            Err(keys::Error::KeyChanged { .. }) => return HostKeyDecision::Changed,
            Err(e) => tracing::warn!("known_hosts {}: {e}", f.display()),
        }
    }
    HostKeyDecision::Unknown
}

/// Where remote-forwarded (`-R`) connections should be sent locally.
pub(crate) type RemoteForwards = Arc<Mutex<HashMap<u32, (String, u16)>>>;

pub struct Handler {
    host: String,
    port: u16,
    verifier: Arc<dyn HostKeyVerifier>,
    remote_forwards: RemoteForwards,
    gone: Gone,
}

/// Why a connection ended, once it has: set by the handler as russh
/// reports it, read by the shell when its channel stops.
pub(crate) type Gone = Arc<Mutex<Option<Lost>>>;

/// How a connection was lost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lost {
    /// Keepalives went unanswered.
    NoAnswer,
    /// The computer woke from sleep and the server didn't answer.
    Slept,
    /// The server said it was closing the connection, with its words.
    ServerClosed(String),
    /// The network failed under it, with the error's words.
    Network(String),
}

impl Lost {
    /// For the connection log and the session's facts: "no answer to
    /// keepalive".
    pub fn words(&self) -> String {
        match self {
            Lost::NoAnswer => "no answer to keepalive".into(),
            Lost::Slept => "no answer after sleep".into(),
            Lost::ServerClosed(m) if m.trim().is_empty() => "the server disconnected".into(),
            Lost::ServerClosed(m) => format!("the server disconnected: {}", m.trim()),
            Lost::Network(_) => "network error".into(),
        }
    }

    fn from_error(e: &anyhow::Error) -> Self {
        match e.downcast_ref::<russh::Error>() {
            Some(russh::Error::KeepaliveTimeout | russh::Error::InactivityTimeout) => {
                Lost::NoAnswer
            }
            _ => Lost::Network(format!("{e:#}")),
        }
    }
}

impl client::Handler for Handler {
    type Error = anyhow::Error;

    async fn disconnected(&mut self, reason: client::DisconnectReason<Self::Error>) -> Result<()> {
        let (lost, result) = match reason {
            client::DisconnectReason::ReceivedDisconnect(info) => {
                (Lost::ServerClosed(info.message), Ok(()))
            }
            client::DisconnectReason::Error(e) => (Lost::from_error(&e), Err(e)),
        };
        self.gone
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_or_insert(lost);
        result
    }

    async fn check_server_key(&mut self, server_key: &PublicKeyOrCertificate) -> Result<bool> {
        let key: PublicKey = match server_key {
            PublicKeyOrCertificate::PublicKey { key, .. } => key.clone(),
            PublicKeyOrCertificate::Certificate(c) => PublicKey::from(c.public_key().clone()),
        };
        let status = classify(&self.host, self.port, &key);
        if status == HostKeyDecision::Known {
            return Ok(true);
        }
        let ok = self
            .verifier
            .confirm(&self.host, self.port, &key, status)
            .await;
        if ok && status == HostKeyDecision::Unknown {
            let path = known_hosts::Source::Tero.path()?;
            if let Some(d) = path.parent() {
                std::fs::create_dir_all(d)?;
            }
            keys::known_hosts::learn_known_hosts_path(&self.host, self.port, &key, &path)?;
        }
        Ok(ok)
    }

    async fn server_channel_open_forwarded_tcpip(
        &mut self,
        channel: Channel<Msg>,
        _connected_address: &str,
        connected_port: u32,
        _originator_address: &str,
        _originator_port: u32,
        reply: client::ChannelOpenHandle,
        _session: &mut client::Session,
    ) -> Result<()> {
        let target = self
            .remote_forwards
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&connected_port)
            .cloned();
        let Some((lhost, lport)) = target else {
            tracing::warn!(connected_port, "unexpected forwarded connection");
            return Ok(());
        };
        reply.accept().await;
        tokio::spawn(async move {
            match tokio::net::TcpStream::connect((lhost.as_str(), lport)).await {
                Ok(mut local) => {
                    let mut remote = channel.into_stream();
                    let _ = tokio::io::copy_bidirectional(&mut local, &mut remote).await;
                }
                Err(e) => tracing::warn!("remote forward -> {lhost}:{lport} failed: {e}"),
            }
        });
        Ok(())
    }
}

/// Errors the UI should react to (e.g. by prompting).
#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error("password required for {0}")]
    NeedPassword(uuid::Uuid),
    #[error("passphrase required for key {0}")]
    NeedPassphrase(uuid::Uuid),
    #[error("authentication failed for {user}@{host}")]
    Rejected { user: String, host: String },
    #[error("signing in to {0} was cancelled")]
    Cancelled(String),
}

/// A live, authenticated SSH connection (possibly through jump hosts).
pub struct Connection {
    pub host: Host,
    pub(crate) handle: Arc<Handle<Handler>>,
    pub(crate) remote_forwards: RemoteForwards,
    pub(crate) gone: Gone,
    /// Earlier hops kept alive for as long as this connection lives.
    _hops: Vec<Handle<Handler>>,
}

impl Connection {
    pub fn handle(&self) -> &Handle<Handler> {
        &self.handle
    }

    pub async fn exec(&self, command: &str) -> Result<(Option<u32>, Vec<u8>)> {
        let mut ch = self.handle.channel_open_session().await?;
        ch.exec(true, command).await?;
        let mut out = Vec::new();
        let mut code = None;
        while let Some(msg) = ch.wait().await {
            match msg {
                russh::ChannelMsg::Data { data } => out.extend_from_slice(&data),
                russh::ChannelMsg::ExitStatus { exit_status } => code = Some(exit_status),
                _ => {}
            }
        }
        Ok((code, out))
    }

    /// Whether the server still answers within `within`: a channel is
    /// opened, which needs its reply, and closed at once. The wake check:
    /// a path that died while the computer slept says nothing until
    /// keepalives give up, minutes later.
    pub async fn probe(&self, within: Duration) -> bool {
        match tokio::time::timeout(within, self.handle.channel_open_session()).await {
            Ok(Ok(ch)) => {
                let _ = ch.close().await;
                true
            }
            _ => false,
        }
    }

    /// Mark the connection lost after sleep (the wake check failed) and
    /// close it, so its shell ends as [`Lost::Slept`].
    pub async fn give_up(&self) {
        self.gone
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_or_insert(Lost::Slept);
        let _ = self
            .handle
            .disconnect(russh::Disconnect::ByApplication, "no answer", "en")
            .await;
    }

    pub async fn disconnect(&self) -> Result<()> {
        self.handle
            .disconnect(russh::Disconnect::ByApplication, "bye", "en")
            .await?;
        Ok(())
    }
}

fn config(h: &Host) -> Arc<client::Config> {
    Arc::new(client::Config {
        keepalive_interval: (h.keepalive_secs > 0).then(|| Duration::from_secs(h.keepalive_secs)),
        keepalive_max: 3,
        nodelay: true,
        ..Default::default()
    })
}

async fn handshake<S>(
    stream: S,
    host: &Host,
    safe: &Safe,
    secrets: &Secrets,
    verifier: Arc<dyn HostKeyVerifier>,
    report: &Report<'_>,
) -> Result<(Handle<Handler>, RemoteForwards, Gone)>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let rf: RemoteForwards = Default::default();
    let gone: Gone = Default::default();
    let handler = Handler {
        host: host.hostname.clone(),
        port: host.port,
        verifier: verifier.clone(),
        remote_forwards: rf.clone(),
        gone: gone.clone(),
    };
    report(Stage::Verify {
        host: host.label.clone(),
    });
    let mut handle = client::connect_stream(config(host), stream, handler)
        .await
        .with_context(|| format!("handshake with {}:{}", host.hostname, host.port))?;
    report(Stage::SignIn {
        host: host.label.clone(),
        user: host.username.clone(),
        method: match host.auth {
            Auth::Password => SignInMethod::Password,
            Auth::Key { .. } => SignInMethod::Key,
            Auth::Agent => SignInMethod::Agent,
        },
    });
    authenticate(&mut handle, host, safe, secrets, verifier.as_ref()).await?;
    Ok((handle, rf, gone))
}

async fn authenticate(
    handle: &mut Handle<Handler>,
    host: &Host,
    safe: &Safe,
    secrets: &Secrets,
    ui: &dyn HostKeyVerifier,
) -> Result<()> {
    let user = host.username.clone();
    let first = match &host.auth {
        Auth::Password => {
            let pw = secrets
                .passwords
                .get(&host.id)
                .ok_or(AuthError::NeedPassword(host.id))?;
            handle
                .authenticate_password(user.clone(), pw.clone())
                .await?
        }
        Auth::Key { identity } => {
            let id = safe.identity(*identity).context("identity not found")?;
            let pass = secrets.passphrases.get(&id.id).map(String::as_str);
            let key = match keys::load_secret_key(&id.private_key_path, pass) {
                Ok(k) => k,
                Err(keys::Error::KeyIsEncrypted) => bail!(AuthError::NeedPassphrase(id.id)),
                Err(e) => {
                    return Err(e).context(format!("loading {}", id.private_key_path.display()));
                }
            };
            let hash = handle.best_supported_rsa_hash().await?.flatten();
            let key = Arc::new(key);
            // A certificate beside the key (`<key>-cert.pub`, as OpenSSH
            // names it) goes first; a server that refuses it may still
            // take the plain key.
            let certified =
                match crate::keys::certificate_for(&id.private_key_path, key.public_key()) {
                    Some(cert) => Some(
                        handle
                            .authenticate_openssh_cert(
                                user.clone(),
                                PrivateKeyWithHashAlg::new(key.clone(), hash),
                                cert,
                            )
                            .await?,
                    ),
                    None => None,
                };
            match certified {
                Some(r) if accepted(&r) => r,
                _ => {
                    handle
                        .authenticate_publickey(user.clone(), PrivateKeyWithHashAlg::new(key, hash))
                        .await?
                }
            }
        }
        Auth::Agent => agent_auth(handle, &user).await?,
    };
    let ok = match first {
        AuthResult::Success => true,
        AuthResult::Failure {
            remaining_methods, ..
        } if offers_keyboard_interactive(&remaining_methods) => {
            keyboard_interactive(handle, host, ui).await?
        }
        AuthResult::Failure { .. } => false,
    };
    if !ok {
        bail!(AuthError::Rejected {
            user,
            host: host.hostname.clone()
        });
    }
    Ok(())
}

#[cfg(unix)]
async fn open_agent() -> Result<keys::agent::client::AgentClient<tokio::net::UnixStream>> {
    Ok(keys::agent::client::AgentClient::connect_env().await?)
}

#[cfg(windows)]
async fn open_agent()
-> Result<keys::agent::client::AgentClient<tokio::net::windows::named_pipe::NamedPipeClient>> {
    Ok(keys::agent::client::AgentClient::connect_named_pipe(r"\\.\pipe\openssh-ssh-agent").await?)
}

/// The server took this method, fully or as a first factor.
fn accepted(r: &AuthResult) -> bool {
    matches!(
        r,
        AuthResult::Success
            | AuthResult::Failure {
                partial_success: true,
                ..
            }
    )
}

/// Whether a server that did not (fully) accept the first method asks
/// for keyboard-interactive next: a second factor after a key or a
/// password (partial success), or the server's only way in (PAM).
fn offers_keyboard_interactive(remaining: &[MethodKind]) -> bool {
    remaining.contains(&MethodKind::KeyboardInteractive)
}

/// Rounds a server may ask before Tero gives up on it.
const MAX_ROUNDS: usize = 8;

/// Keyboard-interactive sign-in: each round's prompts go to the UI, its
/// answers back to the server. A round without prompts (a banner) is
/// answered empty, as OpenSSH does.
async fn keyboard_interactive(
    handle: &mut Handle<Handler>,
    host: &Host,
    ui: &dyn HostKeyVerifier,
) -> Result<bool> {
    let mut reply = handle
        .authenticate_keyboard_interactive_start(host.username.clone(), None)
        .await?;
    for _ in 0..MAX_ROUNDS {
        match reply {
            KeyboardInteractiveAuthResponse::Success => return Ok(true),
            KeyboardInteractiveAuthResponse::Failure { .. } => return Ok(false),
            KeyboardInteractiveAuthResponse::InfoRequest {
                name,
                instructions,
                prompts,
            } => {
                let answers = if prompts.is_empty() {
                    Vec::new()
                } else {
                    let challenge = Challenge {
                        host: host.label.clone(),
                        name,
                        instructions,
                        prompts: prompts
                            .into_iter()
                            .map(|p| ChallengePrompt {
                                text: p.prompt,
                                echo: p.echo,
                            })
                            .collect(),
                    };
                    ui.answer(challenge)
                        .await
                        .ok_or_else(|| AuthError::Cancelled(host.label.clone()))?
                };
                reply = handle
                    .authenticate_keyboard_interactive_respond(answers)
                    .await?;
            }
        }
    }
    Ok(false)
}

async fn agent_auth(handle: &mut Handle<Handler>, user: &str) -> Result<AuthResult> {
    let mut agent = open_agent().await.context("ssh-agent not available")?;
    let ids = agent.request_identities().await?;
    if ids.is_empty() {
        bail!("ssh-agent has no keys loaded");
    }
    let hash = handle.best_supported_rsa_hash().await?.flatten();
    let mut last = AuthResult::Failure {
        remaining_methods: MethodSet::empty(),
        partial_success: false,
    };
    // Certificates first (a server that trusts a CA wants those), then
    // plain keys; security keys (FIDO) sign through the agent like any
    // other key.
    let mut ids = ids;
    ids.sort_by_key(|id| !matches!(id, keys::agent::AgentIdentity::Certificate { .. }));
    for id in ids {
        let tried = match id {
            keys::agent::AgentIdentity::PublicKey { key, .. } => {
                handle
                    .authenticate_publickey_with(user, key, hash, &mut agent)
                    .await
            }
            keys::agent::AgentIdentity::Certificate { certificate, .. } => {
                handle
                    .authenticate_certificate_with(user, certificate, hash, &mut agent)
                    .await
            }
        };
        match tried {
            // Accepted, or accepted as a first factor: stop here.
            Ok(r) if accepted(&r) => return Ok(r),
            Ok(r) => last = r,
            Err(e) => tracing::debug!("agent key rejected: {e}"),
        }
    }
    Ok(last)
}

/// Connect to `target`, transparently hopping through its jump chain.
/// A step of [`connect_reporting`], reported as it starts. A connection
/// through jump hosts goes through all three for each hop in turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stage {
    /// Reaching the server: TCP, or a tunnel through the hop before it.
    Reach { host: String, via: Option<String> },
    /// Key exchange and the host-key check.
    Verify { host: String },
    /// Signing in.
    SignIn {
        host: String,
        user: String,
        method: SignInMethod,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignInMethod {
    Password,
    Key,
    Agent,
}

/// What [`connect_reporting`] tells about its progress.
pub type Report<'a> = dyn Fn(Stage) + Send + Sync + 'a;

/// Connect through the host's jump chain and sign in.
pub async fn connect(
    safe: &Safe,
    target: uuid::Uuid,
    secrets: &Secrets,
    verifier: Arc<dyn HostKeyVerifier>,
) -> Result<Connection> {
    connect_reporting(safe, target, secrets, verifier, &|_| {}).await
}

/// [`connect`], telling `report` each [`Stage`] as it starts.
pub async fn connect_reporting(
    safe: &Safe,
    target: uuid::Uuid,
    secrets: &Secrets,
    verifier: Arc<dyn HostKeyVerifier>,
    report: &Report<'_>,
) -> Result<Connection> {
    let chain = safe.chain(target)?;
    let mut hops: Vec<Handle<Handler>> = Vec::new();
    let mut last = None;
    for (i, h) in chain.iter().enumerate() {
        report(Stage::Reach {
            host: h.label.clone(),
            via: i.checked_sub(1).map(|p| chain[p].label.clone()),
        });
        let (handle, rf, gone) = if i == 0 {
            let tcp = tokio::net::TcpStream::connect((h.hostname.as_str(), h.port))
                .await
                .with_context(|| format!("connecting to {}:{}", h.hostname, h.port))?;
            handshake(tcp, h, safe, secrets, verifier.clone(), report).await?
        } else {
            let prev = hops.last().ok_or_else(|| anyhow!("no previous hop"))?;
            let ch = prev
                .channel_open_direct_tcpip(h.hostname.clone(), h.port as u32, "127.0.0.1", 0)
                .await
                .with_context(|| format!("jump to {}:{}", h.hostname, h.port))?;
            handshake(ch.into_stream(), h, safe, secrets, verifier.clone(), report).await?
        };
        if i + 1 == chain.len() {
            last = Some((h.clone(), handle, rf, gone));
        } else {
            hops.push(handle);
        }
    }
    let (host, handle, remote_forwards, gone) = last.ok_or_else(|| anyhow!("empty chain"))?;
    Ok(Connection {
        host,
        handle: Arc::new(handle),
        remote_forwards,
        gone,
        _hops: hops,
    })
}

#[cfg(test)]
mod lost_tests {
    use super::Lost;

    #[test]
    fn each_way_a_connection_is_lost_has_its_words() {
        assert_eq!(Lost::NoAnswer.words(), "no answer to keepalive");
        assert_eq!(Lost::Slept.words(), "no answer after sleep");
        assert_eq!(Lost::Network("os error 54".into()).words(), "network error");
        assert_eq!(
            Lost::ServerClosed(" ".into()).words(),
            "the server disconnected"
        );
        assert_eq!(
            Lost::ServerClosed("going down for reboot".into()).words(),
            "the server disconnected: going down for reboot"
        );
    }
}

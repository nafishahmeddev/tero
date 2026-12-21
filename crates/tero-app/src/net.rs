//! Bridges between tero-core's async API and iced tasks.
use async_trait::async_trait;
use iced::futures::{Stream, stream};
use std::fmt;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tero_core::client::AuthError;
use tero_core::model::{Secrets, Tunnel};
use tero_core::os::{DETECT_COMMAND, Os};
use tero_core::shell::{Reports, ShellEvent, ShellInput};
use tero_core::tunnel::TunnelHandle;
use tero_core::{Challenge, Connection, HostKeyDecision, HostKeyVerifier, Safe};
use tokio::sync::{mpsc, oneshot};
use uuid::Uuid;

/// A host-key question for the user.
pub struct HostKeyRequest {
    pub host: String,
    pub port: u16,
    pub algorithm: String,
    pub fingerprint: String,
    pub changed: bool,
    reply: Mutex<Option<oneshot::Sender<bool>>>,
}

impl HostKeyRequest {
    pub fn answer(&self, trust: bool) {
        if let Some(tx) = self.reply.lock().ok().and_then(|mut r| r.take()) {
            let _ = tx.send(trust);
        }
    }
}

impl fmt::Debug for HostKeyRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HostKeyRequest")
            .field("host", &self.host)
            .field("fingerprint", &self.fingerprint)
            .finish()
    }
}

/// A keyboard-interactive round for the user: a one-time code, a PAM
/// prompt.
pub struct ChallengeRequest {
    pub challenge: Challenge,
    reply: Mutex<Option<oneshot::Sender<Option<Vec<String>>>>>,
}

impl ChallengeRequest {
    /// One answer per prompt; `None` cancels signing in.
    pub fn answer(&self, answers: Option<Vec<String>>) {
        if let Some(tx) = self.reply.lock().ok().and_then(|mut r| r.take()) {
            let _ = tx.send(answers);
        }
    }
}

impl fmt::Debug for ChallengeRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ChallengeRequest")
            .field("host", &self.challenge.host)
            .field("prompts", &self.challenge.prompts.len())
            .finish()
    }
}

/// What connecting asks of the user.
#[derive(Debug, Clone)]
pub enum Ask {
    HostKey(Arc<HostKeyRequest>),
    Challenge(Arc<ChallengeRequest>),
}

/// Asks the UI (through a channel) whether to trust unknown or changed
/// keys, and for the answers to a server's sign-in questions.
pub struct UiVerifier(pub mpsc::UnboundedSender<Ask>);

#[async_trait]
impl HostKeyVerifier for UiVerifier {
    async fn confirm(
        &self,
        host: &str,
        port: u16,
        key: &tero_core::PublicKey,
        status: HostKeyDecision,
    ) -> bool {
        let (tx, rx) = oneshot::channel();
        let req = HostKeyRequest {
            host: host.to_string(),
            port,
            algorithm: key.algorithm().as_str().to_string(),
            fingerprint: key.fingerprint(Default::default()).to_string(),
            changed: status == HostKeyDecision::Changed,
            reply: Mutex::new(Some(tx)),
        };
        if self.0.send(Ask::HostKey(Arc::new(req))).is_err() {
            return false;
        }
        rx.await.unwrap_or(false)
    }

    async fn answer(&self, challenge: Challenge) -> Option<Vec<String>> {
        let (tx, rx) = oneshot::channel();
        let req = ChallengeRequest {
            challenge,
            reply: Mutex::new(Some(tx)),
        };
        self.0.send(Ask::Challenge(Arc::new(req))).ok()?;
        rx.await.ok().flatten()
    }
}

/// Outcome of starting one tunnel.
#[derive(Debug, Clone)]
pub struct TunnelStatus {
    pub spec: Tunnel,
    pub result: Result<u16, String>,
}

/// A connected session: the connection, the shell's input, its event stream
/// and the tunnels it owns. Dropping the last clone closes everything.
#[derive(Clone)]
pub struct Live {
    pub conn: Arc<Connection>,
    pub input: mpsc::UnboundedSender<ShellInput>,
    events: Arc<Mutex<Option<mpsc::UnboundedReceiver<ShellEvent>>>>,
    _tunnels: Arc<Vec<TunnelHandle>>,
    pub tunnels: Vec<TunnelStatus>,
    /// The host's operating system, read just after login.
    pub os: Option<Os>,
}

/// A shell on this computer.
#[derive(Clone)]
pub struct Local {
    input: mpsc::UnboundedSender<ShellInput>,
    events: Arc<Mutex<Option<mpsc::UnboundedReceiver<ShellEvent>>>>,
}

impl fmt::Debug for Local {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Local")
    }
}

#[cfg(test)]
impl Local {
    /// A shell that only keeps what it is sent.
    pub fn fake() -> (Self, mpsc::UnboundedReceiver<ShellInput>) {
        let (input, sent) = mpsc::unbounded_channel();
        let events = Arc::new(Mutex::new(None));
        (Self { input, events }, sent)
    }
}

/// Start the user's shell here, `cols` × `rows`.
pub async fn open_local(cols: u16, rows: u16, reports: Reports) -> Result<Local, ConnectError> {
    #[cfg(unix)]
    {
        let shell = tero_core::local::spawn(cols, rows, reports)
            .map_err(|e| ConnectError::Failed(format!("{e:#}")))?;
        Ok(Local {
            input: shell.input,
            events: Arc::new(Mutex::new(Some(shell.events))),
        })
    }
    #[cfg(not(unix))]
    {
        let _ = (cols, rows, reports);
        Err(ConnectError::Failed(
            "A local terminal is not available on this system yet.".into(),
        ))
    }
}

/// What a session's terminal talks to: a server, or this computer.
#[derive(Debug, Clone)]
pub enum Transport {
    Ssh(Live),
    Local(Local),
}

impl Transport {
    pub fn send(&self, input: ShellInput) {
        let tx = match self {
            Transport::Ssh(l) => &l.input,
            Transport::Local(l) => &l.input,
        };
        let _ = tx.send(input);
    }

    /// The shell's output, once: whoever takes it reads it.
    pub fn take_events(&self) -> Option<mpsc::UnboundedReceiver<ShellEvent>> {
        let events = match self {
            Transport::Ssh(l) => &l.events,
            Transport::Local(l) => &l.events,
        };
        events.lock().ok()?.take()
    }

    /// The SSH connection, for what only a server has (files, tunnels).
    pub fn ssh(&self) -> Option<&Live> {
        match self {
            Transport::Ssh(l) => Some(l),
            Transport::Local(_) => None,
        }
    }
}

impl fmt::Debug for Live {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Live")
            .field("host", &self.conn.host.label)
            .finish()
    }
}

#[derive(Debug, Clone)]
pub enum ConnectError {
    NeedPassword(Uuid),
    NeedPassphrase(Uuid),
    /// The user cancelled a question the server asked.
    Cancelled,
    /// The server refused the sign-in: the saved secret is wrong.
    Refused(String),
    Failed(String),
}

impl fmt::Display for ConnectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConnectError::NeedPassword(_) => f.write_str("password required"),
            ConnectError::NeedPassphrase(_) => f.write_str("key passphrase required"),
            ConnectError::Cancelled => f.write_str("Cancelled"),
            ConnectError::Refused(m) | ConnectError::Failed(m) => f.write_str(m),
        }
    }
}

fn classify(e: anyhow::Error) -> ConnectError {
    match e.downcast_ref::<AuthError>() {
        Some(AuthError::NeedPassword(id)) => ConnectError::NeedPassword(*id),
        Some(AuthError::NeedPassphrase(id)) => ConnectError::NeedPassphrase(*id),
        Some(AuthError::Cancelled(_)) => ConnectError::Cancelled,
        Some(AuthError::Rejected { .. }) => ConnectError::Refused(format!("{e:#}")),
        _ => ConnectError::Failed(format!("{e:#}")),
    }
}

/// A step of opening a session, reported as it starts: the core's
/// connection stages, then the shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Connect(tero_core::Stage),
    Shell,
}

/// Where steps are reported; dropped reports are fine (the view only
/// shows them).
pub type Steps = mpsc::UnboundedSender<Step>;

/// A signed-in connection with no shell, as the SFTP tab holds it.
#[derive(Clone)]
pub struct Link(pub Arc<Connection>);

impl fmt::Debug for Link {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Link({})", self.0.host.label)
    }
}

/// Connect and sign in, nothing more: what the SFTP tab needs.
pub async fn connect(
    safe: Safe,
    host: Uuid,
    secrets: Secrets,
    verifier: Arc<dyn HostKeyVerifier>,
    steps: Steps,
) -> Result<Link, ConnectError> {
    connect_arc(safe, host, secrets, verifier, &steps)
        .await
        .map(Link)
}

async fn connect_arc(
    safe: Safe,
    host: Uuid,
    secrets: Secrets,
    verifier: Arc<dyn HostKeyVerifier>,
    steps: &Steps,
) -> Result<Arc<Connection>, ConnectError> {
    let report = |s| {
        let _ = steps.send(Step::Connect(s));
    };
    tero_core::connect_reporting(&safe, host, &secrets, verifier, &report)
        .await
        .map(Arc::new)
        .map_err(classify)
}

/// What to open once connected.
pub struct Opens {
    /// The shell's columns and rows.
    pub size: (u16, u16),
    /// Start the host's saved tunnels too: this is its first session.
    pub tunnels: bool,
    /// What the shell is asked to report.
    pub reports: Reports,
}

/// Connect, then open the shell and what else `opens` says.
pub async fn open(
    safe: Safe,
    host: Uuid,
    secrets: Secrets,
    verifier: Arc<dyn HostKeyVerifier>,
    steps: Steps,
    opens: Opens,
) -> Result<Live, ConnectError> {
    let conn = connect_arc(safe, host, secrets, verifier, &steps).await?;
    let _ = steps.send(Step::Shell);
    let shell = conn
        .open_shell(
            "xterm-256color",
            u32::from(opens.size.0),
            u32::from(opens.size.1),
            opens.reports,
        )
        .await
        .map_err(classify)?;

    let os = detect_os(&conn).await;

    let mut handles = Vec::new();
    let specs = if opens.tunnels {
        conn.host.tunnels.clone()
    } else {
        Vec::new()
    };
    let mut tunnels = Vec::new();
    for spec in specs {
        match conn.start_tunnel(spec.clone()).await {
            Ok(h) => {
                tunnels.push(TunnelStatus {
                    spec,
                    result: Ok(h.port),
                });
                handles.push(h);
            }
            Err(e) => tunnels.push(TunnelStatus {
                spec,
                result: Err(format!("{e:#}")),
            }),
        }
    }

    Ok(Live {
        conn,
        input: shell.input,
        events: Arc::new(Mutex::new(Some(shell.events))),
        _tunnels: Arc::new(handles),
        tunnels,
        os,
    })
}

/// How long the OS check may hold up a new session.
const DETECT_TIMEOUT: Duration = Duration::from_secs(3);

/// Ask the host what it runs. A host that cannot answer (no exec channel,
/// a restricted shell, slow) keeps whatever it showed before.
async fn detect_os(conn: &Connection) -> Option<Os> {
    let (status, out) = tokio::time::timeout(DETECT_TIMEOUT, conn.exec(DETECT_COMMAND))
        .await
        .ok()?
        .ok()?;
    if status != Some(0) {
        return None;
    }
    Os::detect(&String::from_utf8_lossy(&out))
}

/// `open`, given up after `limit` when there is one.
pub async fn within<T>(
    limit: Option<std::time::Duration>,
    open: impl std::future::Future<Output = Result<T, ConnectError>>,
) -> Result<T, ConnectError> {
    match limit {
        Some(l) => tokio::time::timeout(l, open)
            .await
            .unwrap_or_else(|_| Err(ConnectError::Failed("The try timed out.".into()))),
        None => open.await,
    }
}

/// Turn a channel receiver into a stream for `Task::run`.
pub fn receiver_stream<T: Send + 'static>(rx: mpsc::UnboundedReceiver<T>) -> impl Stream<Item = T> {
    stream::unfold(rx, |mut rx| async move { rx.recv().await.map(|v| (v, rx)) })
}

#[cfg(test)]
mod tests {
    use super::{Ask, UiVerifier};
    use tero_core::{Challenge, ChallengePrompt, HostKeyVerifier};
    use tokio::sync::mpsc;

    fn challenge() -> Challenge {
        Challenge {
            host: "otp-box".into(),
            name: String::new(),
            instructions: String::new(),
            prompts: vec![ChallengePrompt {
                text: "Code: ".into(),
                echo: false,
            }],
        }
    }

    #[tokio::test]
    async fn a_challenge_reaches_the_ui_and_its_answers_go_back() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let ui = UiVerifier(tx);
        let answering = tokio::spawn(async move {
            let Some(Ask::Challenge(req)) = rx.recv().await else {
                panic!("no challenge asked");
            };
            assert_eq!(req.challenge, challenge());
            req.answer(Some(vec!["424242".into()]));
            // A second answer is ignored: the first one counts.
            req.answer(None);
        });
        assert_eq!(ui.answer(challenge()).await, Some(vec!["424242".into()]));
        answering.await.unwrap();
    }

    #[tokio::test]
    async fn a_cancelled_or_dropped_challenge_signs_nobody_in() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let ui = UiVerifier(tx);
        let cancelling = tokio::spawn(async move {
            if let Some(Ask::Challenge(req)) = rx.recv().await {
                req.answer(None);
            }
            // The next one is dropped unanswered (the window closed).
            drop(rx.recv().await);
        });
        assert_eq!(ui.answer(challenge()).await, None);
        assert_eq!(ui.answer(challenge()).await, None);
        cancelling.await.unwrap();
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_local_terminal_is_a_transport_without_a_server() {
        use super::{Transport, open_local};
        use tero_core::shell::{ShellEvent, ShellInput};
        let link = Transport::Local(
            open_local(80, 24, tero_core::shell::Reports::Nothing)
                .await
                .unwrap(),
        );
        assert!(link.ssh().is_none());
        let mut events = link.take_events().unwrap();
        // The output is handed out once.
        assert!(link.take_events().is_none());
        link.send(ShellInput::Data(b"echo local-$((6*7))\n".to_vec()));
        let mut seen = String::new();
        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(10);
        while !seen.contains("local-42") {
            match tokio::time::timeout_at(deadline, events.recv()).await {
                Ok(Some(ShellEvent::Output(b))) => seen.push_str(&String::from_utf8_lossy(&b)),
                _ => break,
            }
        }
        assert!(seen.contains("local-42"), "{seen}");
        link.send(ShellInput::Close);
    }
}

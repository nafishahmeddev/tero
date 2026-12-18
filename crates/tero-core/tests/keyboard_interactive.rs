//! Keyboard-interactive sign-in against an in-process server: a password
//! accepted as the first factor, then a one-time code (the 2FA flow most
//! servers run through PAM).
use async_trait::async_trait;
use russh::keys::PrivateKey;
use russh::keys::ssh_key::private::{Ed25519Keypair, KeypairData};
use russh::server::{Auth, Response, Server as _};
use russh::{MethodKind, MethodSet};
use std::borrow::Cow;
use std::sync::{Arc, Mutex};
use tero_core::{
    Challenge, ChallengePrompt, HostKeyDecision, HostKeyVerifier, PublicKey, Safe, model::*,
};

const CODE: &str = "424242";

#[derive(Clone, Default)]
struct TwoFactor;

impl russh::server::Server for TwoFactor {
    type Handler = Self;
    fn new_client(&mut self, _: Option<std::net::SocketAddr>) -> Self {
        TwoFactor
    }
}

impl russh::server::Handler for TwoFactor {
    type Error = russh::Error;

    async fn auth_password(&mut self, _: &str, password: &str) -> Result<Auth, Self::Error> {
        Ok(if password == "pw" {
            // Right password: now the code.
            Auth::Reject {
                proceed_with_methods: Some(MethodSet::from(&[MethodKind::KeyboardInteractive][..])),
                partial_success: true,
            }
        } else {
            Auth::reject()
        })
    }

    async fn auth_keyboard_interactive<'a>(
        &'a mut self,
        _: &str,
        _: &str,
        response: Option<Response<'a>>,
    ) -> Result<Auth, Self::Error> {
        Ok(match response {
            None => Auth::Partial {
                name: Cow::Borrowed("Two-factor"),
                instructions: Cow::Borrowed("Open your authenticator app."),
                prompts: Cow::Owned(vec![(Cow::Borrowed("Verification code: "), false)]),
            },
            Some(mut r) => match r.next() {
                Some(code) if code.as_ref() == CODE.as_bytes() => Auth::Accept,
                _ => Auth::reject(),
            },
        })
    }
}

/// Trusts the test server and answers each round with `code`, recording
/// what it was asked.
struct Ui {
    code: Option<&'static str>,
    asked: Mutex<Vec<Challenge>>,
}

#[async_trait]
impl HostKeyVerifier for Ui {
    async fn confirm(&self, _: &str, _: u16, _: &PublicKey, _: HostKeyDecision) -> bool {
        true
    }

    async fn answer(&self, challenge: Challenge) -> Option<Vec<String>> {
        let n = challenge.prompts.len();
        self.asked
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(challenge);
        self.code.map(|c| vec![c.to_string(); n])
    }
}

async fn serve() -> u16 {
    let key = PrivateKey::new(
        KeypairData::Ed25519(Ed25519Keypair::from_seed(&[9; 32])),
        "tero test",
    )
    .unwrap();
    let config = Arc::new(russh::server::Config {
        keys: vec![key],
        auth_rejection_time: std::time::Duration::from_millis(0),
        auth_rejection_time_initial: Some(std::time::Duration::from_millis(0)),
        ..Default::default()
    });
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        let _ = TwoFactor.run_on_socket(config, &listener).await;
    });
    port
}

fn safe(port: u16) -> (Safe, Secrets, uuid::Uuid) {
    let mut host = Host::new("otp-box", "127.0.0.1", "ops");
    host.port = port;
    host.auth = tero_core::model::Auth::Password;
    let mut secrets = Secrets::default();
    secrets.passwords.insert(host.id, "pw".into());
    let id = host.id;
    (
        Safe {
            hosts: vec![host],
            identities: vec![],
            snippets: vec![],
            workspaces: vec![],
            ..Safe::default()
        },
        secrets,
        id,
    )
}

/// A profile of its own, so learning the test key touches no real file.
fn isolate() {
    let dir = std::env::temp_dir().join(format!("tero-kbdint-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // SAFETY: set before any thread of this test reads the environment.
    unsafe { std::env::set_var(tero_core::home::HOME_VAR, &dir) };
}

#[tokio::test]
async fn a_second_factor_is_asked_of_the_ui_and_signs_in() {
    isolate();
    let port = serve().await;
    let (v, secrets, id) = safe(port);
    let ui = Arc::new(Ui {
        code: Some(CODE),
        asked: Mutex::default(),
    });
    let conn = tero_core::connect(&v, id, &secrets, ui.clone()).await;
    assert!(conn.is_ok(), "{:?}", conn.err());
    let asked = ui.asked.lock().unwrap().clone();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].host, "otp-box");
    assert_eq!(asked[0].instructions, "Open your authenticator app.");
    assert_eq!(
        asked[0].prompts,
        vec![ChallengePrompt {
            text: "Verification code: ".into(),
            echo: false,
        }]
    );
}

#[tokio::test]
async fn a_wrong_code_is_refused_and_a_cancel_stops_signing_in() {
    isolate();
    let port = serve().await;
    let (v, secrets, id) = safe(port);
    let wrong = Arc::new(Ui {
        code: Some("000000"),
        asked: Mutex::default(),
    });
    let err = tero_core::connect(&v, id, &secrets, wrong).await.err();
    assert!(
        matches!(
            err.as_ref()
                .and_then(|e| e.downcast_ref::<tero_core::client::AuthError>()),
            Some(tero_core::client::AuthError::Rejected { .. })
        ),
        "{err:?}"
    );
    let cancel = Arc::new(Ui {
        code: None,
        asked: Mutex::default(),
    });
    let err = tero_core::connect(&v, id, &secrets, cancel).await.err();
    assert!(
        matches!(
            err.as_ref().and_then(|e| e.downcast_ref::<tero_core::client::AuthError>()),
            Some(tero_core::client::AuthError::Cancelled(h)) if h == "otp-box"
        ),
        "{err:?}"
    );
}

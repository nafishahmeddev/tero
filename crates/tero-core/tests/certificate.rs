//! Signing in with an OpenSSH certificate kept beside the key
//! (`<key>-cert.pub`), against an in-process server that trusts one CA
//! and nothing else.
use async_trait::async_trait;
use russh::keys::ssh_key::certificate::{Builder, CertType};
use russh::keys::ssh_key::private::{Ed25519Keypair, KeypairData};
use russh::keys::ssh_key::{Fingerprint, HashAlg, LineEnding};
use russh::keys::{Certificate, PrivateKey};
use russh::server::{Auth, Server as _};
use std::sync::Arc;
use tero_core::{HostKeyDecision, HostKeyVerifier, PublicKey, Safe, model::*};

#[derive(Clone)]
struct TrustsCa {
    ca: Fingerprint,
}

impl russh::server::Server for TrustsCa {
    type Handler = Self;
    fn new_client(&mut self, _: Option<std::net::SocketAddr>) -> Self {
        self.clone()
    }
}

impl russh::server::Handler for TrustsCa {
    type Error = russh::Error;

    // Plain keys are refused (the default): only certificates get in.
    async fn auth_openssh_certificate(
        &mut self,
        user: &str,
        cert: &Certificate,
    ) -> Result<Auth, Self::Error> {
        let ok =
            cert.validate([&self.ca]).is_ok() && cert.valid_principals().iter().any(|p| p == user);
        Ok(if ok { Auth::Accept } else { Auth::reject() })
    }
}

struct Trusting;

#[async_trait]
impl HostKeyVerifier for Trusting {
    async fn confirm(&self, _: &str, _: u16, _: &PublicKey, _: HostKeyDecision) -> bool {
        true
    }
}

fn key(seed: u8, comment: &str) -> PrivateKey {
    PrivateKey::new(
        KeypairData::Ed25519(Ed25519Keypair::from_seed(&[seed; 32])),
        comment,
    )
    .unwrap()
}

async fn serve(ca: &PrivateKey) -> u16 {
    let config = Arc::new(russh::server::Config {
        keys: vec![key(9, "host")],
        auth_rejection_time: std::time::Duration::from_millis(0),
        auth_rejection_time_initial: Some(std::time::Duration::from_millis(0)),
        ..Default::default()
    });
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let port = listener.local_addr().unwrap().port();
    let mut server = TrustsCa {
        ca: ca.public_key().fingerprint(HashAlg::Sha256),
    };
    tokio::spawn(async move {
        let _ = server.run_on_socket(config, &listener).await;
    });
    port
}

/// A key file, its `.pub`, and (when `principal` is given) a certificate
/// for it signed by `ca`, in a folder of their own.
fn key_files(ca: &PrivateKey, principal: Option<&str>) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("tero-cert-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let user = key(3, "user");
    let path = dir.join("id_ed25519");
    std::fs::write(&path, user.to_openssh(LineEnding::LF).unwrap().as_bytes()).unwrap();
    std::fs::write(
        dir.join("id_ed25519.pub"),
        user.public_key().to_openssh().unwrap(),
    )
    .unwrap();
    if let Some(principal) = principal {
        let mut b =
            Builder::new([1u8; 16], user.public_key().key_data().clone(), 0, u64::MAX).unwrap();
        b.cert_type(CertType::User).unwrap();
        b.key_id("tero test").unwrap();
        b.valid_principal(principal).unwrap();
        let cert = b.sign(ca).unwrap();
        std::fs::write(
            tero_core::keys::cert_path(&path),
            cert.to_openssh().unwrap(),
        )
        .unwrap();
    }
    path
}

fn safe(port: u16, key: std::path::PathBuf) -> (Safe, uuid::Uuid) {
    let identity = Identity {
        id: uuid::Uuid::new_v4(),
        label: "id_ed25519".into(),
        private_key_path: key,
        has_passphrase: false,
    };
    let mut host = Host::new("ca-box", "127.0.0.1", "ops");
    host.port = port;
    host.auth = tero_core::model::Auth::Key {
        identity: identity.id,
    };
    let id = host.id;
    (
        Safe {
            hosts: vec![host],
            identities: vec![identity],
            snippets: vec![],
            workspaces: vec![],
            ..Safe::default()
        },
        id,
    )
}

fn isolate() {
    let dir = std::env::temp_dir().join(format!("tero-cert-home-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // SAFETY: set before any thread of this test reads the environment.
    unsafe { std::env::set_var(tero_core::home::HOME_VAR, &dir) };
}

#[tokio::test]
async fn a_certificate_beside_the_key_signs_in_where_the_bare_key_cannot() {
    isolate();
    let ca = key(5, "ca");
    let port = serve(&ca).await;

    let bare = key_files(&ca, None);
    let (s, id) = safe(port, bare.clone());
    let err = tero_core::connect(&s, id, &Secrets::default(), Arc::new(Trusting))
        .await
        .err();
    assert!(err.is_some(), "the bare key must be refused");

    let certified = key_files(&ca, Some("ops"));
    let info = tero_core::keys::certificate_info(&certified).expect("certificate read");
    assert_eq!(info.principals, vec!["ops".to_string()]);
    let (s, id) = safe(port, certified.clone());
    let conn = tero_core::connect(&s, id, &Secrets::default(), Arc::new(Trusting)).await;
    assert!(conn.is_ok(), "{:?}", conn.err());

    // A certificate for another user is offered, refused, and the plain key
    // is tried next (and refused here too).
    let wrong = key_files(&ca, Some("root"));
    let (s, id) = safe(port, wrong.clone());
    assert!(
        tero_core::connect(&s, id, &Secrets::default(), Arc::new(Trusting))
            .await
            .is_err()
    );
    for p in [bare, certified, wrong] {
        if let Some(dir) = p.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

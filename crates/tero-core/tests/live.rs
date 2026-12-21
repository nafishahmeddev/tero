//! Live tests against a real OpenSSH server. Ignored by default.
//!
//! TERO_TEST_HOST=127.0.0.1 TERO_TEST_PORT=2222 TERO_TEST_USER=root \
//! TERO_TEST_KEY=/path/to/id_ed25519 cargo test -p tero-core -- --ignored
use std::sync::Arc;
use tero_core::{Safe, TofuVerifier, model::*, shell::ShellEvent, shell::ShellInput};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use uuid::Uuid;

fn env(k: &str) -> String {
    std::env::var(k).unwrap_or_else(|_| panic!("set {k}"))
}

/// Safe with: identity, a "bastion" host and an "inner" host reached via the bastion.
fn safe() -> (Safe, Uuid, Uuid) {
    let ident = Identity {
        id: Uuid::new_v4(),
        label: "test".into(),
        private_key_path: env("TERO_TEST_KEY").into(),
        has_passphrase: false,
    };
    let mut bastion = Host::new("bastion", env("TERO_TEST_HOST"), env("TERO_TEST_USER"));
    bastion.port = env("TERO_TEST_PORT").parse().unwrap();
    bastion.auth = Auth::Key { identity: ident.id };
    let mut inner = bastion.clone();
    inner.id = Uuid::new_v4();
    inner.label = "inner".into();
    inner.jump_via = Some(bastion.id);
    let (b, i) = (bastion.id, inner.id);
    (
        Safe {
            hosts: vec![bastion, inner],
            identities: vec![ident],
            snippets: vec![],
            workspaces: vec![],
            ..Safe::default()
        },
        b,
        i,
    )
}

async fn banner(port: u16) -> String {
    let mut s = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .unwrap();
    let mut buf = [0u8; 64];
    let n = s.read(&mut buf).await.unwrap();
    String::from_utf8_lossy(&buf[..n]).into_owned()
}

#[tokio::test]
#[ignore]
async fn exec_direct_and_via_jump() {
    let (v, b, i) = safe();
    for id in [b, i] {
        let c = tero_core::connect(&v, id, &Secrets::default(), Arc::new(TofuVerifier))
            .await
            .unwrap();
        let (code, out) = c.exec("echo tero-ok").await.unwrap();
        assert_eq!(code, Some(0));
        assert_eq!(String::from_utf8_lossy(&out).trim(), "tero-ok");
    }
}

#[tokio::test]
#[ignore]
async fn interactive_shell() {
    let (v, b, _) = safe();
    let c = tero_core::connect(&v, b, &Secrets::default(), Arc::new(TofuVerifier))
        .await
        .unwrap();
    let mut sh = c
        .open_shell("xterm-256color", 80, 24, tero_core::shell::Reports::Nothing)
        .await
        .unwrap();
    sh.input
        .send(ShellInput::Resize {
            cols: 120,
            rows: 40,
        })
        .unwrap();
    sh.input
        .send(ShellInput::Data(
            b"stty size; echo MARK-$((6*7)); exit\n".to_vec(),
        ))
        .unwrap();
    let mut all = Vec::new();
    while let Some(ev) = sh.events.recv().await {
        match ev {
            ShellEvent::Output(d) => all.extend(d),
            ShellEvent::Ended(_) => break,
        }
    }
    let s = String::from_utf8_lossy(&all);
    assert!(s.contains("MARK-42"), "{s}");
    assert!(s.contains("40 120"), "{s}");
}

#[tokio::test]
#[ignore]
async fn tunnels_local_dynamic_remote() {
    let (v, b, _) = safe();
    let port: u16 = env("TERO_TEST_PORT").parse().unwrap();
    let c = Arc::new(
        tero_core::connect(&v, b, &Secrets::default(), Arc::new(TofuVerifier))
            .await
            .unwrap(),
    );

    // -L: forward a random local port to the SSH server itself; expect its banner.
    let l = c
        .start_tunnel(Tunnel::Local {
            bind: "127.0.0.1".into(),
            bind_port: 0,
            dest_host: "127.0.0.1".into(),
            dest_port: port,
        })
        .await
        .unwrap();
    assert!(banner(l.port).await.starts_with("SSH-2.0"));

    // -D: SOCKS5 CONNECT to the SSH server; expect its banner.
    let d = c
        .start_tunnel(Tunnel::Dynamic {
            bind: "127.0.0.1".into(),
            bind_port: 0,
        })
        .await
        .unwrap();
    let mut s = tokio::net::TcpStream::connect(("127.0.0.1", d.port))
        .await
        .unwrap();
    s.write_all(&[5, 1, 0]).await.unwrap();
    let mut r = [0u8; 2];
    s.read_exact(&mut r).await.unwrap();
    assert_eq!(r, [5, 0]);
    let mut req = vec![5, 1, 0, 3, 9];
    req.extend_from_slice(b"127.0.0.1");
    req.extend_from_slice(&port.to_be_bytes());
    s.write_all(&req).await.unwrap();
    let mut rep = [0u8; 10];
    s.read_exact(&mut rep).await.unwrap();
    assert_eq!(rep[1], 0, "socks reply ok");
    let mut buf = [0u8; 7];
    s.read_exact(&mut buf).await.unwrap();
    assert_eq!(&buf, b"SSH-2.0");

    // -R: server listens on a port, forwards back to our local listener.
    let local = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let lport = local.local_addr().unwrap().port();
    let r = c
        .start_tunnel(Tunnel::Remote {
            remote_bind: "127.0.0.1".into(),
            remote_port: 0,
            local_host: "127.0.0.1".into(),
            local_port: lport,
        })
        .await
        .unwrap();
    assert_ne!(r.port, 0);
    let rport = r.port;
    tokio::spawn(async move {
        let mut s = tokio::net::TcpStream::connect(("127.0.0.1", rport))
            .await
            .unwrap();
        s.write_all(b"hello-remote").await.unwrap();
    });
    let (mut got, _) = local.accept().await.unwrap();
    let mut buf = [0u8; 12];
    got.read_exact(&mut buf).await.unwrap();
    assert_eq!(&buf, b"hello-remote");
    r.stop().await;
}

#[tokio::test]
#[ignore]
async fn sftp_roundtrip() {
    let (v, _, i) = safe();
    let c = tero_core::connect(&v, i, &Secrets::default(), Arc::new(TofuVerifier))
        .await
        .unwrap();
    let s = c.sftp().await.unwrap();
    assert!(s.home().await.unwrap().starts_with('/'));
    let path = format!("/tmp/tero-sftp-{}", Uuid::new_v4());
    let mut f = s.session().create(&path).await.unwrap();
    f.write_all(b"payload").await.unwrap();
    f.shutdown().await.unwrap();
    assert_eq!(s.session().read(&path).await.unwrap(), b"payload");
    let entries = s.list("/tmp").await.unwrap();
    assert!(entries.iter().any(|e| path.ends_with(&e.name)));
    s.remove(&path).await.unwrap();

    // Recursive upload, rename, download and delete of a folder tree.
    let local = std::env::temp_dir().join(format!("tero-up-{}", Uuid::new_v4()));
    std::fs::create_dir_all(local.join("sub")).unwrap();
    std::fs::write(local.join("a.txt"), b"aaaa").unwrap();
    std::fs::write(local.join("sub/b.bin"), vec![7u8; 200_000]).unwrap();
    let remote = format!("/tmp/tero-tree-{}", Uuid::new_v4());
    let sent = std::sync::atomic::AtomicU64::new(0);
    let count = |n| {
        sent.fetch_add(n, std::sync::atomic::Ordering::Relaxed);
    };
    s.upload(&local, &remote, &count).await.unwrap();
    assert_eq!(sent.into_inner(), 200_004);
    assert_eq!(s.remote_size(&remote).await.unwrap(), 200_004);
    let moved = format!("{remote}-moved");
    s.rename(&remote, &moved).await.unwrap();
    let back = local.with_extension("back");
    s.download(&moved, &back, &|_| {}).await.unwrap();
    assert_eq!(
        std::fs::read(back.join("sub/b.bin")).unwrap().len(),
        200_000
    );
    s.remove(&moved).await.unwrap();
    assert!(!s.session().try_exists(moved.as_str()).await.unwrap());
    std::fs::remove_dir_all(&local).unwrap();
    std::fs::remove_dir_all(&back).unwrap();
}

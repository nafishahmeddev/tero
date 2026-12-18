//! Minimal SOCKS5 server handshake (RFC 1928), CONNECT only, no auth.
//! Small enough to not warrant a dependency.
use anyhow::{Result, bail};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// Performs the handshake and returns the requested (host, port).
/// The caller must then call [`reply_ok`] or [`reply_fail`].
pub async fn accept(s: &mut TcpStream) -> Result<(String, u16)> {
    let mut hdr = [0u8; 2];
    s.read_exact(&mut hdr).await?;
    if hdr[0] != 5 {
        bail!("not SOCKS5");
    }
    let mut methods = vec![0u8; hdr[1] as usize];
    s.read_exact(&mut methods).await?;
    if !methods.contains(&0) {
        s.write_all(&[5, 0xff]).await?;
        bail!("client requires auth");
    }
    s.write_all(&[5, 0]).await?;

    let mut req = [0u8; 4];
    s.read_exact(&mut req).await?;
    if req[1] != 1 {
        s.write_all(&[5, 7, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
        bail!("only CONNECT is supported");
    }
    let host = match req[3] {
        1 => {
            let mut a = [0u8; 4];
            s.read_exact(&mut a).await?;
            std::net::Ipv4Addr::from(a).to_string()
        }
        3 => {
            let len = s.read_u8().await? as usize;
            let mut d = vec![0u8; len];
            s.read_exact(&mut d).await?;
            String::from_utf8(d)?
        }
        4 => {
            let mut a = [0u8; 16];
            s.read_exact(&mut a).await?;
            std::net::Ipv6Addr::from(a).to_string()
        }
        _ => bail!("bad address type"),
    };
    let port = s.read_u16().await?;
    Ok((host, port))
}

pub async fn reply_ok(s: &mut TcpStream) -> Result<()> {
    s.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
    Ok(())
}

pub async fn reply_fail(s: &mut TcpStream) -> Result<()> {
    s.write_all(&[5, 5, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
    Ok(())
}

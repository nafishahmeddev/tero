use crate::client::Connection;
use crate::model::Tunnel;
use crate::socks5;
use anyhow::{Context, Result};
use russh::client::Handle;
use std::sync::{Arc, PoisonError};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

/// A running tunnel; dropping or calling `stop` shuts it down.
pub struct TunnelHandle {
    pub spec: Tunnel,
    /// The actual bound port (useful when 0 was requested).
    pub port: u16,
    task: Option<JoinHandle<()>>,
    cancel_remote: Option<(Arc<Handle<crate::client::Handler>>, String, u32)>,
}

impl TunnelHandle {
    pub async fn stop(mut self) {
        if let Some(t) = self.task.take() {
            t.abort();
        }
        if let Some((h, addr, port)) = self.cancel_remote.take() {
            let _ = h.cancel_tcpip_forward(addr, port).await;
        }
    }
}

impl Drop for TunnelHandle {
    fn drop(&mut self) {
        if let Some(t) = self.task.take() {
            t.abort();
        }
    }
}

impl Connection {
    /// Start a tunnel over this connection.
    ///
    /// Requires the connection to be wrapped in an `Arc` so the listener
    /// task can keep opening channels.
    pub async fn start_tunnel(self: &Arc<Self>, spec: Tunnel) -> Result<TunnelHandle> {
        match spec.clone() {
            Tunnel::Local {
                bind,
                bind_port,
                dest_host,
                dest_port,
            } => {
                let l = TcpListener::bind((bind.as_str(), bind_port))
                    .await
                    .with_context(|| format!("binding {bind}:{bind_port}"))?;
                let port = l.local_addr()?.port();
                let conn = self.clone();
                let task = tokio::spawn(async move {
                    while let Ok((mut sock, peer)) = l.accept().await {
                        let conn = conn.clone();
                        let (dh, dp) = (dest_host.clone(), dest_port);
                        tokio::spawn(async move {
                            match conn
                                .handle
                                .channel_open_direct_tcpip(
                                    dh.clone(),
                                    dp as u32,
                                    peer.ip().to_string(),
                                    peer.port() as u32,
                                )
                                .await
                            {
                                Ok(ch) => {
                                    let mut s = ch.into_stream();
                                    let _ = tokio::io::copy_bidirectional(&mut sock, &mut s).await;
                                }
                                Err(e) => tracing::warn!("-L {dh}:{dp}: {e}"),
                            }
                        });
                    }
                });
                Ok(TunnelHandle {
                    spec,
                    port,
                    task: Some(task),
                    cancel_remote: None,
                })
            }
            Tunnel::Dynamic { bind, bind_port } => {
                let l = TcpListener::bind((bind.as_str(), bind_port))
                    .await
                    .with_context(|| format!("binding {bind}:{bind_port}"))?;
                let port = l.local_addr()?.port();
                let conn = self.clone();
                let task = tokio::spawn(async move {
                    while let Ok((mut sock, peer)) = l.accept().await {
                        let conn = conn.clone();
                        tokio::spawn(async move {
                            let Ok((host, port)) = socks5::accept(&mut sock).await else {
                                return;
                            };
                            match conn
                                .handle
                                .channel_open_direct_tcpip(
                                    host.clone(),
                                    port as u32,
                                    peer.ip().to_string(),
                                    peer.port() as u32,
                                )
                                .await
                            {
                                Ok(ch) => {
                                    if socks5::reply_ok(&mut sock).await.is_err() {
                                        return;
                                    }
                                    let mut s = ch.into_stream();
                                    let _ = tokio::io::copy_bidirectional(&mut sock, &mut s).await;
                                }
                                Err(e) => {
                                    tracing::warn!("-D {host}:{port}: {e}");
                                    let _ = socks5::reply_fail(&mut sock).await;
                                }
                            }
                        });
                    }
                });
                Ok(TunnelHandle {
                    spec,
                    port,
                    task: Some(task),
                    cancel_remote: None,
                })
            }
            Tunnel::Remote {
                remote_bind,
                remote_port,
                local_host,
                local_port,
            } => {
                let bound = self
                    .handle
                    .tcpip_forward(remote_bind.clone(), remote_port as u32)
                    .await
                    .with_context(|| format!("server refused -R {remote_bind}:{remote_port}"))?;
                let actual = if remote_port == 0 {
                    bound
                } else {
                    remote_port as u32
                };
                self.remote_forwards
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert(actual, (local_host, local_port));
                Ok(TunnelHandle {
                    spec,
                    port: actual as u16,
                    task: None,
                    cancel_remote: None,
                })
            }
        }
    }
}

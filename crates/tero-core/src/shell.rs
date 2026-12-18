use crate::client::Connection;
use anyhow::Result;
use russh::ChannelMsg;
use tokio::sync::mpsc;

/// Events coming out of an interactive shell.
#[derive(Debug, Clone)]
pub enum ShellEvent {
    Output(Vec<u8>),
    Exit(Option<u32>),
}

/// Commands going into an interactive shell.
#[derive(Debug)]
pub enum ShellInput {
    Data(Vec<u8>),
    Resize { cols: u32, rows: u32 },
    Close,
}

/// A PTY shell. Feed `input`, read `events`; the I/O loop runs on tokio.
pub struct Shell {
    pub input: mpsc::UnboundedSender<ShellInput>,
    pub events: mpsc::UnboundedReceiver<ShellEvent>,
}

impl Connection {
    pub async fn open_shell(&self, term: &str, cols: u32, rows: u32) -> Result<Shell> {
        let ch = self.handle.channel_open_session().await?;
        ch.request_pty(false, term, cols, rows, 0, 0, &[]).await?;
        ch.request_shell(true).await?;
        let (mut reader, writer) = ch.split();
        let (in_tx, mut in_rx) = mpsc::unbounded_channel();
        let (ev_tx, ev_rx) = mpsc::unbounded_channel();

        tokio::spawn(async move {
            let mut exit = None;
            loop {
                tokio::select! {
                    msg = reader.wait() => match msg {
                        Some(ChannelMsg::Data { data }) | Some(ChannelMsg::ExtendedData { data, .. }) => {
                            if ev_tx.send(ShellEvent::Output(data.to_vec())).is_err() { break; }
                        }
                        Some(ChannelMsg::ExitStatus { exit_status }) => exit = Some(exit_status),
                        Some(ChannelMsg::Eof) | Some(ChannelMsg::Close) | None => break,
                        _ => {}
                    },
                    cmd = in_rx.recv() => match cmd {
                        Some(ShellInput::Data(d)) => { if writer.data_bytes(d).await.is_err() { break; } }
                        Some(ShellInput::Resize { cols, rows }) => { let _ = writer.window_change(cols, rows, 0, 0).await; }
                        Some(ShellInput::Close) | None => { let _ = writer.eof().await; let _ = writer.close().await; break; }
                    },
                }
            }
            let _ = ev_tx.send(ShellEvent::Exit(exit));
        });
        Ok(Shell {
            input: in_tx,
            events: ev_rx,
        })
    }
}

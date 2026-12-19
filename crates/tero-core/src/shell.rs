use crate::client::{Connection, Handler};
use crate::start;
use anyhow::Result;
use russh::client::{Handle, Msg};
use russh::{ChannelMsg, ChannelReadHalf, ChannelWriteHalf};
use std::sync::Arc;
use std::time::Duration;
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

/// How a shell is started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reports {
    /// So that it says where its commands begin and how they end, if it
    /// is one Tero knows how to ask.
    Commands,
    /// As any client would.
    Nothing,
}

/// What a started shell may print before it says it runs. A server that
/// answers the request in its own way prints its error here.
const UNSAID_KEPT: usize = 4096;

/// How long it may stay quiet after that before it is shown.
const UNSAID_FOR: Duration = Duration::from_millis(700);

/// The shell asked to report, until it says that it runs.
#[derive(Default)]
struct Asked {
    /// What came instead so far.
    seen: Vec<u8>,
    /// Something was typed: what is there is being used.
    used: bool,
}

type Halves = (ChannelReadHalf, ChannelWriteHalf<Msg>);

async fn pty(handle: &Handle<Handler>, term: &str, size: (u32, u32)) -> Result<Halves> {
    let ch = handle.channel_open_session().await?;
    ch.request_pty(false, term, size.0, size.1, 0, 0, &[])
        .await?;
    Ok(ch.split())
}

impl Connection {
    /// A shell in a terminal of `cols` × `rows`.
    pub async fn open_shell(
        &self,
        term: &str,
        cols: u32,
        rows: u32,
        reports: Reports,
    ) -> Result<Shell> {
        let mut size = (cols, rows);
        let (mut reader, mut writer) = pty(&self.handle, term, size).await?;
        let mut asked = match reports {
            Reports::Commands => {
                writer.exec(true, start::on_server()).await?;
                Some(Asked::default())
            }
            Reports::Nothing => {
                writer.request_shell(true).await?;
                None
            }
        };
        let (in_tx, mut in_rx) = mpsc::unbounded_channel();
        let (ev_tx, ev_rx) = mpsc::unbounded_channel();
        // Not held: the connection ends with the last who holds it.
        let (handle, term) = (Arc::downgrade(&self.handle), term.to_owned());

        tokio::spawn(async move {
            let mut exit = None;
            loop {
                tokio::select! {
                    msg = reader.wait() => match msg {
                        Some(ChannelMsg::Data { data }) | Some(ChannelMsg::ExtendedData { data, .. }) => {
                            let mut out = data.to_vec();
                            if let Some(a) = &mut asked {
                                a.seen.append(&mut out);
                                let runs = a.seen.windows(start::RUNS.len()).any(|w| w == start::RUNS);
                                if !runs && !a.used && a.seen.len() < UNSAID_KEPT {
                                    continue;
                                }
                                out = std::mem::take(&mut a.seen);
                                asked = None;
                            }
                            if ev_tx.send(ShellEvent::Output(out)).is_err() { break; }
                        }
                        Some(ChannelMsg::ExitStatus { exit_status }) => exit = Some(exit_status),
                        // It can't be asked to report: the plain shell then.
                        Some(ChannelMsg::Failure | ChannelMsg::Eof | ChannelMsg::Close) | None
                            if asked.as_ref().is_some_and(|a| !a.used) =>
                        {
                            asked = None;
                            exit = None;
                            let _ = writer.close().await;
                            let Some(handle) = handle.upgrade() else { break };
                            let Ok(plain) = pty(&handle, &term, size).await else { break };
                            (reader, writer) = plain;
                            if writer.request_shell(true).await.is_err() { break; }
                        }
                        Some(ChannelMsg::Eof) | Some(ChannelMsg::Close) | None => break,
                        _ => {}
                    },
                    // It runs, but not what was asked (a server with a
                    // program of its own): show what it says.
                    () = tokio::time::sleep(UNSAID_FOR), if asked.as_ref().is_some_and(|a| !a.seen.is_empty()) => {
                        if let Some(a) = asked.take()
                            && ev_tx.send(ShellEvent::Output(a.seen)).is_err() { break; }
                    }
                    cmd = in_rx.recv() => match cmd {
                        Some(ShellInput::Data(d)) => {
                            if let Some(a) = &mut asked { a.used = true; }
                            if writer.data_bytes(d).await.is_err() { break; }
                        }
                        Some(ShellInput::Resize { cols, rows }) => {
                            size = (cols, rows);
                            let _ = writer.window_change(cols, rows, 0, 0).await;
                        }
                        Some(ShellInput::Close) | None => { let _ = writer.eof().await; let _ = writer.close().await; break; }
                    },
                }
            }
            if let Some(a) = asked
                && !a.seen.is_empty()
            {
                let _ = ev_tx.send(ShellEvent::Output(a.seen));
            }
            let _ = ev_tx.send(ShellEvent::Exit(exit));
        });
        Ok(Shell {
            input: in_tx,
            events: ev_rx,
        })
    }
}

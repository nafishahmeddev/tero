use crate::client::{Connection, Handler, Lost};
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
    /// The shell is gone, and how; nothing follows.
    Ended(Ending),
}

/// How a shell ended. Each way has its own state and words, so a
/// session is never lost silently.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ending {
    /// The shell exited with this code.
    Exited(u32),
    /// The shell was ended by this signal ("TERM").
    Signal(String),
    /// The channel closed with no status while the connection stayed up
    /// (or a local shell ended without one).
    ChannelClosed,
    /// The connection ended under it.
    Lost(Lost),
    /// You closed it.
    ClosedByYou,
}

impl Ending {
    /// Only a lost connection is worth trying again by itself: every
    /// other ending was the shell's, or yours.
    pub fn reconnects(&self) -> bool {
        matches!(self, Ending::Lost(_))
    }

    /// "Session ended (exit code 0)", "Session ended (signal TERM)".
    pub fn words(&self) -> String {
        match self {
            Ending::Exited(c) => format!("Session ended (exit code {c})"),
            Ending::Signal(s) => format!("Session ended (signal {s})"),
            Ending::ChannelClosed | Ending::ClosedByYou => "Session ended".into(),
            Ending::Lost(_) => "Connection lost".into(),
        }
    }
}

/// How a shell's channel stopped, read with what the connection says:
/// the server's exit status or signal if it sent one, else the reason
/// the connection went if it went, else a bare close.
fn ending(status: Option<u32>, signal: Option<String>, lost: Option<Lost>, by_you: bool) -> Ending {
    if by_you {
        return Ending::ClosedByYou;
    }
    match (status, signal, lost) {
        (Some(c), _, _) => Ending::Exited(c),
        (None, Some(s), _) => Ending::Signal(s),
        (None, None, Some(l)) => Ending::Lost(l),
        (None, None, None) => Ending::ChannelClosed,
    }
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
        let gone = self.gone.clone();

        tokio::spawn(async move {
            let mut exit = None;
            let mut signal = None;
            let mut by_you = false;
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
                        Some(ChannelMsg::ExitSignal { signal_name, .. }) => {
                            signal = Some(format!("{signal_name:?}"));
                        }
                        // It can't be asked to report: the plain shell then.
                        Some(ChannelMsg::Failure | ChannelMsg::Eof | ChannelMsg::Close) | None
                            if asked.as_ref().is_some_and(|a| !a.used) =>
                        {
                            asked = None;
                            exit = None;
                            signal = None;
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
                        Some(ShellInput::Close) | None => {
                            by_you = true;
                            let _ = writer.eof().await;
                            let _ = writer.close().await;
                            break;
                        }
                    },
                }
            }
            if let Some(a) = asked
                && !a.seen.is_empty()
            {
                let _ = ev_tx.send(ShellEvent::Output(a.seen));
            }
            // The handler hears of a lost connection in the same moment
            // the channel stops; a moment more lets it say so first.
            let lost = || {
                gone.lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .clone()
            };
            let mut why = lost();
            if why.is_none() && exit.is_none() && signal.is_none() && !by_you {
                tokio::time::sleep(Duration::from_millis(50)).await;
                why = lost();
                if why.is_none() && handle.upgrade().is_none_or(|h| h.is_closed()) {
                    why = Some(Lost::Network("the connection closed".into()));
                }
            }
            let _ = ev_tx.send(ShellEvent::Ended(ending(exit, signal, why, by_you)));
        });
        Ok(Shell {
            input: in_tx,
            events: ev_rx,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Ending, Lost, ending};

    #[test]
    fn each_way_a_shell_stops_has_its_own_ending() {
        let lost = Some(Lost::NoAnswer);
        assert_eq!(ending(Some(0), None, None, false), Ending::Exited(0));
        // An exit status wins over a connection that went after it.
        assert_eq!(
            ending(Some(2), None, lost.clone(), false),
            Ending::Exited(2)
        );
        assert_eq!(
            ending(None, Some("TERM".into()), None, false),
            Ending::Signal("TERM".into())
        );
        assert_eq!(
            ending(None, None, lost.clone(), false),
            Ending::Lost(Lost::NoAnswer)
        );
        assert_eq!(ending(None, None, None, false), Ending::ChannelClosed);
        assert_eq!(ending(None, None, lost, true), Ending::ClosedByYou);
    }

    #[test]
    fn only_a_lost_connection_reconnects() {
        assert!(Ending::Lost(Lost::NoAnswer).reconnects());
        for e in [
            Ending::Exited(0),
            Ending::Exited(1),
            Ending::Signal("HUP".into()),
            Ending::ChannelClosed,
            Ending::ClosedByYou,
        ] {
            assert!(!e.reconnects(), "{e:?}");
        }
    }

    #[test]
    fn endings_say_what_happened() {
        assert_eq!(Ending::Exited(0).words(), "Session ended (exit code 0)");
        assert_eq!(
            Ending::Signal("TERM".into()).words(),
            "Session ended (signal TERM)"
        );
        assert_eq!(Ending::ChannelClosed.words(), "Session ended");
    }
}

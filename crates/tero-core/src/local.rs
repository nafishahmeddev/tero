//! A shell on this computer, in a PTY: the same [`Shell`] an SSH channel
//! gives, so a local tab is drawn and driven like any session.
use crate::shell::{Ending, Reports, Shell, ShellEvent, ShellInput};
use crate::start;
use alacritty_terminal::event::{OnResize, WindowSize};
use alacritty_terminal::tty::{self, Options, Pty, Shell as Program};
use anyhow::{Context, Result};
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use tokio::io::unix::AsyncFd;
use tokio::sync::mpsc;

/// Bytes read from the PTY at a time.
const CHUNK: usize = 64 * 1024;

fn size(cols: u16, rows: u16) -> WindowSize {
    WindowSize {
        num_lines: rows,
        num_cols: cols,
        cell_width: 1,
        cell_height: 1,
    }
}

/// The user's login shell in their home folder, as Terminal.app opens it.
/// Must run inside a tokio runtime.
///
/// One that can't be asked to report starts plainly.
pub fn spawn(cols: u16, rows: u16, reports: Reports) -> Result<Shell> {
    let shell = login_shell();
    let (args, mut env) = match reports {
        Reports::Commands => {
            let tero = crate::home::Home::current().ok();
            let zsh = tero.and_then(|h| start::zsh_dir(&h.dir).ok());
            start::here(&shell, zsh.as_deref())
        }
        Reports::Nothing => (vec!["-l".to_owned()], HashMap::new()),
    };
    run(shell, args, &mut env, cols, rows)
}

fn run(
    shell: String,
    args: Vec<String>,
    env: &mut HashMap<String, String>,
    cols: u16,
    rows: u16,
) -> Result<Shell> {
    // An app started from the Finder has no TERM; say what Tero speaks.
    env.insert("TERM".to_owned(), "xterm-256color".to_owned());
    env.insert("COLORTERM".to_owned(), "truecolor".to_owned());
    env.insert("TERM_PROGRAM".to_owned(), "Tero".to_owned());
    let options = Options {
        // The user's shell as a login shell, started directly. alacritty's
        // default on macOS goes through `/usr/bin/login`, which is setuid
        // root: Tero could not hang it up, and closing a tab would wait on
        // it for ever.
        shell: Some(Program::new(shell, args)),
        working_directory: directories::BaseDirs::new().map(|d| d.home_dir().to_path_buf()),
        drain_on_exit: false,
        env: std::mem::take(env),
    };
    let pty = tty::new(&options, size(cols, rows), 0).context("starting a local shell")?;
    // The PTY's end is already non-blocking; tokio waits for it.
    let file = pty.file().try_clone()?;
    // SAFETY: `file` owns its descriptor (a fresh `dup`), and the AsyncFd
    // owns `file`, so the descriptor stays open and unchanged for as long
    // as it is registered.
    let fd = unsafe { AsyncFd::register(file) }.map_err(|e| e.into_parts().1)?;
    let mut session = Hangup { io: Some(fd), pty };
    let (in_tx, mut in_rx) = mpsc::unbounded_channel();
    let (ev_tx, ev_rx) = mpsc::unbounded_channel();

    tokio::spawn(async move {
        let mut buf = vec![0u8; CHUNK];
        let mut by_you = false;
        let Hangup { io, pty } = &mut session;
        let Some(fd) = io.as_ref() else { return };
        loop {
            tokio::select! {
                ready = fd.readable() => {
                    let Ok(mut guard) = ready else { break };
                    match guard.try_io(|f| f.get_ref().read(&mut buf)) {
                        // End of file, or EIO once the shell has exited.
                        Ok(Ok(0) | Err(_)) => break,
                        Ok(Ok(n)) => {
                            if ev_tx.send(ShellEvent::Output(buf[..n].to_vec())).is_err() {
                                break;
                            }
                        }
                        Err(_would_block) => {}
                    }
                }
                cmd = in_rx.recv() => match cmd {
                    Some(ShellInput::Data(d)) => {
                        if write_all(fd, &d).await.is_err() {
                            break;
                        }
                    }
                    Some(ShellInput::Resize { cols, rows }) => {
                        pty.on_resize(size(clamp(cols), clamp(rows)));
                    }
                    Some(ShellInput::Close) | None => {
                        by_you = true;
                        break;
                    }
                },
            }
        }
        // Reaping waits on the process: off the async threads.
        let _ = tokio::task::spawn_blocking(move || drop(session)).await;
        let _ = ev_tx.send(ShellEvent::Ended(if by_you {
            Ending::ClosedByYou
        } else {
            Ending::ChannelClosed
        }));
    });
    Ok(Shell {
        input: in_tx,
        events: ev_rx,
    })
}

/// The PTY and Tero's handle on it, ended like a terminal window
/// closing, however it is dropped (the shell exiting, its tab closing, or
/// the runtime shutting down).
///
/// `Pty`'s own drop sends SIGHUP to its child and then waits for it while
/// the PTY is still open, so a shell blocked writing a prompt nobody reads
/// keeps it waiting for ever. Here the PTY is closed first: the shell's
/// writes fail and the terminal hangs up, so it exits; then `Pty`'s drop
/// (which runs after this one) reaps it.
struct Hangup {
    io: Option<AsyncFd<File>>,
    pty: Pty,
}

impl Drop for Hangup {
    fn drop(&mut self) {
        // Tero's own copy of the PTY first.
        self.io = None;
        // Then `Pty`'s: its descriptor now points at /dev/null, so the
        // PTY itself is closed while `Pty` still owns a valid descriptor.
        if let Ok(null) = File::open("/dev/null") {
            // SAFETY: both descriptors are open; `dup2` swaps what the
            // second one refers to without freeing its number.
            unsafe {
                libc::dup2(null.as_raw_fd(), self.pty.file().as_raw_fd());
            }
        }
        if let Ok(pid) = i32::try_from(self.pty.child().id()) {
            // SAFETY: `kill` only sends a signal; the shell leads its own
            // session and process group (a negative pid).
            unsafe {
                libc::kill(-pid, libc::SIGHUP);
            }
        }
    }
}

/// The user's login shell: `$SHELL`, else the account's entry in the
/// password database, else `/bin/sh`.
fn login_shell() -> String {
    if let Ok(shell) = std::env::var("SHELL")
        && !shell.is_empty()
    {
        return shell;
    }
    account_shell().unwrap_or_else(|| "/bin/sh".to_owned())
}

fn account_shell() -> Option<String> {
    // SAFETY: `passwd` is plain C data; all zeros is a valid (empty) value.
    let mut entry: libc::passwd = unsafe { std::mem::zeroed() };
    let mut buf = vec![0 as libc::c_char; 4096];
    let mut found: *mut libc::passwd = std::ptr::null_mut();
    // SAFETY: `getpwuid_r` writes the entry into `entry` and its strings
    // into `buf`, both owned here and alive while they are read.
    let rc = unsafe {
        libc::getpwuid_r(
            libc::getuid(),
            &mut entry,
            buf.as_mut_ptr(),
            buf.len(),
            &mut found,
        )
    };
    if rc != 0 || found.is_null() || entry.pw_shell.is_null() {
        return None;
    }
    // SAFETY: a non-null `pw_shell` points at a NUL-ended string in `buf`.
    let shell = unsafe { std::ffi::CStr::from_ptr(entry.pw_shell) };
    let shell = shell.to_str().ok()?;
    (!shell.is_empty()).then(|| shell.to_owned())
}

fn clamp(n: u32) -> u16 {
    u16::try_from(n).unwrap_or(u16::MAX).max(1)
}

async fn write_all(fd: &AsyncFd<File>, mut data: &[u8]) -> io::Result<()> {
    while !data.is_empty() {
        let mut guard = fd.writable().await?;
        match guard.try_io(|f| f.get_ref().write(data)) {
            Ok(Ok(n)) => data = &data[n..],
            Ok(Err(e)) => return Err(e),
            Err(_would_block) => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Everything the shell prints until `want` shows up (or 10 s pass).
    async fn read_until(shell: &mut Shell, want: &str) -> String {
        let mut seen = String::new();
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        while !seen.contains(want) {
            match tokio::time::timeout_at(deadline, shell.events.recv()).await {
                Ok(Some(ShellEvent::Output(b))) => seen.push_str(&String::from_utf8_lossy(&b)),
                _ => break,
            }
        }
        seen
    }

    #[test]
    fn the_login_shell_is_a_real_program() {
        let shell = login_shell();
        assert!(std::path::Path::new(&shell).is_absolute(), "{shell}");
        let from_account = account_shell().unwrap();
        assert!(
            std::path::Path::new(&from_account).exists(),
            "{from_account}"
        );
    }

    #[test]
    fn shutting_the_runtime_down_with_a_shell_open_does_not_hang() {
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            let shell = rt.block_on(async { spawn(80, 24, Reports::Nothing).unwrap() });
            // The task, and the PTY in it, are dropped with the runtime.
            drop(rt);
            drop(shell);
            let _ = done_tx.send(());
        });
        assert!(done_rx.recv_timeout(Duration::from_secs(10)).is_ok());
    }

    #[tokio::test]
    async fn closing_a_local_shell_ends_it_without_waiting_for_ever() {
        let mut shell = spawn(80, 24, Reports::Nothing).unwrap();
        // Something running, as a shell usually has.
        shell
            .input
            .send(ShellInput::Data(b"sleep 600\n".to_vec()))
            .unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        shell.input.send(ShellInput::Close).unwrap();
        let ended = tokio::time::timeout(Duration::from_secs(10), async {
            while let Some(ev) = shell.events.recv().await {
                if matches!(ev, ShellEvent::Ended(_)) {
                    return true;
                }
            }
            false
        })
        .await;
        assert_eq!(ended, Ok(true));
    }

    #[tokio::test]
    async fn a_local_shell_runs_commands_resizes_and_ends() {
        let mut shell = spawn(80, 24, Reports::Nothing).unwrap();
        shell
            .input
            .send(ShellInput::Data(b"echo tero-$((40+2))\n".to_vec()))
            .unwrap();
        assert!(read_until(&mut shell, "tero-42").await.contains("tero-42"));

        shell
            .input
            .send(ShellInput::Resize {
                cols: 101,
                rows: 33,
            })
            .unwrap();
        shell
            .input
            .send(ShellInput::Data(b"stty size\n".to_vec()))
            .unwrap();
        assert!(read_until(&mut shell, "33 101").await.contains("33 101"));

        shell
            .input
            .send(ShellInput::Data(b"exit\n".to_vec()))
            .unwrap();
        let ended = tokio::time::timeout(Duration::from_secs(10), async {
            while let Some(ev) = shell.events.recv().await {
                if matches!(ev, ShellEvent::Ended(_)) {
                    return true;
                }
            }
            false
        })
        .await;
        assert_eq!(ended, Ok(true));
    }

    /// What `shell` prints when started to report and given `typed`.
    async fn reported(shell: &str, zsh: Option<&std::path::Path>, typed: &str) -> String {
        let (args, mut env) = start::here(shell, zsh);
        let mut s = run(shell.to_owned(), args, &mut env, 80, 24).unwrap();
        let mut seen = read_until(&mut s, "133;B").await;
        s.input
            .send(ShellInput::Data(typed.as_bytes().to_vec()))
            .unwrap();
        seen += &read_until(&mut s, "133;D;7").await;
        seen
    }

    #[tokio::test]
    async fn bash_and_zsh_report_each_command_and_how_it_ended() {
        let tero = std::env::temp_dir().join(format!("tero-start-{}", std::process::id()));
        let zsh = start::zsh_dir(&tero).unwrap();
        for shell in ["/bin/bash", "/bin/zsh"] {
            if !std::path::Path::new(shell).exists() {
                continue;
            }
            let seen = reported(shell, Some(&zsh), "sh -c 'exit 7'\n").await;
            let at = |mark: &str| seen.find(mark).unwrap_or_else(|| panic!("{shell} {mark}"));
            assert!(at("\x1b]7;file://") < at("\x1b]133;A"), "{shell}");
            assert!(at("\x1b]133;A") < at("\x1b]133;B"), "{shell}");
            assert!(at("\x1b]133;B") < at("\x1b]133;C"), "{shell}");
            assert!(at("\x1b]133;C") < at("\x1b]133;D;7"), "{shell}");
        }
        std::fs::remove_dir_all(&tero).unwrap();
    }
}

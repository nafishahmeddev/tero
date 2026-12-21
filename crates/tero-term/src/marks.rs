//! Commands as the shell reports them: OSC 133 marks say where a prompt
//! starts (`A`) and ends (`B`), a command starts (`C`) and how it ended
//! (`D;status`); OSC 7 says the folder. Programs report progress with
//! OSC 9;4 and raise notifications with OSC 9 and OSC 777;notify. [`Watch`] follows them to know
//! what ran last, what it printed and whether it failed. For a shell
//! that sends none, it goes by the screen ([`guess`](crate::guess)). It
//! exists only while something asks for it
//! ([`Terminal::watch`](crate::Terminal)).
use crate::guess;
use crate::model::{GridSize, Listener, Output};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::{Config, Term};
use alacritty_terminal::vte::ansi::{Handler, Processor};
use std::collections::VecDeque;

const ESC: u8 = 0x1b;
const BEL: u8 = 0x07;
/// The longest mark read; a command line it carries can be long.
const MARK_MAX: usize = 16 * 1024;
/// What is kept of a command's output: its end, where errors are.
const OUTPUT_KEPT: usize = 64 * 1024;
/// Interrupted (Ctrl+C) and suspended (Ctrl+Z): the person's own doing.
const BY_HAND: [i32; 2] = [130, 148];

/// How many of the last commands are remembered.
const REMEMBERED: usize = 6;

/// A command that ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ran {
    /// Counts up from 1 in each session.
    pub number: u64,
    /// The line as typed, when it is known.
    pub command: Option<String>,
    /// The folder it was started in, when the shell says it.
    pub folder: Option<String>,
    /// What it printed, as bytes off the wire.
    pub output: Vec<u8>,
    /// It printed more than is kept, and `output` is the end of it.
    pub cut: bool,
    /// Its exit code, when the shell said it.
    pub exit: Option<i32>,
    /// How it failed, in a few words, if it did: "Exit 5",
    /// "Command not found".
    pub failed: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Mark {
    /// A prompt is about to be drawn.
    Prompt,
    /// The prompt is drawn; typing starts here.
    Input,
    /// The command started, with its line when the shell says it.
    Started(Option<String>),
    /// The command ended, with its status when the shell says it.
    Ended(Option<i32>),
    /// The folder the shell is in.
    Folder(String),
    /// A program's progress (OSC 9;4); `None` removes it.
    Progress(Option<Progress>),
    /// A program asks for a notification (OSC 9, OSC 777;notify).
    Notify { title: Option<String>, body: String },
}

/// How far a program says it is (OSC 9;4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    /// This much of 100 done.
    Value(u8),
    /// It failed, at this much if it said.
    Error(Option<u8>),
    /// Working, no amount.
    Busy,
    /// Paused at this much.
    Paused(u8),
}

/// The progress an OSC 9;4 state and value say: `None` to remove it,
/// `Some(None)` for a state Tero doesn't know (ignored).
fn progress(state: &str, value: Option<&str>) -> Option<Option<Progress>> {
    let amount = value
        .and_then(|v| v.trim().parse::<u32>().ok())
        .map(|v| v.min(100) as u8);
    Some(match state.trim() {
        "0" => None,
        "1" => Some(Progress::Value(amount.unwrap_or(0))),
        "2" => Some(Progress::Error(amount)),
        "3" => Some(Progress::Busy),
        "4" => Some(Progress::Paused(amount.unwrap_or(0))),
        _ => return None,
    })
}

/// Finds marks in the shell's bytes, across however they are cut up.
#[derive(Debug, Default)]
struct Scanner {
    at: At,
    body: Vec<u8>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum At {
    #[default]
    Text,
    Escape,
    /// In an OSC string.
    Osc,
    /// An escape inside it: `\` ends the string.
    OscEscape,
}

impl Scanner {
    /// Reads up to and including the next mark: how many bytes that
    /// took (all of them when there is none), and the mark.
    fn next(&mut self, bytes: &[u8]) -> (usize, Option<Mark>) {
        let mut i = 0;
        while i < bytes.len() {
            let b = bytes[i];
            i += 1;
            match self.at {
                At::Text => {
                    // Straight to the next escape.
                    match bytes[i - 1..].iter().position(|b| *b == ESC) {
                        Some(n) => {
                            i += n;
                            self.at = At::Escape;
                        }
                        None => return (bytes.len(), None),
                    }
                }
                At::Escape => {
                    self.body.clear();
                    self.at = match b {
                        b']' => At::Osc,
                        ESC => At::Escape,
                        _ => At::Text,
                    };
                }
                At::Osc if b == BEL => {
                    self.at = At::Text;
                    if let Some(m) = read(&self.body) {
                        return (i, Some(m));
                    }
                }
                At::Osc if b == ESC => self.at = At::OscEscape,
                At::Osc => {
                    if self.body.len() < MARK_MAX {
                        self.body.push(b);
                    }
                }
                At::OscEscape => {
                    self.at = match b {
                        b']' => At::Osc,
                        ESC => At::Escape,
                        _ => At::Text,
                    };
                    let mark = read(&self.body);
                    self.body.clear();
                    if b == b'\\'
                        && let Some(m) = mark
                    {
                        return (i, Some(m));
                    }
                }
            }
        }
        (bytes.len(), None)
    }
}

/// The mark an OSC string holds, if it is one.
fn read(body: &[u8]) -> Option<Mark> {
    let body = std::str::from_utf8(body).ok()?;
    if let Some(url) = body.strip_prefix("7;file://") {
        return percent_decoded(&url[url.find('/')?..]).map(Mark::Folder);
    }
    if let Some(rest) = body.strip_prefix("9;") {
        // "9;4;state;value" is progress; "9;<number>;…" is another
        // program command, ignored; anything else is a notification.
        if let Some(p) = rest.strip_prefix("4;") {
            let mut p = p.split(';');
            return progress(p.next()?, p.next()).map(Mark::Progress);
        }
        let first = rest.split(';').next().unwrap_or_default();
        if rest.contains(';') && first.parse::<u32>().is_ok() {
            return None;
        }
        let body = rest.trim();
        return (!body.is_empty()).then(|| Mark::Notify {
            title: None,
            body: body.to_owned(),
        });
    }
    if let Some(rest) = body.strip_prefix("777;notify;") {
        let (title, text) = rest.split_once(';').unwrap_or((rest, ""));
        let (title, text) = (title.trim(), text.trim());
        return (!title.is_empty() || !text.is_empty()).then(|| Mark::Notify {
            title: (!title.is_empty()).then(|| title.to_owned()),
            body: text.to_owned(),
        });
    }
    let mut parts = body.split(';');
    if parts.next()? != "133" {
        return None;
    }
    match parts.next()? {
        "A" => Some(Mark::Prompt),
        "B" => Some(Mark::Input),
        "C" => Some(Mark::Started(
            parts
                .find_map(|p| p.strip_prefix("cmdline_url="))
                .and_then(percent_decoded),
        )),
        "D" => Some(Mark::Ended(parts.next().and_then(|s| s.parse().ok()))),
        _ => None,
    }
}

fn percent_decoded(text: &str) -> Option<String> {
    let mut out = Vec::with_capacity(text.len());
    let mut bytes = text.bytes();
    while let Some(b) = bytes.next() {
        if b != b'%' {
            out.push(b);
            continue;
        }
        let digit = |b: Option<u8>| (b? as char).to_digit(16);
        let (high, low) = (digit(bytes.next())?, digit(bytes.next())?);
        out.push((high * 16 + low) as u8);
    }
    String::from_utf8(out).ok().filter(|s| !s.trim().is_empty())
}

/// The line being typed, replayed on a small screen of its own: an
/// editing shell moves back and redraws, so its bytes are not the line.
struct Typed {
    term: Term<Listener>,
    parser: Processor,
    from: usize,
}

impl Typed {
    const LINES: usize = 16;
    /// The row it starts on, with room above for a prompt redrawn.
    const ROW: i32 = 8;
    const HISTORY: usize = 64;

    fn at(column: usize, columns: usize) -> Self {
        let size = GridSize {
            columns,
            lines: Self::LINES,
        };
        let config = Config {
            scrolling_history: Self::HISTORY,
            ..Config::default()
        };
        let mut term = Term::new(config, &size, Listener::default());
        term.goto(Self::ROW, column);
        Self {
            term,
            parser: Processor::new(),
            from: column,
        }
    }

    /// The line, from where typing started to the cursor.
    fn line(&self) -> Option<String> {
        let grid = self.term.grid();
        let gone = (grid.total_lines() - grid.screen_lines()) as i32;
        let start = Point::new(Line(Self::ROW - gone), Column(self.from));
        let end = grid.cursor.point;
        if start >= end || -start.line.0 > gone {
            return None;
        }
        let text = self.term.bounds_to_string(start, end);
        let text = text.trim();
        (!text.is_empty()).then(|| text.to_owned())
    }
}

#[derive(Default)]
enum Stage {
    /// Before any mark.
    #[default]
    Idle,
    /// A prompt is being drawn; the line ends in it so far.
    Prompting(usize),
    Typing(Box<Typed>),
    Running {
        command: Option<String>,
        folder: Option<String>,
        output: Vec<u8>,
        cut: bool,
        /// Told from the screen, not by the shell.
        guessed: bool,
        /// The end of the command may still be echoed.
        echoes: bool,
    },
}

/// Whether a shell waits for a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prompt {
    /// At its prompt, with nothing typed.
    Empty,
    /// Something is typed there.
    Typed,
    /// A program runs, or it can't be told.
    Busy,
}

/// Follows a shell's commands.
#[derive(Default)]
pub(crate) struct Watch {
    scanner: Scanner,
    stage: Stage,
    /// The shell reports its commands.
    pub reports: bool,
    /// Rows its prompt takes above the line that is typed on.
    prompt_rows: usize,
    pub folder: Option<String>,
    /// The last command failed, and nobody dismissed it.
    pub failed: bool,
    /// The last commands that ended, oldest first.
    pub ran: VecDeque<Ran>,
    count: u64,
    /// What a running program last said of its progress.
    pub progress: Option<Progress>,
}

/// `command` as Return found it, with what of it was still to be echoed.
fn whole(mut command: Option<String>, output: &[u8], echoes: bool) -> Option<String> {
    if echoes && let Some(end) = output.iter().position(|b| *b == b'\n') {
        let echo = String::from_utf8_lossy(&output[..end]);
        let echo = echo.trim_end_matches('\r');
        if let Some(c) = command
            .as_mut()
            .filter(|_| !echo.contains(char::is_control))
        {
            c.push_str(echo);
        }
    }
    command
}

impl Watch {
    /// Rows of the prompt above the cursor's line.
    pub fn prompt_above(&self) -> usize {
        match &self.stage {
            Stage::Typing(_) => self.prompt_rows,
            Stage::Prompting(rows) => *rows,
            Stage::Idle | Stage::Running { .. } => 0,
        }
    }

    /// How much of `bytes` to draw next, and the mark it ends with.
    pub fn next(&mut self, bytes: &[u8]) -> (usize, Option<Mark>) {
        let (n, mark) = self.scanner.next(bytes);
        match &mut self.stage {
            Stage::Idle => {}
            Stage::Prompting(rows) => *rows += bytes[..n].iter().filter(|b| **b == b'\n').count(),
            Stage::Typing(t) => t.parser.advance(&mut t.term, &bytes[..n]),
            Stage::Running { output, cut, .. } => {
                output.extend_from_slice(&bytes[..n]);
                if output.len() > 2 * OUTPUT_KEPT {
                    *cut |= keep_end(output);
                }
            }
        }
        (n, mark)
    }

    /// A mark was reached, with the cursor at `column` of `columns`.
    pub fn reached(&mut self, mark: Mark, column: usize, columns: usize) -> Option<Output> {
        match mark {
            Mark::Folder(f) => {
                self.folder = Some(f);
                return None;
            }
            Mark::Progress(p) => {
                self.progress = p;
                return None;
            }
            Mark::Notify { title, body } => return Some(Output::Notify { title, body }),
            _ => {}
        }
        self.reports = true;
        match mark {
            Mark::Folder(_) | Mark::Progress(_) | Mark::Notify { .. } => None,
            Mark::Prompt => {
                self.stage = Stage::Prompting(0);
                None
            }
            Mark::Input => {
                self.prompt_rows = match &self.stage {
                    Stage::Prompting(rows) => *rows,
                    _ => 0,
                };
                self.stage = Stage::Typing(Box::new(Typed::at(column, columns)));
                None
            }
            Mark::Started(told) => {
                let typed = match &self.stage {
                    // Said twice: the shell had its own way to say it.
                    Stage::Running { guessed: false, .. } => return None,
                    Stage::Typing(t) => t.line(),
                    // Return was pressed before the shell's first mark.
                    Stage::Running {
                        command,
                        output,
                        echoes,
                        ..
                    } => whole(command.clone(), output, *echoes),
                    _ => None,
                };
                Some(self.start(told.or(typed), false, false))
            }
            Mark::Ended(exit) => self.end(exit),
        }
    }

    fn start(&mut self, command: Option<String>, guessed: bool, echoes: bool) -> Output {
        self.failed = false;
        self.stage = Stage::Running {
            command,
            folder: self.folder.clone(),
            output: Vec::new(),
            cut: false,
            guessed,
            echoes,
        };
        Output::Started
    }

    fn end(&mut self, exit: Option<i32>) -> Option<Output> {
        self.progress = None;
        // An end with no start is a prompt drawn again.
        if !matches!(self.stage, Stage::Running { .. }) {
            return None;
        }
        let Stage::Running {
            command,
            folder,
            mut output,
            mut cut,
            guessed,
            echoes,
        } = std::mem::take(&mut self.stage)
        else {
            return None;
        };
        let command = whole(command, &output, echoes);
        if guessed {
            // The prompt that ended it is not its output.
            let line = output.iter().rposition(|b| *b == b'\n');
            output.truncate(line.map_or(0, |n| n + 1));
        }
        cut |= keep_end(&mut output);
        let failed = match exit {
            Some(0) => None,
            Some(e) if BY_HAND.contains(&e) => None,
            // Silent failures (a grep with no match) say nothing there
            // is to fix.
            Some(e) => printed(&output).then(|| format!("Exit {e}")),
            None => command
                .as_deref()
                .and_then(|c| guess::error(c, &String::from_utf8_lossy(&output)))
                .map(str::to_owned),
        };
        self.failed = failed.is_some();
        self.count += 1;
        if self.ran.len() == REMEMBERED {
            self.ran.pop_front();
        }
        self.ran.push_back(Ran {
            number: self.count,
            command,
            folder,
            output,
            cut,
            exit,
            failed,
        });
        Some(Output::Ended)
    }

    /// Return was pressed, for a shell that reports nothing. `line` is
    /// the cursor's, up to it.
    pub fn entered(&mut self, line: &str) -> Option<Output> {
        if self.reports || !matches!(self.stage, Stage::Idle) {
            return None;
        }
        let (_, command) = guess::typed(line)?;
        Some(self.start(Some(command.to_owned()), true, true))
    }

    /// `command` is sent whole, with its Return.
    pub fn sending(&mut self, command: &str) -> Option<Output> {
        if self.reports || !matches!(self.stage, Stage::Idle) {
            return None;
        }
        Some(self.start(Some(command.to_owned()), true, false))
    }

    /// All that came was drawn, and the cursor's line is `line`: whether
    /// a command that was guessed at has ended.
    pub fn drawn(&mut self, line: impl FnOnce() -> String) -> Option<Output> {
        match &self.stage {
            Stage::Running {
                guessed: true,
                output,
                ..
            } if output.contains(&b'\n') && guess::is_prompt(&line()) => self.end(None),
            _ => None,
        }
    }

    /// Whether the shell waits for a command, by its marks, or by the
    /// cursor's `line` when it has none (or a shell in it has none).
    pub fn prompt(&self, line: &str) -> Prompt {
        match &self.stage {
            Stage::Typing(t) if t.line().is_some() => Prompt::Typed,
            Stage::Typing(_) => Prompt::Empty,
            Stage::Prompting(_) => Prompt::Busy,
            Stage::Idle | Stage::Running { .. } if guess::is_prompt(line) => Prompt::Empty,
            Stage::Idle if guess::typed(line).is_some() => Prompt::Typed,
            Stage::Idle | Stage::Running { .. } => Prompt::Busy,
        }
    }

    /// The command the shell said is running, as typed: `Some(None)` when
    /// it said one runs but not what.
    pub fn running(&self) -> Option<Option<&str>> {
        match &self.stage {
            Stage::Running {
                command,
                guessed: false,
                ..
            } => Some(command.as_deref()),
            _ => None,
        }
    }

    /// The last command, if it failed.
    pub fn failure(&self) -> Option<&Ran> {
        self.ran.back().filter(|_| self.failed)
    }
}

/// Whether anything but marks, codes and blank space is in `output`.
fn printed(output: &[u8]) -> bool {
    let mut screen = Typed::at(0, 80);
    let end = &output[output.len().saturating_sub(4096)..];
    screen.parser.advance(&mut screen.term, end);
    let grid = screen.term.grid();
    let top = Line(-((grid.total_lines() - grid.screen_lines()) as i32));
    let bottom = Point::new(Line(Typed::LINES as i32 - 1), Column(79));
    !screen
        .term
        .bounds_to_string(Point::new(top, Column(0)), bottom)
        .trim()
        .is_empty()
}

/// Cut `output` to its end, from the start of a line, if it is too long.
fn keep_end(output: &mut Vec<u8>) -> bool {
    if output.len() <= OUTPUT_KEPT {
        return false;
    }
    let from = output.len() - OUTPUT_KEPT;
    let line = output[from..].iter().position(|b| *b == b'\n');
    output.drain(..line.map_or(from, |n| from + n + 1));
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Options, Terminal};

    fn watched() -> Terminal {
        let mut t = Terminal::new(40, 6, Options::default());
        t.watch(true);
        t
    }

    const PROMPT: &str = "\x1b]133;A\x07web$ \x1b]133;B\x07";

    fn run(t: &mut Terminal, typed: &str, output: &str, end: &str) {
        t.feed(format!("{PROMPT}{typed}\r\n\x1b]133;C\x07{output}\x1b]133;D{end}\x07").as_bytes());
    }

    #[test]
    fn programs_report_progress_until_it_is_removed_or_they_end() {
        let mut t = watched();
        t.feed(format!("{PROMPT}cargo build\r\n\x1b]133;C\x07").as_bytes());
        t.feed(b"\x1b]9;4;1;45\x07");
        assert_eq!(t.progress(), Some(Progress::Value(45)));
        t.feed(b"\x1b]9;4;1;250\x1b\\");
        assert_eq!(t.progress(), Some(Progress::Value(100)), "over 100 is 100");
        t.feed(b"\x1b]9;4;2\x07");
        assert_eq!(t.progress(), Some(Progress::Error(None)));
        t.feed(b"\x1b]9;4;4;20\x07");
        assert_eq!(t.progress(), Some(Progress::Paused(20)));
        t.feed(b"\x1b]9;4;3\x07");
        assert_eq!(t.progress(), Some(Progress::Busy));
        t.feed(b"\x1b]9;4;7;1\x07");
        assert_eq!(
            t.progress(),
            Some(Progress::Busy),
            "an unknown state is ignored"
        );
        t.feed(b"\x1b]9;4;0\x07");
        assert_eq!(t.progress(), None);
        t.feed(b"\x1b]9;4;1;10\x07");
        t.feed(b"\x1b]133;D;0\x07");
        assert_eq!(t.progress(), None, "it clears when the command ends");
        t.feed(b"\x1b]9;4;1;10\x07");
        t.clear_progress();
        assert_eq!(t.progress(), None);
    }

    #[test]
    fn programs_ask_for_notifications_in_two_ways() {
        let mut t = watched();
        assert_eq!(
            t.feed(b"\x1b]9;Build finished\x07"),
            [Output::Notify {
                title: None,
                body: "Build finished".into()
            }]
        );
        assert_eq!(
            t.feed(b"\x1b]777;notify;Deploy;All 12 hosts updated\x1b\\"),
            [Output::Notify {
                title: Some("Deploy".into()),
                body: "All 12 hosts updated".into()
            }]
        );
        // OSC 9 with a number and ';' is another program command.
        assert!(t.feed(b"\x1b]9;1;300\x07").is_empty());
        assert!(t.feed(b"\x1b]9;   \x07").is_empty());
    }

    #[test]
    fn a_running_command_is_known_and_asks_only_on_a_line_that_asks() {
        let mut t = watched();
        assert_eq!(t.running(), None);
        t.feed(format!("{PROMPT}sudo apt upgrade\r\n\x1b]133;C\x07").as_bytes());
        assert_eq!(t.running(), Some(Some("sudo apt upgrade")));
        t.feed(b"Reading package lists... Done\r\n");
        assert!(!t.asks());
        t.feed(b"[sudo] password for deploy: ");
        assert!(t.asks());
        t.feed(b"\r\nDo you want to continue? [Y/n] ");
        assert!(t.asks());
        // A full-screen program never asks.
        t.feed(b"\x1b[?1049hPick: ");
        assert!(!t.asks());
        t.feed(b"\x1b[?1049l\x1b]133;D;0\x07");
        assert_eq!(t.running(), None);
        assert!(!t.asks());
    }

    #[test]
    fn a_shell_that_does_not_report_never_runs_or_asks() {
        let mut t = Terminal::new(40, 6, Options::default());
        t.feed(b"web$ sudo ls\r\nPassword: ");
        assert_eq!(t.running(), None);
        assert!(!t.asks());
    }

    #[test]
    fn a_failed_command_is_kept_with_its_line_output_and_status() {
        let mut t = watched();
        run(&mut t, "ls nope", "ls: nope: No such file\r\n", ";2");
        let f = t.failed().expect("failed");
        assert_eq!(f.command.as_deref(), Some("ls nope"));
        assert_eq!((f.exit, f.failed.as_deref()), (Some(2), Some("Exit 2")));
        assert!(String::from_utf8_lossy(&f.output).contains("No such file"));
        assert!(!f.cut);
    }

    #[test]
    fn watched_from_the_middle_of_a_session_the_first_line_is_known() {
        let mut t = Terminal::new(40, 6, Options::default());
        t.feed(format!("{PROMPT}./migr").as_bytes());
        t.watch(true);
        // The end of the line is echoed after Return.
        t.entered();
        t.feed(b"ate.sh\r\n\x1b]133;C\x07refused\r\n\x1b]133;D;2\x07");
        let f = t.failed().expect("failed");
        assert_eq!(f.command.as_deref(), Some("./migrate.sh"));
        assert_eq!(f.exit, Some(2));
    }

    #[test]
    fn it_goes_when_the_next_command_starts_and_when_dismissed() {
        let mut t = watched();
        run(&mut t, "false", "no\r\n", ";1");
        assert!(t.failed().is_some());
        // The next prompt alone leaves it.
        t.feed(PROMPT.as_bytes());
        assert!(t.failed().is_some());
        t.feed(b"ls\r\n\x1b]133;C\x07");
        assert!(t.failed().is_none());
        run(&mut t, "false", "no\r\n", ";1");
        t.dismiss_failed();
        assert!(t.failed().is_none());
    }

    #[test]
    fn success_silence_and_interrupts_are_not_failures() {
        let mut t = watched();
        run(&mut t, "ls", "a b\r\n", ";0");
        assert!(t.failed().is_none());
        run(&mut t, "grep x y", "", ";1");
        assert!(t.failed().is_none(), "nothing was printed");
        run(&mut t, "grep x y", "\x1b[0m\r\n", ";1");
        assert!(t.failed().is_none(), "only codes were printed");
        run(&mut t, "sleep 9", "^C\r\n", ";130");
        assert!(t.failed().is_none());
        run(&mut t, "ls", "odd\r\n", "");
        assert!(t.failed().is_none(), "no status was given");
    }

    #[test]
    fn the_line_is_what_the_screen_showed_not_the_keys() {
        let mut t = watched();
        // "lss", a backspace, " -l", then a redraw from the start.
        run(&mut t, "lss\x08 \x08 -l\x1b[5D\x1b[Kls -la", "x\r\n", ";1");
        assert_eq!(
            t.failed().and_then(|f| f.command.as_deref()),
            Some("ls -la")
        );
    }

    #[test]
    fn a_long_line_that_wraps_is_one_line() {
        let mut t = watched();
        let long = format!("echo {}", "word ".repeat(30).trim_end());
        run(&mut t, &long, "x\r\n", ";1");
        assert_eq!(
            t.failed().and_then(|f| f.command.clone()).as_deref(),
            Some(long.as_str())
        );
    }

    #[test]
    fn marks_are_found_however_the_bytes_are_cut() {
        let all = format!(
            "{PROMPT}ls nope\r\n\x1b]133;C\x1b\\\x1b[31mnope\x1b[0m\r\n\x1b]0;title\x07\x1b]133;D;2\x1b\\"
        );
        for size in 1..9 {
            let mut t = watched();
            for piece in all.as_bytes().chunks(size) {
                t.feed(piece);
            }
            let f = t.failed().expect("failed");
            assert_eq!((f.command.as_deref(), f.exit), (Some("ls nope"), Some(2)));
        }
    }

    #[test]
    fn a_line_the_shell_spells_out_is_taken_as_given() {
        let mut t = watched();
        t.feed(b"\x1b]133;C;cmdline_url=cat%20%27a%20b%27\x07oops\r\n\x1b]133;D;1\x07");
        assert_eq!(
            t.failed().and_then(|f| f.command.as_deref()),
            Some("cat 'a b'")
        );
    }

    #[test]
    fn the_last_commands_are_remembered_with_the_folder() {
        let mut t = watched();
        assert!(!t.reports());
        for i in 0..9 {
            run(&mut t, &format!("echo {i}"), "x\r\n", ";0");
        }
        t.feed(b"\x1b]7;file://web-1/var/www%20x\x07");
        assert!(t.reports());
        assert_eq!(t.folder(), Some("/var/www x"));
        let seen: Vec<_> = t.ran().filter_map(|r| r.command.as_deref()).collect();
        assert_eq!(
            seen,
            ["echo 3", "echo 4", "echo 5", "echo 6", "echo 7", "echo 8"]
        );
        assert_eq!(t.ran().next_back().map(|r| r.number), Some(9));
    }

    #[test]
    fn a_start_said_twice_is_one_command() {
        let mut t = watched();
        t.feed(format!("{PROMPT}ls nope\r\n").as_bytes());
        assert_eq!(t.feed(b"\x1b]133;C\x07\x1b]133;C\x07"), [Output::Started]);
        assert_eq!(
            t.feed(b"nope\r\n\x1b]133;D;2\x07\x1b]133;D;2\x07"),
            [Output::Ended]
        );
        assert_eq!(
            t.failed().and_then(|f| f.command.as_deref()),
            Some("ls nope")
        );
    }

    #[test]
    fn long_output_keeps_its_end() {
        let mut t = watched();
        let lines: String = (0..40_000).map(|i| format!("line {i}\r\n")).collect();
        run(&mut t, "make", &lines, ";2");
        let f = t.failed().expect("failed");
        assert!(f.cut && f.output.len() <= OUTPUT_KEPT);
        assert!(f.output.starts_with(b"line "));
        assert!(String::from_utf8_lossy(&f.output).contains("line 39999"));
    }

    #[test]
    fn nothing_is_followed_until_asked_and_nothing_kept_after() {
        let mut t = Terminal::new(40, 6, Options::default());
        run(&mut t, "false", "no\r\n", ";1");
        assert!(t.failed().is_none());
        t.watch(true);
        run(&mut t, "false", "no\r\n", ";1");
        assert!(t.failed().is_some());
        // Asking again changes nothing; turning it off forgets.
        t.watch(true);
        assert!(t.failed().is_some());
        t.watch(false);
        assert!(t.failed().is_none());
    }

    #[test]
    fn watching_draws_the_same_screen() {
        let bytes = format!("{PROMPT}ls\r\n\x1b]133;C\x07a\tb\r\n\x1b]133;D;0\x07{PROMPT}");
        let mut plain = Terminal::new(40, 6, Options::default());
        plain.feed(bytes.as_bytes());
        let mut t = watched();
        t.feed(bytes.as_bytes());
        assert_eq!(t.screen_text(), plain.screen_text());
    }
}

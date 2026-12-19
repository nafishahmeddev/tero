//! Commands as the shell reports them: OSC 133 marks say where a prompt
//! ends (`B`), a command starts (`C`) and how it ended (`D;status`).
//! [`Watch`] follows them to know the last command that failed and what
//! it printed. Without the marks it knows nothing, and it exists only
//! while something asks for it ([`Terminal::watch`](crate::Terminal)).
use crate::model::{GridSize, Listener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::{Config, Term};
use alacritty_terminal::vte::ansi::{Handler, Processor};

const ESC: u8 = 0x1b;
const BEL: u8 = 0x07;
/// The longest mark read; a command line it carries can be long.
const MARK_MAX: usize = 16 * 1024;
/// What is kept of a command's output: its end, where errors are.
const OUTPUT_KEPT: usize = 64 * 1024;
/// Interrupted (Ctrl+C) and suspended (Ctrl+Z): the person's own doing.
const BY_HAND: [i32; 2] = [130, 148];

/// A command that ended with an error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    /// The line as typed, when the shell's marks gave it.
    pub command: Option<String>,
    /// The end of what it printed, as bytes off the wire.
    pub output: Vec<u8>,
    pub exit: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Mark {
    /// The prompt is drawn; typing starts here.
    Input,
    /// The command started, with its line when the shell says it.
    Started(Option<String>),
    /// The command ended, with its status when the shell says it.
    Ended(Option<i32>),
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
    let mut parts = std::str::from_utf8(body).ok()?.split(';');
    if parts.next()? != "133" {
        return None;
    }
    match parts.next()? {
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
    /// Before any mark, or at a prompt being drawn.
    #[default]
    Idle,
    Typing(Box<Typed>),
    Running {
        command: Option<String>,
        output: Vec<u8>,
    },
}

/// Follows a shell's commands by its marks.
#[derive(Default)]
pub(crate) struct Watch {
    scanner: Scanner,
    stage: Stage,
    pub failed: Option<Failure>,
}

impl Watch {
    /// How much of `bytes` to draw next, and the mark it ends with.
    pub fn next(&mut self, bytes: &[u8]) -> (usize, Option<Mark>) {
        let (n, mark) = self.scanner.next(bytes);
        match &mut self.stage {
            Stage::Idle => {}
            Stage::Typing(t) => t.parser.advance(&mut t.term, &bytes[..n]),
            Stage::Running { output, .. } => {
                output.extend_from_slice(&bytes[..n]);
                if output.len() > 2 * OUTPUT_KEPT {
                    keep_end(output);
                }
            }
        }
        (n, mark)
    }

    /// A mark was reached, with the cursor at `column` of `columns`.
    pub fn reached(&mut self, mark: Mark, column: usize, columns: usize) {
        match mark {
            Mark::Input => self.stage = Stage::Typing(Box::new(Typed::at(column, columns))),
            Mark::Started(told) => {
                self.failed = None;
                let typed = match &self.stage {
                    Stage::Typing(t) => t.line(),
                    _ => None,
                };
                self.stage = Stage::Running {
                    command: told.or(typed),
                    output: Vec::new(),
                };
            }
            Mark::Ended(exit) => {
                // An end with no start is a prompt drawn again.
                let Stage::Running {
                    command,
                    mut output,
                } = std::mem::take(&mut self.stage)
                else {
                    return;
                };
                keep_end(&mut output);
                self.failed = exit
                    .filter(|e| *e != 0 && !BY_HAND.contains(e))
                    // Silent failures (a grep with no match) say nothing
                    // there is to fix.
                    .filter(|_| printed(&output))
                    .map(|exit| Failure {
                        command,
                        output,
                        exit,
                    });
            }
        }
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

/// Cut `output` to its end, from the start of a line.
fn keep_end(output: &mut Vec<u8>) {
    if output.len() <= OUTPUT_KEPT {
        return;
    }
    let from = output.len() - OUTPUT_KEPT;
    let line = output[from..].iter().position(|b| *b == b'\n');
    output.drain(..line.map_or(from, |n| from + n + 1));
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
    fn a_failed_command_is_kept_with_its_line_output_and_status() {
        let mut t = watched();
        run(&mut t, "ls nope", "ls: nope: No such file\r\n", ";2");
        let f = t.failed().expect("failed");
        assert_eq!(f.command.as_deref(), Some("ls nope"));
        assert_eq!(f.exit, 2);
        assert!(String::from_utf8_lossy(&f.output).contains("No such file"));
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
            assert_eq!((f.command.as_deref(), f.exit), (Some("ls nope"), 2));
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
    fn long_output_keeps_its_end() {
        let mut t = watched();
        let lines: String = (0..40_000).map(|i| format!("line {i}\r\n")).collect();
        run(&mut t, "make", &lines, ";2");
        let f = t.failed().expect("failed");
        assert!(f.output.len() <= OUTPUT_KEPT);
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

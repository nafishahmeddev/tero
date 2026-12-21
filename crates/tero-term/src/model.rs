use crate::blocks::Blocks;
use crate::marks::{Ran, Watch};
use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::ClipboardType;
use alacritty_terminal::term::{Config, Term, TermMode};
use alacritty_terminal::vte::ansi::{CursorShape, CursorStyle, Processor};
use std::sync::{Arc, Mutex};

/// Grid size in cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct GridSize {
    pub columns: usize,
    pub lines: usize,
}

impl Dimensions for GridSize {
    fn total_lines(&self) -> usize {
        self.lines
    }
    fn screen_lines(&self) -> usize {
        self.lines
    }
    fn columns(&self) -> usize {
        self.columns
    }
}

/// Collects emulator events so they can be drained after each `feed`.
#[derive(Clone, Default)]
pub(crate) struct Listener(Arc<Mutex<Vec<Event>>>);

impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        if let Ok(mut q) = self.0.lock() {
            q.push(event);
        }
    }
}

/// Something the emulator wants the host application to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Output {
    /// Bytes to send to the remote side (e.g. replies to terminal queries).
    Write(Vec<u8>),
    /// Window title changed (OSC 0/2).
    Title(String),
    /// Program rang the bell.
    Bell,
    /// A command started.
    Started,
    /// It ended: the last of [`Terminal::ran`].
    Ended,
    /// A program asks for a notification.
    Notify { title: Option<String>, body: String },
    /// A program asks to put this text on the clipboard (OSC 52).
    Copy(String),
    /// A program asked to copy more than [`COPY_MAX`] bytes.
    CopyTooBig,
}

/// The most a program may copy at once: 1 MB.
pub const COPY_MAX: usize = 1024 * 1024;

/// How a selection grows from where the pointer went down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectKind {
    /// Character by character (single click and drag).
    Chars,
    /// Whole words (double click).
    Words,
    /// Whole lines (triple click).
    Lines,
}

/// A change to the text selection. Line 0 is the top of the shell's
/// screen; those above it, in the scrollback, are negative.
/// `right_half` says whether the pointer is on the right half of the cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Select {
    Start {
        column: u16,
        line: i32,
        right_half: bool,
        kind: SelectKind,
    },
    Extend {
        column: u16,
        line: i32,
        right_half: bool,
    },
    /// The pointer was released: the selection is complete.
    Finish,
    Clear,
}

/// Default cursor shape, used until the remote program asks for another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Cursor {
    #[default]
    Block,
    Beam,
    Underline,
}

/// User preferences that shape the emulator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// Lines of history kept above the screen.
    pub scrollback: usize,
    pub cursor: Cursor,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            scrollback: 10_000,
            cursor: Cursor::Block,
        }
    }
}

impl Options {
    fn config(self) -> Config {
        let shape = match self.cursor {
            Cursor::Block => CursorShape::Block,
            Cursor::Beam => CursorShape::Beam,
            Cursor::Underline => CursorShape::Underline,
        };
        Config {
            scrolling_history: self.scrollback,
            default_cursor_style: CursorStyle {
                shape,
                blinking: false,
            },
            // Programs may ask to copy (the app decides); never to read
            // the clipboard.
            osc52: alacritty_terminal::term::Osc52::OnlyCopy,
            // Programs may turn on the progressive keyboard protocol.
            kitty_keyboard: true,
            ..Config::default()
        }
    }
}

/// Terminal emulator state.
pub struct Terminal {
    pub(crate) term: Term<Listener>,
    parser: Processor,
    events: Listener,
    size: GridSize,
    /// Follows the shell's commands, while asked to.
    pub(crate) watch: Option<Watch>,
    pub(crate) blocks: Blocks,
    scrollback: usize,
    /// Words recoloured in its text.
    pub(crate) highlights: crate::Highlights,
}

impl Terminal {
    pub fn new(columns: u16, lines: u16, options: Options) -> Self {
        let size = GridSize {
            columns: columns.max(2) as usize,
            lines: lines.max(1) as usize,
        };
        let events = Listener::default();
        Self {
            term: Term::new(options.config(), &size, events.clone()),
            parser: Processor::new(),
            events,
            size,
            watch: None,
            blocks: Blocks::default(),
            scrollback: options.scrollback,
            highlights: crate::Highlights::default(),
        }
    }

    /// The words recoloured in its text.
    pub fn set_highlights(&mut self, highlights: crate::Highlights) {
        self.highlights = highlights;
    }

    /// Apply changed preferences to a running terminal.
    pub fn set_options(&mut self, options: Options) {
        let held = self.hold();
        self.term.set_options(options.config());
        self.scrollback = options.scrollback;
        self.keep(held);
    }

    /// Feed bytes received from the remote shell.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Output> {
        let held = self.hold();
        let mut out = Vec::new();
        match &mut self.watch {
            None => self.parser.advance(&mut self.term, bytes),
            Some(watch) => {
                let mut rest = bytes;
                while !rest.is_empty() {
                    let (n, mark) = watch.next(rest);
                    self.parser.advance(&mut self.term, &rest[..n]);
                    if let Some(mark) = mark {
                        let column = self.term.grid().cursor.point.column.0;
                        out.extend(watch.reached(mark, column, self.size.columns));
                    }
                    rest = &rest[n..];
                }
            }
        }
        self.keep(held);
        if let Some(mut watch) = self.watch.take() {
            out.extend(watch.drawn(|| self.line_to_cursor()));
            self.watch = Some(watch);
        }
        out.extend(self.drain());
        out
    }

    /// Ready for a new shell on the same screen (a reconnect): whatever
    /// the old one left set is put back as a fresh terminal has it (a
    /// full-screen program's screen left, colours, mouse and paste modes,
    /// the cursor shown), and the next output starts on a line of its
    /// own. The rows already there stay.
    pub fn fresh_shell(&mut self) {
        const RESET: &[u8] = b"\x1b[?1049l\x1b[0m\x1b[?25h\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1006l\x1b[?2004l\x1b[?1l\x1b>";
        let held = self.hold();
        self.parser.advance(&mut self.term, RESET);
        if self.term.grid().cursor.point.column.0 > 0 {
            self.parser.advance(&mut self.term, b"\r\n");
        }
        self.keep(held);
        let _ = self.drain();
    }

    /// Lines of scrollback it keeps at most.
    pub(crate) fn scrollback_kept(&self) -> usize {
        self.scrollback
    }

    /// Follow the commands the shell reports (or stop, and forget them),
    /// to know the last one that failed.
    pub fn watch(&mut self, on: bool) {
        match (on, &self.watch) {
            (true, None) => self.watch = Some(Watch::default()),
            (false, Some(_)) => self.watch = None,
            _ => {}
        }
    }

    /// The last command, if it failed.
    pub fn failed(&self) -> Option<&Ran> {
        self.watch.as_ref()?.failure()
    }

    /// The last commands that ended, oldest first.
    pub fn ran(&self) -> impl DoubleEndedIterator<Item = &Ran> {
        self.watch.iter().flat_map(|w| w.ran.iter())
    }

    /// The link at `column` of `line`: one a program set (OSC 8), else a
    /// web address or a path the text shows. Text is read across the rows
    /// a long line wraps onto. A relative path needs the folder the shell
    /// reported.
    pub fn link_at(&self, column: u16, line: i32) -> Option<crate::Link> {
        use crate::links::{Found, find, resolved};
        use crate::{Link, Target};
        use alacritty_terminal::term::cell::Flags;
        let grid = self.term.grid();
        let top = -(grid.history_size() as i32);
        let bottom = self.size.lines as i32 - 1;
        let columns = self.size.columns;
        let col = usize::from(column);
        if line < top || line > bottom || col >= columns {
            return None;
        }
        let wraps = |l: i32| {
            grid[Line(l)][Column(columns - 1)]
                .flags
                .contains(Flags::WRAPLINE)
        };
        let mut first = line;
        while first > top && wraps(first - 1) {
            first -= 1;
        }
        let mut last = line;
        while last < bottom && wraps(last) {
            last += 1;
        }
        // The cells of the whole line, and where each is.
        let cells: Vec<(i32, usize)> = (first..=last)
            .flat_map(|l| (0..columns).map(move |c| (l, c)))
            .collect();
        let at = cells.iter().position(|p| *p == (line, col))?;
        let cell = |i: usize| &grid[Line(cells[i].0)][Column(cells[i].1)];
        let span = |start: usize, end: usize| {
            let after = cells.get(end).copied().unwrap_or((last, columns));
            (cells[start], after)
        };
        if let Some(set) = cell(at).hyperlink() {
            let same = |i: usize| cell(i).hyperlink().as_ref() == Some(&set);
            let start = (0..at).rev().take_while(|i| same(*i)).last().unwrap_or(at);
            let end = (at..cells.len())
                .take_while(|i| same(*i))
                .last()
                .map_or(at + 1, |i| i + 1);
            let (start, end) = span(start, end);
            return Some(Link {
                start,
                end,
                target: Target::Url(set.uri().to_owned()),
                set: true,
            });
        }
        let text: Vec<char> = (0..cells.len()).map(|i| cell(i).c).collect();
        let (start, end, found) = find(&text, at)?;
        let target = match found {
            Found::Url(u) => Target::Url(u),
            Found::Path(p) => Target::Path(resolved(&p, self.folder())?),
        };
        let (start, end) = span(start, end);
        Some(Link {
            start,
            end,
            target,
            set: false,
        })
    }

    /// The folder the shell said it is in.
    pub fn folder(&self) -> Option<&str> {
        self.watch.as_ref()?.folder.as_deref()
    }

    /// Whether the shell reports its commands, with their exit codes.
    pub fn reports(&self) -> bool {
        self.watch.as_ref().is_some_and(|w| w.reports)
    }

    pub fn dismiss_failed(&mut self) {
        if let Some(w) = &mut self.watch {
            w.failed = false;
        }
    }

    /// Whether a full-screen program (an editor, a pager) has the screen:
    /// what is typed goes to it, not to a prompt.
    pub fn full_screen(&self) -> bool {
        self.mode().contains(TermMode::ALT_SCREEN)
    }

    fn drain(&mut self) -> Vec<Output> {
        let events = match self.events.0.lock() {
            Ok(mut q) => std::mem::take(&mut *q),
            Err(_) => return Vec::new(),
        };
        events
            .into_iter()
            .filter_map(|e| match e {
                Event::PtyWrite(s) => Some(Output::Write(s.into_bytes())),
                Event::Title(t) => Some(Output::Title(t)),
                Event::ResetTitle => Some(Output::Title(String::new())),
                Event::Bell => Some(Output::Bell),
                Event::ClipboardStore(ClipboardType::Clipboard, text) => {
                    Some(if text.len() > COPY_MAX {
                        Output::CopyTooBig
                    } else {
                        Output::Copy(text)
                    })
                }
                _ => None,
            })
            .collect()
    }

    /// Resize the grid. Returns true if the size actually changed.
    pub fn resize(&mut self, columns: u16, lines: u16) -> bool {
        let size = GridSize {
            columns: columns.max(2) as usize,
            lines: lines.max(1) as usize,
        };
        if size == self.size {
            return false;
        }
        let held = self.hold();
        self.size = size;
        self.term.resize(size);
        self.keep(held);
        true
    }

    pub fn columns(&self) -> u16 {
        self.size.columns as u16
    }

    pub fn lines(&self) -> u16 {
        self.size.lines as u16
    }

    /// Scroll the viewport through history (positive = up).
    pub fn scroll(&mut self, lines: i32) {
        self.scroll_up_to(self.scrolled() + lines as f32);
    }

    /// Jump to the oldest line kept.
    pub fn scroll_to_top(&mut self) {
        self.scroll_up_to(f32::INFINITY);
    }

    /// Jump back to the live bottom of the output.
    pub fn scroll_to_bottom(&mut self) {
        self.scroll_up_to(0.0);
    }

    /// Start, extend or clear the selection. The selection follows the text
    /// as it scrolls.
    pub fn select(&mut self, change: Select) {
        let first = -(self.scrollback_len() as i32);
        let at = |column: u16, line: i32| {
            let column = (column as usize).min(self.size.columns - 1);
            let line = line.clamp(first, self.size.lines as i32 - 1);
            Point::new(Line(line), Column(column))
        };
        let side = |right: bool| if right { Side::Right } else { Side::Left };
        match change {
            Select::Start {
                column,
                line,
                right_half,
                kind,
            } => {
                let ty = match kind {
                    SelectKind::Chars => SelectionType::Simple,
                    SelectKind::Words => SelectionType::Semantic,
                    SelectKind::Lines => SelectionType::Lines,
                };
                self.term.selection = Some(Selection::new(ty, at(column, line), side(right_half)));
            }
            Select::Extend {
                column,
                line,
                right_half,
            } => {
                let point = at(column, line);
                if let Some(sel) = &mut self.term.selection {
                    sel.update(point, side(right_half));
                }
            }
            Select::Finish => {}
            Select::Clear => self.term.selection = None,
        }
    }

    /// The selected text, if anything is selected.
    pub fn selection_text(&self) -> Option<String> {
        self.term.selection_to_string().filter(|s| !s.is_empty())
    }

    pub(crate) fn mode(&self) -> TermMode {
        *self.term.mode()
    }

    /// `text` as the shell should receive it pasted: line ends as
    /// Return, and wrapped as a paste when the program asked for that
    /// (so a pasted line does not run on its own).
    pub fn paste_bytes(&self, text: &str) -> Vec<u8> {
        let normalized = text.replace("\r\n", "\r").replace('\n', "\r");
        if self.mode().contains(TermMode::BRACKETED_PASTE) {
            let clean = normalized.replace("\x1b[201~", "");
            [b"\x1b[200~".as_slice(), clean.as_bytes(), b"\x1b[201~"].concat()
        } else {
            normalized.into_bytes()
        }
    }

    /// Select everything: the scrollback and the screen.
    pub fn select_all(&mut self) {
        let grid = self.term.grid();
        let history = grid.total_lines() - grid.screen_lines();
        let top = Point::new(Line(-(history as i32)), Column(0));
        let bottom = Point::new(
            Line(self.size.lines as i32 - 1),
            Column(self.size.columns - 1),
        );
        let mut all = Selection::new(SelectionType::Simple, top, Side::Left);
        all.update(bottom, Side::Right);
        self.term.selection = Some(all);
    }

    /// Drop the scrollback and clear the screen above the cursor's line,
    /// which moves to the top: the prompt stays, with what is typed on
    /// it, and the shell is told nothing. A full-screen program keeps
    /// its screen; only the scrollback goes.
    pub fn clear_scrollback(&mut self) {
        use alacritty_terminal::vte::ansi::{ClearMode, Handler};
        let held = self.hold();
        if !self.mode().contains(TermMode::ALT_SCREEN) {
            let above = self.term.grid().cursor.point.line.0.max(0) as usize;
            if above > 0 {
                self.term.scroll_up(above);
                self.term.move_up(above);
            }
        }
        self.term.clear_screen(ClearMode::Saved);
        self.term.selection = None;
        self.keep(held);
        self.scroll_up_to(0.0);
    }

    /// Lines kept above the screen.
    pub fn scrollback_len(&self) -> usize {
        let grid = self.term.grid();
        grid.total_lines() - grid.screen_lines()
    }

    /// Find `query` in the scrollback and screen, after (`forward`) or
    /// before the current find (from the cursor at first), going round
    /// at the ends. The match is selected and scrolled into view. Case
    /// counts only when the query has a capital. `false`: no match.
    pub fn find(&mut self, query: &str, forward: bool) -> bool {
        use alacritty_terminal::index::{Boundary, Direction};
        use alacritty_terminal::term::search::RegexSearch;
        if query.is_empty() {
            self.term.selection = None;
            return false;
        }
        let Ok(mut regex) = RegexSearch::new(&literal(query)) else {
            return false;
        };
        let current = self
            .term
            .selection
            .as_ref()
            .and_then(|s| s.to_range(&self.term));
        let grid = self.term.grid();
        let (origin, direction, side) = match (current, forward) {
            (Some(r), true) => (
                r.end.add(grid, Boundary::None, 1),
                Direction::Right,
                Side::Left,
            ),
            (Some(r), false) => (
                r.start.sub(grid, Boundary::None, 1),
                Direction::Left,
                Side::Right,
            ),
            (None, true) => (grid.cursor.point, Direction::Right, Side::Left),
            (None, false) => (grid.cursor.point, Direction::Left, Side::Right),
        };
        let Some(m) = self
            .term
            .search_next(&mut regex, origin, direction, side, None)
        else {
            self.term.selection = None;
            return false;
        };
        let mut found = Selection::new(SelectionType::Simple, *m.start(), Side::Left);
        found.update(*m.end(), Side::Right);
        self.term.selection = Some(found);
        let up = self.flow().showing(m.start().line.0, self.scrolled());
        self.scroll_up_to(up);
        true
    }

    /// Plain text of the visible screen (useful for tests and copy-all).
    pub fn screen_text(&self) -> String {
        let content = self.term.renderable_content();
        let mut out = String::new();
        let mut line = None;
        for cell in content.display_iter {
            if line != Some(cell.point.line) {
                if line.is_some() {
                    out.truncate(out.trim_end_matches(' ').len());
                    out.push('\n');
                }
                line = Some(cell.point.line);
            }
            out.push(cell.c);
        }
        out.truncate(out.trim_end_matches(' ').len());
        out
    }
}

/// `text` as a pattern that matches it exactly.
fn literal(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 2);
    for c in text.chars() {
        if "\\.+*?()|[]{}^$#&-~".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// What a cell shows: its character with any combining marks after it.
/// Nothing that does not print is drawn: a tab (kept in the cell where it
/// starts, so copying keeps it), other control characters, and hidden
/// text all show as a blank cell.
pub fn cell_text(c: char, marks: &[char], hidden: bool) -> String {
    if hidden || c.is_control() {
        return " ".to_owned();
    }
    let mut s = String::with_capacity(1 + marks.len());
    s.push(c);
    s.extend(marks.iter().filter(|m| !m.is_control()));
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small() -> Options {
        Options {
            scrollback: 100,
            ..Options::default()
        }
    }

    #[test]
    fn a_link_is_what_a_program_set_else_what_the_text_shows() {
        let mut t = Terminal::new(60, 5, small());
        t.feed(b"\x1b]8;;https://tero.dev/docs\x1b\\the docs\x1b]8;;\x1b\\ and http://a.io/x\r\n");
        let set = t.link_at(2, 0).expect("set link");
        assert_eq!((set.start, set.end, set.set), ((0, 0), (0, 8), true));
        assert_eq!(
            set.target,
            crate::Target::Url("https://tero.dev/docs".into())
        );
        let plain = t.link_at(16, 0).expect("written address");
        assert_eq!(plain.target, crate::Target::Url("http://a.io/x".into()));
        assert!(t.link_at(9, 0).is_none());
        // A long address runs on over the rows it wraps onto.
        let long = format!("https://tero.dev/{}", "a".repeat(100));
        let mut w = Terminal::new(60, 5, small());
        w.feed(long.as_bytes());
        for (column, line) in [(3, 0), (10, 1)] {
            let l = w.link_at(column, line).expect("the whole address");
            assert_eq!(l.target, crate::Target::Url(long.clone()));
            assert_eq!((l.start, l.end), ((0, 0), (1, 57)));
            assert!(l.covers(1, 56) && !l.covers(1, 57));
        }
        // A relative path needs the shell's folder.
        t.feed(b"see src/main.rs\r\n");
        assert!(t.link_at(6, 1).is_none());
        t.watch(true);
        t.feed(b"\x1b]7;file://web-1/srv/app\x07");
        assert_eq!(
            t.link_at(6, 1).map(|l| l.target),
            Some(crate::Target::Path("/srv/app/src/main.rs".into()))
        );
    }

    #[test]
    fn programs_push_query_and_pop_the_keyboard_protocol() {
        let mut t = Terminal::new(20, 3, small());
        let flags = |t: &Terminal| (t.mode() & TermMode::KITTY_KEYBOARD_PROTOCOL).bits();
        t.feed(b"\x1b[>1u");
        assert_eq!(flags(&t), TermMode::DISAMBIGUATE_ESC_CODES.bits());
        let out = t.feed(b"\x1b[?u");
        assert!(out.contains(&Output::Write(b"\x1b[?1u".to_vec())));
        t.feed(b"\x1b[>11u");
        assert!(t.mode().contains(TermMode::REPORT_ALL_KEYS_AS_ESC));
        t.feed(b"\x1b[<u");
        assert_eq!(flags(&t), TermMode::DISAMBIGUATE_ESC_CODES.bits());
        t.feed(b"\x1b[<u");
        assert_eq!(flags(&t), 0, "back to the old keys");
    }

    #[test]
    fn programs_may_ask_to_copy_but_never_to_read_the_clipboard() {
        let mut t = Terminal::new(20, 5, small());
        assert_eq!(
            t.feed(b"\x1b]52;c;aGVsbG8Kd29ybGQ=\x07"),
            [Output::Copy("hello\nworld".into())]
        );
        assert!(t.feed(b"\x1b]52;c;?\x07").is_empty(), "a read is refused");
        let big = format!("\x1b]52;c;{}\x07", "QUFB".repeat(COPY_MAX / 3 + 1));
        assert_eq!(t.feed(big.as_bytes()), [Output::CopyTooBig]);
    }

    #[test]
    fn a_fresh_shell_leaves_what_the_old_one_set_but_keeps_its_rows() {
        let mut t = Terminal::new(20, 5, small());
        t.feed(b"old output\r\n$ vim\x1b[?1049h\x1b[?2004h\x1b[?25l\x1b[31mtext");
        assert!(t.full_screen());
        t.fresh_shell();
        assert!(!t.full_screen());
        assert!(!t.mode().contains(TermMode::BRACKETED_PASTE));
        assert!(t.mode().contains(TermMode::SHOW_CURSOR));
        assert!(t.screen_text().contains("old output"));
        // The next output starts a line of its own.
        assert_eq!(t.term.grid().cursor.point.column.0, 0);
    }

    #[test]
    fn cursor_preference_applies_live() {
        let mut t = Terminal::new(20, 3, small());
        assert_eq!(t.term.cursor_style().shape, CursorShape::Block);
        t.set_options(Options {
            cursor: Cursor::Beam,
            ..small()
        });
        assert_eq!(t.term.cursor_style().shape, CursorShape::Beam);
        // A program's own request (DECSCUSR 4 = steady underline) wins.
        t.feed(b"\x1b[4 q");
        assert_eq!(t.term.cursor_style().shape, CursorShape::Underline);
    }

    /// Each visible row as the renderer draws it, by cell.
    fn drawn_rows(t: &Terminal) -> Vec<Vec<String>> {
        let content = t.term.renderable_content();
        let mut rows: Vec<Vec<String>> = Vec::new();
        for cell in content.display_iter {
            let line = cell.point.line.0 as usize;
            if rows.len() <= line {
                rows.resize(line + 1, Vec::new());
            }
            let marks = cell.zerowidth().unwrap_or(&[]);
            rows[line].push(cell_text(cell.c, marks, false));
        }
        rows
    }

    #[test]
    fn a_tab_is_a_blank_cell_on_eight_column_stops_and_copies_as_a_tab() {
        let mut t = Terminal::new(40, 3, small());
        t.feed(b"a\tb\tc\r\nApplications\tDesktop");
        let rows = drawn_rows(&t);
        for row in &rows {
            assert!(
                row.iter().all(|s| !s.chars().any(char::is_control)),
                "{row:?}"
            );
        }
        assert_eq!(rows[0][0], "a");
        assert_eq!(rows[0][8], "b");
        assert_eq!(rows[0][16], "c");
        // ls-style: a name, a tab, the next name on the next stop.
        assert_eq!(rows[1][..12].concat(), "Applications");
        assert_eq!(rows[1][12..16].concat(), "    ");
        assert_eq!(rows[1][16], "D");
        // Copying keeps the tab, as other terminals do.
        t.select(Select::Start {
            column: 0,
            line: 0,
            right_half: false,
            kind: SelectKind::Lines,
        });
        assert_eq!(t.selection_text().as_deref(), Some("a\tb\tc\n"));
    }

    #[test]
    fn combining_marks_stay_with_their_letter_and_wide_characters_take_two_cells() {
        let mut t = Terminal::new(20, 2, small());
        t.feed("e\u{301}x 日本".as_bytes());
        let rows = drawn_rows(&t);
        assert_eq!(rows[0][0], "e\u{301}");
        assert_eq!(rows[0][1], "x");
        assert_eq!(rows[0][3], "日");
        assert_eq!(rows[0][5], "本");
        assert_eq!(cell_text('\0', &[], false), " ");
        assert_eq!(cell_text('a', &[], true), " ");
    }

    #[test]
    fn feeds_text_and_colors() {
        let mut t = Terminal::new(20, 3, small());
        t.feed(b"hello \x1b[32mworld\x1b[0m\r\nline2");
        assert_eq!(t.screen_text(), "hello world\nline2\n");
    }

    #[test]
    fn answers_device_attributes_query() {
        let mut t = Terminal::new(20, 3, small());
        let out = t.feed(b"\x1b[c");
        assert!(matches!(out.first(), Some(Output::Write(b)) if b.starts_with(b"\x1b[?")));
    }

    #[test]
    fn selects_words_and_ranges() {
        let mut t = Terminal::new(20, 3, small());
        t.feed(b"hello world\r\nsecond line");
        t.select(Select::Start {
            column: 7,
            line: 0,
            right_half: false,
            kind: SelectKind::Words,
        });
        assert_eq!(t.selection_text().as_deref(), Some("world"));
        t.select(Select::Start {
            column: 0,
            line: 0,
            right_half: false,
            kind: SelectKind::Chars,
        });
        t.select(Select::Extend {
            column: 5,
            line: 1,
            right_half: true,
        });
        assert_eq!(t.selection_text().as_deref(), Some("hello world\nsecond"));
        t.select(Select::Clear);
        assert_eq!(t.selection_text(), None);
    }

    #[test]
    fn title_and_resize() {
        let mut t = Terminal::new(20, 3, small());
        assert_eq!(
            t.feed(b"\x1b]0;deploy@api\x07"),
            vec![Output::Title("deploy@api".into())]
        );
        assert!(t.resize(40, 10));
        assert!(!t.resize(40, 10));
        assert_eq!((t.columns(), t.lines()), (40, 10));
    }

    #[test]
    fn clearing_keeps_the_prompt_line_and_drops_the_rest() {
        let mut t = Terminal::new(20, 3, small());
        t.feed(b"one\r\ntwo\r\nthree\r\nfour\r\n$ ls");
        assert!(t.scrollback_len() > 0);
        t.clear_scrollback();
        assert_eq!(t.scrollback_len(), 0);
        assert_eq!(t.screen_text().trim_end(), "$ ls");
        // The cursor stayed after what was typed: more lands there.
        t.feed(b" -l");
        assert_eq!(t.screen_text().trim_end(), "$ ls -l");
    }

    #[test]
    fn clearing_leaves_a_full_screen_program_its_screen() {
        let mut t = Terminal::new(20, 3, small());
        t.feed(b"a\r\nb\r\nc\r\nd\r\n");
        t.feed(b"\x1b[?1049h\x1b[Hvim");
        t.clear_scrollback();
        assert_eq!(t.screen_text().trim_end(), "vim");
        assert_eq!(t.scrollback_len(), 0);
    }

    #[test]
    fn select_all_takes_scrollback_and_screen() {
        let mut t = Terminal::new(20, 2, small());
        t.feed(b"first\r\nsecond\r\nthird");
        t.select_all();
        let all = t.selection_text().unwrap_or_default();
        assert!(
            all.starts_with("first") && all.trim_end().ends_with("third"),
            "{all:?}"
        );
    }

    #[test]
    fn find_goes_on_round_and_back_ignoring_case() {
        let mut t = Terminal::new(30, 3, small());
        t.feed(b"error one\r\nok\r\nError two\r\nok\r\n$ ");
        assert!(t.find("error", false));
        assert_eq!(t.selection_text().as_deref(), Some("Error"));
        assert!(t.find("error", false));
        assert_eq!(t.selection_text().as_deref(), Some("error"));
        // Round past the top to the last one again.
        assert!(t.find("error", false));
        assert_eq!(t.selection_text().as_deref(), Some("Error"));
        // A capital makes case count.
        t.select(Select::Clear);
        assert!(t.find("Error", false));
        assert!(t.find("Error", true));
        assert_eq!(t.selection_text().as_deref(), Some("Error"));
        assert!(!t.find("missing", true));
        assert_eq!(t.selection_text(), None);
        // Symbols are matched as typed.
        assert!(!t.find("e.r", true));
    }

    #[test]
    fn pasting_turns_line_ends_into_returns_and_brackets_when_asked() {
        let mut t = Terminal::new(20, 3, small());
        assert_eq!(t.paste_bytes("a\nb"), b"a\rb".to_vec());
        t.feed(b"\x1b[?2004h");
        assert_eq!(
            t.paste_bytes("x\x1b[201~y"),
            b"\x1b[200~xy\x1b[201~".to_vec()
        );
    }
}

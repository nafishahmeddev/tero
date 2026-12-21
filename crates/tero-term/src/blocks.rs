//! Blocks shown between a terminal's rows: an answer under the output it
//! is about.
//!
//! A block belongs to a row, not to a place on the screen: that row moves
//! as output scrolls, and is re-cut when the window's width changes. So
//! its first cell carries a tag, which the emulator moves with it, and
//! the block is wherever the tag is.
use crate::flow::{Flow, Slot};
use crate::marks::Prompt;
use crate::model::{Output, Terminal};
use alacritty_terminal::grid::Scroll;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::cell::{Cell, Flags, Hyperlink};

/// Names a block in its terminal.
pub type BlockId = u64;

/// A tag is a link no program makes. Links are not drawn, so it shows
/// nowhere, and copying text leaves it out.
const TAG: &str = "tero:block";

#[derive(Debug)]
struct Tag {
    id: u64,
    /// The row it was last on.
    line: i32,
}

#[derive(Debug)]
struct Block {
    id: BlockId,
    tag: u64,
    /// Above its row rather than under it: that row was the first.
    above: bool,
    /// Its height, in rows.
    rows: f32,
}

#[derive(Debug, Default)]
pub(crate) struct Blocks {
    tags: Vec<Tag>,
    /// In the order they were made.
    list: Vec<Block>,
    next_tag: u64,
    /// Closed from under one block down to another.
    folds: Vec<(BlockId, BlockId)>,
    /// The shell's prompt is not drawn: something stands in its place.
    veiled: bool,
    /// How far the view is scrolled up beyond what the emulator's own
    /// scrolling says: rows that blocks pushed off the top.
    extra: f32,
}

impl Blocks {
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }
}

/// A line down the terminal's edge, beside the rows between two blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rail {
    pub from: BlockId,
    /// Down to this block; `None`: to the last row there is.
    pub to: Option<BlockId>,
}

/// Where the view was, to keep it there while rows change under it.
pub(crate) struct Held {
    offset: usize,
    history: usize,
    /// The row at its top, and how far into it the view starts, when it
    /// is scrolled up.
    top: Option<(i32, f32)>,
}

impl Terminal {
    fn cell(&self, line: i32, column: usize) -> &Cell {
        &self.term.grid()[Line(line)][Column(column)]
    }

    fn first_line(&self) -> i32 {
        -(self.scrollback_len() as i32)
    }

    fn last_line(&self) -> i32 {
        i32::from(self.lines()) - 1
    }

    /// Whether `line` goes on in the row under it.
    fn wraps(&self, line: i32) -> bool {
        self.cell(line, usize::from(self.columns()) - 1)
            .flags
            .contains(Flags::WRAPLINE)
    }

    /// The row the cursor's line starts on.
    pub(crate) fn line_start(&self) -> i32 {
        let mut line = self.term.grid().cursor.point.line.0;
        while line > self.first_line() && self.wraps(line - 1) {
            line -= 1;
        }
        line
    }

    /// The first row of the prompt the cursor is at.
    fn prompt_start(&self) -> i32 {
        let above = self.watch.as_ref().map_or(0, |w| w.prompt_above()) as i32;
        (self.line_start() - above).max(self.first_line())
    }

    /// Put a block above the prompt: under the last row before it.
    pub fn place_at_prompt(&mut self, id: BlockId) {
        let prompt = self.prompt_start();
        self.place(id, prompt - 1);
    }

    /// Put a block where the prompt's last row is: just above it, or with
    /// that row not drawn in its place ([`Terminal::veil_prompt`]).
    pub fn place_on_prompt(&mut self, id: BlockId) {
        let line = self.line_start();
        self.place(id, line - 1);
    }

    /// Put a block under the last line there is: for a question asked
    /// while something is typed or runs.
    pub fn place_at_end(&mut self, id: BlockId) {
        let line = self.term.grid().cursor.point.line.0;
        self.place(id, line);
    }

    /// Put a block under the last row before the cursor's: between what
    /// was there and what comes next (a reconnect's divider).
    pub fn place_before_cursor(&mut self, id: BlockId) {
        let line = self.term.grid().cursor.point.line.0;
        self.place(id, line - 1);
    }

    /// Scroll to where block `id` is; `false`: it is gone.
    pub fn reveal(&mut self, id: BlockId) -> bool {
        let (ids, flow) = self.flow_with(|_| None);
        let Some(i) = ids.iter().position(|b| *b == id) else {
            return false;
        };
        let up = flow.up(flow.block(i));
        self.scroll_up_to(up);
        true
    }

    /// Whether block `id` stands right above the prompt's last row, where
    /// [`Terminal::place_on_prompt`] puts it.
    pub fn stands_on_prompt(&self, id: BlockId) -> bool {
        self.row_under(id) == Some(self.line_start())
    }

    /// Whether older rows are in view than the newest.
    pub fn is_scrolled(&self) -> bool {
        self.scrolled() > 0.0
    }

    /// Scroll to the nearest of blocks `ids` above the view's top
    /// (`older`) or under it; with none under it, to the newest row.
    pub fn reveal_next(&mut self, ids: &[BlockId], older: bool) {
        /// A block this near the top is the one being read.
        const AT_TOP: f32 = 0.5;
        let (all, flow) = self.flow_with(|_| None);
        let top = flow.top(self.scrolled());
        let rows = all.iter().enumerate().filter(|(_, b)| ids.contains(b));
        let rows = rows.map(|(i, _)| flow.block(i));
        let to = if older {
            rows.filter(|r| *r < top - AT_TOP).max_by(f32::total_cmp)
        } else {
            rows.filter(|r| *r > top + AT_TOP).min_by(f32::total_cmp)
        };
        match to {
            Some(row) => self.scroll_up_to(flow.up(row)),
            None if !older => self.scroll_to_bottom(),
            None => {}
        }
    }

    /// Put a block right under block `other`; `false`: that one is gone.
    pub fn place_under(&mut self, id: BlockId, other: BlockId) -> bool {
        self.remove_block(id);
        let Some(i) = self.blocks.list.iter().position(|b| b.id == other) else {
            return false;
        };
        let Block { tag, above, .. } = self.blocks.list[i];
        let block = Block {
            id,
            tag,
            above,
            rows: 0.0,
        };
        self.blocks.list.insert(i + 1, block);
        true
    }

    /// Close everything from under block `from` down to `to`, rows and
    /// blocks, or open it again. What is being read stays in place.
    pub fn fold(&mut self, from: BlockId, to: BlockId, closed: bool) {
        let held = self.hold();
        self.blocks.folds.retain(|f| f.0 != from);
        if closed {
            self.blocks.folds.push((from, to));
        }
        self.keep(held);
    }

    fn place(&mut self, id: BlockId, line: i32) {
        self.remove_block(id);
        let above = line < self.first_line();
        let line = line.clamp(self.first_line(), self.last_line());
        let tag = self.tag_on(line).unwrap_or_else(|| {
            self.blocks.next_tag += 1;
            let tag = self.blocks.next_tag;
            self.set_tag(tag, line);
            tag
        });
        // The row may still wear the tag of a block that is gone.
        if !self.blocks.tags.iter().any(|t| t.id == tag) {
            self.blocks.tags.push(Tag { id: tag, line });
        }
        self.blocks.list.push(Block {
            id,
            tag,
            above,
            rows: 0.0,
        });
    }

    fn set_tag(&mut self, tag: u64, line: i32) {
        let link = Hyperlink::new(Some(tag), TAG.to_owned());
        self.term.grid_mut()[Line(line)][Column(0)].set_hyperlink(Some(link));
    }

    /// The tag somewhere on row `line`: at its start, unless rows were
    /// joined when the window got wider.
    fn tag_on(&self, line: i32) -> Option<u64> {
        let row = &self.term.grid()[Line(line)];
        (0..usize::from(self.columns())).find_map(|c| {
            let link = row[Column(c)].hyperlink()?;
            (link.uri() == TAG).then(|| link.id().parse().ok())?
        })
    }

    pub fn remove_block(&mut self, id: BlockId) {
        let held = self.hold();
        self.blocks.list.retain(|b| b.id != id);
        self.forget_unused();
        self.keep(held);
    }

    fn forget_unused(&mut self) {
        let list = &self.blocks.list;
        self.blocks
            .tags
            .retain(|t| list.iter().any(|b| b.tag == t.id));
        self.blocks
            .folds
            .retain(|(a, b)| [a, b].iter().all(|id| list.iter().any(|x| x.id == **id)));
        if self.blocks.list.is_empty() {
            self.blocks.extra = 0.0;
            self.blocks.veiled = false;
        }
    }

    pub fn has_block(&self, id: BlockId) -> bool {
        self.blocks.list.iter().any(|b| b.id == id)
    }

    pub(crate) fn block_rows(&self, id: BlockId) -> Option<f32> {
        self.blocks.list.iter().find(|b| b.id == id).map(|b| b.rows)
    }

    /// A block is drawn `rows` high. What is being read stays in place.
    pub fn set_block_rows(&mut self, id: BlockId, rows: f32) {
        let held = self.hold();
        if let Some(b) = self.blocks.list.iter_mut().find(|b| b.id == id) {
            b.rows = rows;
        }
        self.keep(held);
    }

    /// The rows `rail` runs beside: from under its first block to its
    /// last one, or to the last row there is.
    pub(crate) fn beside(&self, rail: &Rail) -> Option<(i32, i32)> {
        if self.full_screen() {
            return None;
        }
        let (ids, flow) = self.flow_with(|_| None);
        let after = |id: BlockId| {
            let i = ids.iter().position(|b| *b == id)?;
            Some(flow.slots()[i].after)
        };
        // Its start may have scrolled away for good.
        let from = after(rail.from).map_or(self.first_line(), |l| l + 1);
        let to = match rail.to {
            Some(id) => after(id)?,
            None => self.last_drawn(),
        };
        Some((from, to))
    }

    /// The row right under block `id`.
    pub(crate) fn row_under(&self, id: BlockId) -> Option<i32> {
        let (ids, flow) = self.flow_with(|_| None);
        let i = ids.iter().position(|b| *b == id)?;
        Some(flow.slots()[i].after + 1)
    }

    /// Leave the last row of the shell's prompt undrawn, or draw it again.
    pub fn veil_prompt(&mut self, veiled: bool) {
        self.blocks.veiled = veiled;
    }

    /// The last row drawn. With blocks to make room for, blank rows under
    /// the last used one are not.
    fn last_drawn(&self) -> i32 {
        if self.blocks.is_empty() {
            return self.last_line();
        }
        if self.blocks.veiled {
            return self.line_start() - 1;
        }
        let cursor = self.term.grid().cursor.point.line.0;
        (cursor..=self.last_line())
            .rev()
            .find(|l| *l == cursor || !self.term.grid()[Line(*l)].is_clear())
            .unwrap_or(cursor)
    }

    /// Where everything goes, with the blocks as high as `rows` says, or
    /// else as they were last drawn; and the blocks in the flow's order.
    pub(crate) fn flow_with(&self, rows: impl Fn(BlockId) -> Option<f32>) -> (Vec<BlockId>, Flow) {
        let mut placed: Vec<(BlockId, Slot)> = if self.full_screen() {
            Vec::new()
        } else {
            self.blocks
                .list
                .iter()
                .filter_map(|b| {
                    let tag = self.blocks.tags.iter().find(|t| t.id == b.tag)?;
                    let mut after = tag.line;
                    if b.above {
                        after -= 1;
                    } else {
                        // Under the whole of a line, however it is cut.
                        while after < self.last_line() && self.wraps(after) {
                            after += 1;
                        }
                    }
                    let rows = rows(b.id).unwrap_or(b.rows);
                    Some((b.id, Slot { after, rows }))
                })
                .collect()
        };
        placed.sort_by_key(|(_, s)| s.after);
        let at = |id: BlockId| placed.iter().position(|(b, _)| *b == id);
        let folds = self.blocks.folds.iter();
        let folds: Vec<(usize, usize)> = folds
            .filter_map(|(a, b)| Some((at(*a)?, at(*b)?)))
            .filter(|(a, b)| a < b)
            .collect();
        let mut folded = Vec::new();
        for (a, b) in folds {
            folded.push((placed[a].1.after + 1, placed[b].1.after));
            for (_, s) in &mut placed[a + 1..=b] {
                s.rows = 0.0;
            }
        }
        let (ids, slots) = placed.into_iter().unzip();
        let last = if self.full_screen() {
            self.last_line()
        } else {
            self.last_drawn()
        };
        let flow = Flow::new(self.first_line(), last, self.lines(), slots);
        (ids, flow.fold(folded))
    }

    pub(crate) fn flow(&self) -> Flow {
        self.flow_with(|_| None).1
    }

    /// How far up from the newest the view is, in rows.
    pub(crate) fn scrolled(&self) -> f32 {
        self.term.grid().display_offset() as f32 + self.blocks.extra
    }

    /// Scroll to `up` rows from the newest. The emulator's own offset
    /// takes what it can: it is what holds the view while output comes.
    pub(crate) fn scroll_up_to(&mut self, up: f32) {
        let up = up.clamp(0.0, self.flow().most());
        let offset = (up.floor() as usize).min(self.scrollback_len());
        let now = self.term.grid().display_offset();
        self.term
            .scroll_display(Scroll::Delta(offset as i32 - now as i32));
        self.blocks.extra = up - offset as f32;
    }

    pub(crate) fn hold(&self) -> Held {
        let up = self.scrolled();
        Held {
            offset: self.term.grid().display_offset(),
            history: self.scrollback_len(),
            top: (!self.blocks.is_empty() && up > 0.0 && !self.full_screen()).then(|| {
                let flow = self.flow();
                let top = flow.top(up);
                let line = flow.row_at(top);
                (line, top - flow.row(line))
            }),
        }
    }

    /// Rows or blocks changed since `held`: find every block's row again,
    /// and put the view back on what it showed.
    pub(crate) fn keep(&mut self, held: Held) {
        if self.full_screen() {
            return;
        }
        self.settle(held.history);
        let Some((line, into)) = held.top else { return };
        let moved = if held.offset > 0 {
            self.term.grid().display_offset() as i32 - held.offset as i32
        } else {
            self.scrollback_len() as i32 - held.history as i32
        };
        let flow = self.flow();
        self.scroll_up_to(flow.up(flow.row(line - moved.max(0)) + into));
    }

    /// Find each tag's row again. A tag wiped with its row's text is put
    /// back where it was; one whose row is gone takes its blocks with it.
    fn settle(&mut self, history_before: usize) {
        if self.blocks.tags.is_empty() {
            return;
        }
        let (first, last) = (self.first_line(), self.last_line());
        let cleared = self.scrollback_len() < history_before;
        let full = self.scrollback_len() >= self.scrollback_kept();
        let cursor = self.term.grid().cursor.point.line.0;
        let mut tags = std::mem::take(&mut self.blocks.tags);
        tags.retain_mut(|t| {
            if let Some(line) = self.find_tag(t.id, t.line, first, last) {
                t.line = line;
                return true;
            }
            // Under the cursor there is nothing left to belong to, and a
            // full scrollback has let the row go.
            if cleared || full || t.line > cursor || t.line < first {
                return false;
            }
            self.set_tag(t.id, t.line);
            true
        });
        self.blocks
            .list
            .retain(|b| tags.iter().any(|t| t.id == b.tag));
        self.blocks.tags = tags;
        self.forget_unused();
    }

    /// The row tag `id` is on, looking outwards from `near`.
    fn find_tag(&self, id: u64, near: i32, first: i32, last: i32) -> Option<i32> {
        let near = near.clamp(first, last);
        let furthest = (near - first).max(last - near);
        (0..=furthest)
            .flat_map(|d| [near - d, near + d])
            .filter(|l| (first..=last).contains(l))
            .find(|l| self.tag_on(*l) == Some(id))
    }

    /// The cells of the cursor's line, from its start up to the cursor.
    pub(crate) fn cells_to_cursor(&self) -> impl Iterator<Item = &Cell> {
        let cursor = self.term.grid().cursor.point;
        (self.line_start()..=cursor.line.0)
            .flat_map(move |line| {
                let end = if line == cursor.line.0 {
                    cursor.column.0
                } else {
                    usize::from(self.columns())
                };
                (0..end).map(move |c| self.cell(line, c))
            })
            .filter(|c| !c.flags.contains(Flags::WIDE_CHAR_SPACER))
    }

    /// The cursor's line, from its start up to the cursor.
    pub(crate) fn line_to_cursor(&self) -> String {
        self.cells_to_cursor().map(|c| c.c).collect()
    }

    /// The command its shell says is running, if one is: `Some(None)`
    /// when the shell said one runs but not what. A shell that doesn't
    /// report its commands never has one.
    pub fn running(&self) -> Option<Option<&str>> {
        self.watch.as_ref()?.running()
    }

    /// What a running program last said of its progress.
    pub fn progress(&self) -> Option<crate::Progress> {
        self.watch.as_ref()?.progress
    }

    /// Forget what a program said of its progress (its connection went).
    pub fn clear_progress(&mut self) {
        if let Some(w) = &mut self.watch {
            w.progress = None;
        }
    }

    /// Whether a running command looks like it is asking something on
    /// the cursor's line. A full-screen program never counts.
    pub fn asks(&self) -> bool {
        self.running().is_some()
            && !self.full_screen()
            && crate::guess::asks(&self.line_to_cursor())
    }

    /// Whether the shell waits for a command.
    pub fn prompt(&self) -> Prompt {
        if self.full_screen() {
            return Prompt::Busy;
        }
        match &self.watch {
            Some(w) => w.prompt(&self.line_to_cursor()),
            None => Prompt::Busy,
        }
    }

    /// Return is about to be sent. A shell that reports nothing has its
    /// command read from the screen here.
    pub fn entered(&mut self) -> Vec<Output> {
        if self.full_screen() || self.watch.is_none() {
            return Vec::new();
        }
        let line = self.line_to_cursor();
        let watch = self.watch.as_mut();
        watch.and_then(|w| w.entered(&line)).into_iter().collect()
    }

    /// `command` is about to be sent with its Return, at an empty prompt:
    /// as [`Terminal::entered`], with the command known.
    pub fn sending(&mut self, command: &str) -> Vec<Output> {
        let watch = self.watch.as_mut();
        watch.and_then(|w| w.sending(command)).into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Options;

    fn terminal(scrollback: usize) -> Terminal {
        let mut t = Terminal::new(
            20,
            6,
            Options {
                scrollback,
                ..Options::default()
            },
        );
        t.watch(true);
        t
    }

    fn print(t: &mut Terminal, n: std::ops::Range<usize>) {
        for i in n {
            t.feed(format!("line {i}\r\n").as_bytes());
        }
    }

    /// What a block stands under.
    fn under(t: &Terminal, id: BlockId) -> Option<String> {
        let (ids, flow) = t.flow_with(|_| None);
        let i = ids.iter().position(|b| *b == id)?;
        let after = flow.slots()[i].after;
        if after < t.first_line() {
            return Some("top".into());
        }
        Some(
            (0..usize::from(t.columns()))
                .map(|c| t.cell(after, c).c)
                .collect::<String>()
                .trim_end()
                .to_owned(),
        )
    }

    fn at_top(t: &Terminal) -> String {
        let (_, flow) = t.flow_with(|_| None);
        let line = flow.row_at(flow.top(t.scrolled()));
        (0..20)
            .map(|c| t.cell(line, c).c)
            .collect::<String>()
            .trim_end()
            .to_owned()
    }

    #[test]
    fn a_block_stays_under_its_line_as_output_goes_by() {
        let mut t = terminal(100);
        print(&mut t, 0..4);
        t.feed(b"$ ");
        t.place_at_prompt(1);
        assert_eq!(under(&t, 1).as_deref(), Some("line 3"));
        t.feed(b"ls\r\n");
        print(&mut t, 10..40);
        assert_eq!(under(&t, 1).as_deref(), Some("line 3"));
        // All at once, as a fast command prints.
        let burst: String = (0..50).map(|i| format!("more {i}\r\n")).collect();
        t.feed(burst.as_bytes());
        assert_eq!(under(&t, 1).as_deref(), Some("line 3"));
    }

    #[test]
    fn it_goes_when_its_line_does() {
        let mut t = terminal(10);
        print(&mut t, 0..4);
        t.place_at_prompt(1);
        print(&mut t, 4..40);
        assert!(!t.has_block(1), "let go by a full scrollback");
        print(&mut t, 0..4);
        t.place_at_prompt(2);
        t.feed(b"\x1b[H\x1b[2J\x1b[3J$ ");
        assert!(!t.has_block(2), "cleared");
        let mut t = terminal(100);
        print(&mut t, 0..4);
        t.place_at_prompt(3);
        t.clear_scrollback();
        assert!(!t.has_block(3), "cleared by Tero");
    }

    #[test]
    fn a_row_drawn_again_keeps_its_block() {
        let mut t = terminal(100);
        print(&mut t, 0..3);
        t.feed(b"$ ");
        t.place_at_prompt(1);
        // Up to its row, wiped, and written again.
        t.feed(b"\x1b[A\r\x1b[2Kline 2\r\n$ ");
        assert_eq!(under(&t, 1).as_deref(), Some("line 2"));
        print(&mut t, 5..30);
        assert_eq!(under(&t, 1).as_deref(), Some("line 2"));
    }

    #[test]
    fn the_first_prompt_has_its_block_above_it() {
        let mut t = terminal(100);
        t.feed(b"$ ");
        t.place_at_prompt(1);
        t.set_block_rows(1, 2.0);
        assert_eq!(under(&t, 1).as_deref(), Some("top"));
        assert_eq!(t.flow().block(0), 0.0);
        assert_eq!(t.flow().row(0), 2.0);
        t.feed(b"ls\r\n");
        print(&mut t, 0..30);
        assert!(t.has_block(1));
    }

    #[test]
    fn a_new_width_cuts_lines_anew_and_the_block_follows() {
        let mut t = terminal(100);
        t.feed(b"a line that is longer than twenty\r\nnext\r\n$ ");
        t.place_at_prompt(1);
        t.feed(b"\x1b[2A");
        t.feed(b"\x1b[2B");
        for columns in [9, 40, 20] {
            t.resize(columns, 6);
            assert_eq!(under(&t, 1).as_deref(), Some("next"), "{columns}");
        }
    }

    #[test]
    fn under_a_wrapped_line_is_under_all_of_it() {
        let mut t = terminal(100);
        t.feed(b"a line that is longer than twenty\r\n$ ");
        t.place(1, 0);
        assert_eq!(under(&t, 1).as_deref(), Some("r than twenty"));
    }

    #[test]
    fn a_block_under_another_stands_right_under_it() {
        let mut t = terminal(100);
        print(&mut t, 0..2);
        t.place_at_prompt(1);
        t.place_at_prompt(2);
        assert!(t.place_under(3, 1));
        assert_eq!(t.flow_with(|_| None).0, [1, 3, 2]);
        // Again, as it moves off the prompt.
        t.place_on_prompt(3);
        assert!(t.place_under(3, 1));
        assert_eq!(t.flow_with(|_| None).0, [1, 3, 2]);
        assert!(!t.place_under(4, 9));
        // The first row's, and as output goes by.
        let mut t = terminal(100);
        t.feed(b"$ ");
        t.place_at_prompt(1);
        t.place_under(2, 1);
        assert_eq!(under(&t, 2).as_deref(), Some("top"));
        print(&mut t, 0..30);
        assert!(t.has_block(2));
    }

    #[test]
    fn a_rail_runs_beside_the_rows_between_its_blocks() {
        let mut t = terminal(100);
        print(&mut t, 0..2);
        t.place_at_prompt(1);
        print(&mut t, 2..5);
        let open = Rail { from: 1, to: None };
        assert_eq!(t.beside(&open), Some((2, 5)), "down to the cursor");
        t.place_at_prompt(2);
        let rail = Rail {
            from: 1,
            to: Some(2),
        };
        assert_eq!((t.beside(&rail), t.row_under(1)), (Some((2, 4)), Some(2)));
        print(&mut t, 5..20);
        let (from, to) = t.beside(&rail).expect("beside");
        assert_eq!(to - from, 2);
        // Its end is gone: there is nothing to run to.
        assert_eq!(
            t.beside(&Rail {
                from: 1,
                to: Some(9)
            }),
            None
        );
        t.feed(b"\x1b[?1049h");
        assert_eq!(t.beside(&rail), None);
    }

    /// The keys go from turn to turn, and past the newest to the end.
    #[test]
    fn scrolling_goes_from_block_to_block_and_back_to_the_newest_row() {
        let mut t = terminal(1000);
        for id in [1, 2, 3] {
            print(&mut t, 0..40);
            t.place_at_prompt(id);
            t.set_block_rows(id, 1.0);
        }
        print(&mut t, 0..40);
        let ids = [1, 2, 3];
        let mut seen = vec![];
        for older in [true, true, true, true, false, false, false] {
            t.reveal_next(&ids, older);
            seen.push(t.scrolled());
        }
        assert!(seen[0] > 0.0 && seen[0] < seen[1] && seen[1] < seen[2]);
        assert_eq!(seen[3], seen[2], "there is none older");
        assert_eq!(seen[4..], [seen[1], seen[0], 0.0]);
        assert!(!t.is_scrolled());
    }

    #[test]
    fn what_is_folded_closes_to_its_first_block_and_opens_again() {
        let mut t = terminal(100);
        print(&mut t, 0..2);
        t.place_at_prompt(1);
        t.set_block_rows(1, 1.0);
        print(&mut t, 2..5);
        t.place_at_prompt(2);
        t.set_block_rows(2, 3.0);
        t.feed(b"$ ");
        let seen = |t: &Terminal| -> Vec<i32> { t.flow().rows(9.0, 6.0).map(|r| r.0).collect() };
        t.fold(1, 2, true);
        assert_eq!(seen(&t), [0, 1, 5]);
        assert_eq!(t.flow().row(5), 3.0, "two rows and the first block");
        print(&mut t, 9..30);
        assert!(t.has_block(2));
        t.fold(1, 2, false);
        assert_eq!(seen(&t).len(), 6);
    }

    #[test]
    fn two_blocks_under_one_line_keep_their_order() {
        let mut t = terminal(100);
        print(&mut t, 0..2);
        t.place_at_prompt(7);
        t.place_at_prompt(3);
        assert_eq!(t.flow_with(|_| None).0, [7, 3]);
        t.remove_block(7);
        assert_eq!(under(&t, 3).as_deref(), Some("line 1"));
    }

    #[test]
    fn what_is_read_stays_put_while_output_and_answers_grow() {
        let mut t = terminal(1000);
        print(&mut t, 0..60);
        t.place_at_prompt(1);
        t.set_block_rows(1, 4.0);
        t.scroll(20);
        let reading = at_top(&t);
        // Output under it.
        print(&mut t, 60..75);
        assert_eq!(at_top(&t), reading);
        // The answer growing under it.
        t.set_block_rows(1, 9.5);
        assert_eq!(at_top(&t), reading);
        t.remove_block(1);
        assert_eq!(at_top(&t), reading);
    }

    #[test]
    fn a_block_goes_where_one_was_taken_away() {
        let mut t = Terminal::new(20, 6, Options::default());
        t.feed(b"one\r\ntwo\r\n$ ");
        t.place_at_prompt(1);
        t.remove_block(1);
        t.place_at_prompt(2);
        t.set_block_rows(2, 2.0);
        let (ids, _) = t.flow_with(|_| None);
        assert_eq!(ids, [2]);
    }

    #[test]
    fn with_no_scrollback_the_rows_a_block_pushed_off_are_reached() {
        let mut t = terminal(100);
        print(&mut t, 0..5);
        t.feed(b"$ ");
        t.place_at_prompt(1);
        t.set_block_rows(1, 4.0);
        assert_eq!(at_top(&t), "line 4");
        t.scroll(2);
        assert_eq!(at_top(&t), "line 2");
        t.scroll_to_top();
        assert_eq!(at_top(&t), "line 0");
        // New output, with the emulator's own offset still at nought.
        t.feed(b"ls\r\nx\r\ny\r\n");
        assert_eq!(at_top(&t), "line 0");
        t.scroll_to_bottom();
        assert_eq!(t.scrolled(), 0.0);
    }

    #[test]
    fn a_full_screen_program_hides_blocks_and_gives_them_back() {
        let mut t = terminal(100);
        print(&mut t, 0..3);
        t.place_at_prompt(1);
        t.set_block_rows(1, 4.0);
        t.feed(b"\x1b[?1049h\x1b[2Jeditor");
        assert!(t.flow().slots().is_empty());
        t.resize(30, 8);
        t.feed(b"\x1b[?1049l");
        assert_eq!(under(&t, 1).as_deref(), Some("line 2"));
    }

    #[test]
    fn the_shell_never_hears_of_a_block_and_copying_leaves_it_out() {
        let mut t = terminal(100);
        print(&mut t, 0..3);
        let before = (t.columns(), t.lines(), t.screen_text());
        t.place_at_prompt(1);
        t.set_block_rows(1, 4.0);
        assert_eq!((t.columns(), t.lines(), t.screen_text()), before);
        t.select_all();
        let copied = t.selection_text().expect("text");
        assert!(copied.starts_with("line 0\nline 1\nline 2"), "{copied:?}");
    }

    #[test]
    fn a_block_is_gone_to_wherever_it_went() {
        let mut t = terminal(1000);
        print(&mut t, 0..20);
        t.place_at_prompt(1);
        print(&mut t, 20..60);
        assert!(t.reveal(1));
        assert_eq!(at_top(&t), "line 20");
        assert!(!t.reveal(2));
    }

    #[test]
    fn under_what_is_typed_when_the_prompt_is_not_free() {
        let mut t = terminal(100);
        t.feed(b"web$ sleep 9");
        t.place_at_end(1);
        assert_eq!(under(&t, 1).as_deref(), Some("web$ sleep 9"));
        t.feed(b"\r\ndone\r\nweb$ ");
        assert_eq!(under(&t, 1).as_deref(), Some("web$ sleep 9"));
    }

    #[test]
    fn find_shows_its_match_whatever_stands_between() {
        let mut t = terminal(1000);
        print(&mut t, 0..60);
        t.place_at_prompt(1);
        t.set_block_rows(1, 12.0);
        print(&mut t, 60..70);
        for n in ["line 3", "line 58", "line 61"] {
            assert!(t.find(n, false) || t.find(n, true));
            let line = t
                .term
                .selection
                .as_ref()
                .and_then(|s| s.to_range(&t.term))
                .expect("match")
                .start
                .line
                .0;
            let seen: Vec<i32> = t.flow().rows(t.scrolled(), 6.0).map(|r| r.0).collect();
            assert!(seen.contains(&line), "{n}: {line} in {seen:?}");
        }
    }

    #[test]
    fn a_prompt_of_two_rows_is_one_prompt() {
        let mut t = terminal(100);
        t.feed(b"out\r\n\x1b]133;A\x07~/app main\r\n$ \x1b]133;B\x07");
        t.place_at_prompt(1);
        assert_eq!(under(&t, 1).as_deref(), Some("out"));
        t.set_block_rows(1, 2.0);
        t.veil_prompt(true);
        assert_eq!(
            t.flow().rows(0.0, 6.0).count(),
            2,
            "the output, and the prompt without the row typed on"
        );
        // The command that ran left no prompt behind it yet.
        t.veil_prompt(false);
        t.feed(b"ls\r\n\x1b]133;C\x07file\r\n\x1b]133;D;0\x07");
        t.place_at_prompt(2);
        assert_eq!(under(&t, 2).as_deref(), Some("file"));
    }

    #[test]
    fn whether_a_command_can_go_there_is_known_with_marks_and_without() {
        let mut t = terminal(100);
        assert_eq!(t.prompt(), Prompt::Busy);
        t.feed(b"web$ ");
        assert_eq!(t.prompt(), Prompt::Empty);
        t.feed(b"l");
        assert_eq!(t.prompt(), Prompt::Typed);
        t.feed(b"\r\nPassword: ");
        assert_eq!(t.prompt(), Prompt::Busy);
        // By its marks, whatever the prompt looks like.
        t.feed(b"\r\n\x1b]133;A\x07go: \x1b]133;B\x07");
        assert_eq!(t.prompt(), Prompt::Empty);
        t.feed(b"ls");
        assert_eq!(t.prompt(), Prompt::Typed);
        t.feed(b"\r\n\x1b]133;C\x07working");
        assert_eq!(t.prompt(), Prompt::Busy);
        // A shell inside it that reports nothing, as `sudo -i` gives.
        t.feed(b"\r\nroot@web:~# ");
        assert_eq!(t.prompt(), Prompt::Empty);
        t.feed(b"\x1b[?1049h");
        assert_eq!(t.prompt(), Prompt::Busy);
    }

    #[test]
    fn without_marks_a_command_is_followed_by_the_screen() {
        let mut t = terminal(100);
        t.feed(b"web$ ngnix");
        assert_eq!(t.entered(), [Output::Started]);
        assert_eq!(t.feed(b"\r\n"), []);
        let end = t.feed(b"bash: ngnix: command not found\r\nweb$ ");
        assert_eq!(end, [Output::Ended]);
        let f = t.failed().expect("failed");
        assert_eq!(f.command.as_deref(), Some("ngnix"));
        assert_eq!(f.failed.as_deref(), Some("Command not found"));
        assert_eq!(f.exit, None);
        assert_eq!(f.output, b"\r\nbash: ngnix: command not found\r\n");
        // The next one goes well.
        t.feed(b"ls");
        t.entered();
        t.feed(b"\r\na b\r\nweb$ ");
        assert!(t.failed().is_none());
        // Typed faster than the server echoes: the rest comes with the
        // output, up to the line's end.
        t.feed(b"cat no");
        t.entered();
        t.feed(b"pe\r\ncat: nope: No such file or directory\r\nweb$ ");
        let last = t.ran().next_back().and_then(|r| r.command.clone());
        assert_eq!(last.as_deref(), Some("cat nope"));
        // Sent by Tero, with nothing echoed yet.
        assert_eq!(t.sending("ls /nope"), [Output::Started]);
        t.feed(b"ls /nope\r\nls: /nope: No such file or directory\r\nweb$ ");
        let f = t.failed().expect("failed");
        assert_eq!(f.command.as_deref(), Some("ls /nope"));
        assert_eq!(f.failed.as_deref(), Some("No such file or folder"));
        // Return at an empty prompt starts nothing.
        assert_eq!(t.entered(), []);
    }
}

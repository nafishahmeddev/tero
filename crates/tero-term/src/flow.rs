//! Where a terminal's rows are drawn when there are blocks between them.
//!
//! Everything is counted in rows, as fractions where a block's height is
//! not a whole number of them. Row 0 is the top of the shell's screen and
//! rows above it are its scrollback, as the emulator numbers them. The
//! shell never hears of a block: its screen keeps its size, and what is
//! pushed out at the top is reached by scrolling.

/// A block's place: under row `after`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slot {
    pub after: i32,
    pub rows: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Flow {
    /// The oldest row kept: 0 with no scrollback, else negative.
    first: i32,
    /// The last row shown.
    last: i32,
    /// Rows the view has room for.
    height: f32,
    /// In reading order.
    slots: Vec<Slot>,
    /// Rows that take no room, from the first to the last of each lot.
    folded: Vec<(i32, i32)>,
}

impl Flow {
    /// `slots` in the order they were made; those under one row keep it.
    pub fn new(first: i32, last: i32, height: u16, mut slots: Vec<Slot>) -> Self {
        for s in &mut slots {
            s.after = s.after.clamp(first - 1, last.max(first - 1));
        }
        slots.sort_by_key(|s| s.after);
        Self {
            first,
            last,
            height: f32::from(height),
            slots,
            folded: Vec::new(),
        }
    }

    /// With the rows of each of `folded` taking no room. The last row
    /// always has its own.
    pub fn fold(mut self, folded: Vec<(i32, i32)>) -> Self {
        self.folded = folded
            .into_iter()
            .map(|(a, b)| (a.max(self.first), b.min(self.last - 1)))
            .filter(|(a, b)| a <= b)
            .collect();
        self
    }

    fn is_folded(&self, line: i32) -> bool {
        self.folded.iter().any(|(a, b)| (*a..=*b).contains(&line))
    }

    /// Rows from `from` up to `to` that take room.
    fn rows_in(&self, from: i32, to: i32) -> i32 {
        let hidden = |(a, b): &(i32, i32)| ((*b + 1).min(to) - (*a).max(from)).max(0);
        to - from - self.folded.iter().map(hidden).sum::<i32>()
    }

    /// Rows taken by the blocks above row 0, which is where they count
    /// from while there is no scrollback for them to go into.
    fn head(&self) -> f32 {
        if self.first < 0 {
            return 0.0;
        }
        self.sum(|s| s.after < 0)
    }

    fn sum(&self, which: impl Fn(&Slot) -> bool) -> f32 {
        self.slots.iter().filter(|s| which(s)).map(|s| s.rows).sum()
    }

    /// The top of row `line`, from the top of the shell's screen.
    pub fn row(&self, line: i32) -> f32 {
        if line >= 0 {
            let blocks = self.head() + self.sum(|s| (0..line).contains(&s.after));
            self.rows_in(0, line) as f32 + blocks
        } else {
            -self.rows_in(line, 0) as f32 - self.sum(|s| (line..0).contains(&s.after))
        }
    }

    /// The top of block `i`, as they are listed by [`Flow::slots`].
    pub fn block(&self, i: usize) -> f32 {
        let Some(slot) = self.slots.get(i) else {
            return self.end();
        };
        let before: f32 = self.slots[..i]
            .iter()
            .filter(|s| s.after == slot.after)
            .map(|s| s.rows)
            .sum();
        let under = if slot.after < self.first {
            // Above everything.
            self.row(self.first) - self.sum(|s| s.after == slot.after)
        } else {
            let own = if self.is_folded(slot.after) { 0.0 } else { 1.0 };
            self.row(slot.after) + own
        };
        under + before
    }

    pub fn slots(&self) -> &[Slot] {
        &self.slots
    }

    /// Where all of it ends.
    fn end(&self) -> f32 {
        let rows = if self.last < self.first {
            self.head()
        } else {
            self.row(self.last) + 1.0 + self.sum(|s| s.after == self.last)
        };
        rows.max(0.0)
    }

    /// Where the view starts when it is not scrolled: at the top of the
    /// shell's screen, or lower when blocks leave no room for all of it.
    fn live_top(&self) -> f32 {
        (self.end() - self.height).max(0.0)
    }

    /// How far it can be scrolled up.
    pub fn most(&self) -> f32 {
        let start = self.row(self.first) - self.sum(|s| s.after < self.first);
        (self.live_top() - start).max(0.0)
    }

    /// Where the view starts, `up` rows up from the newest.
    pub fn top(&self, up: f32) -> f32 {
        self.live_top() - up.clamp(0.0, self.most())
    }

    /// How far up the view is when it starts at `top`.
    pub fn up(&self, top: f32) -> f32 {
        (self.live_top() - top).clamp(0.0, self.most())
    }

    /// How far up to be so that row `line` is in view: `up` if it
    /// already is, else with the row in the middle.
    pub fn showing(&self, line: i32, up: f32) -> f32 {
        let (row, top) = (self.row(line), self.top(up));
        if row >= top && row + 1.0 <= top + self.height {
            return up.clamp(0.0, self.most());
        }
        self.up(row - (self.height / 2.0).floor())
    }

    /// The rows in view, `up` from the newest, `room` rows high.
    pub fn rows(&self, up: f32, room: f32) -> impl Iterator<Item = (i32, f32)> + '_ {
        let top = self.top(up);
        let from = self.row_at(top);
        (from..=self.last)
            .map(move |line| (line, self.row(line) - top))
            .take_while(move |(_, y)| *y < room)
            .filter(move |(line, y)| *y > -1.0 && !self.is_folded(*line))
    }

    /// The row at `y`, or the one a block there is under.
    pub fn row_at(&self, y: f32) -> i32 {
        // Blocks only push rows down: the row is at most `y` in, and at
        // least that less every block.
        // And folded ones pull them up.
        let hidden: i32 = self.folded.iter().map(|(a, b)| b + 1 - a).sum();
        let all = self.sum(|_| true) + hidden as f32;
        let (mut low, mut high) = (
            ((y - all).floor() as i32).clamp(self.first, self.last.max(self.first)),
            ((y + all).floor() as i32).clamp(self.first, self.last.max(self.first)),
        );
        while low < high {
            let middle = low + (high - low + 1) / 2;
            if self.row(middle) <= y {
                low = middle;
            } else {
                high = middle - 1;
            }
        }
        low
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(after: i32, rows: f32) -> Slot {
        Slot { after, rows }
    }

    fn shown(f: &Flow, up: f32) -> Vec<(i32, f32)> {
        f.rows(up, f.height).collect()
    }

    #[test]
    fn with_no_blocks_it_is_the_screen_and_its_scrollback() {
        let f = Flow::new(-100, 23, 24, vec![]);
        let live = shown(&f, 0.0);
        assert_eq!((live[0], live[23]), ((0, 0.0), (23, 23.0)));
        assert_eq!(live.len(), 24);
        let up = shown(&f, 10.0);
        assert_eq!((up[0], up[23]), ((-10, 0.0), (13, 23.0)));
        assert_eq!(f.most(), 100.0);
        assert_eq!(f.top(500.0), -100.0);
    }

    #[test]
    fn a_block_with_room_under_it_moves_only_what_follows() {
        // Four rows used of 24.
        let f = Flow::new(0, 3, 24, vec![slot(1, 5.5)]);
        assert_eq!(
            shown(&f, 0.0),
            [(0, 0.0), (1, 1.0), (2, 7.5), (3, 8.5)],
            "the top stays where it was"
        );
        assert_eq!(f.block(0), 2.0);
        assert_eq!(f.most(), 0.0);
    }

    #[test]
    fn without_room_the_newest_stays_and_the_top_scrolls_off() {
        let f = Flow::new(0, 23, 24, vec![slot(22, 6.0)]);
        let live = shown(&f, 0.0);
        assert_eq!(live.first(), Some(&(6, 0.0)));
        assert_eq!(live.last(), Some(&(23, 23.0)));
        assert_eq!(f.block(0) - f.top(0.0), 17.0);
        // What was pushed off is still reached, with no scrollback.
        assert_eq!(f.most(), 6.0);
        assert_eq!(shown(&f, 6.0)[0], (0, 0.0));
    }

    #[test]
    fn a_block_above_the_first_row_starts_the_view() {
        let f = Flow::new(0, 0, 24, vec![slot(-1, 4.0)]);
        assert_eq!(f.block(0), 0.0);
        assert_eq!(shown(&f, 0.0), [(0, 4.0)]);
        // The screen filled: it goes up with the rows under it, and the
        // step from no scrollback to some is not seen.
        let full = Flow::new(0, 23, 24, vec![slot(-1, 4.0)]);
        assert_eq!(shown(&full, 0.0)[0], (0, 0.0));
        let more = Flow::new(-1, 23, 24, vec![slot(-2, 4.0)]);
        assert_eq!(shown(&more, 0.0)[0], (0, 0.0));
        assert_eq!(more.most(), 5.0);
        assert_eq!(more.block(0), more.top(5.0));
    }

    #[test]
    fn blocks_under_one_row_keep_the_order_they_were_made_in() {
        let f = Flow::new(0, 5, 24, vec![slot(4, 1.0), slot(2, 3.0), slot(2, 2.0)]);
        assert_eq!(f.slots(), [slot(2, 3.0), slot(2, 2.0), slot(4, 1.0)]);
        assert_eq!((f.block(0), f.block(1), f.block(2)), (3.0, 6.0, 10.0));
        assert_eq!(f.row(5), 11.0);
    }

    #[test]
    fn a_hidden_prompt_leaves_the_block_last() {
        // Rows 0 to 9 shown of a screen whose row 10 is the prompt.
        let f = Flow::new(0, 9, 12, vec![slot(9, 4.0)]);
        assert_eq!(f.top(0.0), 2.0);
        assert_eq!(f.block(0), 10.0);
        // Nothing above the prompt at all.
        let f = Flow::new(0, -1, 12, vec![slot(-1, 4.0)]);
        assert_eq!((f.top(0.0), f.block(0)), (0.0, 0.0));
        assert_eq!(shown(&f, 0.0), []);
    }

    #[test]
    fn every_point_finds_its_row_and_a_block_the_row_above_it() {
        let f = Flow::new(
            -40,
            20,
            24,
            vec![slot(-10, 3.25), slot(5, 7.5), slot(5, 1.0)],
        );
        for line in -40..=20 {
            assert_eq!(f.row_at(f.row(line)), line);
            assert_eq!(f.row_at(f.row(line) + 0.99), line);
        }
        for i in 0..3 {
            assert_eq!(f.row_at(f.block(i) + 0.1), f.slots()[i].after);
        }
        assert_eq!((f.row_at(-900.0), f.row_at(900.0)), (-40, 20));
    }

    #[test]
    fn a_found_row_comes_into_view_only_when_it_is_out_of_it() {
        let f = Flow::new(-200, 23, 24, vec![slot(-50, 10.0)]);
        assert_eq!(f.showing(3, 0.0), 0.0);
        for line in [-200, -120, -51, -50, -49, -3] {
            let up = f.showing(line, 0.0);
            assert!(
                shown(&f, up).iter().any(|(l, y)| *l == line && *y >= 0.0),
                "{line}"
            );
        }
    }

    #[test]
    fn folded_rows_take_no_room_and_are_never_found() {
        for first in [0, -30] {
            let f = Flow::new(first, 20, 12, vec![slot(4, 2.0), slot(9, 0.0)]).fold(vec![(5, 9)]);
            assert_eq!(f.row(5), f.row(10), "nothing stands between");
            assert_eq!(f.row(10) - f.row(4), 3.0, "its row and the block");
            assert_eq!(f.block(1), f.row(10));
            let seen = shown(&f, 8.0);
            assert!(seen.iter().all(|(l, _)| !(5..=9).contains(l)), "{seen:?}");
            for line in (first..=4).chain(10..=20) {
                assert_eq!(f.row_at(f.row(line) + 0.5), line);
            }
            let all = (20 - first + 1 - 5 + 2) as f32;
            assert_eq!(f.most(), all - 12.0);
        }
        // In the scrollback, and over the edge into the screen.
        let f = Flow::new(-30, 20, 12, vec![]).fold(vec![(-20, 3)]);
        assert_eq!(f.row(4) - f.row(-21), 1.0);
        assert_eq!(f.row_at(f.row(-21)), -21);
        // The line being typed on is never among them.
        let f = Flow::new(0, 5, 12, vec![]).fold(vec![(2, 5)]);
        assert_eq!(f.rows(0.0, 12.0).last(), Some((5, 2.0)));
    }

    #[test]
    fn up_and_top_are_each_others_way_back() {
        let f = Flow::new(-30, 23, 24, vec![slot(20, 6.5)]);
        for up in [0.0, 1.0, 12.5, 36.5] {
            assert_eq!(f.up(f.top(up)), up);
        }
    }
}

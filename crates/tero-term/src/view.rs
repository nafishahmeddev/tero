use crate::Link;
use crate::blocks::{BlockId, Rail};
use crate::colors::resolve;
use crate::flow::Flow;
use crate::input;
use crate::model::{Select, SelectKind, Terminal, cell_text};
use alacritty_terminal::index::{Column, Line, Point as GridPoint};
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::{Color as AnsiColor, CursorShape, NamedColor};
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::text::{self, Paragraph as _, Renderer as _};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, overlay};
use iced::alignment;
use iced::{
    Color, Element, Event, Length, Pixels, Point, Rectangle, Renderer, Size, Vector, keyboard,
    window,
};
use tero_ui::theme::TerminalStyle as Look;
use tero_ui::{Theme, tokens};

/// What a cell's size depends on.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Metrics {
    font: iced::Font,
    size: f32,
    line_height: f32,
}

fn metrics(look: &Look) -> Metrics {
    Metrics {
        font: look.font,
        size: look.size,
        line_height: look.line_height,
    }
}

/// Which keys a terminal leaves to the app.
type Leaves<'a> = Box<dyn Fn(&keyboard::Key, keyboard::Modifiers) -> bool + 'a>;

/// What a key does instead of reaching the shell, by the key, what is
/// held with it and what it types.
type Takes<'a, M> =
    Box<dyn Fn(&keyboard::Key, keyboard::Modifiers, Option<&str>) -> Option<M> + 'a>;

/// Draws a [`Terminal`] and turns input into bytes.
pub struct TerminalView<'a, M> {
    terminal: &'a Terminal,
    focused: bool,
    look: Look,
    padding: f32,
    on_input: Box<dyn Fn(Vec<u8>) -> M + 'a>,
    on_resize: Box<dyn Fn(u16, u16) -> M + 'a>,
    on_scroll: Option<Box<dyn Fn(i32) -> M + 'a>>,
    on_select: Option<Box<dyn Fn(Select) -> M + 'a>>,
    on_menu: Option<Box<dyn Fn(Point) -> M + 'a>>,
    on_link: Option<Box<dyn Fn(LinkEvent) -> M + 'a>>,
    /// Keys the terminal leaves to the app (its shortcuts).
    leaves: Leaves<'a>,
    takes: Takes<'a, M>,
    /// Option/Alt sends Esc before the key (Meta). Off: Option types
    /// the character the layout gives it.
    alt_is_meta: bool,
    /// What stands between its rows, by the block it fills.
    blocks: Vec<BlockId>,
    contents: Vec<Element<'a, M, Theme, Renderer>>,
    /// The blocks that take no room: what fills one stands over the row
    /// under it.
    over: Vec<BlockId>,
    rails: Vec<Rail>,
    rail_color: Color,
    on_measure: Option<Box<dyn Fn(BlockId, f32) -> M + 'a>>,
}

impl<'a, M> TerminalView<'a, M> {
    pub fn new(
        terminal: &'a Terminal,
        on_input: impl Fn(Vec<u8>) -> M + 'a,
        on_resize: impl Fn(u16, u16) -> M + 'a,
    ) -> Self {
        Self {
            terminal,
            focused: true,
            look: Look::default(),
            padding: tokens::space::LG,
            on_input: Box::new(on_input),
            on_resize: Box::new(on_resize),
            on_scroll: None,
            on_select: None,
            on_menu: None,
            on_link: None,
            leaves: Box::new(|_, m| m.logo() || (m.control() && m.shift())),
            takes: Box::new(|_, _, _| None),
            alt_is_meta: true,
            blocks: Vec::new(),
            contents: Vec::new(),
            over: Vec::new(),
            rails: Vec::new(),
            rail_color: Color::TRANSPARENT,
            on_measure: None,
        }
    }

    /// Which keys go to the app instead of the shell. By default every
    /// ⌘ key and every Ctrl+Shift key.
    pub fn leaves(mut self, f: impl Fn(&keyboard::Key, keyboard::Modifiers) -> bool + 'a) -> Self {
        self.leaves = Box::new(f);
        self
    }

    /// Keys that do something here instead of going to the shell, for as
    /// long as they mean it.
    pub fn takes(
        mut self,
        f: impl Fn(&keyboard::Key, keyboard::Modifiers, Option<&str>) -> Option<M> + 'a,
    ) -> Self {
        self.takes = Box::new(f);
        self
    }

    /// Whether Option/Alt is Meta (Esc first) or types its character.
    pub fn alt_is_meta(mut self, meta: bool) -> Self {
        self.alt_is_meta = meta;
        self
    }

    /// Whether keystrokes go to this terminal.
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// Font, size, line spacing and colours.
    pub fn style(mut self, look: Look) -> Self {
        self.look = look;
        self
    }

    pub fn padding(mut self, padding: f32) -> Self {
        self.padding = padding;
        self
    }

    /// Scroll through history (lines, positive = up).
    pub fn on_scroll(mut self, f: impl Fn(i32) -> M + 'a) -> Self {
        self.on_scroll = Some(Box::new(f));
        self
    }

    /// Mouse selection. Without it the terminal is not selectable.
    pub fn on_select(mut self, f: impl Fn(Select) -> M + 'a) -> Self {
        self.on_select = Some(Box::new(f));
        self
    }

    /// Right-click opens a menu at the pointer (window coordinates).
    pub fn on_menu(mut self, f: impl Fn(Point) -> M + 'a) -> Self {
        self.on_menu = Some(Box::new(f));
        self
    }

    /// Links: with ⌘ held (Ctrl elsewhere) the one under the pointer is
    /// underlined and named, and a click opens it; a right-click says
    /// which link the menu opens over.
    pub fn on_link(mut self, f: impl Fn(LinkEvent) -> M + 'a) -> Self {
        self.on_link = Some(Box::new(f));
        self
    }

    /// The link at `position`, if any.
    fn link_under(&self, layout: Layout<'_>, cell: Size, position: Point) -> Option<Link> {
        let (column, line, _) = self.cell_at(layout, cell, position);
        self.terminal.link_at(column, line)
    }

    /// Show the link under `cursor` while ⌘ is held, telling the app when
    /// it changes.
    fn hover(
        &self,
        state: &mut State,
        layout: Layout<'_>,
        cell: Size,
        cursor: mouse::Cursor,
        shell: &mut Shell<'_, M>,
    ) {
        let Some(on_link) = &self.on_link else {
            return;
        };
        let under = cursor
            .position_over(layout.bounds())
            .filter(|_| state.modifiers.command() && !state.dragging)
            .and_then(|p| self.link_under(layout, cell, p));
        if under != state.hovered {
            state.hovered = under.clone();
            shell.publish(on_link(LinkEvent::Hover(under)));
            shell.request_redraw();
        }
    }

    /// What fills the terminal's blocks. `on_measure` hears how high
    /// each came out, in rows.
    pub fn blocks(
        mut self,
        blocks: impl IntoIterator<Item = (BlockId, Element<'a, M, Theme, Renderer>)>,
        on_measure: impl Fn(BlockId, f32) -> M + 'a,
    ) -> Self {
        (self.blocks, self.contents) = blocks.into_iter().unzip();
        self.on_measure = Some(Box::new(on_measure));
        self
    }

    /// Blocks that take no room between the rows: a mark beside the row
    /// under it.
    pub fn over(mut self, blocks: impl IntoIterator<Item = BlockId>) -> Self {
        self.over = blocks.into_iter().collect();
        self
    }

    /// Lines down the terminal's edge, beside its own rows. The blocks
    /// between those draw their part themselves.
    pub fn rails(mut self, rails: Vec<Rail>, color: Color) -> Self {
        self.rails = rails;
        self.rail_color = color;
        self
    }

    /// How many rows block `id` takes when what fills it is `height` high.
    fn rows_of(&self, id: BlockId, height: f32, cell: Size) -> f32 {
        if self.over.contains(&id) {
            0.0
        } else {
            height / cell.height
        }
    }

    /// Where everything goes, with each block as high as it was laid out.
    fn flow(&self, layout: Layout<'_>, cell: Size) -> (Vec<BlockId>, Flow) {
        self.terminal.flow_with(|id| {
            let i = self.blocks.iter().position(|b| *b == id)?;
            let node = layout.children().nth(i)?;
            Some(self.rows_of(id, node.bounds().height, cell))
        })
    }

    /// The cell under `position`, clamped to the rows there are, and
    /// whether the pointer is on its right half. Over a block it is the
    /// row above.
    fn cell_at(&self, layout: Layout<'_>, cell: Size, position: Point) -> (u16, i32, bool) {
        let bounds = layout.bounds();
        let x = (position.x - bounds.x - self.padding).max(0.0);
        let y = (position.y - bounds.y - self.padding).clamp(0.0, bounds.height);
        let column = (x / cell.width).floor();
        let right_half = x - column * cell.width > cell.width / 2.0;
        let column = (column as u16).min(self.terminal.columns().saturating_sub(1));
        let (_, flow) = self.flow(layout, cell);
        let top = flow.top(self.terminal.scrolled());
        (column, flow.row_at(top + y / cell.height), right_half)
    }

    fn grid_for(&self, bounds: Rectangle, cell: Size) -> (u16, u16) {
        let w = (bounds.width - 2.0 * self.padding).max(cell.width);
        let h = (bounds.height - 2.0 * self.padding).max(cell.height);
        (
            (w / cell.width).floor().max(2.0) as u16,
            (h / cell.height).floor().max(1.0) as u16,
        )
    }
}

#[derive(Default)]
struct State {
    /// The metrics a cell was measured with, and its size.
    cell: Option<(Metrics, Size)>,
    /// Last size we asked the app to apply, so we only ask once.
    requested: Option<(u16, u16)>,
    scroll_accum: f32,
    /// Left button held after a press inside the terminal.
    dragging: bool,
    last_click: Option<mouse::Click>,
    /// The key held down was pressed while this terminal had the
    /// keyboard. Only then does it repeat here.
    pressed_here: bool,
    modifiers: keyboard::Modifiers,
    /// Keys this terminal sent a press of and that are still down: only
    /// their releases are sent.
    down: Vec<keyboard::key::Physical>,
    /// The link shown under the pointer while ⌘ is held.
    hovered: Option<Link>,
}

/// What happens to a link in a terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkEvent {
    /// ⌘ is held over this link, or over none any more.
    Hover(Option<Link>),
    /// ⌘-clicked.
    Open(Link),
    /// The menu opens over this link, or over none.
    Menu(Option<Link>),
}

fn measure(renderer: &Renderer, m: Metrics) -> Size {
    let p = <Renderer as text::Renderer>::Paragraph::with_text(text::Text {
        content: "MMMMMMMMMM",
        bounds: Size::INFINITE,
        size: Pixels(m.size),
        line_height: text::LineHeight::Relative(m.line_height),
        font: m.font,
        align_x: text::Alignment::Left,
        align_y: alignment::Vertical::Top,
        shaping: text::Shaping::Basic,
        wrapping: text::Wrapping::None,
    });
    let b = p.min_bounds();
    let _ = renderer;
    Size::new(b.width / 10.0, b.height)
}

impl State {
    fn cell(&mut self, renderer: &Renderer, m: Metrics) -> Size {
        match self.cell {
            Some((known, c)) if known == m => c,
            _ => {
                let c = measure(renderer, m);
                self.cell = Some((m, c));
                c
            }
        }
    }
}

impl<M> Widget<M, Theme, Renderer> for TerminalView<'_, M> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        self.contents.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.contents);
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let size = limits.max();
        if self.contents.is_empty() {
            return layout::Node::new(size);
        }
        let cell = tree
            .state
            .downcast_mut::<State>()
            .cell(renderer, metrics(&self.look));
        let across = layout::Limits::new(Size::ZERO, Size::new(size.width, f32::INFINITY));
        let nodes: Vec<layout::Node> = self
            .contents
            .iter_mut()
            .zip(&mut tree.children)
            .map(|(c, t)| c.as_widget_mut().layout(t, renderer, &across))
            .collect();
        let (ids, flow) = self.terminal.flow_with(|id| {
            let i = self.blocks.iter().position(|b| *b == id)?;
            Some(self.rows_of(id, nodes[i].size().height, cell))
        });
        let top = flow.top(self.terminal.scrolled());
        let nodes = self
            .blocks
            .iter()
            .zip(nodes)
            .map(|(id, node)| {
                let y = match ids.iter().position(|i| i == id) {
                    Some(i) => self.padding + (flow.block(i) - top) * cell.height,
                    // Not shown: a full-screen program has the screen.
                    None => -node.size().height - 1.0,
                };
                node.move_to(Point::new(0.0, y.round()))
            })
            .collect();
        layout::Node::with_children(size, nodes)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.traverse(&mut |operation| {
            for ((c, t), l) in self
                .contents
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
            {
                c.as_widget_mut().operate(t, l, renderer, operation);
            }
        });
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        overlay::from_children(
            &mut self.contents,
            tree,
            layout,
            renderer,
            viewport,
            translation,
        )
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        // Blocks first. One that is scrolled partly out is not under a
        // pointer outside the terminal.
        let inside = if cursor.is_over(bounds) {
            cursor
        } else {
            mouse::Cursor::Unavailable
        };
        let seen = bounds.intersection(viewport).unwrap_or(bounds);
        for ((c, t), l) in self
            .contents
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            c.as_widget_mut()
                .update(t, event, l, inside, renderer, clipboard, shell, &seen);
        }
        if shell.is_event_captured() {
            return;
        }
        let on_block = layout.children().any(|l| inside.is_over(l.bounds()));

        let state = tree.state.downcast_mut::<State>();
        let cell = state.cell(renderer, metrics(&self.look));

        match event {
            Event::Window(window::Event::RedrawRequested(_))
            | Event::Window(window::Event::Resized(_)) => {
                let grid = self.grid_for(bounds, cell);
                let current = (self.terminal.columns(), self.terminal.lines());
                if grid != current && state.requested != Some(grid) {
                    state.requested = Some(grid);
                    shell.publish((self.on_resize)(grid.0, grid.1));
                }
                if let Some(on_measure) = &self.on_measure {
                    for (id, l) in self.blocks.iter().zip(layout.children()) {
                        let rows = self.rows_of(*id, l.bounds().height, cell);
                        if self.terminal.block_rows(*id).is_some_and(|r| r != rows) {
                            shell.publish(on_measure(*id, rows));
                        }
                    }
                }
                // Output moves under a still pointer: the link may too.
                if state.hovered.is_some() {
                    self.hover(state, layout, cell, inside, shell);
                }
            }
            Event::Window(window::Event::Unfocused) => {
                // ⌘ may be let go in another app: forget it here, and keys
                // let go there never report a release.
                state.modifiers = keyboard::Modifiers::default();
                state.down.clear();
                self.hover(state, layout, cell, inside, shell);
            }
            Event::Keyboard(keyboard::Event::KeyPressed {
                key,
                modified_key,
                physical_key,
                location,
                modifiers,
                text,
                repeat,
            }) => {
                // A key held since before the keyboard came here (Return
                // on a button that put a command at the prompt) is not
                // typed: its repeats would run the command.
                if !repeat {
                    state.pressed_here = self.focused;
                }
                if !self.focused {
                    return;
                }
                if !state.pressed_here {
                    shell.capture_event();
                    return;
                }
                // Shortcuts are the app's: not typed, not taken.
                if (self.leaves)(key, *modifiers) {
                    return;
                }
                if let Some(m) = (self.takes)(key, *modifiers, text.as_deref()) {
                    if !repeat {
                        shell.publish(m);
                    }
                    shell.capture_event();
                    return;
                }
                let e = input::KeyEvent {
                    key,
                    shifted: modified_key,
                    location: *location,
                    modifiers: *modifiers,
                    text: text.as_deref(),
                    kind: if *repeat {
                        input::Kind::Repeat
                    } else {
                        input::Kind::Press
                    },
                };
                if let Some(bytes) = input::encode(&e, self.terminal.mode(), self.alt_is_meta) {
                    if !state.down.contains(physical_key) {
                        state.down.push(*physical_key);
                    }
                    shell.publish((self.on_input)(bytes));
                    shell.capture_event();
                }
            }
            // A release, for a program that asked for them, of a key this
            // terminal sent: never one the app took.
            Event::Keyboard(keyboard::Event::KeyReleased {
                key,
                modified_key,
                physical_key,
                location,
                modifiers,
            }) => {
                let Some(at) = state.down.iter().position(|k| k == physical_key) else {
                    return;
                };
                state.down.swap_remove(at);
                let e = input::KeyEvent {
                    key,
                    shifted: modified_key,
                    location: *location,
                    modifiers: *modifiers,
                    text: None,
                    kind: input::Kind::Release,
                };
                if self.focused
                    && let Some(bytes) = input::encode(&e, self.terminal.mode(), self.alt_is_meta)
                {
                    shell.publish((self.on_input)(bytes));
                    shell.capture_event();
                }
            }
            Event::Keyboard(keyboard::Event::ModifiersChanged(m)) => {
                state.modifiers = *m;
                self.hover(state, layout, cell, inside, shell);
            }
            Event::Mouse(mouse::Event::ButtonPressed(_)) if on_block => {}
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                if state.hovered.is_some() =>
            {
                if let (Some(on_link), Some(link)) = (&self.on_link, state.hovered.clone()) {
                    shell.publish(on_link(LinkEvent::Open(link)));
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let (Some(on_select), Some(position)) =
                    (&self.on_select, cursor.position_over(bounds))
                else {
                    return;
                };
                let click = mouse::Click::new(position, mouse::Button::Left, state.last_click);
                state.last_click = Some(click);
                state.dragging = true;
                let (column, line, right_half) = self.cell_at(layout, cell, position);
                let kind = match click.kind() {
                    mouse::click::Kind::Single => SelectKind::Chars,
                    mouse::click::Kind::Double => SelectKind::Words,
                    mouse::click::Kind::Triple => SelectKind::Lines,
                };
                shell.publish(on_select(Select::Start {
                    column,
                    line,
                    right_half,
                    kind,
                }));
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                if let (Some(on_menu), Some(position)) =
                    (&self.on_menu, cursor.position_over(bounds))
                {
                    if let Some(on_link) = &self.on_link {
                        let link = self.link_under(layout, cell, position);
                        shell.publish(on_link(LinkEvent::Menu(link)));
                    }
                    shell.publish(on_menu(position));
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorLeft)
                if !state.dragging =>
            {
                self.hover(state, layout, cell, inside, shell);
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) if state.dragging => {
                if let Some(on_select) = &self.on_select {
                    let (column, line, right_half) = self.cell_at(layout, cell, *position);
                    shell.publish(on_select(Select::Extend {
                        column,
                        line,
                        right_half,
                    }));
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.dragging => {
                state.dragging = false;
                if let Some(on_select) = &self.on_select {
                    shell.publish(on_select(Select::Finish));
                }
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if cursor.is_over(bounds) => {
                let lines = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y * 3.0,
                    mouse::ScrollDelta::Pixels { y, .. } => *y / cell.height,
                };
                state.scroll_accum += lines;
                let whole = state.scroll_accum.trunc() as i32;
                if whole == 0 {
                    return;
                }
                state.scroll_accum -= whole as f32;
                let mode = self.terminal.mode();
                if mode.contains(TermMode::ALT_SCREEN) && mode.contains(TermMode::ALTERNATE_SCROLL)
                {
                    // Full-screen apps (less, vim): send arrow keys instead.
                    let key: &[u8] = if whole > 0 { b"\x1bOA" } else { b"\x1bOB" };
                    shell.publish((self.on_input)(key.repeat(whole.unsigned_abs() as usize)));
                } else if let Some(f) = &self.on_scroll {
                    shell.publish(f(whole));
                }
                shell.capture_event();
            }
            _ => {}
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        pointer: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let cell = state
            .cell
            .filter(|(m, _)| *m == metrics(&self.look))
            .map(|(_, c)| c)
            .unwrap_or_else(|| measure(renderer, metrics(&self.look)));
        let bounds = layout.bounds();
        let palette = &self.look.colors;

        renderer.fill_quad(
            Quad {
                bounds,
                ..Quad::default()
            },
            palette.background,
        );

        let origin = Point::new(bounds.x + self.padding, bounds.y + self.padding);
        let content = self.terminal.term.renderable_content();
        let cursor = content.cursor;
        let selection = content.selection;
        let clip = bounds;

        let (_, flow) = self.flow(layout, cell);
        let room = (bounds.height - self.padding) / cell.height;
        let rows: Vec<(i32, f32)> = flow.rows(self.terminal.scrolled(), room).collect();
        let grid = self.terminal.term.grid();
        let columns = usize::from(self.terminal.columns());
        // Highlighted words, row by row; never in a full-screen program.
        let words = &self.terminal.highlights;
        let tinted: Vec<Vec<Option<usize>>> = if words.is_empty() || self.terminal.full_screen() {
            Vec::new()
        } else {
            rows.iter()
                .map(|(line, _)| {
                    let row = &grid[Line(*line)];
                    let text: Vec<char> = (0..columns).map(|col| row[Column(col)].c).collect();
                    words.colours(&text)
                })
                .collect()
        };
        let cells = rows.iter().enumerate().flat_map(|(i, (line, y))| {
            let row = &grid[Line(*line)];
            let tint = tinted.get(i);
            (0..columns).map(move |col| {
                let hue = tint.and_then(|t| t.get(col).copied().flatten());
                (*line, *y, col, &row[Column(col)], hue)
            })
        });

        let mut run = Run::default();
        for (line, row, col, c, hue) in cells {
            if c.flags
                .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
            {
                continue;
            }

            // A highlighted word takes its colour; the background stays.
            let mut fg = hue.map_or_else(|| resolve(c.fg, palette), |h| palette.ansi[h % 16]);
            let mut bg = match c.bg {
                AnsiColor::Named(NamedColor::Background) => None,
                other => Some(resolve(other, palette)),
            };
            if c.flags.contains(Flags::INVERSE) {
                let f = fg;
                fg = bg.unwrap_or(palette.background);
                bg = Some(f);
            }
            if selection.is_some_and(|s| s.contains(GridPoint::new(Line(line), Column(col)))) {
                bg = Some(palette.selection);
            }
            if c.flags.contains(Flags::DIM) {
                fg.a *= 0.66;
            }
            let marks = c.zerowidth().unwrap_or(&[]);
            let ch = cell_text(c.c, marks, c.flags.contains(Flags::HIDDEN));
            let linked = state.hovered.as_ref().is_some_and(|l| l.covers(line, col));
            let style = Style {
                fg,
                bg,
                bold: c.flags.contains(Flags::BOLD),
                underline: linked || c.flags.intersects(Flags::ALL_UNDERLINES),
                strike: c.flags.contains(Flags::STRIKEOUT),
            };
            let wide = c.flags.contains(Flags::WIDE_CHAR);

            if run.row != row
                || run.style != style
                || run.end_col != col
                || wide
                || run.wide
                || !ch.is_ascii()
            {
                run.flush(renderer, origin, cell, &self.look, clip);
                run = Run {
                    row,
                    start_col: col,
                    end_col: col,
                    style,
                    text: String::new(),
                    wide,
                };
            }
            run.text.push_str(&ch);
            run.end_col = col + if wide { 2 } else { 1 };
        }
        run.flush(renderer, origin, cell, &self.look, clip);

        // The cursor, where its row is in view.
        let on = rows.iter().find(|(line, _)| *line == cursor.point.line.0);
        if let Some((_, row)) = on
            && cursor.shape != CursorShape::Hidden
        {
            let x = origin.x + cursor.point.column.0 as f32 * cell.width;
            let y = origin.y + row * cell.height;
            let color = palette.cursor;
            let rect = |x, y, w, h| Rectangle {
                x,
                y,
                width: w,
                height: h,
            };
            match (cursor.shape, self.focused) {
                (CursorShape::Beam, _) => renderer.fill_quad(
                    Quad {
                        bounds: rect(x, y, 2.0, cell.height),
                        ..Quad::default()
                    },
                    color,
                ),
                (CursorShape::Underline, _) => renderer.fill_quad(
                    Quad {
                        bounds: rect(x, y + cell.height - 2.0, cell.width, 2.0),
                        ..Quad::default()
                    },
                    color,
                ),
                (_, true) if cursor.shape == CursorShape::Block => renderer.fill_quad(
                    Quad {
                        bounds: rect(x, y, cell.width, cell.height),
                        ..Quad::default()
                    },
                    Color { a: 0.85, ..color },
                ),
                _ => renderer.fill_quad(
                    Quad {
                        bounds: rect(x, y, cell.width, cell.height),
                        border: iced::border::width(1.0).color(color),
                        ..Quad::default()
                    },
                    Color::TRANSPARENT,
                ),
            }
        }

        // The lines beside the rows, but where a mark draws its own part.
        let marked: Vec<i32> = self
            .over
            .iter()
            .filter(|id| self.blocks.contains(id))
            .filter_map(|id| self.terminal.row_under(*id))
            .collect();
        for rail in &self.rails {
            let Some((from, to)) = self.terminal.beside(rail) else {
                continue;
            };
            let beside =
                |(line, _): &&(i32, f32)| (from..=to).contains(line) && !marked.contains(line);
            for (_, row) in rows.iter().filter(beside) {
                // Whole pixels, as blocks stand on, so that its pieces meet.
                let top = (origin.y + row * cell.height).round();
                let end = (origin.y + (row + 1.0) * cell.height).round();
                let part = Rectangle {
                    x: bounds.x + (tokens::rail::WIDTH - tokens::rail::LINE) / 2.0,
                    y: top,
                    width: tokens::rail::LINE,
                    height: end - top,
                };
                if let Some(bounds) = part.intersection(&clip) {
                    renderer.fill_quad(
                        Quad {
                            bounds,
                            ..Quad::default()
                        },
                        self.rail_color,
                    );
                }
            }
        }

        // The blocks, over the rows and cut where the terminal ends.
        let Some(seen) = bounds.intersection(viewport) else {
            return;
        };
        let pointer = if pointer.is_over(bounds) {
            pointer
        } else {
            mouse::Cursor::Unavailable
        };
        for ((c, t), l) in self
            .contents
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
        {
            if l.bounds().intersects(&seen) {
                renderer.with_layer(seen, |renderer| {
                    c.as_widget()
                        .draw(t, renderer, theme, style, l, pointer, &seen);
                });
            }
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        if !cursor.is_over(layout.bounds()) {
            return mouse::Interaction::None;
        }
        let on = self
            .contents
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .find(|(_, l)| cursor.is_over(l.bounds()));
        if let Some(((c, t), l)) = on {
            c.as_widget()
                .mouse_interaction(t, l, cursor, viewport, renderer)
        } else if tree.state.downcast_ref::<State>().hovered.is_some() {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::Text
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Style {
    fg: Color,
    bg: Option<Color>,
    bold: bool,
    underline: bool,
    strike: bool,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            fg: Color::WHITE,
            bg: None,
            bold: false,
            underline: false,
            strike: false,
        }
    }
}

/// Consecutive cells on one row sharing a style, drawn with one text call.
#[derive(Default)]
struct Run {
    /// Where its row is, from the first in view.
    row: f32,
    start_col: usize,
    end_col: usize,
    style: Style,
    text: String,
    wide: bool,
}

impl Run {
    fn flush(
        &mut self,
        renderer: &mut Renderer,
        origin: Point,
        cell: Size,
        look: &Look,
        clip: Rectangle,
    ) {
        if self.text.is_empty() {
            return;
        }
        let x = origin.x + self.start_col as f32 * cell.width;
        let y = origin.y + self.row * cell.height;
        let width = (self.end_col - self.start_col) as f32 * cell.width;
        let fill = Rectangle {
            x,
            y,
            width,
            height: cell.height,
        };
        // Kept inside, as the text is: until the shell hears of a new
        // size, the grid can be larger than the view.
        if let Some(bg) = self.style.bg
            && let Some(fill) = fill.intersection(&clip)
        {
            renderer.fill_quad(
                Quad {
                    bounds: fill,
                    snap: true,
                    ..Quad::default()
                },
                bg,
            );
        }
        if !self.text.trim_end().is_empty() {
            let ascii = self.text.is_ascii();
            renderer.fill_text(
                text::Text {
                    content: std::mem::take(&mut self.text),
                    bounds: Size::new(width + cell.width, cell.height),
                    size: Pixels(look.size),
                    line_height: text::LineHeight::Relative(look.line_height),
                    font: if self.style.bold {
                        look.bold
                    } else {
                        look.font
                    },
                    align_x: text::Alignment::Left,
                    align_y: alignment::Vertical::Top,
                    shaping: if ascii {
                        text::Shaping::Basic
                    } else {
                        text::Shaping::Advanced
                    },
                    wrapping: text::Wrapping::None,
                },
                Point::new(x, y),
                self.style.fg,
                clip,
            );
        }
        let line = |dy: f32| Rectangle {
            x,
            y: y + dy,
            width,
            height: 1.0,
        };
        if self.style.underline {
            renderer.fill_quad(
                Quad {
                    bounds: line(cell.height - 2.0),
                    ..Quad::default()
                },
                self.style.fg,
            );
        }
        if self.style.strike {
            renderer.fill_quad(
                Quad {
                    bounds: line(cell.height / 2.0),
                    ..Quad::default()
                },
                self.style.fg,
            );
        }
        self.text.clear();
    }
}

impl<'a, M: 'a> From<TerminalView<'a, M>> for Element<'a, M, Theme, Renderer> {
    fn from(v: TerminalView<'a, M>) -> Self {
        Element::new(v)
    }
}

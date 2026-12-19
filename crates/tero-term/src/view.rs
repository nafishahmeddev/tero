use crate::colors::resolve;
use crate::input;
use crate::model::{Select, SelectKind, Terminal, cell_text};
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::{Color as AnsiColor, CursorShape, NamedColor};
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::text::{self, Paragraph as _, Renderer as _};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse};
use iced::alignment;
use iced::{
    Color, Element, Event, Length, Pixels, Point, Rectangle, Renderer, Size, keyboard, window,
};
use tero_ui::Theme;
use tero_ui::theme::TerminalStyle as Look;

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
    /// Keys the terminal leaves to the app (its shortcuts).
    leaves: Leaves<'a>,
    /// Option/Alt sends Esc before the key (Meta). Off: Option types
    /// the character the layout gives it.
    alt_is_meta: bool,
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
            padding: 12.0,
            on_input: Box::new(on_input),
            on_resize: Box::new(on_resize),
            on_scroll: None,
            on_select: None,
            on_menu: None,
            leaves: Box::new(|_, m| m.logo() || (m.control() && m.shift())),
            alt_is_meta: true,
        }
    }

    /// Which keys go to the app instead of the shell. By default every
    /// ⌘ key and every Ctrl+Shift key.
    pub fn leaves(mut self, f: impl Fn(&keyboard::Key, keyboard::Modifiers) -> bool + 'a) -> Self {
        self.leaves = Box::new(f);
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

    /// The cell under `position`, clamped to the grid, and whether the
    /// pointer is on its right half.
    fn cell_at(&self, bounds: Rectangle, cell: Size, position: Point) -> (u16, u16, bool) {
        let x = (position.x - bounds.x - self.padding).max(0.0);
        let y = (position.y - bounds.y - self.padding).max(0.0);
        let column = (x / cell.width).floor();
        let right_half = x - column * cell.width > cell.width / 2.0;
        let column = (column as u16).min(self.terminal.columns().saturating_sub(1));
        let line = ((y / cell.height).floor() as u16).min(self.terminal.lines().saturating_sub(1));
        (column, line, right_half)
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

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let bounds = layout.bounds();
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
            }
            Event::Keyboard(keyboard::Event::KeyPressed {
                key,
                modifiers,
                text,
                repeat,
                ..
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
                if let Some(bytes) = input::encode(
                    key,
                    *modifiers,
                    text.as_deref(),
                    self.terminal.mode(),
                    self.alt_is_meta,
                ) {
                    shell.publish((self.on_input)(bytes));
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
                let (column, line, right_half) = self.cell_at(bounds, cell, position);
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
                    shell.publish(on_menu(position));
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) if state.dragging => {
                if let Some(on_select) = &self.on_select {
                    let (column, line, right_half) = self.cell_at(bounds, cell, *position);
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
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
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
        let offset = content.display_offset as i32;
        let cursor = content.cursor;
        let selection = content.selection;
        let clip = bounds;

        let mut run = Run::default();
        for indexed in content.display_iter {
            let row = indexed.point.line.0 + offset;
            let col = indexed.point.column.0;
            let c = &indexed.cell;
            if c.flags
                .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
            {
                continue;
            }

            let mut fg = resolve(c.fg, palette);
            let mut bg = match c.bg {
                AnsiColor::Named(NamedColor::Background) => None,
                other => Some(resolve(other, palette)),
            };
            if c.flags.contains(Flags::INVERSE) {
                let f = fg;
                fg = bg.unwrap_or(palette.background);
                bg = Some(f);
            }
            if selection.is_some_and(|s| s.contains(indexed.point)) {
                bg = Some(palette.selection);
            }
            if c.flags.contains(Flags::DIM) {
                fg.a *= 0.66;
            }
            let marks = c.zerowidth().unwrap_or(&[]);
            let ch = cell_text(c.c, marks, c.flags.contains(Flags::HIDDEN));
            let style = Style {
                fg,
                bg,
                bold: c.flags.contains(Flags::BOLD),
                underline: c.flags.intersects(Flags::ALL_UNDERLINES),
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

        // Cursor (only on the live screen).
        if offset == 0 && cursor.shape != CursorShape::Hidden {
            let x = origin.x + cursor.point.column.0 as f32 * cell.width;
            let y = origin.y + (cursor.point.line.0) as f32 * cell.height;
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
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Text
        } else {
            mouse::Interaction::None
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
    row: i32,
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
        let y = origin.y + self.row as f32 * cell.height;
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

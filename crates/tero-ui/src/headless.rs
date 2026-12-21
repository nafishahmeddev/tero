//! Drawing an element off screen, at any size and scale, without a window.
//!
//! Used by the screenshot runs and the layout checks: a window is limited
//! by the display it is on, this is not, so every screen can be seen and
//! measured at every breakpoint.
use crate::{Element, Theme};
use iced::advanced::renderer::{Headless, Style};
use iced::advanced::widget::Tree;
use iced::advanced::widget::{Id, Operation, operation};
use iced::advanced::{Layout, Renderer as _, layout, mouse};
use iced::{Rectangle, Size, Vector};

/// What a layout check found in one drawn element.
#[derive(Debug, Default)]
pub struct Report {
    /// Laid out past the window's edges outside any scrolling body:
    /// content the window cannot show.
    pub spills: Vec<Rectangle>,
    /// Every scrolling body: where it sits, and how tall its content is.
    pub scrolls: Vec<Scroll>,
    /// Every container with an id, and where it was laid out (a
    /// scrolled-away one where its scroller put it).
    pub marked: Vec<(Id, Rectangle)>,
    /// Every box laid out (containers, rows, columns, buttons), with the
    /// box it sits in: for checking that controls never touch.
    pub boxes: Vec<Boxed>,
}

/// One laid-out box and the index of the box it sits in.
#[derive(Debug, Clone)]
pub struct Boxed {
    pub bounds: Rectangle,
    pub parent: Option<usize>,
    pub id: Option<Id>,
}

/// The caret inside a chrome tab (the safe tab's list of safes).
pub const CHROME_CARET: &str = "tero.chrome.caret";

/// Every menu's box, for checking where it opened.
pub const MENU: &str = "tero.menu";

/// The id a box takes when it joins its children on purpose (a list's
/// rows, a segmented track, a split button): they may touch.
pub const JOINED: &str = "tero.joined";

/// Ids that mark a list's parts, for checking they line up: a row, its
/// lead (tile or icon) and its title column.
pub mod list {
    pub const ROW: &str = "tero.list.row";
    pub const LEAD: &str = "tero.list.lead";
    pub const TITLE: &str = "tero.list.title";
    /// A card in a grid.
    pub const CARD: &str = "tero.list.card";
    /// A section's heading, and the card a list of rows sits on.
    pub const HEAD: &str = "tero.list.head";
    pub const SURFACE: &str = "tero.list.surface";
}

impl Report {
    /// Pairs of control-sized boxes side by side (or one above the other)
    /// in the same box with less than `min` between them: borders and
    /// fills that touch. Boxes that overlap are layers (a stack), not
    /// neighbours; children of a [`JOINED`] box are left alone.
    pub fn touching(&self, min: f32) -> Vec<(Rectangle, Rectangle)> {
        use crate::tokens::control;
        let control_sized = |b: &Rectangle| {
            b.height >= control::XS - SLACK && b.height <= control::LG + SLACK && b.width > SLACK
        };
        let joined = Id::new(JOINED);
        let mut out = Vec::new();
        for (i, a) in self.boxes.iter().enumerate() {
            if !control_sized(&a.bounds) {
                continue;
            }
            // The box it sits in, or a wrapper laid out over exactly that
            // box, may say its children are joined.
            let mut up = a.parent;
            let mut is_joined = false;
            while let Some(p) = up {
                let parent = &self.boxes[p];
                if parent.id.as_ref() == Some(&joined) {
                    is_joined = true;
                    break;
                }
                up = parent
                    .parent
                    .filter(|g| self.boxes[*g].bounds == parent.bounds);
            }
            if is_joined {
                continue;
            }
            for b in self.boxes[i + 1..].iter().filter(|b| b.parent == a.parent) {
                if !control_sized(&b.bounds) {
                    continue;
                }
                let (a, b) = (a.bounds, b.bounds);
                let across = a.y < b.y + b.height - SLACK && b.y < a.y + a.height - SLACK;
                let along = a.x < b.x + b.width - SLACK && b.x < a.x + a.width - SLACK;
                let gap = if across && !along {
                    (b.x - (a.x + a.width)).max(a.x - (b.x + b.width))
                } else if along && !across {
                    (b.y - (a.y + a.height)).max(a.y - (b.y + b.height))
                } else {
                    continue;
                };
                if gap > -SLACK && gap < min - SLACK {
                    out.push((a, b));
                }
            }
        }
        out
    }

    /// Rows of one list that do not line up: a lead or title column at
    /// another x, or another height; and cards of one grid of another
    /// width or with uneven gutters. Each finding says what and where.
    pub fn misaligned(&self) -> Vec<String> {
        let id = |s: &'static str| Some(Id::new(s));
        let (row, lead, title, card) = (
            id(list::ROW),
            id(list::LEAD),
            id(list::TITLE),
            id(list::CARD),
        );
        let within = |mut i: usize, top: usize| loop {
            match self.boxes[i].parent {
                Some(p) if p == top => return true,
                Some(p) => i = p,
                None => return false,
            }
        };
        let part = |r: usize, which: &Option<Id>| {
            (r + 1..self.boxes.len())
                .find(|&j| self.boxes[j].id == *which && within(j, r))
                .map(|j| self.boxes[j].bounds)
        };
        // The list a row is in: the nearest box holding more than it.
        let list_of = |mut i: usize| loop {
            match self.boxes[i].parent {
                Some(p) if self.boxes[p].bounds.height > self.boxes[i].bounds.height + SLACK => {
                    return Some(p);
                }
                Some(p) => i = p,
                None => return None,
            }
        };
        let mut out = Vec::new();
        let mut lists: Vec<(Option<usize>, Vec<usize>)> = Vec::new();
        for (i, b) in self.boxes.iter().enumerate() {
            if b.id == row {
                let l = list_of(i);
                match lists.iter_mut().find(|(k, _)| *k == l) {
                    Some((_, rows)) => rows.push(i),
                    None => lists.push((l, vec![i])),
                }
            }
        }
        for (_, rows) in &lists {
            let first = rows[0];
            let at = |r: usize| self.boxes[r].bounds;
            for &r in &rows[1..] {
                if (at(r).height - at(first).height).abs() > SLACK {
                    out.push(format!(
                        "row height {} vs {} at {:?}",
                        at(r).height,
                        at(first).height,
                        at(r)
                    ));
                }
                for (name, which) in [("lead", &lead), ("title", &title)] {
                    let x = |r: usize| part(r, which).map(|b| b.x - at(r).x);
                    if let (Some(a), Some(b)) = (x(first), x(r))
                        && (a - b).abs() > SLACK
                    {
                        out.push(format!("{name} at +{b} vs +{a} in row {:?}", at(r)));
                    }
                }
            }
        }
        // Cards: one width, and the same gutter between neighbours.
        let cards: Vec<Rectangle> = self
            .boxes
            .iter()
            .filter(|b| b.id == card)
            .map(|b| b.bounds)
            .collect();
        if let Some(first) = cards.first() {
            let mut gaps = Vec::new();
            for c in &cards {
                if (c.width - first.width).abs() > SLACK {
                    out.push(format!(
                        "card width {} vs {} at {c:?}",
                        c.width, first.width
                    ));
                }
                if let Some(n) = cards
                    .iter()
                    .filter(|n| (n.y - c.y).abs() < SLACK && n.x > c.x)
                    .min_by(|a, b| a.x.total_cmp(&b.x))
                {
                    gaps.push(n.x - (c.x + c.width));
                }
            }
            if let Some(g) = gaps.first()
                && gaps.iter().any(|h| (h - g).abs() > SLACK)
            {
                out.push(format!("uneven card gutters {gaps:?}"));
            }
        }
        out
    }

    /// Where the container with this id was laid out.
    pub fn bounds(&self, id: impl Into<Id>) -> Option<Rectangle> {
        let id = id.into();
        self.marked.iter().find(|(i, _)| *i == id).map(|(_, b)| *b)
    }
}

/// One scrolling body.
#[derive(Debug, Clone, Copy)]
pub struct Scroll {
    pub bounds: Rectangle,
    pub content: Size,
}

impl Scroll {
    /// Its content is taller than it, so it scrolls.
    pub fn scrolls(&self) -> bool {
        self.content.height > self.bounds.height + SLACK
    }
}

/// Pixels of a drawn element, RGBA, row by row.
pub struct Frame {
    pub size: Size<u32>,
    pub rgba: Vec<u8>,
}

/// Rendering off screen: a renderer with Tero's fonts loaded.
pub struct Canvas {
    renderer: iced::Renderer,
}

impl Canvas {
    /// The software renderer, so frames are the same on every machine.
    pub fn new() -> Option<Self> {
        crate::fonts::install();
        // A still frame shows things settled, not part way through
        // appearing.
        crate::tokens::motion::set_reduced(true);
        let renderer = iced::futures::executor::block_on(iced::Renderer::new(
            crate::fonts::UI,
            crate::tokens::text::BODY.into(),
            Some("tiny-skia"),
        ))?;
        Some(Self { renderer })
    }

    /// Press and release the left button at `at` on `element` laid out at
    /// `size`, as a click there: the messages it sends, in order. For
    /// checking what a click reaches (a tab or the space beside it).
    pub fn click<M>(&mut self, element: Element<'_, M>, size: Size, at: iced::Point) -> Vec<M> {
        use iced::mouse::{Button, Event as Mouse};
        let mut element = element;
        let mut tree = Tree::new(element.as_widget());
        let node = element.as_widget_mut().layout(
            &mut tree,
            &self.renderer,
            &layout::Limits::new(Size::ZERO, size),
        );
        let viewport = Rectangle::with_size(size);
        let cursor = mouse::Cursor::Available(at);
        let mut out = Vec::new();
        for event in [
            iced::Event::Mouse(Mouse::CursorMoved { position: at }),
            iced::Event::Mouse(Mouse::ButtonPressed(Button::Left)),
            iced::Event::Mouse(Mouse::ButtonReleased(Button::Left)),
        ] {
            element.as_widget_mut().update(
                &mut tree,
                &event,
                Layout::new(&node),
                cursor,
                &self.renderer,
                &mut iced::advanced::clipboard::Null,
                &mut iced::advanced::Shell::new(&mut out),
                &viewport,
            );
        }
        out
    }

    /// Lay `element` out in `size` (logical pixels), draw it at `scale`, and
    /// check its layout: what spills out of the window, and every scrolling
    /// body.
    pub fn draw<M>(
        &mut self,
        element: Element<'_, M>,
        size: Size,
        scale: f32,
        theme: &Theme,
    ) -> (Frame, Report) {
        self.draw_scrolled(element, size, scale, theme, Scrolled::Start)
    }

    /// [`Canvas::draw`] with every scrolling body moved to `at` first, to
    /// see and check the end of a long page or list.
    pub fn draw_scrolled<M>(
        &mut self,
        element: Element<'_, M>,
        size: Size,
        scale: f32,
        theme: &Theme,
        at: Scrolled,
    ) -> (Frame, Report) {
        let mut element = element;
        let mut tree = Tree::new(element.as_widget());
        let node = element.as_widget_mut().layout(
            &mut tree,
            &self.renderer,
            &layout::Limits::new(Size::ZERO, size),
        );
        if at == Scrolled::End {
            element.as_widget_mut().operate(
                &mut tree,
                Layout::new(&node),
                &self.renderer,
                &mut SnapAll(iced::widget::scrollable::RelativeOffset {
                    x: None,
                    y: Some(1.0),
                }),
            );
        }
        let viewport = Rectangle::with_size(size);
        // Widgets settle their look (hovered, disabled...) on the first
        // redraw event, as they would in a window.
        let mut ignored = Vec::new();
        element.as_widget_mut().update(
            &mut tree,
            &iced::Event::Window(iced::window::Event::RedrawRequested(
                iced::time::Instant::now(),
            )),
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &self.renderer,
            &mut iced::advanced::clipboard::Null,
            &mut iced::advanced::Shell::new(&mut ignored),
            &viewport,
        );
        self.renderer.reset(viewport);
        let palette = &theme.colors;
        element.as_widget().draw(
            &tree,
            &mut self.renderer,
            theme,
            &Style {
                text_color: palette.text,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &viewport,
        );
        let physical = Size::new(
            (size.width * scale).round() as u32,
            (size.height * scale).round() as u32,
        );
        let rgba = self.renderer.screenshot(physical, scale, palette.bg);
        let mut finder = Finder::default();
        element
            .as_widget_mut()
            .operate(&mut tree, Layout::new(&node), &self.renderer, &mut finder);
        let mut report = Report {
            scrolls: finder.scrolls,
            marked: finder.marked,
            boxes: finder.boxes,
            ..Report::default()
        };
        overflow(Layout::new(&node), size, &mut report);
        (
            Frame {
                size: physical,
                rgba,
            },
            report,
        )
    }
}

impl Canvas {
    /// A scene `size` big whose widget state lasts from one element to
    /// the next, as a window's does: for checking what survives a change
    /// (focus, a dialog opening and closing).
    pub fn scene(&mut self, size: Size) -> Scene<'_> {
        Scene {
            canvas: self,
            tree: None,
            size,
        }
    }
}

/// See [`Canvas::scene`].
pub struct Scene<'c> {
    canvas: &'c mut Canvas,
    tree: Option<Tree>,
    size: Size,
}

impl Scene<'_> {
    /// Take `element` as the scene's new view, keeping what state matches.
    fn show<M>(&mut self, element: &mut Element<'_, M>) -> (Tree, layout::Node) {
        let mut tree = match self.tree.take() {
            Some(mut t) => {
                t.diff(element.as_widget());
                t
            }
            None => Tree::new(element.as_widget()),
        };
        let node = element.as_widget_mut().layout(
            &mut tree,
            &self.canvas.renderer,
            &layout::Limits::new(Size::ZERO, self.size),
        );
        (tree, node)
    }

    /// Draw `element` as the scene stands, with the pointer at `at`: its
    /// widgets keep what earlier events left (a hover, a held key).
    pub fn draw<M>(
        &mut self,
        mut element: Element<'_, M>,
        at: iced::Point,
        scale: f32,
        theme: &Theme,
    ) -> Frame {
        let (tree, node) = self.show(&mut element);
        let viewport = Rectangle::with_size(self.size);
        let renderer = &mut self.canvas.renderer;
        renderer.reset(viewport);
        element.as_widget().draw(
            &tree,
            renderer,
            theme,
            &Style {
                text_color: theme.colors.text,
            },
            Layout::new(&node),
            mouse::Cursor::Available(at),
            &viewport,
        );
        let physical = Size::new(
            (self.size.width * scale).round() as u32,
            (self.size.height * scale).round() as u32,
        );
        let rgba = renderer.screenshot(physical, scale, theme.colors.bg);
        self.tree = Some(tree);
        Frame {
            size: physical,
            rgba,
        }
    }

    /// Run `operation` over `element` to its end, as the runtime does.
    pub fn operate<M, T>(
        &mut self,
        mut element: Element<'_, M>,
        operation: impl operation::Operation<T> + 'static,
    ) -> Option<T> {
        let (mut tree, node) = self.show(&mut element);
        let mut current: Box<dyn operation::Operation<T>> = Box::new(operation);
        let out = loop {
            element.as_widget_mut().operate(
                &mut tree,
                Layout::new(&node),
                &self.canvas.renderer,
                &mut operation::black_box(current.as_mut()),
            );
            match current.finish() {
                operation::Outcome::None => break None,
                operation::Outcome::Some(t) => break Some(t),
                operation::Outcome::Chain(next) => current = next,
            }
        };
        self.tree = Some(tree);
        out
    }

    /// Send `event` to `element` with the pointer at `at`: the messages it
    /// publishes. For pointer paths (press, moves, release) where the view
    /// changes between steps, as a drag's does.
    pub fn event<M>(
        &mut self,
        element: Element<'_, M>,
        event: iced::Event,
        at: iced::Point,
    ) -> Vec<M> {
        self.event_status(element, event, at).0
    }

    /// As [`Scene::event`], and whether a widget took the event (so the
    /// window's own listeners would not hear it as free).
    pub fn event_status<M>(
        &mut self,
        mut element: Element<'_, M>,
        event: iced::Event,
        at: iced::Point,
    ) -> (Vec<M>, iced::event::Status) {
        let (mut tree, node) = self.show(&mut element);
        let viewport = Rectangle::with_size(self.size);
        let mut out = Vec::new();
        let mut shell = iced::advanced::Shell::new(&mut out);
        element.as_widget_mut().update(
            &mut tree,
            &event,
            Layout::new(&node),
            mouse::Cursor::Available(at),
            &self.canvas.renderer,
            &mut iced::advanced::clipboard::Null,
            &mut shell,
            &viewport,
        );
        let status = shell.event_status();
        drop(shell);
        self.tree = Some(tree);
        (out, status)
    }

    /// Where the container with `id` is laid out in `element`.
    pub fn bounds<M>(
        &mut self,
        mut element: Element<'_, M>,
        id: impl Into<Id>,
    ) -> Option<Rectangle> {
        let (mut tree, node) = self.show(&mut element);
        let mut finder = Finder::default();
        element.as_widget_mut().operate(
            &mut tree,
            Layout::new(&node),
            &self.canvas.renderer,
            &mut finder,
        );
        self.tree = Some(tree);
        let id = id.into();
        finder
            .marked
            .into_iter()
            .find(|(m, _)| *m == id)
            .map(|(_, b)| b)
    }

    /// Click at `at` on `element`: the messages it sends.
    pub fn click<M>(&mut self, mut element: Element<'_, M>, at: iced::Point) -> Vec<M> {
        use iced::mouse::{Button, Event as Mouse};
        let (mut tree, node) = self.show(&mut element);
        let viewport = Rectangle::with_size(self.size);
        let cursor = mouse::Cursor::Available(at);
        let mut out = Vec::new();
        for event in [
            iced::Event::Mouse(Mouse::CursorMoved { position: at }),
            iced::Event::Mouse(Mouse::ButtonPressed(Button::Left)),
            iced::Event::Mouse(Mouse::ButtonReleased(Button::Left)),
        ] {
            element.as_widget_mut().update(
                &mut tree,
                &event,
                Layout::new(&node),
                cursor,
                &self.canvas.renderer,
                &mut iced::advanced::clipboard::Null,
                &mut iced::advanced::Shell::new(&mut out),
                &viewport,
            );
        }
        self.tree = Some(tree);
        out
    }
}

/// Where [`Canvas::draw_scrolled`] puts every scrolling body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scrolled {
    Start,
    End,
}

/// Moves every scrollable to one relative offset.
struct SnapAll(iced::widget::scrollable::RelativeOffset<Option<f32>>);

impl Operation for SnapAll {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        _bounds: Rectangle,
        _content_bounds: Rectangle,
        _translation: Vector,
        state: &mut dyn operation::Scrollable,
    ) {
        state.snap_to(self.0);
    }
}

/// Collects every scrollable's bounds and content size, and every
/// container that has an id.
#[derive(Default)]
struct Finder {
    scrolls: Vec<Scroll>,
    marked: Vec<(Id, Rectangle)>,
    boxes: Vec<Boxed>,
    /// The boxes being walked into, outermost first.
    within: Vec<usize>,
    /// The box just reported, whose children a walk would be.
    fresh: Option<usize>,
}

impl Operation for Finder {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        // iced reports a box, then walks into it; a walk with no box
        // reported first stays in the current one.
        let entered = self.fresh.take();
        if let Some(b) = entered {
            self.within.push(b);
        }
        operate(self);
        self.fresh = None;
        if entered.is_some() {
            self.within.pop();
        }
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if let Some(id) = id {
            self.marked.push((id.clone(), bounds));
        }
        self.fresh = Some(self.boxes.len());
        self.boxes.push(Boxed {
            bounds,
            parent: self.within.last().copied(),
            id: id.cloned(),
        });
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        bounds: Rectangle,
        content_bounds: Rectangle,
        _translation: Vector,
        _state: &mut dyn operation::Scrollable,
    ) {
        self.scrolls.push(Scroll {
            bounds,
            content: content_bounds.size(),
        });
    }

    // A field with an id is found as a marked box is.
    fn text_input(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        _state: &mut dyn operation::TextInput,
    ) {
        if let Some(id) = id {
            self.marked.push((id.clone(), bounds));
        }
    }
}

/// Everything laid out past the window's edges. A scrolling body must fit
/// the window itself; its content may be as tall as it likes. (iced
/// squeezes a column that is too tall rather than spilling it, which is
/// why every long body goes through the shared scroll and is listed in
/// [`Report::scrolls`].)
fn overflow(at: Layout<'_>, window: Size, report: &mut Report) {
    let b = at.bounds();
    let outside = b.x < -SLACK
        || b.y < -SLACK
        || b.x + b.width > window.width + SLACK
        || b.y + b.height > window.height + SLACK;
    if outside {
        report.spills.push(b);
        return;
    }
    if report.scrolls.iter().any(|s| s.bounds == b) {
        return;
    }
    for child in at.children() {
        overflow(child, window, report);
    }
}

/// Sub-pixel rounding is not an overflow.
const SLACK: f32 = 0.5;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::{PanelTab, page, side_panel};
    use iced::widget::{column, space};

    /// A body taller than any window.
    fn tall<'a>() -> Element<'a, ()> {
        column((0..60).map(|_| space().height(crate::tokens::control::MD).into())).into()
    }

    fn check(element: Element<'_, ()>, size: Size) -> Report {
        let mut canvas = Canvas::new().expect("software renderer");
        canvas.draw(element, size, 1.0, &Theme::new(true)).1
    }

    const SMALL: Size = Size::new(720.0, 520.0);

    #[test]
    fn a_page_scrolls_its_body_and_keeps_its_head() {
        let r = check(
            page(space().height(crate::tokens::control::LG), tall()),
            SMALL,
        );
        assert!(r.spills.is_empty(), "{:?}", r.spills);
        assert_eq!(r.scrolls.len(), 1);
        let body = r.scrolls[0];
        assert!(body.scrolls());
        // The head sits above the scrolling body, not in it.
        assert!(body.bounds.y >= crate::tokens::control::LG);
        assert!(body.bounds.y + body.bounds.height <= SMALL.height + SLACK);
    }

    #[test]
    fn the_session_panel_scrolls_below_its_tab_strip() {
        let tabs = [
            PanelTab {
                value: 0,
                icon: crate::Icon::Palette,
                label: "Themes",
            },
            PanelTab {
                value: 1,
                icon: crate::Icon::Snippet,
                label: "Snippets",
            },
        ];
        let r = check(side_panel(&tabs, 0, |_| (), tall()), SMALL);
        assert!(r.spills.is_empty(), "{:?}", r.spills);
        assert_eq!(r.scrolls.len(), 1);
        assert!(r.scrolls[0].scrolls());
        assert!(r.scrolls[0].bounds.y >= crate::tokens::size::ICON_TAB);
    }
}

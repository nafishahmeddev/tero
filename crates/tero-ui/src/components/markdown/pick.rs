//! Selecting text in an answer, as in the terminal it stands in: drag,
//! double-click for a word, triple-click for a paragraph.
//!
//! An answer is many texts (paragraphs, list marks, cells, code). Each is
//! a [`Piece`]; [`pickable`] holds the selection over all of them in
//! reading order and tells the app what is selected.
use crate::{Element, Theme};
use iced::advanced::graphics::text::Paragraph;
use iced::advanced::graphics::text::cosmic_text::Cursor;
use iced::advanced::layout::{self, Layout};
use iced::advanced::mouse::{self, click};
use iced::advanced::text::{LineHeight, Paragraph as _, Shaping, Span, Text, Wrapping};
use iced::advanced::widget::{Id, Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, overlay, renderer, text::Renderer as _};
use iced::{Event, Font, Length, Pixels, Point, Rectangle, Renderer, Size, Vector, alignment};
use std::any::Any;

/// Styled text that can be part of a selection. `after` is what stands
/// between it and the next piece when both are copied.
pub(super) struct Words<'a> {
    pub spans: Vec<Span<'a, (), Font>>,
    pub size: f32,
    pub line_height: f32,
    pub font: Font,
    pub after: &'static str,
}

/// What [`Words`] keeps: its text laid out, and the part selected.
#[derive(Default)]
struct Piece {
    spans: Vec<Span<'static, (), Font>>,
    laid: Paragraph,
    after: &'static str,
    picked: Option<(Cursor, Cursor)>,
}

impl Piece {
    fn start() -> Cursor {
        Cursor::new(0, 0)
    }

    fn end(&self) -> Cursor {
        let lines = &self.laid.buffer().lines;
        let last = lines.len().saturating_sub(1);
        Cursor::new(last, lines.get(last).map_or(0, |l| l.text().len()))
    }

    /// The letter boundary nearest to `at`, from the piece's top left.
    fn hit(&self, at: Point) -> Cursor {
        if at.y < 0.0 {
            return Self::start();
        }
        if at.y >= self.laid.min_bounds().height {
            return self.end();
        }
        let hit = self.laid.buffer().hit(at.x.max(0.0), at.y);
        let hit = hit.unwrap_or_else(|| self.end());
        Cursor::new(hit.line, hit.index)
    }

    /// The word at `at`: as far as there is no blank.
    fn word(&self, at: Cursor) -> (Cursor, Cursor) {
        let Some(line) = self.laid.buffer().lines.get(at.line) else {
            return (at, at);
        };
        let (before, behind) = line.text().split_at(at.index);
        let start = before
            .char_indices()
            .rev()
            .find(|(_, c)| c.is_whitespace())
            .map_or(0, |(i, c)| i + c.len_utf8());
        let end = behind
            .find(char::is_whitespace)
            .map_or(line.text().len(), |i| at.index + i);
        (Cursor::new(at.line, start), Cursor::new(at.line, end))
    }

    fn text(&self) -> Option<String> {
        let (from, to) = self.picked?;
        let mut out = String::new();
        for (i, line) in self.laid.buffer().lines.iter().enumerate() {
            if !(from.line..=to.line).contains(&i) {
                continue;
            }
            if i > from.line {
                out.push('\n');
            }
            let text = line.text();
            let start = if i == from.line { from.index } else { 0 };
            let end = if i == to.line { to.index } else { text.len() };
            out.push_str(text.get(start..end).unwrap_or_default());
        }
        Some(out)
    }
}

impl<M> Widget<M, Theme, Renderer> for Words<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Piece>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Piece::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    fn layout(&mut self, tree: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        let piece = tree.state.downcast_mut::<Piece>();
        piece.after = self.after;
        layout::sized(limits, Length::Shrink, Length::Shrink, |limits| {
            let bounds = limits.max();
            let same = piece.spans.len() == self.spans.len()
                && piece
                    .spans
                    .iter()
                    .zip(&self.spans)
                    .all(|(a, b)| a.text == b.text);
            if piece.spans != self.spans || piece.laid.bounds() != bounds {
                piece.laid = Paragraph::with_spans(Text {
                    content: self.spans.as_slice(),
                    bounds,
                    size: Pixels(self.size),
                    line_height: LineHeight::Relative(self.line_height),
                    font: self.font,
                    align_x: iced::advanced::text::Alignment::Default,
                    align_y: alignment::Vertical::Top,
                    shaping: Shaping::Advanced,
                    wrapping: Wrapping::WordOrGlyph,
                });
                piece.spans = self.spans.iter().cloned().map(Span::to_static).collect();
            }
            if !same {
                piece.picked = None;
            }
            piece.laid.min_bounds()
        })
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        _: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.custom(None, layout.bounds(), tree.state.downcast_mut::<Piece>());
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        if !layout.bounds().intersects(viewport) {
            return;
        }
        let piece = tree.state.downcast_ref::<Piece>();
        let at = layout.position() - Point::ORIGIN;
        for (i, span) in self.spans.iter().enumerate() {
            let Some(fill) = span.highlight else { continue };
            for r in piece.laid.span_bounds(i) {
                let quad = renderer::Quad {
                    bounds: r.expand(span.padding) + at,
                    border: fill.border,
                    ..renderer::Quad::default()
                };
                renderer.fill_quad(quad, fill.background);
            }
        }
        if let Some((from, to)) = piece.picked {
            for run in piece.laid.buffer().layout_runs() {
                let Some((x, width)) = run.highlight(from, to) else {
                    continue;
                };
                let bounds = Rectangle::new(
                    Point::new(x, run.line_top),
                    Size::new(width, run.line_height),
                );
                let quad = renderer::Quad {
                    bounds: bounds + at,
                    ..renderer::Quad::default()
                };
                renderer.fill_quad(quad, theme.terminal.selection);
            }
        }
        for (i, span) in self.spans.iter().enumerate() {
            if !span.strikethrough {
                continue;
            }
            for r in piece.laid.span_bounds(i) {
                let bounds = Rectangle::new(
                    Point::new(r.x, r.center_y()),
                    Size::new(r.width, crate::tokens::prose::STRIKE),
                );
                let quad = renderer::Quad {
                    bounds: bounds + at,
                    ..renderer::Quad::default()
                };
                renderer.fill_quad(quad, span.color.unwrap_or(style.text_color));
            }
        }
        renderer.fill_paragraph(&piece.laid, layout.position(), style.text_color, *viewport);
    }
}

impl<'a, M: 'a> From<Words<'a>> for Element<'a, M> {
    fn from(w: Words<'a>) -> Self {
        Element::new(w)
    }
}

/// Where the pointer is in an answer: a piece, in reading order, and the
/// place in its text.
type Spot = (usize, Cursor);

/// Visits every piece with its place in reading order.
struct Each<F> {
    next: usize,
    f: F,
}

impl<F: FnMut(usize, Rectangle, &mut Piece) + Send> Operation for Each<F> {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn custom(&mut self, _: Option<&Id>, bounds: Rectangle, state: &mut dyn Any) {
        if let Some(piece) = state.downcast_mut::<Piece>() {
            (self.f)(self.next, bounds, piece);
            self.next += 1;
        }
    }
}

/// `content`'s text can be selected; `on_pick` hears what is, once the
/// pointer is let go, and `None` when nothing is any more.
pub(super) fn pickable<'a, M: 'a>(
    content: Element<'a, M>,
    on_pick: impl Fn(Option<String>) -> M + 'a,
) -> Element<'a, M> {
    Element::new(Pickable {
        content,
        on_pick: Box::new(on_pick),
    })
}

struct Pickable<'a, M> {
    content: Element<'a, M>,
    on_pick: Box<dyn Fn(Option<String>) -> M + 'a>,
}

#[derive(Default)]
struct Picking {
    /// What the press took: a spot, a word or a paragraph, from and to.
    from: Option<(Spot, Spot)>,
    kind: Option<click::Kind>,
    last: Option<mouse::Click>,
    dragging: bool,
    any: bool,
}

fn before(a: Spot, b: Spot) -> bool {
    (a.0, a.1.line, a.1.index) < (b.0, b.1.line, b.1.index)
}

impl<M> Pickable<'_, M> {
    fn each(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        f: impl FnMut(usize, Rectangle, &mut Piece) + Send,
    ) {
        let content = self.content.as_widget_mut();
        let mut each = Each { next: 0, f };
        content.operate(&mut tree.children[0], layout, renderer, &mut each);
    }

    /// What a pointer at `at` takes: the piece nearest to it, up and down
    /// first, and there a spot, a word or all of it.
    fn taken(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        at: Point,
        kind: click::Kind,
    ) -> Option<(Spot, Spot)> {
        let off = |from: f32, to: f32, x: f32| (from - x).max(x - to).max(0.0);
        let mut best: Option<((f32, f32), (Spot, Spot))> = None;
        self.each(tree, layout, renderer, |i, b, piece| {
            let far = (
                off(b.y, b.y + b.height, at.y),
                off(b.x, b.x + b.width, at.x),
            );
            if best.is_some_and(|(nearest, _)| nearest <= far) {
                return;
            }
            let hit = piece.hit(at - Vector::new(b.x, b.y));
            let (from, to) = match kind {
                click::Kind::Single => (hit, hit),
                click::Kind::Double => piece.word(hit),
                click::Kind::Triple => (Piece::start(), piece.end()),
            };
            best = Some((far, ((i, from), (i, to))));
        });
        best.map(|(_, taken)| taken)
    }

    /// Select from the first of `a` and `b` to the last.
    fn select(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        a: (Spot, Spot),
        b: (Spot, Spot),
    ) {
        let from = if before(b.0, a.0) { b.0 } else { a.0 };
        let to = if before(a.1, b.1) { b.1 } else { a.1 };
        self.each(tree, layout, renderer, |i, _, piece| {
            let start = if i == from.0 { from.1 } else { Piece::start() };
            let end = if i == to.0 { to.1 } else { piece.end() };
            piece.picked = ((from.0..=to.0).contains(&i) && before((i, start), (i, end)))
                .then_some((start, end));
        });
    }

    fn text(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer) -> Option<String> {
        let mut out = String::new();
        let mut gap = "";
        self.each(tree, layout, renderer, |_, _, piece| {
            if let Some(text) = piece.text() {
                out.push_str(gap);
                out.push_str(&text);
                gap = piece.after;
            }
        });
        (!out.is_empty()).then_some(out)
    }
}

impl<M> Widget<M, Theme, Renderer> for Pickable<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Picking>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Picking::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, r: &Renderer, limits: &layout::Limits) -> layout::Node {
        let content = self.content.as_widget_mut();
        content.layout(&mut tree.children[0], r, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let content = self.content.as_widget_mut();
        content.operate(&mut tree.children[0], layout, renderer, operation);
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
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                // A press on a button in the answer is the button's.
                let at = cursor
                    .position_over(layout.bounds())
                    .filter(|p| viewport.contains(*p) && !shell.is_event_captured());
                let picking = tree.state.downcast_mut::<Picking>();
                let had = std::mem::take(&mut picking.any);
                let kind = at.map(|at| {
                    let click = mouse::Click::new(at, mouse::Button::Left, picking.last);
                    picking.last = Some(click);
                    click.kind()
                });
                picking.kind = kind;
                picking.dragging = at.is_some();
                let taken = at
                    .zip(kind)
                    .and_then(|(at, kind)| self.taken(tree, layout, renderer, at, kind));
                tree.state.downcast_mut::<Picking>().from = taken;
                match taken {
                    Some(t) => self.select(tree, layout, renderer, t, t),
                    None if had => self.each(tree, layout, renderer, |_, _, p| p.picked = None),
                    None => {}
                }
                if had {
                    shell.publish((self.on_pick)(None));
                }
                if had || taken.is_some() {
                    shell.request_redraw();
                }
                if taken.is_some() {
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let picking = tree.state.downcast_ref::<Picking>();
                let (true, Some(from), Some(kind), Some(at)) = (
                    picking.dragging,
                    picking.from,
                    picking.kind,
                    cursor.land().position(),
                ) else {
                    return;
                };
                if let Some(to) = self.taken(tree, layout, renderer, at, kind) {
                    self.select(tree, layout, renderer, from, to);
                }
                shell.request_redraw();
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                let picking = tree.state.downcast_mut::<Picking>();
                if !std::mem::take(&mut picking.dragging) {
                    return;
                }
                if let Some(text) = self.text(tree, layout, renderer) {
                    tree.state.downcast_mut::<Picking>().any = true;
                    shell.publish((self.on_pick)(Some(text)));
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
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let on = self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        );
        if on == mouse::Interaction::None && cursor.is_over(layout.bounds()) {
            mouse::Interaction::Text
        } else {
            on
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::super::{OnCopy, markdown};
    use crate::headless::{Canvas, Scene};
    use crate::{Element, Theme};
    use iced::mouse::{Button, Event as Mouse};
    use iced::{Event, Point, Size};

    const ANSWER: &str = "Docker holds **most** of it.\n\n1. look\n2. clear\n\n| Folder | Size |\n| --- | --- |\n| logs | 41 GB |\n\n```sh\ndf -h /\nls\n```";
    const SIZE: Size = Size::new(500.0, 400.0);

    #[derive(Debug, Clone, PartialEq)]
    enum Msg {
        Copy(String),
        Picked(Option<String>),
    }

    fn answer(text: &str) -> Element<'static, Msg> {
        let copy: OnCopy<'_, Msg> = Box::new(Msg::Copy);
        markdown(&Theme::night(), text, Some(&copy), Msg::Picked)
    }

    fn send(scene: &mut Scene<'_>, event: Mouse, at: Point) -> Vec<Msg> {
        scene.event(answer(ANSWER), Event::Mouse(event), at)
    }

    fn drag(scene: &mut Scene<'_>, from: Point, to: Point) -> Vec<Msg> {
        let mut out = send(scene, Mouse::ButtonPressed(Button::Left), from);
        out.extend(send(scene, Mouse::CursorMoved { position: to }, to));
        out.extend(send(scene, Mouse::ButtonReleased(Button::Left), to));
        out
    }

    const FIRST: Point = Point::new(0.0, 8.0);
    const END: Point = Point::new(499.0, 399.0);

    #[test]
    fn all_of_an_answer_is_selected_in_reading_order() {
        let Some(mut canvas) = Canvas::new() else {
            return;
        };
        let mut scene = canvas.scene(SIZE);
        let all =
            "Docker holds most of it.\n1. look\n2. clear\nFolder\tSize\nlogs\t41 GB\ndf -h /\nls";
        let picked = vec![Msg::Picked(Some(all.into()))];
        assert_eq!(drag(&mut scene, FIRST, END), picked);
        // The same from its end to its start; what was selected goes first.
        let again = drag(&mut scene, Point::new(499.0, 390.0), FIRST);
        assert_eq!(again.first(), Some(&Msg::Picked(None)));
    }

    #[test]
    fn a_drag_takes_whole_letters_and_a_click_takes_nothing() {
        let Some(mut canvas) = Canvas::new() else {
            return;
        };
        let mut scene = canvas.scene(SIZE);
        assert_eq!(drag(&mut scene, FIRST, FIRST), []);
        let some = drag(&mut scene, FIRST, Point::new(60.0, 8.0));
        let Some(Msg::Picked(Some(text))) = some.last() else {
            panic!("{some:?}");
        };
        assert!(
            text.len() > 2 && "Docker holds most".starts_with(text.as_str()),
            "{text}"
        );
    }

    #[test]
    fn two_clicks_take_a_word_and_three_a_paragraph() {
        let Some(mut canvas) = Canvas::new() else {
            return;
        };
        let mut scene = canvas.scene(SIZE);
        let at = Point::new(10.0, 8.0);
        assert_eq!(drag(&mut scene, at, at), []);
        let word = vec![Msg::Picked(Some("Docker".into()))];
        assert_eq!(drag(&mut scene, at, at), word);
        let line = Msg::Picked(Some("Docker holds most of it.".into()));
        assert_eq!(drag(&mut scene, at, at), vec![Msg::Picked(None), line]);
    }

    #[test]
    fn a_press_elsewhere_or_another_text_ends_it() {
        let Some(mut canvas) = Canvas::new() else {
            return;
        };
        let mut scene = canvas.scene(SIZE);
        drag(&mut scene, FIRST, END);
        let outside = Point::new(900.0, 8.0);
        let press = Mouse::ButtonPressed(Button::Left);
        assert_eq!(send(&mut scene, press, outside), vec![Msg::Picked(None)]);
        assert_eq!(send(&mut scene, press, outside), []);
    }

    #[test]
    fn a_button_in_it_is_still_pressed() {
        let Some(mut canvas) = Canvas::new() else {
            return;
        };
        let mut scene = canvas.scene(SIZE);
        let found = (0..80)
            .flat_map(|y| (0..20).map(move |x| Point::new(499.0 - x as f32 * 4.0, y as f32 * 5.0)))
            .find_map(|p| {
                let out = scene.click(answer(ANSWER), p);
                out.contains(&Msg::Copy("df -h /\nls".into()))
                    .then_some(out)
            });
        let alone = found.is_some_and(|out| !out.iter().any(|m| matches!(m, Msg::Picked(Some(_)))));
        assert!(alone);
    }
}

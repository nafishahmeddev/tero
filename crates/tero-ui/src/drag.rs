//! Drag and drop between any two parts of a screen.
//!
//! * [`source`] wraps the thing being dragged (a tab, a pane header). A
//!   press that travels past [`tokens::drag::THRESHOLD`] becomes a drag; a
//!   press that does not stays an ordinary click on the content.
//! * [`target`] wraps a place that accepts a drop. While the app holds an
//!   active drag it passes the payload in; the target then highlights the
//!   [`Zone`] under the pointer and reports the drop.
//!
//! The app owns the drag: it stores the payload from [`Event::Picked`],
//! hands it to every target that accepts it, and clears it on
//! [`Event::Released`]. A drop message carries its own payload, so the
//! order in which source and target report the release does not matter.
use crate::style::drop::Style;
use crate::{Theme, fonts, tokens};
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad, Renderer as _};
use iced::advanced::text::{self, Paragraph as _, Renderer as _};
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget, mouse, overlay};
use iced::time::Instant;
use iced::{Element, Length, Pixels, Point, Rectangle, Renderer, Size, Vector, alignment, border};

/// What a [`source`] reports.
#[derive(Debug, Clone)]
pub enum Event<P> {
    /// The press became a drag.
    Picked(P),
    /// The pointer moved during the drag (window coordinates).
    Moved(Point),
    /// The button came up: the drag is over, dropped or not.
    Released,
}

/// The part of a [`target`] a drop lands in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Zone {
    Left,
    Right,
    Top,
    Bottom,
    Center,
    /// The target as a whole.
    Whole,
}

/// How a [`target`] divides itself into zones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zones {
    /// Four edges split along the diagonals, plus a centre when `center`.
    /// For panes: a drop splits the pane on that side.
    Edges { center: bool },
    /// Left or right half. For items in a row (tabs): insert before or after.
    Sides,
    /// One zone.
    Whole,
}

impl Zones {
    /// The zone at `p` inside `bounds`.
    pub fn at(self, bounds: Rectangle, p: Point) -> Zone {
        let center = bounds.center();
        match self {
            Zones::Whole => Zone::Whole,
            Zones::Sides => {
                if p.x < center.x {
                    Zone::Left
                } else {
                    Zone::Right
                }
            }
            Zones::Edges { center: has_center } => {
                // Distance from the centre as a share of the half size, so
                // the diagonals run corner to corner whatever the aspect.
                let dx = (p.x - center.x) / (bounds.width / 2.0).max(1.0);
                let dy = (p.y - center.y) / (bounds.height / 2.0).max(1.0);
                let core = tokens::drag::CENTER_SHARE;
                if has_center && dx.abs() < core && dy.abs() < core {
                    Zone::Center
                } else if dx.abs() >= dy.abs() {
                    if dx < 0.0 { Zone::Left } else { Zone::Right }
                } else if dy < 0.0 {
                    Zone::Top
                } else {
                    Zone::Bottom
                }
            }
        }
    }
}

/// The hint a pane shows for a drop in `zone`.
pub fn split_hint(zone: Zone) -> String {
    match zone {
        Zone::Left => "Split left",
        Zone::Right => "Split right",
        Zone::Top => "Split up",
        Zone::Bottom => "Split down",
        Zone::Center => "Swap panes",
        Zone::Whole => "Move here",
    }
    .to_owned()
}

/// The area that lights up for `zone`: the half on that side for edges,
/// everything for the centre and the whole.
fn highlight(zones: Zones, zone: Zone, bounds: Rectangle) -> Rectangle {
    let b = bounds.shrink(tokens::drag::ZONE_INSET);
    let half_w = b.width / 2.0;
    let half_h = b.height / 2.0;
    match (zones, zone) {
        (Zones::Sides, Zone::Left) => Rectangle {
            width: tokens::drag::MARKER,
            x: bounds.x - tokens::drag::MARKER / 2.0,
            ..bounds
        },
        (Zones::Sides, _) => Rectangle {
            width: tokens::drag::MARKER,
            x: bounds.x + bounds.width - tokens::drag::MARKER / 2.0,
            ..bounds
        },
        (_, Zone::Left) => Rectangle { width: half_w, ..b },
        (_, Zone::Right) => Rectangle {
            x: b.x + half_w,
            width: half_w,
            ..b
        },
        (_, Zone::Top) => Rectangle {
            height: half_h,
            ..b
        },
        (_, Zone::Bottom) => Rectangle {
            y: b.y + half_h,
            height: half_h,
            ..b
        },
        (_, Zone::Center | Zone::Whole) => b,
    }
}

// ---------------------------------------------------------------- source

/// Make `content` draggable, carrying `payload`.
pub fn source<'a, P, M>(
    content: impl Into<Element<'a, M, Theme, Renderer>>,
    payload: P,
    on_drag: impl Fn(Event<P>) -> M + 'a,
) -> Source<'a, P, M> {
    Source {
        content: content.into(),
        payload,
        on_drag: Box::new(on_drag),
        on_menu: None,
        grab: false,
    }
}

/// See [`source`].
pub struct Source<'a, P, M> {
    content: Element<'a, M, Theme, Renderer>,
    payload: P,
    on_drag: Box<dyn Fn(Event<P>) -> M + 'a>,
    on_menu: Option<Box<dyn Fn(Point) -> M + 'a>>,
    grab: bool,
}

impl<'a, P, M> Source<'a, P, M> {
    /// Right-click opens a context menu at the pointer (window coordinates).
    pub fn on_menu(mut self, f: impl Fn(Point) -> M + 'a) -> Self {
        self.on_menu = Some(Box::new(f));
        self
    }

    /// Show the open-hand pointer over parts of the content that have no
    /// pointer of their own: for handles that do nothing but drag.
    pub fn grab_cursor(mut self, grab: bool) -> Self {
        self.grab = grab;
        self
    }
}

#[derive(Default)]
struct SourceState {
    /// Where the left button went down over the content.
    pressed_at: Option<Point>,
    dragging: bool,
}

impl<P: Clone, M> Widget<M, Theme, Renderer> for Source<'_, P, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<SourceState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(SourceState::default())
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

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &iced::Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<SourceState>();
        let over = cursor.position_over(layout.bounds());
        match event {
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                // Recorded, not captured: the content still sees the press.
                state.pressed_at = over;
            }
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                if let (Some(on_menu), Some(p)) = (&self.on_menu, over) {
                    shell.publish(on_menu(p));
                    shell.capture_event();
                    return;
                }
            }
            iced::Event::Mouse(mouse::Event::CursorMoved { position }) => {
                if let Some(start) = state.pressed_at
                    && !state.dragging
                    && start.distance(*position) > tokens::drag::THRESHOLD
                {
                    state.dragging = true;
                    shell.publish((self.on_drag)(Event::Picked(self.payload.clone())));
                }
                if state.dragging {
                    shell.publish((self.on_drag)(Event::Moved(*position)));
                    shell.capture_event();
                    return;
                }
            }
            iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                state.pressed_at = None;
                if std::mem::take(&mut state.dragging) {
                    shell.publish((self.on_drag)(Event::Released));
                    // Not captured: targets further on see the release.
                    // The content must not: it would read it as a click.
                    return;
                }
            }
            _ => {}
        }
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
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        if tree.state.downcast_ref::<SourceState>().dragging {
            return mouse::Interaction::Grabbing;
        }
        let inner = self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        );
        if self.grab && inner == mouse::Interaction::None && cursor.is_over(layout.bounds()) {
            mouse::Interaction::Grab
        } else {
            inner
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

impl<'a, P: Clone + 'a, M: 'a> From<Source<'a, P, M>> for Element<'a, M, Theme, Renderer> {
    fn from(s: Source<'a, P, M>) -> Self {
        Element::new(s)
    }
}

// ---------------------------------------------------------------- target

/// Make `content` accept drops. `payload` is the active drag if this target
/// accepts it, `None` otherwise (no drag, or one this target refuses).
pub fn target<'a, P, M>(
    content: impl Into<Element<'a, M, Theme, Renderer>>,
    payload: Option<P>,
    zones: Zones,
    on_drop: impl Fn(P, Zone) -> M + 'a,
) -> Target<'a, P, M> {
    Target {
        content: content.into(),
        payload,
        zones,
        on_drop: Box::new(on_drop),
        hint: None,
        preview: None,
        on_rest: None,
    }
}

/// Whether a drag that came over a target at `since` has rested there
/// long enough to spring it open at `now`.
pub fn sprung(since: Option<Instant>, now: Instant) -> bool {
    since.is_some_and(|t| now.saturating_duration_since(t) >= tokens::motion::SPRING)
}

/// Where a drag over a target stands: when it came over, and whether the
/// target has sprung open since.
#[derive(Default)]
struct Rest {
    since: Option<Instant>,
    sprung: bool,
}

/// See [`target`].
pub struct Target<'a, P, M> {
    content: Element<'a, M, Theme, Renderer>,
    payload: Option<P>,
    zones: Zones,
    on_drop: Box<dyn Fn(P, Zone) -> M + 'a>,
    hint: Option<Box<dyn Fn(Zone) -> String + 'a>>,
    preview: Option<Zone>,
    on_rest: Option<M>,
}

impl<'a, P, M> Target<'a, P, M> {
    /// A short label drawn in the lit zone ("Split right").
    pub fn hint(mut self, f: impl Fn(Zone) -> String + 'a) -> Self {
        self.hint = Some(Box::new(f));
        self
    }

    /// What to send when a drag rests on this target for
    /// [`SPRING`](tokens::motion::SPRING): bring a tab to the front, so its
    /// panes can take the drop.
    pub fn on_rest(mut self, m: M) -> Self {
        self.on_rest = Some(m);
        self
    }

    /// Light `zone` whatever the pointer does (design gallery, screenshots).
    pub fn preview(mut self, zone: Option<Zone>) -> Self {
        self.preview = zone;
        self
    }

    fn lit_zone(&self, bounds: Rectangle, cursor: mouse::Cursor) -> Option<Zone> {
        self.preview.or_else(|| {
            self.payload.as_ref()?;
            cursor
                .position_over(bounds)
                .map(|p| self.zones.at(bounds, p))
        })
    }
}

impl<P: Clone, M: Clone> Widget<M, Theme, Renderer> for Target<'_, P, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Rest>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Rest::default())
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

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &iced::Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        if let Some(m) = &self.on_rest {
            let over = self.payload.is_some() && cursor.is_over(layout.bounds());
            let rest = tree.state.downcast_mut::<Rest>();
            if !over {
                *rest = Rest::default();
            } else if rest.since.is_none() {
                let now = Instant::now();
                rest.since = Some(now);
                shell.request_redraw_at(now + tokens::motion::SPRING);
            } else if let iced::Event::Window(iced::window::Event::RedrawRequested(now)) = event
                && !rest.sprung
            {
                if sprung(rest.since, *now) {
                    rest.sprung = true;
                    shell.publish(m.clone());
                } else if let Some(since) = rest.since {
                    shell.request_redraw_at(since + tokens::motion::SPRING);
                }
            }
        }
        if let Some(payload) = &self.payload {
            // During a drag the target speaks first, so the content (a
            // terminal, a button) never reads the drop as its own click.
            match event {
                iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                    if let Some(p) = cursor.position_over(layout.bounds()) {
                        let zone = self.zones.at(layout.bounds(), p);
                        shell.publish((self.on_drop)(payload.clone(), zone));
                        shell.capture_event();
                    }
                    return;
                }
                iced::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                    shell.request_redraw();
                    return;
                }
                iced::Event::Mouse(_) => return,
                _ => {}
            }
        }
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
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        if self.payload.is_some() {
            return mouse::Interaction::None;
        }
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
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
        let bounds = layout.bounds();
        let Some(zone) = self.lit_zone(bounds, cursor) else {
            return;
        };
        let s = crate::style::drop::style(theme);
        let area = highlight(self.zones, zone, bounds);
        renderer.with_layer(*viewport, |r| {
            if self.zones == Zones::Sides {
                r.fill_quad(
                    Quad {
                        bounds: area,
                        border: border::rounded(tokens::radius::FULL),
                        ..Quad::default()
                    },
                    s.marker,
                );
                return;
            }
            r.fill_quad(
                Quad {
                    bounds: area,
                    border: border::rounded(tokens::radius::MD)
                        .color(s.zone_border)
                        .width(1),
                    ..Quad::default()
                },
                s.zone,
            );
            if let Some(hint) = &self.hint {
                draw_hint(r, &s, area, hint(zone));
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
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

/// A pill with `label`, centred in `area`.
fn draw_hint(r: &mut Renderer, s: &Style, area: Rectangle, label: String) {
    let size = Pixels(tokens::text::SMALL);
    let text = text::Text {
        content: label,
        bounds: Size::INFINITE,
        size,
        line_height: text::LineHeight::default(),
        font: fonts::UI_SEMIBOLD,
        align_x: text::Alignment::Center,
        align_y: alignment::Vertical::Center,
        shaping: text::Shaping::Basic,
        wrapping: text::Wrapping::None,
    };
    let measured = <Renderer as text::Renderer>::Paragraph::with_text(text.as_ref()).min_bounds();
    let [pad_y, pad_x] = tokens::inset::CHIP;
    let pill = Size::new(measured.width + 2.0 * pad_x, measured.height + 2.0 * pad_y);
    let center = area.center();
    let chip = Rectangle::new(
        Point::new(center.x - pill.width / 2.0, center.y - pill.height / 2.0),
        pill,
    );
    r.fill_quad(
        Quad {
            bounds: chip,
            border: border::rounded(tokens::radius::FULL),
            ..Quad::default()
        },
        s.label_background,
    );
    r.fill_text(
        text::Text {
            bounds: measured,
            ..text
        },
        center,
        s.label_text,
        chip,
    );
}

impl<'a, P: Clone + 'a, M: Clone + 'a> From<Target<'a, P, M>> for Element<'a, M, Theme, Renderer> {
    fn from(t: Target<'a, P, M>) -> Self {
        Element::new(t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_springs_a_target_open_after_resting_on_it() {
        let t = Instant::now();
        assert!(!sprung(None, t));
        assert!(!sprung(Some(t), t + tokens::motion::SPRING / 2));
        assert!(sprung(Some(t), t + tokens::motion::SPRING));
        // A clock that reads earlier than the start never springs.
        assert!(!sprung(Some(t + tokens::motion::SPRING), t));
    }

    const B: Rectangle = Rectangle {
        x: 100.0,
        y: 100.0,
        width: 400.0,
        height: 200.0,
    };

    fn at(zones: Zones, x: f32, y: f32) -> Zone {
        zones.at(B, Point::new(x, y))
    }

    #[test]
    fn edges_follow_the_diagonals() {
        let z = Zones::Edges { center: false };
        assert_eq!(at(z, 110.0, 200.0), Zone::Left);
        assert_eq!(at(z, 490.0, 200.0), Zone::Right);
        assert_eq!(at(z, 300.0, 105.0), Zone::Top);
        assert_eq!(at(z, 300.0, 295.0), Zone::Bottom);
        // Wide target: near the top-left corner but further along x than y
        // (as a share of each half), so the left edge wins.
        assert_eq!(at(z, 120.0, 130.0), Zone::Left);
        // Without a centre zone the middle still picks an edge.
        assert_ne!(at(z, 300.0, 200.0), Zone::Center);
    }

    #[test]
    fn centre_only_when_asked() {
        let z = Zones::Edges { center: true };
        assert_eq!(at(z, 300.0, 200.0), Zone::Center);
        assert_eq!(at(z, 340.0, 220.0), Zone::Center);
        assert_eq!(at(z, 110.0, 200.0), Zone::Left);
    }

    #[test]
    fn sides_and_whole() {
        assert_eq!(at(Zones::Sides, 299.0, 150.0), Zone::Left);
        assert_eq!(at(Zones::Sides, 301.0, 150.0), Zone::Right);
        assert_eq!(at(Zones::Whole, 101.0, 299.0), Zone::Whole);
    }

    #[test]
    fn edge_highlight_is_the_half_on_that_side() {
        let z = Zones::Edges { center: true };
        let inner = B.shrink(tokens::drag::ZONE_INSET);
        let right = highlight(z, Zone::Right, B);
        assert_eq!(right.x, inner.x + inner.width / 2.0);
        assert_eq!(right.width, inner.width / 2.0);
        assert_eq!(right.height, inner.height);
        let top = highlight(z, Zone::Top, B);
        assert_eq!(top.height, inner.height / 2.0);
        assert_eq!(highlight(z, Zone::Center, B), inner);
    }
}

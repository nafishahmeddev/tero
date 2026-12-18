//! Places a floating thing (a menu) at a point, kept inside its area.
//!
//! iced's `pin` lays its content out in the space left below and right of
//! the point, so a menu opened near the right or bottom edge is squeezed
//! before it can be moved back. `anchor` lays the content out at its own
//! size, then moves it inside the area, [`tokens::layout::MENU_MARGIN`]
//! from the edges and never up among the title band's controls (the
//! window's buttons, the tabs): a menu opened from the band starts at
//! their foot.
use crate::tokens;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{self, Tree, Widget};
use iced::advanced::{Clipboard, Shell, overlay, renderer};
use iced::{Element, Event, Length, Point, Rectangle, Size, Vector, mouse};

pub struct Anchor<'a, M, Theme, Renderer> {
    content: Element<'a, M, Theme, Renderer>,
    at: Point,
}

/// `content` at `at`, moved back inside the area when it would spill out.
pub fn anchor<'a, M, Theme, Renderer>(
    content: impl Into<Element<'a, M, Theme, Renderer>>,
    at: Point,
) -> Anchor<'a, M, Theme, Renderer> {
    Anchor {
        content: content.into(),
        at,
    }
}

/// The top of the space a menu may use.
const TOP: f32 = tokens::layout::MENU_TOP;

/// The most the content may take: the area less the margin on each side
/// and the title band, so a menu taller than that scrolls instead of
/// running off the window.
pub fn room(area: Size) -> Size {
    let m = tokens::layout::MENU_MARGIN;
    Size::new(
        (area.width - 2.0 * m).max(0.0),
        (area.height - TOP - m).max(0.0),
    )
}

/// Where a box of `size` opened at `at` goes in an `area`: at `at` when
/// it fits, else moved left and up to keep the margin, and never past the
/// left margin or up into the title band.
pub fn place(at: Point, size: Size, area: Size) -> Point {
    let m = tokens::layout::MENU_MARGIN;
    let x = at.x.min(area.width - m - size.width).max(m);
    let y = at.y.min(area.height - m - size.height).max(TOP);
    Point::new(x, y)
}

impl<M, Theme, Renderer> Widget<M, Theme, Renderer> for Anchor<'_, M, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> widget::tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> widget::tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<Tree> {
        self.content.as_widget().children()
    }

    fn diff(&self, tree: &mut Tree) {
        self.content.as_widget().diff(tree);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let area = limits.max();
        let node = self.content.as_widget_mut().layout(
            tree,
            renderer,
            &layout::Limits::new(Size::ZERO, room(area)),
        );
        let at = place(self.at, node.size(), area);
        layout::Node::with_children(area, vec![node.move_to(at)])
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn widget::Operation,
    ) {
        if let Some(child) = layout.children().next() {
            self.content
                .as_widget_mut()
                .operate(tree, child, renderer, operation);
        }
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
        if let Some(child) = layout.children().next() {
            self.content.as_widget_mut().update(
                tree, event, child, cursor, renderer, clipboard, shell, viewport,
            );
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
        layout
            .children()
            .next()
            .map_or_else(mouse::Interaction::default, |child| {
                self.content
                    .as_widget()
                    .mouse_interaction(tree, child, cursor, viewport, renderer)
            })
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
        if let Some(child) = layout.children().next() {
            self.content
                .as_widget()
                .draw(tree, renderer, theme, style, child, cursor, viewport);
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
        let child = layout.children().next()?;
        self.content
            .as_widget_mut()
            .overlay(tree, child, renderer, viewport, translation)
    }
}

impl<'a, M: 'a, Theme: 'a, Renderer> From<Anchor<'a, M, Theme, Renderer>>
    for Element<'a, M, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(a: Anchor<'a, M, Theme, Renderer>) -> Self {
        Element::new(a)
    }
}

#[cfg(test)]
mod tests {
    use super::{TOP, place, room};
    use crate::tokens::layout::MENU_MARGIN as M;
    use iced::{Point, Size};

    const AREA: Size = Size::new(1000.0, 700.0);
    const MENU: Size = Size::new(240.0, 200.0);

    #[test]
    fn a_menu_never_gets_more_than_the_window_less_its_margins() {
        assert_eq!(room(AREA), Size::new(1000.0 - 2.0 * M, 700.0 - TOP - M));
        // A tall menu fits in that room, and so starts under the band's controls.
        let tall = Size::new(240.0, room(AREA).height);
        assert_eq!(place(Point::new(500.0, 600.0), tall, AREA).y, TOP);
        assert_eq!(room(Size::new(4.0, 4.0)), Size::ZERO);
    }

    #[test]
    fn stays_put_when_it_fits() {
        let at = Point::new(100.0, 100.0);
        assert_eq!(place(at, MENU, AREA), at);
    }

    #[test]
    fn moves_back_from_the_right_and_bottom_at_full_size() {
        let p = place(Point::new(950.0, 650.0), MENU, AREA);
        assert_eq!(p.x + MENU.width, AREA.width - M);
        assert_eq!(p.y + MENU.height, AREA.height - M);
    }

    #[test]
    fn never_goes_past_the_left_or_up_into_the_title_band() {
        let tall = Size::new(240.0, 900.0);
        assert_eq!(place(Point::new(500.0, 300.0), tall, AREA).y, TOP);
        // Opened from the very corner: under the band's controls, off the
        // window's own buttons.
        assert_eq!(place(Point::ORIGIN, MENU, AREA), Point::new(M, TOP));
    }
}

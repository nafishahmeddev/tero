//! A mouse wheel that scrolls a sideways strip (the tab strip).
//!
//! iced's horizontal-only scroller ignores vertical wheel turns, so a
//! mouse with only a vertical wheel could not reach tabs past the edge.
//! `sideways` turns a mostly-vertical wheel or swipe into a sideways one
//! for what it wraps; horizontal swipes pass through as they are.
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{self, Tree, Widget};
use iced::advanced::{Clipboard, Shell, overlay, renderer};
use iced::mouse::ScrollDelta;
use iced::{Element, Event, Length, Rectangle, Size, Vector, mouse};

pub struct Sideways<'a, M, Theme, Renderer> {
    content: Element<'a, M, Theme, Renderer>,
}

pub fn sideways<'a, M, Theme, Renderer>(
    content: impl Into<Element<'a, M, Theme, Renderer>>,
) -> Sideways<'a, M, Theme, Renderer> {
    Sideways {
        content: content.into(),
    }
}

/// A wheel turn as a sideways one: a mostly-vertical delta moves along x.
pub fn turn(delta: ScrollDelta) -> ScrollDelta {
    match delta {
        ScrollDelta::Lines { x, y } if y.abs() > x.abs() => ScrollDelta::Lines { x: y, y: 0.0 },
        ScrollDelta::Pixels { x, y } if y.abs() > x.abs() => ScrollDelta::Pixels { x: y, y: 0.0 },
        d => d,
    }
}

impl<M, Theme, Renderer> Widget<M, Theme, Renderer> for Sideways<'_, M, Theme, Renderer>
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
        self.content.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content.as_widget_mut().layout(tree, renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn widget::Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(tree, layout, renderer, operation);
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
        let turned;
        let event = match event {
            Event::Mouse(mouse::Event::WheelScrolled { delta })
                if cursor.is_over(layout.bounds()) =>
            {
                turned = Event::Mouse(mouse::Event::WheelScrolled {
                    delta: turn(*delta),
                });
                &turned
            }
            e => e,
        };
        self.content.as_widget_mut().update(
            tree, event, layout, cursor, renderer, clipboard, shell, viewport,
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
        self.content
            .as_widget()
            .mouse_interaction(tree, layout, cursor, viewport, renderer)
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
        self.content
            .as_widget()
            .draw(tree, renderer, theme, style, layout, cursor, viewport);
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        self.content
            .as_widget_mut()
            .overlay(tree, layout, renderer, viewport, translation)
    }
}

impl<'a, M: 'a, Theme: 'a, Renderer> From<Sideways<'a, M, Theme, Renderer>>
    for Element<'a, M, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(s: Sideways<'a, M, Theme, Renderer>) -> Self {
        Element::new(s)
    }
}

#[cfg(test)]
mod tests {
    use super::turn;
    use iced::mouse::ScrollDelta;

    #[test]
    fn a_vertical_wheel_scrolls_sideways_and_a_sideways_swipe_stays() {
        assert_eq!(
            turn(ScrollDelta::Lines { x: 0.0, y: -2.0 }),
            ScrollDelta::Lines { x: -2.0, y: 0.0 }
        );
        assert_eq!(
            turn(ScrollDelta::Pixels { x: 1.0, y: 30.0 }),
            ScrollDelta::Pixels { x: 30.0, y: 0.0 }
        );
        assert_eq!(
            turn(ScrollDelta::Pixels { x: 40.0, y: 3.0 }),
            ScrollDelta::Pixels { x: 40.0, y: 3.0 }
        );
    }
}

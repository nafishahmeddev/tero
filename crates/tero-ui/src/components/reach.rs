//! Keyboard reach for controls that only answer the pointer (buttons,
//! switches, segments, dropdowns): Tab can land on the control, a ring
//! shows it has the keyboard, and Return or Space presses it as a click
//! in its middle would. A pointer press anywhere takes the ring away, so
//! pointer use never shows it.
use crate::{Theme, tokens};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::operation::Focusable;
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, mouse, overlay, renderer};
use iced::keyboard::{self, key::Named};
use iced::{Border, Element, Length, Rectangle, Renderer, Size, Vector};

/// `content`, reachable by Tab.
pub fn reachable<'a, M>(content: impl Into<Element<'a, M, Theme, Renderer>>) -> Reachable<'a, M> {
    Reachable {
        content: content.into(),
        radius: tokens::radius::MD,
        shown: false,
    }
}

pub struct Reachable<'a, M> {
    content: Element<'a, M, Theme, Renderer>,
    radius: f32,
    /// Has the keyboard when first drawn (the gallery's still pictures).
    shown: bool,
}

impl<M> Reachable<'_, M> {
    /// The ring's corners: the control's own radius.
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    /// Start with the keyboard, to show the ring in a still picture.
    pub fn shown_focused(mut self) -> Self {
        self.shown = true;
        self
    }
}

#[derive(Debug, Default)]
struct State {
    focused: bool,
}

impl Focusable for State {
    fn is_focused(&self) -> bool {
        self.focused
    }

    fn focus(&mut self) {
        self.focused = true;
    }

    fn unfocus(&mut self) {
        self.focused = false;
    }
}

/// Whether `event` presses a control that has the keyboard.
fn presses(event: &iced::Event) -> bool {
    match event {
        iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
            modifiers.is_empty()
                && matches!(
                    key,
                    keyboard::Key::Named(Named::Enter) | keyboard::Key::Named(Named::Space)
                )
        }
        _ => false,
    }
}

impl<M> Widget<M, Theme, Renderer> for Reachable<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State {
            focused: self.shown,
        })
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
        operation.focusable(None, layout.bounds(), tree.state.downcast_mut::<State>());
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
        let state = tree.state.downcast_mut::<State>();
        if let iced::Event::Mouse(mouse::Event::ButtonPressed(_)) = event {
            state.focused = false;
        }
        if state.focused && presses(event) {
            // Pressed as the pointer would press it: in its middle.
            let middle = mouse::Cursor::Available(layout.bounds().center());
            // Each half of the click is an event of its own: the press
            // being taken must not hide the release.
            for click in [
                mouse::Event::ButtonPressed(mouse::Button::Left),
                mouse::Event::ButtonReleased(mouse::Button::Left),
            ] {
                let mut sent = Vec::new();
                let mut own = Shell::new(&mut sent);
                self.content.as_widget_mut().update(
                    &mut tree.children[0],
                    &iced::Event::Mouse(click),
                    layout,
                    middle,
                    renderer,
                    clipboard,
                    &mut own,
                    viewport,
                );
                let invalid = own.is_layout_invalid();
                drop(own);
                if invalid {
                    shell.invalidate_layout();
                }
                for m in sent {
                    shell.publish(m);
                }
            }
            shell.capture_event();
            shell.request_redraw();
            return;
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
        if tree.state.downcast_ref::<State>().focused {
            use iced::advanced::Renderer as _;
            // Outside the control, a gap away.
            let around = tokens::focus::OFFSET + tokens::focus::RING;
            renderer.fill_quad(
                renderer::Quad {
                    bounds: layout.bounds().expand(around),
                    border: Border {
                        color: theme.colors.accent.solid,
                        width: tokens::focus::RING,
                        radius: (self.radius + around).into(),
                    },
                    ..renderer::Quad::default()
                },
                iced::Background::Color(iced::Color::TRANSPARENT),
            );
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

impl<'a, M: 'a> From<Reachable<'a, M>> for Element<'a, M, Theme, Renderer> {
    fn from(r: Reachable<'a, M>) -> Self {
        Element::new(r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::headless::Canvas;
    use iced::advanced::widget::operation::focusable;
    use iced::widget::{button, column, text};

    #[derive(Debug, Clone, PartialEq)]
    enum Hit {
        A,
        B,
    }

    const WINDOW: Size = Size::new(400.0, 200.0);

    fn view<'a>() -> Element<'a, Hit, Theme, Renderer> {
        column![
            reachable(button(text("A")).on_press(Hit::A)),
            reachable(button(text("B")).on_press(Hit::B)),
        ]
        .into()
    }

    fn key(named: Named) -> iced::Event {
        iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(named),
            modified_key: keyboard::Key::Named(named),
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::empty(),
            text: None,
            repeat: false,
        })
    }

    #[test]
    fn tab_lands_on_each_control_and_return_or_space_presses_it() {
        let Some(mut canvas) = Canvas::new() else {
            return;
        };
        let mut scene = canvas.scene(WINDOW);
        let nowhere = iced::Point::new(WINDOW.width, WINDOW.height);
        // Nothing has the keyboard: keys press nothing.
        assert!(scene.event(view(), key(Named::Enter), nowhere).is_empty());
        scene.operate(view(), crate::focus::next::<()>());
        assert_eq!(
            scene.event(view(), key(Named::Enter), nowhere),
            vec![Hit::A]
        );
        scene.operate(view(), crate::focus::next::<()>());
        assert_eq!(
            scene.event(view(), key(Named::Space), nowhere),
            vec![Hit::B]
        );
        // Still there after the press: another press presses again.
        assert_eq!(
            scene.event(view(), key(Named::Space), nowhere),
            vec![Hit::B]
        );
        // Round to the first.
        scene.operate(view(), crate::focus::next::<()>());
        let count = scene.operate(view(), focusable::count()).expect("a count");
        assert_eq!((count.focused, count.total), (Some(0), 2));
    }

    #[test]
    fn a_pointer_press_takes_the_ring_away() {
        let Some(mut canvas) = Canvas::new() else {
            return;
        };
        let mut scene = canvas.scene(WINDOW);
        scene.operate(view(), crate::focus::next::<()>());
        let nowhere = iced::Point::new(WINDOW.width, WINDOW.height);
        let press = iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        scene.event(view(), press, nowhere);
        let count = scene.operate(view(), focusable::count()).expect("a count");
        assert_eq!(count.focused, None);
        assert!(scene.event(view(), key(Named::Enter), nowhere).is_empty());
    }
}

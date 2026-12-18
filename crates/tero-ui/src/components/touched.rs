//! Fields and the app's keyboard.
//!
//! - [`touched`]: tells the app a part was pressed before the part itself
//!   handles the press: for a field, whose own focus the app cannot see,
//!   so the app knows the keyboard went there. The press still reaches
//!   the part.
//! - [`shortcuts_pass`]: a ⌘ chord the field has no use for is not typed
//!   into it as a letter; it goes on to the window's shortcuts.
use crate::Theme;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, Widget};
use iced::advanced::{Clipboard, Shell, mouse, overlay, renderer};
use iced::keyboard;
use iced::{Element, Length, Rectangle, Renderer, Size, Vector};

/// `content`, sending `on_press` when the pointer presses inside it.
pub fn touched<'a, M: Clone + 'a>(
    content: impl Into<Element<'a, M, Theme, Renderer>>,
    on_press: M,
) -> Element<'a, M, Theme, Renderer> {
    Element::new(Touched {
        content: content.into(),
        on_press: Some(on_press),
    })
}

/// A field that leaves ⌘ chords it has no use for to the window: only
/// the editing ones (select all, copy, cut, paste, undo) stay its own.
pub fn shortcuts_pass<'a, M: Clone + 'a>(
    field: impl Into<Element<'a, M, Theme, Renderer>>,
) -> Element<'a, M, Theme, Renderer> {
    Element::new(Touched {
        content: field.into(),
        on_press: None,
    })
}

/// The ⌘ letters a field edits with.
const EDITING: [&str; 5] = ["a", "c", "v", "x", "z"];

/// A ⌘ letter that is not editing: the window's, never typed.
fn is_window_chord(event: &iced::Event) -> bool {
    match event {
        iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
            modifiers.logo()
                && matches!(key.as_ref(), keyboard::Key::Character(c)
                    if !EDITING.iter().any(|e| c.eq_ignore_ascii_case(e)))
        }
        _ => false,
    }
}

struct Touched<'a, M> {
    content: Element<'a, M, Theme, Renderer>,
    on_press: Option<M>,
}

impl<M: Clone> Widget<M, Theme, Renderer> for Touched<'_, M> {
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
        if let iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event
            && cursor.is_over(layout.bounds())
            && !shell.is_event_captured()
            && let Some(m) = &self.on_press
        {
            shell.publish(m.clone());
        }
        if self.on_press.is_none() && is_window_chord(event) {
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
    use super::*;
    use iced::keyboard::{Key, Location, Modifiers};

    fn press(c: &str, modifiers: Modifiers) -> iced::Event {
        iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Character(c.into()),
            modified_key: Key::Character(c.into()),
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: Location::Standard,
            modifiers,
            text: Some(c.into()),
            repeat: false,
        })
    }

    #[test]
    fn a_field_keeps_editing_chords_and_passes_the_rest() {
        assert!(is_window_chord(&press("l", Modifiers::LOGO)));
        assert!(is_window_chord(&press(
            "t",
            Modifiers::LOGO | Modifiers::SHIFT
        )));
        for e in EDITING {
            assert!(!is_window_chord(&press(e, Modifiers::LOGO)), "{e}");
        }
        assert!(!is_window_chord(&press("l", Modifiers::empty())));
        assert!(!is_window_chord(&press("l", Modifiers::SHIFT)));
    }
}

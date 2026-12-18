//! Everything drawn over the window's body: modals (Settings, a question,
//! a short form), menus, the drag ghost, toasts.
//!
//! The body is always the first layer, at the same place in the widget
//! tree whatever is shown over it, so its state (a drag under way, scroll
//! offsets, focus) lives on while a menu, a ghost or a toast comes and
//! goes. Wrapping the body in a new stack each time something opened would
//! move it in the tree and reset all of that.
//!
//! A modal puts a scrim over everything under it and makes it inert: no
//! clicks, keys or focus moves reach it, so Tab stays inside the modal on
//! top, and whatever had the keyboard has it again once the modal closes.
//! A click on the scrim dismisses the modal.
use super::anchor;
use super::dialog::{Inert, Layer};
use crate::{Element, tokens};
use iced::widget::{Stack, mouse_area, pin};
use iced::{Length, Point};

enum Kind {
    Modal,
    Other,
}

pub struct Layers<'a, M> {
    base: Element<'a, M>,
    over: Vec<(Kind, Element<'a, M>)>,
}

/// A window body with nothing over it yet.
pub fn layers<'a, M: Clone + 'a>(base: impl Into<Element<'a, M>>) -> Layers<'a, M> {
    Layers {
        base: base.into(),
        over: Vec::new(),
    }
}

impl<'a, M: Clone + 'a> Layers<'a, M> {
    /// `modal` (a [`super::Modal`], or the large dialog) centred on a
    /// scrim; a click on the scrim sends `on_dismiss`.
    pub fn modal(mut self, modal: impl Into<Element<'a, M>>, on_dismiss: M) -> Self {
        self.over.push((
            Kind::Modal,
            Element::new(Layer {
                child: modal.into(),
                on_dismiss,
            }),
        ));
        self
    }

    /// `menu` with its top-left corner at `at` (window coordinates), kept
    /// inside the window. A click anywhere else sends `on_dismiss`.
    pub fn menu(mut self, menu: impl Into<Element<'a, M>>, at: Point, on_dismiss: M) -> Self {
        self.over.push((
            Kind::Other,
            mouse_area(anchor(menu, at))
                .on_press(on_dismiss.clone())
                .on_right_press(on_dismiss)
                .into(),
        ));
        self
    }

    /// `ghost` beside the pointer at `at`.
    pub fn ghost(mut self, ghost: impl Into<Element<'a, M>>, at: Point) -> Self {
        let offset = tokens::drag::GHOST_OFFSET;
        self.over.push((
            Kind::Other,
            pin(ghost)
                .position(Point::new(at.x + offset, at.y + offset))
                .into(),
        ));
        self
    }

    /// Any other layer (toasts), filling the window.
    pub fn push(mut self, layer: impl Into<Element<'a, M>>) -> Self {
        self.over.push((Kind::Other, layer.into()));
        self
    }
}

impl<'a, M: Clone + 'a> From<Layers<'a, M>> for Element<'a, M> {
    fn from(l: Layers<'a, M>) -> Self {
        // Everything under the top modal is inert. Every modal is wrapped
        // whether or not one is over it, so opening a second keeps the
        // first's state.
        let top = l.over.iter().rposition(|(k, _)| matches!(k, Kind::Modal));
        let mut children = vec![Element::new(Inert {
            child: l.base,
            active: top.is_some(),
        })];
        for (i, (kind, layer)) in l.over.into_iter().enumerate() {
            children.push(match kind {
                Kind::Modal => Element::new(Inert {
                    child: layer,
                    active: top.is_some_and(|t| i < t),
                }),
                Kind::Other => layer,
            });
        }
        Stack::with_children(children)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::advanced::widget::Tree;
    use iced::widget::{space, text};

    /// The body's place in the tree is the same with and without layers.
    #[test]
    fn the_body_keeps_its_place_whatever_is_over_it() {
        let plain: Element<'_, ()> = layers(text("body")).into();
        let mut tree = Tree::new(plain.as_widget());
        let tag = tree.children[0].tag;
        let busy: Element<'_, ()> = layers(text("body"))
            .modal(text("ask"), ())
            .menu(text("menu"), Point::ORIGIN, ())
            .ghost(text("ghost"), Point::ORIGIN)
            .push(space())
            .into();
        tree.diff(busy.as_widget());
        assert_eq!(tree.children.len(), 5);
        assert_eq!(tree.children[0].tag, tag);
    }
}

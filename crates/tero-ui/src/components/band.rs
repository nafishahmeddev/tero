//! A toolbar band that keeps its shape at any width.
//!
//! A band is given the same toolbar laid out more than one way, widest
//! first: each [`Fold`] is a `lead` group (left) and a `trail` group
//! (right). The band shows the first fold whose groups fit side by side
//! with [`BAND_GAP`] between them, and the last when none does. The lead
//! sits at the left edge, the trail at the right; the two never overlap
//! and the trail is never pushed out.
//!
//! [`BAND_GAP`]: tokens::layout::BAND_GAP
use crate::{Element, tokens};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{self, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, overlay, renderer};
use iced::{Event, Length, Point, Rectangle, Size, Vector, mouse};

/// One way to lay the toolbar out: what goes left, what goes right.
pub struct Fold<'a, M> {
    pub lead: Element<'a, M>,
    pub trail: Element<'a, M>,
}

impl<'a, M> Fold<'a, M> {
    pub fn new(lead: impl Into<Element<'a, M>>, trail: impl Into<Element<'a, M>>) -> Self {
        Self {
            lead: lead.into(),
            trail: trail.into(),
        }
    }
}

pub struct Band<'a, M> {
    /// Lead and trail of every fold, in turn.
    children: Vec<Element<'a, M>>,
}

/// A band of `folds`, widest first.
pub fn band<'a, M>(folds: Vec<Fold<'a, M>>) -> Band<'a, M> {
    Band {
        children: folds.into_iter().flat_map(|f| [f.lead, f.trail]).collect(),
    }
}

/// The first fold whose lead and trail fit in `room` with `gap` between
/// them; the last when none does.
pub fn choose(widths: &[(f32, f32)], room: f32, gap: f32) -> usize {
    widths
        .iter()
        .position(|(lead, trail)| lead + gap + trail <= room)
        .unwrap_or(widths.len().saturating_sub(1))
}

#[derive(Default)]
struct State {
    shown: usize,
}

impl<M> Band<'_, M> {
    fn shown(tree: &Tree) -> usize {
        tree.state.downcast_ref::<State>().shown
    }
}

impl<M> Widget<M, crate::Theme, iced::Renderer> for Band<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        self.children.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.children);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let max = limits.max();
        // Every group at its own width.
        let free = layout::Limits::new(Size::ZERO, Size::new(f32::INFINITY, max.height));
        let mut nodes: Vec<layout::Node> = self
            .children
            .iter_mut()
            .zip(&mut tree.children)
            .map(|(c, t)| c.as_widget_mut().layout(t, renderer, &free))
            .collect();
        let widths: Vec<(f32, f32)> = nodes
            .chunks(2)
            .map(|p| (p[0].size().width, p.get(1).map_or(0.0, |n| n.size().width)))
            .collect();
        let width = limits
            .resolve(Length::Fill, Length::Shrink, Size::ZERO)
            .width;
        let shown = choose(&widths, width, tokens::layout::BAND_GAP);
        tree.state.downcast_mut::<State>().shown = shown;
        let height = nodes
            .iter()
            .skip(2 * shown)
            .take(2)
            .map(|n| n.size().height)
            .fold(0.0, f32::max);
        for (i, node) in nodes.iter_mut().enumerate() {
            if i / 2 != shown {
                *node = layout::Node::new(Size::ZERO);
                continue;
            }
            let size = node.size();
            let x = if i % 2 == 0 { 0.0 } else { width - size.width };
            node.move_to_mut(Point::new(x, (height - size.height) / 2.0));
        }
        layout::Node::with_children(Size::new(width, height), nodes)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn widget::Operation,
    ) {
        let shown = Self::shown(tree);
        for (i, ((c, t), l)) in self
            .children
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
            .enumerate()
        {
            if i / 2 == shown {
                c.as_widget_mut().operate(t, l, renderer, operation);
            }
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        let shown = Self::shown(tree);
        for (i, ((c, t), l)) in self
            .children
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
            .enumerate()
        {
            if i / 2 == shown {
                c.as_widget_mut()
                    .update(t, event, l, cursor, renderer, clipboard, shell, viewport);
            }
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let shown = Self::shown(tree);
        self.children
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .enumerate()
            .filter(|(i, _)| i / 2 == shown)
            .map(|(_, ((c, t), l))| {
                c.as_widget()
                    .mouse_interaction(t, l, cursor, viewport, renderer)
            })
            .max()
            .unwrap_or_default()
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &crate::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let shown = Self::shown(tree);
        for (i, ((c, t), l)) in self
            .children
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .enumerate()
        {
            if i / 2 == shown {
                c.as_widget()
                    .draw(t, renderer, theme, style, l, cursor, viewport);
            }
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, crate::Theme, iced::Renderer>> {
        let shown = Self::shown(tree);
        let shown_children = self
            .children
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
            .enumerate()
            .filter(|(i, _)| i / 2 == shown)
            .filter_map(|(_, ((c, t), l))| {
                c.as_widget_mut()
                    .overlay(t, l, renderer, viewport, translation)
            })
            .collect::<Vec<_>>();
        (!shown_children.is_empty())
            .then(|| overlay::Group::with_children(shown_children).overlay())
    }
}

impl<'a, M: 'a> From<Band<'a, M>> for Element<'a, M> {
    fn from(b: Band<'a, M>) -> Self {
        Element::new(b)
    }
}

#[cfg(test)]
mod tests {
    use super::choose;

    #[test]
    fn the_widest_fold_that_fits_is_shown() {
        let folds = [(400.0, 200.0), (300.0, 200.0), (300.0, 40.0)];
        assert_eq!(choose(&folds, 1000.0, 16.0), 0);
        // 400 + 16 + 200 = 616: one short.
        assert_eq!(choose(&folds, 615.0, 16.0), 1);
        assert_eq!(choose(&folds, 400.0, 16.0), 2);
    }

    #[test]
    fn when_nothing_fits_the_narrowest_fold_is_shown() {
        let folds = [(400.0, 200.0), (300.0, 40.0)];
        assert_eq!(choose(&folds, 100.0, 16.0), 1);
        assert_eq!(choose(&[], 100.0, 16.0), 0);
    }
}

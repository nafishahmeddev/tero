use crate::{Element, Theme, tokens};
use iced::Length;
use iced::widget::{PickList, pick_list};
use std::borrow::Borrow;

/// A dropdown with the same height, padding and type as [`TextField`](super::TextField),
/// reachable by Tab (Return or Space opens it).
pub fn select<'a, T, L, V, M>(
    options: L,
    selected: Option<V>,
    on_select: impl Fn(T) -> M + 'a,
) -> Select<'a, T, L, V, M>
where
    T: ToString + PartialEq + Clone + 'a,
    L: Borrow<[T]> + 'a,
    V: Borrow<T> + 'a,
    M: Clone,
{
    Select {
        list: pick_list(options, selected, on_select)
            .text_size(tokens::text::BODY)
            .padding(tokens::inset::FIELD)
            .width(Length::Fill),
    }
}

pub struct Select<'a, T, L, V, M>
where
    T: ToString + PartialEq + Clone,
    L: Borrow<[T]> + 'a,
    V: Borrow<T> + 'a,
{
    list: PickList<'a, T, L, V, M, Theme, iced::Renderer>,
}

impl<'a, T, L, V, M> Select<'a, T, L, V, M>
where
    T: ToString + PartialEq + Clone,
    L: Borrow<[T]> + 'a,
    V: Borrow<T> + 'a,
    M: Clone,
{
    /// What it says while nothing is chosen.
    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.list = self.list.placeholder(text);
        self
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.list = self.list.width(width);
        self
    }
}

impl<'a, T, L, V, M> From<Select<'a, T, L, V, M>> for Element<'a, M>
where
    T: ToString + PartialEq + Clone + 'a,
    L: Borrow<[T]> + 'a,
    V: Borrow<T> + 'a,
    M: Clone + 'a,
{
    fn from(s: Select<'a, T, L, V, M>) -> Self {
        super::reachable(s.list).into()
    }
}

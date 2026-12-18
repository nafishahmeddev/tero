//! The bar at the top of the hosts screen: type to find a host, or type
//! `user@host` and connect to it without saving anything first.
use super::{Button, Size};
use crate::style::{button::Class as Btn, text_input::Class};
use crate::{Element, tokens};
use iced::widget::{container, stack, text_input};
use iced::{Length, Padding, alignment};

/// `connect` is the button at the right end: always there, so it is clear
/// what typing `user@host` does, and enabled only once the text can be
/// connected to. `id` lets a shortcut focus the bar.
pub fn quick_connect<'a, M: Clone + 'a>(
    id: &'static str,
    placeholder: &'a str,
    value: &'a str,
    on_input: impl Fn(String) -> M + 'a,
    on_submit: Option<M>,
    connect: (&'a str, Option<M>),
) -> Element<'a, M> {
    let input = text_input(placeholder, value)
        .id(id)
        .on_input(on_input)
        .on_submit_maybe(on_submit)
        .size(tokens::text::BODY)
        .padding(Padding::from(tokens::inset::QUICK_CONNECT))
        .class(Class::Prominent);
    let input = super::shortcuts_pass(input);
    let (label, message) = connect;
    container(stack![
        input,
        container(
            Button::secondary(label)
                .size(Size::Xs)
                .class(Btn::Chip)
                .on_press_maybe(message)
        )
        .padding(Padding::ZERO.right(tokens::space::XS))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(alignment::Horizontal::Right)
        .align_y(alignment::Vertical::Center),
    ])
    .height(tokens::layout::SEARCH_HEIGHT)
    .align_y(alignment::Vertical::Center)
    .into()
}

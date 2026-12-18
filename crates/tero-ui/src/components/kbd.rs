use crate::style::container::Class;
use crate::{Element, fonts, tokens};
use iced::widget::{container, row, text};

/// Keyboard shortcut chips: `kbd(&["⌘", "K"])`.
pub fn kbd<'a, M: 'a>(keys: &[&'a str]) -> Element<'a, M> {
    row(keys.iter().map(|k| {
        container(text(*k).size(tokens::text::CAPTION).font(fonts::UI_MEDIUM))
            .padding(tokens::inset::KBD)
            .class(Class::Kbd)
            .into()
    }))
    .spacing(tokens::space::XXS)
    .into()
}

/// Larger keycaps, for a page that lists shortcuts (Settings): each cap
/// at least square, the key centred.
pub fn keycaps<'a, M: 'a>(keys: &[&'a str]) -> Element<'a, M> {
    row(keys.iter().map(|k| {
        container(text(*k).size(tokens::text::SMALL).font(fonts::UI_MEDIUM))
            .padding(tokens::inset::KEYCAP)
            .center_x(iced::Length::Shrink)
            .center_y(tokens::size::KEYCAP)
            .width(iced::Length::Shrink)
            .class(Class::Kbd)
            .into()
    }))
    .spacing(tokens::space::XS)
    .into()
}

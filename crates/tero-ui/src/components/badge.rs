use super::dot::status_dot;
use crate::style::container::Class;
use crate::style::{button::Class as Btn, text::Class as TextClass};
use crate::{Element, Icon, Tone, fonts, tokens};
use iced::alignment;
use iced::widget::{button, container, row, text};

/// Square-ish label, e.g. an environment tag.
pub fn badge<'a, M: 'a>(label: impl text::IntoFragment<'a>, tone: Tone) -> Element<'a, M> {
    container(
        text(label)
            .size(tokens::text::CAPTION)
            .font(fonts::UI_SEMIBOLD),
    )
    .padding(tokens::inset::BADGE)
    .class(Class::Badge(tone))
    .into()
}

/// Rounded pill, e.g. a host tag.
pub fn pill<'a, M: 'a>(label: impl text::IntoFragment<'a>, tone: Tone) -> Element<'a, M> {
    container(
        text(label)
            .size(tokens::text::CAPTION)
            .font(fonts::UI_MEDIUM),
    )
    .padding(tokens::inset::PILL)
    .class(Class::Pill(tone))
    .into()
}

/// A pill with its own ×: a tag being edited, or a filter in force.
pub fn chip<'a, M: Clone + 'a>(
    label: impl text::IntoFragment<'a>,
    tone: Tone,
    on_remove: M,
) -> Element<'a, M> {
    container(
        row![
            text(label).size(tokens::text::SMALL).font(fonts::UI_MEDIUM),
            button(Icon::Close.view(tokens::icon::XS, TextClass::Inherit))
                .padding(0)
                .class(Btn::Ghost)
                .on_press(on_remove),
        ]
        .spacing(tokens::space::XS)
        .align_y(alignment::Vertical::Center),
    )
    .padding(tokens::inset::CHIP)
    .class(Class::Pill(tone))
    .into()
}

/// Dot + label.
pub fn status<'a, M: 'a>(label: impl text::IntoFragment<'a>, tone: Tone) -> Element<'a, M> {
    row![
        status_dot(tone),
        text(label)
            .size(tokens::text::SMALL)
            .font(fonts::UI_MEDIUM)
            .class(crate::style::text::Class::Tone(tone))
    ]
    .spacing(tokens::space::INLINE)
    .align_y(alignment::Vertical::Center)
    .into()
}

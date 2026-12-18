use super::{Presence, presence};
use crate::style::container::Class;
use crate::{Element, fonts, tokens};
use iced::widget::{container, row, text};
use iced::{Point, alignment};

/// The chip that follows the pointer while something is dragged: the
/// dragged item's status and name.
pub fn drag_ghost<'a, M: 'a>(
    status: Presence,
    label: impl text::IntoFragment<'a>,
) -> Element<'a, M> {
    container(
        row![
            presence(status),
            text(label)
                .size(tokens::text::SMALL)
                .font(fonts::UI_SEMIBOLD)
                .wrapping(text::Wrapping::None),
        ]
        .spacing(tokens::space::SM)
        .align_y(alignment::Vertical::Center),
    )
    .padding(tokens::inset::CHIP)
    .class(Class::Raised)
    .into()
}

/// Draw `ghost` over `base` next to the pointer at `at` (window coordinates).
pub fn with_ghost<'a, M: Clone + 'a>(
    base: impl Into<Element<'a, M>>,
    ghost: impl Into<Element<'a, M>>,
    at: Point,
) -> Element<'a, M> {
    super::layers(base).ghost(ghost, at).into()
}

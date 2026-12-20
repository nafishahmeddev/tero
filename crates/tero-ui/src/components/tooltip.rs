use crate::style::container::Class;
use crate::{Element, fonts, tokens};
use iced::widget::{container, text, tooltip};

/// Wrap `content` with a small tooltip.
pub fn tip<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    label: impl iced::widget::text::IntoFragment<'a>,
    position: tooltip::Position,
) -> Element<'a, M> {
    tooltip(
        content,
        container(text(label).size(tokens::text::SMALL).font(fonts::UI_MEDIUM))
            .padding(tokens::inset::CHIP)
            .class(Class::Tooltip),
        position,
    )
    .gap(tokens::space::INLINE)
    .into()
}

//! The band above a screen's content: a search field on top, the screen's
//! toolbar under it. It sits a step lighter than the canvas below.
use crate::style::container::Class as Box_;
use crate::{Element, tokens};
use iced::Length;
use iced::widget::{column, container};

pub fn header_band<'a, M: 'a>(
    search: impl Into<Element<'a, M>>,
    toolbar: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    container(
        column![
            search.into(),
            container(toolbar.into())
                .padding(tokens::inset::BAND_TOOLBAR)
                .height(tokens::control::SM)
        ]
        .spacing(tokens::space::BAND_GAP),
    )
    .padding(tokens::inset::BAND)
    .width(Length::Fill)
    .class(Box_::Band)
    .into()
}

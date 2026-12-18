//! The one layout every form uses, so all of them space alike: a stack of
//! fields ([`form`]), dense label-and-control rows ([`field_rows`] of
//! [`field_row`]), a card to hold a form ([`form_card`]) and the buttons
//! under it ([`button_row`]). Gaps come from [`tokens::form`].
use crate::style::{container::Class, text::Class as TextClass};
use crate::{Element, tokens};
use iced::widget::{column, container, row, space, text};
use iced::{Length, alignment};

/// Fields one above the other, [`tokens::form::FIELD_GAP`] apart.
pub fn form<'a, M: 'a>(fields: impl IntoIterator<Item = Element<'a, M>>) -> Element<'a, M> {
    column(fields)
        .spacing(tokens::form::FIELD_GAP)
        .width(Length::Fill)
        .into()
}

/// Dense label-and-control rows ([`field_row`]),
/// [`tokens::form::ROW_GAP`] apart.
pub fn field_rows<'a, M: 'a>(rows: impl IntoIterator<Item = Element<'a, M>>) -> Element<'a, M> {
    column(rows)
        .spacing(tokens::form::ROW_GAP)
        .width(Length::Fill)
        .into()
}

/// A label and its control on one line, for dense settings: the label in
/// a column of its own width, the control at the right.
pub fn field_row<'a, M: 'a>(label: &'a str, control: impl Into<Element<'a, M>>) -> Element<'a, M> {
    row![
        text(label)
            .size(tokens::text::SMALL)
            .class(TextClass::Secondary)
            .width(tokens::layout::FIELD_LABEL_WIDTH),
        container(control)
            .width(Length::Fill)
            .align_x(alignment::Horizontal::Right),
    ]
    .spacing(tokens::form::ROW_GAP)
    .align_y(alignment::Vertical::Center)
    .into()
}

/// Buttons at the right, [`tokens::form::BUTTON_GAP`] apart, the main
/// one last.
pub fn button_row<'a, M: 'a>(buttons: impl IntoIterator<Item = Element<'a, M>>) -> Element<'a, M> {
    row![space::horizontal()]
        .extend(buttons)
        .spacing(tokens::form::BUTTON_GAP)
        .align_y(alignment::Vertical::Center)
        .into()
}

/// A well for text to check by eye (a key's fingerprint) or copy (an
/// error's own words): sunken, so it reads as content, not as a control.
pub fn code_block<'a, M: 'a>(body: impl Into<Element<'a, M>>) -> Element<'a, M> {
    container(body.into())
        .padding(tokens::space::MD)
        .width(Length::Fill)
        .class(Class::Sunken)
        .into()
}

/// A card holding a form (a question while connecting).
pub fn form_card<'a, M: 'a>(body: impl Into<Element<'a, M>>) -> Element<'a, M> {
    container(body.into())
        .padding(tokens::form::CARD_PAD)
        .width(Length::Fill)
        .class(Class::Card)
        .into()
}

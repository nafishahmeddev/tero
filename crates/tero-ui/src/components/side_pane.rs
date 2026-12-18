//! The pane at the right of a screen where things are made and edited
//! (a host, a key, a snippet), in place of a dialog: a title with its
//! actions and a close button, a scrolling body of [`form_section`]s and a
//! footer pinned to the bottom with the main action.
use super::{Button, Size, typography};
use crate::style::{button::Class as Btn, container::Class};
use crate::{Element, Icon, tokens};
use iced::widget::{column, container, row, rule, space, text_input};
use iced::{Length, alignment};

/// A side pane. `footer` is pinned under the scrolling body.
pub struct SidePane<'a, M> {
    pub title: &'a str,
    pub actions: Vec<Element<'a, M>>,
    pub on_close: M,
    pub body: Element<'a, M>,
    pub footer: Option<Element<'a, M>>,
}

impl<'a, M: Clone + 'a> From<SidePane<'a, M>> for Element<'a, M> {
    fn from(p: SidePane<'a, M>) -> Self {
        let mut head = row![typography::heading(p.title), space::horizontal()]
            .spacing(tokens::space::XS)
            .align_y(alignment::Vertical::Center);
        for a in p.actions {
            head = head.push(a);
        }
        // →| closes the pane: the arrow shows it going back into the
        // right edge.
        head = head.push(super::tip(
            Button::icon_only(Icon::ClosePane)
                .size(Size::Sm)
                .class(Btn::Ghost)
                .on_press(p.on_close),
            "Close  Esc",
            iced::widget::tooltip::Position::Bottom,
        ));
        let mut col = column![
            // The pane's head sits on a band of its own.
            container(head)
                .padding(tokens::inset::PANE_HEAD)
                .width(Length::Fill)
                .class(Class::Band),
            rule::horizontal(1),
            super::scroll_padded(p.body, tokens::inset::PANE_BODY),
        ];
        if let Some(f) = p.footer {
            col = col
                .push(rule::horizontal(1))
                .push(container(f).padding(tokens::inset::PANE_FOOT));
        }
        container(col)
            .width(tokens::layout::SIDE_PANE_WIDTH)
            .height(Length::Fill)
            .class(Class::SidePane)
            .into()
    }
}

/// A filled block of related fields, with an optional title line.
pub fn form_section<'a, M: 'a>(
    title: Option<&'a str>,
    body: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    let mut col = column![].spacing(tokens::form::FIELD_GAP);
    if let Some(t) = title {
        col = col.push(typography::label(t).size(tokens::text::BODY));
    }
    container(col.push(body.into()))
        .padding(tokens::form::CARD_PAD)
        .width(Length::Fill)
        .class(Class::FormSection)
        .into()
}

/// A short value set inside a sentence: "SSH on [22] port".
pub fn inline_field<'a, M: Clone + 'a>(
    before: &'a str,
    value: &'a str,
    after: &'a str,
    on_input: impl Fn(String) -> M + 'a,
) -> Element<'a, M> {
    row![
        typography::label(before).size(tokens::text::BODY),
        super::shortcuts_pass(
            text_input("", value)
                .on_input(on_input)
                .font(crate::fonts::MONO)
                .size(tokens::text::BODY)
                .padding(tokens::inset::FIELD)
                .width(tokens::field::INLINE)
                .align_x(alignment::Horizontal::Center)
        ),
        typography::label(after).size(tokens::text::BODY),
    ]
    .spacing(tokens::space::SM)
    .align_y(alignment::Vertical::Center)
    .into()
}

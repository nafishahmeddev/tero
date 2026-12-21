use super::{Button, Size};
use crate::style::{container::Class, text::Class as TextClass};
use crate::{Element, Icon, Tone, fonts, tokens};
use iced::widget::{column, container, row, text};
use iced::{Length, alignment};

/// A toast: what happened, in `tone`. `action` is one thing to do about
/// it (a button under the words); `on_close` its ×.
pub fn toast<'a, M: Clone + 'a>(
    tone: Tone,
    title: &'a str,
    body: &'a str,
    action: Option<(&'a str, M)>,
    on_close: Option<M>,
) -> Element<'a, M> {
    let icon = match tone {
        Tone::Success => Icon::Success,
        Tone::Warning => Icon::Warning,
        Tone::Danger => Icon::Error,
        _ => Icon::Info,
    };
    let mut words = column![
        text(title)
            .size(tokens::text::BODY)
            .font(fonts::UI_SEMIBOLD)
            .class(TextClass::Primary),
        text(body)
            .size(tokens::text::SMALL)
            .class(TextClass::Secondary),
    ]
    .spacing(tokens::space::XXS)
    .width(Length::Fill);
    if let Some((label, m)) = action {
        words = words.push(
            container(Button::secondary(label).size(Size::Sm).on_press(m))
                .padding(iced::Padding::ZERO.top(tokens::space::SM)),
        );
    }
    let mut r = row![icon.view(tokens::icon::LG, TextClass::Tone(tone)), words,]
        .spacing(tokens::space::MD)
        .align_y(alignment::Vertical::Top);
    if let Some(m) = on_close {
        r = r.push(Button::icon_only(Icon::Close).size(Size::Sm).on_press(m));
    }
    container(r)
        .padding(tokens::inset::TOAST)
        .width(Length::Fixed(tokens::layout::TOAST_WIDTH))
        .class(Class::Toast(tone))
        .into()
}

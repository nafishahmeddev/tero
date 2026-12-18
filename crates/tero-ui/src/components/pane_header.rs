use super::typography;
use crate::style::text::Class as TextClass;
use crate::{Element, Glyph, Tone, fonts, tokens};
use iced::widget::{row, text};
use iced::{Length, alignment};

/// The head of one pane in a split view: the host's glyph and
/// name (in the accent while focused), its connection detail in the
/// terminal font, muted, then the pane's actions, which show on the
/// focused pane and under the pointer only. It sits inside the pane's
/// card, with no fill or rule of its own.
pub fn pane_header<'a, M: Clone + 'a>(
    glyph: Glyph,
    title: impl text::IntoFragment<'a>,
    detail: Option<String>,
    focused: bool,
    actions: Vec<Element<'a, M>>,
) -> Element<'a, M> {
    let lead = if focused {
        TextClass::Tone(Tone::Accent)
    } else {
        TextClass::Secondary
    };
    let mut r = row![
        glyph.view(tokens::icon::SM, lead),
        text(title)
            .size(tokens::text::SMALL)
            .font(fonts::UI_MEDIUM)
            .class(lead)
            .wrapping(text::Wrapping::None),
    ]
    .spacing(tokens::space::SM)
    .align_y(alignment::Vertical::Center)
    .width(Length::Fill);
    r = r.push(match detail {
        Some(d) => typography::mono_fit(d, tokens::text::SMALL, TextClass::Muted),
        None => iced::widget::space::horizontal().into(),
    });
    let tools = row(actions)
        .spacing(tokens::space::XXS)
        .align_y(alignment::Vertical::Center);
    let head = iced::widget::container(r)
        .padding(tokens::inset::PANE_HEADER)
        .height(tokens::layout::PANE_HEADER_HEIGHT)
        .center_y(tokens::layout::PANE_HEADER_HEIGHT)
        .width(Length::Fill);
    let tools = iced::widget::container(tools)
        .padding(tokens::inset::PANE_HEADER)
        .align_right(Length::Fill)
        .center_y(tokens::layout::PANE_HEADER_HEIGHT);
    if focused {
        iced::widget::stack![head, tools].into()
    } else {
        iced::widget::hover(head, tools)
    }
}

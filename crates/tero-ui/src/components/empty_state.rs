//! An empty page or section: a quiet tile with the page's
//! glyph, a title, one line saying what goes here, then the way to start.
use super::typography;
use super::{TileSize, tile};
use crate::style::text::Class as TextClass;
use crate::{Element, Icon, Tone, tokens};
use iced::widget::{column, container};
use iced::{Length, alignment};

pub fn empty_state<'a, M: 'a>(
    icon: Icon,
    title: &'a str,
    body: &'a str,
    action: Option<Element<'a, M>>,
) -> Element<'a, M> {
    let mut col = column![
        tile(icon, Tone::Neutral, TileSize::Lg),
        column![
            typography::heading(title).size(tokens::text::TITLE_SM),
            typography::body(body)
                .class(TextClass::Muted)
                .align_x(alignment::Horizontal::Center)
                .width(Length::Fixed(tokens::layout::NOTE_WIDTH)),
        ]
        .spacing(tokens::space::SM)
        .align_x(alignment::Horizontal::Center),
    ]
    .spacing(tokens::space::LG)
    .align_x(alignment::Horizontal::Center);
    if let Some(a) = action {
        col = col.push(a);
    }
    container(col).center(Length::Fill).into()
}

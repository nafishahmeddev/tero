use super::typography;
use crate::style::container::Class;
use crate::{Element, tokens};
use iced::widget::{column, container, row, space};
use iced::{Length, alignment};

/// Plain card surface.
pub fn card<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
) -> container::Container<'a, M, crate::Theme> {
    container(content)
        .padding(tokens::space::LG)
        .class(Class::Card)
}

/// Titled section with optional trailing action.
pub fn section<'a, M: 'a>(
    title: &'a str,
    subtitle: Option<&'a str>,
    action: Option<Element<'a, M>>,
    content: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    let mut head = column![typography::heading(title)].spacing(tokens::space::XXS);
    if let Some(s) = subtitle {
        head = head.push(typography::small(s));
    }
    let mut header = row![head, space::horizontal()].align_y(alignment::Vertical::Center);
    if let Some(a) = action {
        header = header.push(a);
    }
    column![header, content.into()]
        .spacing(tokens::space::MD)
        .width(Length::Fill)
        .into()
}

//! Surfaces that hold other content: the list card and a session pane's
//! frame. Screens use these instead of setting a container's class, so
//! every list and every pane wears the same edge, fill and inset.
use crate::style::container::Class;
use crate::tokens;
use iced::Length;
use iced::widget::{Container, container};

/// Rows on one card: the same fill, edge and corner as a card, with the
/// list's own inset. Grows to its width; the caller may let it fill
/// the height too.
pub fn list_card<'a, M: 'a>(
    rows: impl Into<crate::Element<'a, M>>,
) -> Container<'a, M, crate::Theme> {
    container(rows)
        .padding(tokens::inset::LIST_CARD)
        .width(Length::Fill)
        .class(Class::ListCard)
}

/// A session pane's body, filling its space. `framed`: sunk into the
/// window (a pane on its own); a split pane already has its frame.
pub fn pane_frame<'a, M: 'a>(
    body: impl Into<crate::Element<'a, M>>,
    framed: bool,
) -> Container<'a, M, crate::Theme> {
    container(body)
        .width(Length::Fill)
        .height(Length::Fill)
        .class(if framed {
            Class::Sunken
        } else {
            Class::Transparent
        })
}

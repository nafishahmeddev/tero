//! Scrolling: every body that can outgrow its space scrolls through
//! [`scroll`] or [`scroll_padded`], so scrollbars look and behave the same
//! everywhere: thin, flat, overlaid in a reserved gutter (no layout shift).
use crate::{Element, tokens};
use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::{Scrollable, container, scrollable};
use iced::{Length, Padding};

/// The one scrollbar: thin, overlaid, in the gutter.
pub(crate) fn bar() -> Direction {
    Direction::Vertical(
        Scrollbar::new()
            .width(tokens::layout::SCROLLBAR)
            .scroller_width(tokens::layout::SCROLLBAR)
            .margin(tokens::layout::SCROLLBAR_MARGIN),
    )
}

/// Vertical scrolling that fills its height; the content keeps the gutter
/// clear on its right.
pub fn scroll<'a, M: 'a>(content: impl Into<Element<'a, M>>) -> Scrollable<'a, M, crate::Theme> {
    scroll_padded(content, Padding::ZERO)
}

/// [`scroll`] for a padded body: the scrollbar sits inside the right
/// padding, which grows to the gutter when it is narrower.
pub fn scroll_padded<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    padding: impl Into<Padding>,
) -> Scrollable<'a, M, crate::Theme> {
    let padding = padding.into();
    let padding = padding.right(padding.right.max(tokens::layout::SCROLL_GUTTER));
    scrollable(container(content).padding(padding).width(Length::Fill))
        .direction(bar())
        .width(Length::Fill)
        .height(Length::Fill)
}

/// A top-level screen: its `head` (title, toolbar) stays put and only the
/// `body` scrolls, both on the screen's insets.
pub fn page<'a, M: 'a>(
    head: impl Into<Element<'a, M>>,
    body: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    let [y, x] = tokens::inset::SCREEN;
    iced::widget::column![
        container(head)
            .padding(Padding::from([y, x]).bottom(tokens::space::XL))
            .width(Length::Fill),
        scroll_padded(body, Padding::from([y, x]).top(0.0)),
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

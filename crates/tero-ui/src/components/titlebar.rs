//! The draggable band at the top of the window (macOS, where content draws
//! under a transparent title bar).
use crate::Element;
use iced::Length;
use iced::widget::{container, mouse_area};

/// A band of `height` that moves the window when dragged and zooms it on
/// a double click, like a native title bar. Controls inside it keep their
/// clicks; only the empty parts drag.
pub fn titlebar<'a, M: Clone + 'a>(
    content: impl Into<Element<'a, M>>,
    height: f32,
    on_drag: M,
    on_zoom: M,
) -> Element<'a, M> {
    mouse_area(container(content).width(Length::Fill).height(height))
        .on_press(on_drag)
        .on_double_click(on_zoom)
        .into()
}

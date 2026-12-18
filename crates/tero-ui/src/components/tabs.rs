use super::{Button, Presence, Size, presence};
use crate::style::{button::Class, container::Class as Box_};
use crate::{Element, Icon, fonts, tokens};
use iced::widget::{button, container, row, text};
use iced::{Length, alignment};

/// A session tab.
pub struct Tab<'a, M> {
    pub label: std::borrow::Cow<'a, str>,
    pub status: Presence,
    pub active: bool,
    pub on_select: M,
    pub on_close: Option<M>,
}

impl<'a, M: Clone + 'a> From<Tab<'a, M>> for Element<'a, M> {
    fn from(t: Tab<'a, M>) -> Self {
        let mut content = row![
            presence(t.status),
            text(t.label)
                .size(tokens::text::SMALL)
                .font(if t.active {
                    fonts::UI_SEMIBOLD
                } else {
                    fonts::UI_MEDIUM
                })
                .wrapping(text::Wrapping::None),
        ]
        .spacing(tokens::space::SM)
        .align_y(alignment::Vertical::Center);
        if let Some(close) = t.on_close {
            content = content.push(
                Button::icon_only(Icon::Close)
                    .size(Size::Sm)
                    .class(Class::Ghost)
                    .on_press(close),
            );
        }
        button(
            container(content)
                .height(Length::Fill)
                .align_y(alignment::Vertical::Center),
        )
        .padding(iced::Padding {
            left: tokens::inset::TAB_LEFT,
            right: tokens::inset::TAB_RIGHT,
            top: 0.0,
            bottom: 0.0,
        })
        .height(tokens::layout::TAB_ITEM_HEIGHT)
        .class(Class::Tab { active: t.active })
        .on_press(t.on_select)
        .into()
    }
}

/// Horizontal strip of tabs, a "new tab" button, the free space after
/// them and trailing content.
///
/// `tabs` are usually [`Tab`]s, possibly wrapped (drag sources, drop
/// targets). `filler` maps the free space, so it can become a drop target
/// ("move to a new tab"); `None` leaves it empty.
pub fn tab_bar<'a, M: Clone + 'a>(
    tabs: impl IntoIterator<Item = Element<'a, M>>,
    on_new: M,
    filler: Option<&dyn Fn(Element<'a, M>) -> Element<'a, M>>,
    trailing: Option<Element<'a, M>>,
) -> Element<'a, M> {
    let space: Element<'a, M> = container(iced::widget::space())
        .width(Length::Fill)
        .height(Length::Fill)
        .into();
    let mut r = row(tabs)
        .spacing(tokens::space::XS)
        .align_y(alignment::Vertical::Center)
        .push(Button::icon_only(Icon::Add).size(Size::Sm).on_press(on_new))
        .push(match filler {
            Some(f) => f(space),
            None => space,
        });
    if let Some(t) = trailing {
        r = r.push(t);
    }
    container(r)
        .padding(tokens::inset::CHIP)
        .height(tokens::layout::TAB_HEIGHT)
        .width(Length::Fill)
        .align_y(alignment::Vertical::Center)
        .class(Box_::TabBar)
        .into()
}

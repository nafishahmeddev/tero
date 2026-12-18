//! The main action with its relatives behind a chevron: "New host ▾".
use super::Pressable;
use crate::style::{button::Class, text::Class as TextClass};
use crate::{Element, Icon, fonts, tokens};
use iced::widget::{row, text};
use iced::{Length, Point, alignment};

/// `on_menu` gets the point under the button where its menu should open.
pub fn split_button<'a, M: Clone + 'a>(
    label: &'a str,
    icon: Icon,
    on_press: M,
    on_menu: impl Fn(Point) -> M + 'a,
) -> Element<'a, M> {
    let main = Pressable::new(
        row![
            icon.view(tokens::icon::MD, TextClass::Inherit),
            text(label).size(tokens::text::BODY).font(fonts::UI_MEDIUM),
        ]
        .spacing(tokens::space::INLINE)
        .align_y(alignment::Vertical::Center)
        .height(tokens::control::SM),
        Class::SplitMain,
    )
    .width(Length::Shrink)
    .padding([0.0, tokens::control::PAD_X_SM])
    .on_press(on_press);
    let more = Pressable::new(
        row![Icon::ChevronDown.view(tokens::icon::SM, TextClass::Inherit)]
            .align_y(alignment::Vertical::Center)
            .height(tokens::control::SM),
        Class::SplitMore,
    )
    .width(Length::Shrink)
    .padding([0.0, tokens::space::SM])
    .on_press_at(on_menu);
    row![main, more].spacing(tokens::space::HAIRLINE).into()
}

/// An icon-only button that opens a menu under itself (a pane's "⋯").
/// `on_menu` gets the point where the menu should open.
pub fn menu_button<'a, M: Clone + 'a>(
    icon: Icon,
    label: &'a str,
    on_menu: impl Fn(Point) -> M + 'a,
) -> Element<'a, M> {
    super::tip(
        Pressable::new(
            iced::widget::container(icon.view(tokens::icon::TOOL, TextClass::Inherit))
                .center(tokens::control::SM),
            Class::Ghost,
        )
        .width(Length::Shrink)
        .on_press_at(on_menu),
        label,
        iced::widget::tooltip::Position::Bottom,
    )
}

/// A labelled button that opens a menu under itself: "Move to group ▾".
/// The caret says a list of choices follows, not an action.
pub fn menu_picker<'a, M: Clone + 'a>(
    icon: Icon,
    label: &'a str,
    on_menu: impl Fn(Point) -> M + 'a,
) -> Element<'a, M> {
    Pressable::new(
        row![
            icon.view(tokens::icon::SM, TextClass::Inherit),
            text(label).size(tokens::text::BODY).font(fonts::UI_MEDIUM),
            Icon::ChevronDown.view(tokens::icon::SM, TextClass::Inherit),
        ]
        .spacing(tokens::space::INLINE)
        .align_y(alignment::Vertical::Center)
        .height(tokens::control::SM),
        Class::Secondary,
    )
    .width(Length::Shrink)
    .padding([0.0, tokens::control::PAD_X_SM])
    .on_press_at(on_menu)
    .into()
}

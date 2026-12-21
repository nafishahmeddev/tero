//! Building blocks for preference pages: grouped rows with a control on the
//! right, an on/off switch and a numeric stepper.
use super::typography;
use crate::style::{button::Class as Btn, container::Class, text::Class as TextClass};
use crate::{Element, Icon, fonts, tokens};
use iced::widget::{Column, button, column, container, row, rule, text, toggler};
use iced::{Length, alignment};

/// One preference: what it is on the left, its control on the right.
pub fn setting_row<'a, M: 'a>(
    title: &'a str,
    description: Option<&'a str>,
    control: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    row_of(title, description.map(Into::into), control.into())
}

fn row_of<'a, M: 'a>(
    title: &'a str,
    description: Option<std::borrow::Cow<'a, str>>,
    control: Element<'a, M>,
) -> Element<'a, M> {
    // A preference's name is regular weight; the card's title above
    // carries the emphasis.
    let mut label = column![typography::body(title).class(TextClass::Primary)]
        .spacing(tokens::space::XXS)
        .width(Length::Fill);
    if let Some(d) = description {
        label = label.push(typography::small(d));
    }
    row![label, control]
        .spacing(tokens::space::LG)
        .align_y(alignment::Vertical::Center)
        .padding(tokens::inset::SETTING_ROW)
        .into()
}

/// [`setting_row`] led by the mark it is about (the activity a
/// notification is for), so the row shows what it means.
pub fn marked_setting_row<'a, M: 'a>(
    mark: impl Into<Element<'a, M>>,
    title: &'a str,
    description: Option<&'a str>,
    control: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    row![
        container(mark.into()).center(tokens::size::TILE_XS),
        row_of(title, description.map(Into::into), control.into())
    ]
    .spacing(tokens::space::MD)
    .align_y(alignment::Vertical::Center)
    .into()
}

/// [`setting_row`] with a description made up as it is drawn.
pub fn setting_row_text<'a, M: 'a>(
    title: &'a str,
    description: String,
    control: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    row_of(title, Some(description.into()), control.into())
}

/// [`setting_row`] for a narrow pane (the host editor): the name and its
/// control share the line, and the description runs under both, so a
/// wide control never squeezes the name into a column of single words.
pub fn compact_setting_row<'a, M: 'a>(
    title: &'a str,
    description: Option<&'a str>,
    control: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    container(form_setting(title, description, control))
        .padding(tokens::inset::SETTING_ROW)
        .width(Length::Fill)
        .into()
}

/// [`compact_setting_row`] alone in a [`form_section`](super::form_section),
/// whose own padding and gap space it.
pub fn form_setting<'a, M: 'a>(
    title: &'a str,
    description: Option<&'a str>,
    control: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    let line = row![
        typography::body(title)
            .class(TextClass::Primary)
            .width(Length::Fill),
        control.into()
    ]
    .spacing(tokens::form::ROW_GAP)
    .align_y(alignment::Vertical::Center);
    let mut body = column![line].spacing(tokens::space::XXS);
    if let Some(d) = description {
        body = body.push(typography::small(d));
    }
    body.width(Length::Fill).into()
}

/// A card of [`setting_row`]s divided by hairlines, its title inside at
/// the top ("Appearance", "Terminal").
pub fn settings_group<'a, M: 'a>(
    title: &'a str,
    rows: impl IntoIterator<Item = Element<'a, M>>,
) -> Element<'a, M> {
    let mut body = Column::new().push(
        container(typography::label(title).class(TextClass::Primary))
            .padding(iced::Padding::ZERO.bottom(tokens::space::XS)),
    );
    for (i, r) in rows.into_iter().enumerate() {
        if i > 0 {
            body = body.push(rule::horizontal(1));
        }
        body = body.push(r);
    }
    container(body)
        .padding(tokens::inset::SETTINGS_CARD)
        .class(Class::Card)
        .width(Length::Fill)
        .into()
}

/// An on/off switch.
pub fn switch<'a, M: 'a>(on: bool, on_toggle: impl Fn(bool) -> M + 'a) -> Element<'a, M> {
    super::reachable(toggler(on).on_toggle(on_toggle).size(tokens::size::SWITCH))
        .radius(tokens::radius::FULL)
        .into()
}

/// `−  value  +` on one track, as a segmented control is: the buttons
/// light on hover inside it, the value between them. Either button is
/// disabled at its limit (`None`).
pub fn stepper<'a, M: Clone + 'a>(
    value: String,
    on_decrease: Option<M>,
    on_increase: Option<M>,
) -> Element<'a, M> {
    let side = tokens::control::FIELD - 2.0 * tokens::space::XXS;
    let step = |icon: Icon, msg: Option<M>| -> Element<'a, M> {
        let class = Btn::Segment { selected: false };
        let enabled = msg.is_some();
        let b =
            button(container(icon.view(tokens::icon::SM, TextClass::Inherit)).center(Length::Fill))
                .padding(0)
                .width(side)
                .height(Length::Fill)
                .class(class)
                .on_press_maybe(msg);
        // At its limit the step is no stop for Tab.
        if enabled {
            super::reachable(b).radius(class.radius()).into()
        } else {
            b.into()
        }
    };
    let value = container(
        text(value)
            .size(tokens::text::BODY)
            .font(fonts::UI)
            .class(TextClass::Primary),
    )
    .center_x(tokens::field::STEPPER_VALUE)
    .center_y(Length::Fill);
    container(
        row![
            step(Icon::Minus, on_decrease),
            value,
            step(Icon::Add, on_increase)
        ]
        .spacing(tokens::form::MIN_GAP),
    )
    .padding(tokens::space::XXS)
    .height(tokens::control::FIELD)
    .class(Class::SegmentTrack)
    .into()
}

use crate::style::{button::Class, container::Class as Box_, text::Class as TextClass};
use crate::{Element, Icon, fonts, tokens};
use iced::Length;
use iced::widget::{button, container, row, text};

/// Segmented control (mutually exclusive options).
pub fn segmented<'a, T, M>(
    options: &[(T, &'a str)],
    selected: T,
    on_select: impl Fn(T) -> M,
) -> Element<'a, M>
where
    T: Copy + PartialEq + 'a,
    M: Clone + 'a,
{
    let items = options.iter().map(|(value, label)| {
        let class = Class::Segment {
            selected: *value == selected,
        };
        super::reachable(
            button(
                container(text(*label).size(tokens::text::BODY).font(fonts::UI))
                    .center_y(Length::Fill),
            )
            .padding([0.0, tokens::inset::SEGMENT[1]])
            .height(Length::Fill)
            .class(class)
            .on_press(on_select(*value)),
        )
        .radius(class.radius())
        .into()
    });
    container(row(items).spacing(tokens::space::XXS))
        .padding(tokens::space::XXS)
        .height(tokens::control::FIELD)
        .class(Box_::SegmentTrack)
        .into()
}

/// Icon-only choices for a toolbar (grid or list): the chosen one sits on
/// a soft fill, each says its name in a tooltip.
pub fn icon_toggle<'a, T, M>(
    options: &[(T, Icon, &'a str)],
    selected: T,
    on_select: impl Fn(T) -> M,
) -> Element<'a, M>
where
    T: Copy + PartialEq + 'a,
    M: Clone + 'a,
{
    row(options.iter().map(|(value, icon, label)| {
        let is = *value == selected;
        super::tip(
            button(
                container(icon.view(tokens::icon::TOOL, TextClass::Inherit)).center(Length::Fill),
            )
            .padding(0)
            .width(tokens::control::SM)
            .height(tokens::control::SM)
            .class(Class::Nav { active: is })
            .on_press(on_select(*value)),
            *label,
            iced::widget::tooltip::Position::Bottom,
        )
    }))
    .spacing(tokens::space::XXS)
    .into()
}

/// One pane in a [`pane_switcher`]: how its session is doing, its name,
/// whether it is the pane shown, and what a click does.
pub struct PaneChoice<'a, M> {
    pub presence: super::Presence,
    pub name: std::borrow::Cow<'a, str>,
    pub shown: bool,
    pub on_press: M,
}

/// Focus mode's row of the tab's panes: one is shown large, a click
/// shows another. A track like [`segmented`], each choice led by its
/// session's dot.
pub fn pane_switcher<'a, M: Clone + 'a>(panes: Vec<PaneChoice<'a, M>>) -> Element<'a, M> {
    let items = panes.into_iter().map(|p| {
        button(
            container(
                row![
                    super::presence(p.presence),
                    text(p.name).size(tokens::text::BODY).font(fonts::UI)
                ]
                .spacing(tokens::space::INLINE)
                .align_y(iced::alignment::Vertical::Center),
            )
            .center_y(Length::Fill),
        )
        .padding([0.0, tokens::inset::SEGMENT[1]])
        .height(Length::Fill)
        .class(Class::Segment { selected: p.shown })
        .on_press(p.on_press)
        .into()
    });
    container(row(items).spacing(tokens::space::XXS))
        .padding(tokens::space::XXS)
        .height(tokens::control::FIELD)
        .class(Box_::SegmentTrack)
        .into()
}

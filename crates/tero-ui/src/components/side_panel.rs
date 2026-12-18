//! The panel at the right of a session: a fixed strip of icon tabs, then
//! the selected tab's page, which scrolls. Pages are built from
//! [`panel_section`]s and [`field_row`]s. The panel wears the session's
//! theme, so it takes the terminal scheme's tint.
use super::typography;
use crate::style::{button::Class as Btn, container::Class, text::Class as TextClass};
use crate::{Element, Icon, tokens};
use iced::widget::tooltip::Position;
use iced::widget::{button, column, container, row, space};
use iced::{Length, alignment};

/// One tab of the panel: its glyph, and the label its tooltip shows.
pub struct PanelTab<'a, T> {
    pub value: T,
    pub icon: Icon,
    pub label: &'a str,
}

/// A row of icon-only tabs; the selected one sits on a flat rounded fill.
pub fn icon_tabs<'a, T, M>(
    tabs: &[PanelTab<'a, T>],
    selected: T,
    on_select: impl Fn(T) -> M,
) -> Element<'a, M>
where
    T: Copy + PartialEq + 'a,
    M: Clone + 'a,
{
    row(tabs.iter().map(|tab| {
        let active = tab.value == selected;
        super::tip(
            button(
                container(tab.icon.view(tokens::icon::PANEL_TAB, TextClass::Inherit))
                    .center(Length::Fill),
            )
            .padding(0)
            .width(tokens::size::ICON_TAB)
            .height(tokens::size::ICON_TAB)
            .class(Btn::IconTab { active })
            .on_press(on_select(tab.value)),
            tab.label,
            Position::Bottom,
        )
    }))
    .spacing(tokens::space::XXS)
    .into()
}

/// The tab strip on top, fixed; the selected tab's `body` below, scrolling.
pub fn side_panel<'a, T, M>(
    tabs: &[PanelTab<'a, T>],
    selected: T,
    on_select: impl Fn(T) -> M,
    body: impl Into<Element<'a, M>>,
) -> Element<'a, M>
where
    T: Copy + PartialEq + 'a,
    M: Clone + 'a,
{
    container(column![
        container(icon_tabs(tabs, selected, on_select)).padding(tokens::inset::PANEL_HEAD),
        super::scroll_padded(body, tokens::inset::PANEL_BODY),
    ])
    .width(tokens::layout::SIDE_PANEL_WIDTH)
    .height(Length::Fill)
    .clip(true)
    .class(Class::SidePanel)
    .into()
}

/// A titled group inside a panel page; `action` sits at the right of the
/// title (a reset, an add).
pub fn panel_section<'a, M: 'a>(
    title: &'a str,
    action: Option<Element<'a, M>>,
    body: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    let mut head = row![typography::caption(title), space::horizontal()]
        .height(tokens::size::SECTION_HEAD)
        .align_y(alignment::Vertical::Center);
    if let Some(a) = action {
        head = head.push(a);
    }
    column![head, body.into()].spacing(tokens::space::SM).into()
}

/// A section header that opens and closes its section in place, with a
/// plus while closed and a minus while open.
pub fn panel_disclosure<'a, M: Clone + 'a>(
    label: &'a str,
    open: bool,
    on_press: M,
) -> Element<'a, M> {
    let sign = if open { Icon::Minus } else { Icon::Add };
    button(
        container(
            row![
                typography::body(label).width(Length::Fill),
                sign.view(tokens::icon::SM, TextClass::Muted),
            ]
            .align_y(alignment::Vertical::Center),
        )
        .center_y(Length::Fill),
    )
    .padding([0.0, tokens::inset::NAV_X])
    .width(Length::Fill)
    .height(tokens::layout::PANEL_LINK_HEIGHT)
    .class(Btn::PanelRow { selected: false })
    .on_press(on_press)
    .into()
}

/// A list title inside a panel page ("Dark", "Light"): quiet, regular
/// weight, so the rows under it lead.
pub fn panel_title<'a, M: 'a>(title: &'a str) -> Element<'a, M> {
    container(typography::body(title).class(TextClass::Muted))
        .padding([0.0, tokens::inset::PANEL_TITLE])
        .into()
}

use super::typography;
use crate::style::{button::Class, text::Class as TextClass};
use crate::{Element, Icon, tokens};
use iced::widget::{button, container, row, text};
use iced::{Length, alignment};

/// Sidebar navigation row: a solid glyph, a regular-weight label and,
/// when given, how many things the page holds, muted at the right. The
/// current page is raised as a card is, its glyph in the accent.
pub struct NavItem<'a, M> {
    icon: Icon,
    label: text::Fragment<'a>,
    count: Option<usize>,
    active: bool,
    on_press: M,
}

pub fn nav_item<'a, M: Clone + 'a>(
    icon: Icon,
    label: impl text::IntoFragment<'a>,
    active: bool,
    on_press: M,
) -> NavItem<'a, M> {
    NavItem {
        icon,
        label: label.into_fragment(),
        count: None,
        active,
        on_press,
    }
}

impl<'a, M> NavItem<'a, M> {
    /// How many things the page holds (hosts, keys…). None is not shown:
    /// a bare "0" is noise, and the page's empty state says it.
    pub fn count(mut self, n: usize) -> Self {
        self.count = (n > 0).then_some(n);
        self
    }
}

impl<'a, M: Clone + 'a> From<NavItem<'a, M>> for Element<'a, M> {
    fn from(n: NavItem<'a, M>) -> Self {
        let glyph = if n.active {
            TextClass::Tone(crate::Tone::Accent)
        } else {
            TextClass::Inherit
        };
        // One line: a narrow sidebar shortens the name, never wraps it.
        let label = typography::fit(
            n.label.into_owned(),
            typography::Type::BODY,
            TextClass::Inherit,
        );
        let content = sidebar_row(
            n.icon.view(tokens::icon::NAV, glyph),
            label,
            n.count.map(|c| {
                typography::small(c.to_string())
                    .class(TextClass::Muted)
                    .into()
            }),
        );
        let class = Class::Nav { active: n.active };
        super::reachable(
            button(container(content).center_y(Length::Fill))
                .padding([0.0, tokens::inset::NAV_X])
                .height(tokens::layout::NAV_ITEM_HEIGHT)
                .width(Length::Fill)
                .class(class)
                .on_press(n.on_press),
        )
        .radius(class.radius())
        .into()
    }
}

/// A sidebar row with its label moved into a tooltip, for the compact
/// sidebar.
pub fn nav_icon<'a, M: Clone + 'a>(
    icon: Icon,
    label: &'a str,
    active: bool,
    on_press: M,
) -> Element<'a, M> {
    super::tip(
        button(container(icon.view(tokens::icon::NAV, TextClass::Inherit)).center(Length::Fill))
            .padding(0)
            .width(tokens::layout::NAV_ITEM_HEIGHT)
            .height(tokens::layout::NAV_ITEM_HEIGHT)
            .class(Class::Nav { active })
            .on_press(on_press),
        label,
        iced::widget::tooltip::Position::Right,
    )
}

/// Group caption in the sidebar.
pub fn nav_section<'a, M: 'a>(title: &'a str) -> Element<'a, M> {
    container(typography::caption(title))
        .padding([0.0, tokens::inset::NAV_X])
        .into()
}

/// The grid every sidebar row is laid on: a lead column
/// ([`NAV_SLOT`](tokens::layout::NAV_SLOT) wide, its content on its left
/// edge), the body from one x, and what trails against the right edge,
/// so every row lines up by construction.
fn sidebar_row<'a, M: 'a>(
    lead: impl Into<Element<'a, M>>,
    body: impl Into<Element<'a, M>>,
    trailing: Option<Element<'a, M>>,
) -> iced::widget::Row<'a, M, crate::Theme> {
    let mut r = row![
        container(lead)
            .width(tokens::layout::NAV_SLOT)
            .align_x(alignment::Horizontal::Left),
        container(body).width(Length::Fill),
    ]
    .spacing(tokens::space::NAV_GAP)
    .align_y(alignment::Vertical::Center);
    if let Some(t) = trailing {
        r = r.push(t);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::nav_item;

    #[test]
    fn a_count_of_none_is_not_shown() {
        let item = |n| nav_item::<()>(crate::icon::Icon::Host, "Hosts", false, ()).count(n);
        assert_eq!(item(0).count, None);
        assert_eq!(item(3).count, Some(3));
    }
}

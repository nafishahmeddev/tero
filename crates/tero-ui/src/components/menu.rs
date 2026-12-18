use super::kbd;
use crate::style::{button::Class, container::Class as Box_, text::Class as TextClass};
use crate::{Element, Icon, Tone, fonts, tokens};
use iced::widget::{button, column, container, row, rule, text};
use iced::{Length, Point, alignment};

/// One line of a [`menu`].
pub enum MenuEntry<'a, M> {
    Item(MenuItem<'a, M>),
    Separator,
}

/// An action in a [`menu`]: icon, label, optional shortcut. Without
/// `on_press` it shows disabled.
pub struct MenuItem<'a, M> {
    icon: Icon,
    label: std::borrow::Cow<'a, str>,
    shortcut: &'a [&'a str],
    danger: bool,
    checked: bool,
    on_press: Option<M>,
}

impl<'a, M> MenuItem<'a, M> {
    pub fn new(icon: Icon, label: impl Into<std::borrow::Cow<'a, str>>) -> Self {
        Self {
            icon,
            label: label.into(),
            shortcut: &[],
            danger: false,
            checked: false,
            on_press: None,
        }
    }
    /// Keys shown on the right, as for [`kbd`].
    pub fn shortcut(mut self, keys: &'a [&'a str]) -> Self {
        self.shortcut = keys;
        self
    }
    /// Destructive action (close, delete): red label.
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
    /// The choice in force (a filter, a sort): a check on the right.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }
    pub fn on_press(mut self, m: M) -> Self {
        self.on_press = Some(m);
        self
    }
    pub fn on_press_maybe(mut self, m: Option<M>) -> Self {
        self.on_press = m;
        self
    }
}

impl<'a, M> From<MenuItem<'a, M>> for MenuEntry<'a, M> {
    fn from(i: MenuItem<'a, M>) -> Self {
        MenuEntry::Item(i)
    }
}

impl<'a, M: Clone + 'a> MenuItem<'a, M> {
    fn view(self) -> Element<'a, M> {
        let enabled = self.on_press.is_some();
        let tone = match (enabled, self.danger) {
            (false, _) => TextClass::Disabled,
            (true, true) => TextClass::Tone(Tone::Danger),
            (true, false) => TextClass::Primary,
        };
        let icon_tone = match (enabled, self.danger) {
            (false, _) => TextClass::Disabled,
            (true, true) => TextClass::Tone(Tone::Danger),
            (true, false) => TextClass::Muted,
        };
        let mut content = row![
            self.icon.view(tokens::icon::SM, icon_tone),
            text(self.label)
                .size(tokens::text::BODY)
                .font(fonts::UI_MEDIUM)
                .class(tone)
                .width(Length::Fill)
                .wrapping(text::Wrapping::None),
        ]
        .spacing(tokens::space::ICON_GAP)
        .align_y(alignment::Vertical::Center);
        if !self.shortcut.is_empty() {
            content = content.push(kbd(self.shortcut));
        }
        if self.checked {
            content =
                content.push(Icon::Check.view(tokens::icon::SM, TextClass::Tone(Tone::Accent)));
        }
        button(
            container(content)
                .height(Length::Fill)
                .align_y(alignment::Vertical::Center),
        )
        .padding([0.0, tokens::inset::MENU_ITEM_X])
        .width(Length::Fill)
        .height(tokens::layout::MENU_ITEM_HEIGHT)
        .class(Class::Row { selected: false })
        .on_press_maybe(self.on_press)
        .into()
    }
}

/// A floating list of actions (context and overflow menus).
pub fn menu<'a, M: Clone + 'a>(entries: Vec<MenuEntry<'a, M>>) -> Element<'a, M> {
    let list = column(entries.into_iter().map(|e| {
        match e {
            MenuEntry::Item(i) => i.view(),
            MenuEntry::Separator => container(rule::horizontal(1))
                .padding([tokens::space::XS, 0.0])
                .into(),
        }
    }))
    .spacing(tokens::space::XXS);
    // A list taller than the window (every tab of very many) scrolls
    // inside the menu, its bar beside the items rather than over them.
    let iced::widget::scrollable::Direction::Vertical(bar) = super::page::bar() else {
        unreachable!("the page scrollbar is vertical")
    };
    container(
        iced::widget::scrollable(list)
            .direction(iced::widget::scrollable::Direction::Vertical(
                bar.spacing(tokens::space::XXS),
            ))
            .width(Length::Fill),
    )
    .padding(tokens::inset::MENU)
    .width(tokens::layout::MENU_WIDTH)
    .class(Box_::Raised)
    .id(crate::headless::MENU)
    .into()
}

/// Show `menu` over `base` with its top-left corner at `at` (window
/// coordinates), moved back inside the window when it would overflow.
/// A click anywhere else, or `Escape` handled by the app, dismisses it.
pub fn context_menu<'a, M: Clone + 'a>(
    base: impl Into<Element<'a, M>>,
    menu: impl Into<Element<'a, M>>,
    at: Point,
    on_dismiss: M,
) -> Element<'a, M> {
    super::layers(base).menu(menu, at, on_dismiss).into()
}

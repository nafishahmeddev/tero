use crate::style::button::Class;
use crate::style::text::Class as TextClass;
use crate::{Element, Icon, fonts, tokens};
use iced::widget::{button, container, row, text};
use iced::{Length, Padding, alignment};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Size {
    /// Chips inside a field (Connect in the search bar).
    Xs,
    /// Toolbars and dense rows.
    Sm,
    #[default]
    Md,
    Lg,
}

impl Size {
    fn height(self) -> f32 {
        match self {
            Size::Xs => tokens::control::XS,
            Size::Sm => tokens::control::SM,
            Size::Md => tokens::control::MD,
            Size::Lg => tokens::control::LG,
        }
    }
    fn pad_x(self) -> f32 {
        match self {
            Size::Xs => tokens::control::PAD_X_XS,
            Size::Sm => tokens::control::PAD_X_SM,
            Size::Md => tokens::control::PAD_X_MD,
            Size::Lg => tokens::control::PAD_X_LG,
        }
    }
    fn text(self) -> f32 {
        match self {
            Size::Xs => tokens::text::SMALL,
            Size::Sm | Size::Md | Size::Lg => tokens::text::BODY,
        }
    }
    /// The glyph beside a label.
    fn icon(self) -> f32 {
        match self {
            Size::Xs | Size::Sm => tokens::icon::SM,
            _ => tokens::icon::MD,
        }
    }
    /// The glyph of an icon-only button: the toolbar size, smaller in
    /// the extra-small button.
    fn lone_icon(self) -> f32 {
        match self {
            Size::Xs => tokens::icon::MD,
            _ => tokens::icon::TOOL,
        }
    }
}

/// A Tero button.
///
/// ```ignore
/// Button::primary("Connect").icon(Icon::Connect).on_press(Msg::Connect)
/// Button::icon_only(Icon::Settings).on_press(Msg::OpenSettings)
/// ```
pub struct Button<'a, M> {
    label: Option<String>,
    icon: Option<Icon>,
    trailing: Option<Icon>,
    class: Class,
    size: Size,
    width: Length,
    on_press: Option<M>,
    _l: std::marker::PhantomData<&'a ()>,
}

impl<'a, M: Clone + 'a> Button<'a, M> {
    pub fn new(label: impl Into<String>, class: Class) -> Self {
        Self {
            label: Some(label.into()),
            icon: None,
            trailing: None,
            class,
            size: Size::Md,
            width: Length::Shrink,
            on_press: None,
            _l: std::marker::PhantomData,
        }
    }
    pub fn primary(label: impl Into<String>) -> Self {
        Self::new(label, Class::Primary)
    }
    pub fn secondary(label: impl Into<String>) -> Self {
        Self::new(label, Class::Secondary)
    }
    pub fn ghost(label: impl Into<String>) -> Self {
        Self::new(label, Class::Ghost)
    }
    pub fn danger(label: impl Into<String>) -> Self {
        Self::new(label, Class::Danger)
    }
    /// Square icon button (ghost by default).
    pub fn icon_only(icon: Icon) -> Self {
        Self {
            label: None,
            icon: Some(icon),
            ..Self::new("", Class::Ghost)
        }
    }
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
    pub fn trailing(mut self, icon: Icon) -> Self {
        self.trailing = Some(icon);
        self
    }
    pub fn class(mut self, class: Class) -> Self {
        self.class = class;
        self
    }
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }
    pub fn fill(self) -> Self {
        self.width(Length::Fill)
    }
    pub fn on_press(mut self, msg: M) -> Self {
        self.on_press = Some(msg);
        self
    }
    pub fn on_press_maybe(mut self, msg: Option<M>) -> Self {
        self.on_press = msg;
        self
    }
}

impl<'a, M: Clone + 'a> From<Button<'a, M>> for Element<'a, M> {
    fn from(b: Button<'a, M>) -> Self {
        let h = b.size.height();
        let icon_only = b.label.is_none();
        let mut content = row![]
            .spacing(tokens::space::INLINE)
            .align_y(alignment::Vertical::Center);
        if let Some(i) = b.icon {
            let size = if icon_only {
                b.size.lone_icon()
            } else {
                b.size.icon()
            };
            content = content.push(i.view(size, TextClass::Inherit));
        }
        if let Some(l) = b.label {
            content = content.push(
                text(l)
                    .size(b.size.text())
                    .font(fonts::UI_MEDIUM)
                    .wrapping(text::Wrapping::None),
            );
        }
        if let Some(i) = b.trailing {
            content = content.push(i.view(b.size.icon(), TextClass::Inherit));
        }
        let pad = if icon_only {
            Padding::ZERO
        } else {
            Padding::from([0.0, b.size.pad_x()])
        };
        let width = if icon_only { Length::Fixed(h) } else { b.width };
        let inner = container(content)
            .height(Length::Fill)
            .width(Length::Fill)
            .align_y(alignment::Vertical::Center)
            .align_x(if icon_only || b.width != Length::Shrink {
                alignment::Horizontal::Center
            } else {
                alignment::Horizontal::Left
            });
        let enabled = b.on_press.is_some();
        let control = button(inner)
            .padding(pad)
            .height(h)
            .width(width)
            .class(b.class)
            .on_press_maybe(b.on_press);
        // A disabled button is no stop for Tab.
        if enabled {
            super::reachable(control).radius(b.class.radius()).into()
        } else {
            control.into()
        }
    }
}

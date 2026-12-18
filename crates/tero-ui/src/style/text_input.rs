use crate::theme::Theme;
use crate::tokens::radius;
use iced::widget::text_input::{Catalog, Status, Style};
use iced::{Background, Color, border};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Class {
    #[default]
    Default,
    /// Borderless; used inside a `container::Class::Field` wrapper that
    /// draws the chrome (so icons can sit inside the field).
    Bare,
    /// Input with an error.
    Invalid,
    /// The large quick-connect bar: raised, with a soft frame.
    Prominent,
}

impl Catalog for Theme {
    type Class<'a> = Class;

    fn default<'a>() -> Self::Class<'a> {
        Class::Default
    }

    fn style(&self, class: &Class, status: Status) -> Style {
        let c = &self.colors;
        let focused = matches!(status, Status::Focused { .. });
        let hovered = matches!(
            status,
            Status::Hovered | Status::Focused { is_hovered: true }
        );
        let disabled = matches!(status, Status::Disabled);
        let border_color = match class {
            Class::Bare => Color::TRANSPARENT,
            Class::Invalid => c.danger.solid,
            Class::Default if focused => c.accent.solid,
            Class::Default if hovered => c.border_strong,
            Class::Default => c.border,
            Class::Prominent if focused => c.accent.solid,
            Class::Prominent => c.border,
        };
        Style {
            background: Background::Color(match class {
                Class::Bare => Color::TRANSPARENT,
                _ if disabled => c.surface_2,
                Class::Prominent => c.surface_3,
                _ => c.surface_1,
            }),
            border: border::rounded(radius::MD)
                .color(border_color)
                .width(if matches!(class, Class::Bare) { 0 } else { 1 }),
            icon: c.text_muted,
            placeholder: c.text_muted,
            value: if disabled { c.text_disabled } else { c.text },
            selection: c.selection,
        }
    }
}

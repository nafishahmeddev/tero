use crate::theme::Theme;
use crate::tokens::radius;
use iced::widget::checkbox::{Catalog, Status, Style};
use iced::{Background, border};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Class {
    #[default]
    Default,
}

impl Catalog for Theme {
    type Class<'a> = Class;

    fn default<'a>() -> Self::Class<'a> {
        Class::Default
    }

    fn style(&self, _class: &Class, status: Status) -> Style {
        let c = &self.colors;
        let (checked, hovered, disabled) = match status {
            Status::Active { is_checked } => (is_checked, false, false),
            Status::Hovered { is_checked } => (is_checked, true, false),
            Status::Disabled { is_checked } => (is_checked, false, true),
        };
        // Read-only keeps its tick, in the disabled ink, so a busy form
        // still shows what it will do.
        Style {
            background: Background::Color(match (checked, disabled) {
                (true, true) => c.text_disabled,
                (false, true) => c.surface_3,
                (true, _) if hovered => c.accent_hover,
                (true, _) => c.accent.solid,
                (false, _) => c.surface_1,
            }),
            icon_color: if disabled {
                c.surface_2
            } else {
                c.accent.on_solid
            },
            border: border::rounded(radius::XS).width(1).color(if disabled {
                c.border_subtle
            } else if checked {
                c.accent.solid
            } else if hovered {
                c.border_strong
            } else {
                c.border
            }),
            text_color: Some(if disabled { c.text_disabled } else { c.text }),
        }
    }
}

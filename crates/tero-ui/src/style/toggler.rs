use crate::theme::Theme;
use iced::widget::toggler::{Catalog, Status, Style};
use iced::{Background, Color};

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
        let (on, hovered, disabled) = match status {
            Status::Active { is_toggled } => (is_toggled, false, false),
            Status::Hovered { is_toggled } => (is_toggled, true, false),
            Status::Disabled { is_toggled } => (is_toggled, false, true),
        };
        // The macOS switch convention: a white knob on a grey track when
        // off, on the accent when on; no outline.
        let track = match (on, hovered, disabled) {
            (_, _, true) => c.surface_3,
            (true, true, _) => c.accent_hover,
            (true, false, _) => c.accent.solid,
            (false, true, _) => c.border_strong,
            (false, false, _) => c.border,
        };
        Style {
            background: Background::Color(track),
            background_border_width: 0.0,
            background_border_color: Color::TRANSPARENT,
            foreground: Background::Color(if disabled {
                c.text_disabled
            } else {
                Color::WHITE
            }),
            foreground_border_width: 0.0,
            foreground_border_color: Color::TRANSPARENT,
            text_color: None,
            border_radius: None,
            padding_ratio: 0.18,
        }
    }
}

use crate::theme::Theme;
use crate::tokens::radius;
use iced::widget::text_editor::{Catalog, Status, Style};
use iced::{Background, border};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Class {
    #[default]
    Default,
    /// Monospace code editing (snippets).
    Code,
}

impl Catalog for Theme {
    type Class<'a> = Class;

    fn default<'a>() -> Self::Class<'a> {
        Class::Default
    }

    fn style(&self, class: &Class, status: Status) -> Style {
        let c = &self.colors;
        let focused = matches!(status, Status::Focused { .. });
        Style {
            background: Background::Color(match class {
                Class::Default => c.surface_1,
                Class::Code => c.sunken,
            }),
            border: border::rounded(radius::MD)
                .color(if focused { c.accent.solid } else { c.border })
                .width(1),
            placeholder: c.text_muted,
            value: c.text,
            selection: c.selection,
        }
    }
}

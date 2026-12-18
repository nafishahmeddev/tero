use crate::theme::Theme;
use crate::tokens::radius;
use iced::overlay::menu;
use iced::widget::pick_list::{Catalog, Status, Style};
use iced::{Background, border};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Class {
    #[default]
    Default,
}

impl Catalog for Theme {
    type Class<'a> = Class;

    fn default<'a>() -> <Self as Catalog>::Class<'a> {
        Class::Default
    }

    fn style(&self, _class: &Class, status: Status) -> Style {
        let c = &self.colors;
        let active = !matches!(status, Status::Active);
        Style {
            text_color: c.text,
            placeholder_color: c.text_muted,
            handle_color: c.text_muted,
            background: Background::Color(c.surface_1),
            border: border::rounded(radius::MD).width(1).color(match status {
                Status::Opened { .. } => c.accent.solid,
                _ if active => c.border_strong,
                _ => c.border,
            }),
        }
    }
}

impl menu::Catalog for Theme {
    type Class<'a> = Class;

    fn default<'a>() -> <Self as menu::Catalog>::Class<'a> {
        Class::Default
    }

    fn style(&self, _class: &Class) -> menu::Style {
        let c = &self.colors;
        menu::Style {
            background: Background::Color(c.surface_2),
            border: border::rounded(radius::MD).color(c.border).width(1),
            text_color: c.text,
            selected_text_color: c.text,
            selected_background: Background::Color(c.accent.soft),
            shadow: Default::default(),
        }
    }
}

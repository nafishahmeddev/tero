use crate::theme::Theme;
use iced::widget::rule::{Catalog, FillMode, Style};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Class {
    #[default]
    Subtle,
    Strong,
}

impl Catalog for Theme {
    type Class<'a> = Class;

    fn default<'a>() -> Self::Class<'a> {
        Class::Subtle
    }

    fn style(&self, class: &Class) -> Style {
        Style {
            color: match class {
                Class::Subtle => self.colors.border_subtle,
                Class::Strong => self.colors.border,
            },
            radius: 0.0.into(),
            fill_mode: FillMode::Full,
            snap: true,
        }
    }
}

use crate::theme::{Theme, Tone};
use crate::tokens::radius;
use iced::widget::progress_bar::{Catalog, Style};
use iced::{Background, border};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Class(pub Tone);

impl Catalog for Theme {
    type Class<'a> = Class;

    fn default<'a>() -> Self::Class<'a> {
        Class(Tone::Accent)
    }

    fn style(&self, class: &Class) -> Style {
        Style {
            background: Background::Color(self.colors.surface_3),
            bar: Background::Color(self.tone(class.0).solid),
            border: border::rounded(radius::FULL),
        }
    }
}

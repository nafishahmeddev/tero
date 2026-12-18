//! Floating layers (context menus). Tero is flat: a floating surface is
//! set apart by its colour step and a hairline, never a shadow.
use crate::theme::Theme;
use iced::widget::float::{Catalog, Style};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Class;

impl Catalog for Theme {
    type Class<'a> = Class;

    fn default<'a>() -> Self::Class<'a> {
        Class
    }

    fn style(&self, _: &Class) -> Style {
        Style::default()
    }
}

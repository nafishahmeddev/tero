use crate::theme::Theme;
use crate::tokens::radius;
use iced::widget::pane_grid::{Catalog, Highlight, Line, Style};
use iced::{Background, border};

/// Split view. Only one look: drop targets tint with the accent and split
/// handles light up on hover.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Class;

impl Catalog for Theme {
    type Class<'a> = Class;

    fn default<'a>() -> <Self as Catalog>::Class<'a> {
        Class
    }

    fn style(&self, _: &Class) -> Style {
        let c = &self.colors;
        Style {
            hovered_region: Highlight {
                background: Background::Color(c.accent.soft),
                border: border::rounded(radius::LG).color(c.accent.solid).width(1),
            },
            picked_split: Line {
                color: c.accent.solid,
                width: 2.0,
            },
            hovered_split: Line {
                color: c.accent.solid.scale_alpha(0.6),
                width: 2.0,
            },
        }
    }
}

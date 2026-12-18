use crate::theme::{Theme, Tone};
use iced::widget::text::{Catalog, Style};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Class {
    /// Inherit from the parent container.
    #[default]
    Inherit,
    Primary,
    Secondary,
    Muted,
    Disabled,
    Tone(Tone),
    /// Foreground on a solid accent fill.
    OnAccent,
    /// A glyph on a brand-colour tile.
    OnBrand,
}

impl Catalog for Theme {
    type Class<'a> = Class;

    fn default<'a>() -> Self::Class<'a> {
        Class::Inherit
    }

    fn style(&self, class: &Class) -> Style {
        let c = &self.colors;
        Style {
            color: match class {
                Class::Inherit => None,
                Class::Primary => Some(c.text),
                Class::Secondary => Some(c.text_secondary),
                Class::Muted => Some(c.text_muted),
                Class::Disabled => Some(c.text_disabled),
                Class::Tone(Tone::Neutral) => Some(c.text_secondary),
                Class::Tone(t) => Some(self.tone(*t).solid),
                Class::OnAccent => Some(c.accent.on_solid),
                Class::OnBrand => Some(c.on_brand),
            },
        }
    }
}

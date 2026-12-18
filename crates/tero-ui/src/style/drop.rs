//! Drop zones of [`crate::drag::target`].
use crate::theme::Theme;
use iced::Color;

/// Colours of a lit drop zone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// Fill of the lit area.
    pub zone: Color,
    pub zone_border: Color,
    /// Insertion line between items in a row.
    pub marker: Color,
    /// The hint pill ("Split right").
    pub label_background: Color,
    pub label_text: Color,
}

pub fn style(theme: &Theme) -> Style {
    let a = theme.colors.accent;
    Style {
        zone: a.soft,
        zone_border: a.solid,
        marker: a.solid,
        label_background: a.solid,
        label_text: a.on_solid,
    }
}

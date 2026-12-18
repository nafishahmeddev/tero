//! The window chrome: the band at the top with the safe, SFTP and session
//! tabs. It is a zone of its own above the screen in Day and in Night;
//! while a session is in front it is derived from that session's terminal
//! scheme instead (see [`super::tint`]).
use super::ColorExt;
use super::brand;
use super::palette::hex;
use iced::Color;

/// Colours of the chrome band and the tabs on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Chrome {
    pub bg: Color,
    /// A tab at rest, under the pointer, and in front.
    pub tab: Color,
    pub tab_hover: Color,
    pub tab_active: Color,
    pub text: Color,
    pub text_muted: Color,
    /// Separators between tab groups.
    pub divider: Color,
    /// A session tab in front: accent text on a soft accent fill.
    pub accent: Color,
    pub accent_soft: Color,
}

impl Chrome {
    /// Chrome in Day: a light ink band one step below the window
    /// (the Day ramp's `surface_3`), ink text, the Day accent.
    /// The tab in front is raised as a card is, to the Day card white.
    pub fn day() -> Self {
        Self {
            tab_active: hex(0xFEFEFF),
            ..Self::from_base(hex(0xE4E7F1), hex(0x14182A), brand::ACTIVE.solid(false))
        }
    }

    /// Chrome in Night: a step above the canvas, below the sidebar.
    pub fn night() -> Self {
        Self::from_base(hex(0x0C1125), hex(0xECEEF6), brand::ACTIVE.solid(true))
    }

    /// Chrome on background `bg` with text `fg` and `accent` for the session
    /// tab in front. Every other role is `fg` laid over `bg` at a fixed
    /// strength, so any pair stays coherent. Text is pushed toward white or
    /// black where `fg` alone would read poorly.
    pub fn from_base(bg: Color, fg: Color, accent: Color) -> Self {
        let tab_active = bg.mix(fg, TAB_ACTIVE);
        let text = legible(fg, tab_active, TEXT_CONTRAST);
        Self {
            bg,
            tab: bg.mix(fg, TAB),
            tab_hover: bg.mix(fg, TAB_HOVER),
            tab_active,
            text,
            text_muted: legible(bg.mix(text, MUTED), bg, MUTED_CONTRAST),
            divider: bg.mix(fg, DIVIDER),
            accent: legible(accent, bg.mix(accent, ACCENT_SOFT), TEXT_CONTRAST),
            accent_soft: bg.mix(accent, ACCENT_SOFT),
        }
    }
}

/// Strength of the accent in the fill of the session tab in front.
pub(crate) const ACCENT_SOFT: f32 = 0.15;
/// Strength of the text colour in each role.
const TAB: f32 = 0.08;
const TAB_HOVER: f32 = 0.13;
const TAB_ACTIVE: f32 = 0.20;
const MUTED: f32 = 0.62;
const DIVIDER: f32 = 0.16;
/// WCAG ratios chrome text keeps: AA for labels, 3:1 for secondary text.
pub(crate) const TEXT_CONTRAST: f32 = 4.5;
pub(crate) const MUTED_CONTRAST: f32 = 3.0;

/// `fg`, moved toward white (on dark) or black (on light) in small steps
/// until it reaches `ratio` against `bg`.
pub(crate) fn legible(fg: Color, bg: Color, ratio: f32) -> Color {
    let pole = if is_dark(bg) {
        Color::WHITE
    } else {
        Color::BLACK
    };
    (0..=20)
        .map(|i| fg.mix(pole, i as f32 / 20.0))
        .find(|c| contrast(*c, bg) >= ratio)
        .unwrap_or(pole)
}

/// WCAG relative luminance.
pub fn luminance(c: Color) -> f32 {
    let lin = |v: f32| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
}

/// WCAG contrast ratio, 1 to 21.
pub fn contrast(a: Color, b: Color) -> f32 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

pub(crate) fn is_dark(c: Color) -> bool {
    luminance(c) < 0.18
}

#[cfg(test)]
mod tests {
    use super::*;

    fn readable(c: &Chrome, name: &str) {
        for bg in [c.bg, c.tab_hover, c.tab_active] {
            assert!(contrast(c.text, bg) >= 4.5, "{name}: text on chrome");
        }
        assert!(contrast(c.text_muted, c.bg) >= 3.0, "{name}: muted text");
        assert!(
            contrast(c.tab_active, c.bg) > 1.15,
            "{name}: active tab shows"
        );
    }

    #[test]
    fn legible_only_moves_text_that_needs_it() {
        let white = Color::WHITE;
        assert_eq!(legible(white, hex(0x101010), 4.5), white);
        let dim = legible(hex(0x555555), hex(0x333333), 4.5);
        assert!(contrast(dim, hex(0x333333)) >= 4.5);
    }

    #[test]
    fn ink_chrome_is_readable_in_day_and_night() {
        readable(&Chrome::day(), "day");
        readable(&Chrome::night(), "night");
    }
}

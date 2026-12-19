//! A session's palette, derived from its terminal scheme.
//!
//! While a session is in front the whole window wears its scheme: the
//! chrome and tabs, the side panel, pane frames, headers and the gaps
//! between panes. Every role is the scheme's background moved toward its
//! pole (white on a dark scheme, black on a light one) by a fixed step, so
//! the interface reads as a thin layer over the terminal and keeps the
//! scheme's hue. Text is the same pole at tiered strengths, held to WCAG
//! contrast. The accent is the scheme's own (its cursor colour) when that
//! is a clear colour, otherwise the brand's. Flat: no shadows anywhere.
use super::chrome::{ACCENT_SOFT, MUTED_CONTRAST, TEXT_CONTRAST, contrast, is_dark, legible};
use super::palette::{Colors, TerminalColors, ToneColors};
use super::{Chrome, ColorExt};
use iced::Color;

/// The three colours every role is made from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tint {
    pub bg: Color,
    /// White on a dark scheme, black on a light one.
    pub pole: Color,
    pub accent: Color,
}

impl Tint {
    /// The tint of terminal colours `t`; `brand` is the accent when the
    /// scheme has no clear colour of its own.
    pub fn of(t: &TerminalColors, brand: Color) -> Self {
        let bg = t.background;
        Self {
            bg,
            pole: if is_dark(bg) {
                Color::WHITE
            } else {
                Color::BLACK
            },
            accent: scheme_accent(t).unwrap_or(brand),
        }
    }

    pub fn is_dark(&self) -> bool {
        is_dark(self.bg)
    }

    /// The background moved `k` of the way to the pole.
    fn step(&self, k: f32) -> Color {
        self.bg.mix(self.pole, k)
    }

    /// The pole at alpha `a`: a hairline that keeps the hue under it.
    fn line(&self, a: f32) -> Color {
        Color { a, ..self.pole }
    }

    /// Text at strength `k`, held to `ratio` against `on`.
    fn text(&self, k: f32, on: Color, ratio: f32) -> Color {
        legible(self.step(k), on, ratio)
    }

    /// The interface colours: `base` gives the states' colours and the scrim.
    /// Every role is named: none may fall through to the app's own.
    pub fn colors(&self, base: &Colors) -> Colors {
        let surface = SURFACE.map(|k| self.step(k));
        let text = self.text(TEXT, surface[3], TEXT_CONTRAST);
        let accent = legible(self.accent, self.bg, ACCENT_CONTRAST);
        Colors {
            bg: self.bg,
            sunken: self.bg,
            surface_1: surface[0],
            surface_2: surface[1],
            surface_3: surface[2],
            surface_4: surface[3],
            border_subtle: self.line(LINE[0]),
            border: self.line(LINE[1]),
            border_strong: self.line(LINE[2]),
            text,
            text_secondary: self.text(SECONDARY, surface[1], TEXT_CONTRAST),
            text_muted: self.text(MUTED, surface[0], MUTED_CONTRAST),
            text_disabled: self.step(DISABLED),
            accent: ToneColors {
                solid: accent,
                soft: self.bg.mix(accent, ACCENT_SOFT),
                on_solid: if is_dark(accent) {
                    Color::WHITE
                } else {
                    Color::BLACK
                },
            },
            accent_hover: accent.mix(self.pole, ACCENT_HOVER),
            accent_pressed: accent.mix(self.pole, ACCENT_PRESSED),
            focus_ring: accent,
            selection: Color {
                a: SELECTION,
                ..accent
            },
            // A state keeps its own colour, made readable on this scheme.
            success: self.tone(base.success, surface[1]),
            warning: self.tone(base.warning, surface[1]),
            danger: self.tone(base.danger, surface[1]),
            info: self.tone(base.info, surface[1]),
            band: surface[1],
            scrim: base.scrim,
            on_brand: base.on_brand,
        }
    }

    fn tone(&self, t: ToneColors, on: Color) -> ToneColors {
        let solid = legible(t.solid, on, ACCENT_CONTRAST);
        if solid == t.solid {
            return t;
        }
        ToneColors {
            solid,
            soft: Color {
                a: t.soft.a,
                ..solid
            },
            on_solid: if is_dark(solid) {
                Color::WHITE
            } else {
                Color::BLACK
            },
        }
    }

    /// The chrome band: the terminal's own background, so the window and
    /// the terminal read as one surface.
    pub fn chrome(&self) -> Chrome {
        let tab_active = self.step(TAB_ACTIVE);
        let text = self.text(TEXT, tab_active, TEXT_CONTRAST);
        let accent_soft = self.bg.mix(self.accent, ACCENT_SOFT);
        Chrome {
            bg: self.bg,
            tab: self.step(TAB),
            tab_hover: self.step(TAB_HOVER),
            tab_active,
            text,
            text_muted: self.text(MUTED, self.step(TAB), MUTED_CONTRAST),
            divider: self.step(DIVIDER),
            accent: legible(self.accent, accent_soft, TEXT_CONTRAST),
            accent_soft,
        }
    }
}

/// The scheme's cursor colour, when it is a clear colour that stands out
/// from the background: many schemes carry their accent there.
fn scheme_accent(t: &TerminalColors) -> Option<Color> {
    let c = t.cursor;
    let chroma = c.r.max(c.g).max(c.b) - c.r.min(c.g).min(c.b);
    (chroma >= ACCENT_CHROMA && contrast(c, t.background) >= ACCENT_CONTRAST).then_some(c)
}

/// Steps toward the pole, an even 2.5 % apart so each layer is one clear
/// step from the next, the top one still a layer of the terminal rather
/// than a colour of its own: the side panel, a resting tab, a selected
/// row, a pressed control.
const SURFACE: [f32; 4] = [0.025, 0.05, 0.075, 0.10];
/// Hairline alphas: subtle, default, strong.
const LINE: [f32; 3] = [0.06, 0.09, 0.14];
/// Text strengths: labels, secondary, muted, disabled.
const TEXT: f32 = 0.88;
const SECONDARY: f32 = 0.66;
const MUTED: f32 = 0.48;
const DISABLED: f32 = 0.30;
/// Chrome steps: a tab at rest, under the pointer, in front; a divider.
const TAB: f32 = 0.05;
const TAB_HOVER: f32 = 0.075;
const TAB_ACTIVE: f32 = 0.10;
const DIVIDER: f32 = 0.09;
/// How colourful a cursor must be to serve as the accent (0..1), and how
/// clearly the accent stands out from the background.
const ACCENT_CHROMA: f32 = 0.30;
const ACCENT_CONTRAST: f32 = 3.0;
const ACCENT_HOVER: f32 = 0.12;
const ACCENT_PRESSED: f32 = 0.22;
const SELECTION: f32 = 0.32;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{brand, schemes};

    fn every_tint() -> impl Iterator<Item = (&'static str, Tint)> {
        schemes::ALL
            .iter()
            .map(|s| (s.name, Tint::of(&s.colors, brand::ACTIVE.solid(true))))
    }

    #[test]
    fn every_role_is_readable_on_every_scheme() {
        for base in [Colors::NIGHT, Colors::DAY] {
            for (name, tint) in every_tint() {
                let c = tint.colors(&base);
                for on in [c.bg, c.surface_1, c.surface_2, c.surface_3, c.surface_4] {
                    assert!(contrast(c.text, on) >= 4.5, "{name}: text");
                }
                assert!(
                    contrast(c.text_secondary, c.surface_2) >= 4.5,
                    "{name}: secondary"
                );
                assert!(contrast(c.text_muted, c.surface_1) >= 3.0, "{name}: muted");
                for tone in [c.accent, c.success, c.warning, c.danger, c.info] {
                    assert!(contrast(tone.solid, c.bg) >= 3.0, "{name}: a tone");
                }
            }
        }
    }

    #[test]
    fn the_chrome_is_readable_on_every_scheme() {
        for (name, tint) in every_tint() {
            let k = tint.chrome();
            for on in [k.bg, k.tab, k.tab_hover, k.tab_active] {
                assert!(contrast(k.text, on) >= 4.5, "{name}: tab text");
            }
            assert!(
                contrast(k.text_muted, k.tab) >= 3.0,
                "{name}: muted tab text"
            );
            assert!(
                contrast(k.accent, k.accent_soft) >= 4.5,
                "{name}: active tab"
            );
        }
    }

    #[test]
    fn surfaces_step_away_from_the_terminal_in_order() {
        for (name, tint) in every_tint() {
            let c = tint.colors(&Colors::NIGHT);
            let steps = [c.bg, c.surface_1, c.surface_2, c.surface_3, c.surface_4];
            for pair in steps.windows(2) {
                assert!(
                    contrast(pair[1], c.bg) > contrast(pair[0], c.bg),
                    "{name}: surfaces out of order"
                );
            }
            // A layer over the terminal, not a different colour.
            assert!(contrast(c.surface_4, c.bg) < 1.4, "{name}: surface too far");
            assert_eq!(tint.chrome().bg, c.bg, "{name}: chrome is the terminal");
        }
    }

    #[test]
    fn the_accent_is_the_cursor_only_when_it_is_a_clear_colour() {
        let brand = brand::ACTIVE.solid(true);
        let mut t = TerminalColors::NIGHT;
        t.cursor = Color::from_rgb(0.0, 0.85, 0.5);
        assert_eq!(Tint::of(&t, brand).accent, t.cursor);
        t.cursor = Color::from_rgb(0.9, 0.9, 0.9);
        assert_eq!(Tint::of(&t, brand).accent, brand);
        t.cursor = t.background;
        assert_eq!(Tint::of(&t, brand).accent, brand);
    }
}

//! Brand colour candidates as full accent ramps (50 to 900, OKLab
//! lightness steps). The app's accent comes from one of them: [`ACTIVE`].
//! Night uses step 400 for the accent, Day step 600; their text colour is
//! whichever of white or ink reads better (WCAG contrast, see
//! docs/research/brand-colors.md).
use super::palette::{Colors, TerminalColors, ToneColors, hex};
use iced::Color;

/// One brand colour as a ramp: `ramp[0]` is 50, `ramp[9]` is 900.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Brand {
    pub name: &'static str,
    /// Why it fits Tero, in one line.
    pub note: &'static str,
    pub ramp: [Color; 10],
    /// Text on the Night accent (step 400).
    pub on_night: Color,
    /// Text on the Day accent (step 600).
    pub on_day: Color,
}

const WHITE: Color = hex(0xFFFFFF);
const INK: Color = hex(0x141624);

pub const COBALT: Brand = Brand {
    name: "Cobalt",
    note: "The current brand blue (kept for comparison).",
    ramp: [
        hex(0xE5F6FF),
        hex(0xCDE9FF),
        hex(0xA9D2FF),
        hex(0x85B6FF),
        hex(0x5C9AFF),
        hex(0x4480F2),
        hex(0x3168D1),
        hex(0x2252AD),
        hex(0x173D87),
        hex(0x0A275F),
    ],
    on_night: INK,
    on_day: WHITE,
};

pub const JADE: Brand = Brand {
    name: "Jade",
    note: "Emerald-teal: calm, trustworthy, reads as 'connected' without being a status colour.",
    ramp: [
        hex(0xE2FCF4),
        hex(0xC4F4E7),
        hex(0x96E3CF),
        hex(0x65CDB5),
        hex(0x36B69C),
        hex(0x009C84),
        hex(0x00836C),
        hex(0x006956),
        hex(0x005041),
        hex(0x00362A),
    ],
    on_night: INK,
    on_day: WHITE,
};

pub const TEAL: Brand = Brand {
    name: "Teal",
    note: "Deep teal: technical and cool, distinct from every blue SSH client.",
    ramp: [
        hex(0xE2FBFE),
        hex(0xC4F2F7),
        hex(0x96DFE8),
        hex(0x65C9D5),
        hex(0x37B1BE),
        hex(0x0698A5),
        hex(0x007F8B),
        hex(0x006670),
        hex(0x004D56),
        hex(0x00333A),
    ],
    on_night: INK,
    on_day: WHITE,
};

pub const INDIGO: Brand = Brand {
    name: "Indigo",
    note: "Indigo-blue: denser and more serious than cobalt, never violet.",
    ramp: [
        hex(0xE8F4FF),
        hex(0xD6E6FF),
        hex(0xB9CDFF),
        hex(0x98B1FF),
        hex(0x7893FF),
        hex(0x5C72FF),
        hex(0x495AE7),
        hex(0x3845BF),
        hex(0x293296),
        hex(0x191E6A),
    ],
    on_night: INK,
    on_day: WHITE,
};

pub const SAPPHIRE: Brand = Brand {
    name: "Sapphire",
    note: "Sapphire: a deeper, ink-dense blue; the safe professional choice.",
    ramp: [
        hex(0xE2F6FF),
        hex(0xCEE9FF),
        hex(0xADD1FF),
        hex(0x86B6FF),
        hex(0x5F99FF),
        hex(0x3B7BFF),
        hex(0x2863E3),
        hex(0x1A4DBC),
        hex(0x103993),
        hex(0x052368),
    ],
    on_night: INK,
    on_day: WHITE,
};

pub const AMBER: Brand = Brand {
    name: "Amber",
    note: "Amber-gold: warm and premium, like a terminal's phosphor glow.",
    ramp: [
        hex(0xFFF3D8),
        hex(0xFFE4B3),
        hex(0xF6CA7C),
        hex(0xE5AD3D),
        hex(0xD09100),
        hex(0xB57900),
        hex(0x9A6200),
        hex(0x7D4C00),
        hex(0x603900),
        hex(0x422400),
    ],
    on_night: INK,
    on_day: WHITE,
};

pub const CORAL: Brand = Brand {
    name: "Coral",
    note: "Signal coral: energetic and distinctive, warm against navy.",
    ramp: [
        hex(0xFFEEE6),
        hex(0xFFDCD1),
        hex(0xFFBCA9),
        hex(0xFF9378),
        hex(0xFD6948),
        hex(0xE04E2D),
        hex(0xC03817),
        hex(0x9D2608),
        hex(0x7A1901),
        hex(0x550A00),
    ],
    on_night: INK,
    on_day: WHITE,
};

/// Every candidate, in the order the study shows them.
pub const CANDIDATES: [Brand; 7] = [COBALT, JADE, TEAL, INDIGO, SAPPHIRE, AMBER, CORAL];

/// The brand the app wears.
pub const ACTIVE: Brand = SAPPHIRE;

const fn alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

impl Brand {
    /// The accent role on a Night (`dark`) or Day background.
    pub const fn accent(&self, dark: bool) -> ToneColors {
        let solid = self.solid(dark);
        ToneColors {
            solid,
            soft: alpha(solid, if dark { 0.15 } else { 0.11 }),
            on_solid: if dark { self.on_night } else { self.on_day },
        }
    }

    /// The accent itself: step 400 on Night, 600 on Day.
    pub const fn solid(&self, dark: bool) -> Color {
        self.ramp[if dark { 4 } else { 6 }]
    }

    /// Hovering lightens on Night and deepens on Day; pressing goes one
    /// step further the other way.
    pub const fn hover(&self, dark: bool) -> Color {
        self.ramp[if dark { 3 } else { 7 }]
    }

    pub const fn pressed(&self, dark: bool) -> Color {
        self.ramp[if dark { 5 } else { 8 }]
    }

    /// The ring around a focused control.
    pub const fn focus(&self, dark: bool) -> Color {
        alpha(self.solid(dark), if dark { 0.55 } else { 0.45 })
    }

    /// Selected text in the interface.
    pub const fn selection(&self, dark: bool) -> Color {
        alpha(self.solid(dark), if dark { 0.30 } else { 0.20 })
    }

    /// Selected text in a terminal (a little lighter: it covers colour).
    pub const fn terminal_selection(&self, dark: bool) -> Color {
        alpha(self.solid(dark), if dark { 0.28 } else { 0.18 })
    }
}

impl Colors {
    /// These colours wearing `brand` as their accent.
    pub const fn branded(self, brand: &Brand, dark: bool) -> Self {
        Self {
            accent: brand.accent(dark),
            accent_hover: brand.hover(dark),
            accent_pressed: brand.pressed(dark),
            focus_ring: brand.focus(dark),
            selection: brand.selection(dark),
            ..self
        }
    }
}

impl TerminalColors {
    /// The cursor and selection in the brand colour.
    pub const fn branded(self, brand: &Brand, dark: bool) -> Self {
        Self {
            cursor: brand.solid(dark),
            selection: brand.terminal_selection(dark),
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(c: Color) -> f32 {
        let lin = |v: f32| {
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
    }

    fn contrast(a: Color, b: Color) -> f32 {
        let (x, y) = (luminance(a), luminance(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn button_text_passes_aa_on_every_candidate() {
        for b in CANDIDATES {
            for dark in [true, false] {
                let a = b.accent(dark);
                let ratio = contrast(a.solid, a.on_solid);
                assert!(ratio >= 4.5, "{} dark={dark}: {ratio:.2}", b.name);
            }
        }
    }

    #[test]
    fn button_text_is_the_better_of_white_and_ink() {
        for b in CANDIDATES {
            for dark in [true, false] {
                let a = b.accent(dark);
                let other = if a.on_solid == WHITE { INK } else { WHITE };
                assert!(
                    contrast(a.solid, a.on_solid) >= contrast(a.solid, other),
                    "{}",
                    b.name
                );
            }
        }
    }

    #[test]
    fn ramps_run_from_light_to_dark() {
        for b in CANDIDATES {
            for w in b.ramp.windows(2) {
                assert!(luminance(w[0]) > luminance(w[1]), "{}", b.name);
            }
        }
    }
}

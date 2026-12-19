use super::brand;
use iced::Color;

pub(crate) const fn hex(rgb: u32) -> Color {
    Color::from_rgb8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

pub(super) const fn hexa(rgb: u32, a: f32) -> Color {
    Color::from_rgba8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, a)
}

/// Colours for one semantic tone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToneColors {
    /// Text, icons, filled buttons.
    pub solid: Color,
    /// Tinted backgrounds (badges, toasts, selected rows).
    pub soft: Color,
    /// Foreground on top of `solid`.
    pub on_solid: Color,
}

/// Semantic colour roles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Colors {
    /// Window background.
    pub bg: Color,
    /// Recessed areas: terminal, code blocks.
    pub sunken: Color,
    /// Elevation steps: sidebar, cards, hover, pressed.
    pub surface_1: Color,
    pub surface_2: Color,
    pub surface_3: Color,
    /// An AI answer between a terminal's lines: set apart from the
    /// terminal in both themes, where `surface_2` is nearly its white.
    pub band: Color,
    pub surface_4: Color,
    pub border_subtle: Color,
    pub border: Color,
    pub border_strong: Color,
    pub text: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub text_disabled: Color,
    pub accent: ToneColors,
    pub accent_hover: Color,
    pub accent_pressed: Color,
    pub success: ToneColors,
    pub warning: ToneColors,
    pub danger: ToneColors,
    pub info: ToneColors,
    pub focus_ring: Color,
    pub selection: Color,
    pub scrim: Color,
    /// Glyphs on brand-colour tiles.
    pub on_brand: Color,
}

impl Colors {
    /// Ink: deep ink-blue layers (OKLCH h 272), a glass edge on every
    /// card. Muted text keeps WCAG AA (4.5:1) on the window and cards.
    pub const NIGHT: Self = Self {
        bg: hex(0x0A0F23),
        sunken: hex(0x080B19),
        surface_1: hex(0x101529),
        surface_2: hex(0x1B2036),
        surface_3: hex(0x232842),
        band: hex(0x1B2036),
        surface_4: hex(0x2C3250),
        border_subtle: hexa(0xA9B4E6, 0.07),
        border: hexa(0xA9B4E6, 0.11),
        border_strong: hexa(0xA9B4E6, 0.18),
        text: hex(0xECEEF6),
        text_secondary: hex(0x9FA2B1),
        text_muted: hex(0x868BA2),
        text_disabled: hex(0x474B63),
        accent: brand::ACTIVE.accent(true),
        accent_hover: brand::ACTIVE.hover(true),
        accent_pressed: brand::ACTIVE.pressed(true),
        success: ToneColors {
            solid: hex(0x3DD68C),
            soft: hexa(0x3DD68C, 0.13),
            on_solid: hex(0x05170E),
        },
        warning: ToneColors {
            solid: hex(0xF5B84A),
            soft: hexa(0xF5B84A, 0.13),
            on_solid: hex(0x1F1503),
        },
        danger: ToneColors {
            solid: hex(0xF2607A),
            soft: hexa(0xF2607A, 0.13),
            on_solid: hex(0xFFFFFF),
        },
        info: ToneColors {
            solid: hex(0x3CC6D8),
            soft: hexa(0x3CC6D8, 0.13),
            on_solid: hex(0x03181C),
        },
        focus_ring: brand::ACTIVE.focus(true),
        selection: brand::ACTIVE.selection(true),
        scrim: hexa(0x020306, 0.62),
        on_brand: hex(0xFFFFFF),
    };

    /// Ink, light: the same ink hue as Night (OKLCH h 272) at low
    /// chroma, so both modes read as one family. Text in three
    /// strengths, each at least WCAG AA (4.5:1) on the window and cards.
    pub const DAY: Self = Self {
        bg: hex(0xEFF1F8),
        sunken: hex(0xFCFCFE),
        surface_1: hex(0xF6F7FB),
        surface_2: hex(0xFEFEFF),
        surface_3: hex(0xE4E7F1),
        band: hex(0xEFF1F8),
        surface_4: hex(0xDADEEA),
        border_subtle: hex(0xE2E4ED),
        border: hex(0xD2D5E1),
        border_strong: hex(0xB5BAC9),
        text: hex(0x14182A),
        text_secondary: hex(0x4C5265),
        text_muted: hex(0x606578),
        text_disabled: hex(0xACB1BE),
        accent: brand::ACTIVE.accent(false),
        accent_hover: brand::ACTIVE.hover(false),
        accent_pressed: brand::ACTIVE.pressed(false),
        success: ToneColors {
            solid: hex(0x14A162),
            soft: hexa(0x14A162, 0.11),
            on_solid: hex(0xFFFFFF),
        },
        warning: ToneColors {
            solid: hex(0xC7820E),
            soft: hexa(0xE79A16, 0.14),
            on_solid: hex(0xFFFFFF),
        },
        danger: ToneColors {
            solid: hex(0xDC3553),
            soft: hexa(0xDC3553, 0.10),
            on_solid: hex(0xFFFFFF),
        },
        info: ToneColors {
            solid: hex(0x0E8FA6),
            soft: hexa(0x0E8FA6, 0.10),
            on_solid: hex(0xFFFFFF),
        },
        focus_ring: brand::ACTIVE.focus(false),
        selection: brand::ACTIVE.selection(false),
        scrim: hexa(0x0A0E19, 0.38),
        on_brand: hex(0xFFFFFF),
    };
}

/// The 16 ANSI colours plus terminal chrome, used by the terminal view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TerminalColors {
    pub background: Color,
    pub foreground: Color,
    pub cursor: Color,
    pub selection: Color,
    /// black, red, green, yellow, blue, magenta, cyan, white, then brights.
    pub ansi: [Color; 16],
}

impl TerminalColors {
    pub const NIGHT: Self = Self {
        background: hex(0x08090D),
        foreground: hex(0xDCE0EA),
        cursor: brand::ACTIVE.solid(true),
        selection: brand::ACTIVE.terminal_selection(true),
        ansi: [
            hex(0x1C212C),
            hex(0xF2607A),
            hex(0x3DD68C),
            hex(0xF5B84A),
            hex(0x6E9BFF),
            hex(0xB58CFF),
            hex(0x4FD1D9),
            hex(0xC9CEDB),
            hex(0x4A5163),
            hex(0xFF7D93),
            hex(0x6BE8A9),
            hex(0xFFCF73),
            hex(0x93B5FF),
            hex(0xCBA9FF),
            hex(0x7DE3E9),
            hex(0xFFFFFF),
        ],
    };

    pub const DAY: Self = Self {
        background: hex(0xFBFBFC),
        foreground: hex(0x1B1F29),
        cursor: brand::ACTIVE.solid(false),
        selection: brand::ACTIVE.terminal_selection(false),
        ansi: [
            hex(0x1B1F29),
            hex(0xD02F4C),
            hex(0x13965A),
            hex(0xB27408),
            hex(0x2F62D6),
            hex(0x8546D6),
            hex(0x0E8C94),
            hex(0xC4C8D2),
            hex(0x5A6174),
            hex(0xE5475F),
            hex(0x1BAE6C),
            hex(0xCF8A12),
            hex(0x4A7CF0),
            hex(0x9C5EEB),
            hex(0x17A3AB),
            hex(0xE6E8ED),
        ],
    };
}

/// Everything a terminal needs to draw text: font, size, spacing, colours.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TerminalStyle {
    pub font: iced::Font,
    pub bold: iced::Font,
    /// Font size in logical pixels.
    pub size: f32,
    /// Line height as a factor of `size`.
    pub line_height: f32,
    pub colors: TerminalColors,
}

impl TerminalStyle {
    /// The bundled font at the default size, in `colors`.
    pub fn new(colors: TerminalColors) -> Self {
        Self {
            font: crate::fonts::MONO,
            bold: crate::fonts::MONO_BOLD_FONT,
            size: crate::tokens::text::MONO,
            line_height: crate::tokens::text::TERMINAL_LINE_HEIGHT,
            colors,
        }
    }

    /// The same style set in another font (regular and bold).
    pub fn with_fonts(self, font: iced::Font, bold: iced::Font) -> Self {
        Self { font, bold, ..self }
    }
}

impl Default for TerminalStyle {
    fn default() -> Self {
        Self::new(TerminalColors::NIGHT)
    }
}

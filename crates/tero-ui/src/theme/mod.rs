//! The Tero [`Theme`]: semantic colours for dark and light mode.
//!
//! Widgets never use raw hex values; they ask the theme for a semantic role
//! (`surface_2`, `text_muted`, `accent_soft`...). Swapping themes therefore
//! re-skins the whole app.

pub mod ai;
pub mod brand;
mod chrome;
mod palette;
pub mod schemes;
mod tint;

/// A colour from a 0xRRGGBB literal (brand colours in tables).
pub const fn rgb(value: u32) -> iced::Color {
    palette::hex(value)
}

pub use brand::Brand;
pub use chrome::{Chrome, contrast, luminance};
pub use palette::{Colors, TerminalColors, TerminalStyle, ToneColors};
pub use schemes::Scheme;
pub use tint::Tint;

use iced::Color;
use iced::theme::{self, Mode};

/// Semantic intent shared by badges, toasts, status dots and buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Tone {
    #[default]
    Neutral,
    Accent,
    Success,
    Warning,
    Danger,
    Info,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub name: &'static str,
    pub mode: Mode,
    pub colors: Colors,
    pub terminal: TerminalColors,
    /// The band at the top of the window.
    pub chrome: Chrome,
}

impl Theme {
    /// Ink, Tero's look, in Night (`dark`) or Day.
    pub fn new(dark: bool) -> Self {
        let colors = if dark { Colors::NIGHT } else { Colors::DAY };
        let terminal = if dark {
            TerminalColors::NIGHT
        } else {
            TerminalColors::DAY
        };
        Self {
            name: if dark { "Tero Night" } else { "Tero Day" },
            mode: if dark { Mode::Dark } else { Mode::Light },
            terminal: TerminalColors {
                background: colors.sunken,
                ..terminal
            },
            colors,
            chrome: if dark { Chrome::night() } else { Chrome::day() },
        }
    }

    /// This theme worn by a session in `terminal`'s colours: the chrome,
    /// panels, frames and text all derive from the scheme ([`Tint`]).
    pub fn for_session(&self, terminal: &TerminalColors) -> Self {
        let tint = Tint::of(terminal, self.colors.accent.solid);
        Self {
            mode: if tint.is_dark() {
                Mode::Dark
            } else {
                Mode::Light
            },
            colors: tint.colors(&self.colors),
            terminal: *terminal,
            chrome: tint.chrome(),
            ..self.clone()
        }
    }

    pub fn night() -> Self {
        Self::new(true)
    }

    pub fn day() -> Self {
        Self::new(false)
    }

    /// This theme wearing another brand colour (the brand study).
    pub fn with_brand(&self, b: &brand::Brand) -> Self {
        let dark = self.is_dark();
        Self {
            colors: self.colors.branded(b, dark),
            terminal: self.terminal.branded(b, dark),
            ..self.clone()
        }
    }

    pub const ALL: [fn() -> Theme; 2] = [Theme::night, Theme::day];

    pub fn is_dark(&self) -> bool {
        self.mode == Mode::Dark
    }

    /// The AI layer's colours (only AI surfaces wear them).
    pub fn ai(&self) -> ai::AiColors {
        ai::AiColors::new(self.colors.accent.solid, self.is_dark())
    }

    /// Solid, soft-background and on-colour for a [`Tone`].
    pub fn tone(&self, tone: Tone) -> ToneColors {
        let c = &self.colors;
        match tone {
            Tone::Neutral => ToneColors {
                solid: c.text_secondary,
                soft: c.surface_3,
                on_solid: c.bg,
            },
            Tone::Accent => c.accent,
            Tone::Success => c.success,
            Tone::Warning => c.warning,
            Tone::Danger => c.danger,
            Tone::Info => c.info,
        }
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::night()
    }
}

impl theme::Base for Theme {
    fn default(preference: Mode) -> Self {
        match preference {
            Mode::Light => Self::day(),
            Mode::Dark | Mode::None => Self::night(),
        }
    }

    fn mode(&self) -> Mode {
        self.mode
    }

    fn base(&self) -> theme::Style {
        theme::Style {
            background_color: self.colors.bg,
            text_color: self.colors.text,
        }
    }

    fn palette(&self) -> Option<theme::Palette> {
        Some(theme::Palette {
            background: self.colors.bg,
            text: self.colors.text,
            primary: self.colors.accent.solid,
            success: self.colors.success.solid,
            warning: self.colors.warning.solid,
            danger: self.colors.danger.solid,
        })
    }

    fn name(&self) -> &str {
        self.name
    }
}

/// Small colour helpers used by the style layer.
pub(crate) trait ColorExt {
    fn alpha(self, a: f32) -> Color;
    /// Mix toward `other` by `t` (0 = self, 1 = other).
    fn mix(self, other: Color, t: f32) -> Color;
}

impl ColorExt for Color {
    fn alpha(self, a: f32) -> Color {
        Color { a, ..self }
    }

    fn mix(self, o: Color, t: f32) -> Color {
        Color {
            r: self.r + (o.r - self.r) * t,
            g: self.g + (o.g - self.g) * t,
            b: self.b + (o.b - self.b) * t,
            a: self.a + (o.a - self.a) * t,
        }
    }
}

/// `content` drawn wholly in `theme`: its styles and its default text
/// colour, so nothing inside falls back to the colours around it (a pane
/// in its own scheme beside panes in others).
pub fn wear<'a, M: 'a>(
    theme: Theme,
    content: impl Into<crate::Element<'a, M>>,
) -> crate::Element<'a, M> {
    iced::widget::themer(Some(theme), content)
        .text_color(|t: &Theme| t.colors.text)
        .into()
}

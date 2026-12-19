//! The colours of what stands between a terminal's lines (AI's questions,
//! answers and commands). They belong to the terminal, so every role is
//! made from its scheme and none from the app's theme: surfaces are its
//! background moved toward its foreground, text is its foreground, states
//! and code are its sixteen colours. Where a scheme's own colour can't be
//! read there, its lightness moves until it can (WCAG AA, 4.5:1) and its
//! hue stays.
use super::chrome::{TEXT_CONTRAST, contrast, is_dark, legible};
use super::palette::{Colors, TerminalColors, ToneColors};
use super::{ColorExt, Theme};
use iced::Color;
use iced::theme::Mode;

/// How far each surface is from the background toward the foreground:
/// the band an answer sits on, then a control on it at rest, under the
/// pointer and pressed. A well in the band is the background itself.
const BAND: f32 = 0.06;
const CONTROL: [f32; 3] = [0.10, 0.13, 0.17];
/// Hairlines, as alphas of the foreground: subtle, default, strong.
const LINE: [f32; 3] = [0.10, 0.15, 0.22];
/// Text strengths below the foreground itself.
const SECONDARY: f32 = 0.78;
const MUTED: f32 = 0.60;
const DISABLED: f32 = 0.35;
/// How much of a state's colour its soft fill holds.
const SOFT: f32 = 0.14;
const HOVER: f32 = 0.12;
const PRESSED: f32 = 0.22;
const SELECTION: f32 = 0.32;
/// A colour less colourful than this (0..1) is a grey and says nothing.
const CHROMA: f32 = 0.06;

/// The scheme's colours by name, of its sixteen.
const RED: usize = 1;
const GREEN: usize = 2;
const YELLOW: usize = 3;
const BLUE: usize = 4;
const CYAN: usize = 6;

fn chroma(c: Color) -> f32 {
    c.r.max(c.g).max(c.b) - c.r.min(c.g).min(c.b)
}

/// Black or white, whichever is read more easily on `c`.
fn on(c: Color) -> Color {
    if contrast(Color::WHITE, c) >= contrast(Color::BLACK, c) {
        Color::WHITE
    } else {
        Color::BLACK
    }
}

/// `c` made readable on every one of `backs`.
fn readable(c: Color, backs: &[Color]) -> Color {
    let hardest = |c: Color| {
        backs
            .iter()
            .copied()
            .min_by(|a, b| contrast(c, *a).total_cmp(&contrast(c, *b)))
    };
    // Moving it can change which is hardest, once.
    (0..2).fold(c, |c, _| {
        hardest(c).map_or(c, |back| legible(c, back, TEXT_CONTRAST))
    })
}

/// The scheme's colour at `i` (or its bright one), when it is a colour;
/// else `or`.
fn named(t: &TerminalColors, i: usize, or: Color) -> Color {
    [t.ansi[i], t.ansi[i + 8]]
        .into_iter()
        .find(|c| chroma(*c) >= CHROMA)
        .unwrap_or(or)
}

fn colors(t: &TerminalColors, base: &Colors, accent: Color) -> Colors {
    let (bg, fg) = (t.background, t.foreground);
    let step = |k: f32| bg.mix(fg, k);
    let line = |a: f32| fg.alpha(a);
    let band = step(BAND);
    let [rest, hover, pressed] = CONTROL.map(step);
    let text = |k: f32, backs: &[Color]| readable(step(k), backs);
    let tone = |c: Color| {
        // Its soft fill stands on the band and in a well.
        let soft = band.mix(c, SOFT);
        let solid = readable(c, &[bg, band, soft]);
        ToneColors {
            solid,
            soft,
            on_solid: on(solid),
        }
    };
    let accent = tone(accent);
    Colors {
        bg,
        sunken: bg,
        band,
        surface_1: band,
        surface_2: rest,
        surface_3: hover,
        surface_4: pressed,
        border_subtle: line(LINE[0]),
        border: line(LINE[1]),
        border_strong: line(LINE[2]),
        text: text(1.0, &[bg, pressed]),
        text_secondary: text(SECONDARY, &[bg, pressed]),
        text_muted: text(MUTED, &[bg, band]),
        text_disabled: step(DISABLED),
        accent,
        accent_hover: accent.solid.mix(fg, HOVER),
        accent_pressed: accent.solid.mix(fg, PRESSED),
        success: tone(named(t, GREEN, base.success.solid)),
        warning: tone(named(t, YELLOW, base.warning.solid)),
        danger: tone(named(t, RED, base.danger.solid)),
        info: tone(named(t, CYAN, base.info.solid)),
        focus_ring: accent.solid,
        selection: accent.solid.alpha(SELECTION),
        scrim: base.scrim,
        on_brand: base.on_brand,
    }
}

impl Theme {
    /// This theme between the lines of a terminal in `t`'s colours. The
    /// accent is the one the pane around it wears (the scheme's cursor)
    /// or, when that is no colour, the scheme's blue.
    pub fn in_terminal(&self, t: &TerminalColors) -> Self {
        // For a scheme with no colours at all: those that suit its
        // lightness, whatever the app around it wears.
        let spare = if is_dark(t.background) {
            &Colors::NIGHT
        } else {
            &Colors::DAY
        };
        let pane = super::tint::Tint::of(t, named(t, BLUE, spare.accent.solid));
        let colors = colors(t, spare, pane.accent);
        let backs = [colors.bg, colors.band, colors.surface_3];
        Self {
            mode: if pane.is_dark() {
                Mode::Dark
            } else {
                Mode::Light
            },
            terminal: TerminalColors {
                foreground: colors.text,
                ansi: t.ansi.map(|c| readable(c, &backs)),
                ..*t
            },
            chrome: pane.chrome(),
            colors,
            ..self.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::schemes;

    /// Every scheme that comes with Tero, and the app's own two, each
    /// inside Night and inside Day.
    fn every() -> Vec<(String, TerminalColors, Theme)> {
        let apps = [Theme::night(), Theme::day()];
        let mut all = Vec::new();
        for app in &apps {
            for s in schemes::ALL {
                let name = format!("{} in {}", s.name, app.name);
                all.push((name, s.colors, app.in_terminal(&s.colors)));
            }
            for own in &apps {
                let name = format!("{} in {}", own.name, app.name);
                all.push((name, own.terminal, app.in_terminal(&own.terminal)));
            }
        }
        all
    }

    #[test]
    fn all_text_is_readable_in_every_scheme() {
        let all = every();
        assert!(all.len() >= 40, "{}", all.len());
        for (name, _, t) in &all {
            let c = &t.colors;
            let held = |what: &str, text: Color, backs: &[Color]| {
                for b in backs {
                    let is = contrast(text, *b);
                    assert!(is >= TEXT_CONTRAST, "{name}: {what} {is:.2}");
                }
            };
            let controls = [c.surface_2, c.surface_3, c.surface_4];
            held("text", c.text, &[c.bg, c.band]);
            held("text on a control", c.text, &controls);
            held("secondary", c.text_secondary, &[c.bg, c.band]);
            held("secondary on a control", c.text_secondary, &controls);
            held("muted", c.text_muted, &[c.bg, c.band]);
            for (what, tone) in [
                ("accent", c.accent),
                ("success", c.success),
                ("warning", c.warning),
                ("danger", c.danger),
                ("info", c.info),
            ] {
                held(what, tone.solid, &[c.bg, c.band, tone.soft]);
                held(what, tone.on_solid, &[tone.solid]);
            }
            for (i, code) in t.terminal.ansi.iter().enumerate() {
                held(&format!("code colour {i}"), *code, &[c.bg, c.band]);
            }
        }
    }

    #[test]
    fn nothing_of_the_apps_own_theme_shows_through() {
        for s in schemes::ALL {
            let in_night = Theme::night().in_terminal(&s.colors).colors;
            let in_day = Theme::day().in_terminal(&s.colors).colors;
            assert!(in_night == in_day, "{}", s.name);
        }
    }

    #[test]
    fn the_band_is_a_shade_of_the_terminal_and_can_be_seen() {
        for (name, scheme, t) in every() {
            let is = contrast(t.colors.band, scheme.background);
            assert!((1.04..1.5).contains(&is), "{name}: {is:.2}");
            assert_eq!(t.colors.sunken, scheme.background, "{name}");
        }
    }

    #[test]
    fn a_state_keeps_the_schemes_own_colour_when_it_can_be_read() {
        let s = schemes::ALL.iter().find(|s| {
            let c = Theme::night().in_terminal(&s.colors).colors;
            contrast(s.colors.ansi[RED], c.danger.soft) >= TEXT_CONTRAST
                && contrast(s.colors.ansi[RED], c.band) >= TEXT_CONTRAST
                && contrast(s.colors.ansi[RED], c.bg) >= TEXT_CONTRAST
        });
        let s = s.expect("a scheme with a readable red");
        let c = Theme::night().in_terminal(&s.colors).colors;
        assert_eq!(c.danger.solid, s.colors.ansi[RED], "{}", s.name);
    }
}

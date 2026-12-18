//! The AI layer's colours. Only AI surfaces wear them (the prompt bar,
//! the assistant's mark, its answers); the rest of Tero stays flat
//! (docs/design-system.md, "AI layer").
//!
//! The layer runs from Sapphire, Tero's accent, to Iris, one cool violet
//! step round the hue wheel (OKLCH h 272 → 295). Two neighbouring hues
//! read as one light source instead of a second accent, and Iris sits on
//! the same ink hue family the surfaces are made of.
use super::palette::hex;
use iced::Color;

/// Iris, the far end of the AI gradient: Night uses its 300 step, Day its
/// 600, so each end has the same weight against the background as the
/// Sapphire end.
pub const IRIS_NIGHT: Color = hex(0xA996FF);
pub const IRIS_DAY: Color = hex(0x7458E8);

/// Which way the AI layer is drawn. Two directions are under review;
/// the one not chosen is removed with its tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AiLook {
    /// A Sapphire-to-Iris ring that turns slowly, with a wide soft glow.
    #[default]
    Aurora,
    /// A Sapphire ring with a closer, quieter glow.
    Halo,
}

/// The colours of the AI layer in one mode.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AiColors {
    /// The gradient's Sapphire end (the accent).
    pub start: Color,
    /// The gradient's Iris end.
    pub end: Color,
    /// The glow around an AI surface that is working.
    pub glow: Color,
    /// The ring of an AI surface at rest.
    pub rest: Color,
    /// Text and glyphs on the gradient (the assistant's mark).
    pub on_gradient: Color,
}

impl AiColors {
    pub fn new(accent: Color, dark: bool) -> Self {
        let end = if dark { IRIS_NIGHT } else { IRIS_DAY };
        Self {
            start: accent,
            end,
            glow: Color {
                a: if dark {
                    crate::tokens::ai::GLOW_ALPHA_NIGHT
                } else {
                    crate::tokens::ai::GLOW_ALPHA_DAY
                },
                ..accent
            },
            rest: Color {
                a: crate::tokens::ai::REST_ALPHA,
                ..accent
            },
            on_gradient: hex(0xFFFFFF),
        }
    }

    /// The gradient's colour at `t` (0 is Sapphire, 1 is Iris).
    pub fn at(&self, t: f32) -> Color {
        mix(self.start, self.end, t)
    }
}

/// Straight mix of two colours, `t` from 0 (`a`) to 1 (`b`).
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

/// Motion: where each effect is at time `t` seconds, as pure functions,
/// so a frame is the same whether drawn live or in a test. Under Reduce
/// Motion the app passes a fixed `t` and asks for no frames.
pub mod motion {
    use crate::tokens::ai;

    /// How far round a looping effect is, 0 to 1.
    pub fn phase(t: f32, cycle: f32) -> f32 {
        (t / cycle).rem_euclid(1.0)
    }

    /// The ring's gradient angle in radians: one slow turn per cycle.
    pub fn ring_angle(t: f32) -> f32 {
        phase(t, ai::RING_CYCLE) * std::f32::consts::TAU
    }

    /// How strong the glow is: it breathes between its rest and full
    /// strength, eased so it lingers at each end.
    pub fn glow(t: f32) -> f32 {
        let p = phase(t, ai::GLOW_CYCLE);
        let wave = 0.5 - 0.5 * (p * std::f32::consts::TAU).cos();
        ai::GLOW_LOW + (1.0 - ai::GLOW_LOW) * wave
    }

    /// The opacity of dot `i` of the three thinking dots: each rises and
    /// falls in turn, a third of a cycle apart.
    pub fn dot(t: f32, i: usize) -> f32 {
        let p = phase(t - i as f32 * ai::DOT_CYCLE / 3.0, ai::DOT_CYCLE);
        let wave = 0.5 - 0.5 * (p * std::f32::consts::TAU).cos();
        ai::DOT_LOW + (1.0 - ai::DOT_LOW) * wave
    }

    /// How lit letter `i` of `n` is as the shimmer passes: a soft band of
    /// light runs left to right once per cycle, then rests off the end.
    pub fn shimmer(t: f32, i: usize, n: usize) -> f32 {
        if n == 0 {
            return 0.0;
        }
        // The band travels from before the first letter to past the last.
        let span = n as f32 + 2.0 * ai::SHIMMER_BAND;
        let at = phase(t, ai::SHIMMER_CYCLE) * span - ai::SHIMMER_BAND;
        let d = (i as f32 + 0.5 - at).abs() / ai::SHIMMER_BAND;
        (1.0 - d).clamp(0.0, 1.0)
    }

    /// The opacity of a streamed character `age` seconds after it
    /// arrived: it fades in, then stays.
    pub fn arrival(age: f32) -> f32 {
        (age / ai::FADE_IN).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::motion::*;
    use crate::tokens::ai;

    #[test]
    fn loops_repeat_each_cycle() {
        for t in [0.0, 0.7, 2.3] {
            assert!((ring_angle(t) - ring_angle(t + ai::RING_CYCLE)).abs() < 1e-3);
            assert!((glow(t) - glow(t + ai::GLOW_CYCLE)).abs() < 1e-4);
            assert!((dot(t, 1) - dot(t + ai::DOT_CYCLE, 1)).abs() < 1e-4);
        }
    }

    #[test]
    fn the_glow_never_goes_out() {
        let lows = (0..200).map(|i| glow(i as f32 * 0.05));
        let min = lows.fold(1.0f32, f32::min);
        assert!((ai::GLOW_LOW - 1e-4..ai::GLOW_LOW + 0.01).contains(&min));
        assert!((glow(ai::GLOW_CYCLE / 2.0) - 1.0).abs() < 1e-4);
    }

    #[test]
    fn the_dots_take_turns() {
        // When the first is brightest, the other two are not.
        let t = ai::DOT_CYCLE / 2.0;
        assert!(dot(t, 0) > dot(t, 1) && dot(t, 0) > dot(t, 2));
        for i in 0..3 {
            for k in 0..50 {
                let v = dot(k as f32 * 0.03, i);
                assert!((ai::DOT_LOW - 1e-4..=1.0 + 1e-4).contains(&v));
            }
        }
    }

    #[test]
    fn the_shimmer_crosses_every_letter_once() {
        let n = 11;
        let steps = 400;
        for i in 0..n {
            let lit = (0..steps)
                .map(|k| shimmer(k as f32 * ai::SHIMMER_CYCLE / steps as f32, i, n))
                .fold(0.0f32, f32::max);
            assert!(lit > 0.9, "letter {i} never lit");
        }
        // At the start of a cycle the band is off the text.
        assert_eq!(shimmer(0.0, n - 1, n), 0.0);
        assert_eq!(shimmer(0.0, 0, 0), 0.0);
    }

    #[test]
    fn streamed_text_fades_in_then_stays() {
        assert_eq!(arrival(0.0), 0.0);
        assert!((arrival(ai::FADE_IN / 2.0) - 0.5).abs() < 1e-4);
        assert_eq!(arrival(ai::FADE_IN * 10.0), 1.0);
    }

    #[test]
    fn the_gradient_runs_from_the_accent() {
        let c = super::AiColors::new(crate::theme::brand::ACTIVE.solid(true), true);
        assert_eq!(c.at(0.0), c.start);
        assert_eq!(c.at(1.0), c.end);
    }
}

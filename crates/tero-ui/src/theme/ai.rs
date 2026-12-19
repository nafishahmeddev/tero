//! The AI layer's motion. AI surfaces use the accent and the surfaces
//! every other screen uses; what sets them apart is the sparkle mark,
//! the line that joins a conversation, a shimmer over "Thinking" while
//! the model works, and text that fades in as it streams (docs/design-system.md, "AI
//! layer").
use iced::Color;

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
}

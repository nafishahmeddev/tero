//! The AI layer's motion. AI surfaces use the accent and the surfaces
//! every other screen uses; what sets them apart is the sparkle mark, a
//! thin progress line while the model works, a shimmer over "Thinking",
//! and text that fades in as it streams (docs/design-system.md, "AI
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

    /// The progress line's lit segment as (start, end), shares of the
    /// track's width: it eases in from the left edge and out at the right
    /// once per cycle, cut where it runs past either edge.
    pub fn progress(t: f32) -> (f32, f32) {
        let p = phase(t, ai::PROGRESS_CYCLE);
        // Ease in and out, so the segment speeds up mid-track.
        let eased = p * p * (3.0 - 2.0 * p);
        let head = eased * (1.0 + ai::PROGRESS_SPAN);
        let tail = head - ai::PROGRESS_SPAN;
        (tail.clamp(0.0, 1.0), head.clamp(0.0, 1.0))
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
    fn the_progress_line_crosses_the_track_each_cycle() {
        for k in 0..200 {
            let t = k as f32 * 0.013;
            let (a, b) = progress(t);
            assert!((0.0..=1.0).contains(&a) && (0.0..=1.0).contains(&b));
            assert!(a <= b);
            assert!(b - a <= ai::PROGRESS_SPAN + 1e-4);
            let (a2, b2) = progress(t + ai::PROGRESS_CYCLE);
            assert!((a - a2).abs() < 1e-3 && (b - b2).abs() < 1e-3);
        }
        // It starts off at the left edge and ends past the right one.
        assert_eq!(progress(0.0), (0.0, 0.0));
        let (end, _) = progress(ai::PROGRESS_CYCLE - 1e-4);
        assert!(end > 0.99);
        // Mid-cycle a whole segment is on the track.
        let (a, b) = progress(ai::PROGRESS_CYCLE / 2.0);
        assert!((b - a - ai::PROGRESS_SPAN).abs() < 1e-3);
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
}

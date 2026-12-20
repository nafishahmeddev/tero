//! A thin line that says how far a program has got, as it reports it,
//! along the top of the pane in front (a tab says it as a number). A track in the faint border colour, filled from the left.
//!
//! "Busy, no amount" sweeps a short segment across; it is drawn by the
//! widget and asks for frames only while it is on screen and motion is
//! not reduced, so nothing else costs a frame.
use crate::{Theme, Tone, tokens};
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad, Renderer as _};
use iced::advanced::widget::Tree;
use iced::advanced::{Clipboard, Shell, Widget, mouse};
use iced::{Element, Length, Rectangle, Renderer, Size, border, window};
use std::sync::OnceLock;
use std::time::Instant;

/// How far a program says it has got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    /// This many percent, 0 to 100.
    Value(u8),
    /// It failed, this far (`None`: no amount said).
    Error(Option<u8>),
    /// Busy, no amount.
    Busy,
    /// Paused, this far.
    Paused(u8),
}

impl Progress {
    /// The share filled, 0 to 1 (`None`: the sweep).
    pub fn share(self) -> Option<f32> {
        let of = |n: u8| f32::from(n.min(100)) / 100.0;
        match self {
            Progress::Value(n) | Progress::Paused(n) => Some(of(n)),
            Progress::Error(n) => Some(n.map_or(1.0, of)),
            Progress::Busy => None,
        }
    }

    /// The percent it says, where it says one: done so far, or paused.
    pub fn number(self) -> Option<u8> {
        match self {
            Progress::Value(n) | Progress::Paused(n) => Some(n.min(100)),
            Progress::Error(_) | Progress::Busy => None,
        }
    }

    pub fn tone(self) -> Tone {
        match self {
            Progress::Value(_) | Progress::Busy => Tone::Accent,
            Progress::Error(_) => Tone::Danger,
            Progress::Paused(_) => Tone::Warning,
        }
    }

    /// What it says: "45 %", "Failed at 80 %", "Busy", "Paused at 20 %".
    pub fn words(self) -> String {
        match self {
            Progress::Value(n) => format!("{} %", n.min(100)),
            Progress::Error(Some(n)) => format!("Failed at {} %", n.min(100)),
            Progress::Error(None) => "Failed".into(),
            Progress::Busy => "Busy".into(),
            Progress::Paused(n) => format!("Paused at {} %", n.min(100)),
        }
    }
}

/// The share of the line the sweep covers.
const SWEEP_SHARE: f32 = 0.3;

/// Where the sweep's segment is, as (start, end) shares of the line, at
/// `beat` (0..1 of one sweep): it enters from the left edge and leaves
/// past the right one.
fn sweep(beat: f32) -> (f32, f32) {
    let head = tokens::motion::ease_out(beat) * (1.0 + SWEEP_SHARE);
    ((head - SWEEP_SHARE).max(0.0), head.min(1.0))
}

fn beat(now: Instant) -> f32 {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    let epoch = *EPOCH.get_or_init(|| now);
    let period = tokens::motion::SWEEP.as_secs_f32();
    (now.saturating_duration_since(epoch).as_secs_f32() % period) / period
}

/// A progress line as wide as its room, `size::PROGRESS_LINE` high.
pub fn progress_line<'a, M: 'a>(progress: Progress) -> iced::Element<'a, M, Theme, Renderer> {
    Element::new(Line { progress })
}

struct Line {
    progress: Progress,
}

impl<M> Widget<M, Theme, Renderer> for Line {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(tokens::size::PROGRESS_LINE))
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.resolve(
            Length::Fill,
            Length::Fixed(tokens::size::PROGRESS_LINE),
            Size::ZERO,
        ))
    }

    fn update(
        &mut self,
        _: &mut Tree,
        event: &iced::Event,
        _: Layout<'_>,
        _: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        _: &Rectangle,
    ) {
        if self.progress == Progress::Busy
            && !tokens::motion::reduced()
            && matches!(
                event,
                iced::Event::Window(window::Event::RedrawRequested(_))
            )
        {
            shell.request_redraw();
        }
    }

    fn draw(
        &self,
        _: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        let b = layout.bounds();
        let radius = border::rounded(b.height / 2.0);
        let bar = |r: &mut Renderer, from: f32, to: f32, color| {
            if to > from {
                r.fill_quad(
                    Quad {
                        bounds: Rectangle {
                            x: b.x + b.width * from,
                            width: b.width * (to - from),
                            ..b
                        },
                        border: radius,
                        ..Quad::default()
                    },
                    color,
                );
            }
        };
        bar(renderer, 0.0, 1.0, theme.colors.border_subtle);
        let fill = theme.tone(self.progress.tone()).solid;
        match self.progress.share() {
            Some(share) => bar(renderer, 0.0, share, fill),
            None => {
                // Under reduced motion the segment rests in the middle.
                let (from, to) = if tokens::motion::reduced() {
                    (0.5 - SWEEP_SHARE / 2.0, 0.5 + SWEEP_SHARE / 2.0)
                } else {
                    sweep(beat(Instant::now()))
                };
                bar(renderer, from, to, fill);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shares_follow_what_the_program_said() {
        assert_eq!(Progress::Value(45).share(), Some(0.45));
        assert_eq!(Progress::Value(250).share(), Some(1.0));
        assert_eq!(Progress::Error(None).share(), Some(1.0));
        assert_eq!(Progress::Error(Some(80)).share(), Some(0.8));
        assert_eq!(Progress::Paused(20).share(), Some(0.2));
        assert_eq!(Progress::Busy.share(), None);
    }

    #[test]
    fn only_amounts_have_a_number() {
        assert_eq!(Progress::Value(64).number(), Some(64));
        assert_eq!(Progress::Paused(120).number(), Some(100));
        assert_eq!(Progress::Busy.number(), None);
        assert_eq!(Progress::Error(Some(80)).number(), None);
    }

    #[test]
    fn tones_and_words() {
        assert_eq!(Progress::Value(1).tone(), Tone::Accent);
        assert_eq!(Progress::Error(None).tone(), Tone::Danger);
        assert_eq!(Progress::Paused(3).tone(), Tone::Warning);
        assert_eq!(Progress::Value(130).words(), "100 %");
        assert_eq!(Progress::Error(Some(80)).words(), "Failed at 80 %");
        assert_eq!(Progress::Paused(20).words(), "Paused at 20 %");
    }

    #[test]
    fn the_sweep_enters_and_leaves() {
        assert_eq!(sweep(0.0), (0.0, 0.0));
        let (from, to) = sweep(1.0);
        assert!((from - 1.0).abs() < 1e-6 && (to - 1.0).abs() < 1e-6);
        let (from, to) = sweep(0.4);
        assert!(from >= 0.0 && to <= 1.0 && to > from);
    }
}

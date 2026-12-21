//! Status dots. A dot says one thing at a glance: nothing (idle, so no
//! dot), working (an amber pulse), live (green with a halo), waiting for
//! you (solid amber with a halo) or failed (red).
//!
//! A session's activity has marks of its own, in the same box: see
//! [`Activity`]. Rings are what is still going on (a command running, a
//! program's progress); dots are what happened.
//!
//! The pulse is drawn by the widget itself and asks for frames only while
//! a pulsing dot is on screen, so an idle window draws nothing.
use crate::{Theme, Tone, tokens};
use iced::advanced::graphics::geometry::Renderer as _;
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad, Renderer as _};
use iced::advanced::widget::Tree;
use iced::advanced::{Clipboard, Shell, Widget, mouse};
use iced::widget::canvas::{Frame, LineCap, Path, Stroke, path::Arc};
use iced::{Element, Length, Point, Radians, Rectangle, Renderer, Size, Vector, border, window};
use std::sync::OnceLock;
use std::time::Instant;

/// What a dot reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Presence {
    /// Nothing to report: no dot is drawn, only its space kept.
    #[default]
    Idle,
    /// Working on it (connecting): pulses.
    Working,
    /// Connected and well.
    Live,
    /// Stopped until you answer (a password, a host key).
    NeedsYou,
    /// Failed or dropped.
    Failed,
}

impl Presence {
    pub fn tone(self) -> Tone {
        match self {
            Presence::Idle => Tone::Neutral,
            Presence::Working | Presence::NeedsYou => Tone::Warning,
            Presence::Live => Tone::Success,
            Presence::Failed => Tone::Danger,
        }
    }

    fn halo(self) -> bool {
        matches!(self, Presence::Live | Presence::NeedsYou)
    }
}

/// What a session in a tab out of sight did, most pressing first. Each
/// has its own words, so the state is never a colour alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    /// A running command looks like it is asking something.
    Waiting,
    /// A command ended with this non-zero code.
    Failed(i32),
    /// The bell rang.
    Rang,
    /// A command ended with 0.
    Done,
    /// Output arrived.
    NewOutput,
    /// A command is running, with the progress its program reports.
    Running(Option<super::Progress>),
}

impl Activity {
    /// Its place among activities: the lowest is the one shown.
    pub fn rank(self) -> u8 {
        match self {
            Activity::Waiting => 0,
            Activity::Failed(_) => 1,
            Activity::Rang => 2,
            Activity::Done => 3,
            Activity::NewOutput => 4,
            Activity::Running(_) => 5,
        }
    }

    /// The most pressing of `all`.
    pub fn first(all: impl IntoIterator<Item = Activity>) -> Option<Activity> {
        all.into_iter().min_by_key(|a| a.rank())
    }

    /// What it says, for tooltips and screen readers.
    pub fn words(self) -> String {
        match self {
            Activity::Waiting => "Waiting for you".into(),
            Activity::Failed(code) => format!("Failed (exit {code})"),
            Activity::Rang => "Rang the bell".into(),
            Activity::Done => "Done".into(),
            Activity::NewOutput => "New output".into(),
            Activity::Running(None | Some(super::Progress::Busy)) => "Running".into(),
            Activity::Running(Some(p @ super::Progress::Value(_))) => {
                format!("Running · {}", p.words())
            }
            Activity::Running(Some(p)) => p.words(),
        }
    }
}

/// The mark for a session's `activity`, in a status dot's box.
pub fn activity<'a, M: 'a>(activity: Activity) -> iced::Element<'a, M, Theme, Renderer> {
    Element::new(Dot {
        kind: Kind::Activity(activity),
    })
}

/// A status dot for `presence`. Keeps the same size in every state, so
/// rows do not shift as a host connects.
pub fn presence<'a, M: 'a>(presence: Presence) -> iced::Element<'a, M, Theme, Renderer> {
    Element::new(Dot {
        kind: Kind::Presence(presence),
    })
}

/// The dot as a badge on a tile's corner: ringed in the card colour so it
/// reads as cut out of the tile. Draws nothing while idle.
pub fn presence_badge<'a, M: 'a>(presence: Presence) -> iced::Element<'a, M, Theme, Renderer> {
    Element::new(Dot {
        kind: Kind::Badge(presence),
    })
}

/// A plain dot in `tone` (legends, tags of a colour), no halo, no motion.
pub fn status_dot<'a, M: 'a>(tone: Tone) -> iced::Element<'a, M, Theme, Renderer> {
    Element::new(Dot {
        kind: Kind::Plain(tone),
    })
}

enum Kind {
    Presence(Presence),
    Badge(Presence),
    Plain(Tone),
    Activity(Activity),
}

struct Dot {
    kind: Kind,
}

/// The box a dot takes: the dot and room for its halo.
fn extent() -> f32 {
    tokens::size::STATUS_DOT + 2.0 * tokens::size::STATUS_RING
}

/// Where the pulse is in its beat, 0..1, from one clock for all dots so
/// every working dot on screen pulses together.
fn beat(now: Instant) -> f32 {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    let epoch = *EPOCH.get_or_init(|| now);
    let period = tokens::motion::PULSE.as_secs_f32();
    (now.saturating_duration_since(epoch).as_secs_f32() % period) / period
}

fn circle(r: &mut Renderer, center: Point, radius: f32, color: iced::Color) {
    r.fill_quad(
        Quad {
            bounds: Rectangle {
                x: center.x - radius,
                y: center.y - radius,
                width: radius * 2.0,
                height: radius * 2.0,
            },
            border: border::rounded(radius),
            ..Quad::default()
        },
        color,
    );
}

impl<M> Widget<M, Theme, Renderer> for Dot {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(extent()), Length::Fixed(extent()))
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _r: &Renderer,
        _limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(Size::new(extent(), extent()))
    }

    fn update(
        &mut self,
        _tree: &mut Tree,
        event: &iced::Event,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        _viewport: &Rectangle,
    ) {
        let moving = match self.kind {
            Kind::Presence(Presence::Working) => true,
            Kind::Activity(Activity::Running(None | Some(super::Progress::Busy))) => {
                !tokens::motion::reduced()
            }
            _ => false,
        };
        if moving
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
        _tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let center = layout.bounds().center();
        let dot = tokens::size::STATUS_DOT / 2.0;
        let ring = tokens::size::STATUS_RING;
        match self.kind {
            Kind::Plain(tone) => circle(renderer, center, dot, theme.tone(tone).solid),
            Kind::Badge(Presence::Idle) => {}
            Kind::Badge(p) => {
                let solid = theme.tone(p.tone()).solid;
                circle(
                    renderer,
                    center,
                    dot + tokens::size::BADGE_CUTOUT,
                    theme.colors.surface_2,
                );
                if p == Presence::Working {
                    let t = tokens::motion::ease_out(beat(Instant::now()));
                    circle(
                        renderer,
                        center,
                        dot + ring * t,
                        solid.scale_alpha((1.0 - t) * 0.45),
                    );
                }
                circle(renderer, center, dot, solid);
            }
            Kind::Activity(a) => {
                let c = &theme.colors;
                match a {
                    Activity::Running(p) => {
                        ring_mark(renderer, theme, layout.bounds(), p);
                    }
                    Activity::NewOutput => circle(renderer, center, dot, c.text_muted),
                    Activity::Waiting => {
                        let solid = theme.tone(Tone::Warning).solid;
                        circle(renderer, center, dot + ring, solid.scale_alpha(0.22));
                        circle(renderer, center, dot, solid);
                    }
                    Activity::Failed(_) => {
                        circle(renderer, center, dot, theme.tone(Tone::Danger).solid)
                    }
                    Activity::Rang => circle(renderer, center, dot, theme.tone(Tone::Accent).solid),
                    Activity::Done => {
                        circle(renderer, center, dot, theme.tone(Tone::Success).solid)
                    }
                }
            }
            Kind::Presence(Presence::Idle) => {}
            Kind::Presence(p @ Presence::Working) => {
                let solid = theme.tone(p.tone()).solid;
                // A ring grows out of the dot and fades.
                let t = tokens::motion::ease_out(beat(Instant::now()));
                let alpha = (1.0 - t) * 0.45;
                circle(renderer, center, dot + ring * t, solid.scale_alpha(alpha));
                circle(renderer, center, dot, solid);
            }
            Kind::Presence(p) => {
                let solid = theme.tone(p.tone()).solid;
                if p.halo() {
                    circle(renderer, center, dot + ring, solid.scale_alpha(0.22));
                }
                circle(renderer, center, dot, solid);
            }
        }
    }
}

/// A ring for a running command: a faint track, and on it either the
/// share its program reports, filled clockwise from the top in the
/// progress's tone, or, with no amount, a quarter turning (resting at
/// the top under reduced motion).
fn ring_mark(
    renderer: &mut Renderer,
    theme: &Theme,
    bounds: Rectangle,
    progress: Option<super::Progress>,
) {
    // The ring fills the dot's box (the dot and its halo's room), so a
    // ring and a dot weigh the same beside each other.
    let width = tokens::size::ACTIVITY_RING;
    let r = extent() / 2.0 - width / 2.0;
    let mut frame = Frame::new(renderer, bounds.size());
    let center = frame.center();
    let stroke = |color| {
        Stroke::default()
            .with_width(width)
            .with_color(color)
            .with_line_cap(LineCap::Round)
    };
    frame.stroke(&Path::circle(center, r), stroke(theme.colors.border));
    let top = -std::f32::consts::FRAC_PI_2;
    let (from, sweep, color) = match progress.and_then(super::Progress::share) {
        Some(share) => {
            let tone = progress.map_or(Tone::Accent, super::Progress::tone);
            (top, share, theme.tone(tone).solid)
        }
        None => {
            let turn = if tokens::motion::reduced() {
                0.0
            } else {
                spin(Instant::now())
            };
            (
                top + turn * std::f32::consts::TAU,
                0.25,
                theme.colors.text_secondary,
            )
        }
    };
    if sweep > 0.0 {
        let arc = Path::new(|b| {
            b.arc(Arc {
                center,
                radius: r,
                start_angle: Radians(from),
                end_angle: Radians(from + sweep * std::f32::consts::TAU),
            })
        });
        frame.stroke(&arc, stroke(color));
    }
    let geometry = frame.into_geometry();
    renderer.with_translation(Vector::new(bounds.x, bounds.y), |r| {
        r.draw_geometry(geometry);
    });
}

/// Where the turning quarter is, 0..1 of a turn, one clock for all.
fn spin(now: Instant) -> f32 {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    let epoch = *EPOCH.get_or_init(|| now);
    let period = tokens::motion::SPIN.as_secs_f32();
    (now.saturating_duration_since(epoch).as_secs_f32() % period) / period
}

/// News on a title-bar button (a newer Tero): a layer over the whole
/// button that draws a dot in `tone` on its icon's top right corner, cut
/// out of the icon by a ring of the button's own face: lit while `lit`,
/// as under the pointer when the pointer is over it, else the title bar.
pub fn note_dot<'a, M: 'a>(tone: Tone, lit: bool) -> iced::Element<'a, M, Theme, Renderer> {
    Element::new(Note { tone, lit })
}

struct Note {
    tone: Tone,
    lit: bool,
}

impl<M> Widget<M, Theme, Renderer> for Note {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, _tree: &mut Tree, _r: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let b = layout.bounds();
        let inset = tokens::space::XS + extent() / 2.0;
        let center = Point::new(b.x + b.width - inset, b.y + inset);
        let k = &theme.chrome;
        let face = if self.lit {
            k.tab_active
        } else if cursor.is_over(b) {
            k.tab_hover
        } else {
            k.bg
        };
        let dot = tokens::size::STATUS_DOT / 2.0;
        circle(renderer, center, dot + tokens::size::BADGE_CUTOUT, face);
        circle(renderer, center, dot, theme.tone(self.tone).solid);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn the_most_pressing_activity_is_shown() {
        use Activity::*;
        assert_eq!(
            Activity::first([Running(None), Done, NewOutput]),
            Some(Done)
        );
        assert_eq!(
            Activity::first([Rang, Failed(2), Running(None)]),
            Some(Failed(2))
        );
        assert_eq!(Activity::first([Failed(1), Waiting]), Some(Waiting));
        assert_eq!(Activity::first([]), None);
        let order = [Waiting, Failed(1), Rang, Done, NewOutput, Running(None)];
        assert!(order.windows(2).all(|w| w[0].rank() < w[1].rank()));
    }

    #[test]
    fn each_activity_has_its_own_words() {
        assert_eq!(Activity::Failed(2).words(), "Failed (exit 2)");
        assert_eq!(Activity::Waiting.words(), "Waiting for you");
        assert_eq!(Activity::Rang.words(), "Rang the bell");
    }

    #[test]
    fn a_running_command_says_its_progress() {
        use super::super::Progress;
        assert_eq!(Activity::Running(None).words(), "Running");
        assert_eq!(Activity::Running(Some(Progress::Busy)).words(), "Running");
        assert_eq!(
            Activity::Running(Some(Progress::Value(64))).words(),
            "Running · 64 %"
        );
        assert_eq!(
            Activity::Running(Some(Progress::Paused(20))).words(),
            "Paused at 20 %"
        );
        assert_eq!(
            Activity::Running(Some(Progress::Error(Some(80)))).words(),
            "Failed at 80 %"
        );
    }

    #[test]
    fn idle_is_quiet_and_working_pulses_amber() {
        assert_eq!(Presence::default(), Presence::Idle);
        assert_eq!(Presence::Working.tone(), Tone::Warning);
        assert!(!Presence::Working.halo());
        assert!(Presence::Live.halo());
    }

    #[test]
    fn the_beat_wraps_each_period() {
        let start = Instant::now();
        let first = beat(start);
        let later = beat(start + tokens::motion::PULSE);
        assert!((first - later).abs() < 1e-3);
        let half = beat(start + tokens::motion::PULSE / 2);
        assert!(half > 0.0 && half < 1.0);
        let _ = Duration::ZERO;
    }

    #[test]
    fn ease_out_lands_softly() {
        assert_eq!(tokens::motion::ease_out(0.0), 0.0);
        assert_eq!(tokens::motion::ease_out(1.0), 1.0);
        assert!(tokens::motion::ease_out(0.5) > 0.5);
    }
}

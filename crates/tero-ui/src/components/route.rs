//! The way to a server, drawn: this computer, each jump host, then the
//! server, joined by a thin line. While a hop is being reached a soft
//! pulse travels its stretch of line (drawn by the line itself, and only
//! while it is on screen and under way); a reached hop is solid, and the
//! stretch that failed turns red.
use super::typography::{self, Type};
use super::{TileSize, quiet_tile, tile};
use crate::style::text::Class as TextClass;
use crate::{Element, Glyph, Theme, Tone, tokens};
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad, Renderer as _};
use iced::advanced::widget::Tree;
use iced::advanced::{Clipboard, Shell, Widget, mouse};
use iced::widget::{column, container, row};
use iced::{Length, Rectangle, Renderer, Size, alignment, border, window};
use std::sync::OnceLock;
use std::time::Instant;

/// Where one hop of the way stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hop {
    Ahead,
    /// Being reached now.
    Now,
    Reached,
    Failed,
}

/// One stop on the way.
pub struct Stop {
    pub glyph: Glyph,
    pub tone: Tone,
    pub label: String,
    pub hop: Hop,
}

/// The way through `stops`, the first being this computer. A stop's hop
/// also colours the stretch of line leading to it.
pub fn route<'a, M: 'a>(stops: Vec<Stop>) -> Element<'a, M> {
    let mut r = row![].align_y(alignment::Vertical::Top);
    for (i, s) in stops.into_iter().enumerate() {
        if i > 0 {
            r = r.push(
                container(Element::new(Link { hop: s.hop }))
                    .height(tokens::size::TILE_MD)
                    .center_y(tokens::size::TILE_MD)
                    .width(Length::Fill),
            );
        }
        let label_class = match s.hop {
            Hop::Ahead => TextClass::Muted,
            Hop::Failed => TextClass::Tone(Tone::Danger),
            _ => TextClass::Secondary,
        };
        let face: Element<'a, M> = match s.hop {
            // Not reached yet: a quiet tile, so the lit ones read as the
            // way covered so far.
            Hop::Ahead => quiet_tile(s.glyph, TileSize::Md),
            _ => tile(s.glyph, s.tone, TileSize::Md),
        };
        r = r.push(
            column![
                face,
                container(typography::fit(s.label, Type::CAPTION, label_class))
                    .width(tokens::layout::ROUTE_LABEL)
                    .center_x(tokens::layout::ROUTE_LABEL),
            ]
            .spacing(tokens::space::XS)
            .align_x(alignment::Horizontal::Center)
            .width(tokens::layout::ROUTE_LABEL),
        );
    }
    r.width(Length::Fill).into()
}

/// The same way in one line, for the foot of a terminal whose connection
/// is away: small tiles joined by short stretches, the names in tooltips.
/// It shows where the way broke (on this computer's side, or past it) and
/// a try under way travelling the stretch it is reaching.
pub fn route_line<'a, M: 'a>(stops: Vec<Stop>) -> Element<'a, M> {
    let mut r = row![].align_y(alignment::Vertical::Center);
    for (i, s) in stops.into_iter().enumerate() {
        if i > 0 {
            r = r.push(
                container(Element::new(Link { hop: s.hop }))
                    .width(tokens::layout::ROUTE_LINE_LINK)
                    .center_y(tokens::size::TILE_XS),
            );
        }
        let face: Element<'a, M> = match s.hop {
            Hop::Ahead => quiet_tile(s.glyph, TileSize::Xs),
            _ => tile(s.glyph, s.tone, TileSize::Xs),
        };
        r = r.push(super::tip(
            face,
            s.label,
            iced::widget::tooltip::Position::Top,
        ));
    }
    // The stops and their stretches join on purpose: one line.
    container(r).id(crate::headless::JOINED).into()
}

/// The stretch of line between two stops.
struct Link {
    hop: Hop,
}

/// Where the travelling pulse is, 0..1, one clock for every line.
fn travel(now: Instant) -> f32 {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    let epoch = *EPOCH.get_or_init(|| now);
    let period = tokens::motion::TRAVEL.as_secs_f32();
    (now.saturating_duration_since(epoch).as_secs_f32() % period) / period
}

impl<M> Widget<M, Theme, Renderer> for Link {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(tokens::size::ROUTE_PULSE * 2.0))
    }

    fn layout(&mut self, _tree: &mut Tree, _r: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.resolve(
            Length::Fill,
            Length::Fixed(tokens::size::ROUTE_PULSE * 2.0),
            Size::ZERO,
        ))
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
        if self.hop == Hop::Now
            && let iced::Event::Window(window::Event::RedrawRequested(_)) = event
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
        let b = layout.bounds();
        let gap = tokens::space::SM;
        let line = tokens::size::ROUTE_LINE;
        let (x0, x1) = (b.x + gap, b.x + b.width - gap);
        if x1 <= x0 {
            return;
        }
        let y = b.center_y();
        let c = &theme.colors;
        let color = match self.hop {
            Hop::Ahead | Hop::Now => c.border,
            Hop::Reached => c.accent.solid,
            Hop::Failed => theme.tone(Tone::Danger).solid,
        };
        renderer.fill_quad(
            Quad {
                bounds: Rectangle {
                    x: x0,
                    y: y - line / 2.0,
                    width: x1 - x0,
                    height: line,
                },
                border: border::rounded(line / 2.0),
                ..Quad::default()
            },
            color,
        );
        if self.hop == Hop::Now {
            // A pulse with a short fading tail runs the stretch.
            let t = tokens::motion::ease_out(travel(Instant::now()));
            let r = tokens::size::ROUTE_PULSE;
            for (k, a) in [(0.0, 1.0), (1.0, 0.45), (2.0, 0.2)] {
                let x = x0 + (x1 - x0) * t - k * r * 1.6;
                if x < x0 {
                    continue;
                }
                let radius = r * (1.0 - k * 0.2);
                renderer.fill_quad(
                    Quad {
                        bounds: Rectangle {
                            x: x - radius,
                            y: y - radius,
                            width: radius * 2.0,
                            height: radius * 2.0,
                        },
                        border: border::rounded(radius),
                        ..Quad::default()
                    },
                    c.accent.solid.scale_alpha(a),
                );
            }
        }
    }
}

impl<'a, M: 'a> From<Link> for Element<'a, M> {
    fn from(l: Link) -> Self {
        Element::new(l)
    }
}

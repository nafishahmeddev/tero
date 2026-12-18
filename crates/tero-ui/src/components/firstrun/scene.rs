//! The pictures of first run: each step's idea drawn from Tero's own
//! parts. Session cards with live-looking prompts (many hosts, one
//! place), the safe that holds them, the hosts found, the two looks, and
//! the session ready to go. Flat: surfaces, hairlines and the theme's
//! colours; no gradients, no shadows.
//!
//! Every scene is laid out on one design box of [`BOX_W`] × [`BOX_H`]
//! units and scaled to fit, so a scene keeps its composition at every
//! size. The drawing is cached and redrawn only when the size, the theme
//! or the scene changes.
use crate::theme::TerminalColors;
use crate::{Element, Theme, fonts, tokens};
use iced::alignment;
use iced::mouse;
use iced::widget::canvas::{self, Cache, Frame, Geometry, LineCap, LineJoin, Path, Stroke, Text};
use iced::{Color, Length, Point, Rectangle, Renderer, Size, border};
use std::cell::RefCell;

/// The design box every scene is drawn on.
pub const BOX_W: f32 = 400.0;
pub const BOX_H: f32 = 240.0;

/// What a scene shows.
#[derive(Debug, Clone, PartialEq)]
pub enum Scene {
    /// Three sessions on three hosts, the front one at its prompt.
    Welcome,
    /// The safe, named, holding the hosts.
    Safe { name: String },
    /// Hosts found on this computer, each ticked or not: (name, address,
    /// ticked).
    Hosts { found: Vec<(String, String, bool)> },
    /// The terminal in Night and in Day.
    Look,
    /// The front session connected, with a tick.
    Ready,
}

/// `scene`, as large as `width` × `height` allows, centred.
pub fn scene<'a, M: 'a>(
    scene: Scene,
    width: impl Into<Length>,
    height: impl Into<Length>,
) -> Element<'a, M> {
    canvas::Canvas::new(Picture { scene })
        .width(width)
        .height(height)
        .into()
}

struct Picture {
    scene: Scene,
}

/// The cache, and what it was drawn for.
#[derive(Default)]
pub struct State {
    cache: Cache,
    drawn_for: RefCell<Option<(Color, Scene)>>,
}

/// Draws in design units: scales and moves every coordinate.
struct Pen<'f> {
    frame: &'f mut Frame,
    k: f32,
    at: Point,
}

impl Pen<'_> {
    fn p(&self, x: f32, y: f32) -> Point {
        Point::new(self.at.x + x * self.k, self.at.y + y * self.k)
    }

    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: impl Into<border::Radius>) -> Path {
        let r: border::Radius = r.into();
        let k = self.k;
        let radius = border::Radius {
            top_left: r.top_left * k,
            top_right: r.top_right * k,
            bottom_right: r.bottom_right * k,
            bottom_left: r.bottom_left * k,
        };
        let at = self.p(x, y);
        Path::new(|b| b.rounded_rectangle(at, Size::new(w * k, h * k), radius))
    }

    fn fill(&mut self, path: &Path, color: Color) {
        self.frame.fill(path, color);
    }

    fn line(&mut self, path: &Path, color: Color, width: f32) {
        self.frame.stroke(
            path,
            Stroke::default()
                .with_color(color)
                .with_width(width * self.k)
                .with_line_cap(LineCap::Round)
                .with_line_join(LineJoin::Round),
        );
    }

    /// A hairline: one pixel whatever the scale.
    fn hair(&mut self, path: &Path, color: Color) {
        self.frame.stroke(
            path,
            Stroke::default()
                .with_color(color)
                .with_width(tokens::firstrun::HAIRLINE),
        );
    }

    fn circle(&mut self, x: f32, y: f32, r: f32) -> Path {
        Path::circle(self.p(x, y), r * self.k)
    }

    fn text(&mut self, x: f32, y: f32, s: &str, size: f32, color: Color, font: iced::Font) {
        self.frame.fill_text(Text {
            content: s.to_string(),
            position: self.p(x, y),
            color,
            size: (size * self.k).into(),
            font,
            align_y: alignment::Vertical::Center,
            ..Text::default()
        });
    }

    fn text_centred(&mut self, x: f32, y: f32, s: &str, size: f32, color: Color, font: iced::Font) {
        self.frame.fill_text(Text {
            content: s.to_string(),
            position: self.p(x, y),
            color,
            size: (size * self.k).into(),
            font,
            align_x: iced::widget::text::Alignment::Center,
            align_y: alignment::Vertical::Center,
            ..Text::default()
        });
    }
}

/// Text sizes inside a scene, in design units.
const LABEL: f32 = 11.0;
const MONO: f32 = 11.0;
const NAME: f32 = 15.0;
/// A session card's head.
const HEAD: f32 = 26.0;
/// Between terminal lines.
const LEAD: f32 = 17.0;

/// One run of terminal text in one colour.
type Run<'s> = (&'s str, Color);

/// A session card: a head with the host's status dot and name, then the
/// terminal. `lines` are runs of text; `bars` draws quiet bars instead,
/// for cards behind. `cursor` puts the accent block after the last line.
#[allow(clippy::too_many_arguments)]
fn session(
    pen: &mut Pen,
    t: &Theme,
    term: &TerminalColors,
    (x, y, w, h): (f32, f32, f32, f32),
    host: &str,
    dot: Color,
    lines: &[&[Run]],
    bars: usize,
    cursor: bool,
) {
    let c = &t.colors;
    let r = tokens::radius::LG;
    let card = pen.rect(x, y, w, h, r);
    pen.fill(&card, c.surface_2);
    let body = pen.rect(
        x,
        y + HEAD,
        w,
        h - HEAD,
        border::Radius {
            top_left: 0.0,
            top_right: 0.0,
            bottom_right: r,
            bottom_left: r,
        },
    );
    pen.fill(&body, term.background);
    let rule = Path::line(pen.p(x, y + HEAD), pen.p(x + w, y + HEAD));
    pen.hair(&rule, c.border);
    pen.hair(&card, c.border);
    let d = pen.circle(x + 14.0, y + HEAD / 2.0, 3.5);
    pen.fill(&d, dot);
    pen.text(
        x + 24.0,
        y + HEAD / 2.0,
        host,
        LABEL,
        c.text_secondary,
        fonts::UI_SEMIBOLD,
    );
    let advance = MONO * tokens::text::MONO_ADVANCE;
    let top = y + HEAD + 16.0;
    for (i, runs) in lines.iter().enumerate() {
        let mut cx = x + 14.0;
        let ly = top + i as f32 * LEAD;
        for (s, color) in runs.iter() {
            pen.text(cx, ly, s, MONO, *color, fonts::MONO);
            cx += s.chars().count() as f32 * advance;
        }
        if cursor && i + 1 == lines.len() {
            let block = pen.rect(cx, ly - MONO * 0.6, advance, MONO * 1.2, 1.0);
            pen.fill(&block, c.accent.solid);
        }
    }
    for i in 0..bars {
        let widths = [0.62, 0.4, 0.5];
        let bar = pen.rect(
            x + 14.0,
            top - 3.0 + i as f32 * LEAD,
            (w - 28.0) * widths[i % widths.len()],
            6.0,
            3.0,
        );
        pen.fill(&bar, c.surface_4);
    }
}

/// The front session's prompt: user@host, a colon, the folder, `$ `.
fn prompt<'s>(term: &TerminalColors, user_host: &'s str) -> [Run<'s>; 4] {
    [
        (user_host, term.ansi[2]),
        (":", term.foreground),
        ("~", term.ansi[4]),
        ("$ ", term.foreground),
    ]
}

/// Three sessions on three hosts; `ready` swaps the front one's work for
/// a fresh connection and adds a tick.
fn sessions(pen: &mut Pen, t: &Theme, ready: bool) {
    let c = &t.colors;
    let term = &t.terminal;
    session(
        pen,
        t,
        term,
        (156.0, 6.0, 228.0, 124.0),
        "db-primary",
        c.success.solid,
        &[],
        0,
        false,
    );
    session(
        pen,
        t,
        term,
        (92.0, 36.0, 256.0, 144.0),
        "staging",
        c.warning.solid,
        &[],
        0,
        false,
    );
    let p = prompt(term, "deploy@web-1");
    let muted = term.foreground.scale_alpha(tokens::alpha::SCENE_QUIET);
    let front = (20.0, 76.0, 300.0, 156.0);
    if ready {
        let lines: [&[Run]; 3] = [
            &[("Connected to web-1 · Ubuntu 24.04", muted)],
            &[("Last login: today from this Mac", muted)],
            &p,
        ];
        session(
            pen,
            t,
            term,
            front,
            "web-1",
            c.success.solid,
            &lines,
            0,
            true,
        );
        let (bx, by) = (front.0 + front.2 - 4.0, front.1 + 4.0);
        let ring = pen.circle(bx, by, 25.0);
        pen.fill(&ring, c.bg);
        let badge = pen.circle(bx, by, 21.0);
        pen.fill(&badge, c.success.solid);
        let tick = Path::new(|b| {
            b.move_to(pen.p(bx - 8.0, by + 0.5));
            b.line_to(pen.p(bx - 2.5, by + 6.0));
            b.line_to(pen.p(bx + 8.5, by - 5.5));
        });
        pen.line(&tick, c.success.on_solid, 3.2);
    } else {
        let first: [Run; 5] = [p[0], p[1], p[2], p[3], ("uptime", term.foreground)];
        let lines: [&[Run]; 4] = [
            &first,
            &[(" 09:41  up 42 days,  load average: 0.08", muted)],
            &[(" 3 sessions open on 3 hosts", muted)],
            &p,
        ];
        session(
            pen,
            t,
            term,
            front,
            "web-1",
            c.success.solid,
            &lines,
            0,
            true,
        );
    }
}

/// The safe: a tall card with the lock, its name, and the hosts it holds.
fn safe(pen: &mut Pen, t: &Theme, name: &str) {
    let c = &t.colors;
    let body = pen.rect(112.0, 32.0, 176.0, 176.0, tokens::radius::XL);
    pen.fill(&body, c.surface_2);
    pen.hair(&body, c.border);
    // The lock, on a soft disc.
    let disc = pen.circle(200.0, 92.0, 34.0);
    pen.fill(&disc, c.accent.soft);
    let shackle = Path::new(|b| {
        b.move_to(pen.p(189.0, 92.0));
        b.line_to(pen.p(189.0, 84.0));
        b.arc(canvas::path::Arc {
            center: pen.p(200.0, 84.0),
            radius: 11.0 * pen.k,
            start_angle: iced::Radians(std::f32::consts::PI),
            end_angle: iced::Radians(2.0 * std::f32::consts::PI),
        });
        b.line_to(pen.p(211.0, 92.0));
    });
    pen.line(&shackle, c.accent.solid, 4.0);
    let lock = pen.rect(183.0, 90.0, 34.0, 26.0, 6.0);
    pen.fill(&lock, c.accent.solid);
    let hole = pen.circle(200.0, 101.0, 3.5);
    pen.fill(&hole, c.accent.on_solid);
    pen.text_centred(200.0, 152.0, name, NAME, c.text, fonts::UI_SEMIBOLD);
    pen.text_centred(
        200.0,
        172.0,
        "Encrypted on this Mac",
        LABEL,
        c.text_muted,
        fonts::UI,
    );
}

/// Hosts found, in a list, each with its tick.
fn hosts(pen: &mut Pen, t: &Theme, found: &[(String, String, bool)]) {
    let c = &t.colors;
    if found.is_empty() {
        // Nothing found: the folder looked in, and that it was empty.
        let panel = pen.rect(56.0, 84.0, 288.0, 72.0, tokens::radius::LG);
        pen.fill(&panel, c.surface_2);
        pen.hair(&panel, c.border);
        pen.text_centred(200.0, 110.0, "~/.ssh", NAME, c.text, fonts::MONO);
        pen.text_centred(
            200.0,
            130.0,
            "No hosts to bring in",
            LABEL,
            c.text_muted,
            fonts::UI,
        );
        return;
    }
    let panel = pen.rect(56.0, 12.0, 288.0, 216.0, tokens::radius::LG);
    pen.fill(&panel, c.surface_2);
    pen.hair(&panel, c.border);
    let tones = [c.accent, c.success, c.info, c.warning];
    let row = 52.0;
    for (i, (name, address, ticked)) in found.iter().take(4).enumerate() {
        let y = 14.0 + i as f32 * row;
        let mid = y + row / 2.0;
        if i > 0 {
            let rule = Path::line(pen.p(72.0, y), pen.p(328.0, y));
            pen.hair(&rule, c.border_subtle);
        }
        let check = pen.rect(74.0, mid - 8.0, 16.0, 16.0, 4.5);
        if *ticked {
            pen.fill(&check, c.accent.solid);
            let tick = Path::new(|b| {
                b.move_to(pen.p(78.0, mid));
                b.line_to(pen.p(81.0, mid + 3.0));
                b.line_to(pen.p(86.0, mid - 3.0));
            });
            pen.line(&tick, c.accent.on_solid, 1.8);
        } else {
            pen.hair(&check, c.border_strong);
        }
        let tone = tones[i % tones.len()];
        let tile = pen.rect(102.0, mid - 14.0, 28.0, 28.0, 8.0);
        pen.fill(&tile, tone.soft);
        let screen = pen.rect(109.0, mid - 6.0, 14.0, 10.0, 2.5);
        pen.line(&screen, tone.solid, 1.6);
        pen.text(142.0, mid - 8.0, name, 12.0, c.text, fonts::UI_SEMIBOLD);
        pen.text(142.0, mid + 9.0, address, 10.0, c.text_muted, fonts::MONO);
    }
}

/// The terminal in Night and in Day, side by side.
fn look(pen: &mut Pen, t: &Theme) {
    let c = &t.colors;
    for (i, (name, term)) in [
        ("Night", TerminalColors::NIGHT),
        ("Day", TerminalColors::DAY),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 28.0 + i as f32 * 148.0;
        let y = 28.0 + i as f32 * 36.0;
        let lines: [&[Run]; 3] = [
            &[
                ("~/app", term.ansi[4]),
                (" main", term.ansi[5]),
                (" $ ls", term.foreground),
            ],
            &[
                ("src", term.ansi[4]),
                ("  run.sh", term.ansi[2]),
                ("  .env", term.ansi[3]),
            ],
            &[("$ ", term.foreground)],
        ];
        session(
            pen,
            t,
            &term,
            (x, y, 196.0, 148.0),
            name,
            c.accent.solid,
            &lines,
            0,
            i == 1,
        );
        for (j, a) in [1usize, 2, 3, 4, 5, 6].into_iter().enumerate() {
            let sw = pen.rect(x + 14.0 + j as f32 * 22.0, y + 124.0, 16.0, 6.0, 3.0);
            pen.fill(&sw, term.ansi[a]);
        }
    }
}

/// Where the design box sits in `size`: its scale and top-left corner.
fn fit(size: Size) -> (f32, Point) {
    let k = (size.width / BOX_W).min(size.height / BOX_H);
    (
        k,
        Point::new(
            (size.width - BOX_W * k) / 2.0,
            (size.height - BOX_H * k) / 2.0,
        ),
    )
}

impl<M> canvas::Program<M, Theme> for Picture {
    type State = State;

    fn draw(
        &self,
        state: &State,
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let key = (theme.colors.bg, self.scene.clone());
        if state.drawn_for.borrow().as_ref() != Some(&key) {
            state.cache.clear();
            *state.drawn_for.borrow_mut() = Some(key);
        }
        let size = bounds.size();
        let geometry = state.cache.draw(renderer, size, |frame| {
            let (k, at) = fit(size);
            let mut pen = Pen { frame, k, at };
            match &self.scene {
                Scene::Welcome => sessions(&mut pen, theme, false),
                Scene::Ready => sessions(&mut pen, theme, true),
                Scene::Safe { name } => safe(&mut pen, theme, name),
                Scene::Hosts { found } => hosts(&mut pen, theme, found),
                Scene::Look => look(&mut pen, theme),
            }
        });
        vec![geometry]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scene_keeps_its_shape_and_sits_centred() {
        let (k, at) = fit(Size::new(800.0, 240.0));
        assert_eq!(k, 1.0);
        assert_eq!(at, Point::new(200.0, 0.0));
        let (k, at) = fit(Size::new(200.0, 240.0));
        assert_eq!(k, 0.5);
        assert_eq!(at, Point::new(0.0, 60.0));
    }
}

//! The Tero logo: a flat accent tile holding two stacked session cards, the
//! front one showing a prompt. Many hosts, one place. No letterforms. Drawn
//! as vector geometry so it stays crisp at every size and follows the theme.
use crate::{Element, Theme};
use iced::mouse;
use iced::widget::canvas as canvas_widget;
use iced::widget::canvas::{self, Frame, Geometry, LineCap, LineJoin, Path, Stroke, path};
use iced::{Point, Rectangle, Renderer, Size};

/// Design grid for the mark (all coordinates below are in these units).
const GRID: f32 = 32.0;

#[derive(Debug, Default)]
struct Mark;

impl<M> canvas::Program<M, Theme> for Mark {
    type State = ();

    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let side = bounds.width.min(bounds.height);
        let k = side / GRID;
        let p = |x: f32, y: f32| Point::new(x * k, y * k);
        let c = theme.colors;
        let tone = c.accent;

        // Tile.
        let tile = Path::new(|b| {
            b.rounded_rectangle(Point::ORIGIN, Size::new(side, side), (8.0 * k).into())
        });
        frame.fill(&tile, tone.solid);
        let edge = Path::new(|b| {
            b.rounded_rectangle(
                Point::new(0.5, 0.5),
                Size::new(side - 1.0, side - 1.0),
                (7.5 * k).into(),
            )
        });
        frame.stroke(
            &edge,
            Stroke::default()
                .with_color(iced::Color::WHITE.scale_alpha(0.14))
                .with_width(1.0),
        );

        // Two session cards: the one behind is a translucent echo, the one
        // in front carries the prompt (chevron + cursor) in the tile colour.
        let ink = tone.on_solid;
        let card = |x: f32, y: f32, w: f32, h: f32, r: f32| {
            Path::new(|b| b.rounded_rectangle(p(x, y), Size::new(w * k, h * k), (r * k).into()))
        };
        frame.fill(&card(10.0, 6.0, 16.0, 13.0, 3.2), ink.scale_alpha(0.35));
        frame.fill(&card(6.0, 11.0, 16.0, 15.0, 3.5), ink);

        let stroke = Stroke::default()
            .with_color(tone.solid)
            .with_width(2.4 * k)
            .with_line_cap(LineCap::Round)
            .with_line_join(LineJoin::Round);
        let prompt = Path::new(|b: &mut path::Builder| {
            b.move_to(p(10.0, 15.5));
            b.line_to(p(13.0, 18.5));
            b.line_to(p(10.0, 21.5));
        });
        frame.stroke(&prompt, stroke);
        let cursor = Path::line(p(15.0, 21.5), p(18.5, 21.5));
        frame.stroke(&cursor, stroke);

        vec![frame.into_geometry()]
    }
}

/// The logo mark at `size` logical pixels.
pub fn logo<'a, M: 'a>(size: f32) -> Element<'a, M> {
    canvas_widget(Mark).width(size).height(size).into()
}

//! A toolbar band shows the widest fold that fits, lead at the left edge
//! and trail at the right, and never lets them overlap.
use iced::Size;
use iced::widget::{container, space};
use tero_ui::components::{Fold, band};
use tero_ui::headless::Canvas;
use tero_ui::{Element, Theme, tokens};

fn group(id: &'static str, width: f32) -> Element<'static, ()> {
    container(space().width(width).height(tokens::control::MD))
        .id(id)
        .into()
}

fn toolbar() -> Element<'static, ()> {
    band(vec![
        Fold::new(group("full-lead", 400.0), group("full-trail", 200.0)),
        Fold::new(group("compact-lead", 300.0), group("compact-trail", 200.0)),
        Fold::new(group("folded-lead", 300.0), group("folded-trail", 40.0)),
    ])
    .into()
}

#[test]
fn each_width_shows_the_widest_fold_that_fits_and_pins_the_trail_right() {
    let gap = tokens::layout::BAND_GAP;
    let mut canvas = Canvas::new().expect("software renderer");
    for (width, shown) in [
        (1000.0, "full"),
        (400.0 + gap + 200.0, "full"),
        (599.0 + gap, "compact"),
        (300.0 + gap + 40.0, "folded"),
        (200.0, "folded"),
    ] {
        let size = Size::new(width, tokens::control::MD);
        let r = canvas.draw(toolbar(), size, 1.0, &Theme::new(true)).1;
        let lead = r.bounds(format!("{shown}-lead")).expect("lead shown");
        let trail = r.bounds(format!("{shown}-trail")).expect("trail shown");
        assert_eq!(lead.x, 0.0, "{width}");
        assert!(
            (trail.x + trail.width - width).abs() < 0.5,
            "{width}: trail not at the right"
        );
        if width >= 300.0 + gap + 40.0 {
            assert!(
                lead.x + lead.width + gap <= trail.x + 0.5,
                "{width}: groups overlap"
            );
        }
        for other in ["full", "compact", "folded"]
            .into_iter()
            .filter(|o| *o != shown)
        {
            assert!(
                r.bounds(format!("{other}-lead")).is_none(),
                "{width}: {other} also shown"
            );
        }
    }
}

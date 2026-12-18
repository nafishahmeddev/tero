//! Every font Tero ships can be measured by the text shaper, and faces
//! that cannot (like macOS's bitmap-only NISC18030) are kept away from it.
//! Runs in the debug profile, where swash's `0 - 1` would panic.
use tero_ui::fonts;

#[test]
fn every_bundled_font_has_consistent_metric_tables() {
    for (i, data) in fonts::all().enumerate() {
        assert!(
            fonts::measurable(&data, 0),
            "bundled font #{i} has broken metric tables"
        );
    }
}

#[test]
fn a_face_without_horizontal_metrics_is_refused() {
    // The bundled UI font with its `hhea` tag renamed: what the shaper
    // would see in a face that has no such table.
    let mut data = fonts::all().next().unwrap().into_owned();
    let at = data.windows(4).position(|w| w == b"hhea").unwrap();
    data[at..at + 4].copy_from_slice(b"xxxx");
    assert!(!fonts::measurable(&data, 0));
    assert!(!fonts::measurable(b"not a font", 0));
}

#[cfg(target_os = "macos")]
#[test]
fn the_shaper_never_sees_macos_bitmap_only_nisc18030() {
    let path = "/System/Library/Fonts/Supplemental/NISC18030.ttf";
    if let Ok(data) = std::fs::read(path) {
        assert!(!fonts::measurable(&data, 0));
    }
    fonts::install();
    let system = iced::advanced::graphics::text::font_system();
    let mut system = system.write().unwrap();
    let db = system.raw().db_mut();
    let left: Vec<_> = db
        .faces()
        .filter(|f| db.with_face_data(f.id, fonts::measurable) == Some(false))
        .collect();
    assert!(left.is_empty(), "{} unmeasurable faces remain", left.len());
    assert!(
        !db.faces()
            .any(|f| matches!(&f.source, fontdb::Source::File(p) if p.ends_with("NISC18030.ttf"))),
    );
}

/// The crash seen on a Mac with such a font installed: text in a family that is not there falls back,
/// and Basic shaping measures the fallback face with swash; NISC18030's
/// missing `hmtx` made that `0 - 1`. With the filter, the fallback is
/// always a face swash can measure.
#[cfg(target_os = "macos")]
#[test]
fn text_in_a_missing_family_never_falls_back_to_an_unmeasurable_face() {
    use iced::advanced::graphics::text::cosmic_text as ct;
    let Ok(nisc) = std::fs::read("/System/Library/Fonts/Supplemental/NISC18030.ttf") else {
        return;
    };
    let mut db = ct::fontdb::Database::new();
    db.load_font_data(nisc);
    db.load_font_data(fonts::all().next().unwrap().into_owned());
    assert_eq!(fonts::drop_unmeasurable_from(&mut db), 1);
    let mut fs = ct::FontSystem::new_with_locale_and_db("en-US".into(), db);
    for shaping in [ct::Shaping::Basic, ct::Shaping::Advanced] {
        let mut buf = ct::Buffer::new(&mut fs, ct::Metrics::new(14.0, 18.0));
        let attrs = ct::Attrs::new().family(ct::Family::Name("No Such Family"));
        buf.set_text(&mut fs, "Tero 你好", &attrs, shaping, None);
        buf.shape_until_scroll(&mut fs, false);
    }
}

//! Bundled fonts (OFL, MIT and CC0 licensed, see `assets/fonts`).
use iced::font::{Family, Font, Weight};
use std::borrow::Cow;
use std::sync::{Mutex, OnceLock, PoisonError};

const UI_REGULAR: &[u8] = include_bytes!("../assets/fonts/Figtree-Regular.ttf");
const UI_MEDIUM_BYTES: &[u8] = include_bytes!("../assets/fonts/Figtree-Medium.ttf");
const UI_SEMIBOLD_BYTES: &[u8] = include_bytes!("../assets/fonts/Figtree-SemiBold.ttf");
const UI_BOLD_BYTES: &[u8] = include_bytes!("../assets/fonts/Figtree-Bold.ttf");
const MONO_REGULAR: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");
const MONO_BOLD: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Bold.ttf");
const PLEX_REGULAR: &[u8] = include_bytes!("../assets/fonts/IBMPlexMono-Regular.ttf");
const PLEX_BOLD: &[u8] = include_bytes!("../assets/fonts/IBMPlexMono-Bold.ttf");
const FIRA_REGULAR: &[u8] = include_bytes!("../assets/fonts/FiraMono-Regular.ttf");
const FIRA_BOLD: &[u8] = include_bytes!("../assets/fonts/FiraMono-Bold.ttf");
const ICONS: &[u8] = include_bytes!("../assets/fonts/TeroIcons.ttf");
const OS_MARKS: &[u8] = include_bytes!("../assets/fonts/TeroOs.ttf");

/// Every font the app must register at startup.
pub fn all() -> impl Iterator<Item = Cow<'static, [u8]>> {
    [
        UI_REGULAR,
        UI_MEDIUM_BYTES,
        UI_SEMIBOLD_BYTES,
        UI_BOLD_BYTES,
        MONO_REGULAR,
        MONO_BOLD,
        PLEX_REGULAR,
        PLEX_BOLD,
        FIRA_REGULAR,
        FIRA_BOLD,
        ICONS,
        OS_MARKS,
    ]
    .into_iter()
    .map(Cow::Borrowed)
}

/// Whether the text shaper can measure every glyph of a face: it has
/// `maxp`, `hhea` with at least one full metric, and an `hmtx` that long;
/// and if it has `vhea` and `vmtx`, the same holds for them.
///
/// Some faces macOS ships fail this (`NISC18030.ttf`, a bitmap-only
/// GB18030 font, has no `hhea` or `hmtx`). swash reads its metric count
/// as 0 and computes `0 - 1`: a panic in debug builds and a wrong advance
/// in release ones, whenever text falls back to it.
/// Whether every cut of the UI face draws `ch` itself (no fallback face,
/// which would draw it at its own size and height).
pub fn ui_draws(ch: char) -> bool {
    [
        UI_REGULAR,
        UI_MEDIUM_BYTES,
        UI_SEMIBOLD_BYTES,
        UI_BOLD_BYTES,
    ]
    .iter()
    .all(|data| {
        ttf_parser::Face::parse(data, 0)
            .ok()
            .and_then(|f| f.glyph_index(ch))
            .is_some()
    })
}

pub fn measurable(data: &[u8], index: u32) -> bool {
    use ttf_parser::{RawFace, Tag};
    let Ok(face) = RawFace::parse(data, index) else {
        return false;
    };
    let table = |t: &[u8; 4]| face.table(Tag::from_bytes(t));
    let u16_at = |d: &[u8], at: usize| d.get(at..at + 2).map(|b| u16::from_be_bytes([b[0], b[1]]));
    let Some(glyphs) = table(b"maxp").and_then(|m| u16_at(m, 4)) else {
        return false;
    };
    // `xhea.numberOf…Metrics` (offset 34): at least 1, at most the glyph
    // count, and the `xmtx` table long enough for it.
    let metrics_ok = |head: &[u8], mtx: &[u8]| {
        u16_at(head, 34).is_some_and(|long| {
            long >= 1
                && long <= glyphs
                && mtx.len() >= 4 * usize::from(long) + 2 * usize::from(glyphs - long)
        })
    };
    let horizontal = match (table(b"hhea"), table(b"hmtx")) {
        (Some(h), Some(m)) => metrics_ok(h, m),
        _ => false,
    };
    let vertical = match (table(b"vhea"), table(b"vmtx")) {
        (Some(h), Some(m)) => metrics_ok(h, m),
        _ => true,
    };
    horizontal && vertical
}

/// Prepares the text system before anything is drawn: loads the bundled
/// fonts now (iced's `.font()` loads them in a task, so a first frame
/// could fall back to some other face), and drops installed faces the
/// shaper cannot measure. Returns how many were dropped.
pub fn install() -> usize {
    {
        let system = iced::advanced::graphics::text::font_system();
        let mut system = system.write().unwrap_or_else(PoisonError::into_inner);
        for bytes in all() {
            system.load_font(bytes);
        }
    }
    drop_unmeasurable()
}

/// Takes faces the shaper cannot measure (see [`measurable`]) out of the
/// text system, so no text ever falls back to them. Call once at startup,
/// before anything is drawn; returns how many were taken out.
fn drop_unmeasurable() -> usize {
    let system = iced::advanced::graphics::text::font_system();
    let mut system = system.write().unwrap_or_else(PoisonError::into_inner);
    drop_unmeasurable_from(system.raw().db_mut())
}

/// [`drop_unmeasurable`] for any font database.
pub fn drop_unmeasurable_from(db: &mut fontdb::Database) -> usize {
    let bad: Vec<fontdb::ID> = db
        .faces()
        .filter(|f| db.with_face_data(f.id, measurable) == Some(false))
        .map(|f| f.id)
        .collect();
    for id in &bad {
        db.remove_face(*id);
    }
    bad.len()
}

/// The interface family.
pub const UI_FAMILY: &str = "Figtree";

const fn ui(weight: Weight) -> Font {
    Font {
        family: Family::Name(UI_FAMILY),
        weight,
        ..Font::DEFAULT
    }
}

pub const UI: Font = ui(Weight::Normal);
pub const UI_MEDIUM: Font = ui(Weight::Medium);
pub const UI_SEMIBOLD: Font = ui(Weight::Semibold);
pub const UI_BOLD: Font = ui(Weight::Bold);
pub const MONO: Font = Font {
    family: Family::Name("JetBrains Mono"),
    ..Font::DEFAULT
};
pub const MONO_BOLD_FONT: Font = Font {
    family: Family::Name("JetBrains Mono"),
    weight: Weight::Bold,
    ..Font::DEFAULT
};
/// Tero Icons: Lucide line icons, stroked per size (built by
/// `scripts/build-icon-font.py`).
pub const ICON: Font = Font::with_name("Tero Icons");
/// Operating-system marks (Simple Icons), built by `scripts/build-os-font.py`.
pub const OS: Font = Font::with_name("Tero OS");

/// Monospace families shipped with Tero, default first.
pub const BUNDLED_MONO: [&str; 3] = ["JetBrains Mono", "IBM Plex Mono", "Fira Mono"];

/// The terminal font for a family name, regular weight.
pub fn mono(family: &str) -> Font {
    Font {
        family: Family::Name(intern(family)),
        ..Font::DEFAULT
    }
}

/// The terminal font for a family name, bold weight.
pub fn mono_bold(family: &str) -> Font {
    Font {
        weight: Weight::Bold,
        ..mono(family)
    }
}

/// iced names a font family with a `&'static str`. Family names come
/// from the user's choice of font, so this keeps one copy of each name
/// ever chosen (a handful) for the life of the app.
fn intern(name: &str) -> &'static str {
    if let Some(known) = BUNDLED_MONO.iter().find(|b| **b == name) {
        return known;
    }
    static NAMES: OnceLock<Mutex<Vec<&'static str>>> = OnceLock::new();
    let mut names = NAMES
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if let Some(known) = names.iter().find(|n| **n == name) {
        return known;
    }
    let leaked: &'static str = Box::leak(name.to_owned().into_boxed_str());
    names.push(leaked);
    leaked
}

/// Monospace families installed on this computer, sorted, without the
/// bundled ones and without hidden system faces (names starting with
/// `.`). Reads the font folders: call it off the UI thread.
pub fn installed_mono() -> Vec<String> {
    let mut db = fontdb::Database::new();
    db.load_system_fonts();
    let mut names: Vec<String> = db
        .faces()
        .filter(|f| f.monospaced)
        .filter_map(|f| f.families.first().map(|(name, _)| name.clone()))
        .filter(|n| !n.starts_with('.') && !BUNDLED_MONO.contains(&n.as_str()))
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_default_is_the_core_default() {
        assert_eq!(BUNDLED_MONO[0], "JetBrains Mono");
        assert_eq!(mono(BUNDLED_MONO[0]), MONO);
        assert_eq!(mono_bold(BUNDLED_MONO[0]), MONO_BOLD_FONT);
    }

    #[test]
    fn names_are_kept_once() {
        let a = intern("Some Installed Mono");
        let b = intern(&String::from("Some Installed Mono"));
        assert!(std::ptr::eq(a, b));
        assert_eq!(mono("Menlo").family, Family::Name("Menlo"));
    }
}

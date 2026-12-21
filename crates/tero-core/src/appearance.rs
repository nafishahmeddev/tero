//! How a terminal looks: colour scheme, font, size, line height, cursor,
//! and words to highlight.
//!
//! The app keeps one [`TerminalLook`] in its settings. A host can override
//! any of its fields with a [`LookOverride`]; [`resolve`] stacks overrides
//! on the base, nearest last, so the host's own choice wins.
use serde::{Deserialize, Serialize};
use std::ops::RangeInclusive;

/// The scheme id that follows the app theme (Night or Day).
pub const MATCH_APP: &str = "tero";
/// The bundled terminal font used unless another is chosen.
pub const DEFAULT_FONT: &str = "JetBrains Mono";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CursorStyle {
    #[default]
    Block,
    Beam,
    Underline,
}

impl CursorStyle {
    pub const ALL: [CursorStyle; 3] = [
        CursorStyle::Block,
        CursorStyle::Beam,
        CursorStyle::Underline,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            CursorStyle::Block => "Block",
            CursorStyle::Beam => "Bar",
            CursorStyle::Underline => "Underline",
        }
    }
}

/// A highlighted word's colour: one of the scheme's own four.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Hue {
    #[default]
    Red,
    Yellow,
    Green,
    Blue,
}

/// A word (or words) recoloured wherever it shows in a terminal's text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Highlight {
    pub word: String,
    pub hue: Hue,
}

impl Highlight {
    pub fn new(word: &str, hue: Hue) -> Self {
        Self {
            word: word.to_owned(),
            hue,
        }
    }
}

/// The most words a look highlights.
pub const HIGHLIGHTS_MAX: usize = 32;

/// The preset: errors in red, warnings in yellow.
pub fn errors_and_warnings() -> Vec<Highlight> {
    let red = ["error", "failed", "fatal", "panic", "refused"];
    let yellow = ["warn", "warning"];
    red.iter()
        .map(|w| Highlight::new(w, Hue::Red))
        .chain(yellow.iter().map(|w| Highlight::new(w, Hue::Yellow)))
        .collect()
}

/// `list` with `add` joined where its word isn't there yet (any case),
/// up to [`HIGHLIGHTS_MAX`]; words trimmed, empty ones dropped.
pub fn with_highlights(list: &[Highlight], add: &[Highlight]) -> Vec<Highlight> {
    let mut out: Vec<Highlight> = Vec::new();
    for h in list.iter().chain(add) {
        let word = h.word.split_whitespace().collect::<Vec<_>>().join(" ");
        let taken = out
            .iter()
            .any(|o| o.word.to_lowercase() == word.to_lowercase());
        if !word.is_empty() && !taken && out.len() < HIGHLIGHTS_MAX {
            out.push(Highlight { word, hue: h.hue });
        }
    }
    out
}

/// Whether every word of `preset` is in `list` (any case).
pub fn has_all(list: &[Highlight], preset: &[Highlight]) -> bool {
    preset.iter().all(|p| {
        list.iter()
            .any(|h| h.word.to_lowercase() == p.word.to_lowercase())
    })
}

/// Everything that decides how one terminal is drawn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TerminalLook {
    /// A colour scheme id, or [`MATCH_APP`].
    pub scheme: String,
    /// A font family name: bundled or installed on this computer.
    pub font_family: String,
    /// Point size.
    pub font_size: u16,
    /// Line height in percent of the font size.
    pub line_height: u16,
    /// Cursor shape used unless the remote program asks for another.
    pub cursor: CursorStyle,
    /// Words recoloured in its text.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub highlights: Vec<Highlight>,
}

impl TerminalLook {
    pub const FONT_SIZES: RangeInclusive<u16> = 9..=24;
    pub const LINE_HEIGHTS: RangeInclusive<u16> = 100..=170;
    /// One press of the line-height stepper.
    pub const LINE_HEIGHT_STEP: u16 = 5;

    /// Line height as a factor of the font size (1.3 for 130 %).
    pub fn line_height_factor(&self) -> f32 {
        f32::from(self.line_height) / 100.0
    }

    /// The same look with numbers pulled back into their ranges and an
    /// empty font or scheme replaced by the default, so a hand-edited
    /// file can never make the terminal unusable.
    pub fn sanitized(mut self) -> Self {
        let d = Self::default();
        self.font_size = self
            .font_size
            .clamp(*Self::FONT_SIZES.start(), *Self::FONT_SIZES.end());
        self.line_height = self
            .line_height
            .clamp(*Self::LINE_HEIGHTS.start(), *Self::LINE_HEIGHTS.end());
        if self.font_family.trim().is_empty() {
            self.font_family = d.font_family;
        }
        if self.scheme.trim().is_empty() {
            self.scheme = d.scheme;
        }
        self.highlights = with_highlights(&self.highlights, &[]);
        self
    }
}

impl Default for TerminalLook {
    fn default() -> Self {
        Self {
            scheme: MATCH_APP.into(),
            font_family: DEFAULT_FONT.into(),
            font_size: 13,
            line_height: 130,
            cursor: CursorStyle::Block,
            highlights: Vec::new(),
        }
    }
}

/// A partial [`TerminalLook`]: each field set here replaces the one below.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LookOverride {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scheme: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_size: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_height: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor: Option<CursorStyle>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub highlights: Option<Vec<Highlight>>,
}

/// One field of a look, to ask where its value comes from or to reset it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Scheme,
    Font,
    Size,
    LineHeight,
    Cursor,
    Highlights,
}

impl LookOverride {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub fn sets(&self, field: Field) -> bool {
        match field {
            Field::Scheme => self.scheme.is_some(),
            Field::Font => self.font_family.is_some(),
            Field::Size => self.font_size.is_some(),
            Field::LineHeight => self.line_height.is_some(),
            Field::Cursor => self.cursor.is_some(),
            Field::Highlights => self.highlights.is_some(),
        }
    }

    /// Stop overriding `field`: it follows the layer below again.
    pub fn clear(&mut self, field: Field) {
        match field {
            Field::Scheme => self.scheme = None,
            Field::Font => self.font_family = None,
            Field::Size => self.font_size = None,
            Field::LineHeight => self.line_height = None,
            Field::Cursor => self.cursor = None,
            Field::Highlights => self.highlights = None,
        }
    }

    /// `base` with every field this override sets replaced.
    pub fn apply(&self, mut base: TerminalLook) -> TerminalLook {
        if let Some(v) = &self.scheme {
            base.scheme.clone_from(v);
        }
        if let Some(v) = &self.font_family {
            base.font_family.clone_from(v);
        }
        if let Some(v) = self.font_size {
            base.font_size = v;
        }
        if let Some(v) = self.line_height {
            base.line_height = v;
        }
        if let Some(v) = self.cursor {
            base.cursor = v;
        }
        if let Some(v) = &self.highlights {
            base.highlights.clone_from(v);
        }
        base
    }
}

/// The look a terminal gets: `base`, then each layer in order (farthest
/// first, nearest last), then [`TerminalLook::sanitized`].
pub fn resolve<'a>(
    base: &TerminalLook,
    layers: impl IntoIterator<Item = &'a LookOverride>,
) -> TerminalLook {
    layers
        .into_iter()
        .fold(base.clone(), |look, layer| layer.apply(look))
        .sanitized()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlights_are_trimmed_unique_in_any_case_and_at_most_thirty_two() {
        let list = with_highlights(
            &[
                Highlight::new("  connection   refused ", Hue::Red),
                Highlight::new("Error", Hue::Red),
                Highlight::new("", Hue::Blue),
            ],
            &[Highlight::new("error", Hue::Yellow)],
        );
        assert_eq!(
            list,
            [
                Highlight::new("connection refused", Hue::Red),
                Highlight::new("Error", Hue::Red),
            ]
        );
        let many: Vec<_> = (0..40)
            .map(|i| Highlight::new(&format!("w{i}"), Hue::Green))
            .collect();
        assert_eq!(with_highlights(&many, &[]).len(), HIGHLIGHTS_MAX);
    }

    #[test]
    fn the_preset_is_errors_in_red_and_warnings_in_yellow() {
        let p = errors_and_warnings();
        assert_eq!(p.len(), 7);
        assert!(p.iter().filter(|h| h.hue == Hue::Red).count() == 5);
        assert!(!has_all(&p[..3], &p));
        let mixed: Vec<_> = p
            .iter()
            .map(|h| Highlight::new(&h.word.to_uppercase(), h.hue))
            .collect();
        assert!(has_all(&mixed, &p));
    }

    #[test]
    fn a_host_replaces_the_whole_list_until_reset() {
        let base = TerminalLook {
            highlights: errors_and_warnings(),
            ..TerminalLook::default()
        };
        let mut host = LookOverride {
            highlights: Some(vec![Highlight::new("deploy", Hue::Blue)]),
            ..LookOverride::default()
        };
        assert_eq!(resolve(&base, [&host]).highlights.len(), 1);
        host.clear(Field::Highlights);
        assert_eq!(resolve(&base, [&host]).highlights.len(), 7);
    }

    fn host(size: u16) -> LookOverride {
        LookOverride {
            font_size: Some(size),
            ..LookOverride::default()
        }
    }

    #[test]
    fn no_override_keeps_the_base() {
        let base = TerminalLook::default();
        assert_eq!(resolve(&base, []), base);
        assert_eq!(resolve(&base, [&LookOverride::default()]), base);
    }

    #[test]
    fn override_replaces_only_the_fields_it_sets() {
        let base = TerminalLook::default();
        let o = LookOverride {
            scheme: Some("nord".into()),
            cursor: Some(CursorStyle::Beam),
            ..LookOverride::default()
        };
        let look = resolve(&base, [&o]);
        assert_eq!(look.scheme, "nord");
        assert_eq!(look.cursor, CursorStyle::Beam);
        assert_eq!(look.font_family, base.font_family);
        assert_eq!(look.font_size, base.font_size);
        assert_eq!(look.line_height, base.line_height);
    }

    #[test]
    fn nearest_layer_wins() {
        let base = TerminalLook::default();
        let group = LookOverride {
            scheme: Some("dracula".into()),
            font_size: Some(15),
            ..LookOverride::default()
        };
        let look = resolve(&base, [&group, &host(18)]);
        assert_eq!(look.font_size, 18, "host beats group");
        assert_eq!(look.scheme, "dracula", "group fills what host leaves");
    }

    #[test]
    fn out_of_range_values_are_clamped() {
        let base = TerminalLook::default();
        assert_eq!(resolve(&base, [&host(200)]).font_size, 24);
        assert_eq!(resolve(&base, [&host(1)]).font_size, 9);
        let tall = LookOverride {
            line_height: Some(400),
            font_family: Some("  ".into()),
            ..LookOverride::default()
        };
        let look = resolve(&base, [&tall]);
        assert_eq!(look.line_height, 170);
        assert_eq!(look.font_family, DEFAULT_FONT, "blank font falls back");
    }

    #[test]
    fn clear_returns_a_field_to_the_layer_below() {
        let mut o = host(18);
        o.scheme = Some("nord".into());
        assert!(o.sets(Field::Size));
        o.clear(Field::Size);
        assert!(!o.sets(Field::Size));
        assert_eq!(resolve(&TerminalLook::default(), [&o]).font_size, 13);
        o.clear(Field::Scheme);
        assert!(o.is_empty());
    }

    #[test]
    fn empty_override_is_not_written() {
        assert_eq!(
            serde_json::to_string(&LookOverride::default()).unwrap(),
            "{}"
        );
        assert_eq!(
            serde_json::to_string(&host(14)).unwrap(),
            r#"{"font_size":14}"#
        );
    }

    #[test]
    fn line_height_factor() {
        let look = TerminalLook {
            line_height: 125,
            ..TerminalLook::default()
        };
        assert!((look.line_height_factor() - 1.25).abs() < f32::EPSILON);
    }
}

//! Which look a terminal gets, and the edits the appearance controls make.
//!
//! The rules live in `tero_core::appearance`; this module ties them to
//! the app: the settings' look is the base, a host's override sits on
//! top, and the result becomes a [`TerminalStyle`] for drawing.
use tero_core::Host;
use tero_core::appearance::{self, CursorStyle, Field, Highlight, LookOverride, TerminalLook};
use tero_core::settings::Settings;
use tero_ui::Theme;
use tero_ui::components::Hue;
use tero_ui::fonts;
use tero_ui::theme::{TerminalStyle, schemes};

/// One change made in an appearance editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LookEdit {
    Scheme(String),
    Font(String),
    Size(u16),
    LineHeight(u16),
    Cursor(CursorStyle),
    /// The words highlighted, as a whole list.
    Highlights(Vec<Highlight>),
    /// Back to the layer below: the app default for a host, the built-in
    /// default in Settings.
    Reset(Field),
    /// Every field back to the layer below.
    ResetAll,
}

impl LookEdit {
    /// Apply to a host's override. Reset stops overriding the field.
    pub fn apply_to(self, o: &mut LookOverride) {
        match self {
            LookEdit::Scheme(v) => o.scheme = Some(v),
            LookEdit::Font(v) => o.font_family = Some(v),
            LookEdit::Size(v) => o.font_size = Some(v),
            LookEdit::LineHeight(v) => o.line_height = Some(v),
            LookEdit::Cursor(v) => o.cursor = Some(v),
            LookEdit::Highlights(v) => o.highlights = Some(v),
            LookEdit::Reset(f) => o.clear(f),
            LookEdit::ResetAll => *o = LookOverride::default(),
        }
    }

    /// Apply to the app-wide look. Reset restores the built-in default.
    pub fn apply_to_base(self, look: &mut TerminalLook) {
        let d = TerminalLook::default();
        match self {
            LookEdit::Scheme(v) => look.scheme = v,
            LookEdit::Font(v) => look.font_family = v,
            LookEdit::Size(v) => look.font_size = v,
            LookEdit::LineHeight(v) => look.line_height = v,
            LookEdit::Cursor(v) => look.cursor = v,
            LookEdit::Highlights(v) => look.highlights = v,
            LookEdit::Reset(Field::Scheme) => look.scheme = d.scheme,
            LookEdit::Reset(Field::Font) => look.font_family = d.font_family,
            LookEdit::Reset(Field::Size) => look.font_size = d.font_size,
            LookEdit::Reset(Field::LineHeight) => look.line_height = d.line_height,
            LookEdit::Reset(Field::Cursor) => look.cursor = d.cursor,
            LookEdit::Reset(Field::Highlights) => look.highlights = d.highlights,
            LookEdit::ResetAll => *look = d,
        }
        *look = std::mem::take(look).sanitized();
    }
}

/// The look a session to `host` gets: the settings' look with the host's
/// own choices on top.
pub fn for_host(settings: &Settings, host: Option<&Host>) -> TerminalLook {
    appearance::resolve(&settings.terminal.look, host.map(|h| &h.appearance))
}

/// How to draw a terminal with `look` in the app theme `theme`.
pub fn style(look: &TerminalLook, theme: &Theme) -> TerminalStyle {
    TerminalStyle {
        font: fonts::mono(&look.font_family),
        bold: fonts::mono_bold(&look.font_family),
        size: f32::from(look.font_size),
        line_height: look.line_height_factor(),
        colors: schemes::colors(&look.scheme, theme),
    }
}

/// A highlight colour as the design system names it.
pub fn hue(h: appearance::Hue) -> Hue {
    match h {
        appearance::Hue::Red => Hue::Red,
        appearance::Hue::Yellow => Hue::Yellow,
        appearance::Hue::Green => Hue::Green,
        appearance::Hue::Blue => Hue::Blue,
    }
}

/// The same colour, kept in a look.
pub fn kept_hue(h: Hue) -> appearance::Hue {
    match h {
        Hue::Red => appearance::Hue::Red,
        Hue::Yellow => appearance::Hue::Yellow,
        Hue::Green => appearance::Hue::Green,
        Hue::Blue => appearance::Hue::Blue,
    }
}

/// The words a terminal with `look` recolours, in its scheme's colours.
pub fn highlights(look: &TerminalLook) -> tero_term::Highlights {
    tero_term::Highlights::new(
        look.highlights
            .iter()
            .map(|h| (h.word.as_str(), hue(h.hue).ansi())),
    )
}

pub fn cursor(c: CursorStyle) -> tero_term::Cursor {
    match c {
        CursorStyle::Block => tero_term::Cursor::Block,
        CursorStyle::Beam => tero_term::Cursor::Beam,
        CursorStyle::Underline => tero_term::Cursor::Underline,
    }
}

/// Emulator options for a session with `look`.
pub fn options(settings: &Settings, look: &TerminalLook) -> tero_term::Options {
    tero_term::Options {
        scrollback: settings.terminal.scrollback,
        cursor: cursor(look.cursor),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_edits_override_and_reset_back() {
        let settings = Settings::default();
        let mut host = Host::new("h", "h.example", "me");
        LookEdit::Scheme("nord".into()).apply_to(&mut host.appearance);
        LookEdit::Size(16).apply_to(&mut host.appearance);
        let look = for_host(&settings, Some(&host));
        assert_eq!((look.scheme.as_str(), look.font_size), ("nord", 16));

        LookEdit::Reset(Field::Size).apply_to(&mut host.appearance);
        assert_eq!(for_host(&settings, Some(&host)).font_size, 13);
        LookEdit::ResetAll.apply_to(&mut host.appearance);
        assert!(host.appearance.is_empty());
    }

    #[test]
    fn host_follows_later_changes_to_settings() {
        let mut settings = Settings::default();
        let mut host = Host::new("h", "h.example", "me");
        LookEdit::Scheme("dracula".into()).apply_to(&mut host.appearance);
        LookEdit::Font("IBM Plex Mono".into()).apply_to_base(&mut settings.terminal.look);
        let look = for_host(&settings, Some(&host));
        assert_eq!(look.scheme, "dracula", "host keeps its own scheme");
        assert_eq!(
            look.font_family, "IBM Plex Mono",
            "and takes the new default font"
        );
    }

    #[test]
    fn every_hue_goes_there_and_back() {
        for h in Hue::ALL {
            assert_eq!(hue(kept_hue(h)), h);
        }
    }

    #[test]
    fn a_host_sets_its_own_highlights_and_resets_to_settings() {
        let mut settings = Settings::default();
        LookEdit::Highlights(appearance::errors_and_warnings())
            .apply_to_base(&mut settings.terminal.look);
        let mut host = Host::new("h", "h.example", "me");
        assert_eq!(for_host(&settings, Some(&host)).highlights.len(), 7);
        LookEdit::Highlights(Vec::new()).apply_to(&mut host.appearance);
        assert!(for_host(&settings, Some(&host)).highlights.is_empty());
        LookEdit::Reset(Field::Highlights).apply_to(&mut host.appearance);
        assert_eq!(for_host(&settings, Some(&host)).highlights.len(), 7);
    }

    #[test]
    fn base_reset_restores_built_in_defaults() {
        let mut look = TerminalLook::default();
        LookEdit::Size(20).apply_to_base(&mut look);
        LookEdit::Cursor(CursorStyle::Underline).apply_to_base(&mut look);
        LookEdit::Reset(Field::Size).apply_to_base(&mut look);
        assert_eq!(look.font_size, TerminalLook::default().font_size);
        assert_eq!(look.cursor, CursorStyle::Underline);
        LookEdit::ResetAll.apply_to_base(&mut look);
        assert_eq!(look, TerminalLook::default());
    }

    #[test]
    fn base_edits_are_kept_in_range() {
        let mut look = TerminalLook::default();
        LookEdit::LineHeight(999).apply_to_base(&mut look);
        assert_eq!(look.line_height, *TerminalLook::LINE_HEIGHTS.end());
    }

    #[test]
    fn style_follows_the_app_theme_for_match_app() {
        let look = TerminalLook::default();
        assert_eq!(style(&look, &Theme::day()).colors, Theme::day().terminal);
        let nord = TerminalLook {
            scheme: "nord".into(),
            font_size: 15,
            line_height: 120,
            ..TerminalLook::default()
        };
        let s = style(&nord, &Theme::day());
        assert_eq!(s.colors, schemes::find("nord").unwrap().colors);
        assert_eq!(s.size, 15.0);
        assert!((s.line_height - 1.2).abs() < f32::EPSILON);
    }

    #[test]
    fn no_host_means_the_settings_look() {
        let settings = Settings::default();
        assert_eq!(for_host(&settings, None), settings.terminal.look);
    }
}

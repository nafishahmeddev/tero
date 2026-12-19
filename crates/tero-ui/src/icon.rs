//! Tero's icons: Lucide (ISC), stroked into the bundled `TeroIcons.ttf`.
//!
//! Variants are named for what they mean in Tero (`Host`, `Tunnel`,
//! `JumpHost`), never for the drawing, so a screen says what it shows and
//! the drawing behind a meaning can change in one place.
//!
//! Each entry is `Meaning => "lucide-name"`. The font holds each drawing
//! three times, stroked for 16, 20 and 24 px (1.5, 1.75 and 2 px lines),
//! and [`Icon::view`] draws the one made for the size asked. No icon is an
//! arrow: an icon says what a thing is, never which way it goes (the menu
//! caret, `ChevronDown`, is the one pointer). The font is built from this
//! table; after changing it run `python3 scripts/build-icon-font.py`.
use crate::style::text::Class;
use crate::{Element, fonts};
use iced::widget::text;

/// Declares [`Icon`] from one table, so the enum, its Lucide names and
/// [`Icon::ALL`] can never drift apart.
macro_rules! icons {
    ($($name:ident => $glyph:literal,)*) => {
        /// The icons Tero uses, by meaning.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Icon {
            $($name,)*
        }

        impl Icon {
            /// Every icon, in table order (the font's order).
            pub const ALL: &[Icon] = &[$(Icon::$name,)*];

            /// The Lucide drawing's name.
            pub const fn glyph(self) -> &'static str {
                match self {
                    $(Icon::$name => $glyph,)*
                }
            }
        }
    };
}

icons! {
    Add => "plus",
    Bell => "bell",
    Book => "book-open",
    Bookmark => "bookmark",
    Broadcast => "radio",
    Check => "check",
    ChevronDown => "chevron-down",
    ClosePane => "x",
    Close => "x",
    Cloud => "cloud",
    Command => "command",
    Connect => "plug",
    Copy => "copy",
    Cpu => "cpu",
    Day => "sun",
    Delete => "trash-2",
    Disconnect => "unplug",
    Download => "inbox",
    Drive => "hard-drive",
    Edit => "pencil",
    Error => "circle-x",
    File => "file",
    FileCode => "file-code",
    Files => "folder-open",
    Folder => "folder",
    Globe => "globe",
    Grid => "layout-grid",
    Group => "layers",
    Hide => "eye-off",
    History => "scroll-text",
    Home => "house",
    Host => "server",
    HostKey => "shield-check",
    Import => "package-open",
    Info => "info",
    JumpHost => "route",
    Key => "key-round",
    Link => "link",
    List => "list",
    Lock => "lock",
    Maximize => "maximize",
    Minus => "minus",
    More => "ellipsis",
    NewFolder => "folder-plus",
    NewTab => "panel-top",
    Night => "moon",
    Palette => "palette",
    ParentFolder => "folder-tree",
    Paste => "clipboard",
    PathSeparator => "slash",
    RemoteTunnel => "ethernet-port",
    Reset => "eraser",
    Restore => "minimize",
    Run => "play",
    Search => "search",
    Settings => "settings",
    Show => "eye",
    SidePanel => "panel-right",
    Snippet => "braces",
    Sort => "list-filter",
    Sparkle => "sparkles",
    Spinner => "loader-circle",
    SplitDown => "rows-2",
    SplitRight => "columns-2",
    Square => "square",
    Success => "circle-check",
    Tag => "tag",
    Terminal => "square-terminal",
    ThisComputer => "laptop",
    Tunnel => "cable",
    Upload => "send",
    User => "user",
    Safe => "lock-keyhole",
    Verified => "badge-check",
    Warning => "triangle-alert",
    Workspace => "layout-dashboard",
    Focus => "focus",
    SaveLayout => "save",
    Zap => "zap",
}

/// Optical sizes: drawings that fill Lucide's whole 20-unit live square
/// with a box (a server, a window, a grid) read a size larger than open
/// shapes (a key, an ×) at the same size, so the font draws them this
/// much smaller, about their centre. Read by scripts/build-icon-font.py;
/// every name here is in the table above (tested).
pub const OPTICAL: &[(&str, f32)] = &[
    ("server", 0.9),
    ("layout-grid", 0.9),
    ("panel-top", 0.9),
    ("panel-right", 0.9),
    ("rows-2", 0.9),
    ("columns-2", 0.9),
    ("square", 0.9),
    ("square-terminal", 0.9),
    ("lock-keyhole", 0.94),
];

/// Where the font's drawings start (Private Use Area).
const FIRST: u32 = 0xE000;
/// The pixel sizes the font strokes each drawing for, smallest first:
/// every icon slot in [`tokens::icon`](crate::tokens::icon).
const DESIGNS: [f32; 6] = crate::tokens::icon::DRAWN;

/// Which drawing serves `size`: the smallest made for at least that size,
/// so a drawing is only ever scaled down a little, never blown up; past
/// the largest, the largest.
fn design(size: f32) -> u32 {
    DESIGNS
        .iter()
        .position(|d| *d >= size)
        .unwrap_or(DESIGNS.len() - 1) as u32
}

impl Icon {
    /// The character for this icon drawn at `size` px.
    pub fn codepoint(self, size: f32) -> char {
        let cp = FIRST + DESIGNS.len() as u32 * self as u32 + design(size);
        char::from_u32(cp).unwrap_or('?')
    }

    /// The icon at `size` px, in the colour of `class`.
    pub fn view<'a, M: 'a>(self, size: f32, class: Class) -> Element<'a, M> {
        text(self.codepoint(size))
            .font(fonts::ICON)
            .size(size)
            .line_height(1.0)
            .class(class)
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The font's outline count from its `maxp` table.
    fn glyphs(font: &[u8]) -> usize {
        let be16 = |at: usize| u16::from_be_bytes([font[at], font[at + 1]]) as usize;
        let be32 = |at: usize| {
            u32::from_be_bytes([font[at], font[at + 1], font[at + 2], font[at + 3]]) as usize
        };
        (0..be16(4))
            .map(|i| 12 + 16 * i)
            .find(|&r| &font[r..r + 4] == b"maxp")
            .map(|r| be16(be32(r + 8) + 4))
            .unwrap_or(0)
    }

    /// Codepoints follow the table's order: a table changed without
    /// rebuilding the font shows every later icon as its neighbour.
    #[test]
    fn the_font_was_built_from_this_table() {
        let font = include_bytes!("../assets/fonts/TeroIcons.ttf");
        // Six outlines per icon, and the font's empty first glyph.
        assert_eq!(
            glyphs(font),
            Icon::ALL.len() * 6 + 1,
            "rebuild: scripts/build-icon-font.py"
        );
    }

    #[test]
    fn each_size_draws_the_drawing_made_for_it() {
        assert_eq!(design(12.0), 0);
        assert_eq!(design(14.0), 1);
        assert_eq!(design(15.0), 2);
        assert_eq!(design(16.0), 2);
        assert_eq!(design(20.0), 4);
        assert_eq!(design(28.0), 5);
        assert_eq!(design(40.0), 5);
    }

    #[test]
    fn every_icon_slot_has_an_outline_stroked_for_it() {
        use crate::tokens::icon::*;
        for slot in [
            XS, SM, MD, LG, XL, NAV, TOOL, PANEL_TAB, CHROME, TILE_SM, TILE_MD, TILE_LG,
        ] {
            assert!(
                DESIGNS.contains(&slot),
                "{slot} px has no outline of its own"
            );
        }
        // The font is built for these sizes (scripts/build-icon-font.py).
        assert_eq!(DESIGNS, [12.0, 14.0, 16.0, 18.0, 20.0, 28.0]);
    }

    #[test]
    fn every_icon_has_its_own_private_use_characters() {
        let mut seen = std::collections::HashSet::new();
        for i in Icon::ALL {
            for size in DESIGNS {
                let c = i.codepoint(size) as u32;
                assert!((0xE000..0xF500).contains(&c), "{i:?}");
                assert!(seen.insert(c), "{i:?} shares a character");
            }
        }
    }

    #[test]
    fn every_optical_size_names_a_drawing_in_the_table() {
        for (name, scale) in OPTICAL {
            assert!(Icon::ALL.iter().any(|i| i.glyph() == *name), "{name}");
            assert!((0.8..1.0).contains(scale), "{name}");
        }
    }

    #[test]
    fn no_icon_is_an_arrow() {
        // The same rule as scripts/build-icon-font.py: no drawing that
        // points or turns, bar the menu caret.
        const ARROWS: &[&str] = &[
            "arrow", "move", "corner", "chevron", "refresh", "rotate", "undo", "redo", "repeat",
            "forward", "reply", "external", "log-in", "log-out", "import", "upload", "download",
            "trending",
        ];
        const ENDS: &[&str] = &["-up", "-down", "-left", "-right"];
        const ALLOWED: &[&str] = &["chevron-down", "panel-right"];
        for i in Icon::ALL {
            let name = i.glyph();
            if ALLOWED.contains(&name) {
                continue;
            }
            // A panel that opens or closes draws a chevron on it.
            let panel_turn = (name.starts_with("panel-") || name.starts_with("sidebar-"))
                && (name.ends_with("-open") || name.ends_with("-close"));
            assert!(
                !ARROWS.iter().any(|a| name.contains(a))
                    && !ENDS.iter().any(|e| name.ends_with(e))
                    && !panel_turn,
                "{i:?} is drawn as {name}, an arrow"
            );
        }
    }

    #[test]
    fn the_table_is_in_the_enums_order() {
        for (n, i) in Icon::ALL.iter().enumerate() {
            assert_eq!(*i as usize, n);
        }
    }
}

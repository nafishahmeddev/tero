//! Operating-system marks (Simple Icons, CC0), from the bundled `Tero OS`
//! font built by `scripts/build-os-font.py`. One colour, tinted like any
//! icon, drawn in the same box as a Tero Icons glyph. Each mark carries its
//! system's brand colour (the published one) for its tile.
use crate::style::text::Class;
use crate::{Element, fonts};
use iced::widget::text;

/// Declares [`OsMark`] from one table; keep it in step with `OS_MARKS` in
/// the font build script.
macro_rules! marks {
    ($($name:ident => $label:literal, $cp:literal, $brand:literal,)*) => {
        /// A host's operating system, as a mark.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum OsMark {
            $($name,)*
        }

        impl OsMark {
            pub const ALL: &[OsMark] = &[$(OsMark::$name,)*];

            /// The system's name, as people write it.
            pub const fn name(self) -> &'static str {
                match self {
                    $(OsMark::$name => $label,)*
                }
            }

            /// The system's own brand colour: the fill of its tile.
            pub const fn brand(self) -> iced::Color {
                match self {
                    $(OsMark::$name => crate::theme::rgb($brand),)*
                }
            }

            const fn raw(self) -> u32 {
                match self {
                    $(OsMark::$name => $cp,)*
                }
            }
        }
    };
}

marks! {
    AlmaLinux => "AlmaLinux", 0xF500, 0x0F4266,
    Alpine => "Alpine Linux", 0xF501, 0x0D597F,
    Apple => "macOS", 0xF502, 0x1D1D1F,
    Arch => "Arch Linux", 0xF503, 0x1793D1,
    CentOs => "CentOS", 0xF504, 0x262577,
    Debian => "Debian", 0xF505, 0xA81D33,
    Fedora => "Fedora", 0xF506, 0x51A2DA,
    FreeBsd => "FreeBSD", 0xF507, 0xAB2B28,
    Gentoo => "Gentoo", 0xF508, 0x54487A,
    Kali => "Kali Linux", 0xF509, 0x268BEE,
    Linux => "Linux", 0xF50A, 0x3A3F4B,
    Mint => "Linux Mint", 0xF50B, 0x5BA142,
    Manjaro => "Manjaro", 0xF50C, 0x35BF5C,
    NixOs => "NixOS", 0xF50D, 0x5277C3,
    OpenSuse => "openSUSE", 0xF50E, 0x73BA25,
    RaspberryPi => "Raspberry Pi OS", 0xF50F, 0xA22846,
    RedHat => "Red Hat", 0xF510, 0xEE0000,
    Rocky => "Rocky Linux", 0xF511, 0x10B981,
    Ubuntu => "Ubuntu", 0xF512, 0xE95420,
}

impl OsMark {
    pub const fn codepoint(self) -> char {
        match char::from_u32(self.raw()) {
            Some(c) => c,
            None => '?',
        }
    }

    /// The mark at `size`, in the colour of `class`.
    pub fn view<'a, M: 'a>(self, size: f32, class: Class) -> Element<'a, M> {
        text(self.codepoint())
            .font(fonts::OS)
            .size(size)
            .line_height(1.0)
            .class(class)
            .into()
    }
}

/// What an icon tile shows: an icon, or an operating system's mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Glyph {
    Icon(crate::Icon),
    Os(OsMark),
    /// A safe item with no brand of its own (a host whose system is not
    /// known yet, a group): the icon in white on deep Sapphire, in both
    /// modes, so unbranded items still wear Tero's colour.
    Plain(crate::Icon),
}

/// A [`Glyph::Plain`] tile: Sapphire 800, deep enough for a white glyph
/// at over 9:1.
pub const PLAIN_BRAND: iced::Color = crate::theme::brand::ACTIVE.ramp[8];

impl Glyph {
    /// The glyph at UI size, in the colour of `class`.
    pub fn view<'a, M: 'a>(self, size: f32, class: Class) -> Element<'a, M> {
        match self {
            Glyph::Icon(icon) => icon.view(size, class),
            Glyph::Os(mark) => mark.view(size, class),
            Glyph::Plain(icon) => icon.view(size, class),
        }
    }
}

impl From<crate::Icon> for Glyph {
    fn from(icon: crate::Icon) -> Self {
        Glyph::Icon(icon)
    }
}

impl From<OsMark> for Glyph {
    fn from(mark: OsMark) -> Self {
        Glyph::Os(mark)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_have_their_own_codepoints() {
        for (i, a) in OsMark::ALL.iter().enumerate() {
            assert!((0xF500..=0xF5FF).contains(&a.raw()), "{a:?}");
            for b in &OsMark::ALL[i + 1..] {
                assert_ne!(a.raw(), b.raw(), "{a:?} and {b:?}");
            }
        }
    }
}

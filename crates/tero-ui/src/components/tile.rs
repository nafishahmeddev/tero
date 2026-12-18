//! The square that pictures a thing: a host's OS in its brand colour, a
//! group, a key. Filled, rounded, the glyph in white on a brand colour or
//! in the tone on its soft tint.
use super::Presence;
use super::presence_badge;
use crate::style::{container::Class, text::Class as TextClass};
use crate::{Element, Glyph, Tone, tokens};
use iced::alignment;
use iced::widget::{container, stack};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TileSize {
    /// Dense rows (a choice in a first-run list).
    Xs,
    /// Rows and panel headers.
    Sm,
    /// Cards.
    #[default]
    Md,
    /// Empty states.
    Lg,
}

impl TileSize {
    /// The tile's side, its line icon's size and its OS mark's size.
    fn extent(self) -> (f32, f32, f32) {
        use tokens::{icon, size};
        match self {
            TileSize::Xs => (size::TILE_XS, icon::SM, size::MARK_XS),
            TileSize::Sm => (size::TILE_SM, icon::TILE_SM, size::MARK_SM),
            TileSize::Md => (size::TILE_MD, icon::TILE_MD, size::MARK_MD),
            TileSize::Lg => (size::TILE_LG, icon::TILE_LG, size::MARK_LG),
        }
    }
}

/// A tile for `glyph`: an OS mark fills it with the system's
/// brand colour; an icon is solid white on `tone`'s solid colour, or, for
/// [`Tone::Neutral`] (empty states, plain things), solid in the text
/// colour on a quiet fill.
pub fn tile<'a, M: 'a>(glyph: impl Into<Glyph>, tone: Tone, size: TileSize) -> Element<'a, M> {
    let (extent, px, mark_px) = size.extent();
    let (inner, class) = match glyph.into() {
        Glyph::Os(mark) => (
            mark.view(mark_px, TextClass::OnBrand),
            Class::Brand(mark.brand()),
        ),
        Glyph::Plain(icon) => (
            icon.view(px, TextClass::OnBrand),
            Class::Brand(crate::os_mark::PLAIN_BRAND),
        ),
        Glyph::Icon(icon) if tone == Tone::Neutral => {
            (icon.view(px, TextClass::Primary), Class::Tint(tone))
        }
        Glyph::Icon(icon) => (icon.view(px, TextClass::OnBrand), Class::Solid(tone)),
    };
    container(inner)
        .width(extent)
        .height(extent)
        .center_x(extent)
        .center_y(extent)
        .class(class)
        .into()
}

/// A tile for something not reached yet: `glyph` muted on a quiet fill,
/// whatever its own colour (a route's hosts ahead).
pub fn quiet_tile<'a, M: 'a>(glyph: impl Into<Glyph>, size: TileSize) -> Element<'a, M> {
    let (extent, px, mark_px) = size.extent();
    let inner = match glyph.into() {
        Glyph::Os(mark) => mark.view(mark_px, TextClass::Muted),
        Glyph::Icon(icon) => icon.view(px, TextClass::Muted),
        Glyph::Plain(icon) => icon.view(px, TextClass::Muted),
    };
    container(inner)
        .width(extent)
        .height(extent)
        .center_x(extent)
        .center_y(extent)
        .class(Class::Tint(Tone::Neutral))
        .into()
}

/// A tile with a session's presence as a badge on its corner (nothing
/// when idle).
pub fn tile_with_presence<'a, M: 'a>(
    glyph: impl Into<Glyph>,
    tone: Tone,
    size: TileSize,
    presence: Presence,
) -> Element<'a, M> {
    let (extent, ..) = size.extent();
    stack![
        tile(glyph, tone, size),
        container(presence_badge(presence))
            .width(extent)
            .height(extent)
            .align_x(alignment::Horizontal::Right)
            .align_y(alignment::Vertical::Bottom),
    ]
    .into()
}

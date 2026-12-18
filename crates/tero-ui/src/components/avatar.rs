use crate::style::{container::Class, text::Class as TextClass};
use crate::{Element, Glyph, Tone, tokens};
use iced::widget::container;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AvatarSize {
    Sm,
    #[default]
    Md,
    Lg,
}

/// Rounded icon tile tinted by tone (host OS, key type, empty states).
/// The large size draws icons in duotone.
pub fn avatar<'a, M: 'a>(glyph: impl Into<Glyph>, tone: Tone, size: AvatarSize) -> Element<'a, M> {
    let (box_, px) = match size {
        AvatarSize::Sm => (tokens::size::AVATAR_SM, tokens::icon::SM),
        AvatarSize::Md => (tokens::size::AVATAR_MD, tokens::icon::MD),
        AvatarSize::Lg => (tokens::size::AVATAR_LG, tokens::icon::XL),
    };
    let inner = match glyph.into() {
        Glyph::Icon(icon) => icon.view(px, TextClass::Inherit),
        Glyph::Os(mark) => mark.view(px, TextClass::Inherit),
        Glyph::Plain(icon) => icon.view(px, TextClass::Inherit),
    };
    container(inner)
        .width(box_)
        .height(box_)
        .center_x(box_)
        .center_y(box_)
        .class(Class::Avatar(tone))
        .into()
}

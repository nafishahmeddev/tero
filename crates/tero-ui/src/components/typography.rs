//! The type ramp. Each helper returns a plain iced `Text`, so callers can
//! still chain `.class(...)`, `.width(...)` etc.
use crate::style::text::Class;
use crate::{Theme, fonts, tokens};
use iced::Length;
use iced::widget::{Text, text};

pub type T<'a> = Text<'a, Theme, iced::Renderer>;

pub fn display<'a>(s: impl text::IntoFragment<'a>) -> T<'a> {
    text(s)
        .size(tokens::text::DISPLAY)
        .font(fonts::UI_BOLD)
        .class(Class::Primary)
}

pub fn title<'a>(s: impl text::IntoFragment<'a>) -> T<'a> {
    text(s)
        .size(tokens::text::TITLE)
        .font(fonts::UI_SEMIBOLD)
        .class(Class::Primary)
}

pub fn heading<'a>(s: impl text::IntoFragment<'a>) -> T<'a> {
    text(s)
        .size(tokens::text::HEADING)
        .font(fonts::UI_SEMIBOLD)
        .class(Class::Primary)
}

pub fn body<'a>(s: impl text::IntoFragment<'a>) -> T<'a> {
    text(s)
        .size(tokens::text::BODY)
        .font(fonts::UI)
        .class(Class::Secondary)
}

pub fn label<'a>(s: impl text::IntoFragment<'a>) -> T<'a> {
    text(s).size(tokens::text::BODY).font(fonts::UI_MEDIUM)
}

pub fn small<'a>(s: impl text::IntoFragment<'a>) -> T<'a> {
    text(s)
        .size(tokens::text::SMALL)
        .font(fonts::UI)
        .class(Class::Muted)
}

/// Small, medium-weight, uppercase-intended section caption.
pub fn caption<'a>(s: impl text::IntoFragment<'a>) -> T<'a> {
    text(s)
        .size(tokens::text::CAPTION)
        .font(fonts::UI_SEMIBOLD)
        .class(Class::Muted)
}

/// Label above a form control.
pub fn field_label<'a>(s: impl text::IntoFragment<'a>) -> T<'a> {
    label(s).size(tokens::text::SMALL).class(Class::Secondary)
}

pub fn mono<'a>(s: impl text::IntoFragment<'a>) -> T<'a> {
    text(s).size(tokens::text::MONO).font(fonts::MONO)
}

/// Small monospaced text: a fingerprint, an error's own words, a log
/// line. Breaks anywhere, since such strings have no spaces to break at.
pub fn mono_small<'a>(s: impl text::IntoFragment<'a>) -> T<'a> {
    text(s)
        .size(tokens::text::SMALL)
        .font(fonts::MONO)
        .wrapping(text::Wrapping::WordOrGlyph)
}

/// A size and face from the type ramp, for text that is laid out by
/// measuring it ([`fit`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Type {
    pub size: f32,
    pub font: iced::Font,
}

impl Type {
    pub const BODY: Type = Type {
        size: tokens::text::BODY,
        font: fonts::UI,
    };
    pub const LABEL: Type = Type {
        size: tokens::text::BODY,
        font: fonts::UI_MEDIUM,
    };
    pub const SMALL: Type = Type {
        size: tokens::text::SMALL,
        font: fonts::UI,
    };
    pub const SMALL_LABEL: Type = Type {
        size: tokens::text::SMALL,
        font: fonts::UI_MEDIUM,
    };
    pub const SMALL_STRONG: Type = Type {
        size: tokens::text::SMALL,
        font: fonts::UI_SEMIBOLD,
    };
    pub const SMALL_MONO: Type = Type {
        size: tokens::text::SMALL,
        font: fonts::MONO,
    };
    pub const CAPTION: Type = Type {
        size: tokens::text::CAPTION,
        font: fonts::UI,
    };
    pub const CAPTION_MONO: Type = Type {
        size: tokens::text::CAPTION,
        font: fonts::MONO,
    };
}

/// One line that fits its width: when it is too long, it ends in "…".
/// For names, addresses, paths and tabs.
pub fn fit<'a, M: 'a>(s: impl Into<String>, ty: Type, class: Class) -> crate::Element<'a, M> {
    fit_tail(s, "", ty, class)
}

/// [`fit`] with a `tail` that is never cut ("(2)", "+1"): only `s`
/// shortens, so "deploy@build-ru… (2)".
pub fn fit_tail<'a, M: 'a>(
    s: impl Into<String>,
    tail: impl Into<String>,
    ty: Type,
    class: Class,
) -> crate::Element<'a, M> {
    let s: String = s.into();
    let tail: String = tail.into();
    iced::widget::responsive(move |space| {
        text(ellipsize_before(&s, &tail, ty, space.width))
            .size(ty.size)
            .font(ty.font)
            .class(class)
            .wrapping(text::Wrapping::None)
            .into()
    })
    .height(Length::Shrink)
    .into()
}

/// One line as wide as its text, up to `max`: past that it ends in "…".
/// For labels that should hug their content (tabs, chips).
pub fn clamp<'a>(s: &str, ty: Type, max: f32) -> T<'a> {
    clamp_tail(s, "", ty, max)
}

/// [`clamp`] with a `tail` that is never cut, as [`fit_tail`].
pub fn clamp_tail<'a>(s: &str, tail: &str, ty: Type, max: f32) -> T<'a> {
    text(ellipsize_before(s, tail, ty, max))
        .size(ty.size)
        .font(ty.font)
        .wrapping(text::Wrapping::None)
}

/// `s` then `tail`, in `width`: `s` shortens with "…" and the tail stays
/// whole.
pub fn ellipsize_before(s: &str, tail: &str, ty: Type, width: f32) -> String {
    if tail.is_empty() {
        return ellipsize(s, ty, width);
    }
    let tail = format!(" {tail}");
    let room = (width - measure(&tail, ty)).max(0.0);
    format!("{}{tail}", ellipsize(s, ty, room))
}

/// The longest start of `s` that, with "…", fits in `width`.
fn ellipsize(s: &str, ty: Type, width: f32) -> String {
    let fits = |t: &str| measure(t, ty) <= width;
    if fits(s) {
        return s.to_owned();
    }
    let ends: Vec<usize> = s.char_indices().map(|(i, _)| i).skip(1).collect();
    // Binary search the cut: everything before `lo` fits.
    let (mut lo, mut hi) = (0usize, ends.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if fits(&format!("{}…", s[..ends[mid - 1]].trim_end())) {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    match lo {
        0 => "…".to_owned(),
        n => format!("{}…", s[..ends[n - 1]].trim_end()),
    }
}

/// The width `s` takes, set in `ty` on one line.
pub fn measure(s: &str, ty: Type) -> f32 {
    use iced::advanced::text::Paragraph as _;
    let p = iced::advanced::graphics::text::Paragraph::with_text(iced::advanced::Text {
        content: s,
        bounds: iced::Size::INFINITE,
        size: ty.size.into(),
        line_height: text::LineHeight::default(),
        font: ty.font,
        align_x: text::Alignment::Default,
        align_y: iced::alignment::Vertical::Top,
        shaping: text::Shaping::Advanced,
        wrapping: text::Wrapping::None,
    });
    p.min_width()
}

/// One line of monospace text that fits its width by cutting out the
/// middle (`admin@…0.1.21`), so both ends of an address stay readable.
pub fn mono_fit<'a, M: 'a>(s: String, size: f32, class: Class) -> crate::Element<'a, M> {
    iced::widget::responsive(move |space| {
        let fits = (space.width / (size * tokens::text::MONO_ADVANCE))
            .floor()
            .max(0.0) as usize;
        text(crate::format::middle_ellipsis(&s, fits))
            .size(size)
            .font(fonts::MONO)
            .class(class)
            .wrapping(text::Wrapping::None)
            .into()
    })
    .height(Length::Shrink)
    .into()
}

//! The small parts the pieces in the terminal ([`super::inline`]) share:
//! AI's mark, "Thinking" while the model works, and a quiet tag.
//!
//! Motion is drawn from `t`, seconds on the app's clock: the app asks for
//! frames only while something is working and on screen, and under Reduce
//! Motion passes a fixed `t` and asks for none.
use super::typography;
use crate::style::{container::Class, text::Class as TextClass};
use crate::theme::ai::{mix, motion};
use crate::{Element, Icon, Theme, Tone, fonts, tokens};
use iced::widget::text::Span;
use iced::widget::{container, rich_text, row, span};
use iced::{Font, alignment};

/// The mark AI's pieces start with: the sparkle in the accent, at the
/// size of the icons beside it.
pub fn mark<'a, M: 'a>() -> Element<'a, M> {
    Icon::Sparkle.view(tokens::icon::SM, TextClass::Tone(Tone::Accent))
}

/// The words with a band of light passing over them, from the quiet
/// text colour to the accent and back.
pub fn thinking<'a, M: 'a>(theme: &Theme, t: f32, words: &'a str) -> Element<'a, M> {
    let c = &theme.colors;
    let n = words.chars().count();
    let spans: Vec<Span<'a, (), Font>> = words
        .char_indices()
        .enumerate()
        .map(|(i, (at, ch))| {
            span(&words[at..at + ch.len_utf8()])
                .font(fonts::UI_MEDIUM)
                .color(mix(c.text_muted, c.accent.solid, motion::shimmer(t, i, n)))
        })
        .collect();
    rich_text(spans).size(tokens::text::SMALL).into()
}

/// What a request was about, as a quiet chip after it: the failed
/// command (`command`, in the terminal font), or how much output was
/// selected.
pub fn attached<'a, M: 'a>(label: impl Into<String>, command: bool) -> Element<'a, M> {
    let label = label.into();
    let words: Element<'a, M> = if command {
        typography::mono_small(label)
            .class(TextClass::Secondary)
            .into()
    } else {
        typography::small(label).class(TextClass::Secondary).into()
    };
    container(
        row![
            Icon::Terminal.view(tokens::icon::XS, TextClass::Muted),
            words,
        ]
        .spacing(tokens::space::XS)
        .align_y(alignment::Vertical::Center),
    )
    .padding(tokens::inset::CHIP)
    .class(Class::Tint(Tone::Neutral))
    .into()
}

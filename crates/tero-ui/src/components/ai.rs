//! The AI layer's parts: the ring and glow around a working AI surface,
//! the assistant's mark, the thinking and streaming states, bubbles for
//! what was asked and what came back, and suggested requests.
//!
//! Only AI surfaces use these (docs/design-system.md, "AI layer"). Motion
//! is drawn from `t`, seconds on the app's clock: the app asks for frames
//! only while an AI surface is working and on screen, and under Reduce
//! Motion passes a fixed `t` and asks for none.
use super::{Button, typography};
use crate::style::{button::Class as Btn, container::Class, text::Class as TextClass};
use crate::theme::ai::{AiLook, mix, motion};
use crate::{Element, Icon, Theme, fonts, tokens};
use iced::widget::text::{Span, Wrapping};
use iced::widget::{button, column, container, rich_text, row, space, span};
use iced::{Font, Length, alignment, border};

/// `content` inside the AI ring: at rest a faint ring; while `active`
/// the ring lights (Aurora: turning Sapphire to Iris) and a soft glow
/// breathes around it.
pub fn ai_ring<'a, M: 'a>(
    look: AiLook,
    t: f32,
    active: bool,
    content: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    let ring = container(
        container(content)
            .width(Length::Fill)
            .class(Class::AiSurface),
    )
    .padding(tokens::ai::RING)
    .width(Length::Fill)
    .class(Class::AiRing {
        look,
        angle: motion::ring_angle(t),
        glow: motion::glow(t),
        active,
    });
    if active && look == AiLook::Aurora {
        // A second, wider light in Iris behind the Sapphire one.
        container(ring)
            .width(Length::Fill)
            .class(Class::AiHalo {
                glow: motion::glow(t),
            })
            .into()
    } else {
        ring.into()
    }
}

/// The assistant's mark: a round tile with the sparkle every AI surface
/// is known by. `live` circles it in the glowing ring while it works.
pub fn assistant_mark<'a, M: 'a>(look: AiLook, size: f32, t: f32, live: bool) -> Element<'a, M> {
    let glyph = if size >= tokens::ai::MARK_LARGE {
        tokens::icon::LG
    } else {
        tokens::icon::SM
    };
    let tile = container(Icon::Sparkle.view(glyph, TextClass::Inherit))
        .center(size)
        .class(Class::AiMark(look));
    if live {
        container(tile)
            .padding(tokens::ai::RING)
            .class(Class::AiRing {
                look,
                angle: motion::ring_angle(t),
                glow: motion::glow(t),
                active: true,
            })
            .into()
    } else {
        tile.into()
    }
}

/// Three dots rising in turn, then the words with a band of light
/// passing over them.
pub fn thinking<'a, M: 'a>(theme: &Theme, t: f32, words: &'a str) -> Element<'a, M> {
    let ai = theme.ai();
    let quiet = theme.colors.text_muted;
    let dots = row((0..3).map(|i| {
        container(space())
            .width(tokens::ai::DOT)
            .height(tokens::ai::DOT)
            .class(Class::AiDot {
                at: i as f32 / 2.0,
                alpha: motion::dot(t, i),
            })
            .into()
    }))
    .spacing(tokens::space::XS)
    .align_y(alignment::Vertical::Center);
    let n = words.chars().count();
    let spans: Vec<Span<'a, (), Font>> = words
        .char_indices()
        .enumerate()
        .map(|(i, (at, ch))| {
            let lit = motion::shimmer(t, i, n);
            span(&words[at..at + ch.len_utf8()])
                .font(fonts::UI_MEDIUM)
                .color(mix(quiet, ai.at(i as f32 / n.max(1) as f32), lit))
        })
        .collect();
    row![dots, rich_text(spans).size(tokens::text::SMALL)]
        .spacing(tokens::space::SM)
        .align_y(alignment::Vertical::Center)
        .into()
}

/// A model's text as it arrives: paragraphs and `code` as in
/// [`super::prose`], the newest characters fading in, and the accent
/// caret where the next ones will land. `since` is how long ago the last
/// piece came.
pub fn streaming<'a, M: 'a>(theme: &Theme, text: &'a str, since: f32) -> Element<'a, M> {
    let c = &theme.colors;
    let ai = theme.ai();
    let tail_from = text
        .char_indices()
        .rev()
        .nth(tokens::ai::TAIL.saturating_sub(1))
        .map_or(0, |(i, _)| i);
    let (settled, tail) = text.split_at(tail_from);
    let mut col = column![].spacing(tokens::space::SM);
    let paras: Vec<&str> = settled.split("\n\n").collect();
    let last = paras.len() - 1;
    for (k, para) in paras.into_iter().enumerate() {
        let mut spans = code_spans(theme, para);
        if k == last {
            let n = tail.chars().count();
            for (j, (at, ch)) in tail.char_indices().enumerate() {
                // The newest letter is the youngest.
                let age = since + (n - 1 - j) as f32 * tokens::ai::FADE_IN / n.max(1) as f32;
                spans.push(
                    span(&tail[at..at + ch.len_utf8()])
                        .font(fonts::UI)
                        .color(c.text.scale_alpha(motion::arrival(age))),
                );
            }
            spans.push(span(" ▍").font(fonts::UI).color(ai.start));
        }
        col = col.push(
            rich_text(spans)
                .size(tokens::text::BODY)
                .line_height(tokens::text::PROSE_LINE)
                .wrapping(Wrapping::WordOrGlyph),
        );
    }
    col.into()
}

/// `para` as spans: plain words in the interface font, `code` in the
/// terminal font on a quiet fill.
pub(super) fn code_spans<'a>(theme: &Theme, para: &'a str) -> Vec<Span<'a, (), Font>> {
    let c = &theme.colors;
    para.split('`')
        .enumerate()
        .filter(|(_, s)| !s.is_empty())
        .map(|(i, s)| {
            if i % 2 == 1 {
                span(s)
                    .font(fonts::MONO)
                    .color(c.text)
                    .background(c.surface_3)
                    .border(border::rounded(tokens::radius::XS))
                    .padding(tokens::inset::CODE_SPAN)
            } else {
                span(s).font(fonts::UI).color(c.text)
            }
        })
        .collect()
}

/// What the person asked, at the right of the thread on the accent's
/// tint.
pub fn bubble_mine<'a, M: 'a>(content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    let content = content.into();
    row![
        space::horizontal().width(Length::FillPortion(share(false))),
        container(
            container(content)
                .padding(tokens::ai::BUBBLE_PAD)
                .class(Class::BubbleMine)
        )
        .align_right(Length::FillPortion(share(true))),
    ]
    .into()
}

/// The thread's split between the room left free beside a person's
/// bubble and the bubble's own room, in whole parts.
fn share(bubble: bool) -> u16 {
    let parts = (tokens::ai::BUBBLE_SHARE * 100.0).round() as u16;
    if bubble { parts } else { 100 - parts }
}

/// What came back, at the left with the assistant's mark beside it;
/// `live` lights the mark while the answer is still coming.
pub fn bubble_theirs<'a, M: 'a>(
    look: AiLook,
    t: f32,
    live: bool,
    content: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    row![
        assistant_mark(look, tokens::ai::MARK, t, live),
        container(content)
            .padding(tokens::ai::BUBBLE_PAD)
            .width(Length::Fill)
            .class(Class::BubbleTheirs),
    ]
    .spacing(tokens::space::SM)
    .into()
}

/// A request to send with one press: a quiet pill.
pub fn suggestion<'a, M: Clone + 'a>(label: &'a str, on_press: M) -> Element<'a, M> {
    super::reachable(
        button(
            iced::widget::text(label)
                .size(tokens::text::SMALL)
                .font(fonts::UI_MEDIUM),
        )
        .padding(tokens::inset::CHIP)
        .class(Btn::AiChip)
        .on_press(on_press),
    )
    .radius(Btn::AiChip.radius())
    .into()
}

/// Where a conversation starts: the mark, what can be asked, and a few
/// requests to send with one press.
pub fn starters<'a, M: Clone + 'a>(
    look: AiLook,
    title: &'a str,
    line: &'a str,
    picks: Vec<(&'a str, M)>,
) -> Element<'a, M> {
    column![
        assistant_mark(look, tokens::ai::MARK_LARGE, 0.0, false),
        column![
            typography::heading(title).class(TextClass::Primary),
            typography::small(line),
        ]
        .spacing(tokens::space::XS),
        row(picks.into_iter().map(|(l, m)| suggestion(l, m)))
            .spacing(tokens::space::XS)
            .wrap()
            .vertical_spacing(tokens::space::XS),
    ]
    .spacing(tokens::space::MD)
    .into()
}

/// What the person's request was about: a few lines of the selection or
/// the failed command, in the terminal font.
pub fn quote<'a, M: 'a>(text: &'a str) -> Element<'a, M> {
    typography::mono_small(text)
        .class(TextClass::Secondary)
        .wrapping(Wrapping::WordOrGlyph)
        .into()
}

/// Ghost button for a bubble's actions, small.
pub(super) fn quiet<'a, M: Clone + 'a>(label: &'a str, icon: Icon, on_press: M) -> Button<'a, M> {
    Button::ghost(label)
        .icon(icon)
        .size(super::Size::Sm)
        .on_press(on_press)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bubble_leaves_room_beside_it() {
        assert_eq!(share(true) + share(false), 100);
        assert!(share(true) > share(false));
    }
}

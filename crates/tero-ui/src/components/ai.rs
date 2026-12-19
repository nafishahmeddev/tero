//! The AI layer's parts: the block every AI surface sits in, its mark,
//! the progress line and "Thinking" while the model works, text as it
//! streams in, and what a request was about.
//!
//! AI blocks dock under the terminal like the rest of a session's bars,
//! on the same surfaces, type and accent (docs/design-system.md, "AI
//! layer"). Motion is drawn from `t`, seconds on the app's clock: the
//! app asks for frames only while a block is working and on screen, and
//! under Reduce Motion passes a fixed `t` and asks for none.
use super::{Button, typography};
use crate::style::{container::Class, text::Class as TextClass};
use crate::theme::ai::{mix, motion};
use crate::{Element, Icon, Theme, Tone, fonts, tokens};
use iced::widget::text::{Span, Wrapping};
use iced::widget::{Column, column, container, rich_text, row, space, span};
use iced::{Font, Length, alignment, border};

/// The mark an AI block starts with: the sparkle in the accent, at the
/// size of the icons beside it.
pub fn mark<'a, M: 'a>() -> Element<'a, M> {
    Icon::Sparkle.view(tokens::icon::SM, TextClass::Tone(Tone::Accent))
}

/// The block an AI surface sits in: `head` on the mark's line, then
/// `body` under it, lined up with the text after the mark. While `busy`
/// a progress line runs along its top edge; while `focused` it is ringed
/// in the accent, as a field with the keyboard is.
pub fn ai_block<'a, M: 'a>(
    t: f32,
    focused: bool,
    busy: bool,
    head: impl Into<Element<'a, M>>,
    body: Option<Element<'a, M>>,
) -> Element<'a, M> {
    let mut inner = Column::new()
        .push(
            row![mark(), container(head).width(Length::Fill)]
                .spacing(tokens::space::SM)
                .align_y(alignment::Vertical::Center),
        )
        .spacing(tokens::space::MD);
    if let Some(body) = body {
        inner = inner.push(
            row![
                space().width(tokens::icon::SM),
                container(body).width(Length::Fill)
            ]
            .spacing(tokens::space::SM),
        );
    }
    // The mark lines up with the terminal's text above (the same inset).
    container(column![
        progress(t, busy),
        container(inner).padding(iced::Padding {
            top: tokens::space::SM,
            right: tokens::space::LG,
            bottom: tokens::space::MD,
            left: tokens::space::LG,
        }),
    ])
    .width(Length::Fill)
    .class(Class::AiBlock { focused })
    .into()
}

/// The line along a block's top edge: a lit segment crossing it while
/// `busy`, nothing (the same height) otherwise, so the block never moves.
/// It is inset by the corner radius so it runs along the straight edge.
pub fn progress<'a, M: 'a>(t: f32, busy: bool) -> Element<'a, M> {
    let h = tokens::ai::PROGRESS_HEIGHT;
    if !busy {
        return space().height(h).into();
    }
    let (from, to) = motion::progress(t);
    // Shares as whole parts of a thousand.
    let part = |x: f32| (x * 1000.0).round() as u16;
    let (a, b) = (part(from), part(to));
    let mut track = row![].height(h);
    if a > 0 {
        track = track.push(space().width(Length::FillPortion(a)));
    }
    if b > a {
        track = track.push(
            container(space())
                .width(Length::FillPortion(b - a))
                .height(h)
                .class(Class::AiProgress),
        );
    }
    if b < 1000 {
        track = track.push(space().width(Length::FillPortion(1000 - b)));
    }
    container(track)
        .padding([0.0, tokens::radius::LG])
        .width(Length::Fill)
        .into()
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

/// A model's text as it arrives: paragraphs and `code` as in
/// [`super::prose`], the newest characters fading in, and the accent
/// caret where the next ones will land. `since` is how long ago the last
/// piece came.
pub fn streaming<'a, M: 'a>(theme: &Theme, text: &'a str, since: f32) -> Element<'a, M> {
    let c = &theme.colors;
    let tail_from = fading_from(text);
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
            spans.push(span(" ▍").font(fonts::UI).color(c.accent.solid));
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

/// Where the still-fading tail of streamed `text` starts: its last
/// [`tokens::ai::TAIL`] characters, never reaching back over a `` ` ``,
/// so a code span stays whole on the settled side.
fn fading_from(text: &str) -> usize {
    let from = text
        .char_indices()
        .rev()
        .nth(tokens::ai::TAIL.saturating_sub(1))
        .map_or(0, |(i, _)| i);
    match text[from..].rfind('`') {
        Some(k) => from + k + 1,
        None => from,
    }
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

/// A request to send with one press.
pub fn suggestion<'a, M: Clone + 'a>(label: &'a str, on_press: M) -> Element<'a, M> {
    Button::ghost(label)
        .size(super::Size::Sm)
        .on_press(on_press)
        .into()
}

#[cfg(test)]
mod tests {
    use super::fading_from;
    use crate::tokens::ai::TAIL;

    #[test]
    fn the_fading_tail_never_splits_a_code_span() {
        let plain = "The API gave up waiting for the billing service";
        assert_eq!(plain[fading_from(plain)..].chars().count(), TAIL);
        let code = "shows why: `billing-svc` is ina";
        let tail = &code[fading_from(code)..];
        assert!(!tail.contains('`'));
        assert_eq!(tail, " is ina");
        assert_eq!(fading_from("ab"), 0);
    }
}

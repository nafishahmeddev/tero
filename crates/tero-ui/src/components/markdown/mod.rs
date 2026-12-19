//! A model's answer as it is written: headings, lists, tables, quotes,
//! and code with its language and what can be done with it. Links show
//! their address and are not pressed: the text can hold words that came
//! from a server.
mod doc;
mod highlight;
mod pick;

pub use doc::{Align, Block, Run, parse, parse_partial};

use super::{Button, Size, tip, typography};
use crate::style::{button::Class as Btn, container::Class};
use crate::theme::ai::motion;
use crate::{Element, Icon, Theme, fonts, tokens};
use highlight::Tint;
use iced::widget::text::{Span, Wrapping};
use iced::widget::tooltip::Position;
use iced::widget::{Column, column, container, responsive, rich_text, row, rule, space, span};
use iced::{Color, Font, Length, alignment, border};
use pick::Words;

/// Copies a piece of code in an answer.
pub type OnCopy<'a, M> = Box<dyn Fn(String) -> M + 'a>;

/// A whole answer. Its text can be selected: `on_pick` hears what is.
pub fn markdown<'a, M: Clone + 'a>(
    theme: &Theme,
    text: &str,
    on_copy: Option<&OnCopy<'_, M>>,
    on_pick: impl Fn(Option<String>) -> M + 'a,
) -> Element<'a, M> {
    pick::pickable(column_of(theme, &parse(text), false, on_copy), on_pick)
}

/// An answer as it arrives: its newest letters fading in, then the caret.
/// `since` is how long ago the last piece came.
pub fn markdown_partial<'a, M: Clone + 'a>(
    theme: &Theme,
    text: &str,
    since: f32,
) -> Element<'a, M> {
    let mut blocks = parse_partial(text);
    arrive(&mut blocks, since);
    column_of(theme, &blocks, false, None)
}

/// Marks the newest letters of `blocks` with their age, and puts the
/// caret after them.
fn arrive(blocks: &mut Vec<Block>, since: f32) {
    let caret = Run {
        text: " ▍".into(),
        caret: true,
        ..Run::default()
    };
    match blocks.last_mut() {
        Some(Block::Heading(_, runs) | Block::Paragraph(runs)) => {
            // Code stays whole on its fill.
            if let Some(last) = runs.pop_if(|r| !r.code) {
                let n = last.text.chars().count();
                let keep = n.saturating_sub(tokens::ai::TAIL);
                let at = last
                    .text
                    .char_indices()
                    .nth(keep)
                    .map_or(last.text.len(), |(i, _)| i);
                let (settled, tail) = last.text.split_at(at);
                if !settled.is_empty() {
                    runs.push(Run {
                        text: settled.into(),
                        ..last.clone()
                    });
                }
                let fresh = n - keep;
                for (i, c) in tail.chars().enumerate() {
                    let older = (fresh - 1 - i) as f32 / fresh as f32;
                    runs.push(Run {
                        text: c.into(),
                        age: Some(since + older * tokens::ai::FADE_IN),
                        ..last.clone()
                    });
                }
            }
            runs.push(caret);
        }
        Some(Block::List { items, .. }) => match items.last_mut() {
            Some(item) => arrive(item, since),
            None => blocks.push(Block::Paragraph(vec![caret])),
        },
        Some(Block::Quote(inner)) => arrive(inner, since),
        // Code and tables show growth by themselves.
        Some(Block::Code { .. } | Block::Table { .. }) => {}
        Some(Block::Rule) | None => blocks.push(Block::Paragraph(vec![caret])),
    }
}

fn column_of<'a, M: Clone + 'a>(
    theme: &Theme,
    blocks: &[Block],
    tight: bool,
    on_copy: Option<&OnCopy<'_, M>>,
) -> Element<'a, M> {
    let mut col = Column::new().width(Length::Fill);
    for (i, b) in blocks.iter().enumerate() {
        if i > 0 {
            // A heading sits with what it heads.
            let gap = match (&blocks[i - 1], b) {
                (_, Block::Heading(..)) => tokens::space::LG,
                (Block::Heading(..), _) => tokens::space::XS,
                // A list under its item's words reads as part of them.
                (_, Block::List { .. }) if tight => tokens::space::XS,
                _ => tokens::space::MD,
            };
            col = col.push(space().height(gap));
        }
        col = col.push(block(theme, b, on_copy));
    }
    col.into()
}

fn block<'a, M: Clone + 'a>(
    theme: &Theme,
    b: &Block,
    on_copy: Option<&OnCopy<'_, M>>,
) -> Element<'a, M> {
    match b {
        Block::Heading(level, runs) => {
            let size = match level {
                1 => tokens::text::TITLE_SM,
                2 => tokens::text::HEADING,
                _ => tokens::text::BODY,
            };
            words(theme, runs, size, fonts::UI_SEMIBOLD, "\n")
        }
        Block::Paragraph(runs) => words(theme, runs, tokens::text::BODY, fonts::UI, "\n"),
        Block::Code { language, text } => code(theme, language, text, on_copy),
        Block::List { start, items } => column(items.iter().zip(0_u64..).map(|(item, i)| {
            let mark = match start {
                Some(first) => format!("{}.", first + i),
                None => "•".into(),
            };
            let mark = Words {
                spans: vec![span(mark).color(theme.colors.text_muted)],
                size: tokens::text::BODY,
                line_height: tokens::text::PROSE_LINE,
                font: fonts::UI,
                after: " ",
            };
            row![
                container(Element::from(mark)).width(tokens::prose::INDENT),
                column_of(theme, item, true, on_copy)
            ]
            .into()
        }))
        .spacing(tokens::space::XS)
        .into(),
        Block::Quote(inner) => row![
            rule::vertical(tokens::prose::QUOTE),
            column_of(theme, inner, false, on_copy)
        ]
        .spacing(tokens::space::MD)
        .height(Length::Shrink)
        .into(),
        Block::Table { align, head, rows } => table(theme, align, head, rows),
        Block::Rule => rule::horizontal(1).into(),
    }
}

/// Text in its styles. Emphasis is the medium weight: the interface font
/// has no italic, and a slanted one would be made up.
fn words<'a, M: 'a>(
    theme: &Theme,
    runs: &[Run],
    size: f32,
    font: Font,
    after: &'static str,
) -> Element<'a, M> {
    Words {
        spans: spans(theme, runs, font),
        size,
        line_height: tokens::text::PROSE_LINE,
        font,
        after,
    }
    .into()
}

fn spans<'a>(theme: &Theme, runs: &[Run], font: Font) -> Vec<Span<'a, (), Font>> {
    let c = &theme.colors;
    let mut out = vec![];
    for r in runs {
        let s = span(r.text.clone());
        out.push(if r.caret {
            s.font(font).color(c.accent.solid)
        } else if r.code {
            s.font(fonts::MONO)
                .color(c.text)
                .background(c.surface_3)
                .border(border::rounded(tokens::radius::XS))
                .padding(tokens::inset::CODE_SPAN)
        } else {
            let color = if r.link.is_some() {
                c.accent.solid
            } else {
                c.text
            };
            let font = if r.strong {
                fonts::UI_SEMIBOLD
            } else if r.emphasis && font == fonts::UI {
                fonts::UI_MEDIUM
            } else {
                font
            };
            s.font(font)
                .color(color.scale_alpha(r.age.map_or(1.0, motion::arrival)))
                .strikethrough(r.struck)
        });
        // The address, unless it is what the link already says.
        if let Some(to) = r.link.as_ref().filter(|to| **to != r.text) {
            out.push(span(format!(" ({to})")).font(fonts::UI).color(c.text_muted));
        }
    }
    out
}

fn tint(theme: &Theme, t: Tint) -> Color {
    let ansi = &theme.terminal.ansi;
    match t {
        Tint::Plain => theme.terminal.foreground,
        Tint::Comment => ansi[8],
        Tint::Text | Tint::Added => ansi[2],
        Tint::Number => ansi[3],
        Tint::Keyword => ansi[5],
        Tint::Option => ansi[6],
        Tint::Name => ansi[4],
        Tint::Removed => ansi[1],
    }
}

/// One line of shell, coloured as in an answer's code.
pub fn shell_line<'a, M: 'a>(theme: &Theme, line: &str) -> Element<'a, M> {
    let spans: Vec<Span<'a, (), Font>> = highlight::line("sh", line)
        .into_iter()
        .map(|(piece, t)| {
            span(piece.to_owned())
                .font(fonts::MONO)
                .color(tint(theme, t))
        })
        .collect();
    rich_text(spans)
        .size(tokens::text::MONO)
        .line_height(tokens::text::PROSE_LINE)
        .wrapping(Wrapping::WordOrGlyph)
        .into()
}

/// Code in a well, its language and actions on the line above it.
fn code<'a, M: Clone + 'a>(
    theme: &Theme,
    language: &str,
    text: &str,
    on_copy: Option<&OnCopy<'_, M>>,
) -> Element<'a, M> {
    let mut spans: Vec<Span<'a, (), Font>> = vec![];
    for (i, l) in text.lines().enumerate() {
        if i > 0 {
            spans.push(span("\n").font(fonts::MONO));
        }
        for (piece, t) in highlight::line(language, l) {
            spans.push(
                span(piece.to_owned())
                    .font(fonts::MONO)
                    .color(tint(theme, t)),
            );
        }
    }
    let body = Element::from(Words {
        spans,
        size: tokens::text::MONO,
        line_height: tokens::text::PROSE_LINE,
        font: fonts::MONO,
        after: "\n",
    });
    let name = if language.is_empty() {
        "text".to_owned()
    } else {
        language.to_owned()
    };
    let mut head = row![typography::caption(name).width(Length::Fill)]
        .spacing(tokens::space::XS)
        .height(tokens::control::SM)
        .align_y(alignment::Vertical::Center);
    if let Some(copy) = on_copy {
        head = head.push(tip(
            Button::icon_only(Icon::Copy)
                .size(Size::Sm)
                .class(Btn::Ghost)
                .on_press(copy(text.to_owned())),
            "Copy",
            Position::Top,
        ));
    }
    container(column![head, body].spacing(tokens::space::XXS))
        .padding(tokens::prose::CODE)
        .width(Length::Fill)
        .class(Class::Sunken)
        .into()
}

/// Columns as wide as their longest cell, or shared out by it when the
/// table is wider than the room.
fn table<'a, M: 'a>(
    theme: &Theme,
    align: &[Align],
    head: &[Vec<Run>],
    rows: &[Vec<Vec<Run>>],
) -> Element<'a, M> {
    let gap = tokens::space::XL;
    let natural: Vec<f32> = (0..head.len())
        .map(|i| {
            std::iter::once(head)
                .chain(rows.iter().map(Vec::as_slice))
                .filter_map(|r| r.get(i))
                .map(|cell| width(cell))
                .fold(0.0, f32::max)
        })
        .collect();
    let (theme, align) = (theme.clone(), align.to_vec());
    let (head, rows) = (head.to_vec(), rows.to_vec());
    responsive(move |room| {
        let full = natural.iter().sum::<f32>() + gap * natural.len().saturating_sub(1) as f32;
        let fits = full <= room.width;
        let line = |cells: &[Vec<Run>], font: Font| {
            row(cells.iter().enumerate().map(|(i, cell)| {
                let w = natural.get(i).copied().unwrap_or_default();
                let after = if i + 1 < cells.len() { "\t" } else { "\n" };
                container(words(&theme, cell, tokens::text::BODY, font, after))
                    .width(if fits {
                        Length::Fixed(w)
                    } else {
                        Length::FillPortion(w.round().max(1.0) as u16)
                    })
                    .align_x(match align.get(i) {
                        Some(Align::Right) => alignment::Horizontal::Right,
                        Some(Align::Center) => alignment::Horizontal::Center,
                        Some(Align::Left) | None => alignment::Horizontal::Left,
                    })
                    .into()
            }))
            .spacing(gap)
        };
        let mut col = column![line(&head, fonts::UI_SEMIBOLD)].spacing(tokens::prose::ROW);
        for r in &rows {
            col = col.push(rule::horizontal(1)).push(line(r, fonts::UI));
        }
        container(col)
            .width(if fits {
                Length::Fixed(full)
            } else {
                Length::Fill
            })
            .into()
    })
    .height(Length::Shrink)
    .into()
}

/// A cell's width on one line, its code in the terminal font. Headings
/// are the widest weight, so every row is measured as one.
fn width(cell: &[Run]) -> f32 {
    let size = tokens::text::BODY;
    cell.iter()
        .map(|r| {
            let font = if r.code {
                fonts::MONO
            } else {
                fonts::UI_SEMIBOLD
            };
            typography::measure(&r.text, typography::Type { size, font })
        })
        .sum::<f32>()
        .ceil()
        + 1.0
}

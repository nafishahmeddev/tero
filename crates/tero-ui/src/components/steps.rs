//! A short process told step by step (connecting to a server): a bar for
//! how far along it is, then each step with its state. The step under way
//! pulses (the status dot's own pulse, drawn only while it is on screen),
//! so the view moves only while something is happening.
use super::typography::{self, Type};
use super::{Presence, presence};
use crate::style::{progress_bar, text::Class as TextClass};
use crate::{Element, Icon, Tone, tokens};
use iced::widget::{column, container, progress_bar as bar, row};
use iced::{Length, alignment};

/// Where one step stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepState {
    Done,
    /// Under way.
    Now,
    /// Stopped until the user answers (a password, a host key).
    Waiting,
    Failed,
    /// Not reached yet.
    Ahead,
}

/// The steps, in order, with their labels.
/// `meta` is a quiet note at the right of a row (how long it took).
pub fn steps<'a, M: 'a>(items: Vec<(String, StepState, Option<String>)>) -> Element<'a, M> {
    let total = items.len().max(1) as f32;
    let done = items
        .iter()
        .filter(|(_, s, _)| *s == StepState::Done)
        .count() as f32;
    let failed = items.iter().any(|(_, s, _)| *s == StepState::Failed);
    let tone = if failed { Tone::Danger } else { Tone::Accent };
    let rows = column(items.into_iter().map(|(label, state, meta)| {
        let (mark, class): (Element<'a, M>, TextClass) = match state {
            StepState::Done => (
                Icon::Check.view(tokens::icon::SM, TextClass::Tone(Tone::Success)),
                TextClass::Secondary,
            ),
            StepState::Now => (presence(Presence::Working), TextClass::Primary),
            StepState::Waiting => (presence(Presence::NeedsYou), TextClass::Primary),
            StepState::Failed => (
                Icon::Close.view(tokens::icon::SM, TextClass::Tone(Tone::Danger)),
                TextClass::Tone(Tone::Danger),
            ),
            StepState::Ahead => (presence(Presence::Idle), TextClass::Muted),
        };
        let mut r = row![
            container(mark).center(tokens::icon::SM),
            typography::fit(label, Type::SMALL, class),
        ]
        .spacing(tokens::space::SM);
        if let Some(m) = meta {
            r = r.push(
                typography::mono(m)
                    .size(tokens::text::CAPTION)
                    .class(TextClass::Muted),
            );
        }
        r.align_y(alignment::Vertical::Center)
            .height(tokens::layout::STEP_ROW_HEIGHT)
            .into()
    }));
    column![
        bar(0.0..=1.0, done / total)
            .girth(tokens::size::STEP_BAR)
            .class(progress_bar::Class(tone)),
        // A list with its own rhythm: rows a step apart, no fills.
        container(rows).id(crate::headless::JOINED),
    ]
    .spacing(tokens::space::MD)
    .width(Length::Fill)
    .into()
}

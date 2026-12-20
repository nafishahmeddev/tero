//! What a session says about its connection, around its terminal.
//!
//! - [`session_bar`]: one line under the terminal while it isn't live
//!   (reconnecting, waiting for you, stopped, ended): a status dot, the
//!   words, an optional field, then its actions. It only shows while no
//!   shell is attached, so it never resizes a running program.
//! - [`session_divider`]: a quiet line between the old output and the
//!   new after a reconnect, its words at the left.
//! - [`session_question`]: a card at the foot of a live terminal for a
//!   question a program raised (copy to the clipboard). It floats over
//!   the output instead of taking rows, so the program keeps its size.
use super::typography;
use super::{Presence, presence};
use crate::style::container::Class;
use crate::{Element, tokens};
use iced::widget::{column, container, row, space};
use iced::{Length, alignment};

/// The line under a terminal that isn't live. `field` (a password)
/// stands before the actions.
pub fn session_bar<'a, M: 'a>(
    state: Presence,
    words: impl Into<String>,
    field: Option<Element<'a, M>>,
    actions: Vec<Element<'a, M>>,
) -> Element<'a, M> {
    let mut line = row![presence(state), typography::small(words.into())]
        .spacing(tokens::space::SM)
        .align_y(alignment::Vertical::Center)
        .width(Length::Fill);
    line = line.push(space::horizontal());
    if let Some(f) = field {
        line = line.push(container(f).width(tokens::layout::SESSION_BAR_FIELD));
    }
    for a in actions {
        line = line.push(a);
    }
    line.into()
}

/// The line between output from before a reconnect and after it.
pub fn session_divider<'a, M: 'a>(words: impl Into<String>) -> Element<'a, M> {
    row![
        typography::small(words.into()),
        container(space())
            .width(Length::Fill)
            .height(tokens::space::HAIRLINE)
            .class(Class::Hairline),
    ]
    .spacing(tokens::space::SM)
    .align_y(alignment::Vertical::Center)
    .into()
}

/// A question a program raised, for the foot of its terminal: the words,
/// then its answers in a row under them. It hugs its answers, up to
/// [`SESSION_QUESTION_MAX`](tokens::layout::SESSION_QUESTION_MAX), and
/// wraps them past that.
pub fn session_question<'a, M: 'a>(
    words: impl Into<String>,
    answers: Vec<Element<'a, M>>,
) -> Element<'a, M> {
    container(
        column![
            typography::body(words.into()),
            row(answers)
                .spacing(tokens::space::SM)
                .wrap()
                .vertical_spacing(tokens::space::SM),
        ]
        .spacing(tokens::space::MD),
    )
    .padding(tokens::inset::TOAST)
    .max_width(tokens::layout::SESSION_QUESTION_MAX)
    .class(Class::Raised)
    .into()
}

//! A locked safe, in place of its pages: what it is, and its password.
use super::{Button, TextField, check, empty_state};
use crate::{Element, Icon, tokens};
use iced::widget::column;
use iced::{Length, alignment};

/// What the unlock form shows and sends.
pub struct Unlock<'a, M> {
    /// "Work is locked".
    pub title: &'a str,
    pub password: &'a str,
    pub remember: bool,
    /// Checking the password (Argon2 takes a moment): the form waits.
    pub busy: bool,
    pub error: Option<&'a str>,
    pub on_input: Box<dyn Fn(String) -> M + 'a>,
    pub on_remember: Box<dyn Fn(bool) -> M + 'a>,
    pub on_submit: M,
}

impl<'a, M: Clone + 'a> From<Unlock<'a, M>> for Element<'a, M> {
    fn from(u: Unlock<'a, M>) -> Self {
        let ready = !u.password.is_empty() && !u.busy;
        let mut field = TextField::new("Password", u.password)
            .icon(Icon::Lock)
            .secure(true)
            .tall()
            .error(u.error);
        if !u.busy {
            field = field.on_input(u.on_input);
            if ready {
                field = field.on_submit(u.on_submit.clone());
            }
        }
        let button = if u.busy {
            Button::primary("Unlocking…").icon(Icon::Spinner)
        } else {
            Button::primary("Unlock")
                .icon(Icon::Lock)
                .on_press_maybe(ready.then_some(u.on_submit))
        };
        let form = column![
            field,
            check("Remember on this computer", u.remember, u.on_remember),
            button.fill(),
        ]
        .spacing(tokens::form::FIELD_GAP)
        .width(Length::Fixed(tokens::layout::NOTE_WIDTH))
        .align_x(alignment::Horizontal::Left);
        empty_state(
            Icon::Safe,
            u.title,
            "Its password opens it. Remembered, this computer opens it by itself next time.",
            Some(form.into()),
        )
    }
}

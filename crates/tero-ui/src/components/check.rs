use crate::{Element, tokens};
use iced::widget::checkbox;

/// A labelled checkbox at body size.
pub fn check<'a, M: 'a>(
    label: &'a str,
    checked: bool,
    on_toggle: impl Fn(bool) -> M + 'a,
) -> Element<'a, M> {
    check_maybe(label, checked, Some(on_toggle))
}

/// [`check`] that can be read-only: `None` shows it greyed and fixed
/// (while the form it is in is busy).
pub fn check_maybe<'a, M: 'a>(
    label: &'a str,
    checked: bool,
    on_toggle: Option<impl Fn(bool) -> M + 'a>,
) -> Element<'a, M> {
    checkbox(checked)
        .label(label)
        .on_toggle_maybe(on_toggle)
        .size(tokens::control::CHECK)
        .text_size(tokens::text::BODY)
        .spacing(tokens::space::SM)
        .into()
}

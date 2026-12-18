//! Finding text in a terminal's output: a field, the way through the
//! matches, and the way out. Return goes to the next older match.
use super::{Button, Size, TextField, tip, typography};
use crate::style::button::Class as Btn;
use crate::style::text::Class as TextClass;
use crate::{Element, Icon, Tone, tokens};
use iced::widget::row;
use iced::widget::tooltip::Position;
use iced::{Length, alignment};

/// The find bar. `missing`: the query matches nothing, said beside it.
/// Older and Newer wait for a query.
pub struct FindBar<'a, M> {
    pub id: &'static str,
    pub query: &'a str,
    pub missing: bool,
    pub on_input: Box<dyn Fn(String) -> M + 'a>,
    pub on_older: M,
    pub on_newer: M,
    pub on_close: M,
    /// The field was pressed: the keyboard is the field's now.
    pub on_focus: M,
}

impl<'a, M: Clone + 'a> From<FindBar<'a, M>> for Element<'a, M> {
    fn from(f: FindBar<'a, M>) -> Self {
        let ready = !f.query.is_empty();
        let field = TextField::new("Find in output", f.query)
            .id(f.id)
            .icon(Icon::Search)
            .on_input(f.on_input)
            .on_submit(f.on_older.clone());
        let field = super::touched(field, f.on_focus.clone());
        let mut bar = row![iced::widget::container(field).width(Length::Fill)]
            .spacing(tokens::space::XS)
            .align_y(alignment::Vertical::Center);
        if f.missing {
            bar = bar.push(typography::small("No match").class(TextClass::Tone(Tone::Danger)));
        }
        bar.push(
            Button::ghost("Older")
                .size(Size::Sm)
                .on_press_maybe(ready.then_some(f.on_older)),
        )
        .push(
            Button::ghost("Newer")
                .size(Size::Sm)
                .on_press_maybe(ready.then_some(f.on_newer)),
        )
        .push(tip(
            Button::icon_only(Icon::Close)
                .size(Size::Sm)
                .class(Btn::Ghost)
                .on_press(f.on_close),
            "Close  Esc",
            Position::Bottom,
        ))
        .into()
    }
}

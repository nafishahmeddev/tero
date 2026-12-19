//! The field a question is typed in at the terminal's prompt: as many
//! lines as it needs, in the terminal's own font. Return asks and
//! Shift+Return makes a new line.
use super::shortcuts_pass;
use crate::style::text_editor::Class;
use crate::theme::TerminalStyle;
use crate::{Element, tokens};
use iced::keyboard::{Key, key::Named};
use iced::widget::text_editor::{Action, Binding, Content, KeyPress, Status};
use iced::widget::{text::Wrapping, text_editor};

/// What a question's field does besides taking text.
pub struct QuestionField<'a, M> {
    pub id: &'static str,
    pub content: &'a Content,
    pub placeholder: &'a str,
    /// The font and size of the terminal it stands in.
    pub look: TerminalStyle,
    pub on_edit: Box<dyn Fn(Action) -> M + 'a>,
    pub on_ask: M,
    /// Esc, and Backspace with nothing typed: the prompt comes back.
    pub on_back: M,
    /// Up (`true`) on the first line and Down on the last: an earlier
    /// question, or a later one.
    pub on_recall: Box<dyn Fn(bool) -> M + 'a>,
    /// `#` with nothing typed: the sign itself, for the shell.
    pub on_sign: M,
}

/// What a key in the field means beyond editing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Does {
    Ask,
    NewLine,
    Back,
    Recall(bool),
    Sign,
}

/// Where the field stands when a key comes.
#[derive(Debug, Clone, Copy)]
struct At {
    empty: bool,
    first_line: bool,
    last_line: bool,
}

fn does(press: &KeyPress, at: At) -> Option<Does> {
    let plain = press.modifiers.is_empty();
    match press.key.as_ref() {
        Key::Named(Named::Enter) if press.modifiers.shift() => Some(Does::NewLine),
        Key::Named(Named::Enter) => Some(Does::Ask),
        Key::Named(Named::Escape) => Some(Does::Back),
        Key::Named(Named::Backspace) if at.empty => Some(Does::Back),
        Key::Named(Named::ArrowUp) if plain && at.first_line => Some(Does::Recall(true)),
        Key::Named(Named::ArrowDown) if plain && at.last_line => Some(Does::Recall(false)),
        _ if at.empty && press.text.as_deref() == Some("#") => Some(Does::Sign),
        _ => None,
    }
}

impl<'a, M: Clone + 'a> From<QuestionField<'a, M>> for Element<'a, M> {
    fn from(f: QuestionField<'a, M>) -> Self {
        let line = f.content.cursor().position.line;
        let at = At {
            empty: f.content.text().trim_end_matches('\n').is_empty(),
            first_line: line == 0,
            last_line: line + 1 >= f.content.line_count(),
        };
        let (ask, back, sign, recall) = (f.on_ask, f.on_back, f.on_sign, f.on_recall);
        shortcuts_pass(
            text_editor(f.content)
                .id(f.id)
                .placeholder(f.placeholder)
                .on_action(f.on_edit)
                .font(f.look.font)
                .size(f.look.size)
                .line_height(f.look.line_height)
                .wrapping(Wrapping::WordOrGlyph)
                .padding(tokens::inset::NONE)
                .class(Class::Bare)
                .key_binding(move |press| {
                    if !matches!(press.status, Status::Focused { .. }) {
                        return None;
                    }
                    match does(&press, at) {
                        Some(Does::Ask) => Some(Binding::Custom(ask.clone())),
                        Some(Does::NewLine) => Some(Binding::Enter),
                        Some(Does::Back) => Some(Binding::Custom(back.clone())),
                        Some(Does::Recall(up)) => Some(Binding::Custom(recall(up))),
                        Some(Does::Sign) => Some(Binding::Custom(sign.clone())),
                        None => Binding::from_key_press(press),
                    }
                }),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::keyboard::{Modifiers, key::NativeCode, key::Physical};

    fn press(key: Key, modifiers: Modifiers, text: Option<&str>) -> KeyPress {
        KeyPress {
            modified_key: key.clone(),
            key,
            physical_key: Physical::Unidentified(NativeCode::Unidentified),
            modifiers,
            text: text.map(Into::into),
            status: Status::Focused { is_hovered: false },
        }
    }

    const EMPTY: At = At {
        empty: true,
        first_line: true,
        last_line: true,
    };

    #[test]
    fn return_asks_and_shift_return_makes_a_line() {
        let enter = || Key::Named(Named::Enter);
        let typed = At {
            empty: false,
            ..EMPTY
        };
        let got = |m| does(&press(enter(), m, Some("\r")), typed);
        assert_eq!(got(Modifiers::empty()), Some(Does::Ask));
        assert_eq!(got(Modifiers::SHIFT), Some(Does::NewLine));
        assert_eq!(got(Modifiers::LOGO), Some(Does::Ask));
    }

    #[test]
    fn keys_mean_more_only_at_the_edges_of_what_is_typed() {
        let up = press(Key::Named(Named::ArrowUp), Modifiers::empty(), None);
        assert_eq!(does(&up, EMPTY), Some(Does::Recall(true)));
        let middle = At {
            empty: false,
            first_line: false,
            last_line: false,
        };
        assert_eq!(does(&up, middle), None, "it moves the cursor");
        let sign = press(Key::Character("3".into()), Modifiers::SHIFT, Some("#"));
        assert_eq!(does(&sign, EMPTY), Some(Does::Sign));
        assert_eq!(does(&sign, middle), None, "it is typed");
        let erase = press(Key::Named(Named::Backspace), Modifiers::empty(), None);
        assert_eq!(does(&erase, EMPTY), Some(Does::Back));
        assert_eq!(does(&erase, middle), None);
    }
}

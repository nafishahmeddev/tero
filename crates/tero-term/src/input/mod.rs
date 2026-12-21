//! Keys into the bytes a terminal sends: the old encoding, or the
//! progressive keyboard protocol once a program turns it on.
use alacritty_terminal::term::TermMode;
use iced::keyboard::{Key, Location, Modifiers};

mod legacy;
mod progressive;

/// What happened to a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Press,
    Repeat,
    Release,
}

/// One key event, as the window gives it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct KeyEvent<'a> {
    /// The key with no modifier applied.
    pub key: &'a Key,
    /// The key with Shift (and Option) applied.
    pub shifted: &'a Key,
    pub location: Location,
    pub modifiers: Modifiers,
    /// The text it types, if any.
    pub text: Option<&'a str>,
    pub kind: Kind,
}

/// The bytes for `e` in the terminal's `mode`; `None` sends nothing.
/// `alt_is_meta`: Option is a modifier, not the layout's second level.
pub(crate) fn encode(e: &KeyEvent<'_>, mode: TermMode, alt_is_meta: bool) -> Option<Vec<u8>> {
    if mode.intersects(TermMode::KITTY_KEYBOARD_PROTOCOL) {
        return progressive::encode(e, mode, alt_is_meta);
    }
    match e.kind {
        Kind::Release => None,
        Kind::Press | Kind::Repeat => legacy::encode(e.key, e.modifiers, e.text, mode, alt_is_meta),
    }
}

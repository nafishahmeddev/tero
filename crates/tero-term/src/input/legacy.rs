//! Keys as terminals have always sent them: what every program
//! understands, and what Tero sends until a program asks for more.
use alacritty_terminal::term::TermMode;
use iced::keyboard::{Key, Modifiers, key::Named};

pub(crate) fn encode(
    key: &Key,
    modifiers: Modifiers,
    text: Option<&str>,
    mode: TermMode,
    alt_is_meta: bool,
) -> Option<Vec<u8>> {
    let app_cursor = mode.contains(TermMode::APP_CURSOR);
    if let Key::Named(named) = key {
        let seq: &[u8] = match named {
            Named::Enter => b"\r",
            Named::Backspace => {
                if modifiers.alt() {
                    b"\x1b\x7f"
                } else {
                    b"\x7f"
                }
            }
            Named::Tab => {
                if modifiers.shift() {
                    b"\x1b[Z"
                } else {
                    b"\t"
                }
            }
            Named::Escape => b"\x1b",
            Named::ArrowUp => return Some(cursor(b'A', modifiers, app_cursor)),
            Named::ArrowDown => return Some(cursor(b'B', modifiers, app_cursor)),
            Named::ArrowRight => return Some(cursor(b'C', modifiers, app_cursor)),
            Named::ArrowLeft => return Some(cursor(b'D', modifiers, app_cursor)),
            Named::Home => return Some(cursor(b'H', modifiers, app_cursor)),
            Named::End => return Some(cursor(b'F', modifiers, app_cursor)),
            Named::PageUp => b"\x1b[5~",
            Named::PageDown => b"\x1b[6~",
            Named::Insert => b"\x1b[2~",
            Named::Delete => b"\x1b[3~",
            Named::F1 => b"\x1bOP",
            Named::F2 => b"\x1bOQ",
            Named::F3 => b"\x1bOR",
            Named::F4 => b"\x1bOS",
            Named::F5 => b"\x1b[15~",
            Named::F6 => b"\x1b[17~",
            Named::F7 => b"\x1b[18~",
            Named::F8 => b"\x1b[19~",
            Named::F9 => b"\x1b[20~",
            Named::F10 => b"\x1b[21~",
            Named::F11 => b"\x1b[23~",
            Named::F12 => b"\x1b[24~",
            Named::Space => {
                if modifiers.control() {
                    b"\x00"
                } else {
                    b" "
                }
            }
            _ => return None,
        };
        return Some(seq.to_vec());
    }

    // Ctrl+letter -> C0 control code.
    if modifiers.control()
        && let Key::Character(c) = key
        && let Some(ch) = c.chars().next()
    {
        let b = ch.to_ascii_lowercase() as u32;
        let code = match ch {
            'a'..='z' | 'A'..='Z' => Some((b - 'a' as u32 + 1) as u8),
            '[' => Some(0x1b),
            '\\' => Some(0x1c),
            ']' => Some(0x1d),
            '^' | '6' => Some(0x1e),
            '_' | '-' => Some(0x1f),
            '@' | '2' => Some(0x00),
            _ => None,
        };
        if let Some(code) = code {
            return Some(if modifiers.alt() {
                vec![0x1b, code]
            } else {
                vec![code]
            });
        }
    }

    let text = text.filter(|t| !t.is_empty() && !t.chars().any(char::is_control))?;
    let mut bytes = Vec::with_capacity(text.len() + 1);
    // Meta: Esc, then the key. Otherwise Option has already made the
    // character the layout gives it (@, €, [ on many layouts).
    if modifiers.alt() && alt_is_meta {
        bytes.push(0x1b);
    }
    bytes.extend_from_slice(text.as_bytes());
    Some(bytes)
}

/// Cursor keys, honouring application-cursor mode and xterm modifiers.
fn cursor(code: u8, m: Modifiers, app_cursor: bool) -> Vec<u8> {
    let modifier = 1 + (m.shift() as u8) + 2 * (m.alt() as u8) + 4 * (m.control() as u8);
    if modifier > 1 {
        format!("\x1b[1;{modifier}{}", code as char).into_bytes()
    } else if app_cursor {
        vec![0x1b, b'O', code]
    } else {
        vec![0x1b, b'[', code]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ch(s: &str) -> Key {
        Key::Character(s.into())
    }

    #[test]
    fn plain_text_and_control() {
        let m = TermMode::empty();
        assert_eq!(
            encode(&ch("a"), Modifiers::empty(), Some("a"), m, true),
            Some(b"a".to_vec())
        );
        assert_eq!(
            encode(&ch("c"), Modifiers::CTRL, Some("c"), m, true),
            Some(vec![3])
        );
        assert_eq!(
            encode(&ch("x"), Modifiers::ALT, Some("x"), m, true),
            Some(b"\x1bx".to_vec())
        );
    }

    #[test]
    fn arrows_respect_app_cursor() {
        let up = Key::Named(Named::ArrowUp);
        assert_eq!(
            encode(&up, Modifiers::empty(), None, TermMode::empty(), true),
            Some(b"\x1b[A".to_vec())
        );
        assert_eq!(
            encode(&up, Modifiers::empty(), None, TermMode::APP_CURSOR, true),
            Some(b"\x1bOA".to_vec())
        );
        assert_eq!(
            encode(&up, Modifiers::CTRL, None, TermMode::empty(), true),
            Some(b"\x1b[1;5A".to_vec())
        );
    }

    #[test]
    fn option_types_its_character_unless_it_is_meta() {
        let m = TermMode::empty();
        // Option+2 on a layout where it types @.
        assert_eq!(
            encode(&ch("2"), Modifiers::ALT, Some("@"), m, false),
            Some(b"@".to_vec())
        );
        assert_eq!(
            encode(&ch("b"), Modifiers::ALT, Some("b"), m, true),
            Some(b"\x1bb".to_vec())
        );
    }
}

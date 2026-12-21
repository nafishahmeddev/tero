//! The progressive keyboard protocol: a program asks, with a stack of
//! flags, for keys as `CSI code ; modifiers u` (and the old `CSI … ~` and
//! `CSI 1 ; modifiers X` forms for keys that had them), so that every key
//! and every modifier can be told apart.
//!
//! | Flag | What it adds |
//! | --- | --- |
//! | 1 | Esc, and keys with Ctrl, Alt or Super, as escape codes |
//! | 2 | Repeat and release events |
//! | 4 | The shifted key beside the key |
//! | 8 | Every key as an escape code, text keys and modifiers too |
//! | 16 | The text a key types, beside it |
use super::{KeyEvent, Kind, legacy};
use alacritty_terminal::term::TermMode;
use iced::keyboard::{Key, Location, Modifiers, key::Named};

/// How a key is written in the protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    /// `CSI code … u`: a key that types text, or one with its own number.
    U(u32),
    /// `CSI number … ~`.
    Tilde(u32),
    /// `CSI 1 … X`, or `CSI X` with nothing to add.
    Letter(u8),
}

/// What kind of key it is, for when the old bytes still stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sort {
    /// It types text (a letter, a digit, a keypad digit).
    Text,
    /// Enter, Tab, Backspace: their old bytes stay while unmodified, so a
    /// shell left in this mode by a crashed program still takes a command.
    Control,
    /// Esc: always an escape code once the protocol is on.
    Escape,
    /// Arrows, function keys, editing keys: old forms unmodified.
    Function,
    /// A keypad key that types nothing (its Enter, its arrows).
    Keypad,
    /// Modifiers and locks: reported only with every key.
    Modifier,
}

/// The protocol's numbers for keys outside Unicode.
mod code {
    pub const KEYPAD_0: u32 = 57399;
    pub const KEYPAD_DECIMAL: u32 = 57409;
    pub const KEYPAD_DIVIDE: u32 = 57410;
    pub const KEYPAD_MULTIPLY: u32 = 57411;
    pub const KEYPAD_SUBTRACT: u32 = 57412;
    pub const KEYPAD_ADD: u32 = 57413;
    pub const KEYPAD_ENTER: u32 = 57414;
    pub const KEYPAD_EQUAL: u32 = 57415;
    pub const KEYPAD_SEPARATOR: u32 = 57416;
    pub const KEYPAD_LEFT: u32 = 57417;
    pub const KEYPAD_RIGHT: u32 = 57418;
    pub const KEYPAD_UP: u32 = 57419;
    pub const KEYPAD_DOWN: u32 = 57420;
    pub const KEYPAD_PAGE_UP: u32 = 57421;
    pub const KEYPAD_PAGE_DOWN: u32 = 57422;
    pub const KEYPAD_HOME: u32 = 57423;
    pub const KEYPAD_END: u32 = 57424;
    pub const KEYPAD_INSERT: u32 = 57425;
    pub const KEYPAD_DELETE: u32 = 57426;
    pub const KEYPAD_BEGIN: u32 = 57427;
    pub const CAPS_LOCK: u32 = 57358;
    pub const SCROLL_LOCK: u32 = 57359;
    pub const NUM_LOCK: u32 = 57360;
    pub const PRINT_SCREEN: u32 = 57361;
    pub const PAUSE: u32 = 57362;
    pub const MENU: u32 = 57363;
    pub const F13: u32 = 57376;
    pub const LEFT_SHIFT: u32 = 57441;
    pub const LEFT_CONTROL: u32 = 57442;
    pub const LEFT_ALT: u32 = 57443;
    pub const LEFT_SUPER: u32 = 57444;
    pub const LEFT_HYPER: u32 = 57445;
    pub const LEFT_META: u32 = 57446;
    /// The right-hand modifiers follow the left ones in the same order.
    pub const RIGHT_OFFSET: u32 = 6;
}

/// Modifier bits, before the protocol adds one.
const SHIFT: u8 = 1;
const ALT: u8 = 2;
const CTRL: u8 = 4;
const SUPER: u8 = 8;

fn bits(m: Modifiers) -> u8 {
    (m.shift() as u8) * SHIFT
        + (m.alt() as u8) * ALT
        + (m.control() as u8) * CTRL
        + (m.logo() as u8) * SUPER
}

/// The single character of a key, if it is one.
fn char_of(key: &Key) -> Option<char> {
    let Key::Character(s) = key else {
        return None;
    };
    let mut chars = s.chars();
    let c = chars.next()?;
    chars.next().is_none().then_some(c)
}

/// A keypad key's own number.
fn keypad(key: &Key) -> Option<(u32, Sort)> {
    if let Some(c) = char_of(key) {
        let n = match c {
            '0'..='9' => code::KEYPAD_0 + c.to_digit(10)?,
            '.' => code::KEYPAD_DECIMAL,
            '/' => code::KEYPAD_DIVIDE,
            '*' => code::KEYPAD_MULTIPLY,
            '-' => code::KEYPAD_SUBTRACT,
            '+' => code::KEYPAD_ADD,
            '=' => code::KEYPAD_EQUAL,
            ',' => code::KEYPAD_SEPARATOR,
            _ => return None,
        };
        return Some((n, Sort::Text));
    }
    let Key::Named(named) = key else {
        return None;
    };
    let n = match named {
        Named::Enter => code::KEYPAD_ENTER,
        Named::ArrowLeft => code::KEYPAD_LEFT,
        Named::ArrowRight => code::KEYPAD_RIGHT,
        Named::ArrowUp => code::KEYPAD_UP,
        Named::ArrowDown => code::KEYPAD_DOWN,
        Named::PageUp => code::KEYPAD_PAGE_UP,
        Named::PageDown => code::KEYPAD_PAGE_DOWN,
        Named::Home => code::KEYPAD_HOME,
        Named::End => code::KEYPAD_END,
        Named::Insert => code::KEYPAD_INSERT,
        Named::Delete => code::KEYPAD_DELETE,
        Named::Clear => code::KEYPAD_BEGIN,
        _ => return None,
    };
    Some((n, Sort::Keypad))
}

/// A modifier key's own number, and its bit.
fn modifier(named: Named, location: Location) -> Option<(u32, u8)> {
    let (left, bit) = match named {
        Named::Shift => (code::LEFT_SHIFT, SHIFT),
        Named::Control => (code::LEFT_CONTROL, CTRL),
        Named::Alt => (code::LEFT_ALT, ALT),
        Named::Super => (code::LEFT_SUPER, SUPER),
        Named::Hyper => (code::LEFT_HYPER, 0),
        Named::Meta => (code::LEFT_META, 0),
        _ => return None,
    };
    let right = location == Location::Right;
    Some((left + if right { code::RIGHT_OFFSET } else { 0 }, bit))
}

/// How the protocol writes `key`, and what kind of key it is.
fn form(key: &Key, location: Location) -> Option<(Form, Sort)> {
    if location == Location::Numpad
        && let Some((n, sort)) = keypad(key)
    {
        return Some((Form::U(n), sort));
    }
    let named = match key {
        Key::Character(_) => {
            let c = char_of(key)?;
            let lower = c.to_lowercase().next().unwrap_or(c);
            return Some((Form::U(lower as u32), Sort::Text));
        }
        Key::Named(n) => *n,
        Key::Unidentified => return None,
    };
    if let Some((n, _)) = modifier(named, location) {
        return Some((Form::U(n), Sort::Modifier));
    }
    let f = |n: u32| Some((Form::Tilde(n), Sort::Function));
    let letter = |b: u8| Some((Form::Letter(b), Sort::Function));
    let lock = |n: u32| Some((Form::U(n), Sort::Modifier));
    match named {
        Named::Enter => Some((Form::U(13), Sort::Control)),
        Named::Tab => Some((Form::U(9), Sort::Control)),
        Named::Backspace => Some((Form::U(127), Sort::Control)),
        Named::Escape => Some((Form::U(27), Sort::Escape)),
        Named::Space => Some((Form::U(32), Sort::Text)),
        Named::Insert => f(2),
        Named::Delete => f(3),
        Named::PageUp => f(5),
        Named::PageDown => f(6),
        Named::ArrowUp => letter(b'A'),
        Named::ArrowDown => letter(b'B'),
        Named::ArrowRight => letter(b'C'),
        Named::ArrowLeft => letter(b'D'),
        Named::End => letter(b'F'),
        Named::Home => letter(b'H'),
        Named::F1 => letter(b'P'),
        Named::F2 => letter(b'Q'),
        // F3's old letter, R, is also the cursor position report.
        Named::F3 => f(13),
        Named::F4 => letter(b'S'),
        Named::F5 => f(15),
        Named::F6 => f(17),
        Named::F7 => f(18),
        Named::F8 => f(19),
        Named::F9 => f(20),
        Named::F10 => f(21),
        Named::F11 => f(23),
        Named::F12 => f(24),
        Named::F13 => Some((Form::U(code::F13), Sort::Function)),
        Named::F14 => Some((Form::U(code::F13 + 1), Sort::Function)),
        Named::F15 => Some((Form::U(code::F13 + 2), Sort::Function)),
        Named::F16 => Some((Form::U(code::F13 + 3), Sort::Function)),
        Named::F17 => Some((Form::U(code::F13 + 4), Sort::Function)),
        Named::F18 => Some((Form::U(code::F13 + 5), Sort::Function)),
        Named::F19 => Some((Form::U(code::F13 + 6), Sort::Function)),
        Named::F20 => Some((Form::U(code::F13 + 7), Sort::Function)),
        Named::CapsLock => lock(code::CAPS_LOCK),
        Named::ScrollLock => lock(code::SCROLL_LOCK),
        Named::NumLock => lock(code::NUM_LOCK),
        Named::PrintScreen => Some((Form::U(code::PRINT_SCREEN), Sort::Function)),
        Named::Pause => Some((Form::U(code::PAUSE), Sort::Function)),
        Named::ContextMenu => Some((Form::U(code::MENU), Sort::Function)),
        _ => None,
    }
}

/// Text fit to send as it is: printable, nothing in it a control.
fn printable(text: Option<&str>) -> Option<&str> {
    text.filter(|t| !t.is_empty() && !t.chars().any(char::is_control))
}

pub(super) fn encode(e: &KeyEvent<'_>, mode: TermMode, alt_is_meta: bool) -> Option<Vec<u8>> {
    let all = mode.contains(TermMode::REPORT_ALL_KEYS_AS_ESC);
    let events = mode.contains(TermMode::REPORT_EVENT_TYPES);
    let kind = match e.kind {
        Kind::Release if !events => return None,
        Kind::Repeat if !events => Kind::Press,
        k => k,
    };
    let Some((form, sort)) = form(e.key, e.location) else {
        // A key the protocol has no number for: as before, on a press.
        return (kind != Kind::Release)
            .then(|| legacy::encode(e.key, e.modifiers, e.text, mode, alt_is_meta))
            .flatten();
    };
    let mut mods = bits(e.modifiers);
    // A modifier key counts itself while down, not once let go.
    if let (Key::Named(named), Sort::Modifier) = (e.key, sort)
        && let Some((_, bit)) = modifier(*named, e.location)
    {
        mods = if kind == Kind::Release {
            mods & !bit
        } else {
            mods | bit
        };
    }
    // Option as the layout's second level: the character it typed is the
    // key's text, not Alt.
    let text = printable(e.text);
    if !alt_is_meta && mods & ALT != 0 && text.is_some() {
        mods &= !ALT;
    }
    let plain = mods & !SHIFT == 0;
    if !all {
        let old = match sort {
            // A key that typed its text has no release to report.
            Sort::Text if plain && kind == Kind::Release => return None,
            Sort::Text if plain => text.map(|t| t.as_bytes().to_vec()),
            Sort::Control if mods == 0 => match e.key {
                Key::Named(Named::Enter) => Some(b"\r".to_vec()),
                Key::Named(Named::Tab) => Some(b"\t".to_vec()),
                _ => Some(b"\x7f".to_vec()),
            },
            Sort::Function if mods == 0 && kind == Kind::Press => {
                legacy::encode(e.key, e.modifiers, e.text, mode, alt_is_meta)
            }
            Sort::Modifier => return None,
            _ => None,
        };
        if let Some(bytes) = old {
            // A release has no old form: these keys never report one.
            return (kind != Kind::Release).then_some(bytes);
        }
        if sort == Sort::Control && mods == 0 {
            return None;
        }
    }
    // The shifted key, when Shift is down and it differs.
    let alternate = (mode.contains(TermMode::REPORT_ALTERNATE_KEYS) && mods & SHIFT != 0)
        .then(|| shifted(e))
        .flatten()
        .filter(|c| matches!(form, Form::U(n) if n != *c as u32));
    let text = (mode.contains(TermMode::REPORT_ASSOCIATED_TEXT) && all && kind != Kind::Release)
        .then_some(text)
        .flatten()
        .filter(|_| sort == Sort::Text);
    Some(csi(form, alternate, mods, kind, text).into_bytes())
}

/// The key with Shift on it: the window's, or for a letter with Option
/// also down (which changes the window's), its capital.
fn shifted(e: &KeyEvent<'_>) -> Option<char> {
    if e.modifiers.alt() {
        let c = char_of(e.key)?;
        let mut up = c.to_uppercase();
        let upper = up.next()?;
        return (up.next().is_none() && upper != c).then_some(upper);
    }
    char_of(e.shifted)
}

/// The escape code itself.
fn csi(form: Form, alternate: Option<char>, mods: u8, kind: Kind, text: Option<&str>) -> String {
    let event = match kind {
        Kind::Press => "",
        Kind::Repeat => ":2",
        Kind::Release => ":3",
    };
    let modifiers = if mods == 0 && event.is_empty() {
        String::new()
    } else {
        format!("{}{event}", 1 + mods)
    };
    let (number, end) = match form {
        Form::U(n) => (n.to_string(), 'u'),
        Form::Tilde(n) => (n.to_string(), '~'),
        Form::Letter(b) => {
            if modifiers.is_empty() {
                return format!("\x1b[{}", b as char);
            }
            ("1".to_owned(), b as char)
        }
    };
    let mut out = format!("\x1b[{number}");
    if let Some(a) = alternate {
        out.push_str(&format!(":{}", a as u32));
    }
    match text {
        Some(t) => {
            let points: Vec<String> = t.chars().map(|c| (c as u32).to_string()).collect();
            out.push_str(&format!(";{modifiers};{}", points.join(":")));
        }
        None if !modifiers.is_empty() => out.push_str(&format!(";{modifiers}")),
        None => {}
    }
    out.push(end);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The flags, as a program sets them.
    fn flags(n: u8) -> TermMode {
        let all = [
            TermMode::DISAMBIGUATE_ESC_CODES,
            TermMode::REPORT_EVENT_TYPES,
            TermMode::REPORT_ALTERNATE_KEYS,
            TermMode::REPORT_ALL_KEYS_AS_ESC,
            TermMode::REPORT_ASSOCIATED_TEXT,
        ];
        all.iter()
            .enumerate()
            .filter(|(i, _)| n & (1 << i) != 0)
            .fold(TermMode::empty(), |m, (_, f)| m | *f)
    }

    fn ch(s: &str) -> Key {
        Key::Character(s.into())
    }

    fn named(n: Named) -> Key {
        Key::Named(n)
    }

    /// What `key` (shifted to `shifted`, typing `text`) sends.
    fn sends(
        mode: u8,
        key: Key,
        shifted: Key,
        modifiers: Modifiers,
        text: Option<&str>,
        kind: Kind,
        location: Location,
    ) -> Option<String> {
        let e = KeyEvent {
            key: &key,
            shifted: &shifted,
            location,
            modifiers,
            text,
            kind,
        };
        super::super::encode(&e, flags(mode), true)
            .map(|b| String::from_utf8_lossy(&b).into_owned())
    }

    /// A press of `key` with `modifiers`, typing what it would.
    fn press(mode: u8, key: Key, modifiers: Modifiers) -> Option<String> {
        let (shifted, text) = typed(&key, modifiers);
        sends(
            mode,
            key,
            shifted,
            modifiers,
            text.as_deref(),
            Kind::Press,
            Location::Standard,
        )
    }

    fn event(mode: u8, key: Key, modifiers: Modifiers, kind: Kind) -> Option<String> {
        let (shifted, text) = typed(&key, modifiers);
        let text = (kind != Kind::Release).then_some(text).flatten();
        sends(
            mode,
            key,
            shifted,
            modifiers,
            text.as_deref(),
            kind,
            Location::Standard,
        )
    }

    /// What a US layout types for `key`.
    fn typed(key: &Key, m: Modifiers) -> (Key, Option<String>) {
        if *key == named(Named::Space) {
            return (key.clone(), Some(" ".into()));
        }
        let Some(c) = char_of(key) else {
            return (key.clone(), None);
        };
        let up = if m.shift() { c.to_ascii_uppercase() } else { c };
        // Ctrl makes a control character, as the window reports it.
        let text = if m.control() {
            char::from(c as u8 & 0x1f)
        } else {
            up
        };
        (
            Key::Character(up.to_string().into()),
            Some(text.to_string()),
        )
    }

    fn s(x: &str) -> Option<String> {
        Some(x.to_owned())
    }

    const NONE: Modifiers = Modifiers::empty();
    const SH: Modifiers = Modifiers::SHIFT;
    const CT: Modifiers = Modifiers::CTRL;
    const AL: Modifiers = Modifiers::ALT;

    #[test]
    fn disambiguate_sends_escape_and_modified_keys_as_codes() {
        assert_eq!(press(1, named(Named::Escape), NONE), s("\x1b[27u"));
        assert_eq!(press(1, ch("a"), NONE), s("a"));
        assert_eq!(press(1, ch("a"), SH), s("A"));
        assert_eq!(press(1, ch("a"), CT), s("\x1b[97;5u"));
        assert_eq!(press(1, ch("a"), AL), s("\x1b[97;3u"));
        assert_eq!(press(1, ch("a"), CT | SH), s("\x1b[97;6u"));
        assert_eq!(press(1, ch("a"), CT | AL), s("\x1b[97;7u"));
        assert_eq!(press(1, named(Named::Space), CT), s("\x1b[32;5u"));
        assert_eq!(press(1, named(Named::Space), NONE), s(" "));
    }

    #[test]
    fn enter_tab_and_backspace_keep_their_bytes_until_modified() {
        assert_eq!(press(1, named(Named::Enter), NONE), s("\r"));
        assert_eq!(press(1, named(Named::Tab), NONE), s("\t"));
        assert_eq!(press(1, named(Named::Backspace), NONE), s("\x7f"));
        assert_eq!(press(1, named(Named::Enter), SH), s("\x1b[13;2u"));
        assert_eq!(press(1, named(Named::Tab), SH), s("\x1b[9;2u"));
        assert_eq!(press(1, named(Named::Backspace), AL), s("\x1b[127;3u"));
        assert_eq!(press(1, named(Named::Enter), CT), s("\x1b[13;5u"));
    }

    #[test]
    fn function_keys_keep_their_old_forms_and_add_modifiers() {
        assert_eq!(press(1, named(Named::ArrowUp), NONE), s("\x1b[A"));
        assert_eq!(press(1, named(Named::ArrowUp), CT), s("\x1b[1;5A"));
        assert_eq!(press(1, named(Named::ArrowLeft), SH | AL), s("\x1b[1;4D"));
        assert_eq!(press(1, named(Named::F1), NONE), s("\x1bOP"));
        assert_eq!(press(1, named(Named::F1), CT), s("\x1b[1;5P"));
        assert_eq!(press(1, named(Named::F3), SH), s("\x1b[13;2~"));
        assert_eq!(press(1, named(Named::F5), NONE), s("\x1b[15~"));
        assert_eq!(press(1, named(Named::F5), CT), s("\x1b[15;5~"));
        assert_eq!(press(1, named(Named::Delete), AL), s("\x1b[3;3~"));
        assert_eq!(press(1, named(Named::PageDown), NONE), s("\x1b[6~"));
    }

    #[test]
    fn keypad_keys_have_their_own_numbers() {
        let kp = |key: Key, m: Modifiers, text: Option<&str>| {
            sends(1, key.clone(), key, m, text, Kind::Press, Location::Numpad)
        };
        assert_eq!(kp(named(Named::Enter), NONE, None), s("\x1b[57414u"));
        assert_eq!(kp(named(Named::ArrowUp), NONE, None), s("\x1b[57419u"));
        // A keypad digit types its digit, but is its own key with Ctrl.
        assert_eq!(kp(ch("1"), NONE, Some("1")), s("1"));
        assert_eq!(kp(ch("1"), CT, None), s("\x1b[57400;5u"));
        assert_eq!(kp(ch("+"), AL, Some("+")), s("\x1b[57413;3u"));
    }

    #[test]
    fn event_types_report_repeats_and_releases() {
        assert_eq!(event(3, ch("a"), CT, Kind::Repeat), s("\x1b[97;5:2u"));
        assert_eq!(event(3, ch("a"), CT, Kind::Release), s("\x1b[97;5:3u"));
        assert_eq!(
            event(3, named(Named::Escape), NONE, Kind::Release),
            s("\x1b[27;1:3u")
        );
        assert_eq!(
            event(3, named(Named::ArrowUp), NONE, Kind::Repeat),
            s("\x1b[1;1:2A")
        );
        assert_eq!(
            event(3, named(Named::ArrowUp), NONE, Kind::Release),
            s("\x1b[1;1:3A")
        );
        assert_eq!(
            event(3, named(Named::F5), NONE, Kind::Release),
            s("\x1b[15;1:3~")
        );
        // Text keys and Enter, Tab, Backspace report no release unless
        // every key is a code.
        assert_eq!(event(3, ch("a"), NONE, Kind::Repeat), s("a"));
        assert_eq!(event(3, ch("a"), NONE, Kind::Release), None);
        assert_eq!(event(3, named(Named::Enter), NONE, Kind::Release), None);
        // Without the flag, a repeat is a press and a release is nothing.
        assert_eq!(event(1, ch("a"), CT, Kind::Repeat), s("\x1b[97;5u"));
        assert_eq!(event(1, ch("a"), CT, Kind::Release), None);
    }

    #[test]
    fn alternate_keys_add_the_shifted_key() {
        assert_eq!(press(5, ch("a"), CT | SH), s("\x1b[97:65;6u"));
        assert_eq!(press(5, ch("a"), SH), s("A"), "Shift alone still types");
        assert_eq!(press(13, ch("a"), SH), s("\x1b[97:65;2u"));
        assert_eq!(
            press(5, ch("a"), CT),
            s("\x1b[97;5u"),
            "no Shift, no alternate"
        );
    }

    #[test]
    fn every_key_as_a_code_covers_text_enter_and_modifiers() {
        assert_eq!(press(8, ch("a"), NONE), s("\x1b[97u"));
        assert_eq!(press(8, ch("a"), SH), s("\x1b[97;2u"));
        assert_eq!(press(8, named(Named::Enter), NONE), s("\x1b[13u"));
        assert_eq!(press(8, named(Named::Tab), NONE), s("\x1b[9u"));
        assert_eq!(press(8, named(Named::Backspace), NONE), s("\x1b[127u"));
        assert_eq!(press(8, named(Named::ArrowUp), NONE), s("\x1b[A"));
        assert_eq!(press(8, named(Named::F1), NONE), s("\x1b[P"));
        assert_eq!(
            event(10, named(Named::Enter), NONE, Kind::Release),
            s("\x1b[13;1:3u")
        );
        assert_eq!(event(10, ch("a"), NONE, Kind::Release), s("\x1b[97;1:3u"));
        // A modifier counts itself while down.
        let shift = |kind, m, at| {
            sends(
                10,
                named(Named::Shift),
                named(Named::Shift),
                m,
                None,
                kind,
                at,
            )
        };
        assert_eq!(shift(Kind::Press, NONE, Location::Left), s("\x1b[57441;2u"));
        assert_eq!(
            shift(Kind::Release, SH, Location::Left),
            s("\x1b[57441;1:3u")
        );
        assert_eq!(
            shift(Kind::Press, NONE, Location::Right),
            s("\x1b[57447;2u")
        );
        // Without every key, modifiers alone send nothing.
        assert_eq!(press(1, named(Named::Shift), NONE), None);
    }

    #[test]
    fn associated_text_rides_with_every_key_as_a_code() {
        assert_eq!(press(24, ch("a"), NONE), s("\x1b[97;;97u"));
        assert_eq!(press(24, ch("a"), SH), s("\x1b[97;2;65u"));
        assert_eq!(press(16 | 1, ch("a"), NONE), s("a"), "only with every key");
        assert_eq!(event(26, ch("a"), NONE, Kind::Release), s("\x1b[97;1:3u"));
        assert_eq!(
            press(24, named(Named::Enter), NONE),
            s("\x1b[13u"),
            "no text"
        );
    }

    #[test]
    fn option_that_types_a_character_types_it() {
        let e = KeyEvent {
            key: &ch("2"),
            shifted: &ch("@"),
            location: Location::Standard,
            modifiers: AL,
            text: Some("@"),
            kind: Kind::Press,
        };
        assert_eq!(
            super::super::encode(&e, flags(1), false),
            Some(b"@".to_vec())
        );
        assert_eq!(
            super::super::encode(&e, flags(1), true),
            Some(b"\x1b[50;3u".to_vec())
        );
    }
}

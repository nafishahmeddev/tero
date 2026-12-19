//! Every keyboard shortcut, as data: what it does, where it works, and
//! its keys on each platform. Settings › Shortcuts lists this table, the
//! window's key routing reads it, and a terminal reads it to know which
//! keys to leave alone.
//!
//! The routing rule:
//! 1. A field being typed in keeps its own keys (copy, paste, select all).
//! 2. With a terminal holding the keyboard, a key in this table goes to
//!    Tero, and every other key goes to the shell. **Terminal** bindings
//!    work only there.
//! 3. Anywhere else only **App** bindings work.
//!
//! On macOS Tero's keys use ⌘, which a shell never receives. On Windows
//! and Linux they use Ctrl+Shift, because plain Ctrl+letter belongs to the
//! shell (Ctrl+C interrupt, Ctrl+K kill line, Ctrl+W rubout, Ctrl+L
//! clear). The reasoning is in docs/research/terminal-shortcuts.md.
//!
//! The table is plain data, so it can later be read from the user's own
//! bindings.
use iced::keyboard::{self, key::Named};
use iced::widget::pane_grid::{Axis, Direction};

/// Which platform's keys apply. Explicit, so each one can be tested on
/// any machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Mac,
    /// Windows and Linux.
    Other,
}

impl Platform {
    pub const CURRENT: Platform = if cfg!(target_os = "macos") {
        Platform::Mac
    } else {
        Platform::Other
    };
}

/// The modifiers held, exactly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mods {
    pub cmd: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

impl Mods {
    pub const NONE: Mods = Mods {
        cmd: false,
        ctrl: false,
        alt: false,
        shift: false,
    };
    const CMD: Mods = Mods {
        cmd: true,
        ..Mods::NONE
    };
    const CMD_SHIFT: Mods = Mods {
        cmd: true,
        shift: true,
        ..Mods::NONE
    };
    const CMD_ALT: Mods = Mods {
        cmd: true,
        alt: true,
        ..Mods::NONE
    };
    const CTRL: Mods = Mods {
        ctrl: true,
        ..Mods::NONE
    };
    const CTRL_SHIFT: Mods = Mods {
        ctrl: true,
        shift: true,
        ..Mods::NONE
    };
    const CTRL_SHIFT_ALT: Mods = Mods {
        ctrl: true,
        shift: true,
        alt: true,
        ..Mods::NONE
    };
    const ALT: Mods = Mods {
        alt: true,
        ..Mods::NONE
    };
    const SHIFT: Mods = Mods {
        shift: true,
        ..Mods::NONE
    };

    pub fn from_iced(m: keyboard::Modifiers) -> Self {
        Mods {
            cmd: m.logo(),
            ctrl: m.control(),
            alt: m.alt(),
            shift: m.shift(),
        }
    }
}

/// A key, by what it means rather than by layout position. A shifted
/// symbol counts as its base key: ⇧] is `]` with Shift held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Char(char),
    /// 1 to 9 (one binding covers the row).
    Digit,
    Enter,
    Tab,
    Backspace,
    Insert,
    Left,
    Right,
    Up,
    Down,
    PageUp,
    PageDown,
    Home,
    End,
    F11,
}

/// A key with the modifiers held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chord {
    pub key: Key,
    pub mods: Mods,
}

const fn chord(key: Key, mods: Mods) -> Chord {
    Chord { key, mods }
}

const fn ch(c: char, mods: Mods) -> Chord {
    chord(Key::Char(c), mods)
}

impl Chord {
    /// The chord a key press makes, with the digit it carries (for the
    /// 1–9 row). `None` for keys no binding can use.
    pub fn from_iced(key: &keyboard::Key, mods: keyboard::Modifiers) -> Option<(Chord, u8)> {
        let mods = Mods::from_iced(mods);
        let (key, digit) = match key.as_ref() {
            keyboard::Key::Named(n) => (
                match n {
                    Named::Enter => Key::Enter,
                    Named::Tab => Key::Tab,
                    Named::Backspace => Key::Backspace,
                    Named::Insert => Key::Insert,
                    Named::ArrowLeft => Key::Left,
                    Named::ArrowRight => Key::Right,
                    Named::ArrowUp => Key::Up,
                    Named::ArrowDown => Key::Down,
                    Named::PageUp => Key::PageUp,
                    Named::PageDown => Key::PageDown,
                    Named::Home => Key::Home,
                    Named::End => Key::End,
                    Named::F11 => Key::F11,
                    _ => return None,
                },
                0,
            ),
            keyboard::Key::Character(s) => {
                let mut chars = s.chars();
                let (Some(c), None) = (chars.next(), chars.next()) else {
                    return None;
                };
                let c = base(c.to_ascii_lowercase());
                match c {
                    '1'..='9' => (Key::Digit, c as u8 - b'0'),
                    _ => (Key::Char(c), 0),
                }
            }
            keyboard::Key::Unidentified => return None,
        };
        Some((Chord { key, mods }, digit))
    }
}

/// The unshifted key a shifted symbol is typed on (US layout, which
/// shortcut letters follow).
fn base(c: char) -> char {
    match c {
        '}' => ']',
        '{' => '[',
        '+' => '=',
        '_' => '-',
        ')' => '0',
        '!' => '1',
        '@' => '2',
        '#' => '3',
        '$' => '4',
        '%' => '5',
        '^' => '6',
        '&' => '7',
        '*' => '8',
        '(' => '9',
        '<' => ',',
        '>' => '.',
        other => other,
    }
}

/// Where a binding works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// Anywhere in the window.
    App,
    /// Only while a terminal holds the keyboard.
    Terminal,
}

/// What a shortcut does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    NewTab,
    LocalTerminal,
    ClosePane,
    Split(Axis),
    /// Show tab n (from 1).
    ShowTab(u8),
    NextTab,
    PreviousTab,
    /// Next (`true`) or previous pane.
    CyclePane(bool),
    FocusToward(Direction),
    Maximize,
    SaveWorkspace,
    SidePanel,
    Broadcast,
    Settings,
    /// In a terminal: find in its output. Elsewhere: the page's search.
    Find,
    /// Ask AI for a command, in the session in front.
    Ask,
    /// Start a conversation with AI that knows nothing of the last.
    AskAnew,
    /// Run the command an answer offers, or look for a fix.
    Run,
    Copy,
    Paste,
    SelectAll,
    /// Drop the scrollback and clear the screen, keeping the prompt.
    Clear,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    /// Put the window away in the Dock or taskbar.
    Minimize,
    /// The window fills the screen, or comes back.
    FullScreen,
    /// The next (`true`) or previous match while the find bar is open;
    /// next goes the way Return does in the bar (to older output).
    FindStep(bool),
    /// A screen of scrollback up (`true`) or down.
    ScrollPage(bool),
    /// The top (`true`) or bottom of the scrollback.
    ScrollEdge(bool),
    /// Bytes for the shell, for line editing the way the platform's text
    /// fields do it.
    Send(&'static [u8]),
}

/// One shortcut.
pub struct Binding {
    pub action: Action,
    /// As Settings names it.
    pub name: &'static str,
    pub scope: Scope,
    pub mac: &'static [Chord],
    pub other: &'static [Chord],
}

impl Binding {
    pub fn chords(&self, platform: Platform) -> &'static [Chord] {
        match platform {
            Platform::Mac => self.mac,
            Platform::Other => self.other,
        }
    }
}

/// Bytes for line editing.
pub mod line {
    /// Start of line (^A).
    pub const START: &[u8] = b"\x01";
    /// End of line (^E).
    pub const END: &[u8] = b"\x05";
    /// A word back (Esc b).
    pub const WORD_BACK: &[u8] = b"\x1bb";
    /// A word on (Esc f).
    pub const WORD_ON: &[u8] = b"\x1bf";
    /// Delete to the start of the line (^U).
    pub const DELETE_TO_START: &[u8] = b"\x15";
}

use Mods as M;

/// Every shortcut, in the order Settings shows them.
pub const BINDINGS: &[Binding] = &[
    // ---- window
    Binding {
        action: Action::NewTab,
        name: "New tab",
        scope: Scope::App,
        mac: &[ch('t', M::CMD)],
        other: &[ch('t', M::CTRL_SHIFT)],
    },
    Binding {
        action: Action::LocalTerminal,
        name: "Local terminal",
        scope: Scope::App,
        mac: &[ch('l', M::CMD)],
        other: &[ch('l', M::CTRL_SHIFT)],
    },
    Binding {
        action: Action::ClosePane,
        name: "Close pane",
        scope: Scope::App,
        mac: &[ch('w', M::CMD)],
        other: &[ch('w', M::CTRL_SHIFT)],
    },
    Binding {
        action: Action::NextTab,
        name: "Next tab",
        scope: Scope::App,
        mac: &[ch(']', M::CMD_SHIFT), chord(Key::Tab, M::CTRL)],
        other: &[chord(Key::Tab, M::CTRL), chord(Key::PageDown, M::CTRL)],
    },
    Binding {
        action: Action::PreviousTab,
        name: "Previous tab",
        scope: Scope::App,
        mac: &[
            ch('[', M::CMD_SHIFT),
            chord(
                Key::Tab,
                Mods {
                    ctrl: true,
                    shift: true,
                    ..M::NONE
                },
            ),
        ],
        other: &[chord(Key::Tab, M::CTRL_SHIFT), chord(Key::PageUp, M::CTRL)],
    },
    Binding {
        action: Action::ShowTab(0),
        name: "Show tab 1–9",
        scope: Scope::App,
        mac: &[chord(Key::Digit, M::CMD)],
        other: &[chord(Key::Digit, M::ALT)],
    },
    Binding {
        action: Action::Split(Axis::Vertical),
        name: "Split right",
        scope: Scope::App,
        mac: &[ch('d', M::CMD)],
        other: &[ch('d', M::CTRL_SHIFT)],
    },
    Binding {
        action: Action::Split(Axis::Horizontal),
        name: "Split down",
        scope: Scope::App,
        mac: &[ch('d', M::CMD_SHIFT)],
        other: &[ch('d', M::CTRL_SHIFT_ALT)],
    },
    Binding {
        action: Action::CyclePane(true),
        name: "Next pane",
        scope: Scope::App,
        mac: &[ch(']', M::CMD)],
        other: &[ch(']', M::CTRL_SHIFT)],
    },
    Binding {
        action: Action::CyclePane(false),
        name: "Previous pane",
        scope: Scope::App,
        mac: &[ch('[', M::CMD)],
        other: &[ch('[', M::CTRL_SHIFT)],
    },
    Binding {
        action: Action::FocusToward(Direction::Left),
        name: "Pane to the left",
        scope: Scope::App,
        mac: &[chord(Key::Left, M::CMD_ALT)],
        other: &[chord(Key::Left, M::CTRL_SHIFT_ALT)],
    },
    Binding {
        action: Action::FocusToward(Direction::Right),
        name: "Pane to the right",
        scope: Scope::App,
        mac: &[chord(Key::Right, M::CMD_ALT)],
        other: &[chord(Key::Right, M::CTRL_SHIFT_ALT)],
    },
    Binding {
        action: Action::FocusToward(Direction::Up),
        name: "Pane above",
        scope: Scope::App,
        mac: &[chord(Key::Up, M::CMD_ALT)],
        other: &[chord(Key::Up, M::CTRL_SHIFT_ALT)],
    },
    Binding {
        action: Action::FocusToward(Direction::Down),
        name: "Pane below",
        scope: Scope::App,
        mac: &[chord(Key::Down, M::CMD_ALT)],
        other: &[chord(Key::Down, M::CTRL_SHIFT_ALT)],
    },
    Binding {
        action: Action::Maximize,
        name: "Focus on one pane",
        scope: Scope::App,
        mac: &[ch('m', M::CMD_SHIFT), chord(Key::Enter, M::CMD_SHIFT)],
        other: &[ch('m', M::CTRL_SHIFT_ALT), chord(Key::Enter, M::CTRL_SHIFT)],
    },
    Binding {
        action: Action::SaveWorkspace,
        name: "Save tab as workspace",
        scope: Scope::App,
        mac: &[ch('s', M::CMD)],
        other: &[ch('s', M::CTRL_SHIFT)],
    },
    Binding {
        action: Action::SidePanel,
        name: "Side panel",
        scope: Scope::App,
        mac: &[ch('.', M::CMD)],
        other: &[ch('.', M::CTRL_SHIFT)],
    },
    Binding {
        action: Action::Broadcast,
        name: "Broadcast to all panes",
        scope: Scope::App,
        mac: &[ch('b', M::CMD)],
        other: &[ch('b', M::CTRL_SHIFT)],
    },
    Binding {
        action: Action::Settings,
        name: "Settings",
        scope: Scope::App,
        mac: &[ch(',', M::CMD)],
        other: &[ch(',', M::CTRL)],
    },
    Binding {
        action: Action::Find,
        name: "Find",
        scope: Scope::App,
        mac: &[ch('f', M::CMD)],
        other: &[ch('f', M::CTRL_SHIFT)],
    },
    Binding {
        action: Action::Ask,
        name: "Ask AI",
        scope: Scope::App,
        mac: &[ch('i', M::CMD)],
        other: &[ch('i', M::CTRL_SHIFT)],
    },
    Binding {
        action: Action::AskAnew,
        name: "New conversation with AI",
        scope: Scope::App,
        mac: &[ch('i', M::CMD_SHIFT)],
        other: &[ch('i', M::CTRL_SHIFT_ALT)],
    },
    Binding {
        action: Action::Run,
        name: "Run the suggested command",
        scope: Scope::App,
        mac: &[chord(Key::Enter, M::CMD)],
        other: &[chord(Key::Enter, M::CTRL)],
    },
    Binding {
        action: Action::FindStep(true),
        name: "Find next",
        scope: Scope::App,
        mac: &[ch('g', M::CMD)],
        other: &[ch('g', M::CTRL_SHIFT)],
    },
    Binding {
        action: Action::FindStep(false),
        name: "Find previous",
        scope: Scope::App,
        mac: &[ch('g', M::CMD_SHIFT)],
        other: &[ch('h', M::CTRL_SHIFT)],
    },
    Binding {
        action: Action::Minimize,
        name: "Minimise window",
        scope: Scope::App,
        mac: &[ch('m', M::CMD)],
        other: &[],
    },
    Binding {
        action: Action::FullScreen,
        name: "Full screen",
        scope: Scope::App,
        mac: &[ch(
            'f',
            Mods {
                cmd: true,
                ctrl: true,
                ..M::NONE
            },
        )],
        other: &[chord(Key::F11, M::NONE)],
    },
    // ---- terminal
    Binding {
        action: Action::Copy,
        name: "Copy",
        scope: Scope::Terminal,
        mac: &[ch('c', M::CMD)],
        other: &[ch('c', M::CTRL_SHIFT), chord(Key::Insert, M::CTRL)],
    },
    Binding {
        action: Action::Paste,
        name: "Paste",
        scope: Scope::Terminal,
        mac: &[ch('v', M::CMD)],
        other: &[ch('v', M::CTRL_SHIFT), chord(Key::Insert, M::SHIFT)],
    },
    Binding {
        action: Action::SelectAll,
        name: "Select all",
        scope: Scope::Terminal,
        mac: &[ch('a', M::CMD)],
        other: &[ch('a', M::CTRL_SHIFT)],
    },
    Binding {
        action: Action::Clear,
        name: "Clear scrollback",
        scope: Scope::Terminal,
        mac: &[ch('k', M::CMD)],
        other: &[ch('k', M::CTRL_SHIFT)],
    },
    Binding {
        action: Action::ZoomIn,
        name: "Larger text",
        scope: Scope::Terminal,
        mac: &[ch('=', M::CMD), ch('=', M::CMD_SHIFT)],
        other: &[ch('=', M::CTRL), ch('=', M::CTRL_SHIFT)],
    },
    Binding {
        action: Action::ZoomOut,
        name: "Smaller text",
        scope: Scope::Terminal,
        mac: &[ch('-', M::CMD)],
        other: &[ch('-', M::CTRL)],
    },
    Binding {
        action: Action::ZoomReset,
        name: "Text size as set",
        scope: Scope::Terminal,
        mac: &[ch('0', M::CMD)],
        other: &[ch('0', M::CTRL)],
    },
    Binding {
        action: Action::ScrollPage(true),
        name: "Scroll up a page",
        scope: Scope::Terminal,
        mac: &[chord(Key::PageUp, M::SHIFT)],
        other: &[chord(Key::PageUp, M::SHIFT)],
    },
    Binding {
        action: Action::ScrollPage(false),
        name: "Scroll down a page",
        scope: Scope::Terminal,
        mac: &[chord(Key::PageDown, M::SHIFT)],
        other: &[chord(Key::PageDown, M::SHIFT)],
    },
    Binding {
        action: Action::ScrollEdge(true),
        name: "Scroll to top",
        scope: Scope::Terminal,
        mac: &[chord(Key::Home, M::CMD)],
        other: &[chord(Key::Home, M::CTRL_SHIFT)],
    },
    Binding {
        action: Action::ScrollEdge(false),
        name: "Scroll to bottom",
        scope: Scope::Terminal,
        mac: &[chord(Key::End, M::CMD)],
        other: &[chord(Key::End, M::CTRL_SHIFT)],
    },
    Binding {
        action: Action::Send(line::START),
        name: "Start of line",
        scope: Scope::Terminal,
        mac: &[chord(Key::Left, M::CMD)],
        other: &[],
    },
    Binding {
        action: Action::Send(line::END),
        name: "End of line",
        scope: Scope::Terminal,
        mac: &[chord(Key::Right, M::CMD)],
        other: &[],
    },
    Binding {
        action: Action::Send(line::WORD_BACK),
        name: "Word back",
        scope: Scope::Terminal,
        mac: &[chord(Key::Left, M::ALT)],
        other: &[],
    },
    Binding {
        action: Action::Send(line::WORD_ON),
        name: "Word on",
        scope: Scope::Terminal,
        mac: &[chord(Key::Right, M::ALT)],
        other: &[],
    },
    Binding {
        action: Action::Send(line::DELETE_TO_START),
        name: "Delete to start of line",
        scope: Scope::Terminal,
        mac: &[chord(Key::Backspace, M::CMD)],
        other: &[],
    },
];

/// What `chord` does on `platform`, with a terminal holding the keyboard
/// or not. `digit` is the number typed on the 1–9 row.
pub fn resolve(platform: Platform, chord: Chord, digit: u8, terminal: bool) -> Option<Action> {
    let b = BINDINGS
        .iter()
        .find(|b| (b.scope == Scope::App || terminal) && b.chords(platform).contains(&chord))?;
    Some(match b.action {
        Action::ShowTab(_) => Action::ShowTab(digit),
        a => a,
    })
}

/// Whether a terminal holding the keyboard leaves this key to Tero.
/// Ctrl+Return is a program's own key but while a command is there to
/// run (`offers`); ⌘Return never is.
pub fn taken_from_terminal(
    platform: Platform,
    key: &keyboard::Key,
    mods: keyboard::Modifiers,
    offers: bool,
) -> bool {
    let bound = Chord::from_iced(key, mods).and_then(|(c, d)| resolve(platform, c, d, true));
    match bound {
        Some(Action::Run) => offers || platform == Platform::Mac,
        other => other.is_some(),
    }
}

/// A chord as keycaps, in the platform's words.
pub fn keycaps(platform: Platform, c: Chord) -> Vec<&'static str> {
    let m = c.mods;
    let mut caps = Vec::new();
    match platform {
        Platform::Mac => {
            for (on, cap) in [(m.ctrl, "⌃"), (m.alt, "⌥"), (m.shift, "⇧"), (m.cmd, "⌘")] {
                if on {
                    caps.push(cap);
                }
            }
        }
        Platform::Other => {
            for (on, cap) in [(m.ctrl, "Ctrl"), (m.shift, "Shift"), (m.alt, "Alt")] {
                if on {
                    caps.push(cap);
                }
            }
        }
    }
    caps.push(match c.key {
        Key::Char(c) => char_cap(c),
        Key::Digit => "1–9",
        Key::Enter => "↩",
        Key::Tab => "Tab",
        Key::Backspace => "⌫",
        Key::Insert => "Insert",
        Key::Left => "←",
        Key::Right => "→",
        Key::Up => "↑",
        Key::Down => "↓",
        Key::PageUp => "PgUp",
        Key::PageDown => "PgDn",
        Key::Home => "Home",
        Key::End => "End",
        Key::F11 => "F11",
    });
    caps
}

fn char_cap(c: char) -> &'static str {
    const CAPS: &[(char, &str)] = &[
        ('a', "A"),
        ('b', "B"),
        ('c', "C"),
        ('d', "D"),
        ('f', "F"),
        ('g', "G"),
        ('h', "H"),
        ('i', "I"),
        ('k', "K"),
        ('l', "L"),
        ('m', "M"),
        ('s', "S"),
        ('t', "T"),
        ('v', "V"),
        ('w', "W"),
        (']', "]"),
        ('[', "["),
        ('.', "."),
        (',', ","),
        ('=', "+"),
        ('-', "−"),
        ('0', "0"),
    ];
    CAPS.iter()
        .find(|(k, _)| *k == c)
        .map_or("?", |(_, cap)| cap)
}

#[cfg(test)]
mod tests {
    use super::*;
    use keyboard::Modifiers as Im;

    const BOTH: [Platform; 2] = [Platform::Mac, Platform::Other];

    /// Every keycap the window shows is drawn by the UI face itself, at
    /// the size and baseline of the text around it.
    #[test]
    fn every_keycap_is_drawn_by_the_ui_font() {
        for platform in BOTH {
            for b in BINDINGS {
                for chord in b.chords(platform) {
                    for cap in keycaps(platform, *chord) {
                        for ch in cap.chars() {
                            assert!(
                                tero_ui::fonts::ui_draws(ch),
                                "{ch:?} in {} ({platform:?})",
                                b.name
                            );
                        }
                    }
                }
            }
        }
    }

    fn press(platform: Platform, key: keyboard::Key, mods: Im, terminal: bool) -> Option<Action> {
        let (c, d) = Chord::from_iced(&key, mods)?;
        resolve(platform, c, d, terminal)
    }

    fn char_key(s: &str) -> keyboard::Key {
        keyboard::Key::Character(s.into())
    }

    #[test]
    fn no_two_bindings_share_keys_on_a_platform() {
        for p in BOTH {
            let all: Vec<Chord> = BINDINGS
                .iter()
                .flat_map(|b| b.chords(p).iter().copied())
                .collect();
            for (i, c) in all.iter().enumerate() {
                assert!(!all[i + 1..].contains(c), "{p:?}: {c:?} is bound twice");
            }
        }
    }

    #[test]
    fn every_key_settings_shows_has_a_cap() {
        for p in BOTH {
            for b in BINDINGS {
                for c in b.chords(p) {
                    assert!(!keycaps(p, *c).contains(&"?"), "{}: {c:?}", b.name);
                }
            }
        }
    }

    #[test]
    fn the_shell_keeps_its_control_keys_off_mac() {
        // Interrupt, kill line, rubout word, clear, end of input, suspend,
        // history search, start and end of line, paste back.
        for c in [
            "c", "k", "w", "l", "d", "z", "r", "a", "e", "u", "y", "v", "t", "f", "b",
        ] {
            assert_eq!(
                press(Platform::Other, char_key(c), Im::CTRL, true),
                None,
                "Ctrl+{c}"
            );
        }
        // Readline's undo is Ctrl+_ (Ctrl+Shift+-): left to the shell.
        assert_eq!(
            press(Platform::Other, char_key("_"), Im::CTRL | Im::SHIFT, true),
            None
        );
    }

    #[test]
    fn mac_never_takes_control_or_plain_option_letters() {
        for c in ["c", "k", "w", "l", "a", "e", "u", "r"] {
            assert_eq!(
                press(Platform::Mac, char_key(c), Im::CTRL, true),
                None,
                "⌃{c}"
            );
            assert_eq!(
                press(Platform::Mac, char_key(c), Im::ALT, true),
                None,
                "⌥{c}"
            );
        }
    }

    #[test]
    fn terminal_keys_work_only_in_a_terminal() {
        let cases = [
            (Platform::Mac, "k", Im::LOGO, Action::Clear),
            (Platform::Other, "K", Im::CTRL | Im::SHIFT, Action::Clear),
            (Platform::Mac, "c", Im::LOGO, Action::Copy),
            (Platform::Other, "C", Im::CTRL | Im::SHIFT, Action::Copy),
            (Platform::Mac, "v", Im::LOGO, Action::Paste),
            (Platform::Other, "V", Im::CTRL | Im::SHIFT, Action::Paste),
            (Platform::Mac, "a", Im::LOGO, Action::SelectAll),
            (Platform::Mac, "=", Im::LOGO, Action::ZoomIn),
            (Platform::Mac, "+", Im::LOGO | Im::SHIFT, Action::ZoomIn),
            (Platform::Other, "=", Im::CTRL, Action::ZoomIn),
            (Platform::Other, "-", Im::CTRL, Action::ZoomOut),
            (Platform::Mac, "0", Im::LOGO, Action::ZoomReset),
        ];
        for (p, key, mods, want) in cases {
            assert_eq!(
                press(p, char_key(key), mods, true),
                Some(want),
                "{p:?} {key}"
            );
            assert_eq!(
                press(p, char_key(key), mods, false),
                None,
                "{p:?} {key} outside"
            );
        }
    }

    #[test]
    fn app_keys_work_everywhere() {
        for terminal in [true, false] {
            assert_eq!(
                press(Platform::Mac, char_key("t"), Im::LOGO, terminal),
                Some(Action::NewTab)
            );
            assert_eq!(
                press(
                    Platform::Other,
                    char_key("T"),
                    Im::CTRL | Im::SHIFT,
                    terminal
                ),
                Some(Action::NewTab)
            );
            assert_eq!(
                press(Platform::Mac, char_key("f"), Im::LOGO, terminal),
                Some(Action::Find)
            );
        }
    }

    #[test]
    fn tabs_go_round_by_the_platform_keys() {
        let named = |n| keyboard::Key::Named(n);
        let mac = Platform::Mac;
        assert_eq!(
            press(mac, char_key("}"), Im::LOGO | Im::SHIFT, true),
            Some(Action::NextTab)
        );
        assert_eq!(
            press(mac, char_key("{"), Im::LOGO | Im::SHIFT, true),
            Some(Action::PreviousTab)
        );
        assert_eq!(
            press(mac, char_key("]"), Im::LOGO, true),
            Some(Action::CyclePane(true))
        );
        let other = Platform::Other;
        assert_eq!(
            press(other, named(Named::Tab), Im::CTRL, true),
            Some(Action::NextTab)
        );
        assert_eq!(
            press(other, named(Named::Tab), Im::CTRL | Im::SHIFT, true),
            Some(Action::PreviousTab)
        );
        assert_eq!(
            press(other, named(Named::PageDown), Im::CTRL, true),
            Some(Action::NextTab)
        );
        assert_eq!(
            press(mac, char_key("3"), Im::LOGO, false),
            Some(Action::ShowTab(3))
        );
        assert_eq!(
            press(other, char_key("3"), Im::ALT, false),
            Some(Action::ShowTab(3))
        );
    }

    #[test]
    fn mac_line_editing_sends_what_the_shell_reads() {
        let named = |n| keyboard::Key::Named(n);
        let mac = Platform::Mac;
        assert_eq!(
            press(mac, named(Named::ArrowLeft), Im::LOGO, true),
            Some(Action::Send(b"\x01"))
        );
        assert_eq!(
            press(mac, named(Named::ArrowRight), Im::LOGO, true),
            Some(Action::Send(b"\x05"))
        );
        assert_eq!(
            press(mac, named(Named::ArrowLeft), Im::ALT, true),
            Some(Action::Send(b"\x1bb"))
        );
        assert_eq!(
            press(mac, named(Named::ArrowRight), Im::ALT, true),
            Some(Action::Send(b"\x1bf"))
        );
        assert_eq!(
            press(mac, named(Named::Backspace), Im::LOGO, true),
            Some(Action::Send(b"\x15"))
        );
        // Elsewhere arrows go to the shell as the standard modified keys.
        let other = Platform::Other;
        for m in [Im::CTRL, Im::ALT, Im::SHIFT] {
            assert_eq!(press(other, named(Named::ArrowLeft), m, true), None);
        }
    }

    #[test]
    fn a_terminal_leaves_exactly_the_bound_keys() {
        let mac = Platform::Mac;
        assert!(taken_from_terminal(mac, &char_key("k"), Im::LOGO, false));
        assert!(!taken_from_terminal(mac, &char_key("k"), Im::CTRL, false));
        assert!(!taken_from_terminal(mac, &char_key("x"), Im::LOGO, false));
        let other = Platform::Other;
        assert!(taken_from_terminal(
            other,
            &char_key("K"),
            Im::CTRL | Im::SHIFT,
            false
        ));
        assert!(!taken_from_terminal(other, &char_key("k"), Im::CTRL, false));
        // ⌘Return types nothing; Ctrl+Return is the program's but while a
        // command is there to run.
        let enter = keyboard::Key::Named(keyboard::key::Named::Enter);
        assert!(taken_from_terminal(mac, &enter, Im::LOGO, false));
        assert!(!taken_from_terminal(other, &enter, Im::CTRL, false));
        assert!(taken_from_terminal(other, &enter, Im::CTRL, true));
        assert!(!taken_from_terminal(mac, &enter, Im::empty(), true));
    }

    #[test]
    fn function_keys_reach_full_screen_programs() {
        // File managers and monitors use F1–F10; only F11 (full screen)
        // is Tero's, and only off macOS.
        for f in [Named::F1, Named::F3, Named::F5, Named::F10] {
            for p in BOTH {
                assert_eq!(press(p, keyboard::Key::Named(f), Im::empty(), true), None);
            }
        }
        assert_eq!(
            press(
                Platform::Other,
                keyboard::Key::Named(Named::F11),
                Im::empty(),
                true
            ),
            Some(Action::FullScreen)
        );
        assert_eq!(
            press(
                Platform::Mac,
                keyboard::Key::Named(Named::F11),
                Im::empty(),
                true
            ),
            None
        );
    }

    #[test]
    fn system_and_scroll_keys() {
        let mac = Platform::Mac;
        assert_eq!(
            press(mac, char_key("m"), Im::LOGO, true),
            Some(Action::Minimize)
        );
        assert_eq!(
            press(mac, char_key("f"), Im::LOGO | Im::CTRL, true),
            Some(Action::FullScreen)
        );
        assert_eq!(
            press(mac, char_key("g"), Im::LOGO, false),
            Some(Action::FindStep(true))
        );
        assert_eq!(
            press(mac, char_key("G"), Im::LOGO | Im::SHIFT, false),
            Some(Action::FindStep(false))
        );
        for p in BOTH {
            assert_eq!(
                press(p, keyboard::Key::Named(Named::PageUp), Im::SHIFT, true),
                Some(Action::ScrollPage(true))
            );
            // Plain PgUp stays with the program (pagers, editors).
            assert_eq!(
                press(p, keyboard::Key::Named(Named::PageUp), Im::empty(), true),
                None
            );
        }
    }
}

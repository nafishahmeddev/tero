//! Settings: a dialog over the window, its sections at the left.
//! Changes apply as they are made; there is nothing to save.
use super::appearance;
use crate::app::{AiTest, SafeForm, SafeMessage};
use crate::look::LookEdit;
use iced::alignment;
use iced::widget::{column, container, row};
use std::fmt;
use tero_ai::Availability;
use tero_ai::provider::Unready;
use tero_core::safe::shelf::Shelf;
use tero_core::settings::{Appearance, Settings, TerminalSettings};
use tero_ui::components::{
    Button, Destination, DialogSection, Size, badge, button_row, keycaps, large_dialog, segmented,
    select, setting_row, setting_row_text, settings_group, status, switch, switch_off, typography,
};
use tero_ui::style::text::Class as TextClass;
use tero_ui::{Element, Icon, Theme, Tone, tokens};

/// Scheme cards per row in the dialog.
const SCHEME_COLUMNS: usize = 3;

/// The dialog's sections, listed at its left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Section {
    #[default]
    General,
    Terminal,
    Ai,
    Appearance,
    Shortcuts,
    Safes,
    About,
}

impl Section {
    pub const ALL: [Section; 7] = [
        Section::General,
        Section::Terminal,
        Section::Ai,
        Section::Appearance,
        Section::Shortcuts,
        Section::Safes,
        Section::About,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Section::General => "General",
            Section::Terminal => "Terminal",
            Section::Ai => "AI",
            Section::Appearance => "Appearance",
            Section::Shortcuts => "Shortcuts",
            Section::Safes => "Safes",
            Section::About => "About",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Section::General => Icon::Settings,
            Section::Terminal => Icon::Terminal,
            Section::Ai => Icon::Sparkle,
            Section::Appearance => Icon::Palette,
            Section::Shortcuts => Icon::Command,
            Section::Safes => Icon::Safe,
            Section::About => Icon::Info,
        }
    }

    fn subtitle(self) -> &'static str {
        match self {
            Section::General => "How sessions behave, saved on this device",
            Section::Terminal => "Colours, font and cursor for every host",
            Section::Ai => "Explain, fix and ask, with a model on this computer",
            Section::Appearance => "How Tero itself looks",
            Section::Shortcuts => "In the window, and in a terminal that has the keyboard",
            Section::Safes => "Where your hosts, keys and snippets are kept",
            Section::About => "Tero and the open-source parts it is made of",
        }
    }
}

/// Whether the dialog is up, and the section it shows (kept while it is
/// closed, so it opens where it was left).
#[derive(Debug, Default)]
pub struct State {
    pub open: bool,
    pub section: Section,
}

#[derive(Debug, Clone)]
pub enum Message {
    Open,
    Close,
    Section(Section),
    /// Something done to a safe from the Safes section.
    Safe(SafeMessage),
    Appearance(Appearance),
    Look(LookEdit),
    Scrollback(Scrollback),
    CopyOnSelect(bool),
    /// Switch AI on or off.
    Assist(bool),
    Ai(AiAction),
    Reset,
}

/// Something Settings › AI asks the app to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiAction {
    /// See whether the model answers, and how fast.
    Test,
    /// Forget the safe's record of requests.
    ClearRecord,
}

pub enum Action {
    None,
    /// For the safes: the dialog closes first when a form opens beside it.
    Safe(SafeMessage),
    Ai(AiAction),
    /// Preferences changed: save and apply them.
    Changed(Settings),
}

/// A scrollback choice, shown with its unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scrollback(pub usize);

impl fmt::Display for Scrollback {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} lines", tero_ui::format::thousands(self.0 as u64))
    }
}

pub fn update(state: &mut State, settings: &Settings, msg: Message) -> Action {
    let mut next = settings.clone();
    match msg {
        Message::Open => {
            state.open = true;
            return Action::None;
        }
        Message::Close => {
            state.open = false;
            return Action::None;
        }
        Message::Section(s) => {
            state.section = s;
            return Action::None;
        }
        Message::Safe(m) => {
            if matches!(m, SafeMessage::Form(_)) {
                state.open = false;
            }
            return Action::Safe(m);
        }
        Message::Appearance(a) => next.appearance = a,
        Message::Look(edit) => edit.apply_to_base(&mut next.terminal.look),
        Message::Scrollback(Scrollback(n)) => next.terminal.scrollback = n,
        Message::CopyOnSelect(on) => next.terminal.copy_on_select = on,
        Message::Assist(on) => next.ai.enabled = on,
        Message::Ai(a) => return Action::Ai(a),
        Message::Reset => next = Settings::default(),
    }
    if next == *settings {
        Action::None
    } else {
        Action::Changed(next)
    }
}

/// What the Safes section shows: the safes, and the one in use.
pub struct Safes<'a> {
    pub shelf: &'a Shelf,
    /// The safe in use is open (a password can be set only then).
    pub open: bool,
    pub has_password: bool,
}

/// What the AI section shows besides the settings.
#[derive(Clone, Copy)]
pub struct Ai {
    /// Whether the model was ready when last looked at; `None`: not yet
    /// looked at.
    pub status: Option<Availability>,
    pub test: AiTest,
    /// How many requests the open safe has a record of.
    pub requests: usize,
}

/// The dialog, on the section last shown.
pub fn view<'a>(
    state: &'a State,
    settings: &'a Settings,
    safes: Safes<'a>,
    ai: Ai,
    installed_fonts: &'a [String],
    theme: &'a Theme,
) -> Element<'a, Message> {
    let section = state.section;
    let body = match section {
        Section::General => general(settings),
        Section::Terminal => appearance::full(
            appearance::Look {
                effective: settings.terminal.look.clone(),
                host: None,
                below: &settings.terminal.look,
                installed: installed_fonts,
                theme,
                picker: appearance::Picker::Swatches(SCHEME_COLUMNS),
            },
            Message::Look,
        ),
        Section::Ai => ai_section(settings.ai.enabled, ai),
        Section::Appearance => look(settings),
        Section::Shortcuts => shortcuts(),
        Section::Safes => safes_section(safes),
        Section::About => about(),
    };
    let sections = Section::ALL
        .iter()
        .map(|&s| DialogSection {
            icon: s.icon(),
            label: s.label(),
            on_press: Message::Section(s),
        })
        .collect();
    let selected = Section::ALL.iter().position(|&s| s == section).unwrap_or(0);
    large_dialog(
        "Settings",
        sections,
        selected,
        section.subtitle(),
        body,
        Message::Close,
    )
}

/// AI: the switch, then the model it uses, where text goes and what was
/// sent. While it is off only the switch shows.
fn ai_section<'a>(on: bool, ai: Ai) -> Element<'a, Message> {
    let can = tero_ai::provider::HAS_SYSTEM_MODEL;
    let main = settings_group(
        "Assistance",
        [setting_row(
            "AI assistance",
            Some(if can {
                "Explain output, fix failed commands and ask for commands. Nothing runs without you."
            } else {
                "Needs a model on this computer: a Mac with Apple silicon and macOS 26 or later."
            }),
            if can || on {
                switch(on, Message::Assist)
            } else {
                switch_off(false)
            },
        )],
    );
    if !on {
        return main;
    }
    let (note, word, tone) = model_state(ai.status);
    let ready = ai.status == Some(Availability::Ready);
    let testing = ai.test == AiTest::Running;
    let mut test = row![]
        .spacing(tokens::space::SM)
        .align_y(alignment::Vertical::Center);
    if let AiTest::Ended(r) = ai.test {
        test = test.push(match r {
            Ok(took) => {
                typography::small(format!("Works · {:.1} s to first word", took.as_secs_f32()))
            }
            Err(e) => typography::small(e.words(tero_ai::TaskKind::Ask))
                .class(TextClass::Tone(Tone::Danger)),
        });
    }
    let test = test.push(
        Button::secondary(if testing { "Testing…" } else { "Test" })
            .size(Size::Sm)
            .on_press_maybe((ready && !testing).then_some(Message::Ai(AiAction::Test))),
    );
    let model = settings_group(
        "Model",
        [
            setting_row("On this Mac", Some(note), status(word, tone)),
            setting_row("Connection", None, test),
            setting_row(
                "Where your text goes",
                None,
                row![
                    Destination::ThisComputer
                        .icon()
                        .view(tokens::icon::SM, TextClass::Secondary),
                    typography::small("Stays on this Mac").class(TextClass::Primary),
                ]
                .spacing(tokens::space::INLINE)
                .align_y(alignment::Vertical::Center),
            ),
        ],
    );
    let sent = match ai.requests {
        0 => "None from this safe yet. Only the size and time are kept, never the text.".to_owned(),
        n => format!(
            "{} from this safe. Only the size and time are kept, never the text.",
            tero_ui::format::count(n, "request")
        ),
    };
    let privacy = settings_group(
        "Privacy",
        [setting_row_text(
            "Sent so far",
            sent,
            Button::secondary("Clear record")
                .size(Size::Sm)
                .on_press_maybe((ai.requests > 0).then_some(Message::Ai(AiAction::ClearRecord))),
        )],
    );
    column![main, model, privacy]
        .spacing(tokens::form::GROUP_GAP)
        .into()
}

/// The model's state: what to know or do about it, in a word, and the
/// word's tone.
fn model_state(status: Option<Availability>) -> (&'static str, &'static str, Tone) {
    match status {
        None => (
            "Runs on this Mac. Nothing leaves it.",
            "Checking…",
            Tone::Neutral,
        ),
        Some(Availability::Ready) => (
            "Runs on this Mac. Nothing leaves it.",
            "Ready",
            Tone::Success,
        ),
        Some(Availability::Unavailable(Unready::Preparing)) => (
            "macOS is still downloading the model. It is ready when that finishes.",
            "Not ready yet",
            Tone::Warning,
        ),
        Some(Availability::Unavailable(Unready::TurnedOff)) => (
            "Turn on Apple Intelligence in System Settings to use it.",
            "Turned off",
            Tone::Warning,
        ),
        Some(Availability::Unavailable(_)) => (
            "Needs a Mac with Apple silicon and macOS 26 or later.",
            "Not available",
            Tone::Danger,
        ),
    }
}

/// Tero's own light or dark look.
fn look(settings: &Settings) -> Element<'_, Message> {
    settings_group(
        "Interface",
        [setting_row(
            "Theme",
            Some("System follows your Mac's light or dark setting."),
            segmented(
                &[
                    (Appearance::System, "System"),
                    (Appearance::Day, "Light"),
                    (Appearance::Night, "Dark"),
                ],
                settings.appearance,
                Message::Appearance,
            ),
        )],
    )
}

/// Every safe, the one in use marked; then making, opening and changing
/// safes.
fn safes_section(s: Safes<'_>) -> Element<'_, Message> {
    let safe = Message::Safe;
    let rows = s.shelf.safes.iter().map(|e| {
        let in_use = s.shelf.current == Some(e.id);
        let control: Element<'_, Message> = if in_use {
            badge("In use", Tone::Accent)
        } else {
            Button::secondary("Open")
                .size(Size::Sm)
                .on_press(safe(SafeMessage::Switch(e.id)))
                .into()
        };
        // A file elsewhere (a synced folder) shows where it is.
        let place = if e.file.is_absolute() {
            e.file.to_str()
        } else {
            Some("In Tero's folder on this computer")
        };
        setting_row(e.name.as_str(), place, control)
    });
    let list = settings_group("Safes", rows);
    let add = button_row([
        Button::secondary("Open from file…")
            .icon(Icon::Files)
            .size(Size::Sm)
            .on_press(safe(SafeMessage::Form(SafeForm::OpenFile {
                path: String::new(),
                error: None,
            })))
            .into(),
        Button::secondary("New safe…")
            .icon(Icon::Add)
            .size(Size::Sm)
            .on_press(safe(SafeMessage::Form(SafeForm::New {
                name: String::new(),
            })))
            .into(),
    ]);
    let mut col = column![list, add].spacing(tokens::form::GROUP_GAP);
    if let Some(current) = s.shelf.current.and_then(|id| s.shelf.entry(id)) {
        let in_use = settings_group(
            "The safe in use",
            [
                setting_row(
                    "Name",
                    Some("Shown on the safe tab in the title bar."),
                    Button::secondary("Rename…")
                        .size(Size::Sm)
                        .on_press(safe(SafeMessage::Form(SafeForm::Rename {
                            id: current.id,
                            name: current.name.clone(),
                        }))),
                ),
                setting_row(
                    "Password",
                    Some(if s.has_password {
                        "Opens this safe on a computer without its key."
                    } else {
                        "None: only computers with this safe's key open it."
                    }),
                    Button::secondary(if s.has_password {
                        "Change…"
                    } else {
                        "Set…"
                    })
                    .size(Size::Sm)
                    .on_press_maybe(s.open.then(|| {
                        safe(SafeMessage::Form(SafeForm::Password {
                            password: String::new(),
                            again: String::new(),
                            busy: false,
                        }))
                    })),
                ),
                setting_row(
                    "Remove from list",
                    Some("The file stays where it is. Tero always keeps one safe."),
                    Button::danger("Remove…").size(Size::Sm).on_press_maybe(
                        (s.shelf.safes.len() > 1).then(|| safe(SafeMessage::Remove(current.id))),
                    ),
                ),
            ],
        );
        col = col.push(in_use);
    }
    col.into()
}

/// Every app-wide shortcut, as keycaps.
fn shortcuts<'a>() -> Element<'a, Message> {
    use crate::keymap::{BINDINGS, Platform, Scope, keycaps as caps};
    let group = |title: &'a str, scope: Scope| {
        let rows = BINDINGS
            .iter()
            .filter(|b| b.scope == scope)
            .filter_map(|b| {
                let first = b.chords(Platform::CURRENT).first()?;
                Some(setting_row(
                    b.name,
                    None,
                    keycaps(&caps(Platform::CURRENT, *first)),
                ))
            });
        settings_group(title, rows)
    };
    column![
        group("Window", Scope::App),
        group("In a terminal", Scope::Terminal),
    ]
    .spacing(tokens::form::GROUP_GAP)
    .into()
}

/// The version, and the open-source parts Tero ships with their licences.
fn about<'a>() -> Element<'a, Message> {
    let version = settings_group(
        "Tero",
        [setting_row(
            "Version",
            None,
            typography::body(env!("CARGO_PKG_VERSION")),
        )],
    );
    let parts = settings_group(
        "Open-source parts",
        CREDITS
            .iter()
            .map(|(name, licence)| setting_row(name, None, typography::small(*licence))),
    );
    column![version, parts]
        .spacing(tokens::form::GROUP_GAP)
        .into()
}

/// What Tero bundles, and under which licence.
const CREDITS: &[(&str, &str)] = &[
    ("Figtree (interface type)", "SIL Open Font License 1.1"),
    ("JetBrains Mono", "SIL Open Font License 1.1"),
    ("IBM Plex Mono", "SIL Open Font License 1.1"),
    ("Fira Mono", "SIL Open Font License 1.1"),
    ("Lucide (interface icons)", "ISC License"),
    ("Simple Icons (system marks)", "CC0 1.0"),
    ("iTerm2 colour schemes", "MIT License"),
];

fn general(settings: &Settings) -> Element<'_, Message> {
    let t = &settings.terminal;
    let sessions = settings_group(
        "Sessions",
        [
            setting_row(
                "Scrollback",
                Some("History kept per session."),
                container(select(
                    TerminalSettings::SCROLLBACK.map(Scrollback).to_vec(),
                    Some(Scrollback(t.scrollback)),
                    Message::Scrollback,
                ))
                .width(tokens::field::SHORT),
            ),
            setting_row(
                "Copy on select",
                Some("Selected text goes to the clipboard right away."),
                switch(t.copy_on_select, Message::CopyOnSelect),
            ),
        ],
    );
    let reset = row![
        typography::small("Preferences apply right away."),
        iced::widget::space::horizontal(),
        Button::ghost("Restore defaults")
            .size(Size::Sm)
            .on_press_maybe((*settings != Settings::default()).then_some(Message::Reset)),
    ]
    .spacing(tokens::space::MD)
    .align_y(alignment::Vertical::Center);

    column![sessions, reset]
        .spacing(tokens::form::GROUP_GAP)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_opens_closes_and_opens_on_the_section_left() {
        let mut state = State::default();
        let settings = Settings::default();
        update(&mut state, &settings, Message::Open);
        assert!(state.open);
        update(&mut state, &settings, Message::Section(Section::Safes));
        update(&mut state, &settings, Message::Close);
        assert!(!state.open);
        update(&mut state, &settings, Message::Open);
        assert_eq!(state.section, Section::Safes);
    }

    #[test]
    fn a_safe_form_closes_the_dialog_so_its_pane_shows() {
        let mut state = State {
            open: true,
            section: Section::Safes,
        };
        let settings = Settings::default();
        let form = SafeMessage::Form(SafeForm::New {
            name: String::new(),
        });
        assert!(matches!(
            update(&mut state, &settings, Message::Safe(form)),
            Action::Safe(_)
        ));
        assert!(!state.open);
        // Switching safes leaves it open.
        state.open = true;
        update(
            &mut state,
            &settings,
            Message::Safe(SafeMessage::Switch(uuid::Uuid::nil())),
        );
        assert!(state.open);
    }

    #[test]
    fn changes_apply_as_made() {
        let mut state = State::default();
        let settings = Settings::default();
        assert!(matches!(
            update(
                &mut state,
                &settings,
                Message::CopyOnSelect(!settings.terminal.copy_on_select)
            ),
            Action::Changed(_)
        ));
    }
}

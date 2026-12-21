//! Settings: a dialog over the window, its sections at the left.
//! Changes apply as they are made; there is nothing to save.
use super::appearance;
use crate::app::{AiKey, AiTest, Check, RUNNING, SafeForm, SafeMessage};
use crate::assist;
use crate::look::LookEdit;
use crate::platform::notify::Permission;
use iced::alignment;
use iced::widget::{column, container, row};
use std::fmt;
use tero_ai::provider::address::BadAddress;
use tero_ai::provider::{HAS_SYSTEM_MODEL, Unready};
use tero_ai::{Availability, ProviderKind};
use tero_core::safe::shelf::Shelf;
use tero_core::settings::{AiSettings, Appearance, NotifySettings, Settings, TerminalSettings};
use tero_ui::components::{
    Activity, Button, Destination, DialogSection, Size, TextField, activity, badge, button_row,
    keycaps, large_dialog, marked_setting_row, segmented, select, setting_row, setting_row_text,
    settings_group, status, switch, typography,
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
            Section::Ai => "Explain, fix and ask, with the model you choose",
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
    /// The API key being typed. It leaves here only for the keychain.
    key: String,
    key_shown: bool,
    /// Whether the system lets Tero show notifications, once asked.
    pub notify: Option<Permission>,
    /// The word being typed into Highlight words.
    word: String,
}

impl State {
    fn drop_key(&mut self) {
        self.key.clear();
        self.key_shown = false;
    }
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
    /// The word being typed into Highlight words.
    HighlightWord(String),
    Scrollback(Scrollback),
    CopyOnSelect(bool),
    /// Try lost connections again by themselves.
    Reconnect(bool),
    /// What raises a notification.
    Notify(NotifySettings),
    /// Open the system's settings for Tero's notifications.
    NotificationSettings,
    /// Switch AI on or off.
    Assist(bool),
    /// The model AI uses.
    Provider(ProviderKind),
    Address(String),
    ModelName(String),
    /// Show what is sent to a cloud model first, or don't.
    PreviewCloud(bool),
    Remember(bool),
    /// Whether shells are asked to say how their commands end.
    ShellReports(bool),
    /// The API key, as it is typed.
    Key(String),
    ShowKey(bool),
    SaveKey,
    Ai(AiAction),
    Reset,
    /// Check for a newer Tero now.
    CheckForUpdates,
    /// Open the newer version's release page.
    SeeWhatsNew,
    /// Check once a day by itself, or only when asked.
    CheckAutomatically(bool),
}

/// Something Settings › AI asks the app to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiAction {
    /// Open the system's settings for its own model.
    SystemSettings,
    /// See whether the model answers, and how fast.
    Test,
    /// Forget the safe's record of requests.
    ClearRecord,
    /// Keep this key for the chosen service, in the keychain.
    SaveKey(String),
    RemoveKey,
}

pub enum Action {
    None,
    /// Open the system's settings for Tero's notifications.
    NotificationSettings,
    /// For the safes: the dialog closes first when a form opens beside it.
    Safe(SafeMessage),
    Ai(AiAction),
    /// Preferences changed: save and apply them.
    Changed(Box<Settings>),
    CheckForUpdates,
    SeeWhatsNew,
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
            state.drop_key();
            return Action::None;
        }
        Message::Section(s) => {
            state.drop_key();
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
        Message::Look(edit) => {
            // A word added leaves the field empty for the next.
            if matches!(edit, LookEdit::Highlights(_)) {
                state.word.clear();
            }
            edit.apply_to_base(&mut next.terminal.look);
        }
        Message::HighlightWord(w) => {
            state.word = w;
            return Action::None;
        }
        Message::Scrollback(Scrollback(n)) => next.terminal.scrollback = n,
        Message::CopyOnSelect(on) => next.terminal.copy_on_select = on,
        Message::Reconnect(on) => next.terminal.reconnect = on,
        Message::Notify(n) => next.notify = n,
        Message::NotificationSettings => return Action::NotificationSettings,
        Message::CheckForUpdates => return Action::CheckForUpdates,
        Message::SeeWhatsNew => return Action::SeeWhatsNew,
        Message::CheckAutomatically(on) => next.updates.automatic = on,
        Message::Assist(on) => next.ai.enabled = on,
        Message::Provider(p) => {
            state.drop_key();
            next.ai.provider = p;
        }
        Message::Address(a) => {
            if let Some(server) = next.ai.server_mut() {
                server.address = a;
            }
        }
        Message::ModelName(m) => next.ai.set_model(m),
        Message::ShellReports(on) => next.terminal.shell_reports = on,
        Message::PreviewCloud(on) => next.ai.preview_cloud = on,
        Message::Remember(on) => next.ai.remember = on,
        Message::Key(k) => {
            state.key = k;
            return Action::None;
        }
        Message::ShowKey(on) => {
            state.key_shown = on;
            return Action::None;
        }
        Message::SaveKey => {
            let key = state.key.trim().to_owned();
            if key.is_empty() {
                return Action::None;
            }
            state.drop_key();
            return Action::Ai(AiAction::SaveKey(key));
        }
        Message::Ai(a) => return Action::Ai(a),
        Message::Reset => next = Settings::default(),
    }
    if next == *settings {
        Action::None
    } else {
        Action::Changed(Box::new(next))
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
    /// Whether the chosen service's key is saved.
    pub key: AiKey,
    /// How many requests the open safe has a record of.
    pub requests: usize,
}

/// The dialog, on the section last shown.
/// What Settings › About shows of checking for a newer Tero.
pub struct Updates<'a> {
    pub check: &'a Check,
    pub zone: &'a tero_ui::format::TimeZone,
}

#[allow(clippy::too_many_arguments)]
pub fn view<'a>(
    state: &'a State,
    settings: &'a Settings,
    safes: Safes<'a>,
    ai: Ai,
    updates: Updates<'a>,
    installed_fonts: &'a [String],
    theme: &'a Theme,
) -> Element<'a, Message> {
    let section = state.section;
    let body = match section {
        Section::General => general(settings, state.notify),
        Section::Terminal => appearance::full(
            appearance::Look {
                effective: settings.terminal.look.clone(),
                host: None,
                below: &settings.terminal.look,
                installed: installed_fonts,
                theme,
                picker: appearance::Picker::Swatches(SCHEME_COLUMNS),
                word: &state.word,
            },
            Message::Look,
            Message::HighlightWord,
        ),
        Section::Ai => ai_section(state, &settings.ai, ai),
        Section::Appearance => look(settings),
        Section::Shortcuts => shortcuts(),
        Section::Safes => safes_section(safes),
        Section::About => about(settings.updates.automatic, updates),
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

/// What the system calls its store of secrets.
const KEYCHAIN: &str = if cfg!(target_os = "macos") {
    "Keychain"
} else {
    "your system's keychain"
};

/// A model provider, by the name the picker shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ProviderChoice(ProviderKind);

impl ProviderChoice {
    /// The ones this kind of computer can use.
    fn all() -> Vec<Self> {
        [
            ProviderKind::OnDevice,
            ProviderKind::LocalServer,
            ProviderKind::Anthropic,
            ProviderKind::CloudCompatible,
        ]
        .into_iter()
        .filter(|p| HAS_SYSTEM_MODEL || *p != ProviderKind::OnDevice)
        .map(Self)
        .collect()
    }
}

impl fmt::Display for ProviderChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.0 {
            ProviderKind::OnDevice => "On this Mac",
            ProviderKind::LocalServer => "Local server",
            ProviderKind::Anthropic => "Anthropic",
            ProviderKind::CloudCompatible => "OpenAI-compatible",
        })
    }
}

/// AI: the switch, then the model it uses and how it is reached, where
/// text goes and what was sent. While it is off only the switch shows.
fn ai_section<'a>(state: &'a State, set: &'a AiSettings, ai: Ai) -> Element<'a, Message> {
    let main = settings_group(
        "Assistance",
        [setting_row(
            "AI assistance",
            Some(
                "Ask at the prompt, explain output and fix what fails. Nothing runs until you press Run.",
            ),
            switch(set.enabled, Message::Assist),
        )],
    );
    if !set.enabled {
        return main;
    }
    column![
        main,
        settings_group("Model", model_rows(state, set, ai)),
        settings_group("Privacy", privacy_rows(set, ai)),
    ]
    .spacing(tokens::form::GROUP_GAP)
    .into()
}

fn model_rows<'a>(state: &'a State, set: &'a AiSettings, ai: Ai) -> Vec<Element<'a, Message>> {
    let field = |f: TextField<'a, Message>| container(f).width(tokens::field::MEDIUM);
    let picker = select(
        ProviderChoice::all(),
        Some(ProviderChoice(set.provider)),
        |p: ProviderChoice| Message::Provider(p.0),
    );
    let mut rows = vec![setting_row(
        "Provider",
        Some(provider_note(set, ai.status)),
        container(picker).width(tokens::field::MEDIUM),
    )];
    if let Some(server) = set.server() {
        // Nothing typed yet is not a mistake.
        let wrong = match set.address() {
            Some(Err(e)) if !server.address.trim().is_empty() => Some(e),
            _ => None,
        };
        let placeholder = match set.provider {
            ProviderKind::LocalServer => "http://localhost:11434/v1",
            _ => "https://api.example.com/v1",
        };
        rows.push(setting_row(
            "Server address",
            None,
            field(
                TextField::new(placeholder, &server.address)
                    .on_input(Message::Address)
                    .error(wrong.map(BadAddress::words)),
            ),
        ));
    }
    if let Some(model) = set.model() {
        let placeholder = match set.provider {
            ProviderKind::Anthropic => tero_core::settings::ANTHROPIC_MODEL,
            _ => "llama3.2",
        };
        rows.push(setting_row(
            "Model name",
            None,
            field(TextField::new(placeholder, model).on_input(Message::ModelName)),
        ));
    }
    if set.provider.is_cloud() {
        rows.push(key_row(state, set, ai.key));
    }
    rows.push(setting_row("Connection", None, connection(set, ai)));
    if let Some(goes) = goes_row(set) {
        rows.push(goes);
    }
    rows
}

/// The API key: a field to type it in, or that it is saved.
fn key_row<'a>(state: &'a State, set: &AiSettings, key: AiKey) -> Element<'a, Message> {
    if set.api_key().is_none() {
        return setting_row(
            "API key",
            Some("Enter the server address first."),
            typography::small("Not set"),
        );
    }
    match key {
        AiKey::Unknown => setting_row("API key", None, typography::small("Checking…")),
        AiKey::Saved => setting_row_text(
            "API key",
            format!("Saved in {KEYCHAIN}"),
            Button::secondary("Remove")
                .size(Size::Sm)
                .on_press(Message::Ai(AiAction::RemoveKey)),
        ),
        AiKey::Missing => {
            let typed = !state.key.trim().is_empty();
            let field = TextField::new("Paste your key", &state.key)
                .reveal(state.key_shown, Message::ShowKey)
                .on_input(Message::Key)
                .on_submit(Message::SaveKey);
            setting_row_text(
                "API key",
                format!("Kept in {KEYCHAIN}, never in a safe."),
                container(
                    row![
                        field,
                        Button::secondary("Save").on_press_maybe(typed.then_some(Message::SaveKey)),
                    ]
                    .spacing(tokens::space::SM)
                    .align_y(alignment::Vertical::Center),
                )
                .width(tokens::field::MEDIUM),
            )
        }
    }
}

/// Whether the model can be used, what its test found, and Test.
fn connection<'a>(set: &AiSettings, ai: Ai) -> Element<'a, Message> {
    let ready = ai.status == Some(Availability::Ready);
    let testing = ai.test == AiTest::Running;
    let mut line = row![]
        .spacing(tokens::space::SM)
        .align_y(alignment::Vertical::Center);
    line = match ai.test {
        AiTest::Ended(Ok(took)) => line.push(typography::small(format!(
            "Works · {:.1} s to first word",
            took.as_secs_f32()
        ))),
        AiTest::Ended(Err(e)) => {
            line.push(typography::small(e.short()).class(TextClass::Tone(Tone::Danger)))
        }
        AiTest::Untried | AiTest::Running => match model_state(set, ai.status) {
            Some((word, tone)) => line.push(status(word, tone)),
            None => line,
        },
    };
    if system_settings_help(set, ai.status) {
        // Nothing to test yet; this is where it is put right.
        return line
            .push(
                Button::secondary("Open System Settings")
                    .size(Size::Sm)
                    .on_press(Message::Ai(AiAction::SystemSettings)),
            )
            .into();
    }
    line.push(
        Button::secondary(if testing { "Testing…" } else { "Test" })
            .size(Size::Sm)
            .on_press_maybe((ready && !testing).then_some(Message::Ai(AiAction::Test))),
    )
    .into()
}

/// Where text goes. Not said while there is no address to name.
fn goes_row<'a>(set: &AiSettings) -> Option<Element<'a, Message>> {
    let (at, words) = match set.provider {
        ProviderKind::OnDevice => (Destination::ThisComputer, "Stays on this Mac".to_owned()),
        _ => (
            if set.leaves_network() {
                Destination::Cloud
            } else {
                Destination::LocalServer
            },
            format!("Goes to {}", assist::goes_to(set)?),
        ),
    };
    Some(setting_row(
        "Where your text goes",
        None,
        row![
            at.icon().view(tokens::icon::SM, TextClass::Secondary),
            typography::small(words).class(TextClass::Primary),
        ]
        .spacing(tokens::space::INLINE)
        .align_y(alignment::Vertical::Center),
    ))
}

fn privacy_rows<'a>(set: &AiSettings, ai: Ai) -> Vec<Element<'a, Message>> {
    let mut rows = vec![];
    if set.leaves_network() {
        rows.push(setting_row(
            "Show what's sent to cloud models",
            Some("Once per session, and when something new goes with a question."),
            switch(set.preview_cloud, Message::PreviewCloud),
        ));
    }
    rows.push(setting_row(
        "Remember conversations",
        Some("The last one on each host, for 7 days, sealed in your safe. Off deletes them."),
        switch(set.remember, Message::Remember),
    ));
    let sent = match ai.requests {
        0 => "None from this safe yet. Only the size and time are kept, never the text.".to_owned(),
        n => format!(
            "{} from this safe. Only the size and time are kept, never the text.",
            tero_ui::format::count(n, "request")
        ),
    };
    rows.push(setting_row_text(
        "Sent so far",
        sent,
        Button::secondary("Clear record")
            .size(Size::Sm)
            .on_press_maybe((ai.requests > 0).then_some(Message::Ai(AiAction::ClearRecord))),
    ));
    rows
}

/// All that macOS tells is that its model isn't ready; these are what it
/// waits for.
const PREPARING: &str = "macOS hasn't finished setting up its model. It needs time to download, \
     and Siri in the same language as this Mac.";

/// Whether macOS's own settings are where the model is put right.
pub fn system_settings_help(set: &AiSettings, status: Option<Availability>) -> bool {
    set.provider == ProviderKind::OnDevice
        && matches!(
            status,
            Some(Availability::Unavailable(
                Unready::TurnedOff | Unready::Preparing | Unready::Unknown
            ))
        )
}

/// What to know about the chosen provider, or do about it.
fn provider_note(set: &AiSettings, status: Option<Availability>) -> &'static str {
    match set.provider {
        ProviderKind::OnDevice => match status {
            None | Some(Availability::Ready) => "Runs on this Mac. Nothing leaves it.",
            Some(Availability::Unavailable(Unready::Preparing)) => PREPARING,
            Some(Availability::Unavailable(Unready::TurnedOff)) => {
                "Turn on Apple Intelligence in System Settings to use it."
            }
            Some(Availability::Unavailable(Unready::Unknown)) => {
                "macOS says its model can't be used now, and not why."
            }
            Some(Availability::Unavailable(_)) => {
                "Needs a Mac with Apple silicon and macOS 26 or later."
            }
        },
        ProviderKind::LocalServer if set.leaves_network() => {
            "This address is outside your network: text sent there crosses the internet."
        }
        ProviderKind::LocalServer => "A model server on this computer or your network.",
        ProviderKind::Anthropic | ProviderKind::CloudCompatible => {
            "Sent over the internet to the provider you choose."
        }
    }
}

/// The model's state in a word, and the word's tone. A server that is
/// set up has nothing to say until it is tested.
fn model_state(set: &AiSettings, status: Option<Availability>) -> Option<(&'static str, Tone)> {
    Some(match status {
        None => ("Checking…", Tone::Neutral),
        Some(Availability::Ready) if set.provider != ProviderKind::OnDevice => return None,
        Some(Availability::Ready) => ("Ready", Tone::Success),
        Some(Availability::Unavailable(Unready::Preparing)) => ("Not ready yet", Tone::Warning),
        Some(Availability::Unavailable(Unready::TurnedOff)) => ("Turned off", Tone::Warning),
        Some(Availability::Unavailable(Unready::NotSetUp)) => ("Not set up yet", Tone::Neutral),
        Some(Availability::Unavailable(_)) => ("Not available", Tone::Danger),
    })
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

/// The version and whether a newer one is out, and the open-source parts
/// Tero ships with their licences.
fn about<'a>(automatic: bool, updates: Updates<'a>) -> Element<'a, Message> {
    let version = settings_group(
        "Tero",
        [
            version_row(updates),
            setting_row(
                "Check for updates automatically",
                Some("Asks GitHub once a day. Nothing about you or your hosts is sent."),
                switch(automatic, Message::CheckAutomatically),
            ),
        ],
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

/// Where checking for a newer Tero stands, and the one thing to do.
fn version_row<'a>(u: Updates<'a>) -> Element<'a, Message> {
    let check = |label: &'static str| {
        Button::secondary(label)
            .size(Size::Sm)
            .on_press(Message::CheckForUpdates)
    };
    let (words, button) = match u.check {
        Check::Never => (format!("Tero {RUNNING}"), check("Check for updates")),
        Check::Checking { .. } => (
            "Checking for updates…".to_owned(),
            Button::secondary("Check for updates")
                .size(Size::Sm)
                .icon(Icon::Spinner),
        ),
        Check::UpToDate { at } => (
            format!(
                "Tero {RUNNING} is up to date · checked {}",
                tero_ui::format::clock(*at, u.zone)
            ),
            check("Check for updates"),
        ),
        Check::Available(v) => (
            format!("Tero {v} is available"),
            Button::primary("See what's new")
                .size(Size::Sm)
                .on_press(Message::SeeWhatsNew),
        ),
        Check::Failed(f) => (
            format!("Couldn't check for updates: {}", f.words()),
            check("Try again"),
        ),
    };
    setting_row_text("Version", words, button)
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

/// Settings › General › Notify me when: three kinds, each led by the tab
/// mark it goes with; when the system has them off for Tero, a way there
/// first.
fn notify_group(n: &NotifySettings, permission: Option<Permission>) -> Element<'_, Message> {
    let set = |change: fn(&mut NotifySettings, bool)| {
        let n = n.clone();
        move |on| {
            let mut next = n.clone();
            change(&mut next, on);
            Message::Notify(next)
        }
    };
    let off = (permission == Some(Permission::Denied)).then(|| {
        setting_row(
            "Notifications are off for Tero in System Settings",
            None,
            Button::secondary("Open System Settings")
                .size(Size::Sm)
                .on_press(Message::NotificationSettings),
        )
    });
    let rows = off.into_iter().chain([
        marked_setting_row(
            activity(Activity::Done),
            "A long command ends",
            Some("After 10 seconds or more."),
            switch(n.long_commands, set(|n, on| n.long_commands = on)),
        ),
        marked_setting_row(
            activity(Activity::Waiting),
            "A command is waiting for me",
            None,
            switch(n.waiting, set(|n, on| n.waiting = on)),
        ),
        marked_setting_row(
            activity(Activity::Rang),
            "A program rings the bell, or sends a notification",
            None,
            switch(n.bell, set(|n, on| n.bell = on)),
        ),
    ]);
    settings_group("Notify me when", rows)
}

fn general(settings: &Settings, permission: Option<Permission>) -> Element<'_, Message> {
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
            setting_row(
                "Shells report their commands",
                Some(
                    "Where each command starts and how it ends, for tab activity and AI. For new sessions; nothing is saved on the server.",
                ),
                switch(t.shell_reports, Message::ShellReports),
            ),
            setting_row(
                "Reconnect dropped connections by themselves",
                Some("Tries for 15 minutes, then stops. A host can say otherwise."),
                switch(t.reconnect, Message::Reconnect),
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

    column![sessions, notify_group(&settings.notify, permission), reset]
        .spacing(tokens::form::GROUP_GAP)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_systems_settings_are_offered_only_where_they_help() {
        let no = |why| Some(Availability::Unavailable(why));
        let mut set = AiSettings {
            provider: ProviderKind::OnDevice,
            ..AiSettings::default()
        };
        for why in [Unready::TurnedOff, Unready::Preparing, Unready::Unknown] {
            assert!(system_settings_help(&set, no(why)), "{why:?}");
        }
        assert!(!system_settings_help(&set, no(Unready::NotSupported)));
        assert!(!system_settings_help(&set, Some(Availability::Ready)));
        assert!(!system_settings_help(&set, None));
        set.provider = ProviderKind::LocalServer;
        assert!(!system_settings_help(&set, no(Unready::Unreachable)));
    }

    #[test]
    fn each_reason_has_its_own_words() {
        let set = AiSettings {
            provider: ProviderKind::OnDevice,
            ..AiSettings::default()
        };
        let all = [
            Unready::TurnedOff,
            Unready::Preparing,
            Unready::Unknown,
            Unready::NotSupported,
        ];
        let words: std::collections::HashSet<_> = all
            .into_iter()
            .map(|why| provider_note(&set, Some(Availability::Unavailable(why))))
            .collect();
        assert_eq!(words.len(), all.len());
    }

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
            ..State::default()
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

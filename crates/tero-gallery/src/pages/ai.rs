//! AI on mock data: the pieces in the terminal ([`super::ai_thread`]),
//! then what is around them: menus, switches
//! and Settings › AI. Nothing here talks to a model.
use super::{demo, dialog};
use crate::{Message, metrics};
use iced::widget::{column, container, row, space};
use iced::{Length, alignment};
use std::rc::Rc;
use tero_ui::components::{
    Button, ChromeBar, ChromeTab, Destination, MenuEntry, MenuItem, Risk, Size, Strip, StripView,
    TextField, chrome_icon, chrome_toggle, form_section, form_setting, menu, pane_frame, risk_line,
    select, setting_row, settings_group, status, switch, terminal_preview, typography,
};
use tero_ui::style::container::Class as Box_;
use tero_ui::style::text::Class as TextClass;
use tero_ui::{Element, Icon, OsMark, Theme, Tone, tokens};

/// What the preview shows in place of a secret (the masking's mark).
pub(super) const MARK: &str = "‹secret›";

/// The moment the still pictures show: the progress line mid-track, the
/// shimmer part way over "Thinking".
pub const STILL: f32 = tokens::ai::STILL;

// Terminal colours by ANSI index.
const G: Option<usize> = Some(2);
const B: Option<usize> = Some(4);
const M: Option<usize> = Some(8);
const R: Option<usize> = Some(1);
const Y: Option<usize> = Some(3);

pub(super) type Seg = (&'static str, Option<usize>, bool);

/// The shell's prompt, then `cmd`.
macro_rules! prompt {
    ($cmd:expr) => {
        [
            ("deploy@api-prod-01", G, true),
            (":", None, false),
            ("~/app", B, true),
            ("$ ", None, false),
            ($cmd, None, false),
        ]
    };
}

const STATUS: [Seg; 5] = prompt!("systemctl is-active api billing-svc");
const DEPLOY: [Seg; 5] = prompt!("git log --oneline -3");
const TAIL: [Seg; 5] = prompt!("tail -n 4 logs/api.log");
const IDLE: [Seg; 5] = prompt!("");

/// A session's terminal with some recent work in it.
fn work(theme: &Theme) -> Element<'static, Message> {
    terminal_preview(
        theme,
        &[
            &DEPLOY,
            &[
                ("a41c9e2 ", Y, false),
                ("Retry billing calls with backoff", None, false),
            ],
            &[
                ("7f02b18 ", Y, false),
                ("Cache sessions_by_user for 30 s", None, false),
            ],
            &[("c3d55e0 ", Y, false), ("Bump tokio to 1.44", None, false)],
            &STATUS,
            &[("active", G, false)],
            &[("inactive", R, false)],
            &TAIL,
            &[
                ("12:04:51 ", M, false),
                ("INFO ", B, true),
                (" GET /v1/hosts 200 4.1ms", None, false),
            ],
            &[
                ("12:04:52 ", M, false),
                ("WARN ", Y, true),
                (" slow query (212ms) on sessions_by_user", None, false),
            ],
            &[
                ("12:04:55 ", M, false),
                ("ERROR", R, true),
                (" upstream timed out: billing-svc", None, false),
            ],
            &[
                ("12:04:55 ", M, false),
                ("ERROR", R, true),
                (" retry 3/3 failed after 30000ms", None, false),
            ],
            &IDLE,
        ],
    )
}

/// The title bar of a window with one session in front, AI on: the
/// sparkle opens Ask and stays lit while an AI block is open.
pub(super) fn chrome(ai_open: bool) -> Element<'static, Message> {
    let safe = ChromeTab::new("Personal", Message::Noop)
        .icon(Icon::Safe)
        .menu(|_| Message::Noop, false)
        .view(None);
    let sftp = ChromeTab::new("SFTP", Message::Noop)
        .icon(Icon::Files)
        .view(None);
    ChromeBar {
        lead: space().width(tokens::layout::TRAFFIC_LIGHTS_WIDTH).into(),
        fixed: vec![safe, sftp],
        tabs: vec![
            ChromeTab::new("api-prod-01", Message::Noop)
                .icon(OsMark::Ubuntu)
                .session()
                .active(true)
                .on_close(Message::Noop),
        ],
        decorate: Box::new(|_, item| item),
        new_tab: Message::Noop,
        filler: Box::new(|free| free),
        trailing: Some(
            row![
                chrome_toggle(Icon::Sparkle, "Ask AI  ⌘I", ai_open, Message::Noop),
                chrome_toggle(Icon::SidePanel, "Side panel  ⌘.", false, Message::Noop),
                chrome_icon(Icon::Settings, "Settings  ⌘,", Message::Noop),
            ]
            .spacing(tokens::space::XS)
            .into(),
        ),
        on_drag: Message::Noop,
        on_zoom: Message::Noop,
        strip: Strip {
            id: "ai-demo".into(),
            view: StripView::default(),
            on_scroll: Rc::new(|_| Message::Noop),
        },
        on_list: Rc::new(|_| Message::Noop),
    }
    .into()
}

/// A whole window: the title bar, then the session's terminal.
fn window(terminal: Element<'static, Message>) -> Element<'static, Message> {
    container(column![
        container(chrome(false)).height(tokens::layout::CHROME_HEIGHT),
        container(pane_frame(terminal, true))
            .padding(tokens::space::MD)
            .width(Length::Fill)
            .height(Length::Fill)
    ])
    .width(Length::Fill)
    .height(Length::Fill)
    .class(Box_::App)
    .into()
}

/// Settings › AI, in the states it can be in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    Off,
    OnDevice,
    /// The on-device model isn't set up yet.
    Preparing,
    /// A server whose address is mistyped.
    LocalServer,
    /// A service whose key is still to be saved.
    CloudKey,
    /// A saved key the service refused.
    KeyRefused,
    Cloud,
}

const MODELS: [&str; 4] = [
    "On this Mac",
    "Local server",
    "Anthropic",
    "OpenAI-compatible",
];

fn settings_body(model: Model) -> Element<'static, Message> {
    let on = model != Model::Off;
    let main = settings_group(
        "Assistance",
        [setting_row(
            "AI assistance",
            Some(
                "Ask at the prompt, explain output and fix what fails. Nothing runs until you press Run.",
            ),
            switch(on, |_| Message::Noop),
        )],
    );
    if !on {
        return main;
    }
    let chosen = match model {
        Model::LocalServer => MODELS[1],
        Model::CloudKey | Model::KeyRefused | Model::Cloud => MODELS[2],
        _ => MODELS[0],
    };
    let picker = container(select(MODELS.to_vec(), Some(chosen), |_| Message::Noop))
        .width(tokens::field::MEDIUM);
    let (note, test, goes, goes_icon): (&str, Element<'static, Message>, &str, Icon) = match model {
        Model::Preparing => (
            "macOS hasn't finished setting up its model. It needs time to download, and Siri in the same language as this Mac.",
            row![
                status("Not ready yet", Tone::Warning),
                Button::secondary("Open System Settings")
                    .size(Size::Sm)
                    .on_press(Message::Noop),
            ]
            .spacing(tokens::space::SM)
            .align_y(alignment::Vertical::Center)
            .into(),
            "Stays on this Mac",
            Destination::ThisComputer.icon(),
        ),
        Model::LocalServer | Model::CloudKey => (
            if model == Model::CloudKey {
                "Sent over the internet to the provider you choose."
            } else {
                "A model server on this computer or your network."
            },
            row![
                status("Not set up yet", Tone::Neutral),
                Button::secondary("Test").size(Size::Sm),
            ]
            .spacing(tokens::space::SM)
            .align_y(alignment::Vertical::Center)
            .into(),
            "Goes to Anthropic",
            Destination::Cloud.icon(),
        ),
        Model::KeyRefused => (
            "Sent over the internet to the provider you choose.",
            row![
                typography::small("Key refused").class(TextClass::Tone(Tone::Danger)),
                Button::secondary("Test")
                    .size(Size::Sm)
                    .on_press(Message::Noop),
            ]
            .spacing(tokens::space::SM)
            .align_y(alignment::Vertical::Center)
            .into(),
            "Goes to Anthropic",
            Destination::Cloud.icon(),
        ),
        Model::Cloud => (
            "Sent over the internet to the provider you choose.",
            row![
                typography::small("Works · 0.8 s to first word"),
                Button::secondary("Test")
                    .size(Size::Sm)
                    .on_press(Message::Noop),
            ]
            .spacing(tokens::space::SM)
            .align_y(alignment::Vertical::Center)
            .into(),
            "Goes to Anthropic",
            Destination::Cloud.icon(),
        ),
        _ => (
            "Runs on this Mac. Nothing leaves it.",
            row![
                typography::small("Works · 0.4 s to first word"),
                Button::secondary("Test")
                    .size(Size::Sm)
                    .on_press(Message::Noop),
            ]
            .spacing(tokens::space::SM)
            .align_y(alignment::Vertical::Center)
            .into(),
            "Stays on this Mac",
            Destination::ThisComputer.icon(),
        ),
    };
    let mut rows = vec![setting_row("Provider", Some(note), picker)];
    let field = |f: TextField<'static, Message>| container(f).width(tokens::field::MEDIUM);
    if model == Model::LocalServer {
        rows.push(setting_row(
            "Server address",
            None,
            field(
                TextField::new("http://localhost:11434/v1", "localhost:11434/v1")
                    .on_input(|_| Message::Noop)
                    .error(Some("Start with http:// or https://")),
            ),
        ));
    }
    let name = match model {
        Model::LocalServer => Some(("llama3.2", "")),
        Model::CloudKey | Model::KeyRefused | Model::Cloud => {
            Some(("claude-opus-5-5", "claude-opus-5-5"))
        }
        Model::Off | Model::OnDevice | Model::Preparing => None,
    };
    if let Some((placeholder, value)) = name {
        rows.push(setting_row(
            "Model name",
            None,
            field(TextField::new(placeholder, value).on_input(|_| Message::Noop)),
        ));
    }
    if model == Model::CloudKey {
        rows.push(setting_row(
            "API key",
            Some("Kept in Keychain, never in a safe."),
            container(
                row![
                    TextField::new("Paste your key", "not a real key")
                        .reveal(false, |_| Message::Noop)
                        .on_input(|_| Message::Noop),
                    Button::secondary("Save").on_press(Message::Noop),
                ]
                .spacing(tokens::space::SM)
                .align_y(alignment::Vertical::Center),
            )
            .width(tokens::field::MEDIUM),
        ));
    }
    if matches!(model, Model::KeyRefused | Model::Cloud) {
        rows.push(setting_row(
            "API key",
            Some("Saved in Keychain"),
            Button::secondary("Remove")
                .size(Size::Sm)
                .on_press(Message::Noop),
        ));
    }
    rows.push(setting_row("Connection", None, test));
    // Not said while there is no address to name.
    if model != Model::LocalServer {
        rows.push(setting_row(
            "Where your text goes",
            None,
            row![
                goes_icon.view(tokens::icon::SM, TextClass::Secondary),
                typography::small(goes).class(TextClass::Primary),
            ]
            .spacing(tokens::space::INLINE)
            .align_y(alignment::Vertical::Center),
        ));
    }
    let model_group = settings_group("Model", rows);

    let mut privacy = vec![];
    if matches!(model, Model::CloudKey | Model::KeyRefused | Model::Cloud) {
        privacy.push(setting_row(
            "Show what's sent to cloud models",
            Some("Once per session, and when something new goes with a question."),
            switch(true, |_| Message::Noop),
        ));
    }
    privacy.push(setting_row(
        "Sent so far",
        Some("14 requests from this safe. Only the size and time are kept, never the text."),
        Button::secondary("Clear record")
            .size(Size::Sm)
            .on_press(Message::Noop),
    ));
    let shell = settings_group(
        "Shell",
        [setting_row(
            "Shells report their commands",
            Some(
                "How each command ended and its folder, for new sessions. Nothing is saved on the server.",
            ),
            switch(true, |_| Message::Noop),
        )],
    );
    column![main, model_group, shell, settings_group("Privacy", privacy)]
        .spacing(tokens::form::GROUP_GAP)
        .into()
}

const SETTINGS_LINE: &str = "Explain, fix and ask, with the model you choose";

/// Settings › AI over a session window.
fn settings_window(theme: &Theme, model: Model) -> Element<'static, Message> {
    dialog::over(window(work(theme)), 2, SETTINGS_LINE, settings_body(model))
}

/// Settings › AI while macOS has not set its model up, for the AI sheet.
pub fn not_set_up(theme: &Theme) -> Element<'static, Message> {
    settings_window(theme, Model::Preparing)
}

/// A dialog demo at the dialog page's window size.
fn sized(e: Element<'static, Message>) -> Element<'static, Message> {
    container(e)
        .width(metrics::DIALOG_DEMO.width)
        .height(metrics::DIALOG_DEMO.height)
        .clip(true)
        .into()
}

/// The parts, state by state.
pub fn page(theme: &Theme) -> Element<'static, Message> {
    let menus = row![
        menu(vec![
            MenuEntry::from(
                MenuItem::new(Icon::Copy, "Copy")
                    .shortcut(&["⌘", "C"])
                    .on_press(Message::Noop)
            ),
            MenuItem::new(Icon::Paste, "Paste")
                .shortcut(&["⌘", "V"])
                .on_press(Message::Noop)
                .into(),
            MenuItem::new(Icon::Search, "Find")
                .shortcut(&["⌘", "F"])
                .on_press(Message::Noop)
                .into(),
            MenuEntry::Separator,
            MenuItem::new(Icon::Sparkle, "Explain")
                .on_press(Message::Noop)
                .into(),
            MenuItem::new(Icon::Sparkle, "Suggest a fix")
                .on_press(Message::Noop)
                .into(),
        ]),
        column![
            menu(vec![
                MenuEntry::from(
                    MenuItem::new(Icon::Copy, "Copy")
                        .shortcut(&["⌘", "C"])
                        .on_press(Message::Noop)
                ),
                MenuItem::new(Icon::Paste, "Paste")
                    .shortcut(&["⌘", "V"])
                    .on_press(Message::Noop)
                    .into(),
                MenuItem::new(Icon::Search, "Find")
                    .shortcut(&["⌘", "F"])
                    .on_press(Message::Noop)
                    .into(),
                MenuEntry::Separator,
                MenuItem::new(Icon::Sparkle, "Explain").into(),
                MenuItem::new(Icon::Sparkle, "Suggest a fix").into(),
            ]),
            typography::small("A host set to never send: shown, never pressable."),
        ]
        .spacing(tokens::space::SM),
        container(form_section(
            Some("AI"),
            column![
                form_setting(
                    "Never send to AI",
                    Some("Nothing from this host reaches a model."),
                    switch(false, |_| Message::Noop),
                ),
                form_setting(
                    "Ask before every run",
                    Some("On by itself for the Production group."),
                    switch(true, |_| Message::Noop),
                ),
                form_setting(
                    "Shell reports its commands",
                    Some("Turn off if this host's shell doesn't start properly."),
                    switch(true, |_| Message::Noop),
                ),
            ]
            .spacing(tokens::form::FIELD_GAP),
        ))
        .width(tokens::layout::SIDE_PANEL_WIDTH),
    ]
    .spacing(tokens::space::XL);

    let badges = column![
        risk_line::<Message>(Risk::Changes, Some("Starts, stops or changes a service"))
            .unwrap_or_else(|| space().into()),
        risk_line::<Message>(
            Risk::Danger,
            Some("Deletes files and folders without asking")
        )
        .unwrap_or_else(|| space().into()),
    ]
    .spacing(tokens::space::MD);

    column![
        super::ai_thread::demos(theme),
        demo("RISK", badges),
        demo("THE TERMINAL'S MENU AND THE HOST'S SWITCHES", menus),
        demo(
            "SETTINGS › AI: OFF",
            sized(settings_window(theme, Model::Off))
        ),
        demo(
            "SETTINGS › AI: ON THIS MAC, NOT SET UP YET",
            sized(settings_window(theme, Model::Preparing))
        ),
        demo(
            "SETTINGS › AI: ON THIS MAC",
            sized(settings_window(theme, Model::OnDevice))
        ),
        demo(
            "SETTINGS › AI: A LOCAL SERVER, MISTYPED",
            sized(settings_window(theme, Model::LocalServer))
        ),
        demo(
            "SETTINGS › AI: A CLOUD MODEL, ITS KEY TO SAVE",
            sized(settings_window(theme, Model::CloudKey))
        ),
        demo(
            "SETTINGS › AI: A CLOUD MODEL, ITS KEY REFUSED",
            sized(settings_window(theme, Model::KeyRefused))
        ),
        demo(
            "SETTINGS › AI: A CLOUD MODEL",
            sized(settings_window(theme, Model::Cloud))
        ),
    ]
    .spacing(tokens::space::XL)
    .into()
}

//! AI v0.2 on mock data: the AI blocks in each of their states, motion
//! as frames, and whole windows. Nothing here talks to a model.
use super::{demo, dialog};
use crate::{Message, metrics};
use iced::widget::{column, container, row, space};
use iced::{Length, alignment};
use std::rc::Rc;
use tero_ui::components::{
    AskBar, AskState, Button, CardAbout, CardBody, CardKind, ChromeBar, ChromeTab, CommandAnswer,
    Destination, Exchange, MenuEntry, MenuItem, Risk, Size, Strip, StripView, TextField, ai_block,
    ai_progress, attached, chrome_icon, chrome_toggle, failed_line, form_section, form_setting,
    menu, pane_frame, risk_line, select, setting_row, settings_group, status, switch,
    terminal_preview, thinking, typography,
};
use tero_ui::style::container::Class as Box_;
use tero_ui::style::text::Class as TextClass;
use tero_ui::{Element, Icon, OsMark, Theme, Tone, tokens};

/// What the preview shows in place of a secret (the masking's mark).
const MARK: &str = "‹secret›";

/// The moment the still pictures show: the progress line mid-track, the
/// shimmer part way over "Thinking".
pub const STILL: f32 = tokens::ai::STILL;

// Terminal colours by ANSI index.
const G: Option<usize> = Some(2);
const B: Option<usize> = Some(4);
const M: Option<usize> = Some(8);
const R: Option<usize> = Some(1);
const Y: Option<usize> = Some(3);

type Seg = (&'static str, Option<usize>, bool);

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
const RESTART: [Seg; 5] = prompt!("sudo systemctl restart ngnix");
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

/// A terminal whose last command failed.
fn failed(theme: &Theme) -> Element<'static, Message> {
    terminal_preview(
        theme,
        &[
            &prompt!("sudo nginx -t"),
            &[(
                "nginx: the configuration file /etc/nginx/nginx.conf syntax is ok",
                None,
                false,
            )],
            &[(
                "nginx: configuration file /etc/nginx/nginx.conf test is successful",
                None,
                false,
            )],
            &RESTART,
            &[(
                "Failed to restart ngnix.service: Unit ngnix.service not found.",
                None,
                false,
            )],
            &IDLE,
        ],
    )
}

/// The title bar of a window with one session in front, AI on: the
/// sparkle opens Ask and stays lit while an AI block is open.
fn chrome(ai_open: bool) -> Element<'static, Message> {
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

/// A whole window: the title bar, then the session: its terminal and,
/// docked under it, what sits there (an AI block, the failed line).
fn window(
    terminal: Element<'static, Message>,
    under: Option<Element<'static, Message>>,
    ai_open: bool,
) -> Element<'static, Message> {
    let mut pane = column![pane_frame(terminal, true)].spacing(tokens::space::SM);
    if let Some(u) = under {
        pane = pane.push(u);
    }
    container(column![
        container(chrome(ai_open)).height(tokens::layout::CHROME_HEIGHT),
        container(pane)
            .padding(tokens::space::MD)
            .width(Length::Fill)
            .height(Length::Fill)
    ])
    .width(Length::Fill)
    .height(Length::Fill)
    .class(Box_::App)
    .into()
}

fn restart_nginx() -> CommandAnswer<'static, Message> {
    CommandAnswer {
        line: "sudo systemctl restart nginx && systemctl status nginx --no-pager",
        note: "Restarts nginx, then shows whether it is running again.",
        risk: Risk::Changes,
        reason: Some("Starts, stops or changes a service"),
        on_put: Ok(Message::Noop),
        on_copy: Message::Noop,
        on_edit: Some(Message::Noop),
    }
}

fn prune() -> CommandAnswer<'static, Message> {
    CommandAnswer {
        line: "docker system prune -a --volumes -f",
        note: "Removes stopped containers, unused images, networks and volumes.",
        risk: Risk::Danger,
        reason: Some("Removes containers or their data for good"),
        on_put: Ok(Message::Noop),
        on_copy: Message::Noop,
        on_edit: Some(Message::Noop),
    }
}

fn listening() -> CommandAnswer<'static, Message> {
    CommandAnswer {
        line: "sudo lsof -iTCP:8080 -sTCP:LISTEN -n -P",
        note: "Lists the program listening on port 8080, with its process id.",
        risk: Risk::Safe,
        reason: None,
        on_put: Ok(Message::Noop),
        on_copy: Message::Noop,
        on_edit: Some(Message::Noop),
    }
}

fn picks() -> Vec<(&'static str, Message)> {
    vec![
        ("What's using port 8080?", Message::Noop),
        ("Free up disk space", Message::Noop),
        ("Show failed services", Message::Noop),
    ]
}

fn ask(
    theme: &Theme,
    t: f32,
    query: &'static str,
    state: AskState<'static, Message>,
) -> Element<'static, Message> {
    AskBar {
        id: "ai-ask",
        t,
        focused: true,
        query,
        state,
        on_input: Box::new(|_| Message::Noop),
        on_submit: Message::Noop,
        on_close: Message::Noop,
        on_focus: Message::Noop,
    }
    .view(theme)
}

const EXPLAINED: &str = "The API gave up waiting for `billing-svc`: three tries, each cut off after 30 seconds. `systemctl` above shows why: `billing-svc` is inactive.\n\nStart it with `sudo systemctl start billing-svc`, then watch this log for a `200` on the next charge. The slow query warning just before is unrelated.";

const STREAMED: &str = "The API gave up waiting for `billing-svc`: three tries, each cut off after 30 seconds. `systemctl` above shows why: `billing-svc` is ina";

const SENT: &str = "12:04:55 ERROR upstream timed out: billing-svc\n12:04:55 ERROR POST https://billing.internal/v1/charge\n  Authorization: Bearer ‹secret›\n  X-Request-Id: 7f3a9c1e-55d0-4c2b-9e61-0b8d2f4a7c19\n12:04:55 ERROR retry 3/3 failed after 30000ms";

const SELECTED: &str = "4 lines of output";
const FAILED_CMD: &str = "sudo systemctl restart ngnix";

fn exchange(
    theme: &Theme,
    t: f32,
    kind: CardKind,
    source: &'static str,
    body: CardBody<'static, Message>,
) -> Element<'static, Message> {
    Exchange {
        kind,
        t,
        about: match kind {
            CardKind::Explain => CardAbout::Output(SELECTED),
            CardKind::Fix => CardAbout::Command(FAILED_CMD),
        },
        source,
        cut: None,
        body,
        on_close: Message::Noop,
    }
    .view(theme)
}

fn fixed(theme: &Theme) -> Element<'static, Message> {
    exchange(
        theme,
        STILL,
        CardKind::Fix,
        "On this Mac",
        CardBody::Fixed {
            text: "There is no unit called `ngnix`: the name is misspelled. The service is `nginx`, and its configuration test above passed.",
            command: CommandAnswer {
                line: "sudo systemctl restart nginx",
                note: "Restarts the nginx service.",
                risk: Risk::Changes,
                reason: Some("Starts, stops or changes a service"),
                on_put: Ok(Message::Noop),
                on_copy: Message::Noop,
                on_edit: None,
            },
        },
    )
}

fn streaming_now(theme: &Theme, t: f32) -> Element<'static, Message> {
    exchange(
        theme,
        t,
        CardKind::Explain,
        "On this Mac",
        CardBody::Streaming {
            text: STREAMED,
            since: 0.06,
            on_stop: Message::Noop,
        },
    )
}

fn waiting(theme: &Theme, t: f32, kind: CardKind) -> Element<'static, Message> {
    exchange(
        theme,
        t,
        kind,
        "On this Mac",
        CardBody::Streaming {
            text: "",
            since: 0.0,
            on_stop: Message::Noop,
        },
    )
}

fn explained(theme: &Theme) -> Element<'static, Message> {
    exchange(
        theme,
        STILL,
        CardKind::Explain,
        "On this Mac",
        CardBody::Explained {
            text: EXPLAINED,
            on_copy: Message::Noop,
        },
    )
}

fn preview(theme: &Theme) -> Element<'static, Message> {
    exchange(
        theme,
        STILL,
        CardKind::Explain,
        "Anthropic",
        CardBody::Preview {
            text: SENT,
            mark: MARK,
            counts: "5 lines · 1 secret masked",
            to: "Sends this and the host's name, OS and shell to Anthropic",
            on_send: Message::Noop,
            on_cancel: Message::Noop,
        },
    )
}

/// The windows the review sheet shows, by file name.
pub fn windows(theme: &Theme) -> Vec<(&'static str, Element<'static, Message>)> {
    let t = STILL;
    let w = |under: Element<'static, Message>| window(work(theme), Some(under), true);
    let f = |under: Element<'static, Message>| window(failed(theme), Some(under), true);
    vec![
        (
            "ask-typing",
            w(ask(theme, t, "", AskState::Typing { picks: picks() })),
        ),
        (
            "ask-thinking",
            w(ask(
                theme,
                t,
                "what's using port 8080",
                AskState::Thinking {
                    on_stop: Message::Noop,
                },
            )),
        ),
        (
            "ask-answer",
            w(ask(
                theme,
                t,
                "restart nginx and show if it came back",
                AskState::Answer(restart_nginx()),
            )),
        ),
        (
            "ask-danger",
            w(ask(
                theme,
                t,
                "free up disk space from docker",
                AskState::Answer(prune()),
            )),
        ),
        (
            "fix-offer",
            window(
                failed(theme),
                Some(failed_line(5, Some(Message::Noop), Message::Noop)),
                false,
            ),
        ),
        ("fix-thinking", f(waiting(theme, t, CardKind::Fix))),
        ("fix", f(fixed(theme))),
        ("explain-streaming", w(streaming_now(theme, t))),
        ("explain", w(explained(theme))),
        ("preview", w(preview(theme))),
        ("settings", settings_window(theme, Model::OnDevice)),
        ("settings-cloud", settings_window(theme, Model::Cloud)),
    ]
}

/// Settings › AI, in the states it can be in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    Off,
    OnDevice,
    /// The on-device model is still downloading.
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
                "Explain output, fix failed commands and ask for commands. Nothing runs without you.",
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
            "macOS is still downloading the model. It is ready when that finishes.",
            Button::secondary("Test").size(Size::Sm).into(),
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
            Some("See the exact text, with secrets masked, before it goes."),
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
    column![main, model_group, settings_group("Privacy", privacy)]
        .spacing(tokens::form::GROUP_GAP)
        .into()
}

const SETTINGS_LINE: &str = "Explain, fix and ask, with the model you choose";

/// Settings › AI over a session window.
fn settings_window(theme: &Theme, model: Model) -> Element<'static, Message> {
    dialog::over(
        window(work(theme), None, false),
        2,
        SETTINGS_LINE,
        settings_body(model),
    )
}

/// A demo on the surface it sits on in the app.
fn on(surface: Box_, e: Element<'static, Message>) -> Element<'static, Message> {
    container(e)
        .padding(tokens::space::XL)
        .width(Length::Fill)
        .class(surface)
        .into()
}

/// A dialog demo at the dialog page's window size.
fn sized(e: Element<'static, Message>) -> Element<'static, Message> {
    container(e)
        .width(metrics::DIALOG_DEMO.width)
        .height(metrics::DIALOG_DEMO.height)
        .clip(true)
        .into()
}

/// Motion as frames: a working block every 0.2 s over one pass of the
/// progress line.
fn frames(theme: &Theme) -> Element<'static, Message> {
    column((0..7).map(|k| {
        let t = k as f32 * 0.2;
        row![
            container(typography::small(format!("{t:.1} s"))).width(tokens::field::INLINE),
            ai_block(
                t,
                false,
                true,
                row![
                    typography::label("Why did this fail?").class(TextClass::Primary),
                    attached(FAILED_CMD, true),
                    space::horizontal(),
                    thinking(theme, t, "Thinking"),
                ]
                .spacing(tokens::space::SM)
                .align_y(alignment::Vertical::Center),
                None,
            ),
        ]
        .spacing(tokens::space::MD)
        .align_y(alignment::Vertical::Center)
        .into()
    }))
    .spacing(tokens::space::MD)
    .into()
}

/// The parts, state by state.
pub fn page(theme: &Theme) -> Element<'static, Message> {
    let t = STILL;
    let asks = column![
        ask(theme, t, "", AskState::Typing { picks: picks() }),
        ask(
            theme,
            t,
            "what's using port 8080",
            AskState::Typing { picks: picks() }
        ),
        ask(
            theme,
            t,
            "what's using port 8080",
            AskState::Thinking {
                on_stop: Message::Noop
            }
        ),
        ask(
            theme,
            t,
            "what's using port 8080",
            AskState::Answer(listening())
        ),
        ask(
            theme,
            t,
            "free up disk space from docker",
            AskState::Answer(prune())
        ),
        ask(
            theme,
            t,
            "what's using port 8080",
            AskState::Failed {
                message: "The model didn't return a command. Try rewording.".into(),
                on_retry: Message::Noop
            }
        ),
        ask(
            theme,
            t,
            "what's using port 8080",
            AskState::Preview {
                sends: "Sends your words and the host's OS and shell to Anthropic",
                on_send: Message::Noop,
                on_cancel: Message::Noop
            }
        ),
    ]
    .spacing(tokens::space::LG);

    let exchanges = column![
        waiting(theme, t, CardKind::Explain),
        streaming_now(theme, t),
        explained(theme),
        fixed(theme),
        preview(theme),
        exchange(
            theme,
            t,
            CardKind::Explain,
            "Local server",
            CardBody::Failed {
                message: "Can't reach the model. Check the connection or the server address."
                    .into(),
                on_retry: Message::Noop
            }
        ),
        Exchange {
            kind: CardKind::Fix,
            t,
            about: CardAbout::Command(FAILED_CMD),
            source: "On this Mac",
            cut: Some("Only the last 120 lines were sent."),
            body: CardBody::Closed,
            on_close: Message::Noop,
        }
        .view(theme),
    ]
    .spacing(tokens::space::LG);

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
            form_setting(
                "Never send to AI",
                Some("This host's output stays out of Explain, Suggest a fix and Ask."),
                switch(true, |_| Message::Noop),
            ),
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
        failed_line(127, Some(Message::Noop), Message::Noop),
        failed_line(1, None, Message::Noop),
        ai_progress::<Message>(t, true),
    ]
    .spacing(tokens::space::MD);

    column![
        demo("ASK: EMPTY WITH SUGGESTIONS, TYPED, THINKING, SAFE, CAN'T BE UNDONE, FAILED, CLOUD PREVIEW", on(Box_::App, asks.into())),
        demo("EXPLAIN AND FIX: THINKING, STREAMING, EXPLAINED, FIXED, CLOUD PREVIEW, FAILED, CLOSED", on(Box_::App, exchanges.into())),
        demo("MOTION: A WORKING BLOCK EVERY 0.2 S", on(Box_::App, frames(theme))),
        demo("RISK, A FAILED COMMAND, THE PROGRESS LINE", badges),
        demo("THE TERMINAL'S MENU AND THE HOST'S SWITCH", menus),
        demo("SETTINGS › AI: OFF", sized(settings_window(theme, Model::Off))),
        demo("SETTINGS › AI: ON THIS MAC, STILL DOWNLOADING", sized(settings_window(theme, Model::Preparing))),
        demo("SETTINGS › AI: A LOCAL SERVER, MISTYPED", sized(settings_window(theme, Model::LocalServer))),
        demo("SETTINGS › AI: A CLOUD MODEL, ITS KEY TO SAVE", sized(settings_window(theme, Model::CloudKey))),
        demo("SETTINGS › AI: A CLOUD MODEL, ITS KEY REFUSED", sized(settings_window(theme, Model::KeyRefused))),
        demo("SETTINGS › AI: A CLOUD MODEL", sized(settings_window(theme, Model::Cloud))),
    ]
    .spacing(tokens::space::XL)
    .into()
}

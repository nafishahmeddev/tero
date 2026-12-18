//! AI v0.2 on mock data: the AI layer's parts in each of their states,
//! motion as frames, and whole windows in both directions under review
//! (Aurora and Halo). Nothing here talks to a model.
use super::{demo, dialog};
use crate::{Message, metrics};
use iced::widget::{column, container, row, rule, space};
use iced::{Length, alignment};
use std::rc::Rc;
use tero_ui::components::{
    AskBar, AskState, Button, CardBody, CardKind, ChromeBar, ChromeTab, CommandAnswer, Destination,
    Exchange, MenuEntry, MenuItem, PanelTab, Risk, Size, Strip, StripView, assistant_mark,
    chrome_icon, chrome_toggle, compact_setting_row, failed_line, form_section, menu, pane_frame,
    panel_section, risk_line, select, setting_row, settings_group, side_panel, starters, switch,
    terminal_preview, thinking, typography,
};
use tero_ui::style::container::Class as Box_;
use tero_ui::style::text::Class as TextClass;
use tero_ui::theme::ai::AiLook;
use tero_ui::{Element, Icon, OsMark, Theme, tokens};

/// What the preview shows in place of a secret (the masking's mark).
const MARK: &str = "‹secret›";

/// The moment the still pictures show: the glow near its peak, the
/// shimmer part way over "Thinking".
pub const STILL: f32 = 1.1;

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

const TAIL: [Seg; 5] = prompt!("tail -n 4 logs/api.log");
const RESTART: [Seg; 5] = prompt!("sudo systemctl restart ngnix");
const IDLE: [Seg; 5] = prompt!("");

/// A session's terminal with some recent work in it.
fn work(theme: &Theme) -> Element<'static, Message> {
    terminal_preview(
        theme,
        &[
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

/// A setting row led by a mark.
fn setting_row_lead(
    lead: Element<'static, Message>,
    title: &'static str,
    description: Option<&'static str>,
    control: impl Into<Element<'static, Message>>,
) -> Element<'static, Message> {
    row![
        lead,
        container(setting_row(title, description, control)).width(Length::Fill)
    ]
    .spacing(tokens::space::MD)
    .align_y(alignment::Vertical::Center)
    .into()
}

/// The title bar of a window with one session in front, AI on: the
/// sparkle opens the Answers page and stays lit while it is open.
fn chrome(side_open: bool) -> Element<'static, Message> {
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
                chrome_toggle(
                    Icon::Sparkle,
                    "AI · On this Mac  ⌘I",
                    side_open,
                    Message::Noop
                ),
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

/// The panel's pages, with Answers added.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Host,
    Snippets,
    Theme,
    Answers,
}

const SIDE_TABS: &[PanelTab<'static, Side>] = &[
    PanelTab {
        value: Side::Answers,
        icon: Icon::Sparkle,
        label: "AI",
    },
    PanelTab {
        value: Side::Host,
        icon: Icon::Info,
        label: "Host",
    },
    PanelTab {
        value: Side::Snippets,
        icon: Icon::Snippet,
        label: "Snippets",
    },
    PanelTab {
        value: Side::Theme,
        icon: Icon::Palette,
        label: "Theme",
    },
];

fn answers_page(items: Vec<Element<'static, Message>>) -> Element<'static, Message> {
    side_panel(
        SIDE_TABS,
        Side::Answers,
        |_| Message::Noop,
        panel_section("AI", None, column(items).spacing(tokens::space::LG)),
    )
}

/// A whole window: the title bar, the session (its terminal and what
/// sits under it), and the Answers page when given.
fn window(
    side: Option<Element<'static, Message>>,
    terminal: Element<'static, Message>,
    under: Option<Element<'static, Message>>,
) -> Element<'static, Message> {
    let side_open = side.is_some();
    let mut pane = column![pane_frame(terminal, true)].spacing(tokens::space::MD);
    if let Some(u) = under {
        pane = pane.push(u);
    }
    let mut body = row![
        container(pane)
            .padding(tokens::space::MD)
            .width(Length::Fill)
            .height(Length::Fill)
    ];
    if let Some(s) = side {
        body = body.push(
            container(s)
                .padding(tokens::inset::SIDE_PANEL)
                .height(Length::Fill),
        );
    }
    container(column![
        container(chrome(side_open)).height(tokens::layout::CHROME_HEIGHT),
        body.height(Length::Fill)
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
        on_put: Message::Noop,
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
        on_put: Message::Noop,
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
        on_put: Message::Noop,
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
    look: AiLook,
    t: f32,
    query: &'static str,
    state: AskState<'static, Message>,
) -> Element<'static, Message> {
    AskBar {
        id: "ai-ask",
        look,
        t,
        query,
        state,
        on_input: Box::new(|_| Message::Noop),
        on_submit: Message::Noop,
        on_close: Message::Noop,
        on_focus: Message::Noop,
    }
    .view(theme)
}

const EXPLAINED: &str = "The API gave up waiting for `billing-svc`: three tries, each cut off after 30 seconds.\n\nThe slow query warning just before is separate. Check whether `billing-svc` is running and reachable from this host, for example with `curl -sS billing-svc/health`.";

const STREAMED: &str = "The API gave up waiting for `billing-svc`: three tries, each cut off after 30 seconds. The slow query warning";

const SENT: &str = "12:04:55 ERROR upstream timed out: billing-svc\n12:04:55 ERROR POST https://billing.internal/v1/charge\n  Authorization: Bearer ‹secret›\n  X-Request-Id: 7f3a9c1e-55d0-4c2b-9e61-0b8d2f4a7c19\n12:04:55 ERROR retry 3/3 failed after 30000ms";

const SELECTION: &str =
    "12:04:55 ERROR upstream timed out: billing-svc\n12:04:55 ERROR retry 3/3 failed after 30000ms";

const FAILED_CMD: &str = "$ sudo systemctl restart ngnix\nUnit ngnix.service not found.";

fn exchange(
    theme: &Theme,
    look: AiLook,
    kind: CardKind,
    source: &'static str,
    body: CardBody<'static, Message>,
) -> Element<'static, Message> {
    Exchange {
        kind,
        look,
        t: STILL,
        about: match kind {
            CardKind::Explain => SELECTION,
            CardKind::Fix => FAILED_CMD,
        },
        source,
        cut: None,
        body,
    }
    .view(theme)
}

fn fixed(theme: &Theme, look: AiLook) -> Element<'static, Message> {
    exchange(
        theme,
        look,
        CardKind::Fix,
        "On this Mac",
        CardBody::Fixed {
            text: "There is no unit called `ngnix`: the name is misspelled. The service is `nginx`.",
            command: CommandAnswer {
                line: "sudo systemctl restart nginx",
                note: "Restarts the nginx service.",
                risk: Risk::Changes,
                reason: Some("Starts, stops or changes a service"),
                on_put: Message::Noop,
                on_copy: Message::Noop,
                on_edit: None,
            },
        },
    )
}

fn streaming_now(theme: &Theme, look: AiLook) -> Element<'static, Message> {
    exchange(
        theme,
        look,
        CardKind::Explain,
        "On this Mac",
        CardBody::Streaming {
            text: STREAMED,
            since: 0.06,
            on_stop: Message::Noop,
        },
    )
}

fn preview(theme: &Theme, look: AiLook) -> Element<'static, Message> {
    exchange(
        theme,
        look,
        CardKind::Explain,
        "Anthropic",
        CardBody::Preview {
            text: SENT,
            mark: MARK,
            counts: "5 lines · 1 secret masked",
            to: "Sends to Anthropic",
            on_send: Message::Noop,
            on_cancel: Message::Noop,
        },
    )
}

fn empty(look: AiLook) -> Element<'static, Message> {
    starters(
        look,
        "Ask about this session",
        "Select output and choose Explain, or ask for a command with ⌘I. Answers stay on this Mac.",
        picks(),
    )
}

/// The windows the review sheet shows, by file name, in `look`.
pub fn windows(theme: &Theme, look: AiLook) -> Vec<(&'static str, Element<'static, Message>)> {
    let t = STILL;
    vec![
        (
            "ask-typing",
            window(
                None,
                work(theme),
                Some(ask(theme, look, t, "", AskState::Typing { picks: picks() })),
            ),
        ),
        (
            "ask-thinking",
            window(
                None,
                work(theme),
                Some(ask(
                    theme,
                    look,
                    t,
                    "what's using port 8080",
                    AskState::Thinking {
                        on_stop: Message::Noop,
                    },
                )),
            ),
        ),
        (
            "ask-answer",
            window(
                None,
                work(theme),
                Some(ask(
                    theme,
                    look,
                    t,
                    "restart nginx and show if it came back",
                    AskState::Answer(restart_nginx()),
                )),
            ),
        ),
        (
            "ask-danger",
            window(
                None,
                work(theme),
                Some(ask(
                    theme,
                    look,
                    t,
                    "free up disk space from docker",
                    AskState::Answer(prune()),
                )),
            ),
        ),
        (
            "fix",
            window(
                Some(answers_page(vec![fixed(theme, look)])),
                failed(theme),
                Some(failed_line(5, Some(Message::Noop), Message::Noop)),
            ),
        ),
        (
            "explain",
            window(
                Some(answers_page(vec![streaming_now(theme, look)])),
                work(theme),
                None,
            ),
        ),
        (
            "preview",
            window(
                Some(answers_page(vec![preview(theme, look)])),
                work(theme),
                None,
            ),
        ),
        (
            "empty",
            window(Some(answers_page(vec![empty(look)])), work(theme), None),
        ),
        ("settings", settings_window(theme, look, Model::OnDevice)),
        ("settings-cloud", settings_window(theme, look, Model::Cloud)),
    ]
}

/// Settings › AI, in the states it can be in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    Off,
    OnDevice,
    /// The on-device model is still downloading.
    Preparing,
    Cloud,
}

const MODELS: [&str; 4] = [
    "On this Mac",
    "Local server",
    "Anthropic",
    "OpenAI-compatible",
];

fn settings_body(look: AiLook, model: Model) -> Element<'static, Message> {
    let on = model != Model::Off;
    let main = settings_group(
        "Assistance",
        [setting_row_lead(
            assistant_mark(look, tokens::ai::MARK, 0.0, false),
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
        Model::Cloud => MODELS[2],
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
    if model == Model::Cloud {
        rows.push(setting_row(
            "API key",
            Some("Saved in Keychain"),
            Button::secondary("Remove")
                .size(Size::Sm)
                .on_press(Message::Noop),
        ));
    }
    rows.push(setting_row("Connection", None, test));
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
    let model_group = settings_group("Model", rows);

    let mut privacy = vec![];
    if model == Model::Cloud {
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
fn settings_window(theme: &Theme, look: AiLook, model: Model) -> Element<'static, Message> {
    dialog::over(
        window(None, work(theme), None),
        2,
        SETTINGS_LINE,
        settings_body(look, model),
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

/// Motion as frames: the thinking bar every 0.3 s over one breath.
fn frames(theme: &Theme, look: AiLook) -> Element<'static, Message> {
    column((0..6).map(|k| {
        let t = k as f32 * 0.3;
        row![
            container(typography::small(format!("{t:.1} s"))).width(tokens::field::INLINE),
            ask(
                theme,
                look,
                t,
                "what's using port 8080",
                AskState::Thinking {
                    on_stop: Message::Noop,
                },
            ),
        ]
        .spacing(tokens::space::MD)
        .align_y(alignment::Vertical::Center)
        .into()
    }))
    .spacing(tokens::space::XL)
    .into()
}

/// The parts, state by state, in `look`.
pub fn parts(theme: &Theme, look: AiLook) -> Element<'static, Message> {
    let t = STILL;
    let narrow = |e: Element<'static, Message>| -> Element<'static, Message> {
        container(e)
            .width(tokens::layout::SIDE_PANEL_WIDTH - 2.0 * tokens::space::LG)
            .into()
    };
    let asks = column![
        ask(theme, look, t, "", AskState::Typing { picks: picks() }),
        ask(
            theme,
            look,
            t,
            "what's using port 8080",
            AskState::Thinking {
                on_stop: Message::Noop
            }
        ),
        ask(
            theme,
            look,
            t,
            "what's using port 8080",
            AskState::Answer(listening())
        ),
        ask(
            theme,
            look,
            t,
            "free up disk space from docker",
            AskState::Answer(prune())
        ),
        ask(
            theme,
            look,
            t,
            "what's using port 8080",
            AskState::Failed {
                message: "The model didn't return a command. Try rewording.",
                on_retry: Message::Noop
            }
        ),
        ask(
            theme,
            look,
            t,
            "what's using port 8080",
            AskState::Preview {
                sends: "Sends: your words, the host's OS and shell · to Anthropic",
                on_send: Message::Noop,
                on_cancel: Message::Noop
            }
        ),
    ]
    .spacing(tokens::space::XL);

    let thread = row![
        narrow(
            column![
                exchange(
                    theme,
                    look,
                    CardKind::Explain,
                    "On this Mac",
                    CardBody::Streaming {
                        text: "",
                        since: 0.0,
                        on_stop: Message::Noop
                    }
                ),
                streaming_now(theme, look),
                exchange(
                    theme,
                    look,
                    CardKind::Explain,
                    "On this Mac",
                    CardBody::Explained {
                        text: EXPLAINED,
                        on_copy: Message::Noop
                    }
                ),
            ]
            .spacing(tokens::space::LG)
            .into()
        ),
        narrow(
            column![
                fixed(theme, look),
                exchange(
                    theme,
                    look,
                    CardKind::Explain,
                    "Local server",
                    CardBody::Failed {
                        message: "Can't reach the model. Check the connection or the server address.",
                        on_retry: Message::Noop
                    }
                ),
                Exchange {
                    kind: CardKind::Fix,
                    look,
                    t,
                    about: FAILED_CMD,
                    source: "On this Mac",
                    cut: Some("only the last 120 lines were sent"),
                    body: CardBody::Closed,
                }
                .view(theme),
            ]
            .spacing(tokens::space::LG)
            .into()
        ),
        narrow(
            column![preview(theme, look), empty(look)]
                .spacing(tokens::space::XL)
                .into()
        ),
    ]
    .spacing(tokens::space::XL);

    let marks = row![
        assistant_mark(look, tokens::ai::MARK, t, false),
        assistant_mark(look, tokens::ai::MARK, t, true),
        assistant_mark(look, tokens::ai::MARK_LARGE, t, false),
        thinking(theme, t, "Thinking"),
    ]
    .spacing(tokens::space::XL)
    .align_y(alignment::Vertical::Center);

    let menus = row![
        menu(vec![
            MenuEntry::from(
                MenuItem::new(Icon::Copy, "Copy")
                    .shortcut(&["⌘", "C"])
                    .on_press(Message::Noop)
            ),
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
        narrow(form_section(
            Some("AI"),
            compact_setting_row(
                "Never send to AI",
                Some("This host's output stays out of Explain, Suggest a fix and Ask."),
                switch(true, |_| Message::Noop),
            ),
        )),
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
    ]
    .spacing(tokens::space::MD);

    column![
        demo(
            "THE MARK, LIT WHILE WORKING, LARGE, AND THINKING",
            on(Box_::App, marks.into())
        ),
        demo(
            "ASK: TYPING WITH SUGGESTIONS, THINKING, SAFE, CAN'T BE UNDONE, FAILED, CLOUD PREVIEW",
            on(Box_::App, asks.into())
        ),
        demo(
            "MOTION: THE THINKING BAR EVERY 0.3 S",
            on(Box_::App, frames(theme, look))
        ),
        demo(
            "ANSWERS: THINKING, STREAMING, EXPLAINED · FIXED, FAILED, CLOSED · PREVIEW, EMPTY",
            on(Box_::SidePanel, thread.into())
        ),
        demo("RISK AND A FAILED COMMAND", badges),
        demo("THE TERMINAL'S MENU AND THE HOST'S SWITCH", menus),
        demo(
            "SETTINGS › AI: OFF",
            sized(settings_window(theme, look, Model::Off))
        ),
        demo(
            "SETTINGS › AI: ON THIS MAC, STILL DOWNLOADING",
            sized(settings_window(theme, look, Model::Preparing))
        ),
        demo(
            "SETTINGS › AI: A CLOUD MODEL",
            sized(settings_window(theme, look, Model::Cloud))
        ),
    ]
    .spacing(tokens::space::XL)
    .into()
}

/// The page: both directions, one after the other.
pub fn page(theme: &Theme) -> Element<'static, Message> {
    column![
        typography::title("Aurora: a turning Sapphire-to-Iris ring and a wide glow"),
        parts(theme, AiLook::Aurora),
        rule::horizontal(1),
        typography::title("Halo: a Sapphire ring and a close glow"),
        parts(theme, AiLook::Halo),
    ]
    .spacing(tokens::space::XL)
    .into()
}

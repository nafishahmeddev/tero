//! A debugging conversation inside the session (docs/design/ai-thread.md),
//! as whole windows on mock data: the same problem, from the question to
//! the fix. Nothing here talks to a model.
use super::ai::STILL;
use super::ai_inline::{Line, View, lines, typed_in, window};
use crate::Message;
use iced::widget::{column, container, row, space};
use iced::{Length, alignment};
use tero_ui::components::{
    NextState, NextStep, QuestionField, Risk, Sees, Turn, ai_mark, inline_band, inline_past, kbd,
    markdown, thinking, turn, turn_words, typography,
};
use tero_ui::theme::TerminalStyle;
use tero_ui::{Theme, tokens, wear};

const G: Option<usize> = Some(2);
const R: Option<usize> = Some(1);
const B: Option<usize> = Some(4);

macro_rules! at {
    ($typed:expr) => {
        &[
            ("deploy@api-prod-01", G, true),
            (":", None, false),
            ("~/app", B, true),
            ("$ ", None, false),
            ($typed, None, false),
        ]
    };
}

/// The prompt up to its `$`, where a question's mark stands instead.
const PROMPT: Line = &[
    ("deploy@api-prod-01", G, true),
    (":", None, false),
    ("~/app", B, true),
];
const WAITING: Line = at!("");

const CURL: &[Line] = &[
    at!("curl -sI localhost | head -1"),
    &[("HTTP/1.1 502 Bad Gateway", None, false)],
];
const STATUS: &[Line] = &[
    at!("systemctl status api --no-pager | head -4"),
    &[("× api.service - API server", R, true)],
    &[(
        "     Loaded: loaded (/etc/systemd/system/api.service; enabled)",
        None,
        false,
    )],
    &[
        ("     Active: ", None, false),
        ("failed", R, true),
        (" (Result: exit-code) since 10:31:07; 2min ago", None, false),
    ],
    &[(
        "   Main PID: 48120 (code=exited, status=1/FAILURE)",
        None,
        false,
    )],
];
const LOG: &[Line] = &[
    at!("journalctl -u api -n 3 --no-pager"),
    &[(
        "10:31:07 node[48120]: Error: listen EADDRINUSE: address already in use 0.0.0.0:8080",
        None,
        false,
    )],
    &[(
        "10:31:07 systemd[1]: api.service: Main process exited, code=exited",
        None,
        false,
    )],
    &[(
        "10:31:07 systemd[1]: api.service: Failed with result 'exit-code'.",
        None,
        false,
    )],
];
const PORT: &[Line] = &[
    at!("ss -ltnp | grep 8080"),
    &[(
        "LISTEN 0  511  0.0.0.0:8080  0.0.0.0:*  users:((\"node\",pid=2231,fd=19))",
        None,
        false,
    )],
];
const FIXED: &[Line] = &[
    at!("sudo kill 2231 && sudo systemctl start api"),
    at!("curl -sI localhost | head -1"),
    &[("HTTP/1.1 200 OK", None, false)],
];

const QUESTION: &str = "why is the site answering 502?";
const FIRST: &str = "nginx answers 502 when the app behind it doesn't. So first: is `api` running?";
const SECOND: &str =
    "It isn't. It stopped with code 1 as soon as it started, and its log will say why.";
const THIRD: &str = "Port **8080** is taken, by process **2231**: an older copy of the same app that never stopped. Stop it, and `api` can start.";
const LAST: &str = "Solved. The site answers **200** again.\n\nThe old copy was started by hand, outside `systemd`, so a restart never stopped it.";

/// A line of the terminal that is a question: its sparkle stands where
/// the shell's `$` was.
fn question(theme: &Theme, words: &'static [Line]) -> View {
    row![lines(theme, &[PROMPT]), ai_mark(), lines(theme, words),]
        .spacing(-tokens::space::SM)
        .align_y(alignment::Vertical::Center)
        .into()
}

fn said(theme: &Theme, what: &'static str) -> View {
    turn_words(markdown(theme, what, None, |_| Message::Noop))
}

fn prompt(theme: &Theme) -> View {
    container(lines(theme, &[WAITING]))
        .padding(iced::Padding {
            left: -tokens::space::LG,
            right: -tokens::space::LG,
            ..iced::Padding::ZERO
        })
        .into()
}

fn next(
    theme: &Theme,
    line: &'static str,
    rated: Option<(Risk, &'static str)>,
    state: NextState<'static, Message>,
) -> View {
    NextStep {
        prompt: prompt(theme),
        line,
        risk: rated.map(|r| r.0).unwrap_or_default(),
        reason: rated.map(|r| r.1),
        state,
        on_edit: Message::Noop,
        on_dismiss: Message::Noop,
    }
    .view(theme)
}

/// The prompt line taking the next question, and what AI sees.
fn ask(theme: &Theme, typed: &'static str, what: &str, full: f32) -> View {
    let key = |does: &'static str, k: &'static [&'static str]| {
        row![typography::small(does), kbd(k)]
            .spacing(tokens::space::XS)
            .align_y(alignment::Vertical::Center)
    };
    let line = row![
        container(lines(theme, &[PROMPT])).padding(iced::Padding {
            left: -tokens::space::LG,
            right: -tokens::space::LG,
            ..iced::Padding::ZERO
        }),
        ai_mark(),
        container(iced::Element::from(QuestionField {
            id: "question",
            content: typed_in(typed),
            placeholder: "Ask about this session, or for a command",
            look: TerminalStyle::new(theme.terminal),
            on_edit: Box::new(|_| Message::Noop),
            on_ask: Message::Noop,
            on_back: Message::Noop,
            on_recall: Box::new(|_| Message::Noop),
            on_sign: Message::Noop,
        }))
        .width(Length::Fill),
    ]
    .spacing(tokens::space::SM)
    .align_y(alignment::Vertical::Center);
    let under = row![
        Sees {
            what: what.into(),
            full,
            on_open: Message::Noop
        }
        .view(),
        space().width(Length::Fill),
        key("Ask", &["Return"]),
        key("New conversation", &["⌘", "⇧", "I"]),
        key("Back", &["Esc"]),
    ]
    .spacing(tokens::space::MD)
    .align_y(alignment::Vertical::Center);
    inline_band(
        STILL,
        false,
        column![line, under].spacing(tokens::space::SM),
    )
}

/// Each stage of the conversation as a whole window, by name.
pub fn windows(app: &Theme) -> Vec<(&'static str, View)> {
    // What stands between a terminal's lines wears the terminal.
    let theme = &app.in_terminal(&app.terminal);
    let t = |l: &'static [Line]| lines(theme, l);
    let w = |parts: Vec<View>| -> View { wear(app.clone(), window(app, true, parts)) };
    let mid = |what: Turn, v: View| -> View { wear(theme.clone(), turn(what, false, v)) };
    let end = |what: Turn, v: View| -> View { wear(theme.clone(), turn(what, true, v)) };
    let start = || {
        vec![
            t(CURL),
            mid(Turn::Asked, question(theme, &[&[(QUESTION, None, false)]])),
            mid(Turn::Said, said(theme, FIRST)),
            mid(Turn::Failed, t(STATUS)),
            mid(Turn::Said, said(theme, SECOND)),
        ]
    };
    let found = || {
        let mut all = start();
        all.push(mid(Turn::Done, t(LOG)));
        all.push(mid(Turn::Done, t(PORT)));
        all
    };
    let with = |mut all: Vec<View>, more: Vec<View>| {
        all.extend(more);
        w(all)
    };
    const STOPS: Option<(Risk, &str)> = Some((Risk::Changes, "Stops running programs"));
    const FIX: &str = "sudo kill 2231 && sudo systemctl start api";
    vec![
        (
            "1-next",
            with(
                start(),
                vec![end(
                    Turn::Goes,
                    next(
                        theme,
                        "journalctl -u api -n 3 --no-pager",
                        None,
                        NextState::Ready {
                            on_run: Message::Noop,
                        },
                    ),
                )],
            ),
        ),
        (
            "2-reading",
            with(
                found(),
                vec![
                    end(
                        Turn::Said,
                        turn_words(thinking(theme, STILL, "Reading the output of 2 commands")),
                    ),
                    t(&[at!("█")]),
                ],
            ),
        ),
        (
            "3-fix",
            with(
                found(),
                vec![
                    mid(Turn::Said, said(theme, THIRD)),
                    end(
                        Turn::Goes,
                        next(
                            theme,
                            FIX,
                            STOPS,
                            NextState::Ready {
                                on_run: Message::Noop,
                            },
                        ),
                    ),
                ],
            ),
        ),
        (
            "4-solved",
            with(
                found(),
                vec![
                    mid(Turn::Said, said(theme, THIRD)),
                    mid(Turn::Done, t(FIXED)),
                    end(Turn::Said, said(theme, LAST)),
                    t(&[at!("█")]),
                ],
            ),
        ),
        (
            "5-ask",
            with(
                found(),
                vec![
                    mid(Turn::Said, said(theme, THIRD)),
                    mid(Turn::Done, t(FIXED)),
                    mid(Turn::Said, said(theme, LAST)),
                    end(
                        Turn::Goes,
                        ask(
                            theme,
                            "how do I keep that from happening again?",
                            "5 commands and 4 answers",
                            0.22,
                        ),
                    ),
                ],
            ),
        ),
        (
            "6-folded",
            w(vec![
                t(CURL),
                wear(
                    theme.clone(),
                    inline_past(QUESTION, "solved in 4 commands".into(), Message::Noop),
                ),
                t(&[
                    at!("systemctl is-enabled api"),
                    &[("enabled", None, false)],
                    at!("█"),
                ]),
            ]),
        ),
        (
            "7-danger",
            with(
                found(),
                vec![
                    mid(
                        Turn::Said,
                        said(
                            theme,
                            "Port 8080 is free again, but the disk the log is on is full. Old containers hold 41 GB.",
                        ),
                    ),
                    end(
                        Turn::Goes,
                        next(
                            theme,
                            "docker system prune -a --volumes",
                            None,
                            NextState::Confirm {
                                asks: "Run on api-prod-01? This removes containers or their data for good.",
                                on_run: Message::Noop,
                                on_cancel: Message::Noop,
                            },
                        ),
                    ),
                ],
            ),
        ),
    ]
}

//! A debugging conversation inside the session (docs/design/ai-thread.md),
//! as whole windows on mock data: one problem from the question to the
//! fix, then every other state. Nothing here talks to a model.
use super::ai::{MARK, STILL, Seg, chrome};
use super::demo;
use crate::{Message, metrics};
use iced::widget::text_editor::Content;
use iced::widget::{column, container, space, stack};
use iced::{Length, Padding};
use std::cell::RefCell;
use std::collections::HashMap;
use tero_ui::components::{
    AskLine, AskedLine, NextState, NextStep, PreviewLine, QuestionField, Risk, Seen, Sees, Turn,
    answer_words, fix_hint, go_on_hint, markdown, pane_frame, prompt_hint, sent_text,
    terminal_flow, terminal_lines, turn, turn_failed, turn_mark, turn_preview, turn_working,
};
use tero_ui::style::container::Class as Box_;
use tero_ui::theme::TerminalStyle;
use tero_ui::{Element, Icon, Theme, tokens, wear};

type View = Element<'static, Message>;
type Line = &'static [Seg];

// Terminal colours by ANSI index.
const G: Option<usize> = Some(2);
const R: Option<usize> = Some(1);
const Y: Option<usize> = Some(3);
const B: Option<usize> = Some(4);
/// Quiet text: what is offered and not typed yet.
const QUIET: Option<usize> = Some(8);

/// The shell's prompt, then what is typed after it.
macro_rules! at {
    ($typed:literal) => {
        at!(($typed, None, false))
    };
    ($($typed:expr),*) => {
        &[
            ("deploy@api-prod-01", G, true),
            (":", None, false),
            ("~/app", B, true),
            ("$ ", None, false),
            $($typed),*
        ]
    };
}

const EARLIER: &[Line] = &[
    &[(
        "Welcome to Ubuntu 24.04.1 LTS (GNU/Linux 6.8.0-45-generic x86_64)",
        None,
        false,
    )],
    &[("", None, false)],
    &[(
        "System load:  0.08             Processes:             142",
        None,
        false,
    )],
    &[(
        "Usage of /:   41.3% of 77.39GB Users logged in:       1",
        None,
        false,
    )],
    &[("", None, false)],
    at!(("uptime", None, false)),
    &[(
        " 10:31:04 up 21 days,  3:12,  1 user,  load average: 0.08, 0.11, 0.09",
        None,
        false,
    )],
    at!(("git log --oneline -5", None, false)),
    &[
        ("a41c9e2 ", Y, false),
        ("Retry billing calls with backoff", None, false),
    ],
    &[
        ("7f02b18 ", Y, false),
        ("Cache sessions_by_user for 30 s", None, false),
    ],
    &[("c3d55e0 ", Y, false), ("Bump tokio to 1.44", None, false)],
    &[
        ("91be7d4 ", Y, false),
        ("Log the upstream's name on a timeout", None, false),
    ],
    &[
        ("5a0f3c1 ", Y, false),
        ("Serve /v1/hosts from the read replica", None, false),
    ],
    at!((
        "docker ps --format 'table {{.Names}}\\t{{.Status}}'",
        None,
        false
    )),
    &[("NAMES         STATUS", None, false)],
    &[("api           Up 3 days", None, false)],
    &[("worker        Up 3 days", None, false)],
    &[("billing-svc   Restarting (1) 12 seconds ago", None, false)],
    &[("redis         Up 3 weeks", None, false)],
    &[("postgres      Up 3 weeks", None, false)],
    at!(("ls -l deploy", None, false)),
    &[("total 20", None, false)],
    &[(
        "-rw-r--r-- 1 deploy deploy 2148 Dec 18 17:02 api.service",
        None,
        false,
    )],
    &[(
        "-rw-r--r-- 1 deploy deploy 1902 Dec 19 10:12 nginx.conf",
        None,
        false,
    )],
    &[(
        "-rwxr-xr-x 1 deploy deploy  734 Dec 11 09:40 release.sh",
        None,
        false,
    )],
    at!(("free -h | head -2", None, false)),
    &[(
        "               total        used        free      shared  buff/cache   available",
        None,
        false,
    )],
    &[(
        "Mem:           7.8Gi       3.1Gi       1.2Gi        84Mi       3.4Gi       4.3Gi",
        None,
        false,
    )],
];

const FAILED: &[Line] = &[
    at!(("sudo systemctl restart ngnix", None, false)),
    &[(
        "Failed to restart ngnix.service: Unit ngnix.service not found.",
        None,
        false,
    )],
];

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

/// A long answer, with everything one can hold.
const FULL: &str = "The root disk is **95% full**, and almost all of it is container logs.\n\n| Folder | Size | What it is |\n| --- | ---: | --- |\n| `/var/lib/docker/containers` | 41 GB | Logs of `billing-svc`, which restarts every few seconds |\n| `/var/lib/docker/overlay2` | 18 GB | Images, 11 GB of them unused |\n| `/var/log/journal` | 3.9 GB | System log, kept for 90 days |\n\n### What to do\n\n1. Stop the restarts first, or the logs grow back:\n   - its database password is missing\n   - set `DB_PASSWORD` in `deploy/billing.env`\n2. Limit how large a container's log can get, in `/etc/docker/daemon.json`:\n\n```json\n{\n  \"log-driver\": \"json-file\",\n  \"log-opts\": { \"max-size\": \"50m\", \"max-file\": 3 }\n}\n```\n\n> The limit applies to containers made after the change.";

const PARTIAL: &str = "The root disk is **95% full**, and almost all of it is container logs.\n\n| Folder | Size | What it is |\n| --- | ---: | --- |\n| `/var/lib/docker/containers` | 41 GB | Logs of `billing-svc`, which restarts every few seconds |\n| `/var/lib/docker/overlay2` | 18 GB | Images, 11 GB of them unused |\n\n### What to do\n\nStop the restarts first, or the logs gro";

fn lines(theme: &Theme, l: &[Line]) -> View {
    let l: Vec<PreviewLine<'static>> = l.to_vec();
    terminal_lines(theme, &l)
}

fn window(theme: &Theme, ai_open: bool, mut parts: Vec<View>) -> View {
    // A session with a morning's work above, so the window is full.
    parts.insert(0, lines(theme, EARLIER));
    container(column![
        container(chrome(ai_open)).height(tokens::layout::CHROME_HEIGHT),
        container(pane_frame(terminal_flow(theme, parts), true))
            .padding(tokens::space::MD)
            .width(Length::Fill)
            .height(Length::Fill)
    ])
    .width(Length::Fill)
    .height(Length::Fill)
    .class(Box_::App)
    .into()
}

/// A field's text, for a picture: made once for each.
fn typed_in(typed: &'static str) -> &'static Content {
    thread_local! {
        static MADE: RefCell<HashMap<&'static str, &'static Content>> = RefCell::default();
    }
    MADE.with_borrow_mut(|made| {
        *made
            .entry(typed)
            .or_insert_with(|| Box::leak(Box::new(Content::with_text(typed))))
    })
}

/// The preview's lines are set a little tighter than a real terminal's.
fn look(theme: &Theme) -> TerminalStyle {
    TerminalStyle {
        line_height: tokens::text::PREVIEW_LINE_HEIGHT,
        ..TerminalStyle::new(theme.terminal)
    }
}

fn middle(theme: &Theme) -> f32 {
    let l = look(theme);
    l.size * l.line_height / 2.0
}

/// A prompt on its own, without the inset a terminal's lines have.
fn bare(theme: &Theme, l: Line) -> View {
    container(lines(theme, &[l]))
        .padding(Padding {
            left: -tokens::space::LG,
            right: -tokens::space::LG,
            ..Padding::ZERO
        })
        .into()
}

fn asked(theme: &Theme, words: &'static str, came_to: Option<&str>) -> View {
    let line = AskedLine {
        prompt: Some(bare(theme, PROMPT)),
        words,
        look: look(theme),
        came_to: came_to.map(str::to_owned),
        on_press: Message::Noop,
    };
    turn(Turn::Asked, came_to.is_some(), middle(theme), line.view())
}

fn said(theme: &Theme, what: &'static str, last: bool) -> View {
    let words = markdown(theme, what, None, |_| Message::Noop);
    let words = answer_words(words, "On this Mac", Message::Noop);
    turn(Turn::Said, last, tokens::rail::WORDS_MIDDLE, words)
}

/// A command an answer gave, with its output.
fn ran(theme: &Theme, how: Turn, l: &'static [Line]) -> View {
    let mark = turn_mark(how, 2.0 * middle(theme));
    let rest = turn(Turn::Goes, false, 0.0, lines(theme, l));
    if matches!(how, Turn::Goes) {
        return rest;
    }
    let cover = container(space().width(tokens::space::LG).height(2.0 * middle(theme)))
        .class(Box_::Fill(theme.terminal.background));
    stack![rest, cover, mark].into()
}

struct Step {
    line: &'static str,
    rated: Option<(Risk, &'static str)>,
    host: Option<&'static str>,
    /// It waits on the prompt line.
    waits: bool,
    state: NextState<'static, Message>,
}

impl Step {
    const fn new(line: &'static str) -> Self {
        Self {
            line,
            rated: None,
            host: None,
            waits: true,
            state: NextState::Ready {
                does: "Run",
                keys: true,
                on_run: Message::Noop,
            },
        }
    }

    fn view(self, theme: &Theme) -> View {
        let step = NextStep {
            prompt: self.waits.then(|| bare(theme, WAITING)),
            line: self.line,
            look: look(theme),
            risk: self.rated.map(|r| r.0).unwrap_or_default(),
            reason: self.rated.map(|r| r.1),
            on_host: self.host,
            state: self.state,
            on_edit: Message::Noop,
            on_copy: Message::Noop,
            on_dismiss: Message::Noop,
        };
        turn(Turn::Goes, false, 0.0, step.view(theme))
    }
}

struct Ask {
    typed: &'static str,
    picked: Option<&'static str>,
    list: bool,
    blocked: Option<(&'static str, &'static str)>,
    /// There is a conversation to go on from.
    goes_on: bool,
}

impl Ask {
    const fn new(typed: &'static str) -> Self {
        Self {
            typed,
            picked: None,
            list: false,
            blocked: None,
            goes_on: true,
        }
    }

    fn view(self, theme: &Theme) -> View {
        let line = AskLine {
            prompt: Some(bare(theme, PROMPT)),
            field: QuestionField {
                id: "question",
                content: typed_in(self.typed),
                placeholder: "Ask about this session, or for a command",
                look: look(theme),
                on_edit: Box::new(|_| Message::Noop),
                on_ask: Message::Noop,
                on_back: Message::Noop,
                on_recall: Box::new(|_| Message::Noop),
                on_sign: Message::Noop,
            }
            .into(),
            look: look(theme),
            picked: self.picked.map(|p| (p, Message::Noop)),
            sees: self.goes_on.then(|| Sees {
                what: "5 commands, 4 answers".into(),
                full: 0.22,
                on_open: Message::Noop,
            }),
            list: self.list.then(seen),
            goes_to: "On this Mac".into(),
            on_ask: Message::Noop,
            on_back: Message::Noop,
            on_anew: self.goes_on.then_some(Message::Noop),
            blocked: self
                .blocked
                .map(|(why, out)| (why.into(), Some((out, Message::Noop)))),
        }
        .view();
        if self.goes_on {
            turn(Turn::Goes, false, 0.0, line)
        } else {
            line
        }
    }
}

fn seen() -> Vec<Seen<Message>> {
    let of = |icon, what: &str, command, note: &str, off: bool| Seen {
        icon,
        what: what.into(),
        command,
        note: note.into(),
        on_remove: off.then_some(Message::Noop),
    };
    use Icon::{Host, Sparkle, Terminal, User};
    vec![
        of(Host, "api-prod-01, Ubuntu", false, "Always goes", false),
        of(Terminal, "curl -sI localhost | head -1", true, "25 B", true),
        of(User, QUESTION, false, "Always goes", false),
        of(
            Sparkle,
            "nginx answers 502 when the app behind it doesn't.",
            false,
            "78 B",
            true,
        ),
        of(
            Terminal,
            "systemctl status api --no-pager | head -4",
            true,
            "248 B",
            true,
        ),
        of(
            Sparkle,
            "It isn't. It stopped with code 1 as soon as it started.",
            false,
            "81 B",
            true,
        ),
        of(
            Terminal,
            "journalctl -u api -n 3 --no-pager",
            true,
            "214 B",
            true,
        ),
        of(
            Terminal,
            "ss -ltnp | grep 8080",
            true,
            "Output left out",
            true,
        ),
    ]
}

/// Each stage of the conversation as a whole window, by name.
pub fn windows(app: &Theme) -> Vec<(&'static str, View)> {
    // What stands between a terminal's lines wears the terminal.
    let theme = &app.in_terminal(&app.terminal);
    let on = |v: View| -> View { wear(theme.clone(), v) };
    let t = |l: &'static [Line]| lines(theme, l);
    let w = |parts: Vec<View>| -> View { wear(app.clone(), window(app, true, parts)) };
    let start = || {
        vec![
            t(CURL),
            on(asked(theme, QUESTION, None)),
            on(said(theme, FIRST, false)),
            on(ran(theme, Turn::Failed, STATUS)),
            on(said(theme, SECOND, false)),
        ]
    };
    let found = || {
        let mut all = start();
        all.push(on(ran(theme, Turn::Done, LOG)));
        all.push(on(ran(theme, Turn::Done, PORT)));
        all
    };
    let solved = |last: bool| {
        let mut all = found();
        all.push(on(said(theme, THIRD, false)));
        all.push(on(ran(theme, Turn::Done, FIXED)));
        all.push(on(said(theme, LAST, last)));
        all
    };
    let with = |mut all: Vec<View>, more: Vec<View>| {
        all.extend(more);
        w(all)
    };
    let working = |doing: &'static str, so_far| {
        let body = turn_working(theme, STILL, doing, so_far, Message::Noop);
        on(turn(Turn::Said, true, tokens::rail::WORDS_MIDDLE, body))
    };
    let free = || t(&[at!("█")]);
    const LOOK: &str = "journalctl -u api -n 3 --no-pager";
    const STOPS: Option<(Risk, &str)> = Some((Risk::Changes, "Stops running programs"));
    const FIX: &str = "sudo kill 2231 && sudo systemctl start api";
    vec![
        (
            "1-next",
            with(start(), vec![on(Step::new(LOOK).view(theme))]),
        ),
        (
            "2-reading",
            with(found(), vec![working("Reading the output", None), free()]),
        ),
        (
            "3-fix",
            with(
                found(),
                vec![
                    on(said(theme, THIRD, false)),
                    on(Step {
                        rated: STOPS,
                        ..Step::new(FIX)
                    }
                    .view(theme)),
                ],
            ),
        ),
        ("4-solved", with(solved(true), vec![free()])),
        (
            "5-ask",
            with(
                solved(false),
                vec![on(Ask::new("how do I keep that from happening again?").view(theme))],
            ),
        ),
        (
            "6-sees",
            with(
                solved(false),
                vec![on(Ask {
                    list: true,
                    picked: Some("2 lines selected"),
                    ..Ask::new("")
                }
                .view(theme))],
            ),
        ),
        (
            "7-folded",
            w(vec![
                t(CURL),
                on(asked(theme, QUESTION, Some("5 commands, the last done"))),
                t(&[
                    at!("systemctl is-enabled api"),
                    &[("enabled", None, false)],
                    at!("█"),
                ]),
            ]),
        ),
        (
            "8-danger",
            with(
                found(),
                vec![
                    on(said(
                        theme,
                        "Port 8080 is free again, but the disk the log is on is full. Old containers hold 41 GB.",
                        false,
                    )),
                    on(Step {
                        state: NextState::Confirm {
                            asks: "Run on api-prod-01? This removes containers or their data for good.",
                            harm: true,
                            on_run: Message::Noop,
                            on_cancel: Message::Noop,
                        },
                        ..Step::new("docker system prune -a --volumes")
                    }
                    .view(theme)),
                ],
            ),
        ),
        (
            "9-aside",
            with(
                start(),
                vec![
                    on(Step {
                        waits: false,
                        ..Step::new(LOOK)
                    }
                    .view(theme)),
                    t(&[at!("ls /etc/syst█")]),
                ],
            ),
        ),
        (
            "other-host",
            with(
                start(),
                vec![on(Step {
                    waits: false,
                    host: Some("api-prod-02"),
                    state: NextState::Ended {
                        how: "Done in 1.2 s",
                        well: true,
                        on_show: Message::Noop,
                    },
                    ..Step::new("systemctl is-active api")
                }
                .view(theme)), free()],
            ),
        ),
        (
            "offer",
            w(vec![
                t(FAILED),
                on(fix_hint("Exit 5", true, Message::Noop)),
                free(),
            ]),
        ),
        (
            "last-time",
            w(vec![
                on(go_on_hint(
                    "why is the site answering 502?",
                    "2 h ago".into(),
                    Message::Noop,
                    Message::Noop,
                )),
                free(),
            ]),
        ),
        (
            "streaming",
            w(vec![
                on(asked(theme, "what is filling the disk?", None)),
                working("Thinking", Some((PARTIAL, 0.06))),
                free(),
            ]),
        ),
        (
            "answer",
            w(vec![
                on(asked(theme, "what is filling the disk?", None)),
                on(said(theme, FULL, true)),
                free(),
            ]),
        ),
        (
            "preview",
            w(vec![
                on(asked(theme, "why did this fail?", None)),
                on(turn(
                    Turn::Said,
                    true,
                    tokens::rail::WORDS_MIDDLE,
                    turn_preview(
                        sent_text(
                            theme,
                            "./migrate.sh\nConnecting with DB_PASSWORD=‹secret›\npsql: error: connection to server at \"10.0.4.12\", port 5432 failed: Connection refused\nExit status: 2",
                            MARK,
                        ),
                        "Sends this to Anthropic",
                        "4 lines · 1 secret masked",
                        Message::Noop,
                        Message::Noop,
                    ),
                )),
                free(),
            ]),
        ),
        (
            "failed",
            w(vec![
                on(asked(theme, QUESTION, None)),
                on(turn(
                    Turn::Failed,
                    true,
                    tokens::rail::WORDS_MIDDLE,
                    turn_failed(
                        "Can't reach the model. Check the connection or the server address.".into(),
                        Some(("Open Settings", Message::Noop)),
                        Some(Message::Noop),
                    ),
                )),
                free(),
            ]),
        ),
        (
            "not-ready",
            w(vec![on(Ask {
                goes_on: false,
                blocked: Some((
                    "macOS is still getting this Mac's model ready. It works by itself once that is done.",
                    "Choose another model",
                )),
                ..Ask::new("")
            }
            .view(theme))]),
        ),
        (
            "never",
            w(vec![on(Ask {
                goes_on: false,
                blocked: Some((
                    "This host is set to never send anything to AI.",
                    "Edit host",
                )),
                ..Ask::new("")
            }
            .view(theme))]),
        ),
        (
            "suggest",
            w(vec![on(prompt_hint(
                t(&[at!(
                    ("journalctl -u ng", None, false),
                    ("█", None, false),
                    ("inx --since today -p err", QUIET, false)
                )]),
                "Right",
                Message::Noop,
            ))]),
        ),
    ]
}

/// The same windows, for the gallery's AI page.
pub fn demos(theme: &Theme) -> View {
    column(windows(theme).into_iter().map(|(name, w)| {
        demo(
            name,
            container(w)
                .width(Length::Fill)
                .height(metrics::WINDOW_HEIGHT),
        )
    }))
    .spacing(tokens::space::XL)
    .into()
}

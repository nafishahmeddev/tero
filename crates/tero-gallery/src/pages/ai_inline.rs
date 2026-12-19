//! AI in the terminal's own flow (docs/design/ai-v0.3.md), as whole
//! windows on mock data. Nothing here talks to a model.
use super::ai::{MARK, STILL, Seg, chrome};
use super::demo;
use crate::{Message, metrics};
use iced::Length;
use iced::widget::text_editor::Content;
use iced::widget::{column, container};
use std::cell::RefCell;
use std::collections::HashMap;
use tero_ui::components::{
    Attached, CommandState, InlineAnswer, InlineAsk, InlineBody, InlineCommand, PreviewLine,
    QuestionField, Risk, fix_hint, inline_past, pane_frame, prompt_hint, sent_text, terminal_flow,
    terminal_lines, terminal_selected,
};
use tero_ui::style::container::Class as Box_;
use tero_ui::theme::TerminalStyle;
use tero_ui::{Element, Theme, tokens};

pub(super) type View = Element<'static, Message>;
pub(super) type Line = &'static [Seg];

// Terminal colours by ANSI index.
const G: Option<usize> = Some(2);
const R: Option<usize> = Some(1);
const Y: Option<usize> = Some(3);
const B: Option<usize> = Some(4);
/// Quiet text: what is offered and not typed yet.
const QUIET: Option<usize> = Some(8);

/// The shell's prompt, then what is typed after it.
macro_rules! at {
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

/// The prompt up to its `$`, where a question's mark stands instead.
const PROMPT: Line = &[
    ("deploy@api-prod-01", G, true),
    (":", None, false),
    ("~/app", B, true),
];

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

const DEPLOY: &[Line] = &[
    at!(("git pull --ff-only", None, false)),
    &[("Updating 7f02b18..a41c9e2", None, false)],
    &[("Fast-forward", None, false)],
    &[
        (" deploy/nginx.conf | 4 ", None, false),
        ("++", G, false),
        ("--", R, false),
    ],
    at!(("sudo nginx -t", None, false)),
    &[(
        "nginx: configuration file /etc/nginx/nginx.conf test is successful",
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

const LOG_BEFORE: &[Line] = &[
    at!(("tail -n 6 logs/api.log", None, false)),
    &[
        ("12:04:51 ", QUIET, false),
        ("INFO ", B, true),
        (" GET /v1/hosts 200 4.1ms", None, false),
    ],
];
const LOG_PICKED: &[Line] = &[
    &[
        ("12:04:55 ", QUIET, false),
        ("ERROR", R, true),
        (" upstream timed out: billing-svc", None, false),
    ],
    &[
        ("12:04:55 ", QUIET, false),
        ("ERROR", R, true),
        (" retry 3/3 failed after 30000ms", None, false),
    ],
];
const LOG_AFTER: &[Line] = &[
    &[
        ("12:04:56 ", QUIET, false),
        ("WARN ", Y, true),
        (" slow query (212ms) on sessions_by_user", None, false),
    ],
    &[
        ("12:05:02 ", QUIET, false),
        ("INFO ", B, true),
        (" GET /v1/hosts 200 3.8ms", None, false),
    ],
    at!(("█", None, false)),
];

pub(super) fn lines(theme: &Theme, l: &[Line]) -> View {
    let l: Vec<PreviewLine<'static>> = l.to_vec();
    terminal_lines(theme, &l)
}

pub(super) fn window(theme: &Theme, ai_open: bool, mut parts: Vec<View>) -> View {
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
pub(super) fn typed_in(typed: &'static str) -> &'static Content {
    thread_local! {
        static MADE: RefCell<HashMap<&'static str, &'static Content>> = RefCell::default();
    }
    MADE.with_borrow_mut(|made| {
        *made
            .entry(typed)
            .or_insert_with(|| Box::leak(Box::new(Content::with_text(typed))))
    })
}

/// The prompt line taking a question.
fn ask(
    theme: &Theme,
    typed: &'static str,
    chips: &[&'static str],
    blocked: Option<(&'static str, Option<&'static str>)>,
) -> View {
    InlineAsk {
        prompt: Some(
            container(lines(theme, &[PROMPT]))
                .padding(iced::Padding {
                    left: -tokens::space::LG,
                    right: -tokens::space::LG,
                    ..iced::Padding::ZERO
                })
                .into(),
        ),
        field: QuestionField {
            id: "question",
            content: typed_in(typed),
            placeholder: "Ask about this session, or for a command",
            look: TerminalStyle::new(theme.terminal),
            on_edit: Box::new(|_| Message::Noop),
            on_ask: Message::Noop,
            on_back: Message::Noop,
            on_recall: Box::new(|_| Message::Noop),
            on_sign: Message::Noop,
        }
        .into(),
        attached: chips
            .iter()
            .enumerate()
            .map(|(i, label)| Attached {
                label,
                on_remove: (i > 0).then_some(Message::Noop),
            })
            .collect(),
        goes_to: "On this Mac".into(),
        on_ask: Message::Noop,
        on_new_line: Message::Noop,
        on_back: Message::Noop,
        blocked: blocked.map(|(why, out)| (why.into(), out.map(|o| (o, Message::Noop)))),
    }
    .view(STILL)
}

fn from(
    theme: &Theme,
    question: &'static str,
    source: &'static str,
    body: InlineBody<'static, Message>,
) -> View {
    InlineAnswer {
        question,
        source,
        body,
        on_close: Message::Noop,
    }
    .view(theme, STILL)
}

fn said(
    theme: &Theme,
    question: &'static str,
    text: &'static str,
    commands: Vec<InlineCommand<'static, Message>>,
    run_all: bool,
    next: &[&'static str],
) -> View {
    from(
        theme,
        question,
        "On this Mac",
        InlineBody::Answer {
            text,
            on_copy: Box::new(|_| Message::Noop),
            on_pick: Box::new(|_| Message::Noop),
            commands,
            on_run_all: run_all.then_some(Message::Noop),
            next: next.iter().map(|n| (*n, Message::Noop)).collect(),
        },
    )
}

fn command(
    line: &'static str,
    rated: Option<(Risk, &'static str)>,
    state: CommandState<'static, Message>,
) -> InlineCommand<'static, Message> {
    InlineCommand {
        step: None,
        line,
        risk: rated.map(|r| r.0).unwrap_or_default(),
        reason: rated.map(|r| r.1),
        on_host: None,
        state,
        on_edit: Message::Noop,
        on_copy: Message::Noop,
    }
}

const fn ready(keys: bool) -> CommandState<'static, Message> {
    CommandState::Ready {
        does: "Run",
        keys,
        on_run: Message::Noop,
    }
}

const fn ran(ended: &'static str) -> CommandState<'static, Message> {
    CommandState::Ran {
        ended,
        on_show: Message::Noop,
    }
}

const RESTARTS: Option<(Risk, &str)> = Some((Risk::Changes, "Restarts a service"));
const WHY: &str = "There is no service called `ngnix`: the name is misspelled. The service is `nginx`, and its configuration passed the test you ran just before.";

/// A long answer, with everything one can hold.
const FULL: &str = "The root disk is **95% full**, and almost all of it is container logs.\n\n| Folder | Size | What it is |\n| --- | ---: | --- |\n| `/var/lib/docker/containers` | 41 GB | Logs of `billing-svc`, which restarts every few seconds |\n| `/var/lib/docker/overlay2` | 18 GB | Images, 11 GB of them unused |\n| `/var/log/journal` | 3.9 GB | System log, kept for 90 days |\n\n### What to do\n\n1. Stop the restarts first, or the logs grow back:\n   - its database password is missing\n   - set `DB_PASSWORD` in `deploy/billing.env`\n2. Limit how large a container's log can get, in `/etc/docker/daemon.json`:\n\n```json\n{\n  \"log-driver\": \"json-file\",\n  \"log-opts\": { \"max-size\": \"50m\", \"max-file\": 3 }\n}\n```\n\n> The limit applies to containers made after the change.";

const PARTIAL: &str = "The root disk is **95% full**, and almost all of it is container logs.\n\n| Folder | Size | What it is |\n| --- | ---: | --- |\n| `/var/lib/docker/containers` | 41 GB | Logs of `billing-svc`, which restarts every few seconds |\n| `/var/lib/docker/overlay2` | 18 GB | Images, 11 GB of them unused |\n\n### What to do\n\nStop the restarts first, or the logs gro";

const DISK: &[Line] = &[
    at!(("df -h /", None, false)),
    &[(
        "Filesystem      Size  Used Avail Use% Mounted on",
        None,
        false,
    )],
    &[
        ("/dev/sda1        78G   74G  4.0G  ", None, false),
        ("95%", R, true),
        (" /", None, false),
    ],
];

const EMPTY: &[Line] = &[at!(("█", None, false))];

fn steps(theme: &Theme, states: [CommandState<'static, Message>; 3], all: bool) -> View {
    let lines = [
        "docker ps --filter name=billing-svc --format '{{.Status}}'",
        "docker logs --tail 20 billing-svc",
        "grep -c DB_PASSWORD deploy/billing.env",
    ];
    let commands = lines
        .into_iter()
        .zip(1..)
        .zip(states)
        .map(|((line, step), state)| InlineCommand {
            step: Some(step),
            ..command(line, None, state)
        })
        .collect();
    said(
        theme,
        "why does billing-svc keep restarting?",
        "Three checks tell which it is. They only read.",
        commands,
        all,
        &[],
    )
}

/// The windows of the review sheet, by file name.
pub fn windows(theme: &Theme) -> Vec<(&'static str, View)> {
    let t = |l: &[Line]| lines(theme, l);
    let w = |open: bool, parts: Vec<View>| window(theme, open, parts);
    let host = "api-prod-01, Ubuntu, bash";
    let fix = |state| {
        said(
            theme,
            "Why did this fail?",
            WHY,
            vec![command("sudo systemctl restart nginx", RESTARTS, state)],
            false,
            &[],
        )
    };
    let prune = |state| {
        said(
            theme,
            "free up space from docker",
            "Removes stopped containers, unused images and networks, and every volume no container uses.",
            vec![command(
                "docker system prune -a --volumes",
                Some((Risk::Danger, "Removes containers or their data for good")),
                state,
            )],
            false,
            &["Show what it would remove first"],
        )
    };
    vec![
        (
            "offer",
            w(
                false,
                vec![
                    t(DEPLOY),
                    t(FAILED),
                    fix_hint("Exit 5", true, Message::Noop),
                    t(EMPTY),
                ],
            ),
        ),
        (
            "fix",
            w(true, vec![t(DEPLOY), t(FAILED), fix(ready(true)), t(EMPTY)]),
        ),
        (
            "ran",
            w(
                true,
                vec![
                    t(FAILED),
                    fix(ran("Done in 1.2 s")),
                    t(&[
                        at!(("sudo systemctl restart nginx", None, false)),
                        at!(("systemctl status nginx --no-pager | head -4", None, false)),
                        &[
                            ("● ", G, false),
                            ("nginx.service - A high performance web server", None, false),
                        ],
                        &[(
                            "     Loaded: loaded (/lib/systemd/system/nginx.service; enabled)",
                            None,
                            false,
                        )],
                        &[
                            ("     Active: ", None, false),
                            ("active (running)", G, true),
                            (" since Sat 2026-12-19 10:52:07; 6s ago", None, false),
                        ],
                    ]),
                    ask(
                        theme,
                        "does it answer on port 80?",
                        &[
                            host,
                            "~/app",
                            "Why did this fail?",
                            "systemctl status nginx",
                        ],
                        None,
                    ),
                ],
            ),
        ),
        (
            "ask",
            w(
                true,
                vec![
                    t(DEPLOY),
                    t(FAILED),
                    ask(
                        theme,
                        "restart it and check it came back",
                        &[host, "~/app", "systemctl restart ngnix, exit 5"],
                        None,
                    ),
                ],
            ),
        ),
        (
            "thinking",
            w(
                true,
                vec![
                    t(DISK),
                    from(
                        theme,
                        "what is filling the disk?",
                        "On this Mac",
                        InlineBody::Thinking {
                            doing: "Reading the last command",
                        },
                    ),
                ],
            ),
        ),
        (
            "streaming",
            w(
                true,
                vec![
                    t(DISK),
                    from(
                        theme,
                        "what is filling the disk?",
                        "On this Mac",
                        InlineBody::Streaming {
                            text: PARTIAL,
                            since: 0.06,
                        },
                    ),
                ],
            ),
        ),
        (
            "answer",
            w(
                true,
                vec![
                    t(DISK),
                    said(
                        theme,
                        "what is filling the disk?",
                        FULL,
                        vec![],
                        false,
                        &[
                            "Show the last errors of billing-svc",
                            "Is it safe to remove the images?",
                        ],
                    ),
                    t(EMPTY),
                ],
            ),
        ),
        (
            "confirm",
            w(
                true,
                vec![
                    t(DISK),
                    prune(CommandState::Confirm {
                        asks: "Run on api-prod-01? This removes containers or their data for good.",
                        harm: true,
                        on_run: Message::Noop,
                        on_cancel: Message::Noop,
                    }),
                    t(EMPTY),
                ],
            ),
        ),
        (
            "steps",
            w(
                true,
                vec![
                    t(DISK),
                    steps(theme, [ready(true), ready(false), ready(false)], true),
                    t(EMPTY),
                ],
            ),
        ),
        (
            "stopped",
            w(
                true,
                vec![
                    steps(
                        theme,
                        [
                            ran("Done in 0.1 s"),
                            CommandState::Failed {
                                ended: "Exit 1",
                                on_show: Message::Noop,
                                on_fix: Some(Message::Noop),
                            },
                            CommandState::NotRun,
                        ],
                        false,
                    ),
                    t(&[
                        at!((
                            "docker ps --filter name=billing-svc --format '{{.Status}}'",
                            None,
                            false
                        )),
                        &[("Restarting (1) 12 seconds ago", None, false)],
                        at!(("docker logs --tail 20 billing-svc", None, false)),
                        &[(
                            "permission denied while trying to connect to the Docker daemon socket",
                            None,
                            false,
                        )],
                        at!(("█", None, false)),
                    ]),
                ],
            ),
        ),
        (
            "explain",
            w(
                true,
                vec![
                    t(LOG_BEFORE),
                    terminal_selected(theme, LOG_PICKED),
                    said(
                        theme,
                        "Explain 2 lines",
                        "The API called `billing-svc`, got no answer within **30 seconds**, and gave up after three tries. The API itself is running: the requests around it succeed.",
                        vec![],
                        false,
                        &["Is billing-svc running?", "Show its last errors"],
                    ),
                    t(LOG_AFTER),
                ],
            ),
        ),
        (
            "other-host",
            w(
                true,
                vec![
                    inline_past(
                        "Why did this fail?",
                        "Restarted nginx, done in 1.2 s".into(),
                        Message::Noop,
                    ),
                    t(&[
                        at!(("systemctl is-active nginx", None, false)),
                        &[("active", G, false)],
                    ]),
                    said(
                        theme,
                        "now do the same on api-prod-02",
                        "The same restart, then a check that it is running.",
                        vec![InlineCommand {
                            on_host: Some("api-prod-02, connected".into()),
                            ..command(
                                "sudo systemctl restart nginx && systemctl is-active nginx",
                                RESTARTS,
                                ready(true),
                            )
                        }],
                        false,
                        &[],
                    ),
                    t(EMPTY),
                ],
            ),
        ),
        (
            "suggest",
            w(
                false,
                vec![
                    t(DEPLOY),
                    prompt_hint(
                        t(&[at!(
                            ("journalctl -u ng", None, false),
                            ("█", None, false),
                            ("inx --since today -p err", QUIET, false)
                        )]),
                        "Right",
                        Message::Noop,
                    ),
                ],
            ),
        ),
        (
            "preview",
            w(
                true,
                vec![
                    t(&[
                        at!(("./migrate.sh", None, false)),
                        &[(
                            "Connecting with DB_PASSWORD=correct-horse-battery",
                            None,
                            false,
                        )],
                        &[(
                            "psql: error: connection to server at \"10.0.4.12\", port 5432 failed: Connection refused",
                            None,
                            false,
                        )],
                    ]),
                    from(
                        theme,
                        "Why did this fail?",
                        "Anthropic",
                        InlineBody::Preview {
                            sent: sent_text(
                                theme,
                                "./migrate.sh\nConnecting with DB_PASSWORD=‹secret›\npsql: error: connection to server at \"10.0.4.12\", port 5432 failed: Connection refused\nExit status: 2",
                                MARK,
                            ),
                            to: "This and the host's name, OS and shell go to Anthropic",
                            counts: "4 lines, 1 secret masked",
                            on_send: Message::Noop,
                        },
                    ),
                ],
            ),
        ),
        (
            "not-ready",
            w(
                true,
                vec![
                    t(DEPLOY),
                    ask(
                        theme,
                        "",
                        &[],
                        Some((
                            "The model on this Mac is still downloading. macOS finishes it by itself.",
                            Some("Choose another model"),
                        )),
                    ),
                ],
            ),
        ),
        (
            "never",
            w(
                true,
                vec![
                    t(DEPLOY),
                    ask(
                        theme,
                        "",
                        &[],
                        Some(("This host is set to never send to AI.", Some("Edit host"))),
                    ),
                ],
            ),
        ),
        (
            "failed",
            w(
                true,
                vec![
                    t(DISK),
                    from(
                        theme,
                        "what is filling the disk?",
                        "Anthropic",
                        InlineBody::Failed {
                            why: "Anthropic isn't taking more requests now. Your question is kept."
                                .into(),
                            way_out: Some(("Use the model on this Mac", Message::Noop)),
                            on_retry: Some(Message::Noop),
                        },
                    ),
                    t(EMPTY),
                ],
            ),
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

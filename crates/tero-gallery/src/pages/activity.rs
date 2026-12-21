//! Staying connected: what a tab out of sight says, a program's progress,
//! the line under a terminal while its connection is away, the divider a
//! reconnect leaves, a question a program raises, and where a link goes.
use super::demo;
use crate::Message;
use crate::metrics;
use iced::widget::{column, container, row, space, stack};
use iced::{Length, alignment};
use tero_ui::components::{
    Activity, Button, ChromeTab, Hop, Hue, PreviewLine, Progress, Size, Stop, TextField, TileSize,
    activity, check, form_section, form_setting, glimpse, highlight_list, link_hint,
    marked_setting_row, pane_frame, progress_line, quiet_tile, route_line, select, session_bar,
    session_divider, session_question, setting_row, settings_group, switch, terminal_flow,
    terminal_lines, terminal_preview, typography,
};
use tero_ui::style::container::Class as Box_;
use tero_ui::{Element, Glyph, Icon, OsMark, Theme, Tone, tokens, wear};

type Line = PreviewLine<'static>;

const EARLIER: &[Line] = &[
    &[
        ("deploy@api-prod-01", Some(2), true),
        (":~/app$ ", None, false),
        ("tail -f log/worker.log", None, false),
    ],
    &[("21:37:58 job 4412 done in 1.2 s", None, false)],
    &[("21:38:02 job 4413 done in 0.9 s", None, false)],
    &[("21:38:05 job 4414 started", None, false)],
];

const AFTER: &[Line] = &[&[
    ("deploy@api-prod-01", Some(2), true),
    (":~/app$ ", None, false),
]];

const EDITING: &[Line] = &[
    &[("  12 server {", None, false)],
    &[("  13     listen 443 ssl;", None, false)],
    &[("  14     server_name api.example.com;", None, false)],
    &[("  15     root /srv/api/public;", None, false)],
    &[("-- VISUAL LINE --", None, true)],
];

/// What the editor would copy: the server block it has selected.
const COPIED: &str = "server {
    listen 443 ssl;
    server_name api.example.com;
    root /srv/api/public;
    location / {
        try_files $uri $uri/ =404;
    }
}
";

const BUILD: &[Line] = &[
    &[
        ("deploy@build-01", Some(2), true),
        (":~/site$ ", None, false),
        ("npm run build", None, false),
    ],
    &[("Compiling 214 modules", None, false)],
    &[("[######################            ] 64 %", Some(4), false)],
];

/// Every activity mark with its words: rings for what is still going
/// on, dots for what happened.
fn marks() -> Element<'static, Message> {
    let line = |all: Vec<Activity>| -> Element<'static, Message> {
        row(all.into_iter().map(|a| {
            row![activity(a), typography::small(a.words())]
                .spacing(tokens::space::SM)
                .align_y(alignment::Vertical::Center)
                .into()
        }))
        .spacing(tokens::space::XL)
        .into()
    };
    column![
        typography::caption("Still going"),
        line(vec![
            Activity::Running(None),
            Activity::Running(Some(Progress::Value(64))),
            Activity::Running(Some(Progress::Paused(20))),
            Activity::Running(Some(Progress::Error(Some(80)))),
        ]),
        typography::caption("Happened"),
        line(vec![
            Activity::Waiting,
            Activity::Failed(2),
            Activity::Rang,
            Activity::Done,
            Activity::NewOutput,
        ]),
    ]
    .spacing(tokens::space::MD)
    .into()
}

/// A title bar's tabs: the one in front, then tabs out of sight, each
/// with what its session did, and some with a program's progress.
fn tabs() -> Element<'static, Message> {
    let tab = |name: &'static str, glyph: Glyph, front: bool| {
        ChromeTab::new(name, Message::Noop)
            .icon(glyph)
            .session()
            .active(front)
            .on_close(Message::Noop)
    };
    let ubuntu = || Glyph::Os(OsMark::Ubuntu);
    let debian = || Glyph::Os(OsMark::Debian);
    let width = Some(tokens::layout::CHROME_TAB_MIN);
    let strip = row![
        tab("api-prod-01", ubuntu(), true).view(width),
        tab("build-01", debian(), false)
            .activity(Some(Activity::Running(Some(Progress::Value(64)))))
            .view(width),
        tab("db-primary", debian(), false)
            .activity(Some(Activity::Waiting))
            .view(width),
        tab("deploy", ubuntu(), false)
            .activity(Some(Activity::Failed(1)))
            .view(width),
        tab("staging", ubuntu(), false)
            .activity(Some(Activity::Done))
            .view(width),
        tab("bastion", debian(), false)
            .activity(Some(Activity::Running(None)))
            .view(width),
    ]
    .spacing(tokens::space::XS)
    .align_y(alignment::Vertical::Center);
    container(strip)
        .padding([0.0, tokens::space::MD])
        .height(tokens::layout::CHROME_HEIGHT)
        .width(Length::Fill)
        .center_y(tokens::layout::CHROME_HEIGHT)
        .class(Box_::Chrome)
        .into()
}

/// Each kind of progress with its words.
fn progress() -> Element<'static, Message> {
    let all = [
        Progress::Value(45),
        Progress::Busy,
        Progress::Paused(20),
        Progress::Error(Some(80)),
    ];
    column(all.into_iter().map(|p| {
        row![
            container(progress_line(p)).width(metrics::NARROW_DEMO_WIDTH),
            typography::small(p.words()),
        ]
        .spacing(tokens::space::LG)
        .align_y(alignment::Vertical::Center)
        .into()
    }))
    .spacing(tokens::space::LG)
    .into()
}

fn lines(theme: &Theme, l: &'static [Line]) -> Element<'static, Message> {
    terminal_lines(theme, l)
}

/// The way to api-prod-01 through bastion, each hop where `hops` says.
fn way(hops: [Hop; 3]) -> Element<'static, Message> {
    let stop = |glyph: Glyph, tone, label: &str, hop| Stop {
        glyph,
        tone,
        label: label.into(),
        hop,
    };
    route_line(vec![
        stop(
            Icon::ThisComputer.into(),
            Tone::Accent,
            "This computer",
            hops[0],
        ),
        stop(Glyph::Os(OsMark::Debian), Tone::Neutral, "bastion", hops[1]),
        stop(
            Glyph::Os(OsMark::Ubuntu),
            Tone::Neutral,
            "api-prod-01",
            hops[2],
        ),
    ])
}

/// A pane whose connection is away: its terminal as it was, and its foot.
fn pane(theme: &Theme, foot: Element<'static, Message>, tall: bool) -> Element<'static, Message> {
    let term = wear(
        theme.in_terminal(&theme.terminal),
        terminal_flow(theme, vec![lines(theme, EARLIER)]),
    );
    let body = column![container(term).height(Length::Fill), foot];
    let frame = container(pane_frame(body, true));
    if tall {
        frame.height(metrics::TERMINAL_SAMPLE_HEIGHT).into()
    } else {
        frame.height(tokens::layout::SESSION_FOOT).into()
    }
}

fn btn(b: Button<'static, Message>) -> Element<'static, Message> {
    b.size(Size::Md).on_press(Message::Noop).into()
}

/// The foot in each state, the way drawn where it matters.
fn bars(theme: &Theme) -> Element<'static, Message> {
    use Hop::{Ahead, Failed, Now, Reached};
    let stop = || vec![btn(Button::ghost("Stop"))];
    let reconnect = || vec![btn(Button::secondary("Reconnect").icon(Icon::Connect))];
    let password = row![
        TextField::new("Password", "")
            .secure(true)
            .on_input(|_| Message::Noop),
        check("Remember", false, |_| Message::Noop),
    ]
    .spacing(tokens::space::MD)
    .align_y(alignment::Vertical::Center);
    let feet = [
        session_bar(way([Reached, Reached, Now]), "Reconnecting…", None, stop()),
        session_bar(
            way([Ahead, Ahead, Ahead]),
            "No network. Reconnecting when it's back",
            None,
            stop(),
        ),
        session_bar(
            way([Reached, Reached, Reached]),
            "Enter the password to reconnect.",
            Some(password.into()),
            vec![
                btn(Button::primary("Reconnect")),
                btn(Button::ghost("Stop")),
            ],
        ),
        session_bar(
            way([Reached, Reached, Failed]),
            "Couldn't reconnect for 15 minutes.",
            None,
            reconnect(),
        ),
        session_bar(
            way([Reached, Reached, Failed]),
            "api-prod-01 refused the sign-in.",
            None,
            reconnect(),
        ),
        session_bar(
            quiet_tile(Glyph::Os(OsMark::Ubuntu), TileSize::Xs),
            "Session ended (exit code 0)",
            None,
            reconnect(),
        ),
    ];
    column(feet.into_iter().map(|f| pane(theme, f, false)))
        .spacing(tokens::space::MD)
        .into()
}

/// The terminal after a reconnect: the old output, the divider, the new
/// shell.
fn reconnected(theme: &Theme) -> Element<'static, Message> {
    let inner = theme.in_terminal(&theme.terminal);
    let divider = container(wear(
        inner.clone(),
        session_divider("Reconnected · after 3 min 10 s"),
    ))
    .padding([tokens::space::SM, tokens::space::LG]);
    let term = wear(
        inner,
        terminal_flow(
            theme,
            vec![lines(theme, EARLIER), divider.into(), lines(theme, AFTER)],
        ),
    );
    container(pane_frame(term, true))
        .height(metrics::TERMINAL_SAMPLE_HEIGHT)
        .into()
}

const LINKED: &[Line] = &[
    &[
        ("deploy@api-prod-01", Some(2), true),
        (":~/app$ ", None, false),
        ("tail -n 2 log/deploy.log", None, false),
    ],
    &[(
        "21:40:12 release notes: https://tero.dev/releases/0.3",
        None,
        false,
    )],
    &[("21:40:13 wrote /var/log/deploy/2026-12-21.log", None, false)],
];

/// ⌘ held over a link: it is underlined and the terminal's corner says
/// where it goes, for an address and for a path on the server.
fn links(theme: &Theme) -> Element<'static, Message> {
    let one = |icon, words: &'static str| {
        let term = wear(
            theme.in_terminal(&theme.terminal),
            terminal_flow(theme, vec![lines(theme, LINKED)]),
        );
        // The top right: where a terminal's text least often is, and
        // away from the prompt at its foot.
        let over = container(link_hint(icon, words))
            .padding(tokens::space::SM)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(alignment::Horizontal::Right)
            .align_y(alignment::Vertical::Top);
        container(pane_frame(stack![term, over], true)).height(metrics::TERMINAL_SAMPLE_HEIGHT)
    };
    column![
        one(Icon::Globe, "Opens https://tero.dev/releases/0.3"),
        one(
            Icon::Folder,
            "Opens /var/log/deploy/2026-12-21.log in Files"
        ),
    ]
    .spacing(tokens::space::LG)
    .into()
}

/// A live editor asking to copy, the question over its last lines.
fn asks_to_copy(theme: &Theme) -> Element<'static, Message> {
    let term = wear(
        theme.in_terminal(&theme.terminal),
        terminal_flow(theme, vec![lines(theme, EDITING)]),
    );
    let question = session_question(
        "web-1 wants to copy 2.1 KB to your clipboard.",
        Some(glimpse(COPIED, 3, 48)),
        vec![
            Button::primary("Allow")
                .size(Size::Md)
                .on_press(Message::Noop)
                .into(),
            Button::secondary("Always allow for this host")
                .size(Size::Md)
                .on_press(Message::Noop)
                .into(),
            Button::ghost("Don't allow")
                .size(Size::Md)
                .on_press(Message::Noop)
                .into(),
        ],
    );
    let over = container(question)
        .padding(tokens::space::MD)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(alignment::Horizontal::Right)
        .align_y(alignment::Vertical::Bottom);
    container(pane_frame(stack![term, over], true))
        .height(metrics::TERMINAL_SAMPLE_HEIGHT)
        .into()
}

/// The pane in front with a program's progress along its top.
fn pane_progress(theme: &Theme) -> Element<'static, Message> {
    let term = wear(
        theme.in_terminal(&theme.terminal),
        terminal_flow(theme, vec![lines(theme, BUILD)]),
    );
    let line = container(progress_line(Progress::Value(64)))
        .padding([0.0, tokens::radius::LG])
        .width(Length::Fill);
    container(pane_frame(stack![term, line], true))
        .height(metrics::TERMINAL_SAMPLE_HEIGHT)
        .into()
}

/// Settings › General: reconnecting and notifications for every host,
/// and the note when the system has notifications off for Tero.
fn settings() -> Element<'static, Message> {
    let on = || switch(true, |_| Message::Noop);
    let sessions = settings_group(
        "Sessions",
        [setting_row(
            "Reconnect dropped connections by themselves",
            Some("Tries for 15 minutes, then stops. A host can say otherwise."),
            on(),
        )],
    );
    let notify = settings_group(
        "Notify me when",
        [
            marked_setting_row(
                activity(Activity::Done),
                "A long command ends",
                Some("After 10 seconds or more."),
                on(),
            ),
            marked_setting_row(
                activity(Activity::Waiting),
                "A command is waiting for me",
                None,
                on(),
            ),
            marked_setting_row(
                activity(Activity::Rang),
                "A program rings the bell, or sends a notification",
                None,
                on(),
            ),
        ],
    );
    let off = settings_group(
        "Notify me when",
        [setting_row(
            "Notifications are off for Tero in System Settings",
            None,
            Button::secondary("Open System Settings").on_press(Message::Noop),
        )],
    );
    column![
        sessions,
        notify,
        typography::caption("When the system has them off"),
        off
    ]
    .spacing(tokens::form::GROUP_GAP)
    .into()
}

#[derive(Clone, Copy, PartialEq)]
enum Copying {
    Ask,
    Allow,
    Never,
}

impl std::fmt::Display for Copying {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Copying::Ask => "Ask",
            Copying::Allow => "Allow",
            Copying::Never => "Never",
        })
    }
}

/// The host editor's new rows.
fn host_editor() -> Element<'static, Message> {
    let connection = form_section(
        Some("Connection"),
        form_setting(
            "Reconnect by itself",
            Some("As in Settings until you change it."),
            switch(true, |_| Message::Noop),
        ),
    );
    let terminal = form_section(
        Some("Terminal"),
        column![
            form_setting(
                "Notifications",
                Some("As in Settings until you change it."),
                switch(true, |_| Message::Noop),
            ),
            form_setting(
                "Copy from programs",
                Some("Programs here may put text on your clipboard. They can never read it."),
                container(select(
                    vec![Copying::Ask, Copying::Allow, Copying::Never],
                    Some(Copying::Ask),
                    |_| Message::Noop,
                ))
                .width(tokens::field::SHORT),
            ),
        ]
        .spacing(tokens::form::FIELD_GAP),
    );
    container(column![connection, terminal].spacing(tokens::form::SECTION_GAP))
        .width(tokens::layout::SIDE_PANE_WIDTH)
        .into()
}

/// The look editor's Highlight words section, and its preview.
fn highlights(theme: &Theme) -> Element<'static, Message> {
    let words = [
        ("error", Hue::Red),
        ("failed", Hue::Red),
        ("connection refused", Hue::Red),
        ("warning", Hue::Yellow),
    ];
    let add = row![
        TextField::new("Add a word", "").on_input(|_| Message::Noop),
        Button::ghost("Add errors and warnings").on_press(Message::Noop),
    ]
    .spacing(tokens::space::SM)
    .align_y(alignment::Vertical::Center);
    let editor = column![
        highlight_list(
            &theme.terminal,
            words.map(|(w, h)| (w.to_owned(), h)),
            |_, _| Message::Noop,
            |_| Message::Noop
        ),
        add,
        typography::small("Whole words, any case, in the scheme's own colours."),
    ]
    .spacing(tokens::form::FIELD_GAP);
    const SAMPLE: &[Line] = &[
        &[
            ("deploy@api-prod-01", Some(2), true),
            (":~/app$ ", None, false),
            ("systemctl status api", None, false),
        ],
        &[
            ("Dec 21 21:40:02 api[2231]: ", None, false),
            ("warning", Some(3), false),
            (": pool at 90 %", None, false),
        ],
        &[
            ("Dec 21 21:40:05 api[2231]: ", None, false),
            ("error", Some(1), false),
            (": ", None, false),
            ("connection refused", Some(1), false),
            (" by 10.0.4.20:5432", None, false),
        ],
        &[
            ("Dec 21 21:40:05 systemd[1]: api.service: ", None, false),
            ("failed", Some(1), false),
            (" with result 'exit-code'.", None, false),
        ],
    ];
    column![
        settings_group(
            "Highlight words",
            [container(editor).padding(tokens::inset::SETTING_ROW).into()]
        ),
        container(terminal_preview(theme, SAMPLE)).height(metrics::TERMINAL_SAMPLE_HEIGHT),
    ]
    .spacing(tokens::space::LG)
    .into()
}

pub fn page(theme: &Theme) -> Element<'static, Message> {
    column![
        demo("Activity", marks()),
        demo("Tabs out of sight", tabs()),
        demo("Progress a program reports", progress()),
        demo("The pane in front, with progress", pane_progress(theme)),
        demo(
            "Connection lost",
            pane(
                theme,
                session_bar(
                    way([Hop::Reached, Hop::Reached, Hop::Failed]),
                    "Connection lost. Reconnecting in 8 s",
                    None,
                    vec![
                        btn(Button::secondary("Reconnect now")),
                        btn(Button::ghost("Stop"))
                    ],
                ),
                true
            )
        ),
        demo("The foot of a pane that isn't live", bars(theme)),
        demo("After a reconnect", reconnected(theme)),
        demo("A program asks to copy", asks_to_copy(theme)),
        demo("Settings", settings()),
        demo("Host editor", host_editor()),
        demo("Highlight words", highlights(theme)),
        demo("Where a link goes", links(theme)),
        space().height(tokens::space::XL),
    ]
    .spacing(tokens::space::XL)
    .into()
}

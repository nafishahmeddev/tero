//! Staying connected: what a tab out of sight says, a program's progress,
//! the line under a terminal while its connection is away, the divider a
//! reconnect leaves, and a question a program raises.
use super::demo;
use crate::Message;
use crate::metrics;
use iced::widget::{column, container, row, space, stack};
use iced::{Length, alignment};
use tero_ui::components::{
    Activity, Button, ChromeTab, Presence, PreviewLine, Progress, Size, TextField, activity, check,
    form_section, form_setting, pane_frame, progress_line, segmented, select, session_bar,
    session_divider, session_question, setting_row, settings_group, switch, tag_input,
    terminal_flow, terminal_lines, terminal_preview, typography,
};
use tero_ui::style::container::Class as Box_;
use tero_ui::{Element, Glyph, Icon, OsMark, Theme, tokens, wear};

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

const BUILD: &[Line] = &[
    &[
        ("deploy@build-01", Some(2), true),
        (":~/site$ ", None, false),
        ("npm run build", None, false),
    ],
    &[("Compiling 214 modules", None, false)],
    &[("[######################            ] 64 %", Some(4), false)],
];

/// Every activity mark with its words.
fn marks() -> Element<'static, Message> {
    let all = [
        Activity::Waiting,
        Activity::Failed(2),
        Activity::Rang,
        Activity::Done,
        Activity::NewOutput,
        Activity::Running,
    ];
    row(all.into_iter().map(|a| {
        row![activity(a), typography::small(a.words())]
            .spacing(tokens::space::SM)
            .align_y(alignment::Vertical::Center)
            .into()
    }))
    .spacing(tokens::space::XL)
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
            .activity(Some(Activity::Running))
            .progress(Some(Progress::Value(64)))
            .view(width),
        tab("db-primary", debian(), false)
            .activity(Some(Activity::Waiting))
            .view(width),
        tab("deploy", ubuntu(), false)
            .activity(Some(Activity::Failed(1)))
            .progress(Some(Progress::Error(Some(80))))
            .view(width),
        tab("staging", ubuntu(), false)
            .activity(Some(Activity::Done))
            .view(width),
        tab("bastion", debian(), false)
            .activity(Some(Activity::NewOutput))
            .progress(Some(Progress::Busy))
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

/// A pane: its terminal, and under it the line it has while its
/// connection is away.
fn pane(theme: &Theme, bar: Element<'static, Message>) -> Element<'static, Message> {
    let term = wear(
        theme.in_terminal(&theme.terminal),
        terminal_flow(theme, vec![lines(theme, EARLIER)]),
    );
    column![
        container(pane_frame(term, true)).height(metrics::TERMINAL_SAMPLE_HEIGHT),
        bar
    ]
    .spacing(tokens::space::SM)
    .into()
}

fn now_and_stop() -> Vec<Element<'static, Message>> {
    vec![
        Button::secondary("Reconnect now")
            .size(Size::Md)
            .on_press(Message::Noop)
            .into(),
        Button::ghost("Stop")
            .size(Size::Md)
            .on_press(Message::Noop)
            .into(),
    ]
}

/// The line under a terminal, in each state.
fn bars() -> Element<'static, Message> {
    let stop = || -> Vec<Element<'static, Message>> {
        vec![
            Button::ghost("Stop")
                .size(Size::Md)
                .on_press(Message::Noop)
                .into(),
        ]
    };
    let reconnect = || -> Vec<Element<'static, Message>> {
        vec![
            Button::secondary("Reconnect")
                .size(Size::Md)
                .icon(Icon::Connect)
                .on_press(Message::Noop)
                .into(),
        ]
    };
    let password = row![
        TextField::new("Password", "")
            .secure(true)
            .on_input(|_| Message::Noop),
        check("Remember", false, |_| Message::Noop),
    ]
    .spacing(tokens::space::MD)
    .align_y(alignment::Vertical::Center);
    let ask: Vec<Element<'static, Message>> = vec![
        Button::primary("Reconnect")
            .size(Size::Md)
            .on_press(Message::Noop)
            .into(),
        Button::ghost("Stop")
            .size(Size::Md)
            .on_press(Message::Noop)
            .into(),
    ];
    column![
        session_bar(Presence::Working, "Reconnecting…", None, stop()),
        session_bar(
            Presence::Working,
            "No network. Reconnecting when it's back",
            None,
            stop()
        ),
        session_bar(
            Presence::NeedsYou,
            "Enter the password to reconnect.",
            Some(password.into()),
            ask
        ),
        session_bar(
            Presence::Failed,
            "Couldn't reconnect for 15 minutes.",
            None,
            reconnect()
        ),
        session_bar(
            Presence::Failed,
            "The server refused the sign-in.",
            None,
            reconnect()
        ),
        session_bar(
            Presence::Idle,
            "Session ended (exit code 0)",
            None,
            reconnect()
        ),
    ]
    .spacing(tokens::space::LG)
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

/// A live editor asking to copy, the question over its last lines.
fn asks_to_copy(theme: &Theme) -> Element<'static, Message> {
    let term = wear(
        theme.in_terminal(&theme.terminal),
        terminal_flow(theme, vec![lines(theme, EDITING)]),
    );
    let question = session_question(
        "web-1 wants to copy 2.1 KB to your clipboard.",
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
            setting_row(
                "A long command ends",
                Some("After 10 seconds or more."),
                on(),
            ),
            setting_row("A command is waiting for me", None, on()),
            setting_row("A program rings the bell", None, on()),
            setting_row("A program sends a notification", None, on()),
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

#[derive(Clone, Copy, PartialEq)]
enum Hue {
    Red,
    Yellow,
    Green,
    Blue,
}

const WORDS: [&str; 4] = ["error", "failed", "warning", "connection refused"];

/// The look editor's Highlight words section, and its preview.
fn highlights(theme: &Theme) -> Element<'static, Message> {
    let words: &'static [String] = Box::leak(WORDS.map(String::from).to_vec().into_boxed_slice());
    let tone = |w: &str| {
        if w.starts_with("warn") {
            tero_ui::Tone::Warning
        } else {
            tero_ui::Tone::Danger
        }
    };
    let editor = column![
        row![
            segmented(
                &[
                    (Hue::Red, "Red"),
                    (Hue::Yellow, "Yellow"),
                    (Hue::Green, "Green"),
                    (Hue::Blue, "Blue")
                ],
                Hue::Red,
                |_| Message::Noop,
            ),
            space::horizontal(),
            Button::ghost("Add errors and warnings").on_press(Message::Noop),
        ]
        .align_y(alignment::Vertical::Center),
        tag_input(
            words,
            "",
            tone,
            |_| Message::Noop,
            Message::Noop,
            |_| Message::Noop
        ),
        typography::small("Whole words, any case. The colours are the scheme's own."),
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
                    Presence::Working,
                    "Connection lost. Reconnecting in 8 s",
                    None,
                    now_and_stop()
                )
            )
        ),
        demo("The line under a terminal", bars()),
        demo("After a reconnect", reconnected(theme)),
        demo("A program asks to copy", asks_to_copy(theme)),
        demo("Settings", settings()),
        demo("Host editor", host_editor()),
        demo("Highlight words", highlights(theme)),
        space().height(tokens::space::XL),
    ]
    .spacing(tokens::space::XL)
    .into()
}

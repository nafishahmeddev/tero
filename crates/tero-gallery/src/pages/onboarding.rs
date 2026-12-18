//! First run, on mock data: the parts (step track, strength meter,
//! password field, notice, choice rows) and every step in each of its
//! states. `--onboarding-sheet` draws the same states as whole windows.
use crate::Message;
use iced::widget::{column, container, row, space};
use tero_ui::components::firstrun::{self, Step};
use tero_ui::components::onboarding::{
    BringHosts, CreateSafe, Found, LookAndFeel, Meter, Ready, STEPS, Welcome,
};
use tero_ui::components::{
    TextField, ThemeSwatch, choice_row, notice, segment_meter, segmented, stepper, swatch_grid,
    typography,
};
use tero_ui::theme::{TerminalStyle, schemes};
use tero_ui::{Element, Glyph, Icon, Theme, Tone, fonts, tokens};

/// Every meter level, as the app words it.
pub const METERS: [(usize, Tone, &str); 6] = [
    (0, Tone::Neutral, "12 characters at least"),
    (1, Tone::Danger, "Too short: 3 more characters"),
    (1, Tone::Danger, "Too easy to guess"),
    (2, Tone::Warning, "Fair: longer is stronger"),
    (3, Tone::Success, "Good"),
    (4, Tone::Success, "Strong"),
];

/// The safe step in one state.
struct SafeState {
    password: &'static str,
    again: &'static str,
    shown: bool,
    caps_lock: bool,
    meter: (usize, Tone, &'static str),
    understood: bool,
    busy: bool,
    error: Option<&'static str>,
}

fn safe_step(s: SafeState) -> Step<'static, Message> {
    let mismatch = !s.again.is_empty() && s.again != s.password;
    let ready = s.meter.0 >= 2 && !s.again.is_empty() && !mismatch && s.understood;
    CreateSafe {
        name: "Personal",
        name_error: None,
        password: s.password,
        again: s.again,
        shown: s.shown,
        caps_lock: s.caps_lock,
        meter: Meter {
            lit: s.meter.0,
            tone: s.meter.1,
            words: s.meter.2.into(),
        },
        mismatch,
        remember: true,
        understood: s.understood,
        busy: s.busy,
        error: s.error,
        on_name: Box::new(|_| Message::Noop),
        on_password: Box::new(|_| Message::Noop),
        on_again: Box::new(|_| Message::Noop),
        on_show: Box::new(|_| Message::Noop),
        on_remember: Box::new(|_| Message::Noop),
        on_understood: Box::new(|_| Message::Noop),
        on_back: Message::Noop,
        on_create: (ready && !s.busy).then_some(Message::Noop),
    }
    .into()
}

fn found(
    glyph: impl Into<Glyph>,
    title: &'static str,
    detail: &'static str,
    checked: bool,
) -> Found<'static> {
    Found {
        glyph: glyph.into(),
        title,
        detail: detail.into(),
        checked,
    }
}

fn hosts_step(empty: bool) -> Step<'static, Message> {
    let (hosts, keys) = if empty {
        (Vec::new(), Vec::new())
    } else {
        (
            vec![
                found(Icon::Host, "web-1", "deploy@10.0.1.21:22", true),
                found(Icon::Host, "web-2", "deploy@10.0.1.22:22", true),
                found(Icon::Host, "db-primary", "postgres@10.0.2.10:22", true),
                found(
                    Icon::Host,
                    "staging",
                    "ubuntu@staging.example.com:2222",
                    true,
                ),
                found(Icon::Host, "old-ci", "ci@192.168.4.7:22", false),
            ],
            vec![
                found(Icon::Key, "id_ed25519", "ED25519 · ~/.ssh/id_ed25519", true),
                found(Icon::Key, "work_rsa", "RSA 4096 · ~/.ssh/work_rsa", true),
            ],
        )
    };
    BringHosts {
        hosts,
        keys,
        on_host: Box::new(|_, _| Message::Noop),
        on_key: Box::new(|_, _| Message::Noop),
        on_all_hosts: Box::new(|_| Message::Noop),
        on_all_keys: Box::new(|_| Message::Noop),
        add_label: "Add 4 hosts and 2 keys".into(),
        on_add: Some(Message::Noop),
        on_skip: Message::Noop,
    }
    .into()
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Look {
    System,
    Light,
    Dark,
}

fn look_step(theme: &Theme) -> Step<'static, Message> {
    let family = fonts::BUNDLED_MONO[0];
    let sample = |colors| TerminalStyle {
        size: tokens::text::SWATCH_SAMPLE,
        font: fonts::mono(family),
        bold: fonts::mono_bold(family),
        ..TerminalStyle::new(colors)
    };
    let mut cards: Vec<Element<'static, Message>> = vec![
        ThemeSwatch::new("Match app", sample(theme.terminal))
            .selected(true)
            .on_press(Message::Noop)
            .into(),
    ];
    cards.extend(schemes::ALL.iter().take(5).map(|s| {
        ThemeSwatch::new(s.name, sample(s.colors))
            .on_press(Message::Noop)
            .into()
    }));
    LookAndFeel {
        theme: segmented(
            &[
                (Look::System, "System"),
                (Look::Light, "Light"),
                (Look::Dark, "Dark"),
            ],
            Look::System,
            |_| Message::Noop,
        ),
        schemes: swatch_grid(cards, 3),
        size: stepper("13 pt".into(), Some(Message::Noop), Some(Message::Noop)),
        on_continue: Message::Noop,
    }
    .into()
}

fn ready_step() -> Step<'static, Message> {
    Ready {
        shortcuts: vec![
            (vec!["⌘", "T"], "New tab"),
            (vec!["⌘", "L"], "Local terminal"),
            (vec!["⌘", "D"], "Split right"),
            (vec!["⌘", ","], "Settings"),
        ],
        on_open: Message::Noop,
    }
    .into()
}

/// Every step in each state worth seeing, named for the sheet.
pub fn steps(theme: &Theme) -> Vec<(&'static str, Step<'static, Message>)> {
    let base = SafeState {
        password: "",
        again: "",
        shown: false,
        caps_lock: false,
        meter: METERS[0],
        understood: false,
        busy: false,
        error: None,
    };
    vec![
        (
            "1-welcome",
            Welcome {
                on_start: Message::Noop,
            }
            .into(),
        ),
        ("2-safe", safe_step(SafeState { ..base })),
        (
            "3-safe-short",
            safe_step(SafeState {
                password: "harbour9",
                caps_lock: true,
                meter: METERS[1],
                ..base
            }),
        ),
        (
            "4-safe-mismatch",
            safe_step(SafeState {
                password: "harbourlights",
                again: "harbourlight",
                meter: METERS[3],
                ..base
            }),
        ),
        (
            "5-safe-ready",
            safe_step(SafeState {
                password: "quiet harbour lights 42",
                again: "quiet harbour lights 42",
                shown: true,
                meter: METERS[5],
                understood: true,
                ..base
            }),
        ),
        (
            "6-safe-busy",
            safe_step(SafeState {
                password: "quiet harbour lights 42",
                again: "quiet harbour lights 42",
                meter: METERS[5],
                understood: true,
                busy: true,
                ..base
            }),
        ),
        ("7-hosts", hosts_step(false)),
        ("8-hosts-none", hosts_step(true)),
        ("9-look", look_step(theme)),
        ("10-ready", ready_step()),
    ]
}

fn section<'a>(title: &'a str, body: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    column![typography::heading(title), body.into()]
        .spacing(tokens::space::MD)
        .into()
}

pub fn page(theme: &Theme) -> Element<'static, Message> {
    let tracks = column((0..3).map(|i| {
        container(firstrun::progress(&STEPS, firstrun::Stage::At(i)))
            .width(tokens::layout::MODAL_WIDTH)
            .into()
    }))
    .spacing(tokens::space::LG);
    let meters = column(METERS.iter().map(|m| {
        container(segment_meter(m.0, 4, m.1, m.2))
            .width(tokens::layout::MODAL_WIDTH)
            .into()
    }))
    .spacing(tokens::space::MD);
    let fields = row![
        TextField::new("Password", "harbour9")
            .label("Hidden")
            .icon(Icon::Key)
            .reveal(false, |_| Message::Noop)
            .on_input(|_| Message::Noop),
        TextField::new("Password", "harbour9")
            .label("Shown, Caps Lock on")
            .icon(Icon::Key)
            .reveal(true, |_| Message::Noop)
            .note(Some("Caps Lock is on"))
            .on_input(|_| Message::Noop),
    ]
    .spacing(tokens::space::XL)
    .width(tokens::layout::MODAL_WIDE_WIDTH);
    let notes = column![
        notice(
            Tone::Warning,
            Icon::Warning,
            "Tero can’t recover a forgotten password. Keep it somewhere safe.",
            None,
        ),
        notice(
            Tone::Danger,
            Icon::Error,
            "The keychain refused to store the safe’s key.",
            None,
        ),
    ]
    .spacing(tokens::space::MD)
    .width(tokens::layout::MODAL_WIDTH);
    let choices = container(column![
        choice_row(true, Icon::Host, "web-1", "deploy@10.0.1.21:22", |_| {
            Message::Noop
        }),
        choice_row(
            false,
            Icon::Key,
            "work_rsa",
            "RSA 4096 · ~/.ssh/work_rsa",
            |_| { Message::Noop }
        ),
    ])
    .width(tokens::layout::MODAL_WIDTH);
    let mut cards = column![].spacing(tokens::space::XL);
    for (name, step) in steps(theme) {
        cards = cards.push(
            column![
                typography::caption(name),
                firstrun::scene::scene(
                    step.scene,
                    tokens::firstrun::SCENE_W,
                    tokens::firstrun::SCENE_H,
                ),
            ]
            .spacing(tokens::space::SM),
        );
    }
    column![
        section("Step track", tracks),
        section("Password strength", meters),
        section("Password field", fields),
        section("Notice", notes),
        section("Choice rows", choices),
        section("Every scene", cards),
        space::vertical().height(tokens::space::XL),
    ]
    .spacing(tokens::space::XXL)
    .into()
}

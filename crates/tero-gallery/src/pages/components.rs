use super::{demo, hstack, labelled};
use crate::metrics;
use crate::{Gallery, Message};
use iced::widget::{column, container, grid, progress_bar, row, space, tooltip::Position};
use iced::{Length, alignment};
use tero_ui::components::library::Item;
use tero_ui::components::{
    AvatarSize, Button, Direction, FileColumns, FileKind, FileRow, FindBar, ListRow, MenuEntry,
    MenuItem, Presence, Size, Tab, TextField, Transfer, TransferState, avatar, badge, breadcrumbs,
    check, compact_setting_row, dialog, drag_ghost, empty_state, file_header, kbd, keycaps, menu,
    menu_button, nav_item, nav_section, pane_header, pill, reachable, search_field, section,
    segmented, select, setting_row, settings_group, status, stepper, switch, tab_bar, tip, toast,
    typography,
};
use tero_ui::drag::{self, Zone, Zones};
use tero_ui::style::{
    button::Class as Btn, container::Class as Box_, progress_bar::Class as Bar,
    text::Class as TextClass,
};
use tero_ui::{Element, Glyph, Icon, OsMark, Tone, tokens};

pub fn buttons<'a>() -> Element<'a, Message> {
    column![
        demo(
            "VARIANTS",
            hstack(vec![
                labelled(
                    Button::primary("Connect")
                        .icon(Icon::Connect)
                        .on_press(Message::Noop),
                    "Primary"
                ),
                labelled(
                    Button::secondary("Edit host")
                        .icon(Icon::Edit)
                        .on_press(Message::Noop),
                    "Secondary"
                ),
                labelled(
                    Button::ghost("Duplicate")
                        .icon(Icon::Copy)
                        .on_press(Message::Noop),
                    "Ghost"
                ),
                labelled(
                    Button::danger("Delete")
                        .icon(Icon::Delete)
                        .on_press(Message::Noop),
                    "Danger"
                ),
                labelled(
                    Button::new("Suggest a fix", Btn::Soft(Tone::Accent))
                        .icon(Icon::Terminal)
                        .on_press(Message::Noop),
                    "Soft"
                ),
                labelled(
                    Button::new("Learn more", Btn::Link)
                        .trailing(Icon::NewTab)
                        .on_press(Message::Noop),
                    "Link"
                ),
            ])
        ),
        demo(
            "SIZES",
            hstack(vec![
                labelled(
                    Button::primary("Small")
                        .size(Size::Sm)
                        .on_press(Message::Noop),
                    "Sm · 28"
                ),
                labelled(Button::primary("Medium").on_press(Message::Noop), "Md · 34"),
                labelled(
                    Button::primary("Large")
                        .size(Size::Lg)
                        .on_press(Message::Noop),
                    "Lg · 40"
                ),
                labelled(
                    Button::secondary("New tunnel")
                        .size(Size::Lg)
                        .icon(Icon::Add)
                        .on_press(Message::Noop),
                    "With icon"
                ),
            ])
        ),
        demo(
            "ICON BUTTONS & STATES",
            hstack(vec![
                labelled(
                    Button::icon_only(Icon::Settings).on_press(Message::Noop),
                    "Ghost icon"
                ),
                labelled(
                    Button::icon_only(Icon::Add)
                        .class(Btn::Secondary)
                        .on_press(Message::Noop),
                    "Secondary icon"
                ),
                labelled(
                    Button::icon_only(Icon::Run)
                        .class(Btn::Primary)
                        .on_press(Message::Noop),
                    "Primary icon"
                ),
                labelled(
                    Button::primary("Connecting…").icon(Icon::Spinner),
                    "Disabled primary"
                ),
                labelled(Button::secondary("Unavailable"), "Disabled secondary"),
            ])
        ),
        demo(
            "FULL WIDTH",
            column![
                Button::primary("Save host")
                    .fill()
                    .size(Size::Lg)
                    .on_press(Message::Noop),
                Button::secondary("Cancel")
                    .fill()
                    .size(Size::Lg)
                    .on_press(Message::Noop),
            ]
            .spacing(tokens::space::SM)
            .max_width(metrics::NARROW_DEMO_WIDTH)
        ),
    ]
    .spacing(tokens::space::XL)
    .into()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthKind {
    Agent,
    Key,
    Password,
}

impl std::fmt::Display for AuthKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            AuthKind::Agent => "SSH agent",
            AuthKind::Key => "Private key",
            AuthKind::Password => "Password",
        })
    }
}

pub fn inputs(g: &Gallery) -> Element<'_, Message> {
    let fields = grid(vec![
        TextField::new("my-server", &g.text)
            .label("Label")
            .icon(Icon::Host)
            .on_input(Message::Text)
            .help("Shown in the sidebar and tabs")
            .into(),
        TextField::new("10.0.0.1", "203.0.113.24")
            .label("Hostname")
            .icon(Icon::Globe)
            .mono()
            .on_input(|_| Message::Noop)
            .into(),
        TextField::new("Password", &g.password)
            .label("Password")
            .icon(Icon::Lock)
            .secure(true)
            .on_input(Message::Password)
            .into(),
        TextField::new("22", "2222x")
            .label("Port")
            .mono()
            .error(Some("Port must be a number between 1 and 65535"))
            .on_input(|_| Message::Noop)
            .into(),
    ])
    .columns(2)
    .spacing(tokens::space::XL)
    .height(Length::Shrink);

    column![
        demo("TEXT FIELDS", fields),
        demo(
            "SEARCH",
            container(search_field(
                "Search hosts, tags, IPs…",
                &g.search,
                Message::Search,
                Some(kbd(&["⌘", "K"]))
            ))
            .max_width(tokens::layout::READABLE_WIDTH)
        ),
        demo(
            "SETTINGS GROUP",
            container(settings_group(
                "TERMINAL",
                [
                    setting_row(
                        "Font size",
                        Some("JetBrains Mono, in points."),
                        stepper("13".into(), Some(Message::Noop), Some(Message::Noop)),
                    ),
                    setting_row(
                        "Copy on select",
                        Some("Selected text goes to the clipboard right away."),
                        switch(g.toggle, Message::Toggle),
                    ),
                ],
            ))
            .max_width(tokens::layout::SETTINGS_WIDTH)
        ),
        demo(
            "KEYBOARD FOCUS (TAB LANDS HERE; RETURN OR SPACE PRESSES)",
            row![
                reachable(
                    iced::widget::button(
                        container(
                            iced::widget::text("Connect")
                                .size(tokens::text::BODY)
                                .font(tero_ui::fonts::UI_MEDIUM)
                        )
                        .center_y(Length::Fill)
                    )
                    .padding(tokens::inset::FIELD)
                    .height(tokens::control::FIELD)
                    .class(tero_ui::style::button::Class::Primary)
                    .on_press(Message::Noop)
                )
                .shown_focused(),
                reachable(
                    iced::widget::toggler(true)
                        .on_toggle(|_| Message::Noop)
                        .size(tokens::size::SWITCH)
                )
                .radius(tokens::radius::FULL)
                .shown_focused(),
                Button::secondary("Cancel").on_press(Message::Noop),
            ]
            .spacing(tokens::space::MD)
            .align_y(iced::alignment::Vertical::Center)
        ),
        demo(
            "FIND IN A TERMINAL (RETURN: OLDER MATCH)",
            column![
                Element::from(FindBar {
                    id: "gallery-find",
                    query: "error",
                    missing: false,
                    on_input: Box::new(|_| Message::Noop),
                    on_older: Message::Noop,
                    on_newer: Message::Noop,
                    on_close: Message::Noop,
                    on_focus: Message::Noop,
                }),
                Element::from(FindBar {
                    id: "gallery-find-missing",
                    query: "timeout",
                    missing: true,
                    on_input: Box::new(|_| Message::Noop),
                    on_older: Message::Noop,
                    on_newer: Message::Noop,
                    on_close: Message::Noop,
                    on_focus: Message::Noop,
                }),
                Element::from(FindBar {
                    id: "gallery-find-empty",
                    query: "",
                    missing: false,
                    on_input: Box::new(|_| Message::Noop),
                    on_older: Message::Noop,
                    on_newer: Message::Noop,
                    on_close: Message::Noop,
                    on_focus: Message::Noop,
                }),
            ]
            .spacing(tokens::space::MD)
        ),
        demo(
            "SETTINGS IN A NARROW PANE (HOST EDITOR)",
            container(settings_group(
                "Text",
                [
                    compact_setting_row(
                        "Font",
                        Some("Same as Settings"),
                        select(
                            [AuthKind::Agent, AuthKind::Key, AuthKind::Password],
                            Some(AuthKind::Key),
                            |_| Message::Noop
                        )
                        .width(Length::Fill),
                    ),
                    compact_setting_row(
                        "Line height",
                        Some("Set for this host"),
                        stepper("130 %".into(), Some(Message::Noop), Some(Message::Noop)),
                    ),
                    compact_setting_row(
                        "Cursor",
                        Some("Same as Settings"),
                        segmented(
                            &[
                                (super::ViewMode::Grid, "Block"),
                                (super::ViewMode::List, "Bar")
                            ],
                            g.view,
                            Message::View
                        ),
                    ),
                ],
            ))
            .max_width(tokens::layout::SIDE_PANE_WIDTH)
        ),
        demo(
            "SELECTION",
            hstack(vec![
                labelled(switch(g.toggle, Message::Toggle), "Switch"),
                labelled(
                    check("Agent forwarding", g.check, Message::Check),
                    "Checkbox"
                ),
                labelled(
                    segmented(
                        &[
                            (super::ViewMode::Grid, "Grid"),
                            (super::ViewMode::List, "List")
                        ],
                        g.view,
                        Message::View
                    ),
                    "Segmented"
                ),
                labelled(
                    select(
                        [AuthKind::Agent, AuthKind::Key, AuthKind::Password],
                        Some(AuthKind::Key),
                        |_| Message::Noop
                    )
                    .width(tokens::field::SHORT),
                    "Select",
                ),
            ])
        ),
    ]
    .spacing(tokens::space::XL)
    .into()
}

pub fn badges<'a>() -> Element<'a, Message> {
    let tones = [
        Tone::Neutral,
        Tone::Accent,
        Tone::Success,
        Tone::Warning,
        Tone::Danger,
        Tone::Info,
    ];
    let names = ["neutral", "accent", "success", "warning", "danger", "info"];
    column![
        demo(
            "BADGES",
            hstack(
                tones
                    .iter()
                    .zip(names)
                    .map(|(t, n)| badge(n.to_uppercase(), *t))
                    .collect()
            )
        ),
        demo(
            "PILLS",
            hstack(vec![
                pill("production", Tone::Danger),
                pill("staging", Tone::Warning),
                pill("dev", Tone::Info),
                pill("db", Tone::Accent),
                pill("eu-west-1", Tone::Neutral)
            ])
        ),
        demo(
            "STATUS",
            hstack(vec![
                status("Connected", Tone::Success),
                status("Connecting", Tone::Warning),
                status("Failed", Tone::Danger),
                status("Idle", Tone::Neutral)
            ])
        ),
        demo(
            "AVATARS",
            hstack(vec![
                avatar(Icon::Host, Tone::Accent, AvatarSize::Sm),
                avatar(Icon::Cloud, Tone::Info, AvatarSize::Md),
                avatar(Icon::Drive, Tone::Success, AvatarSize::Md),
                avatar(Icon::Cpu, Tone::Warning, AvatarSize::Md),
                avatar(Icon::Key, Tone::Danger, AvatarSize::Lg),
            ])
        ),
        demo(
            "KEYBOARD",
            hstack(vec![
                labelled(kbd(&["⌘", "K"]), "Quick connect"),
                labelled(kbd(&["⌘", "T"]), "New tab"),
                labelled(kbd(&["⌘", "⇧", "D"]), "Split pane"),
                labelled(keycaps(&["⌘", "⇧", "D"]), "Keycaps (Settings)"),
                labelled(
                    menu_button(Icon::More, "More", |_| Message::Noop),
                    "Menu button"
                ),
            ])
        ),
    ]
    .spacing(tokens::space::XL)
    .into()
}

struct Sample {
    label: &'static str,
    address: &'static str,
    icon: Glyph,
    tone: Tone,
    status: Presence,
    /// The card's status line.
    line: &'static str,
}

const SAMPLES: [Sample; 6] = [
    Sample {
        label: "bastion",
        address: "ops@bastion.tero.dev",
        icon: Glyph::Os(OsMark::Debian),
        tone: Tone::Accent,
        status: Presence::Live,
        line: "Connected",
    },
    Sample {
        label: "api-prod-01",
        address: "deploy@10.0.4.12",
        icon: Glyph::Os(OsMark::Ubuntu),
        tone: Tone::Danger,
        status: Presence::Live,
        line: "Connected · 2 sessions",
    },
    Sample {
        label: "postgres-primary",
        address: "postgres@10.0.8.3",
        icon: Glyph::Os(OsMark::Rocky),
        tone: Tone::Success,
        status: Presence::Idle,
        line: "Used 3 h ago",
    },
    Sample {
        label: "staging-web",
        address: "ubuntu@staging.tero.dev:2222",
        icon: Glyph::Os(OsMark::Ubuntu),
        tone: Tone::Warning,
        status: Presence::Working,
        line: "Connecting…",
    },
    Sample {
        label: "gpu-box",
        address: "ml@gpu-box.example.com",
        icon: Glyph::Os(OsMark::Arch),
        tone: Tone::Info,
        status: Presence::Idle,
        line: "Not used yet",
    },
    Sample {
        label: "legacy-ftp",
        address: "admin@203.0.113.9",
        icon: Glyph::Plain(Icon::Host),
        tone: Tone::Neutral,
        status: Presence::Failed,
        line: "Couldn't connect",
    },
];

pub(crate) fn sample_hosts<'a>(selected: usize) -> Vec<Element<'a, Message>> {
    SAMPLES
        .iter()
        .enumerate()
        .map(|(i, h)| {
            Item::new(h.icon, h.tone, h.label, h.address)
                .presence(h.status)
                .status(h.line)
                .selected(i == selected)
                .on_select(Message::SelectHost(i))
                .on_open(Message::Noop)
                .on_go(Icon::Connect, "Connect", Message::Noop)
                .on_edit(Message::Noop)
                .card()
        })
        .collect()
}

pub fn cards(g: &Gallery) -> Element<'_, Message> {
    let files = column![
        ListRow::new(Icon::Folder, "deploy")
            .icon_class(TextClass::Tone(Tone::Accent))
            .subtitle("drwxr-xr-x · 12 items")
            .trailing(typography::small("Today 09:12"))
            .on_press(Message::Noop),
        ListRow::new(Icon::FileCode, "docker-compose.yml")
            .subtitle("-rw-r--r-- · 2.4 KB")
            .trailing(typography::small("Yesterday"))
            .selected(true)
            .on_press(Message::Noop),
        ListRow::new(Icon::File, ".env.production")
            .subtitle("-rw------- · 812 B")
            .trailing(badge("SECRET", Tone::Warning))
            .on_press(Message::Noop),
        ListRow::new(Icon::Key, "id_ed25519")
            .icon_class(TextClass::Tone(Tone::Success))
            .subtitle("ED25519 · SHA256:Zk3…q9A")
            .trailing(
                Button::icon_only(Icon::More)
                    .size(Size::Sm)
                    .on_press(Message::Noop)
            )
            .on_press(Message::Noop),
    ]
    .spacing(tokens::space::XXS);

    let picked = tero_ui::components::header_band(
        tero_ui::components::quick_connect(
            "gallery-picked",
            "Search hosts, or type user@address to connect",
            "",
            |_| Message::Noop,
            None,
            ("Connect", None),
        ),
        tero_ui::components::library::selection_bar(
            "3 hosts selected",
            vec![
                Button::secondary("Connect all")
                    .icon(Icon::Connect)
                    .size(Size::Sm)
                    .on_press(Message::Noop)
                    .into(),
                tero_ui::components::menu_picker(Icon::Group, "Move to group", |_| Message::Noop),
                Button::ghost("Delete…")
                    .icon(Icon::Delete)
                    .size(Size::Sm)
                    .on_press(Message::Noop)
                    .into(),
            ],
            Message::Noop,
        ),
    );

    column![
        demo(
            "SEVERAL HOSTS PICKED (⌘-CLICK, ⇧-CLICK): THE TOOLBAR BECOMES THE SELECTION BAR",
            picked
        ),
        demo(
            "HOST CARDS",
            grid(sample_hosts(g.selected_host))
                .fluid(340)
                .spacing(tokens::space::LG)
                .height(Length::Shrink)
        ),
        demo("LIST ROWS", files),
        demo(
            "SECTION",
            section(
                "Port forwarding",
                Some("Tunnels start automatically when this host connects."),
                Some(
                    Button::secondary("Add rule")
                        .size(Size::Sm)
                        .icon(Icon::Add)
                        .on_press(Message::Noop)
                        .into()
                ),
                container(typography::small("Section content goes here."))
                    .padding(tokens::space::LG)
                    .width(Length::Fill)
                    .class(Box_::Sunken),
            )
        ),
    ]
    .spacing(tokens::space::XL)
    .into()
}

pub fn navigation(g: &Gallery) -> Element<'_, Message> {
    let side = container(
        column![
            nav_section("WORKSPACE"),
            nav_item(Icon::Host, "Hosts", true, Message::Noop),
            nav_item(Icon::Key, "Keychain", false, Message::Noop),
            nav_item(Icon::Tunnel, "Tunnels", false, Message::Noop),
            nav_item(Icon::Snippet, "Snippets", false, Message::Noop),
            nav_item(Icon::History, "History", false, Message::Noop),
        ]
        .spacing(tokens::space::XXS),
    )
    .padding(tokens::space::MD)
    .width(tokens::layout::SIDEBAR_WIDTH)
    .class(Box_::Panel);
    let tabs = tab_bar(
        [
            Tab {
                label: "api-prod-01".into(),
                status: Presence::Live,
                active: true,
                on_select: Message::Noop,
                on_close: Some(Message::Noop),
            },
            Tab {
                label: "postgres-primary".into(),
                status: Presence::Live,
                active: false,
                on_select: Message::Noop,
                on_close: Some(Message::Noop),
            },
            Tab {
                label: "staging-web".into(),
                status: Presence::Working,
                active: false,
                on_select: Message::Noop,
                on_close: Some(Message::Noop),
            },
        ]
        .map(Element::from),
        Message::Noop,
        None,
        Some(
            Button::icon_only(Icon::SidePanel)
                .size(Size::Sm)
                .on_press(Message::Noop)
                .into(),
        ),
    );

    let pane = |title: &'static str, detail: &'static str, focused: bool| {
        let actions = vec![
            Button::icon_only(Icon::Maximize)
                .size(Size::Sm)
                .class(Btn::Ghost)
                .on_press(Message::Noop)
                .into(),
            Button::icon_only(Icon::Close)
                .size(Size::Sm)
                .class(Btn::Ghost)
                .on_press(Message::Noop)
                .into(),
        ];
        container(column![
            pane_header(
                tero_ui::OsMark::Ubuntu.into(),
                title,
                Some(detail.to_owned()),
                focused,
                actions,
            ),
            container(typography::mono("root@vm:~# "))
                .padding(tokens::space::MD)
                .height(tokens::layout::PANE_MIN_HEIGHT),
        ])
        .class(Box_::Pane { focused })
        .width(Length::Fill)
    };
    let split = row![
        pane("api-prod-01", "root@api:~", false),
        pane("bastion", "root@bastion:~", true),
    ]
    .spacing(tokens::space::SM);
    // Each pane wears its own scheme (a light and a dark one): its card,
    // header and frame never take the other pane's colours.
    let wear = |id: &str, el: Element<'static, Message>| -> Element<'static, Message> {
        match tero_ui::theme::schemes::find(id) {
            Some(s) => tero_ui::wear(g.theme.for_session(&s.colors), el),
            None => el,
        }
    };
    let mixed = row![
        wear(
            "kanagawa-lotus",
            pane("api-prod-01", "ssh, deploy", true).into()
        ),
        wear("tero-night", pane("bastion", "ssh, ops", false).into()),
    ]
    .spacing(tokens::space::SM);

    column![
        demo("SIDEBAR", row![side].spacing(tokens::space::XL)),
        demo(
            "A LOCKED SAFE",
            container(Element::from(tero_ui::components::Unlock {
                title: "Work",
                password: "secret",
                remember: true,
                busy: false,
                error: Some("That password doesn’t open this safe."),
                on_input: Box::new(|_| Message::Noop),
                on_remember: Box::new(|_| Message::Noop),
                on_submit: Message::Noop,
            }))
            .height(metrics::LOCKED_DEMO_HEIGHT)
            .class(Box_::Sunken)
            .width(Length::Fill)
        ),
        demo("SPLIT PANES", split),
        demo("SPLIT PANES, EACH IN ITS OWN SCHEME", mixed),
        demo(
            "SESSION TABS",
            container(tabs).class(Box_::Sunken).width(Length::Fill)
        ),
        demo(
            "TOOLTIPS",
            hstack(vec![
                tip(
                    Button::icon_only(Icon::Upload)
                        .class(Btn::Secondary)
                        .on_press(Message::Noop),
                    "Upload files",
                    Position::Bottom
                ),
                tip(
                    Button::icon_only(Icon::Download)
                        .class(Btn::Secondary)
                        .on_press(Message::Noop),
                    "Download",
                    Position::Bottom
                ),
                tip(
                    Button::icon_only(Icon::Connect)
                        .class(Btn::Secondary)
                        .on_press(Message::Noop),
                    "Reconnect",
                    Position::Bottom
                ),
                typography::small("Hover an icon").into(),
            ])
        ),
    ]
    .spacing(tokens::space::XL)
    .into()
}

pub fn feedback<'a>() -> Element<'a, Message> {
    let progress = |name: &'a str, v: f32, tone: Tone, meta: &'a str| -> Element<'a, Message> {
        column![
            row![
                typography::label(name).class(TextClass::Primary),
                space::horizontal(),
                typography::small(meta)
            ]
            .align_y(alignment::Vertical::Center),
            progress_bar(0.0..=1.0, v).girth(6).class(Bar(tone)),
        ]
        .spacing(tokens::space::SM)
        .into()
    };
    column![
        demo(
            "TOASTS",
            grid(vec![
                toast(
                    Tone::Success,
                    "Connected to api-prod-01",
                    "via bastion · 38 ms",
                    None,
                    Some(Message::Noop)
                ),
                toast(
                    Tone::Warning,
                    "Host key not yet trusted",
                    "Verify the fingerprint before continuing.",
                    None,
                    Some(Message::Noop)
                ),
                toast(
                    Tone::Danger,
                    "Authentication failed",
                    "Server rejected key id_ed25519.",
                    None,
                    Some(Message::Noop)
                ),
                toast(
                    Tone::Info,
                    "Tunnel started",
                    "localhost:5432 to db:5432",
                    None,
                    Some(Message::Noop)
                ),
                toast(
                    Tone::Accent,
                    "Tero 0.3.1 is available",
                    "You have 0.3.0.",
                    Some(("See what's new", Message::Noop)),
                    Some(Message::Noop)
                ),
            ])
            .columns(2)
            .spacing(tokens::space::LG)
            .height(Length::Shrink)
        ),
        demo(
            "PROGRESS",
            column![
                progress(
                    "backup-2026-12-16.tar.gz",
                    0.68,
                    Tone::Accent,
                    "412 MB of 604 MB · 24 MB/s"
                ),
                progress("logs.zip", 1.0, Tone::Success, "Done"),
                progress(
                    "node_modules.tar",
                    0.31,
                    Tone::Danger,
                    "Failed · connection reset"
                ),
            ]
            .spacing(tokens::space::LG)
        ),
        demo(
            "DIALOG",
            row![
                Button::secondary("Open host-key dialog")
                    .icon(Icon::HostKey)
                    .on_press(Message::OpenModal(true)),
            ]
        ),
        demo(
            "EMPTY STATE",
            container(empty_state(
                Icon::Host,
                "No hosts yet",
                "Add your first server or import from ~/.ssh/config to get started.",
                Some(
                    row![
                        Button::secondary("Import ssh config")
                            .icon(Icon::Download)
                            .on_press(Message::Noop),
                        Button::primary("New host")
                            .icon(Icon::Add)
                            .on_press(Message::Noop),
                    ]
                    .spacing(tokens::space::SM)
                    .into()
                ),
            ))
            .height(metrics::LIST_DEMO_HEIGHT)
        ),
    ]
    .spacing(tokens::space::XL)
    .into()
}

pub fn host_key_dialog<'a>() -> Element<'a, Message> {
    dialog(
        "Verify host key",
        column![
            row![
                avatar(Icon::HostKey, Tone::Warning, AvatarSize::Md),
                column![
                    typography::label("First connection to api-prod-01").class(TextClass::Primary),
                    typography::small("The authenticity of this host can't be established yet."),
                ]
                .spacing(tokens::space::XXS),
            ]
            .spacing(tokens::space::MD)
            .align_y(alignment::Vertical::Center),
            container(
                column![
                    typography::caption("ED25519 FINGERPRINT"),
                    typography::mono("SHA256:3fQ9hZk2v1mV0yX+qP8wR4oLd7sTn6bCeG5aJu1Ki9A")
                        .class(TextClass::Primary)
                        .wrapping(iced::widget::text::Wrapping::Glyph),
                ]
                .spacing(tokens::space::SM)
            )
            .padding(tokens::space::MD)
            .width(Length::Fill)
            .class(Box_::Sunken),
        ]
        .spacing(tokens::space::LG),
        vec![
            Button::secondary("Cancel")
                .on_press(Message::OpenModal(false))
                .into(),
            Button::primary("Trust & connect")
                .icon(Icon::Verified)
                .on_press(Message::OpenModal(false))
                .into(),
        ],
        Message::OpenModal(false),
    )
    .into()
}

pub fn files<'a>() -> Element<'a, Message> {
    let crumbs = |parts: &[&str]| {
        parts
            .iter()
            .map(|p| (p.to_string(), Message::Noop))
            .collect::<Vec<_>>()
    };
    let rows: [(FileKind, &str, &str, &str, &str); 7] = [
        (FileKind::Folder, ".config", "", "3 days ago", "rwxr-xr-x"),
        (FileKind::Folder, "deploy", "", "Yesterday", "rwxr-xr-x"),
        (FileKind::Folder, "logs", "", "2 min ago", "rwxr-x---"),
        (FileKind::Link, "current", "", "Yesterday", "rwxrwxrwx"),
        (
            FileKind::File,
            "docker-compose.yml",
            "2.4 KB",
            "5 h ago",
            "rw-r--r--",
        ),
        (
            FileKind::File,
            "server.pem",
            "1.6 KB",
            "2026-02-11",
            "rw-------",
        ),
        (
            FileKind::File,
            "backup-2026-12.tar.gz",
            "1.2 GB",
            "Just now",
            "rw-r--r--",
        ),
    ];
    let mut list =
        column![file_header(FileColumns::fit(f32::INFINITY, true))].spacing(tokens::space::XXS);
    for (i, (kind, name, size, modified, mode)) in rows.into_iter().enumerate() {
        list = list.push(
            FileRow::new(kind, name)
                .size(if size.is_empty() { "\u{2014}" } else { size })
                .modified(modified)
                .mode(mode)
                .dimmed(name.starts_with('.'))
                .selected(i == 4)
                .on_press(Message::Noop),
        );
    }

    let transfers = column![
        Element::from(Transfer {
            direction: Direction::Upload,
            name: "release-v2.4.0.tar.gz",
            detail: "38 MB of 112 MB \u{b7} 14 MB/s".into(),
            progress: 0.34,
            state: TransferState::Running,
            on_dismiss: None,
        }),
        Element::from(Transfer {
            direction: Direction::Download,
            name: "logs",
            detail: "Saved to ~/Downloads/logs \u{b7} 4.8 MB".into(),
            progress: 1.0,
            state: TransferState::Done,
            on_dismiss: Some(Message::Noop),
        }),
        Element::from(Transfer {
            direction: Direction::Upload,
            name: "nginx.conf",
            detail: "Permission denied: /etc/nginx/nginx.conf".into(),
            progress: 0.0,
            state: TransferState::Failed,
            on_dismiss: Some(Message::Noop),
        }),
    ]
    .spacing(tokens::space::LG)
    .max_width(520);

    column![
        demo(
            "BREADCRUMBS",
            column![
                breadcrumbs(("~", Message::Noop), crumbs(&["projects", "tero"])),
                breadcrumbs(
                    ("/", Message::Noop),
                    crumbs(&["var", "www", "app", "releases", "2026-12-17", "public"])
                ),
            ]
            .spacing(tokens::space::SM)
        ),
        demo("FILE LIST", list),
        demo("TRANSFERS", transfers),
    ]
    .spacing(tokens::space::XL)
    .into()
}

/// A pane-sized block lit as it is while something is dragged over it.
fn zone_preview<'a>(zones: Zones, zone: Zone) -> Element<'a, Message> {
    drag::target::<(), _>(
        container(typography::mono("~ $"))
            .padding(tokens::space::MD)
            .width(Length::Fill)
            .height(tokens::layout::PREVIEW_HEIGHT)
            .class(Box_::Pane { focused: false }),
        None,
        zones,
        |_, _| Message::Noop,
    )
    .hint(drag::split_hint)
    .preview(Some(zone))
    .into()
}

pub fn splits<'a>() -> Element<'a, Message> {
    column![
        demo("CONTEXT MENU", context_menu_demo()),
        demo("DRAG A TAB", tab_drag()),
        demo("DRAG TO SPLIT", drop_zones()),
    ]
    .spacing(tokens::space::XL)
    .into()
}

fn drop_zones<'a>() -> Element<'a, Message> {
    let edges = Zones::Edges { center: true };
    let cell = |zone: Zone, note: &'a str| {
        column![zone_preview(edges, zone), typography::small(note)]
            .spacing(tokens::space::SM)
            .width(Length::Fill)
            .into()
    };
    column![
        row(vec![
            cell(Zone::Left, "Left edge: new pane on the left"),
            cell(Zone::Right, "Right edge: new pane on the right"),
            cell(Zone::Top, "Top edge: new pane above"),
        ])
        .spacing(tokens::space::LG),
        row(vec![
            cell(Zone::Bottom, "Bottom edge: new pane below"),
            cell(Zone::Center, "Centre (panes of one tab): swap"),
            column![
                drag_ghost::<Message>(Presence::Live, "api-prod-01"),
                typography::small("The ghost follows the pointer"),
            ]
            .spacing(tokens::space::SM)
            .width(Length::Fill)
            .into(),
        ])
        .spacing(tokens::space::LG),
    ]
    .spacing(tokens::space::LG)
    .into()
}

fn tab_drag<'a>() -> Element<'a, Message> {
    let tab = |label: &'a str, active: bool, marker: Option<Zone>| -> Element<'a, Message> {
        drag::target::<(), _>(
            Tab {
                label: label.into(),
                status: Presence::Live,
                active,
                on_select: Message::Noop,
                on_close: Some(Message::Noop),
            },
            None,
            Zones::Sides,
            |_, _| Message::Noop,
        )
        .preview(marker)
        .into()
    };
    let new_tab = |space: Element<'a, Message>| -> Element<'a, Message> {
        drag::target::<(), _>(space, None, Zones::Whole, |_, _| Message::Noop)
            .hint(|_| "New tab".to_owned())
            .preview(Some(Zone::Whole))
            .into()
    };
    column![
        container(tab_bar(
            [
                tab("api-prod-01", true, None),
                tab("postgres-primary", false, Some(Zone::Right)),
                tab("staging-web", false, None),
            ],
            Message::Noop,
            Some(&new_tab),
            None,
        ))
        .class(Box_::Sunken)
        .width(Length::Fill),
        typography::small(
            "Drop between tabs to reorder; drop a pane on the free space to give it its own tab."
        ),
    ]
    .spacing(tokens::space::SM)
    .into()
}

fn context_menu_demo<'a>() -> Element<'a, Message> {
    let splits = || -> Vec<MenuEntry<'a, Message>> {
        vec![
            MenuItem::new(Icon::SplitRight, "Split right…")
                .shortcut(&["⌘", "D"])
                .on_press(Message::Noop)
                .into(),
            MenuItem::new(Icon::SplitDown, "Split down…")
                .shortcut(&["⌘", "⇧", "D"])
                .on_press(Message::Noop)
                .into(),
        ]
    };
    let mut tab = splits();
    tab.extend([
        MenuItem::new(Icon::Copy, "Duplicate in new tab")
            .on_press(Message::Noop)
            .into(),
        MenuEntry::Separator,
        MenuItem::new(Icon::Close, "Close other tabs")
            .on_press(Message::Noop)
            .into(),
        MenuItem::new(Icon::Close, "Close tab")
            .danger()
            .on_press(Message::Noop)
            .into(),
    ]);
    let mut pane = splits();
    pane.extend([
        MenuItem::new(Icon::Copy, "Duplicate session")
            .on_press(Message::Noop)
            .into(),
        MenuItem::new(Icon::NewTab, "Move to new tab").into(),
        MenuEntry::Separator,
        MenuItem::new(Icon::Maximize, "Maximize pane")
            .shortcut(&["⌘", "⇧", "↩"])
            .into(),
        MenuItem::new(Icon::Grid, "Even out panes").into(),
        MenuEntry::Separator,
        MenuItem::new(Icon::Close, "Close pane")
            .shortcut(&["⌘", "W"])
            .danger()
            .on_press(Message::Noop)
            .into(),
    ]);
    hstack(vec![
        labelled(menu(tab), "Tab (right-click a tab)"),
        labelled(
            menu(pane),
            "Pane header, single pane: what needs a split is disabled",
        ),
    ])
}

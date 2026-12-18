//! Full screens composed from design-system components only.
use super::components::sample_hosts;
use crate::metrics;
use crate::{Gallery, Message};
use iced::widget::{column, container, grid, row, rule, space};
use iced::{Length, alignment};
use tero_ui::components::library::Item;
use tero_ui::components::{
    Button, ListRow, Presence, SidePane, Size, Tab, TextField, TileSize, form_section, header_band,
    icon_toggle, inline_field, nav_item, quick_connect, segmented, split_button, status, tab_bar,
    tag_input, terminal_preview, tile, typography,
};
use tero_ui::style::{container::Class as Box_, text::Class as TextClass};
use tero_ui::{Element, Glyph, Icon, OsMark, Theme, Tone, tokens};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Grid,
    List,
}

/// Frame a screen like an app window inside the gallery.
fn window<'a>(content: Element<'a, Message>) -> Element<'a, Message> {
    container(content)
        .height(metrics::WINDOW_HEIGHT)
        .width(Length::Fill)
        .clip(true)
        .class(Box_::Raised)
        .into()
}

fn app_sidebar<'a>(active: &'a str) -> Element<'a, Message> {
    // The app's sidebar: its pages and nothing at the bottom.
    let nav = column![
        nav_item(Icon::Host, "Hosts", active == "hosts", Message::Noop).count(7),
        nav_item(Icon::Key, "Keychain", false, Message::Noop).count(2),
        nav_item(Icon::Tunnel, "Port Forwarding", false, Message::Noop).count(3),
        nav_item(Icon::Snippet, "Snippets", false, Message::Noop).count(4),
        nav_item(Icon::HostKey, "Known Hosts", false, Message::Noop),
    ]
    .spacing(tokens::layout::NAV_SPACING);

    container(nav)
        .padding([tokens::space::LG, tokens::space::MD])
        .width(tokens::layout::SIDEBAR_WIDTH)
        .height(Length::Fill)
        .class(Box_::Panel)
        .into()
}

/// The host editor pane, as the app shows it for a selected host.
fn host_details<'a>() -> Element<'a, Message> {
    let address = form_section(
        Some("Address"),
        row![
            tile(OsMark::Ubuntu, Tone::Neutral, TileSize::Md),
            TextField::new("IP or hostname", "10.0.4.12")
                .mono()
                .tall()
                .on_input(|_| Message::Noop)
        ]
        .spacing(tokens::space::MD)
        .align_y(alignment::Vertical::Center),
    );
    let general = form_section(
        Some("General"),
        column![
            TextField::new("Label", "api-prod-01")
                .icon(Icon::Tag)
                .tall()
                .on_input(|_| Message::Noop),
            TextField::new("Group", "Production")
                .icon(Icon::Folder)
                .tall()
                .on_input(|_| Message::Noop),
            tag_input(
                &TAGS,
                "",
                |t| if t == "production" {
                    Tone::Danger
                } else {
                    Tone::Accent
                },
                |_| Message::Noop,
                Message::Noop,
                |_| Message::Noop,
            ),
        ]
        .spacing(tokens::space::SM),
    );
    let ssh = form_section(
        None,
        column![
            inline_field("SSH on", "22", "port", |_| Message::Noop),
            TextField::new("Username", "deploy")
                .icon(Icon::User)
                .tall()
                .on_input(|_| Message::Noop),
            segmented(&[(0, "Key"), (1, "Agent"), (2, "Password")], 0, |_| {
                Message::Noop
            }),
        ]
        .spacing(tokens::space::MD),
    );
    SidePane {
        title: "Edit host",
        actions: vec![
            Button::icon_only(Icon::Delete)
                .size(Size::Sm)
                .on_press(Message::Noop)
                .into(),
        ],
        on_close: Message::Noop,
        body: column![address, general, ssh]
            .spacing(tokens::space::MD)
            .into(),
        footer: Some(
            Button::primary("Connect")
                .fill()
                .on_press(Message::Noop)
                .into(),
        ),
    }
    .into()
}

static TAGS: std::sync::LazyLock<Vec<String>> =
    std::sync::LazyLock::new(|| vec!["production".into(), "api".into()]);

pub fn hosts(g: &Gallery) -> Element<'_, Message> {
    let toolbar = row![
        split_button("New host", Icon::Add, Message::Noop, |_| Message::Noop),
        space::horizontal(),
        icon_toggle(
            &[
                (ViewMode::Grid, Icon::Grid, "Grid"),
                (ViewMode::List, Icon::List, "List")
            ],
            g.view,
            Message::View
        ),
    ]
    .align_y(alignment::Vertical::Center);

    let groups = grid(
        [("Personal", 3), ("Production", 3), ("Staging", 1)].map(|(name, n)| {
            Item::new(
                Glyph::Plain(Icon::Group),
                Tone::Neutral,
                name,
                match n {
                    1 => "1 host".to_owned(),
                    n => format!("{n} hosts"),
                },
            )
            .on_select(Message::Noop)
            .card()
        }),
    )
    .fluid(tokens::layout::CARD_MAX_WIDTH)
    .spacing(tokens::space::CARD_GAP)
    .height(Length::Shrink);
    let hosts = grid(sample_hosts(g.selected_host))
        .fluid(tokens::layout::CARD_MAX_WIDTH)
        .spacing(tokens::space::CARD_GAP)
        .height(Length::Shrink);

    let band = header_band(
        quick_connect(
            "gallery-quick-connect",
            "Search hosts, or type user@address to connect",
            &g.search,
            Message::Search,
            None,
            ("Connect", None),
        ),
        toolbar,
    );
    let main = container(column![
        band,
        container(
            column![section("Groups", groups), section("Hosts", hosts)]
                .spacing(tokens::space::SECTION_GAP)
        )
        .padding(tokens::inset::SCREEN)
    ])
    .width(Length::Fill)
    .height(Length::Fill)
    .class(Box_::App);

    column![
        super::header_for(super::Page::Overview),
        window(
            row![
                app_sidebar("hosts"),
                rule::vertical(1),
                main,
                host_details()
            ]
            .into()
        ),
    ]
    .spacing(tokens::space::XL)
    .into()
}

/// A titled block of the hosts screen.
fn section<'a>(title: &'a str, body: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    column![typography::heading(title), body.into()]
        .spacing(tokens::space::SECTION_HEAD_GAP)
        .into()
}

pub fn session<'a>(theme: &Theme) -> Element<'a, Message> {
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
            row![
                Button::icon_only(Icon::Snippet)
                    .size(Size::Sm)
                    .on_press(Message::Noop),
                Button::icon_only(Icon::Files)
                    .size(Size::Sm)
                    .on_press(Message::Noop),
                Button::icon_only(Icon::SidePanel)
                    .size(Size::Sm)
                    .on_press(Message::Noop),
            ]
            .spacing(tokens::space::XXS)
            .into(),
        ),
    );

    const G: Option<usize> = Some(2);
    const B: Option<usize> = Some(4);
    const M: Option<usize> = Some(8);
    const Y: Option<usize> = Some(3);
    const C: Option<usize> = Some(6);
    const R: Option<usize> = Some(1);
    let term = terminal_preview(
        theme,
        &[
            &[(
                "Welcome to Ubuntu 24.04.1 LTS (GNU/Linux 6.8.0-49-generic x86_64)",
                M,
                false,
            )],
            &[(
                "Last login: Tue Dec 16 21:04:11 2026 from 10.0.0.2",
                M,
                false,
            )],
            &[("", None, false)],
            &[
                ("deploy@api-prod-01", G, true),
                (":", None, false),
                ("~/app", B, true),
                ("$ ", None, false),
                ("docker compose ps", None, false),
            ],
            &[(
                "NAME          IMAGE                 STATUS         PORTS",
                M,
                true,
            )],
            &[
                ("api           tero/api:2.14.0       ", None, false),
                ("Up 6 days", G, false),
                ("      0.0.0.0:8080->8080", C, false),
            ],
            &[
                ("worker        tero/worker:2.14.0    ", None, false),
                ("Up 6 days", G, false),
            ],
            &[
                ("redis         redis:7-alpine        ", None, false),
                ("Restarting (1)", Y, false),
            ],
            &[("", None, false)],
            &[
                ("deploy@api-prod-01", G, true),
                (":", None, false),
                ("~/app", B, true),
                ("$ ", None, false),
                ("tail -n 3 logs/api.log", None, false),
            ],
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
            &[("", None, false)],
            &[
                ("deploy@api-prod-01", G, true),
                (":", None, false),
                ("~/app", B, true),
                ("$ ", None, false),
                ("█", Some(5), false),
            ],
        ],
    );

    let side = container(
        column![
            row![
                typography::caption("SNIPPETS"),
                space::horizontal(),
                Button::icon_only(Icon::Add)
                    .size(Size::Sm)
                    .on_press(Message::Noop)
            ]
            .align_y(alignment::Vertical::Center),
            ListRow::new(Icon::Run, "Restart API")
                .subtitle("docker compose restart api")
                .on_press(Message::Noop),
            ListRow::new(Icon::Run, "Tail logs")
                .subtitle("tail -f logs/api.log")
                .on_press(Message::Noop),
            ListRow::new(Icon::Run, "Disk usage")
                .subtitle("df -h | sort -k5 -r")
                .on_press(Message::Noop),
            space().height(tokens::space::MD),
            typography::caption("TUNNELS ON THIS HOST"),
            ListRow::new(Icon::Tunnel, "localhost:5432 to db:5432")
                .icon_class(TextClass::Tone(Tone::Success))
                .subtitle("Local · 3 connections"),
            ListRow::new(Icon::Globe, "SOCKS5 :1080")
                .icon_class(TextClass::Tone(Tone::Info))
                .subtitle("Dynamic · idle"),
        ]
        .spacing(tokens::space::XS),
    )
    .padding(tokens::space::LG)
    .width(tokens::layout::SIDE_PANEL_WIDTH)
    .height(Length::Fill)
    .class(Box_::Panel);

    let statusbar = container(
        row![
            status("Connected", Tone::Success),
            typography::small("via bastion"),
            typography::small("·"),
            typography::small("38 ms"),
            space::horizontal(),
            typography::small("UTF-8"),
            typography::small("xterm-256color"),
            typography::small("132×38"),
        ]
        .spacing(tokens::space::MD)
        .align_y(alignment::Vertical::Center),
    )
    .padding([6.0, 14.0])
    .width(Length::Fill)
    .class(Box_::TabBar);

    let screen = column![
        tabs,
        rule::horizontal(1),
        row![
            container(term)
                .padding(tokens::space::MD)
                .width(Length::Fill)
                .height(Length::Fill),
            rule::vertical(1),
            side
        ]
        .height(Length::Fill),
        rule::horizontal(1),
        statusbar,
    ];

    column![
        super::header_for(super::Page::Session),
        window(
            row![
                app_sidebar("sessions"),
                rule::vertical(1),
                container(screen).class(Box_::App)
            ]
            .into()
        ),
    ]
    .spacing(tokens::space::XL)
    .into()
}

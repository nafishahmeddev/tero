//! Terminal look: colour schemes, fonts and line spacing.
use super::demo;
use crate::metrics;
use crate::{Gallery, Message};
use iced::widget::{column, container, row, rule};
use iced::{Length, alignment};
use tero_ui::components::{
    Button, ListRow, PanelTab, PreviewLine, Size, ThemeRow, ThemeSwatch, TileSize, field_row,
    field_rows, panel_disclosure, panel_section, panel_title, search_field, select, side_panel,
    stepper, swatch_grid, terminal_preview_styled, tile, typography,
};
use tero_ui::style::{button::Class as Btn, text::Class as TextClass};
use tero_ui::theme::{TerminalStyle, schemes};
use tero_ui::{Element, Icon, OsMark, Theme, Tone, fonts, tokens};

const SAMPLE: &[PreviewLine<'static>] = &[
    &[
        ("deploy@api-prod-01", Some(2), true),
        (":", None, false),
        ("~/app", Some(4), true),
        ("$ ", None, false),
        ("git log --oneline -3", None, false),
    ],
    &[
        ("a1f9e2c", Some(3), false),
        (" (HEAD -> main) ", Some(6), false),
        ("Ship split panes", None, false),
    ],
    &[
        ("7c03d51", Some(3), false),
        (" Fix host key prompt", None, false),
    ],
    &[
        ("deploy@api-prod-01", Some(2), true),
        (":", None, false),
        ("~/app", Some(4), true),
        ("$ ", None, false),
        ("ls", None, false),
    ],
    &[
        ("Cargo.toml  ", None, false),
        ("crates/  ", Some(4), true),
        ("deploy.sh  ", Some(2), true),
        ("README.md", None, false),
    ],
    &[
        ("error", Some(1), true),
        (": connection refused · ", None, false),
        ("retrying in 3s", Some(5), false),
    ],
];

const SHORT: &[PreviewLine<'static>] = &[
    &[
        ("~/app", Some(4), true),
        (" $ ", None, false),
        ("uptime", None, false),
    ],
    &[(" 09:41  up 21 days,  load 0.08", None, false)],
];

fn style(g: &Gallery, theme: &Theme) -> TerminalStyle {
    let family = fonts::BUNDLED_MONO[g.font];
    TerminalStyle {
        font: fonts::mono(family),
        bold: fonts::mono_bold(family),
        ..TerminalStyle::new(schemes::colors(g.scheme, theme))
    }
}

/// Swatches for every scheme; `columns` per row.
fn swatches<'a>(g: &'a Gallery, theme: &Theme, columns: usize) -> Element<'a, Message> {
    let family = fonts::BUNDLED_MONO[g.font];
    let sample = |colors| TerminalStyle {
        size: tokens::text::SWATCH_SAMPLE,
        font: fonts::mono(family),
        bold: fonts::mono_bold(family),
        ..TerminalStyle::new(colors)
    };
    let mut cards: Vec<Element<'a, Message>> = vec![
        ThemeSwatch::new("Match app", sample(theme.terminal))
            .selected(g.scheme == schemes::MATCH_APP)
            .on_press(Message::Scheme(schemes::MATCH_APP))
            .into(),
    ];
    cards.extend(schemes::ALL.iter().map(|s| {
        ThemeSwatch::new(s.name, sample(s.colors))
            .selected(g.scheme == s.id)
            .on_press(Message::Scheme(s.id))
            .into()
    }));
    swatch_grid(cards, columns)
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Side {
    Theme,
    Snippets,
    Host,
}

const SIDE_TABS: &[PanelTab<'static, Side>] = &[
    PanelTab {
        value: Side::Theme,
        icon: Icon::Palette,
        label: "Theme",
    },
    PanelTab {
        value: Side::Snippets,
        icon: Icon::Snippet,
        label: "Snippets",
    },
    PanelTab {
        value: Side::Host,
        icon: Icon::Info,
        label: "Host",
    },
];

/// The session side panel on each of its pages.
fn side_panels<'a>(g: &'a Gallery, theme: &Theme) -> Element<'a, Message> {
    let stepper_row = |label: &'static str, value: &str| {
        field_row(
            label,
            stepper(value.into(), Some(Message::Noop), Some(Message::Noop)),
        )
    };
    // The theme page as the app shows it: "Font" folded, then "Themes":
    // every scheme as a row, "Default" first and chosen.
    let row_for = |name: &'a str, detail: &str, colors, selected| -> Element<'a, Message> {
        ThemeRow {
            name,
            detail: detail.to_owned(),
            colors,
            selected,
            on_press: Message::Noop,
        }
        .into()
    };
    let themes = || -> Element<'a, Message> {
        let rows = std::iter::once(row_for(
            "Default",
            "Same as Settings · Match app",
            theme.terminal,
            true,
        ))
        .chain(schemes::ALL.iter().take(7).map(|s| {
            row_for(
                s.name,
                if s.dark { "Dark" } else { "Light" },
                s.colors,
                false,
            )
        }));
        column![
            panel_title("Themes"),
            column(rows).spacing(tokens::space::THEME_ROW_GAP)
        ]
        .spacing(tokens::space::SM)
        .into()
    };
    let font_rows = || -> Element<'a, Message> {
        field_rows([
            field_row(
                "Font",
                select(
                    fonts::BUNDLED_MONO.to_vec(),
                    Some(fonts::BUNDLED_MONO[g.font]),
                    |_| Message::Noop,
                )
                .width(Length::Fill),
            ),
            stepper_row("Size", "13 pt"),
            stepper_row("Line height", "130 %"),
        ])
    };
    let theme_page = |open: bool| -> Element<'a, Message> {
        let mut page =
            column![panel_disclosure("Font", open, Message::Noop)].spacing(tokens::space::MD);
        if open {
            page = page.push(font_rows());
        }
        page.push(rule::horizontal(1)).push(themes()).into()
    };

    let snippet = |name: &'static str, command: &'static str, hovered: bool| {
        let row = ListRow::new(Icon::Snippet, name)
            .subtitle(command)
            .on_press(Message::Noop);
        if hovered {
            row.trailing(
                Button::secondary("Run")
                    .size(Size::Sm)
                    .icon(Icon::Run)
                    .on_press(Message::Noop),
            )
        } else {
            row.hover_action(
                Button::secondary("Run")
                    .size(Size::Sm)
                    .icon(Icon::Run)
                    .on_press(Message::Noop),
            )
        }
    };
    let snippets_page = panel_section(
        "SNIPPETS",
        Some(
            Button::icon_only(Icon::Add)
                .size(Size::Sm)
                .class(Btn::Ghost)
                .on_press(Message::Noop)
                .into(),
        ),
        column![
            search_field("Search snippets", "", |_| Message::Noop, None),
            column![
                snippet("Disk usage", "df -h", false),
                snippet("Tail app log", "tail -f logs/app.log", true),
                snippet("Restart service", "sudo systemctl restart app", false),
            ]
            .spacing(tokens::space::HAIRLINE),
        ]
        .spacing(tokens::space::SM),
    );

    let fact = |icon: Icon, name: &'static str, value: &'static str| {
        field_row(
            name,
            row![
                icon.view(tokens::icon::SM, TextClass::Muted),
                typography::small(value).class(TextClass::Primary),
            ]
            .spacing(tokens::space::XS)
            .align_y(alignment::Vertical::Center),
        )
    };
    let host_page = column![
        row![
            tile(OsMark::Ubuntu, Tone::Accent, TileSize::Md),
            column![
                typography::label("api-prod-01").class(TextClass::Primary),
                typography::mono("deploy@10.0.4.12")
                    .size(tokens::text::SMALL)
                    .class(TextClass::Muted),
            ]
            .spacing(tokens::space::HAIRLINE)
            .width(Length::Fill),
            Button::icon_only(Icon::Edit)
                .size(Size::Sm)
                .class(Btn::Ghost)
                .on_press(Message::Noop),
        ]
        .spacing(tokens::space::ICON_GAP)
        .align_y(alignment::Vertical::Center),
        panel_section(
            "CONNECTION",
            None,
            column![
                fact(Icon::User, "User", "deploy"),
                fact(Icon::Key, "Sign in", "Ubuntu · id_ed25519"),
                fact(Icon::JumpHost, "Via", "bastion"),
            ]
        ),
        panel_section(
            "TUNNELS",
            None,
            ListRow::new(Icon::Tunnel, "localhost:15432 to db.internal:5432")
                .icon_class(TextClass::Tone(Tone::Success))
                .subtitle("Running"),
        ),
    ]
    .spacing(tokens::space::LG);

    let panel = |tab: Side, body: Element<'a, Message>| -> Element<'a, Message> {
        container(side_panel(SIDE_TABS, tab, |_| Message::Noop, body))
            .height(metrics::SIDE_PANEL_DEMO_HEIGHT)
            .into()
    };
    row![
        panel(Side::Theme, theme_page(false)),
        panel(Side::Theme, theme_page(true)),
        panel(Side::Snippets, snippets_page),
        panel(Side::Host, host_page.into()),
    ]
    .spacing(tokens::space::XL)
    .into()
}

pub fn page<'a>(g: &'a Gallery, theme: &Theme) -> Element<'a, Message> {
    let grid = swatches(g, theme, metrics::SWATCH_COLUMNS);

    let fonts_row = row(fonts::BUNDLED_MONO.iter().enumerate().map(|(i, family)| {
        let s = TerminalStyle {
            font: fonts::mono(family),
            bold: fonts::mono_bold(family),
            ..style(g, theme)
        };
        column![
            container(terminal_preview_styled(s, SHORT)).height(metrics::FONT_SAMPLE_HEIGHT),
            row![
                typography::label(*family),
                iced::widget::space::horizontal(),
                tero_ui::components::Button::ghost(if i == g.font { "In use" } else { "Use" })
                    .size(tero_ui::components::Size::Sm)
                    .on_press_maybe((i != g.font).then_some(Message::Font(i))),
            ]
            .align_y(alignment::Vertical::Center),
        ]
        .spacing(tokens::space::SM)
        .width(Length::Fill)
        .into()
    }))
    .spacing(tokens::space::LG);

    let spacing_row = row(metrics::LINE_HEIGHTS.iter().map(|lh| {
        let s = TerminalStyle {
            line_height: *lh,
            ..style(g, theme)
        };
        column![
            container(terminal_preview_styled(s, SHORT)).height(metrics::FONT_SAMPLE_HEIGHT),
            typography::small(format!("Line height {:.0} %", lh * 100.0)),
        ]
        .spacing(tokens::space::SM)
        .width(Length::Fill)
        .into()
    }))
    .spacing(tokens::space::LG);

    column![
        demo("COLOUR SCHEMES", grid),
        demo(
            "PREVIEW",
            container(terminal_preview_styled(style(g, theme), SAMPLE))
                .height(metrics::TERMINAL_SAMPLE_HEIGHT)
        ),
        demo("BUNDLED FONTS", fonts_row),
        demo("LINE HEIGHT", spacing_row),
        demo("SESSION SIDE PANEL", side_panels(g, theme)),
        typography::small(
            "Schemes are the authors' published palettes (credits in Settings, under Terminal). \
             Fonts: JetBrains Mono, IBM Plex Mono and Fira Mono, all SIL OFL; installed \
             monospace fonts are listed after them."
        ),
    ]
    .spacing(tokens::space::XL)
    .into()
}

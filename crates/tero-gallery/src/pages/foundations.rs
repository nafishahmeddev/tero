use super::{demo, labelled};
use crate::Message;
use crate::metrics;
use iced::widget::{column, container, grid, row, text};
use iced::{Color, Length, alignment};
use tero_ui::components::{AvatarSize, TileSize, avatar, logo, tile, typography};
use tero_ui::style::container::Class as Box_;
use tero_ui::style::text::Class as TextClass;
use tero_ui::{Element, Icon, OsMark, Theme, Tone, fonts, tokens};

fn hex(c: Color) -> String {
    let [r, g, b, a] = c.into_rgba8();
    if a == 255 {
        format!("#{r:02X}{g:02X}{b:02X}")
    } else {
        format!("#{r:02X}{g:02X}{b:02X} · {:.0}%", a as f32 / 2.55)
    }
}

fn swatch<'a>(name: &'a str, c: Color) -> Element<'a, Message> {
    column![
        container(text(""))
            .height(metrics::SWATCH_HEIGHT)
            .width(Length::Fill)
            .class(Box_::Fill(c)),
        column![
            typography::label(name).class(TextClass::Primary),
            text(hex(c))
                .size(tokens::text::CAPTION)
                .font(fonts::MONO)
                .class(TextClass::Muted)
        ]
        .spacing(tokens::space::XXS),
    ]
    .spacing(tokens::space::SM)
    .into()
}

fn swatches<'a>(items: Vec<(&'a str, Color)>) -> Element<'a, Message> {
    grid(items.into_iter().map(|(n, c)| swatch(n, c)))
        .columns(5)
        .spacing(tokens::space::LG)
        .height(Length::Shrink)
        .into()
}

pub fn colors<'a>(t: &Theme) -> Element<'a, Message> {
    let c = t.colors;
    let term = t.terminal;
    column![
        demo(
            "SURFACES",
            swatches(vec![
                ("bg", c.bg),
                ("sunken", c.sunken),
                ("surface 1", c.surface_1),
                ("surface 2", c.surface_2),
                ("surface 3", c.surface_3),
                ("surface 4", c.surface_4),
                ("border subtle", c.border_subtle),
                ("border", c.border),
                ("border strong", c.border_strong),
                ("scrim", c.scrim),
            ])
        ),
        demo(
            "TEXT",
            swatches(vec![
                ("text", c.text),
                ("secondary", c.text_secondary),
                ("muted", c.text_muted),
                ("disabled", c.text_disabled),
                ("selection", c.selection)
            ])
        ),
        demo(
            "INTENT",
            swatches(vec![
                ("accent", c.accent.solid),
                ("success", c.success.solid),
                ("warning", c.warning.solid),
                ("danger", c.danger.solid),
                ("info", c.info.solid),
                ("accent soft", c.accent.soft),
                ("success soft", c.success.soft),
                ("warning soft", c.warning.soft),
                ("danger soft", c.danger.soft),
                ("info soft", c.info.soft),
            ])
        ),
        demo(
            "TERMINAL ANSI",
            grid(term.ansi.iter().enumerate().map(|(i, col)| {
                column![
                    container(text(""))
                        .height(metrics::ANSI_SWATCH_HEIGHT)
                        .width(Length::Fill)
                        .class(Box_::Fill(*col)),
                    text(format!("{i:>2}  {}", hex(*col)))
                        .size(tokens::text::CAPTION)
                        .font(fonts::MONO)
                        .class(TextClass::Muted),
                ]
                .spacing(tokens::space::INLINE)
                .into()
            }))
            .columns(8)
            .spacing(tokens::space::MD)
            .height(Length::Shrink)
        ),
    ]
    .spacing(tokens::space::XL)
    .into()
}

pub fn typography_page<'a>() -> Element<'a, Message> {
    let rowi =
        |name: &'a str, spec: String, sample: Element<'a, Message>| -> Element<'a, Message> {
            row![
                column![
                    typography::label(name).class(TextClass::Primary),
                    typography::small(spec)
                ]
                .spacing(tokens::space::XXS)
                .width(metrics::SPEC_WIDTH),
                container(sample).width(Length::Fill),
            ]
            .spacing(tokens::space::LG)
            .align_y(alignment::Vertical::Center)
            .into()
        };
    demo(
        "TYPE RAMP",
        column![
            rowi(
                "Display",
                format!("{} Bold · {}", fonts::UI_FAMILY, tokens::text::DISPLAY),
                typography::display("Every server, one window").into()
            ),
            rowi(
                "Title",
                format!("{} SemiBold · {}", fonts::UI_FAMILY, tokens::text::TITLE),
                typography::title("Production cluster").into()
            ),
            rowi(
                "Heading",
                format!("{} SemiBold · {}", fonts::UI_FAMILY, tokens::text::HEADING),
                typography::heading("Port forwarding").into()
            ),
            rowi(
                "Label",
                format!("{} Medium · {}", fonts::UI_FAMILY, tokens::text::BODY),
                typography::label("Connect with SSH agent").into()
            ),
            rowi(
                "Body",
                format!("{} Regular · {}", fonts::UI_FAMILY, tokens::text::BODY),
                typography::body(
                    "Tero keeps your hosts, keys and tunnels in one fast, native app."
                )
                .into()
            ),
            rowi(
                "Small",
                format!("{} Regular · {}", fonts::UI_FAMILY, tokens::text::SMALL),
                typography::small("Last connected 3 minutes ago").into()
            ),
            rowi(
                "Caption",
                format!("{} SemiBold · {}", fonts::UI_FAMILY, tokens::text::CAPTION),
                typography::caption("SAVED HOSTS").into()
            ),
            rowi(
                "Mono",
                format!("JetBrains Mono · {}", tokens::text::MONO),
                typography::mono("ssh -J bastion deploy@10.0.4.12 -L 5432:db:5432")
                    .class(TextClass::Primary)
                    .into()
            ),
        ]
        .spacing(tokens::space::XL),
    )
}

pub fn spacing<'a>() -> Element<'a, Message> {
    use tokens::{radius, space};
    let scale = [
        ("xxs", space::XXS),
        ("xs", space::XS),
        ("sm", space::SM),
        ("md", space::MD),
        ("lg", space::LG),
        ("xl", space::XL),
        ("xxl", space::XXL),
        ("xxxl", space::XXXL),
        ("inline", space::INLINE),
        ("icon-gap", space::ICON_GAP),
    ];
    use tokens::inset;
    let insets = [
        ("field", inset::FIELD),
        ("row", inset::ROW),
        ("file-row", inset::FILE_ROW),
        ("badge", inset::BADGE),
        ("pill", inset::PILL),
        ("kbd", inset::KBD),
        ("chip", inset::CHIP),
        ("segment", inset::SEGMENT),
        ("crumb", inset::CRUMB),
        ("toast", inset::TOAST),
        ("status-bar", inset::STATUS_BAR),
    ];
    let radii = [
        ("xs", radius::XS),
        ("sm", radius::SM),
        ("md", radius::MD),
        ("lg", radius::LG),
        ("xl", radius::XL),
    ];
    column![
        demo(
            "SPACING SCALE",
            column(scale.iter().map(|(n, v)| {
                row![
                    text(*n)
                        .size(tokens::text::SMALL)
                        .font(fonts::MONO)
                        .class(TextClass::Muted)
                        .width(metrics::SCALE_LABEL_WIDTH),
                    container(text(""))
                        .width(*v * metrics::SCALE_BAR_ZOOM)
                        .height(metrics::SCALE_BAR_HEIGHT)
                        .class(Box_::Highlight),
                    text(format!("{v} px"))
                        .size(tokens::text::SMALL)
                        .class(TextClass::Secondary),
                ]
                .spacing(tokens::space::LG)
                .align_y(alignment::Vertical::Center)
                .into()
            }))
            .spacing(tokens::space::MD)
        ),
        demo(
            "INSETS (VERTICAL \u{d7} HORIZONTAL)",
            super::hstack(
                insets
                    .iter()
                    .map(|(n, [y, x])| {
                        labelled(
                            container(
                                text(format!("{y} \u{d7} {x}"))
                                    .size(tokens::text::SMALL)
                                    .font(fonts::MONO),
                            )
                            .padding([*y, *x])
                            .class(Box_::Highlight),
                            n,
                        )
                    })
                    .collect()
            )
        ),
        demo(
            "RADIUS",
            super::hstack(
                radii
                    .iter()
                    .map(|(n, r)| {
                        labelled(
                            container(text(""))
                                .width(metrics::SHAPE_WIDTH)
                                .height(metrics::SWATCH_HEIGHT)
                                .class(Box_::Shape(*r)),
                            n,
                        )
                    })
                    .collect()
            )
        ),
        demo(
            "ELEVATION",
            super::hstack(vec![
                labelled(
                    container(typography::small("Card · level 1"))
                        .padding(tokens::space::XL)
                        .class(Box_::Card),
                    "Cards, inputs"
                ),
                labelled(
                    container(typography::small("Raised · level 2"))
                        .padding(tokens::space::XL)
                        .class(Box_::Raised),
                    "Menus, popovers"
                ),
                labelled(
                    container(typography::small("Modal · level 3"))
                        .padding(tokens::space::XL)
                        .class(Box_::Modal),
                    "Dialogs, toasts"
                ),
            ])
        ),
    ]
    .spacing(tokens::space::XL)
    .into()
}

pub fn icons<'a>() -> Element<'a, Message> {
    let cell =
        |glyph: Element<'a, Message>, name: String, note: &'static str| -> Element<'a, Message> {
            column![
                glyph,
                text(name)
                    .size(tokens::text::CAPTION)
                    .class(TextClass::Secondary),
                text(note)
                    .size(tokens::text::CAPTION)
                    .class(TextClass::Muted),
            ]
            .spacing(tokens::space::XS)
            .align_x(alignment::Horizontal::Center)
            .width(Length::Fill)
            .into()
        };
    // Each icon as it is used: on a tile, in a 20 px slot, inline at 16.
    let regular = grid(Icon::ALL.iter().map(|i| {
        cell(
            row![
                tile(*i, Tone::Accent, TileSize::Sm),
                i.view(tokens::icon::NAV, TextClass::Primary),
                i.view(tokens::icon::SM, TextClass::Secondary),
            ]
            .spacing(tokens::space::SM)
            .align_y(alignment::Vertical::Center)
            .into(),
            format!("{i:?}"),
            i.glyph(),
        )
    }));
    let marks = grid(OsMark::ALL.iter().map(|m| {
        cell(
            avatar(*m, Tone::Neutral, AvatarSize::Lg),
            m.name().to_string(),
            "",
        )
    }));
    column![
        demo(
            "LUCIDE · ON A TILE, AT 20 AND AT 16 PX · BY MEANING",
            regular
                .columns(metrics::ICON_COLUMNS)
                .spacing(tokens::space::XL)
                .height(Length::Shrink),
        ),
        demo(
            "OPERATING SYSTEMS",
            marks
                .columns(metrics::ICON_COLUMNS)
                .spacing(tokens::space::XL)
                .height(Length::Shrink),
        ),
    ]
    .spacing(tokens::space::XL)
    .into()
}

pub fn brand<'a>() -> Element<'a, Message> {
    column![
        demo(
            "MARK",
            super::hstack(vec![
                labelled(logo(128.0), "128"),
                labelled(logo(64.0), "64"),
                labelled(logo(32.0), "32"),
                labelled(logo(20.0), "20"),
                labelled(logo(16.0), "16"),
            ]),
        ),
        demo(
            "MEANING",
            column![
                typography::body("Front card: your live session, with a prompt and cursor."),
                typography::body(
                    "Card behind: every other host and session waiting one click away."
                ),
                typography::body(
                    "No letters, so the mark reads the same at 16 px and as an app icon."
                ),
            ]
            .spacing(tokens::space::SM),
        ),
    ]
    .spacing(tokens::space::XL)
    .into()
}

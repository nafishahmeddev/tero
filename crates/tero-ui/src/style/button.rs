use crate::theme::{ColorExt, Theme, Tone};
use crate::tokens::radius;
use iced::widget::button::{Catalog, Status, Style};
use iced::{Background, Border, Color, border};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Class {
    /// Filled accent: the one main action on a surface.
    #[default]
    Primary,
    /// Bordered neutral.
    Secondary,
    /// No chrome until hovered.
    Ghost,
    /// Filled destructive.
    Danger,
    /// Sidebar navigation row.
    Nav {
        active: bool,
    },
    /// Session tab.
    Tab {
        active: bool,
    },
    /// A tab on the window chrome. A session tab in front wears the
    /// accent; the safe and SFTP tabs stay neutral.
    ChromeTab {
        active: bool,
        session: bool,
    },
    /// An icon button on the window chrome.
    ChromeIcon,
    /// The caret inside a chrome tab that opens its list (the safe tab's
    /// safes): filled under the pointer and while the list shows.
    ChromeCaret {
        open: bool,
    },
    /// An icon-only tab of a panel's tab strip: muted glyph, flat
    /// rounded fill when active.
    IconTab {
        active: bool,
    },
    /// A row of a panel list (themes): soft fill when selected.
    PanelRow {
        selected: bool,
    },
    /// Option inside a segmented control.
    Segment {
        selected: bool,
    },
    /// Clickable card (host tiles).
    Card {
        selected: bool,
    },
    /// A raised card on the hosts screen: no frame at rest, a ring when
    /// selected.
    Tile {
        selected: bool,
    },
    /// The two halves of a split button: the main action and its menu.
    SplitMain,
    SplitMore,
    /// A colour-scheme swatch: a quiet frame, a strong ring when chosen.
    Swatch {
        selected: bool,
    },
    /// List row (files, snippets, menu items).
    Row {
        selected: bool,
    },
    /// Accent text without chrome.
    Link,
    /// Tinted soft button for a tone.
    Soft(Tone),
    /// An action set inside a field (Connect in the quick-connect bar):
    /// the accent's soft tint, so the one thing to do next is coloured
    /// without shouting over the field.
    Chip,
    /// A suggested request in an AI surface: a quiet pill that takes the
    /// accent's tint under the pointer.
    AiChip,
}

impl Class {
    /// The corner radius the class draws with (and its keyboard ring
    /// follows).
    pub fn radius(self) -> f32 {
        match self {
            Class::AiChip => radius::FULL,
            Class::Chip
            | Class::Segment { .. }
            | Class::Row { .. }
            | Class::Link
            | Class::ChromeCaret { .. } => radius::SM,
            Class::Card { .. } | Class::Tile { .. } | Class::Swatch { .. } => radius::LG,
            Class::Primary
            | Class::Secondary
            | Class::Ghost
            | Class::Danger
            | Class::Nav { .. }
            | Class::Tab { .. }
            | Class::ChromeTab { .. }
            | Class::ChromeIcon
            | Class::IconTab { .. }
            | Class::PanelRow { .. }
            | Class::SplitMain
            | Class::SplitMore
            | Class::Soft(_) => radius::MD,
        }
    }
}

impl Catalog for Theme {
    type Class<'a> = Class;

    fn default<'a>() -> Self::Class<'a> {
        Class::Primary
    }

    fn style(&self, class: &Class, status: Status) -> Style {
        let c = &self.colors;
        let hovered = matches!(status, Status::Hovered);
        let pressed = matches!(status, Status::Pressed);
        let disabled = matches!(status, Status::Disabled);
        let fill = |bg: Color| Some(Background::Color(bg));

        let mut s = match class {
            Class::Primary => Style {
                background: fill(if pressed {
                    c.accent_pressed
                } else if hovered {
                    c.accent_hover
                } else {
                    c.accent.solid
                }),
                text_color: c.accent.on_solid,
                border: border::rounded(class.radius())
                    .color(Color::WHITE.alpha(0.10))
                    .width(1),
                shadow: Default::default(),
                snap: true,
            },
            Class::Danger => Style {
                background: fill(if pressed || hovered {
                    c.danger.solid.mix(Color::BLACK, 0.12)
                } else {
                    c.danger.solid
                }),
                text_color: c.danger.on_solid,
                border: border::rounded(class.radius()),
                shadow: Default::default(),
                snap: true,
            },
            Class::Secondary => Style {
                background: fill(if pressed {
                    c.surface_4
                } else if hovered {
                    c.surface_3
                } else {
                    c.surface_2
                }),
                text_color: c.text,
                border: border::rounded(class.radius())
                    .color(if hovered { c.border_strong } else { c.border })
                    .width(1),
                shadow: Default::default(),
                snap: true,
            },
            Class::Chip => Style {
                background: fill(if disabled {
                    c.surface_3
                } else if pressed {
                    c.accent.soft.scale_alpha(2.0)
                } else if hovered {
                    c.accent.soft.scale_alpha(1.5)
                } else {
                    c.accent.soft
                }),
                text_color: if disabled {
                    c.text_disabled
                } else {
                    c.accent.solid
                },
                border: border::rounded(class.radius()),
                ..Style::default()
            },
            Class::Ghost => Style {
                background: (hovered || pressed).then_some(Background::Color(if pressed {
                    c.surface_4
                } else {
                    c.surface_3
                })),
                text_color: if hovered { c.text } else { c.text_secondary },
                border: border::rounded(class.radius()),
                ..Style::default()
            },
            // The current page is raised as a card is (card colour, a
            // hairline); the others are quiet until the pointer is on them.
            Class::Nav { active } => Style {
                background: if *active {
                    fill(c.surface_2)
                } else if hovered || pressed {
                    fill(c.surface_3)
                } else {
                    None
                },
                text_color: if *active || hovered {
                    c.text
                } else {
                    c.text_secondary
                },
                border: if *active {
                    border::rounded(class.radius())
                        .width(1)
                        .color(c.border_subtle)
                } else {
                    border::rounded(class.radius())
                },
                ..Style::default()
            },
            Class::ChromeTab { active, session } => {
                let k = &self.chrome;
                Style {
                    // Raised in front, a soft fill under the pointer, bare
                    // at rest (the safe and SFTP segments rest on their
                    // track, session tabs on the band itself).
                    background: if *active {
                        fill(k.tab_active)
                    } else if hovered || pressed {
                        fill(if *session { k.tab } else { k.tab_hover })
                    } else {
                        None
                    },
                    text_color: if *active || hovered {
                        k.text
                    } else {
                        k.text_muted
                    },
                    border: border::rounded(class.radius()),
                    ..Style::default()
                }
            }
            Class::ChromeIcon => {
                let k = &self.chrome;
                Style {
                    background: (hovered || pressed).then_some(Background::Color(k.tab_hover)),
                    text_color: if hovered { k.text } else { k.text_muted },
                    border: border::rounded(class.radius()),
                    ..Style::default()
                }
            }
            Class::ChromeCaret { open } => {
                let k = &self.chrome;
                let lit = *open || hovered || pressed;
                Style {
                    background: lit.then_some(Background::Color(k.tab_hover)),
                    text_color: if lit { k.text } else { k.text_muted },
                    border: border::rounded(class.radius()),
                    ..Style::default()
                }
            }
            Class::Tab { active } => Style {
                background: if *active {
                    fill(c.bg)
                } else if hovered {
                    fill(c.surface_2)
                } else {
                    None
                },
                text_color: if *active || hovered {
                    c.text
                } else {
                    c.text_muted
                },
                border: Border {
                    radius: radius::MD.into(),
                    width: 1.0,
                    color: if *active {
                        c.border
                    } else {
                        Color::TRANSPARENT
                    },
                },
                ..Style::default()
            },
            // The current tab is raised: a card-coloured square with a
            // hairline and the glyph in the accent; the others are quiet.
            Class::IconTab { active } => Style {
                background: if *active {
                    fill(c.surface_2)
                } else if hovered || pressed {
                    fill(c.surface_3)
                } else {
                    None
                },
                text_color: if *active {
                    c.accent.solid
                } else if hovered {
                    c.text
                } else {
                    c.text_muted
                },
                border: if *active {
                    border::rounded(class.radius())
                        .width(1)
                        .color(c.border_subtle)
                } else {
                    border::rounded(class.radius())
                },
                ..Style::default()
            },
            Class::PanelRow { selected } => Style {
                background: if *selected {
                    fill(c.surface_3)
                } else if hovered || pressed {
                    fill(c.surface_2)
                } else {
                    None
                },
                text_color: c.text,
                border: border::rounded(class.radius()),
                ..Style::default()
            },
            Class::Segment { selected } => Style {
                background: if *selected {
                    fill(c.surface_4)
                } else if hovered {
                    fill(c.surface_3)
                } else {
                    None
                },
                text_color: if *selected || hovered {
                    c.text
                } else {
                    c.text_secondary
                },
                border: border::rounded(class.radius()),
                ..Style::default()
            },
            Class::Card { selected } => Style {
                background: fill(if hovered || pressed {
                    c.surface_3
                } else {
                    c.surface_2
                }),
                text_color: c.text,
                border: border::rounded(class.radius())
                    .width(1)
                    .color(if *selected {
                        c.accent.solid
                    } else if hovered {
                        c.border_strong
                    } else {
                        c.border_subtle
                    }),
                shadow: Default::default(),
                snap: true,
            },
            Class::SplitMain | Class::SplitMore => {
                let left = matches!(class, Class::SplitMain);
                let r = radius::MD;
                Style {
                    background: fill(if pressed {
                        c.surface_4.mix(c.text, 0.12)
                    } else if hovered {
                        c.surface_4.mix(c.text, 0.06)
                    } else {
                        c.surface_4
                    }),
                    text_color: c.text,
                    border: border::rounded(if left {
                        border::Radius::default().left(r)
                    } else {
                        border::Radius::default().right(r)
                    }),
                    shadow: Default::default(),
                    snap: true,
                }
            }
            Class::Tile { selected } => Style {
                background: fill(if pressed {
                    c.surface_4
                } else if hovered {
                    c.surface_3
                } else {
                    c.surface_2
                }),
                text_color: c.text,
                // Every card has a hairline edge in both modes (Tero's
                // glass edge); it firms up under the pointer and turns to
                // the accent ring when selected.
                border: if *selected {
                    border::rounded(class.radius())
                        .width(crate::tokens::size::RING)
                        .color(c.accent.solid)
                } else {
                    border::rounded(class.radius())
                        .width(1)
                        .color(if hovered || pressed {
                            c.border
                        } else {
                            c.border_subtle
                        })
                },
                shadow: iced::Shadow::default(),
                snap: true,
            },
            Class::Swatch { selected } => Style {
                background: fill(if hovered || pressed {
                    c.surface_3
                } else {
                    c.surface_2
                }),
                text_color: c.text,
                border: border::rounded(class.radius())
                    .width(if *selected { 2 } else { 1 })
                    .color(if *selected {
                        c.accent.solid
                    } else if hovered {
                        c.border_strong
                    } else {
                        c.border_subtle
                    }),
                shadow: Default::default(),
                snap: true,
            },
            Class::Row { selected } => Style {
                background: if *selected {
                    fill(c.accent.soft)
                } else if hovered || pressed {
                    fill(c.surface_3)
                } else {
                    None
                },
                text_color: c.text,
                border: border::rounded(class.radius()),
                ..Style::default()
            },
            Class::Link => Style {
                background: None,
                text_color: if hovered {
                    c.accent_hover
                } else {
                    c.accent.solid
                },
                ..Style::default()
            },
            Class::AiChip => Style {
                background: fill(if hovered || pressed {
                    c.accent.soft
                } else {
                    c.surface_2
                }),
                text_color: if hovered || pressed {
                    c.accent.solid
                } else {
                    c.text_secondary
                },
                border: border::rounded(class.radius()).color(c.border).width(1),
                ..Style::default()
            },
            Class::Soft(tone) => {
                let t = self.tone(*tone);
                Style {
                    background: fill(if hovered || pressed {
                        t.soft.alpha(t.soft.a * 1.6)
                    } else {
                        t.soft
                    }),
                    text_color: t.solid,
                    border: border::rounded(class.radius()),
                    ..Style::default()
                }
            }
        };

        if disabled {
            s.text_color = c.text_disabled;
            if let Some(Background::Color(bg)) = s.background {
                s.background = Some(Background::Color(match class {
                    Class::Primary | Class::Danger => c.surface_3,
                    _ => bg,
                }));
            }
        }
        s
    }
}

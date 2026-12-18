use crate::theme::ai::AiLook;
use crate::theme::{Theme, Tone};
use crate::tokens::{self, radius};
use iced::widget::container::{Catalog, Style};
use iced::{Background, Color, border};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Class {
    #[default]
    Transparent,
    /// Window background.
    App,
    /// The ring around an AI surface (the prompt bar, a live answer): the
    /// AI gradient turned to `angle` (Aurora) or the accent (Halo), with a
    /// glow at `glow` of its strength while `active`. Its content sits on
    /// [`Class::AiSurface`] one ring-width in.
    AiRing {
        look: AiLook,
        angle: f32,
        glow: f32,
        active: bool,
    },
    /// Aurora's outer light: an Iris glow around the ring, at `glow` of
    /// its strength. It draws nothing else.
    AiHalo {
        glow: f32,
    },
    /// A thinking dot: the AI gradient's colour at `at`, at `alpha`.
    AiDot {
        at: f32,
        alpha: f32,
    },
    /// The surface inside an [`Class::AiRing`].
    AiSurface,
    /// The assistant's mark: the AI gradient (Aurora) or the accent's tint
    /// (Halo), round.
    AiMark(AiLook),
    /// What the person asked: the accent's tint, the corner nearest them
    /// tucked in.
    BubbleMine,
    /// The assistant's answer: a card, its corner by the mark tucked in.
    BubbleTheirs,
    /// Sidebar / secondary panels.
    Panel,
    /// Grouped content on a panel.
    Card,
    /// Card that floats (popovers, menus).
    Raised,
    /// The surface a list of items sits on: the same fill, hairline edge
    /// and radius as an item card, so a list reads as one card.
    ListCard,
    /// Terminal and code surfaces.
    Sunken,
    /// Dialog body.
    Modal,
    /// Dimmed backdrop behind a modal.
    Scrim,
    /// The large dialog's section list: a step down from its surface.
    DialogNav,
    Tooltip,
    /// Rounded rectangle tag.
    Badge(Tone),
    /// Fully round pill.
    Pill(Tone),
    /// Icon tile / avatar.
    Avatar(Tone),
    Toast(Tone),
    /// Keyboard shortcut chip.
    Kbd,
    /// Track behind a segmented control.
    SegmentTrack,
    /// A panel that floats beside the terminal, framed like a pane.
    SidePanel,
    /// The right-hand pane where things are made and edited.
    SidePane,
    /// A filled block of fields inside a side pane.
    FormSection,
    /// A tile filled with a brand colour (an OS).
    Brand(iced::Color),
    /// A tile on the soft tint of a tone.
    /// A tile filled with a tone's solid colour (key and fingerprint
    /// tiles), its glyph in white.
    Solid(Tone),
    Tint(Tone),
    /// One step's pill in first run's progress: the accent once reached.
    Progress {
        reached: bool,
    },
    /// One segment of a meter: the tone's colour when lit, a quiet well
    /// when not.
    MeterSegment(Option<Tone>),
    /// A short note set apart on the tone's tint (a warning that matters).
    Notice(Tone),
    /// Input-looking wrapper (search fields with icons).
    Field {
        focused: bool,
    },
    /// Horizontal tab strip.
    TabBar,
    /// The band above a screen's content: its search and toolbar.
    Band,
    /// The window chrome band.
    Chrome,
    /// A hairline divider on the chrome.
    /// Under a session tab's close button while the pointer is on the
    /// tab: the title fades into the tab's hover fill.
    ChromeCloseVeil,
    /// The track of the safe and SFTP segmented control.
    ChromeHome,
    /// The accent line along the foot of the session tab in front.
    ChromeMarker,
    /// The soft edge of a scrolled tab strip: the chrome's colour fading
    /// out toward the tabs, on the left (`true`) or right edge.
    ChromeFade {
        left: bool,
    },
    /// Selected/highlighted region.
    Highlight,
    /// One pane of a split terminal view; the focused one is outlined.
    Pane {
        focused: bool,
    },
    /// Solid fill with an arbitrary colour (colour swatches, previews).
    Fill(Color),
    /// A rounded bar of colour, no frame (scheme thumbnails).
    Bar(Color),
    /// A scheme thumbnail: its background, a hairline frame.
    Thumb(Color),
    /// Neutral outlined block with a given corner radius (shape previews).
    Shape(f32),
}

impl Catalog for Theme {
    type Class<'a> = Class;

    fn default<'a>() -> Self::Class<'a> {
        Class::Transparent
    }

    fn style(&self, class: &Class) -> Style {
        let c = &self.colors;
        let bg = |col: Color| Some(Background::Color(col));
        match class {
            Class::Transparent => Style::default(),
            Class::AiRing {
                look,
                angle,
                glow,
                active,
            } => {
                let ai = self.ai();
                let ring: Background = match (look, active) {
                    (AiLook::Aurora, _) => {
                        let fade = |col: Color| {
                            if *active {
                                col
                            } else {
                                col.scale_alpha(tokens::ai::REST_ALPHA)
                            }
                        };
                        Background::Gradient(
                            iced::gradient::Linear::new(*angle)
                                .add_stop(0.0, fade(ai.start))
                                .add_stop(0.5, fade(ai.end))
                                .add_stop(1.0, fade(ai.start))
                                .into(),
                        )
                    }
                    (AiLook::Halo, true) => Background::Color(ai.start),
                    (AiLook::Halo, false) => Background::Color(ai.rest),
                };
                let spread = match look {
                    AiLook::Aurora => tokens::ai::GLOW_AURORA,
                    AiLook::Halo => tokens::ai::GLOW_HALO,
                };
                Style {
                    background: Some(ring),
                    border: border::rounded(radius::LG + tokens::ai::RING),
                    shadow: if *active {
                        iced::Shadow {
                            color: ai.glow.scale_alpha(*glow),
                            offset: iced::Vector::ZERO,
                            blur_radius: spread,
                        }
                    } else {
                        iced::Shadow::default()
                    },
                    ..Style::default()
                }
            }
            Class::AiHalo { glow } => {
                let ai = self.ai();
                Style {
                    border: border::rounded(radius::LG + tokens::ai::RING),
                    shadow: iced::Shadow {
                        color: Color {
                            a: ai.glow.a,
                            ..ai.end
                        }
                        .scale_alpha(*glow),
                        offset: iced::Vector::ZERO,
                        blur_radius: tokens::ai::GLOW_AURORA * tokens::ai::AURORA_OUTER,
                    },
                    ..Style::default()
                }
            }
            Class::AiDot { at, alpha } => Style {
                background: bg(self.ai().at(*at).scale_alpha(*alpha)),
                border: border::rounded(radius::FULL),
                ..Style::default()
            },
            Class::AiSurface => Style {
                background: bg(c.surface_2),
                text_color: Some(c.text),
                border: border::rounded(radius::LG),
                ..Style::default()
            },
            Class::AiMark(look) => {
                let ai = self.ai();
                Style {
                    background: Some(match look {
                        AiLook::Aurora => Background::Gradient(
                            iced::gradient::Linear::new(3.0 * std::f32::consts::FRAC_PI_4)
                                .add_stop(0.0, ai.start)
                                .add_stop(1.0, ai.end)
                                .into(),
                        ),
                        AiLook::Halo => Background::Color(c.accent.soft),
                    }),
                    text_color: Some(match look {
                        AiLook::Aurora => ai.on_gradient,
                        AiLook::Halo => c.accent.solid,
                    }),
                    border: border::rounded(radius::FULL),
                    ..Style::default()
                }
            }
            Class::BubbleMine => Style {
                background: bg(c.accent.soft),
                text_color: Some(c.text),
                border: border::rounded(border::Radius {
                    top_left: radius::LG,
                    top_right: radius::LG,
                    bottom_right: radius::XS,
                    bottom_left: radius::LG,
                }),
                ..Style::default()
            },
            Class::BubbleTheirs => Style {
                background: bg(c.surface_2),
                text_color: Some(c.text),
                border: border::rounded(border::Radius {
                    top_left: radius::XS,
                    top_right: radius::LG,
                    bottom_right: radius::LG,
                    bottom_left: radius::LG,
                })
                .color(c.border_subtle)
                .width(1),
                ..Style::default()
            },
            Class::App => Style {
                background: bg(c.bg),
                text_color: Some(c.text),
                ..Style::default()
            },
            Class::Panel => Style {
                background: bg(c.surface_1),
                text_color: Some(c.text),
                ..Style::default()
            },
            Class::Card => Style {
                background: bg(c.surface_2),
                border: border::rounded(radius::LG),
                shadow: Default::default(),
                ..Style::default()
            },
            Class::ListCard => Style {
                background: bg(c.surface_2),
                border: border::rounded(radius::LG).color(c.border_subtle).width(1),
                shadow: Default::default(),
                ..Style::default()
            },
            Class::Raised => Style {
                background: bg(c.surface_2),
                border: border::rounded(radius::LG).color(c.border).width(1),
                shadow: Default::default(),
                ..Style::default()
            },
            Class::Sunken => Style {
                background: bg(c.sunken),
                border: border::rounded(radius::LG).color(c.border_subtle).width(1),
                ..Style::default()
            },
            Class::Modal => Style {
                background: bg(c.surface_2),
                text_color: Some(c.text),
                border: border::rounded(radius::XL).color(c.border).width(1),
                shadow: Default::default(),
                ..Style::default()
            },
            Class::DialogNav => Style {
                background: bg(c.surface_1),
                border: border::rounded(border::left(radius::XL)),
                ..Style::default()
            },
            Class::Scrim => Style {
                background: bg(c.scrim),
                ..Style::default()
            },
            Class::Tooltip => Style {
                background: bg(c.surface_4),
                text_color: Some(c.text),
                border: border::rounded(radius::SM).color(c.border).width(1),
                shadow: Default::default(),
                ..Style::default()
            },
            Class::Badge(t) | Class::Pill(t) => {
                let tc = self.tone(*t);
                Style {
                    background: bg(tc.soft),
                    text_color: Some(tc.solid),
                    border: border::rounded(if matches!(class, Class::Pill(_)) {
                        radius::FULL
                    } else {
                        radius::XS
                    }),
                    ..Style::default()
                }
            }
            Class::Avatar(t) => {
                let tc = self.tone(*t);
                Style {
                    background: bg(tc.soft),
                    text_color: Some(tc.solid),
                    border: border::rounded(radius::MD).color(c.border_subtle).width(1),
                    ..Style::default()
                }
            }
            Class::Toast(t) => {
                let tc = self.tone(*t);
                Style {
                    background: bg(c.surface_2),
                    text_color: Some(c.text),
                    border: border::rounded(radius::LG)
                        .color(if *t == Tone::Neutral {
                            c.border
                        } else {
                            tc.solid.scale_alpha(0.35)
                        })
                        .width(1),
                    shadow: Default::default(),
                    ..Style::default()
                }
            }
            Class::Kbd => Style {
                background: bg(c.surface_3),
                text_color: Some(c.text_secondary),
                border: border::rounded(radius::XS).color(c.border).width(1),
                ..Style::default()
            },
            Class::Brand(col) => Style {
                background: bg(*col),
                border: border::rounded(radius::TILE),
                ..Style::default()
            },
            Class::Solid(t) => Style {
                background: bg(self.tone(*t).solid),
                border: border::rounded(radius::TILE),
                ..Style::default()
            },
            Class::Tint(t) => Style {
                background: bg(self.tone(*t).soft),
                border: border::rounded(radius::TILE),
                ..Style::default()
            },
            Class::Progress { reached } => Style {
                background: bg(if *reached { c.accent.solid } else { c.border }),
                border: border::rounded(radius::FULL),
                ..Style::default()
            },
            Class::MeterSegment(tone) => Style {
                background: bg(match tone {
                    Some(t) => self.tone(*t).solid,
                    None => c.surface_4,
                }),
                border: border::rounded(radius::FULL),
                ..Style::default()
            },
            Class::Notice(t) => Style {
                background: bg(self.tone(*t).soft),
                text_color: Some(c.text),
                border: border::rounded(radius::MD),
                ..Style::default()
            },

            // The editing pane sits one layer up from the window, with a
            // hairline where it meets the page; its sections are cards on
            // it.
            Class::SidePane => Style {
                background: bg(c.surface_1),
                text_color: Some(c.text),
                border: border::width(1).color(c.border_subtle),
                ..Style::default()
            },
            Class::FormSection => Style {
                background: bg(c.surface_2),
                border: border::rounded(radius::LG).width(1).color(c.border_subtle),
                ..Style::default()
            },
            Class::SidePanel => Style {
                background: bg(c.surface_1),
                text_color: Some(c.text),
                border: border::rounded(radius::LG),
                ..Style::default()
            },
            // A field's well and hairline, so a track (segmented, stepper)
            // reads as a control on any surface, a card's included.
            Class::SegmentTrack => Style {
                background: bg(c.surface_1),
                border: border::rounded(radius::MD).color(c.border).width(1),
                ..Style::default()
            },
            Class::Field { focused } => Style {
                background: bg(c.surface_1),
                border: border::rounded(radius::MD)
                    .color(if *focused { c.accent.solid } else { c.border })
                    .width(1),
                ..Style::default()
            },
            Class::Band => Style {
                background: bg(c.surface_1),
                text_color: Some(c.text),
                ..Style::default()
            },
            Class::Chrome => Style {
                background: bg(self.chrome.bg),
                text_color: Some(self.chrome.text),
                ..Style::default()
            },
            Class::ChromeFade { left } => {
                let solid = self.chrome.bg;
                let clear = Color { a: 0.0, ..solid };
                // Angles run clockwise from "up": π/2 paints left → right.
                let (from, to) = if *left {
                    (solid, clear)
                } else {
                    (clear, solid)
                };
                Style {
                    background: Some(Background::Gradient(
                        iced::gradient::Linear::new(std::f32::consts::FRAC_PI_2)
                            .add_stop(0.0, from)
                            .add_stop(1.0, to)
                            .into(),
                    )),
                    ..Style::default()
                }
            }
            Class::ChromeCloseVeil => {
                let solid = self.chrome.tab;
                let clear = Color { a: 0.0, ..solid };
                Style {
                    background: Some(Background::Gradient(
                        iced::gradient::Linear::new(std::f32::consts::FRAC_PI_2)
                            .add_stop(0.0, clear)
                            .add_stop(tokens::layout::CHROME_VEIL_SOLID, solid)
                            .into(),
                    )),
                    border: border::rounded(border::right(radius::MD)),
                    ..Style::default()
                }
            }
            Class::ChromeHome => Style {
                background: bg(self.chrome.tab),
                border: border::rounded(radius::MD + tokens::inset::CHROME_HOME),
                ..Style::default()
            },
            Class::ChromeMarker => Style {
                background: bg(self.chrome.accent),
                border: border::rounded(radius::FULL),
                ..Style::default()
            },
            Class::TabBar => Style {
                background: bg(c.surface_1),
                ..Style::default()
            },
            Class::Bar(col) => Style {
                background: bg(*col),
                border: border::rounded(radius::FULL),
                ..Style::default()
            },
            Class::Thumb(col) => Style {
                background: bg(*col),
                border: border::rounded(radius::SM).color(c.border).width(1),
                ..Style::default()
            },
            Class::Fill(col) => Style {
                background: bg(*col),
                border: border::rounded(radius::MD).color(c.border).width(1),
                ..Style::default()
            },
            Class::Shape(r) => Style {
                background: bg(c.surface_3),
                border: border::rounded(*r).color(c.border_strong).width(1),
                ..Style::default()
            },
            Class::Pane { focused } => Style {
                background: bg(c.bg),
                border: border::rounded(radius::MD)
                    // A calm accent line, not a glow: focus without noise.
                    .color(if *focused {
                        c.accent.solid.scale_alpha(tokens::alpha::FOCUS_FRAME)
                    } else {
                        c.border_subtle
                    })
                    .width(1),
                ..Style::default()
            },
            Class::Highlight => Style {
                background: bg(c.accent.soft),
                border: border::rounded(radius::MD),
                ..Style::default()
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::schemes;

    /// Two panes in contrasting schemes, one theme each (as the app gives
    /// every pane its own): each card's fill and frame come from its own
    /// scheme, never from the other pane's.
    #[test]
    fn each_pane_card_wears_its_own_scheme() {
        let base = Theme::night();
        let dark = schemes::find("tero-night").map(|s| s.colors);
        let light = schemes::find("kanagawa-lotus").map(|s| s.colors);
        let (Some(dark), Some(light)) = (dark, light) else {
            panic!("schemes missing");
        };
        for (colors, other) in [(dark, light), (light, dark)] {
            let theme = base.for_session(&colors);
            for focused in [true, false] {
                let card = theme.style(&Class::Pane { focused });
                assert_eq!(card.background, Some(Background::Color(colors.background)));
                assert_ne!(card.background, Some(Background::Color(other.background)));
                let frame = if focused {
                    theme
                        .colors
                        .accent
                        .solid
                        .scale_alpha(tokens::alpha::FOCUS_FRAME)
                } else {
                    theme.colors.border_subtle
                };
                assert_eq!(card.border.color, frame);
            }
        }
    }
}

use crate::theme::{ColorExt, Theme, Tone};
use crate::tokens::{self, radius};
use iced::widget::container::{Catalog, Style};
use iced::{Background, Color, border};

/// How much of the accent the conversation's line has: there to follow,
/// never louder than the text beside it.
const RAIL: f32 = 0.45;

/// The conversation's line, beside a terminal's own rows too.
pub fn rail(theme: &Theme) -> Color {
    let c = &theme.colors;
    c.band.mix(c.accent.solid, RAIL)
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Class {
    #[default]
    Transparent,
    /// Window background.
    App,
    /// An AI answer between a terminal's lines.
    AiBand,
    /// The line that joins a conversation in the terminal.
    Rail,
    /// The dot where it begins.
    RailStart,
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
    /// A one-pixel rule in the faint border colour.
    Hairline,
    /// A scheme thumbnail: its background, a hairline frame.
    Thumb(Color),
    /// Text in a colour of the person's scheme (a highlight word as it
    /// will look), no surface of its own.
    Ink(Color),
    /// A colour to choose, as a round dot; `ring` circles the chosen one.
    ColourDot {
        fill: Color,
        ring: Option<Color>,
    },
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
            Class::AiBand => Style {
                background: bg(c.band),
                text_color: Some(c.text),
                ..Style::default()
            },
            Class::Rail => Style {
                background: bg(rail(self)),
                ..Style::default()
            },
            Class::RailStart => Style {
                background: bg(c.accent.solid),
                border: border::rounded(radius::FULL),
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
            Class::Hairline => Style {
                background: bg(c.border_subtle),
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
            Class::Ink(col) => Style {
                text_color: Some(*col),
                ..Style::default()
            },
            Class::ColourDot { fill, ring } => Style {
                background: bg(*fill),
                border: border::rounded(radius::FULL)
                    .color(ring.unwrap_or(Color::TRANSPARENT))
                    .width(if ring.is_some() {
                        tokens::size::COLOUR_DOT_RING
                    } else {
                        0.0
                    }),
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

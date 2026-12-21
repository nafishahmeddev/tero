//! Words to highlight in a terminal's output, listed the way they will
//! look: each word in its colour on the scheme's own background, with the
//! four colours to choose from beside it. The colours are the scheme's
//! own red, yellow, green and blue, so a word follows the scheme it is
//! shown in.
use super::{Button, tip};
use crate::style::button::Class as Btn;
use crate::style::container::Class;
use crate::theme::TerminalColors;
use crate::{Element, Icon, fonts, tokens};
use iced::widget::tooltip::Position;
use iced::widget::{Column, button, container, row, space, text};
use iced::{Length, alignment};

/// A highlight's colour: one of the scheme's four.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Hue {
    #[default]
    Red,
    Yellow,
    Green,
    Blue,
}

impl Hue {
    pub const ALL: [Hue; 4] = [Hue::Red, Hue::Yellow, Hue::Green, Hue::Blue];

    /// Its place among the scheme's sixteen colours.
    pub fn ansi(self) -> usize {
        match self {
            Hue::Red => 1,
            Hue::Green => 2,
            Hue::Yellow => 3,
            Hue::Blue => 4,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Hue::Red => "Red",
            Hue::Yellow => "Yellow",
            Hue::Green => "Green",
            Hue::Blue => "Blue",
        }
    }
}

/// The highlights in `colors`, one row each: the word as it will look,
/// its colours, and its remove.
pub fn highlight_list<'a, M: Clone + 'a>(
    colors: &TerminalColors,
    words: impl IntoIterator<Item = (String, Hue)>,
    on_hue: impl Fn(usize, Hue) -> M,
    on_remove: impl Fn(usize) -> M,
) -> Element<'a, M> {
    let mut list = Column::new();
    for (i, (word, hue)) in words.into_iter().enumerate() {
        let mut dots = row![].spacing(tokens::space::XS);
        for h in Hue::ALL {
            // The chosen colour wears a ring in the scheme's text colour,
            // a gap away from the dot, so the dot's own colour stays whole.
            let dot = container(
                container(space())
                    .width(tokens::size::COLOUR_DOT)
                    .height(tokens::size::COLOUR_DOT)
                    .class(Class::ColourDot {
                        fill: colors.ansi[h.ansi()],
                        ring: None,
                    }),
            )
            .padding(tokens::size::COLOUR_DOT_RING + tokens::space::XXS)
            .class(Class::ColourDot {
                fill: iced::Color::TRANSPARENT,
                ring: (h == hue).then_some(colors.foreground),
            });
            let pick = super::reachable(
                button(dot)
                    .padding(0)
                    .class(Btn::Ghost)
                    .on_press(on_hue(i, h)),
            )
            .radius(tokens::radius::FULL);
            dots = dots.push(tip(pick, h.name(), Position::Top));
        }
        let remove = tip(
            Button::icon_only(Icon::Close).on_press(on_remove(i)),
            "Remove",
            Position::Top,
        );
        list = list.push(
            container(
                row![
                    container(text(word).font(fonts::MONO).size(tokens::text::MONO))
                        .width(Length::Fill)
                        .class(Class::Ink(colors.ansi[hue.ansi()])),
                    dots,
                    remove,
                ]
                .spacing(tokens::space::MD)
                .align_y(alignment::Vertical::Center),
            )
            .padding(tokens::inset::HIGHLIGHT_ROW),
        );
    }
    // The rows join on purpose, like a terminal's lines.
    container(container(list).id(crate::headless::JOINED))
        .padding(tokens::space::XS)
        .width(Length::Fill)
        .class(Class::Fill(colors.background))
        .into()
}

#[cfg(test)]
mod tests {
    use super::Hue;

    #[test]
    fn each_hue_is_its_own_scheme_colour() {
        let mut seen: Vec<_> = Hue::ALL.iter().map(|h| h.ansi()).collect();
        seen.sort_unstable();
        assert_eq!(seen, [1, 2, 3, 4]);
    }
}

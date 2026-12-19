//! What every answer is held to: how a command's risk is shown, and the
//! exact text sent off this computer with its secrets masked.
use super::{badge, typography};
use crate::style::{container::Class, text::Class as TextClass};
use crate::{Element, Icon, Theme, Tone, fonts, tokens};
use iced::widget::text::{Span, Wrapping};
use iced::widget::{container, rich_text, row, scrollable, span};
use iced::{Font, Length, alignment, border};

/// What running a suggested command can do, as Tero's own rules rate it
/// (never the model).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Risk {
    /// Reads only.
    #[default]
    Safe,
    /// Changes files, services or settings.
    Changes,
    /// Cannot be taken back.
    Danger,
}

impl Risk {
    /// The badge's words, none while safe.
    pub const fn badge(self) -> Option<&'static str> {
        match self {
            Risk::Safe => None,
            Risk::Changes => Some("Can change the system"),
            Risk::Danger => Some("Can't be undone"),
        }
    }

    const fn tone(self) -> Tone {
        match self {
            Risk::Safe => Tone::Neutral,
            Risk::Changes => Tone::Warning,
            Risk::Danger => Tone::Danger,
        }
    }
}

/// The badge for `risk`, with the rule's reason beside it; nothing for a
/// safe command.
pub fn risk_line<'a, M: 'a>(risk: Risk, reason: Option<&'a str>) -> Option<Element<'a, M>> {
    let words = risk.badge()?;
    let mut line = row![badge(words, risk.tone())]
        .spacing(tokens::space::SM)
        .align_y(alignment::Vertical::Center);
    if let Some(r) = reason {
        let why = typography::small(r);
        line = line.push(if risk == Risk::Danger {
            why.class(TextClass::Tone(Tone::Danger))
        } else {
            why
        });
    }
    Some(line.into())
}

/// The exact text that will be sent, in the terminal font, each `mark`
/// shown as a quiet "secret" chip so what was taken out is plain to see.
/// Long text scrolls inside a well.
pub fn sent_text<'a, M: 'a>(theme: &Theme, text: &'a str, mark: &'a str) -> Element<'a, M> {
    let c = &theme.colors;
    let mut spans: Vec<Span<'a, (), Font>> = vec![];
    for (i, piece) in text.split(mark).enumerate() {
        if i > 0 {
            spans.push(
                span("secret")
                    .font(fonts::UI_MEDIUM)
                    .color(c.text_secondary)
                    .background(c.surface_3)
                    .border(border::rounded(tokens::radius::XS))
                    .padding(tokens::inset::CODE_SPAN),
            );
        }
        if !piece.is_empty() {
            spans.push(span(piece).font(fonts::MONO).color(c.text_secondary));
        }
    }
    container(
        scrollable(
            container(
                rich_text(spans)
                    .size(tokens::text::SMALL)
                    .wrapping(Wrapping::WordOrGlyph),
            )
            .padding(tokens::space::MD)
            .width(Length::Fill),
        )
        .height(Length::Shrink),
    )
    .max_height(tokens::layout::SENT_PREVIEW_HEIGHT)
    .width(Length::Fill)
    .class(Class::Sunken)
    .into()
}

/// The title bar's mark while AI is on: where text goes (this Mac, a
/// server, a service), with the model in its tooltip. It opens
/// Settings › AI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Destination {
    ThisComputer,
    LocalServer,
    Cloud,
}

impl Destination {
    pub const fn icon(self) -> Icon {
        match self {
            Destination::ThisComputer => Icon::ThisComputer,
            Destination::LocalServer => Icon::Host,
            Destination::Cloud => Icon::Cloud,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_risky_commands_carry_a_badge() {
        assert_eq!(Risk::Safe.badge(), None);
        assert_eq!(Risk::Changes.badge(), Some("Can change the system"));
        assert_eq!(Risk::Danger.badge(), Some("Can't be undone"));
        assert!(risk_line::<()>(Risk::Safe, Some("x")).is_none());
    }
}

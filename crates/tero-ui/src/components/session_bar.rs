//! What a session says about its connection, around its terminal.
//!
//! - [`session_bar`]: the pane's foot while its terminal isn't live
//!   (reconnecting, waiting for you, stopped, ended): what leads it (the
//!   way, drawn in one line, or a status dot), the words, an optional
//!   field, then its actions. It shows only while no shell is attached,
//!   so it never resizes a running program.
//! - [`session_divider`]: a quiet line between the old output and the
//!   new after a reconnect, its words at the left.
//! - [`session_question`]: a card at the foot of a live terminal for a
//!   question a program raised (copy to the clipboard), with a glimpse of
//!   what it concerns. It floats over the output instead of taking rows,
//!   so the program keeps its size.
//! - [`link_hint`]: where the link under the pointer goes, while ⌘ is
//!   held over it, in the terminal's top right corner.
use super::typography;
use crate::style::container::Class;
use crate::style::text::Class as TextClass;
use crate::{Element, Icon, tokens};
use iced::widget::{column, container, row, space};
use iced::{Length, alignment};

/// The foot of a pane whose terminal isn't live, under a hairline that
/// joins it to the terminal: `lead` ([`route_line`](super::route_line)
/// while the way matters, else a status dot), the words, then `field` (a
/// password) and the actions.
pub fn session_bar<'a, M: 'a>(
    lead: impl Into<Element<'a, M>>,
    words: impl Into<String>,
    field: Option<Element<'a, M>>,
    actions: Vec<Element<'a, M>>,
) -> Element<'a, M> {
    let mut line = row![
        lead.into(),
        typography::body(words.into()).class(TextClass::Secondary)
    ]
    .spacing(tokens::space::MD)
    .align_y(alignment::Vertical::Center)
    .width(Length::Fill);
    line = line.push(space::horizontal());
    if let Some(f) = field {
        line = line.push(container(f).width(tokens::layout::SESSION_BAR_FIELD));
    }
    for a in actions {
        line = line.push(a);
    }
    column![
        hairline(),
        container(line.spacing(tokens::space::SM))
            .padding([0.0, tokens::space::LG])
            .center_y(tokens::layout::SESSION_FOOT)
    ]
    .into()
}

fn hairline<'a, M: 'a>() -> Element<'a, M> {
    container(space())
        .width(Length::Fill)
        .height(tokens::space::HAIRLINE)
        .class(Class::Hairline)
        .into()
}

/// The start of what a program would copy, for [`session_question`]:
/// its first `lines` lines that have words, each cut at `width`
/// characters with "…", and how many lines follow them.
pub fn glimpse(text: &str, lines: usize, width: usize) -> (String, usize) {
    let all: Vec<&str> = text
        .lines()
        .map(str::trim_end)
        .skip_while(|l| l.trim().is_empty())
        .collect();
    let all: Vec<&str> = match all.iter().rposition(|l| !l.trim().is_empty()) {
        Some(last) => all[..=last].to_vec(),
        None => return (String::new(), 0),
    };
    let out: Vec<String> = all
        .iter()
        .take(lines)
        .map(|l| {
            let mut cut: String = l.chars().take(width).collect();
            if l.chars().count() > width {
                cut.push('…');
            }
            cut
        })
        .collect();
    (out.join("\n"), all.len().saturating_sub(lines))
}

/// Where a link goes, small, in its terminal's top right corner: what kind of
/// place it is (`icon`), then "Opens …". Never wider than a question.
pub fn link_hint<'a, M: 'a>(icon: Icon, words: impl Into<String>) -> Element<'a, M> {
    container(
        row![
            icon.view(tokens::icon::SM, TextClass::Secondary),
            typography::small(words.into()).class(TextClass::Primary),
        ]
        .spacing(tokens::space::SM)
        .align_y(alignment::Vertical::Center),
    )
    .padding(tokens::inset::CHIP)
    .max_width(tokens::layout::SESSION_QUESTION_MAX)
    .class(Class::Tooltip)
    .into()
}

/// The line between output from before a reconnect and after it.
pub fn session_divider<'a, M: 'a>(words: impl Into<String>) -> Element<'a, M> {
    row![typography::small(words.into()), hairline()]
        .spacing(tokens::space::SM)
        .align_y(alignment::Vertical::Center)
        .into()
}

/// A question a program raised, for the foot of its terminal: the words,
/// a glimpse of what it concerns (the start of the text it would copy, in
/// the terminal's type, one line), then its answers. It hugs its answers,
/// up to [`SESSION_QUESTION_MAX`](tokens::layout::SESSION_QUESTION_MAX),
/// and wraps them past that.
pub fn session_question<'a, M: 'a>(
    words: impl Into<String>,
    glimpse: Option<(String, usize)>,
    answers: Vec<Element<'a, M>>,
) -> Element<'a, M> {
    let mut body = column![typography::body(words.into())].spacing(tokens::space::MD);
    if let Some((g, more)) = glimpse {
        // The text in the terminal's type; how much more follows is
        // Tero's own words, under it in the UI type, so it never reads as
        // a line of the text.
        let mut strip = column![typography::mono_small(g).class(TextClass::Secondary)]
            .spacing(tokens::space::XS);
        match more {
            0 => {}
            1 => strip = strip.push(typography::small("and 1 more line")),
            n => strip = strip.push(typography::small(format!("and {n} more lines"))),
        }
        body = body.push(
            container(strip)
                .padding(tokens::inset::GLIMPSE)
                .width(Length::Fill)
                .class(Class::Sunken),
        );
    }
    container(
        body.push(
            row(answers)
                .spacing(tokens::space::SM)
                .wrap()
                .vertical_spacing(tokens::space::SM),
        ),
    )
    .padding(tokens::inset::TOAST)
    .max_width(tokens::layout::SESSION_QUESTION_MAX)
    .class(Class::Raised)
    .into()
}

#[cfg(test)]
mod tests {
    use super::glimpse;

    #[test]
    fn a_glimpse_is_the_first_lines_with_words() {
        let text = "\n  \nserver {\n  listen 443;\n  root /srv;\n}\n\n";
        assert_eq!(
            glimpse(text, 3, 60),
            ("server {\n  listen 443;\n  root /srv;".into(), 1)
        );
        assert_eq!(glimpse(text, 2, 60), ("server {\n  listen 443;".into(), 2));
        assert_eq!(glimpse("one line", 3, 60), ("one line".into(), 0));
        assert_eq!(glimpse("abcdef", 3, 3), ("abc…".into(), 0));
        assert_eq!(glimpse("   \n", 3, 60), (String::new(), 0));
    }
}

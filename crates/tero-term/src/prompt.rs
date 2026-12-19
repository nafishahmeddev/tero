//! The shell's prompt as it stands, drawn again elsewhere: a question
//! asked in its place keeps the prompt it is asked at.
use crate::colors::resolve;
use crate::guess::ENDS;
use crate::model::Terminal;
use alacritty_terminal::term::cell::Flags;
use iced::Color;
use iced::widget::{rich_text, span};
use tero_ui::Element;
use tero_ui::theme::TerminalStyle as Look;

/// A run of the prompt in one colour and weight.
#[derive(Debug, Clone, PartialEq)]
struct Piece {
    text: String,
    color: Color,
    bold: bool,
}

fn pieces(terminal: &Terminal, look: &Look) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    for c in terminal.cells_to_cursor() {
        let color = resolve(c.fg, &look.colors);
        let bold = c.flags.contains(Flags::BOLD);
        match out.last_mut() {
            Some(p) if (p.color, p.bold) == (color, bold) => p.text.push(c.c),
            _ => out.push(Piece {
                text: c.c.into(),
                color,
                bold,
            }),
        }
    }
    // Without the sign it ends with: the question's mark stands there.
    let trim = |out: &mut Vec<Piece>, f: fn(char) -> bool| {
        while let Some(p) = out.last_mut() {
            p.text.truncate(p.text.trim_end_matches(f).len());
            if !p.text.is_empty() {
                break;
            }
            out.pop();
        }
    };
    trim(&mut out, char::is_whitespace);
    trim(&mut out, |c| ENDS.contains(&c));
    trim(&mut out, char::is_whitespace);
    out
}

/// The prompt's last row, without the sign it ends with. `None`: there is
/// nothing but the sign.
pub fn prompt_line<'a, M: 'a>(terminal: &Terminal, look: &Look) -> Option<Element<'a, M>> {
    let all = pieces(terminal, look);
    if all.is_empty() {
        return None;
    }
    let spans: Vec<_> = all
        .into_iter()
        .map(|p| {
            span::<(), _>(p.text)
                .color(p.color)
                .font(if p.bold { look.bold } else { look.font })
        })
        .collect();
    Some(
        rich_text(spans)
            .size(look.size)
            .line_height(look.line_height)
            .wrapping(iced::widget::text::Wrapping::None)
            .into(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Options;

    #[test]
    fn the_prompt_keeps_its_colours_and_loses_its_sign() {
        let look = Look::default();
        let mut t = Terminal::new(60, 5, Options::default());
        t.feed(b"out\r\n\x1b[1;32mweb\x1b[0m:~/app$ ");
        let got = pieces(&t, &look);
        let texts: Vec<_> = got.iter().map(|p| (p.text.as_str(), p.bold)).collect();
        assert_eq!(texts, [("web", true), (":~/app", false)]);
        assert_ne!(got[0].color, got[1].color);
        let mut bare = Terminal::new(60, 5, Options::default());
        bare.feed("❯ ".as_bytes());
        assert!(pieces(&bare, &look).is_empty());
    }
}

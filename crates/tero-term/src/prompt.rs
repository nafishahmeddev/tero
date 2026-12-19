//! The shell's prompt as it stood, drawn again elsewhere: a question
//! asked in its place keeps the prompt it was asked at.
use crate::colors::resolve;
use crate::guess::ENDS;
use crate::model::Terminal;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::Color;
use iced::widget::{rich_text, span};
use tero_ui::Element;
use tero_ui::theme::TerminalStyle as Look;

/// A run of the prompt in one colour and weight.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Piece {
    text: String,
    color: Color,
    bold: bool,
}

fn pieces(terminal: &Terminal) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    for c in terminal.cells_to_cursor() {
        let color = c.fg;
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
    out
}

/// `out` without the sign it ends with: the question's mark stands there.
fn unsigned(mut out: Vec<Piece>) -> Vec<Piece> {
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

/// A prompt's last row as it stood when this was made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromptLine(Vec<Piece>);

impl PromptLine {
    /// Without the sign it ends with. `None`: there is nothing else.
    pub fn of(terminal: &Terminal) -> Option<Self> {
        let all = unsigned(pieces(terminal));
        (!all.is_empty()).then_some(Self(all))
    }

    /// All of it, up to where a command starts.
    pub fn whole(terminal: &Terminal) -> Self {
        Self(pieces(terminal))
    }

    /// In the colours and the size the terminal has now.
    pub fn view<'a, M: 'a>(&self, look: &Look) -> Element<'a, M> {
        let spans: Vec<_> = self
            .0
            .iter()
            .map(|p| {
                span::<(), _>(p.text.clone())
                    .color(resolve(p.color, &look.colors))
                    .font(if p.bold { look.bold } else { look.font })
            })
            .collect();
        rich_text(spans)
            .size(look.size)
            .line_height(look.line_height)
            .wrapping(iced::widget::text::Wrapping::None)
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Options;

    #[test]
    fn the_prompt_keeps_its_colours_and_loses_its_sign() {
        let mut t = Terminal::new(60, 5, Options::default());
        t.feed(b"out\r\n\x1b[1;32mweb\x1b[0m:~/app$ ");
        let got = PromptLine::of(&t).expect("a prompt").0;
        let texts: Vec<_> = got.iter().map(|p| (p.text.as_str(), p.bold)).collect();
        assert_eq!(texts, [("web", true), (":~/app", false)]);
        assert_ne!(got[0].color, got[1].color);
        let whole: String = PromptLine::whole(&t)
            .0
            .into_iter()
            .map(|p| p.text)
            .collect();
        assert_eq!(whole, "web:~/app$ ");
        let mut bare = Terminal::new(60, 5, Options::default());
        bare.feed("❯ ".as_bytes());
        assert!(PromptLine::of(&bare).is_none());
    }
}

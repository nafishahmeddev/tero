//! Static terminal mock used by the gallery, settings and scheme cards.
//! The live terminal is a separate widget backed by alacritty_terminal.
use crate::style::container::Class;
use crate::theme::TerminalStyle;
use crate::{Element, Theme, tokens};
use iced::Length;
use iced::widget::{column, container, rich_text, span};

/// One line of a preview: (text, ANSI colour index or `None` for the
/// foreground, bold).
pub type PreviewLine<'a> = &'a [(&'a str, Option<usize>, bool)];

/// A sample terminal in the app theme's own colours.
pub fn terminal_preview<'a, M: 'a>(theme: &Theme, lines: &[PreviewLine<'a>]) -> Element<'a, M> {
    let style = TerminalStyle {
        line_height: tokens::text::PREVIEW_LINE_HEIGHT,
        ..TerminalStyle::new(theme.terminal)
    };
    terminal_preview_styled(style, lines)
}

/// A sample terminal drawn exactly as a live one with `style` would be:
/// its font, size, line height and colours.
pub fn terminal_preview_styled<'a, M: 'a>(
    style: TerminalStyle,
    lines: &[PreviewLine<'a>],
) -> Element<'a, M> {
    let t = style.colors;
    let col = column(lines.iter().map(|segs| {
        let spans: Vec<_> = segs
            .iter()
            .map(|(s, c, bold)| {
                span::<(), _>(*s)
                    .color(c.map_or(t.foreground, |i| t.ansi[i]))
                    .font(if *bold { style.bold } else { style.font })
            })
            .collect();
        rich_text(spans)
            .size(style.size)
            .line_height(style.line_height)
            .into()
    }));
    container(col)
        .padding(tokens::space::LG)
        .width(Length::Fill)
        .height(Length::Fill)
        .class(Class::Fill(t.background))
        .into()
}

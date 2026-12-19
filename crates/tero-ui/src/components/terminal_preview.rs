//! Static terminal mock used by the gallery, settings and scheme cards.
//! The live terminal is a separate widget backed by alacritty_terminal.
use crate::style::container::Class;
use crate::theme::TerminalStyle;
use crate::{Element, Theme, tokens};
use iced::Length;
use iced::widget::{column, container, rich_text, scrollable, span};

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
    container(lines_of(style, lines, false))
        .padding(tokens::space::LG)
        .width(Length::Fill)
        .height(Length::Fill)
        .class(Class::Fill(style.colors.background))
        .into()
}

/// Lines of a sample terminal on their own, inset as a terminal's are,
/// for [`terminal_flow`].
pub fn terminal_lines<'a, M: 'a>(theme: &Theme, lines: &[PreviewLine<'a>]) -> Element<'a, M> {
    let style = TerminalStyle {
        line_height: tokens::text::PREVIEW_LINE_HEIGHT,
        ..TerminalStyle::new(theme.terminal)
    };
    container(lines_of(style, lines, false))
        .padding([0.0, tokens::space::LG])
        .into()
}

/// [`terminal_lines`], selected.
pub fn terminal_selected<'a, M: 'a>(theme: &Theme, lines: &[PreviewLine<'a>]) -> Element<'a, M> {
    let style = TerminalStyle {
        line_height: tokens::text::PREVIEW_LINE_HEIGHT,
        ..TerminalStyle::new(theme.terminal)
    };
    container(lines_of(style, lines, true))
        .padding([0.0, tokens::space::LG])
        .into()
}

/// A sample terminal with other things between its lines, newest at the
/// bottom and kept in view, as a live one is.
pub fn terminal_flow<'a, M: 'a>(theme: &Theme, parts: Vec<Element<'a, M>>) -> Element<'a, M> {
    // Scrollback is continuous: its parts meet.
    let lines = container(column(parts).width(Length::Fill)).id(crate::headless::JOINED);
    let lines = container(lines).padding([tokens::space::LG, 0.0]);
    let quiet = scrollable::Scrollbar::hidden();
    container(
        scrollable(lines)
            .direction(scrollable::Direction::Vertical(quiet))
            .anchor_bottom()
            .width(Length::Fill),
    )
    // The pane's own hairline stays in front of what is edge to edge.
    .padding([0.0, tokens::space::HAIRLINE])
    .width(Length::Fill)
    .height(Length::Fill)
    .align_y(iced::alignment::Vertical::Bottom)
    .class(Class::Fill(theme.terminal.background))
    .into()
}

fn lines_of<'a, M: 'a>(
    style: TerminalStyle,
    lines: &[PreviewLine<'a>],
    selected: bool,
) -> Element<'a, M> {
    let t = style.colors;
    column(lines.iter().map(|segs| {
        let spans: Vec<_> = segs
            .iter()
            .map(|(s, c, bold)| {
                span::<(), _>(*s)
                    .color(c.map_or(t.foreground, |i| t.ansi[i]))
                    .font(if *bold { style.bold } else { style.font })
                    .background_maybe(selected.then_some(t.selection))
            })
            .collect();
        rich_text(spans)
            .size(style.size)
            .line_height(style.line_height)
            .into()
    }))
    .into()
}

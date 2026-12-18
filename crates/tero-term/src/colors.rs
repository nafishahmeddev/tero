//! Map emulator colours onto the Tero terminal palette.
use alacritty_terminal::vte::ansi::{Color as AnsiColor, NamedColor};
use iced::Color;
use tero_ui::theme::TerminalColors;

pub(crate) fn resolve(c: AnsiColor, p: &TerminalColors) -> Color {
    match c {
        AnsiColor::Spec(rgb) => Color::from_rgb8(rgb.r, rgb.g, rgb.b),
        AnsiColor::Indexed(i) => indexed(i, p),
        AnsiColor::Named(n) => named(n, p),
    }
}

fn named(n: NamedColor, p: &TerminalColors) -> Color {
    use NamedColor::*;
    let idx = n as usize;
    match n {
        Foreground | BrightForeground => p.foreground,
        Background => p.background,
        Cursor => p.cursor,
        DimForeground => dim(p.foreground),
        DimBlack | DimRed | DimGreen | DimYellow | DimBlue | DimMagenta | DimCyan | DimWhite => {
            dim(p.ansi[(n as usize - DimBlack as usize) % 8])
        }
        _ if idx < 16 => p.ansi[idx],
        _ => p.foreground,
    }
}

fn indexed(i: u8, p: &TerminalColors) -> Color {
    match i {
        0..=15 => p.ansi[i as usize],
        16..=231 => {
            let i = i - 16;
            let level = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
            Color::from_rgb8(level(i / 36), level((i / 6) % 6), level(i % 6))
        }
        _ => {
            let v = 8 + (i - 232) * 10;
            Color::from_rgb8(v, v, v)
        }
    }
}

fn dim(c: Color) -> Color {
    Color { a: c.a * 0.66, ..c }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cube_and_gray() {
        let p = TerminalColors::NIGHT;
        assert_eq!(indexed(16, &p), Color::from_rgb8(0, 0, 0));
        assert_eq!(indexed(231, &p), Color::from_rgb8(255, 255, 255));
        assert_eq!(indexed(232, &p), Color::from_rgb8(8, 8, 8));
        assert_eq!(indexed(1, &p), p.ansi[1]);
    }
}

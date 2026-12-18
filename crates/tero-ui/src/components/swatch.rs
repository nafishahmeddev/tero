//! Terminal colour-scheme swatches: a small rendered terminal in the
//! scheme's own colours, its name, and a selected ring. One component for
//! every place a scheme is picked (Settings, host editor, session panel),
//! laid out by [`swatch_grid`].
use super::typography;
use super::typography::Type;
use crate::style::{button::Class as Btn, container::Class, text::Class as TextClass};
use crate::theme::{TerminalColors, TerminalStyle};
use crate::{Element, Icon, Tone, tokens};
use iced::widget::{button, column, container, rich_text, row, space, span};
use iced::{Length, alignment};

/// A pickable scheme. `style` gives the colours and the font the sample is
/// set in.
pub struct ThemeSwatch<'a, M> {
    name: &'a str,
    style: TerminalStyle,
    selected: bool,
    on_press: Option<M>,
}

impl<'a, M> ThemeSwatch<'a, M> {
    pub fn new(name: &'a str, style: TerminalStyle) -> Self {
        Self {
            name,
            style,
            selected: false,
            on_press: None,
        }
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn on_press(mut self, message: M) -> Self {
        self.on_press = Some(message);
        self
    }
}

impl<'a, M: Clone + 'a> From<ThemeSwatch<'a, M>> for Element<'a, M> {
    fn from(card: ThemeSwatch<'a, M>) -> Self {
        let t = card.style.colors;
        let (font, bold) = (card.style.font, card.style.bold);
        let size = tokens::text::SWATCH_SAMPLE;
        // A prompt and a listing: the colours programs use most, in the
        // places they use them.
        let prompt = rich_text([
            span::<(), _>("➜ ").color(t.ansi[2]).font(bold),
            span("app ").color(t.ansi[6]).font(bold),
            span("git:(").color(t.ansi[4]).font(font),
            span("main").color(t.ansi[1]).font(font),
            span(")").color(t.ansi[4]).font(font),
        ])
        .size(size)
        .wrapping(iced::widget::text::Wrapping::None);
        let listing = rich_text([
            span::<(), _>("src ").color(t.ansi[4]).font(bold),
            span("run.sh ").color(t.ansi[2]).font(font),
            span(".env").color(t.ansi[3]).font(font),
        ])
        .size(size)
        .wrapping(iced::widget::text::Wrapping::None);
        // The six hues as one strip, so schemes compare at a glance.
        let strip = row((1..=6).map(|i| {
            container(space())
                .width(Length::Fill)
                .height(tokens::size::SWATCH_STRIP)
                .class(Class::Fill(t.ansi[i]))
                .into()
        }))
        .spacing(tokens::space::XXS);
        let preview = container(
            column![prompt, listing, space::vertical(), strip].spacing(tokens::space::XXS),
        )
        .padding(tokens::inset::SWATCH_PREVIEW)
        .width(Length::Fill)
        .height(tokens::layout::SWATCH_PREVIEW_HEIGHT)
        .clip(true)
        .class(Class::Fill(t.background));

        let name = typography::fit(card.name, Type::SMALL_LABEL, TextClass::Primary);
        let mut label = row![name]
            .spacing(tokens::space::XS)
            .align_y(alignment::Vertical::Center)
            .padding(tokens::inset::SWATCH_LABEL);
        if card.selected {
            label = label.push(Icon::Success.view(tokens::icon::SM, TextClass::Tone(Tone::Accent)));
        }

        button(column![preview, label].spacing(tokens::space::XS))
            .padding(tokens::space::XS)
            .width(Length::Fill)
            .class(Btn::Swatch {
                selected: card.selected,
            })
            .on_press_maybe(card.on_press)
            .into()
    }
}

/// Swatches in rows of `columns`, each row filling the width; a short last
/// row keeps the same cell width.
pub fn swatch_grid<'a, M: 'a>(cards: Vec<Element<'a, M>>, columns: usize) -> Element<'a, M> {
    let columns = columns.max(1);
    let mut rows = column![].spacing(tokens::space::SM);
    let mut cards = cards.into_iter().peekable();
    while cards.peek().is_some() {
        let mut r = row![].spacing(tokens::space::SM);
        for _ in 0..columns {
            r = r.push(match cards.next() {
                Some(card) => card,
                None => space().width(Length::Fill).into(),
            });
        }
        rows = rows.push(r);
    }
    rows.into()
}

/// A scheme in miniature: bars in the scheme's colours on
/// its background, standing for a prompt, output and a command line.
pub fn scheme_thumb<'a, M: 'a>(t: &TerminalColors) -> Element<'a, M> {
    container(bars(t, tokens::size::THUMB_BAR))
        .padding(tokens::inset::THUMB)
        .center_y(tokens::layout::THUMB_HEIGHT)
        .width(tokens::layout::THUMB_WIDTH)
        .class(Class::Thumb(t.background))
        .into()
}

/// The bars of a scheme preview, `bar` thick: a prompt in the text
/// colour, a selected line, then output in the scheme's green and dimmed
/// text, ending at the cursor.
fn bars<'a, M: 'a>(t: &TerminalColors, bar: f32) -> Element<'a, M> {
    let block = |c: iced::Color, w: Length| -> Element<'a, M> {
        container(space())
            .width(w)
            .height(bar)
            .class(Class::Bar(c))
            .into()
    };
    let part = Length::FillPortion;
    let dim = iced::Color {
        a: THUMB_DIM,
        ..t.foreground
    };
    column![
        row![block(t.foreground, part(5)), block(t.foreground, part(2))]
            .spacing(tokens::space::XXS),
        row![block(t.selection, Length::Fill)],
        row![
            block(t.ansi[2], part(2)),
            block(dim, part(2)),
            block(dim, part(1)),
            block(t.cursor, Length::Fixed(bar)),
            space().width(part(2)),
        ]
        .spacing(tokens::space::XXS),
    ]
    .spacing(tokens::space::XS)
    .into()
}

/// How strong the "output" bars are in a thumbnail.
const THUMB_DIM: f32 = 0.45;

/// A scheme in a theme list: thumbnail, name and a detail line. The chosen
/// one sits on a soft fill with its name in the accent; the others' names
/// are regular weight in the secondary colour, so the choice stands out.
pub struct ThemeRow<'a, M> {
    pub name: &'a str,
    pub detail: String,
    pub colors: TerminalColors,
    pub selected: bool,
    pub on_press: M,
}

impl<'a, M: Clone + 'a> From<ThemeRow<'a, M>> for Element<'a, M> {
    fn from(r: ThemeRow<'a, M>) -> Self {
        let name = typography::fit(
            r.name,
            Type::BODY,
            if r.selected {
                TextClass::Tone(Tone::Accent)
            } else {
                TextClass::Secondary
            },
        );
        let detail = typography::fit(r.detail, Type::SMALL, TextClass::Muted);
        button(
            row![
                scheme_thumb(&r.colors),
                column![name, detail].spacing(tokens::space::XXS)
            ]
            .spacing(tokens::space::SM)
            .align_y(alignment::Vertical::Center),
        )
        .padding(tokens::inset::THEME_ROW)
        .width(Length::Fill)
        .height(tokens::layout::THEME_ROW_HEIGHT)
        .class(Btn::PanelRow {
            selected: r.selected,
        })
        .on_press(r.on_press)
        .into()
    }
}

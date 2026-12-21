//! The terminal appearance editor, shared by Settings › Terminal (the
//! look every host gets), the host editor and the session side panel
//! (one host's own look). Schemes are always picked from swatches.
use crate::look::{self, LookEdit};
use iced::widget::tooltip::Position;
use iced::widget::{column, container, row};
use iced::{Length, alignment};
use std::fmt;
use tero_core::appearance::{
    self as kept, CursorStyle, Field, HIGHLIGHTS_MAX, Highlight, LookOverride, TerminalLook,
};
use tero_ui::components::{
    Button, Hue, PreviewLine, Size, TextField, ThemeRow, ThemeSwatch, compact_setting_row,
    field_row, field_rows, highlight_list, segmented, select, setting_row, settings_group, stepper,
    swatch_grid, terminal_preview_styled, tip, typography,
};
use tero_ui::theme::{TerminalStyle, schemes};
use tero_ui::{Element, Icon, Theme, fonts, tokens};

/// What the editor works on.
pub struct Look<'a> {
    /// The look the terminal ends up with.
    pub effective: TerminalLook,
    /// `Some`: editing one host's override on top of `below`.
    /// `None`: editing the app-wide look.
    pub host: Option<&'a LookOverride>,
    /// The app-wide look, which a host falls back to.
    pub below: &'a TerminalLook,
    /// Monospace families installed on this computer.
    pub installed: &'a [String],
    pub theme: &'a Theme,
    /// How the schemes are picked: as many swatches per row as fit the
    /// place the editor sits in, or a list where room is narrow.
    pub picker: Picker,
    /// The word being typed into Highlight words.
    pub word: &'a str,
}

/// How an editor shows the schemes to pick from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picker {
    /// Live samples, this many per row (Settings).
    Swatches(usize),
    /// A list: thumbnail, name and kind (session panel, host
    /// editor).
    List,
}

impl Look<'_> {
    fn sets(&self, field: Field) -> bool {
        self.host.is_some_and(|o| o.sets(field))
    }

    fn style(&self) -> TerminalStyle {
        look::style(&self.effective, self.theme)
    }
}

/// A font family in the picker; `None` is "same as Settings".
#[derive(Debug, Clone, PartialEq)]
struct FontChoice {
    family: Option<String>,
    label: String,
}

impl fmt::Display for FontChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label)
    }
}

fn font_choices(cx: &Look<'_>) -> (Vec<FontChoice>, FontChoice) {
    let mut list = Vec::new();
    if cx.host.is_some() {
        list.push(FontChoice {
            family: None,
            label: format!("Default · {}", cx.below.font_family),
        });
    }
    let named = |family: &str, note: &str| FontChoice {
        family: Some(family.to_owned()),
        label: format!("{family}{note}"),
    };
    list.extend(fonts::BUNDLED_MONO.iter().map(|f| named(f, "")));
    list.extend(cx.installed.iter().map(|f| named(f, "")));
    // A font chosen earlier that is no longer installed stays visible.
    let current = &cx.effective.font_family;
    if !list.iter().any(|c| c.family.as_deref() == Some(current)) {
        list.push(named(current, " · not installed"));
    }
    let selected = if cx.host.is_some() && !cx.sets(Field::Font) {
        list[0].clone()
    } else {
        list.iter()
            .find(|c| c.family.as_deref() == Some(current))
            .cloned()
            .unwrap_or_else(|| list[0].clone())
    };
    (list, selected)
}

const SAMPLE: &[PreviewLine<'static>] = &[
    &[
        ("deploy@api-prod-01", Some(2), true),
        (":", None, false),
        ("~/app", Some(4), true),
        ("$ ", None, false),
        ("git status -s", None, false),
    ],
    &[
        (" M ", Some(3), false),
        ("crates/tero-term/src/view.rs", None, false),
    ],
    &[("?? ", Some(1), false), ("docs/research/", None, false)],
    &[
        ("deploy@api-prod-01", Some(2), true),
        (":", None, false),
        ("~/app", Some(4), true),
        ("$ ", None, false),
    ],
];

/// Every scheme as a swatch, in a grid of `cx.columns`. In host mode the
/// first swatch is "Default": the scheme Settings gives every host.
pub fn swatches<'a, M: Clone + 'a>(
    cx: &Look<'a>,
    on: &(impl Fn(LookEdit) -> M + Clone + 'a),
) -> Element<'a, M> {
    let selected_scheme = cx.effective.scheme.as_str();
    let font = cx.style();
    let sample = |colors| {
        TerminalStyle {
            size: tokens::text::SWATCH_SAMPLE,
            ..TerminalStyle::new(colors)
        }
        .with_fonts(font.font, font.bold)
    };
    let host_mode = cx.host.is_some();
    let mut cards: Vec<Element<'a, M>> = Vec::new();
    if host_mode {
        cards.push(
            ThemeSwatch::new(
                "Default",
                sample(schemes::colors(&cx.below.scheme, cx.theme)),
            )
            .selected(!cx.sets(Field::Scheme))
            .on_press(on(LookEdit::Reset(Field::Scheme)))
            .into(),
        );
    } else {
        cards.push(
            ThemeSwatch::new("Match app", sample(cx.theme.terminal))
                .selected(selected_scheme == schemes::MATCH_APP)
                .on_press(on(LookEdit::Scheme(schemes::MATCH_APP.into())))
                .into(),
        );
    }
    for s in schemes::ALL {
        let chosen = selected_scheme == s.id && (!host_mode || cx.sets(Field::Scheme));
        cards.push(
            ThemeSwatch::new(s.name, sample(s.colors))
                .selected(chosen)
                .on_press(on(LookEdit::Scheme(s.id.into())))
                .into(),
        );
    }
    swatch_grid(
        cards,
        match cx.picker {
            Picker::Swatches(n) => n,
            Picker::List => 1,
        },
    )
}

/// The whole editor: swatches, a live preview, the text settings and
/// the words to highlight. `on_word` is told the word being typed.
pub fn full<'a, M: Clone + 'a>(
    cx: Look<'a>,
    on: impl Fn(LookEdit) -> M + Clone + 'a,
    on_word: impl Fn(String) -> M + 'a,
) -> Element<'a, M> {
    let picker = match cx.picker {
        Picker::Swatches(_) => swatches(&cx, &on),
        Picker::List => theme_list(&cx, &on),
    };
    let schemes_block =
        column![typography::caption("COLOUR SCHEME"), picker].spacing(tokens::space::SM);

    let text = settings_group("Text", text_rows(&cx, &on, false));

    let preview = column![
        typography::caption("PREVIEW"),
        container(terminal_preview_styled(cx.style(), SAMPLE))
            .height(tokens::layout::PREVIEW_HEIGHT),
        typography::small(credit(&cx.effective.scheme)),
    ]
    .spacing(tokens::space::SM);

    let words = settings_group("Highlight words", [highlight_words(&cx, &on, on_word)]);

    column![schemes_block, preview, text, words]
        .spacing(tokens::space::XL)
        .into()
}

/// The list as it will look, in the scheme's colours, then a field to
/// add a word and the errors-and-warnings preset while it isn't all there.
fn highlight_words<'a, M: Clone + 'a>(
    cx: &Look<'a>,
    on: &(impl Fn(LookEdit) -> M + Clone + 'a),
    on_word: impl Fn(String) -> M + 'a,
) -> Element<'a, M> {
    let list = cx.effective.highlights.clone();
    let set = {
        let on = on.clone();
        move |next: Vec<Highlight>| on(LookEdit::Highlights(next))
    };
    let mut body = column![].spacing(tokens::form::FIELD_GAP);
    if !list.is_empty() {
        let shown: Vec<(String, Hue)> = list
            .iter()
            .map(|h| (h.word.clone(), look::hue(h.hue)))
            .collect();
        let (on_hue, on_remove) = (set.clone(), set.clone());
        let (hues, rest) = (list.clone(), list.clone());
        body = body.push(highlight_list(
            &cx.style().colors,
            shown,
            move |i, hue| {
                let mut next = hues.clone();
                if let Some(h) = next.get_mut(i) {
                    h.hue = look::kept_hue(hue);
                }
                on_hue(next)
            },
            move |i| {
                let mut next = rest.clone();
                if i < next.len() {
                    next.remove(i);
                }
                on_remove(next)
            },
        ));
    }
    let full = list.len() >= HIGHLIGHTS_MAX;
    let added = kept::with_highlights(&list, &[Highlight::new(cx.word, kept::Hue::default())]);
    let field = TextField::new("Add a word", cx.word)
        .on_input_maybe((!full).then_some(on_word))
        .on_submit_maybe((added.len() > list.len()).then(|| set(added)));
    let preset = kept::errors_and_warnings();
    let mut add = row![container(field).width(Length::Fill)]
        .spacing(tokens::space::SM)
        .align_y(alignment::Vertical::Center);
    if !kept::has_all(&list, &preset) {
        let with = kept::with_highlights(&list, &preset);
        add = add.push(
            Button::ghost("Add errors and warnings")
                .on_press_maybe((with.len() > list.len()).then(|| set(with))),
        );
    }
    body = body.push(add).push(typography::small(if full {
        "32 words at most."
    } else {
        "Whole words, any case, in the scheme's own colours."
    }));
    let mut out = row![body]
        .spacing(tokens::space::XS)
        .align_y(alignment::Vertical::Top);
    if cx.sets(Field::Highlights) {
        out = out.push(tip(
            Button::icon_only(Icon::Reset)
                .size(Size::Sm)
                .on_press(on(LookEdit::Reset(Field::Highlights))),
            "Use the default",
            Position::Top,
        ));
    }
    container(out).padding(tokens::inset::SETTING_ROW).into()
}

/// Every scheme as a row: a thumbnail in its colours, its
/// name (in the accent when it is the one in use) and whether it is dark
/// or light. In host mode "Default" comes first: the scheme Settings gives
/// every host; otherwise "Match app", which follows the app theme.
pub fn theme_list<'a, M: Clone + 'a>(
    cx: &Look<'a>,
    on: &(impl Fn(LookEdit) -> M + Clone + 'a),
) -> Element<'a, M> {
    let current = cx.effective.scheme.as_str();
    let host_mode = cx.host.is_some();
    let first: Element<'a, M> = if host_mode {
        ThemeRow {
            name: "Default",
            detail: format!("Same as Settings · {}", scheme_name(&cx.below.scheme)),
            colors: schemes::colors(&cx.below.scheme, cx.theme),
            selected: !cx.sets(Field::Scheme),
            on_press: on(LookEdit::Reset(Field::Scheme)),
        }
        .into()
    } else {
        ThemeRow {
            name: "Match app",
            detail: "Follows the app".to_owned(),
            colors: cx.theme.terminal,
            selected: current == schemes::MATCH_APP,
            on_press: on(LookEdit::Scheme(schemes::MATCH_APP.into())),
        }
        .into()
    };
    let rows = schemes::ALL.iter().map(|s| {
        ThemeRow {
            name: s.name,
            detail: if s.dark { "Dark" } else { "Light" }.to_owned(),
            colors: s.colors,
            selected: current == s.id && (!host_mode || cx.sets(Field::Scheme)),
            on_press: on(LookEdit::Scheme(s.id.into())),
        }
        .into()
    });
    container(column(std::iter::once(first).chain(rows)).spacing(tokens::space::THEME_ROW_GAP))
        .id(THEME_LIST)
        .into()
}

/// A scheme's name, or "Match app".
fn scheme_name(id: &str) -> &str {
    schemes::find(id).map_or("Match app", |s| s.name)
}

/// The panel's font field and theme list, by id (layout tests find them).
const FONT_FIELD: &str = "look-font";
const THEME_LIST: &str = "look-themes";

pub fn text_fields<'a, M: Clone + 'a>(
    cx: &Look<'a>,
    on: &(impl Fn(LookEdit) -> M + Clone + 'a),
) -> Element<'a, M> {
    column(text_rows(cx, on, true)).into()
}

fn credit(id: &str) -> String {
    match schemes::find(id) {
        Some(s) => format!("{} · {}", s.name, s.credit),
        None => "Match app: Tero Night or Tero Day, with the app theme.".into(),
    }
}

/// Font, size, line height and cursor. In host mode each row says
/// whether it is the host's own value, with a reset when it is.
fn text_rows<'a, M: Clone + 'a>(
    cx: &Look<'a>,
    on: &(impl Fn(LookEdit) -> M + Clone + 'a),
    dense: bool,
) -> Vec<Element<'a, M>> {
    let l = &cx.effective;
    let note = |field: Field| -> Option<&'static str> {
        match (cx.host.is_some(), cx.sets(field)) {
            (false, _) => None,
            (true, true) => Some("Set for this host"),
            (true, false) => Some("Same as Settings"),
        }
    };
    let reset = |field: Field, control: Element<'a, M>| -> Element<'a, M> {
        let mut r = row![control]
            .spacing(tokens::space::XS)
            .align_y(alignment::Vertical::Center);
        if cx.sets(field) {
            r = r.push(tip(
                Button::icon_only(Icon::Reset)
                    .size(Size::Sm)
                    .on_press(on(LookEdit::Reset(field))),
                "Use the default",
                Position::Top,
            ));
        }
        r.into()
    };

    let (choices, selected) = font_choices(cx);
    let on_font = on.clone();
    let font = select(choices, Some(selected), move |c: FontChoice| {
        on_font(match c.family {
            Some(f) => LookEdit::Font(f),
            None => LookEdit::Reset(Field::Font),
        })
    })
    // The panel and the host editor are narrow: the font takes the room
    // its row has. Settings gives it a field's width.
    .width(if dense || cx.host.is_some() {
        Length::Fill
    } else {
        Length::Fixed(tokens::field::MEDIUM)
    });

    let sizes = TerminalLook::FONT_SIZES;
    let size = stepper(
        format!("{} pt", l.font_size),
        (l.font_size > *sizes.start()).then(|| on(LookEdit::Size(l.font_size - 1))),
        (l.font_size < *sizes.end()).then(|| on(LookEdit::Size(l.font_size + 1))),
    );
    let heights = TerminalLook::LINE_HEIGHTS;
    let step = TerminalLook::LINE_HEIGHT_STEP;
    let line = stepper(
        format!("{} %", l.line_height),
        (l.line_height > *heights.start()).then(|| on(LookEdit::LineHeight(l.line_height - step))),
        (l.line_height < *heights.end()).then(|| on(LookEdit::LineHeight(l.line_height + step))),
    );
    let cursors: Vec<(CursorStyle, &str)> =
        CursorStyle::ALL.iter().map(|c| (*c, c.label())).collect();
    let on_cursor = on.clone();
    let cursor = segmented(&cursors, l.cursor, move |c| on_cursor(LookEdit::Cursor(c)));

    if dense {
        // The panel: the font as a field of its own under the
        // section's "Font" header, then each setting on one line.
        return vec![
            container(reset(Field::Font, font.into()))
                .id(FONT_FIELD)
                .padding([tokens::space::XS, 0.0])
                .into(),
            field_rows([
                field_row("Text size", reset(Field::Size, size)),
                field_row("Line height", reset(Field::LineHeight, line)),
                field_row("Cursor", reset(Field::Cursor, cursor)),
            ]),
        ];
    }
    // The host editor is a narrow pane: each row's note goes under it.
    let row = if cx.host.is_some() {
        compact_setting_row
    } else {
        setting_row
    };
    vec![
        row("Font", note(Field::Font), reset(Field::Font, font.into())),
        row("Size", note(Field::Size), reset(Field::Size, size)),
        row(
            "Line height",
            note(Field::LineHeight),
            reset(Field::LineHeight, line),
        ),
        row(
            "Cursor",
            note(Field::Cursor).or(Some("Programs such as vim may still choose their own.")),
            reset(Field::Cursor, cursor),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::{FONT_FIELD, Look, Picker, THEME_LIST, text_fields, theme_list};
    use iced::Size;
    use iced::widget::column;
    use tero_core::appearance::TerminalLook;
    use tero_ui::headless::Canvas;
    use tero_ui::{Element, Theme, tokens};

    /// The session panel's Font section, open, above its theme list: the
    /// font is a full-width field, nothing spills out of the panel, and
    /// the themes follow as a list, one per row.
    #[test]
    fn the_panel_font_section_is_a_full_width_field_above_the_theme_list() {
        let theme = Theme::new(true);
        let below = TerminalLook::default();
        let look = Look {
            effective: below.clone(),
            host: None,
            below: &below,
            installed: &[],
            theme: &theme,
            picker: Picker::List,
            word: "",
        };
        let on = |_| ();
        let page: Element<'_, ()> = column![text_fields(&look, &on), theme_list(&look, &on)].into();
        // The panel body's sides: its inset on the left, the wider of the
        // inset and the scrollbar gutter on the right.
        let side = tokens::inset::PANEL_BODY[1];
        let width =
            tokens::layout::SIDE_PANEL_WIDTH - side - side.max(tokens::layout::SCROLL_GUTTER);
        // Tall enough for every row (the panel scrolls), plus the fields.
        let rows = 1 + tero_ui::theme::schemes::ALL.len();
        let pitch = tokens::layout::THEME_ROW_HEIGHT + tokens::space::THEME_ROW_GAP;
        let height = rows as f32 * pitch + tokens::layout::SIDE_PANEL_WIDTH;
        let mut canvas = Canvas::new().expect("software renderer");
        let r = canvas.draw(page, Size::new(width, height), 1.0, &theme).1;
        assert!(r.spills.is_empty(), "spills {:?}", r.spills);
        let font = r.bounds(FONT_FIELD).expect("font field");
        assert!(
            (font.width - width).abs() < 0.5,
            "font field {font:?} not full width"
        );
        let list = r.bounds(THEME_LIST).expect("theme list");
        assert!(list.y > font.y + font.height, "themes not below the font");
        // One scheme per row, each a full row tall.
        assert!(
            (list.height - (rows as f32 * pitch - tokens::space::THEME_ROW_GAP)).abs() < 1.0,
            "{} rows in {}",
            rows,
            list.height
        );
        assert!((list.width - width).abs() < 0.5, "rows not full width");
    }
}

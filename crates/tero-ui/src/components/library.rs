//! The one shape of every safe page: a toolbar band (the
//! page's "+ New" split button and its other actions at the left; search,
//! view and sort at the right), then titled sections of identical cards,
//! or rows in list mode, and one empty state.
use super::typography::{self, Type};
use super::{
    Button, ListRow, Presence, Pressable, Size as ButtonSize, TileSize, tile_with_presence,
};
use crate::style::{button::Class, container::Class as Box_, text::Class as TextClass};
use crate::{Element, Glyph, Icon, Tone, tokens};
use iced::widget::{column, container, hover, row, space};
use iced::{Length, Point, alignment};
use std::borrow::Cow;
use std::rc::Rc;

/// How a safe page lays its items out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ViewMode {
    #[default]
    Grid,
    List,
}

/// The order a safe page lists its items in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Sort {
    #[default]
    AToZ,
    ZToA,
    /// The most recently added first.
    Newest,
    Oldest,
}

impl Sort {
    pub const ALL: [Sort; 4] = [Sort::AToZ, Sort::ZToA, Sort::Newest, Sort::Oldest];

    pub fn label(self) -> &'static str {
        match self {
            Sort::AToZ => "A–z",
            Sort::ZToA => "Z–a",
            Sort::Newest => "Newest",
            Sort::Oldest => "Oldest",
        }
    }
}

/// `items` in `sort` order. `items` come in the order they were added,
/// so that order is age; names compare ignoring case, and ties keep the
/// order they were added in.
pub fn sorted<T>(mut items: Vec<T>, sort: Sort, name: impl Fn(&T) -> String) -> Vec<T> {
    match sort {
        Sort::AToZ => items.sort_by_cached_key(|t| name(t).to_lowercase()),
        Sort::ZToA => items.sort_by_cached_key(|t| std::cmp::Reverse(name(t).to_lowercase())),
        Sort::Newest => items.reverse(),
        Sort::Oldest => {}
    }
    items
}

/// A safe page's search: what is typed, and whether the field is open
/// while the band is too narrow to keep it open always.
pub struct Search<'a, M> {
    pub placeholder: &'a str,
    pub query: &'a str,
    pub on_input: Rc<dyn Fn(String) -> M + 'a>,
    /// Open the field (from the search icon) or close and clear it.
    pub open: bool,
    pub on_open: Rc<dyn Fn(bool) -> M + 'a>,
}

/// The band above a safe page: the page's actions at the
/// left; search, view and sort at the right. It keeps its shape at any
/// width: first the actions drop their labels, then the search field
/// becomes an icon (it opens in place on a click, and stays open while
/// it holds text), then the right-hand tools fold into one ⋯ menu, and
/// last, while searching, the field takes the actions' place.
pub struct Bar<'a, M> {
    /// The page's actions, with their labels (`true`) or icons only.
    pub actions: Box<dyn Fn(bool) -> Vec<Element<'a, M>> + 'a>,
    pub search: Option<Search<'a, M>>,
    /// View toggle, sort, filters.
    pub tools: Box<dyn Fn() -> Vec<Element<'a, M>> + 'a>,
    /// The ⋯ button that holds the tools in a narrow band.
    pub on_more: Option<Rc<dyn Fn(Point) -> M + 'a>>,
}

impl<'a, M: Clone + 'a> From<Bar<'a, M>> for Element<'a, M> {
    fn from(bar: Bar<'a, M>) -> Self {
        band_container(bar.strip())
    }
}

impl<'a, M: Clone + 'a> Bar<'a, M> {
    /// The bar's controls without its band, for a band that holds more
    /// (the hosts page puts quick connect above them).
    pub fn strip(self) -> Element<'a, M> {
        let Bar {
            actions,
            search,
            tools,
            on_more,
        } = self;
        let lead = |labelled: bool| -> Element<'a, M> {
            row(actions(labelled))
                .spacing(tokens::space::SM)
                .align_y(alignment::Vertical::Center)
                .into()
        };
        let field = |s: &Search<'a, M>| -> Element<'a, M> {
            let on_input = s.on_input.clone();
            let mut r = row![
                container(super::search_field(
                    s.placeholder,
                    s.query,
                    move |q| on_input(q),
                    None
                ))
                .width(tokens::layout::TOOLBAR_SEARCH)
            ]
            .spacing(tokens::space::XS)
            .align_y(alignment::Vertical::Center);
            if s.open {
                r = r.push(super::tip(
                    Button::icon_only(Icon::Close)
                        .size(ButtonSize::Sm)
                        .class(Class::Ghost)
                        .on_press((s.on_open)(false)),
                    "Close search",
                    iced::widget::tooltip::Position::Bottom,
                ));
            }
            r.into()
        };
        let search_icon = |s: &Search<'a, M>| -> Element<'a, M> {
            super::tip(
                Button::icon_only(Icon::Search)
                    .size(ButtonSize::Sm)
                    .class(Class::Ghost)
                    .on_press((s.on_open)(true)),
                "Search",
                iced::widget::tooltip::Position::Bottom,
            )
        };
        let more = || -> Option<Element<'a, M>> {
            let on_more = on_more.clone()?;
            Some(super::menu_button(Icon::More, "View and sort", move |p| {
                on_more(p)
            }))
        };
        let trail = |find: Option<Element<'a, M>>, folded: bool| -> Element<'a, M> {
            let mut r = row![]
                .spacing(tokens::space::XS)
                .align_y(alignment::Vertical::Center);
            if let Some(f) = find {
                r = r.push(f);
            }
            if folded {
                if let Some(m) = more() {
                    r = r.push(m);
                }
            } else {
                r = r.extend(tools());
            }
            r.into()
        };
        let searching = search
            .as_ref()
            .is_some_and(|s| s.open || !s.query.is_empty());
        let mut folds = Vec::new();
        match &search {
            Some(s) => {
                folds.push(super::Fold::new(lead(true), trail(Some(field(s)), false)));
                folds.push(super::Fold::new(lead(false), trail(Some(field(s)), false)));
                if searching {
                    folds.push(super::Fold::new(lead(false), trail(Some(field(s)), true)));
                    folds.push(super::Fold::new(field(s), trail(None, true)));
                } else {
                    folds.push(super::Fold::new(
                        lead(false),
                        trail(Some(search_icon(s)), false),
                    ));
                    folds.push(super::Fold::new(
                        lead(false),
                        trail(Some(search_icon(s)), true),
                    ));
                }
            }
            None => {
                folds.push(super::Fold::new(lead(true), trail(None, false)));
                folds.push(super::Fold::new(lead(false), trail(None, false)));
                folds.push(super::Fold::new(lead(false), trail(None, true)));
            }
        }
        super::band(folds).into()
    }
}

/// The band's own box: inset, height and background.
fn band_container<'a, M: 'a>(content: Element<'a, M>) -> Element<'a, M> {
    container(content)
        .padding(tokens::inset::BAND)
        .height(tokens::layout::TOOLBAR_BAND)
        .center_y(tokens::layout::TOOLBAR_BAND)
        .width(Length::Fill)
        .class(Box_::Band)
        .into()
}

/// A titled run of items: "Keys", "Known Hosts". `action` sits at the
/// right of the heading (a way back out of a group).
pub fn section<'a, M: 'a>(
    title: impl iced::widget::text::IntoFragment<'a>,
    action: Option<Element<'a, M>>,
    body: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    let mut head = row![typography::heading(title), space::horizontal()]
        .align_y(alignment::Vertical::Center)
        .height(tokens::size::SECTION_HEAD);
    if let Some(a) = action {
        head = head.push(a);
    }
    // The heading and what it heads share one left edge: the edge of
    // the cards (grid) or of the list's card (list).
    column![
        iced::widget::container(head).id(crate::headless::list::HEAD),
        body.into()
    ]
    .spacing(tokens::space::SECTION_HEAD_GAP)
    .into()
}

/// Items in `mode`: cards of one width, as many to a line as fit, or
/// full-width rows.
pub fn items<'a, M: 'a>(mode: ViewMode, items: Vec<Element<'a, M>>) -> Element<'a, M> {
    match mode {
        ViewMode::Grid => row(items)
            .spacing(tokens::space::CARD_GAP)
            .wrap()
            .vertical_spacing(tokens::space::CARD_GAP)
            .into(),
        // Rows sit on one card, so the list has the same visible edge as a
        // grid's cards: the heading lines up with a surface, and the rows'
        // padding reads as the card's inside.
        ViewMode::List => super::list_card(column(items).spacing(tokens::space::XXS))
            .id(crate::headless::list::SURFACE)
            .into(),
    }
}

/// One thing on a safe page: its tile, name and one quiet line. A click
/// selects it (its details open in the side pane), a double click opens
/// it (connects, runs, shows the group).
pub struct Item<'a, M> {
    pub glyph: Glyph,
    pub tone: Tone,
    pub presence: Presence,
    pub title: Cow<'a, str>,
    pub subtitle: String,
    pub selected: bool,
    pub on_select: Option<M>,
    pub on_open: Option<M>,
    /// Shown as a pencil at the item's right while the pointer is on it
    /// so editing never depends on a click that also selects.
    pub on_edit: Option<M>,
    /// A quick action beside the pencil while the pointer is on the item:
    /// connect, run.
    pub on_go: Option<(Icon, &'static str, M)>,
    /// A third line under the subtitle saying how the item is doing
    /// ("Connected · 2 sessions", "Used 3 h ago"), led by its dot. When
    /// set, the dot moves here from the tile's corner.
    pub status: Option<String>,
    /// Right click: the item's context menu, at the pointer.
    pub on_menu: Option<Box<dyn Fn(iced::Point) -> M + 'a>>,
    /// A small accent mark beside the title: the item is marked (a
    /// bookmarked log entry).
    pub mark: Option<Icon>,
}

impl<'a, M: Clone + 'a> Item<'a, M> {
    pub fn new(
        glyph: impl Into<Glyph>,
        tone: Tone,
        title: impl Into<Cow<'a, str>>,
        subtitle: impl Into<String>,
    ) -> Self {
        Self {
            glyph: glyph.into(),
            tone,
            presence: Presence::Idle,
            title: title.into(),
            subtitle: subtitle.into(),
            selected: false,
            on_select: None,
            on_open: None,
            on_edit: None,
            on_go: None,
            status: None,
            on_menu: None,
            mark: None,
        }
    }

    /// See [`Item::mark`].
    pub fn mark(mut self, icon: Option<Icon>) -> Self {
        self.mark = icon;
        self
    }

    /// The title, with the mark after it when there is one.
    fn title_line(title: Cow<'a, str>, mark: Option<Icon>) -> Element<'a, M> {
        let title = typography::fit(title, Type::LABEL, TextClass::Primary);
        match mark {
            None => title,
            Some(icon) => row![
                icon.view(tokens::icon::SM, TextClass::Tone(Tone::Accent)),
                title
            ]
            .spacing(tokens::space::INLINE)
            .align_y(alignment::Vertical::Center)
            .into(),
        }
    }

    /// The quick action shown on hover, `icon` with `label` as its tip.
    pub fn on_go(mut self, icon: Icon, label: &'static str, m: M) -> Self {
        self.on_go = Some((icon, label, m));
        self
    }

    /// The status line (see [`Item::status`]).
    pub fn status(mut self, line: impl Into<String>) -> Self {
        self.status = Some(line.into());
        self
    }

    pub fn on_menu(mut self, f: impl Fn(iced::Point) -> M + 'a) -> Self {
        self.on_menu = Some(Box::new(f));
        self
    }

    pub fn on_edit(mut self, m: M) -> Self {
        self.on_edit = Some(m);
        self
    }

    /// `item` with its quick actions (the action, then the pencil) laid
    /// over its right edge while the pointer is on it.
    fn with_actions(
        item: Element<'a, M>,
        on_go: Option<(Icon, &'static str, M)>,
        on_edit: Option<M>,
        width: Length,
    ) -> Element<'a, M> {
        if on_go.is_none() && on_edit.is_none() {
            return item;
        }
        let mut actions = row![]
            .spacing(tokens::space::XS)
            .align_y(alignment::Vertical::Center);
        if let Some((icon, label, m)) = on_go {
            actions = actions.push(super::tip(
                Button::icon_only(icon)
                    .class(Class::Soft(Tone::Accent))
                    .size(ButtonSize::Sm)
                    .on_press(m),
                label,
                iced::widget::tooltip::Position::Top,
            ));
        }
        if let Some(m) = on_edit {
            actions = actions.push(super::tip(
                Button::icon_only(Icon::Edit)
                    .size(ButtonSize::Sm)
                    .on_press(m),
                "Edit",
                iced::widget::tooltip::Position::Top,
            ));
        }
        let over = container(actions)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(alignment::Horizontal::Right)
            .center_y(Length::Fill)
            .padding(tokens::inset::CARD_ACTION);
        container(hover(item, over)).width(width).into()
    }

    pub fn presence(mut self, p: Presence) -> Self {
        self.presence = p;
        self
    }

    pub fn selected(mut self, s: bool) -> Self {
        self.selected = s;
        self
    }

    pub fn on_select(mut self, m: M) -> Self {
        self.on_select = Some(m);
        self
    }

    pub fn on_open(mut self, m: M) -> Self {
        self.on_open = Some(m);
        self
    }

    /// The item drawn for `mode`.
    pub fn view(self, mode: ViewMode) -> Element<'a, M> {
        match mode {
            ViewMode::Grid => self.card(),
            ViewMode::List => self.row(),
        }
    }

    /// A card: a tile, a title and a detail line.
    pub fn card(self) -> Element<'a, M> {
        // With a status line the dot leads it; otherwise it marks the tile.
        let badge = if self.status.is_some() {
            Presence::Idle
        } else {
            self.presence
        };
        let mut text = column![
            Self::title_line(self.title, self.mark),
            typography::fit(self.subtitle, Type::SMALL, TextClass::Secondary),
        ]
        .spacing(tokens::space::XXS)
        .width(Length::Fill);
        if let Some(line) = self.status {
            let mut status = row![]
                .spacing(tokens::space::INLINE)
                .align_y(alignment::Vertical::Center);
            if self.presence != Presence::Idle {
                status = status.push(super::presence(self.presence));
            }
            text = text.push(status.push(typography::fit(line, Type::SMALL, TextClass::Muted)));
        }
        let body = row![
            tile_with_presence(self.glyph, self.tone, TileSize::Md, badge),
            text,
        ]
        .spacing(tokens::space::MD)
        .align_y(alignment::Vertical::Center);
        let (on_go, on_edit) = (self.on_go.clone(), self.on_edit.clone());
        let mut card = Pressable::new(
            body,
            Class::Tile {
                selected: self.selected,
            },
        )
        .padding(tokens::inset::CARD)
        .width(tokens::layout::CARD_WIDTH)
        .on_press_maybe(self.on_select);
        if let Some(open) = self.on_open {
            card = card.on_double_press(open);
        }
        if let Some(f) = self.on_menu {
            card = card.on_menu(f);
        }
        iced::widget::container(Self::with_actions(
            card.into(),
            on_go,
            on_edit,
            Length::Fixed(tokens::layout::CARD_WIDTH),
        ))
        .id(crate::headless::list::CARD)
        .into()
    }

    /// A row for list mode.
    pub fn row(self) -> Element<'a, M> {
        let (on_go, on_edit) = (self.on_go.clone(), self.on_edit.clone());
        let subtitle = match self.status {
            Some(line) => format!("{} · {line}", self.subtitle),
            None => self.subtitle,
        };
        let mut r = ListRow::new(self.glyph, self.title)
            .tile(self.tone)
            .subtitle(subtitle)
            .selected(self.selected);
        let mut trailing = row![]
            .spacing(tokens::space::SM)
            .align_y(alignment::Vertical::Center);
        if let Some(icon) = self.mark {
            trailing = trailing.push(icon.view(tokens::icon::SM, TextClass::Tone(Tone::Accent)));
        }
        if self.presence != Presence::Idle {
            trailing = trailing.push(super::presence(self.presence));
        }
        if self.mark.is_some() || self.presence != Presence::Idle {
            r = r.trailing(trailing);
        }
        if let Some(m) = self.on_select {
            r = r.on_press(m);
        }
        if let Some(m) = self.on_open {
            r = r.on_double_press(m);
        }
        r.on_menu = self.on_menu;
        Self::with_actions(r.into(), on_go, on_edit, Length::Fill)
    }
}

/// What stands in for a page's toolbar while several items are picked:
/// a way out (Esc too), how many are picked, and what can be done to all
/// of them at once, at the right.
pub fn selection_bar<'a, M: Clone + 'a>(
    count: impl Into<Cow<'a, str>>,
    actions: Vec<Element<'a, M>>,
    on_clear: M,
) -> Element<'a, M> {
    let clear = super::tip(
        Button::icon_only(Icon::Close)
            .class(Class::Ghost)
            .size(ButtonSize::Sm)
            .on_press(on_clear),
        "Clear selection  Esc",
        iced::widget::tooltip::Position::Bottom,
    );
    let count: Cow<'a, str> = count.into();
    row![
        clear,
        typography::label(count).class(TextClass::Primary),
        space::horizontal(),
    ]
    .extend(actions)
    .spacing(tokens::space::SM)
    .height(Length::Fill)
    .align_y(alignment::Vertical::Center)
    .into()
}

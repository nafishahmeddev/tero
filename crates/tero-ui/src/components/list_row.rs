use super::Pressable;
use super::typography;
use super::typography::Type;
use crate::style::{button::Class, text::Class as TextClass};
use crate::{Element, Glyph, tokens};
use iced::widget::{column, container, hover, row};
use iced::{Length, alignment};

/// Dense row for files, keys, snippets and menu items.
pub struct ListRow<'a, M> {
    pub icon: Glyph,
    pub icon_class: TextClass,
    /// Lead with a small tile in this tone instead of the bare icon (safe
    /// pages in list mode).
    pub tile: Option<crate::Tone>,
    pub title: std::borrow::Cow<'a, str>,
    pub subtitle: Option<String>,
    pub trailing: Option<Element<'a, M>>,
    /// Shown at the right only while the pointer is over the row.
    pub hover_action: Option<Element<'a, M>>,
    /// Set the subtitle in the monospace face (commands, paths).
    pub mono_subtitle: bool,
    pub on_double_press: Option<M>,
    pub selected: bool,
    pub on_press: Option<M>,
    /// Right click: the row's context menu, at the pointer.
    pub on_menu: Option<Box<dyn Fn(iced::Point) -> M + 'a>>,
}

impl<'a, M> ListRow<'a, M> {
    pub fn new(icon: impl Into<Glyph>, title: impl Into<std::borrow::Cow<'a, str>>) -> Self {
        Self {
            icon: icon.into(),
            icon_class: TextClass::Muted,
            tile: None,
            title: title.into(),
            subtitle: None,
            trailing: None,
            hover_action: None,
            mono_subtitle: false,
            on_double_press: None,
            on_menu: None,
            selected: false,
            on_press: None,
        }
    }
    pub fn subtitle(mut self, s: impl Into<String>) -> Self {
        self.subtitle = Some(s.into());
        self
    }
    pub fn trailing(mut self, e: impl Into<Element<'a, M>>) -> Self {
        self.trailing = Some(e.into());
        self
    }
    /// An action that appears on hover (run, copy), so resting rows stay quiet.
    pub fn hover_action(mut self, e: impl Into<Element<'a, M>>) -> Self {
        self.hover_action = Some(e.into());
        self
    }
    pub fn icon_class(mut self, c: TextClass) -> Self {
        self.icon_class = c;
        self
    }
    pub fn tile(mut self, tone: crate::Tone) -> Self {
        self.tile = Some(tone);
        self
    }
    pub fn selected(mut self, s: bool) -> Self {
        self.selected = s;
        self
    }
    pub fn mono_subtitle(mut self) -> Self {
        self.mono_subtitle = true;
        self
    }
    /// A double click: for rows whose action should not fire by accident.
    pub fn on_double_press(mut self, m: M) -> Self {
        self.on_double_press = Some(m);
        self
    }
    pub fn on_menu(mut self, f: impl Fn(iced::Point) -> M + 'a) -> Self {
        self.on_menu = Some(Box::new(f));
        self
    }

    pub fn on_press(mut self, m: M) -> Self {
        self.on_press = Some(m);
        self
    }
}

impl<'a, M: Clone + 'a> From<ListRow<'a, M>> for Element<'a, M> {
    fn from(r: ListRow<'a, M>) -> Self {
        use crate::headless::list as ids;
        let mut texts = column![typography::fit(r.title, Type::LABEL, TextClass::Primary)]
            .spacing(tokens::space::HAIRLINE)
            .width(Length::Fill);
        if let Some(s) = r.subtitle {
            let ty = if r.mono_subtitle {
                Type::CAPTION_MONO
            } else {
                Type::CAPTION
            };
            texts = texts.push(typography::fit(s, ty, TextClass::Muted));
        }
        let lead = match r.tile {
            Some(tone) => super::tile(r.icon, tone, super::TileSize::Sm),
            None => r.icon.view(tokens::icon::MD, r.icon_class),
        };
        // The lead column is one width in every row, a tile or a bare
        // icon, so titles start at one x down the list.
        let lead = container(lead)
            .id(ids::LEAD)
            .width(tokens::list::LEAD)
            .center_x(tokens::list::LEAD);
        let texts = container(texts).id(ids::TITLE).width(Length::Fill);
        let mut content = row![lead, texts]
            .spacing(tokens::space::ICON_GAP)
            .height(tokens::list::ROW_HEIGHT)
            .align_y(alignment::Vertical::Center);
        if let Some(t) = r.trailing {
            content = content.push(t);
        }
        let mut base = Pressable::new(
            content,
            Class::Row {
                selected: r.selected,
            },
        )
        .padding([0.0, tokens::inset::ROW[1]])
        .on_press_maybe(r.on_press);
        if let Some(m) = r.on_double_press {
            base = base.on_double_press(m);
        }
        if let Some(f) = r.on_menu {
            base = base.on_menu(f);
        }
        let row: Element<'a, M> = match r.hover_action {
            None => base.into(),
            Some(action) => hover(
                base,
                container(action)
                    .padding([0.0, tokens::inset::ROW[1]])
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(alignment::Horizontal::Right)
                    .align_y(alignment::Vertical::Center),
            ),
        };
        container(row).id(ids::ROW).width(Length::Fill).into()
    }
}

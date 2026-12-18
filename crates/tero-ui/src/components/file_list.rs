//! File browser rows: a column header and one row per directory entry,
//! shared by the local and remote panes of the SFTP browser.
use super::typography;
use super::typography::Type;
use crate::style::{button::Class, text::Class as TextClass};
use crate::{Element, Icon, Tone, tokens};
use iced::widget::{button, container, row, text};
use iced::{Length, alignment};
use std::borrow::Cow;

use tokens::layout::{FILE_MODE as MODE_W, FILE_MODIFIED as MODIFIED_W, FILE_SIZE as SIZE_W};

/// Which columns a file list shows beside the name, for its width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileColumns {
    pub size: bool,
    pub modified: bool,
    pub mode: bool,
}

impl FileColumns {
    /// As many columns as fit in `width` while the name keeps its minimum.
    /// Size goes last, then modified; mode (remote only) goes first.
    pub fn fit(width: f32, with_mode: bool) -> Self {
        let gap = tokens::space::MD;
        let inner =
            width - 2.0 * tokens::inset::FILE_ROW[1] - tokens::icon::MD - tokens::space::ICON_GAP;
        let mut room = inner - tokens::layout::FILE_NAME_MIN;
        let mut take = |w: f32| {
            let fits = room >= w + gap;
            if fits {
                room -= w + gap;
            }
            fits
        };
        let size = take(SIZE_W);
        let modified = size && take(MODIFIED_W);
        let mode = with_mode && modified && take(MODE_W);
        Self {
            size,
            modified,
            mode,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Folder,
    File,
    Link,
}

impl FileKind {
    /// Icon and tint, refined by the file name's extension.
    fn glyph(self, name: &str) -> (Icon, TextClass) {
        match self {
            FileKind::Folder => (Icon::Folder, TextClass::Tone(Tone::Accent)),
            FileKind::Link => (Icon::Link, TextClass::Tone(Tone::Info)),
            FileKind::File => {
                let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
                match ext.as_deref() {
                    Some(
                        "rs" | "ts" | "tsx" | "js" | "jsx" | "py" | "go" | "c" | "h" | "cpp"
                        | "java" | "rb" | "sh" | "bash" | "zsh" | "json" | "toml" | "yaml" | "yml"
                        | "conf" | "ini" | "sql" | "html" | "css",
                    ) => (Icon::FileCode, TextClass::Secondary),
                    Some("pem" | "key" | "pub" | "crt") => {
                        (Icon::Key, TextClass::Tone(Tone::Warning))
                    }
                    _ => (Icon::File, TextClass::Muted),
                }
            }
        }
    }
}

/// Column titles aligned with [`FileRow`].
pub fn file_header<'a, M: 'a>(cols: FileColumns) -> Element<'a, M> {
    let cell = |label: &'a str, w: f32, right: bool| {
        let t = typography::caption(label).width(w);
        if right {
            t.align_x(alignment::Horizontal::Right)
        } else {
            t
        }
    };
    let mut r = row![typography::caption("NAME").width(Length::Fill)].spacing(tokens::space::MD);
    if cols.size {
        r = r.push(cell("SIZE", SIZE_W, true));
    }
    if cols.modified {
        r = r.push(cell("MODIFIED", MODIFIED_W, false));
    }
    if cols.mode {
        r = r.push(cell("MODE", MODE_W, false));
    }
    iced::widget::container(r)
        .padding(tokens::inset::FILE_ROW)
        .into()
}

/// One directory entry.
pub struct FileRow<'a, M> {
    kind: FileKind,
    name: Cow<'a, str>,
    size: String,
    modified: String,
    mode: Option<String>,
    columns: FileColumns,
    selected: bool,
    dimmed: bool,
    on_press: Option<M>,
}

impl<'a, M> FileRow<'a, M> {
    pub fn new(kind: FileKind, name: impl Into<Cow<'a, str>>) -> Self {
        Self {
            kind,
            name: name.into(),
            size: String::new(),
            modified: String::new(),
            mode: None,
            columns: FileColumns {
                size: true,
                modified: true,
                mode: true,
            },
            selected: false,
            dimmed: false,
            on_press: None,
        }
    }

    pub fn size(mut self, s: impl Into<String>) -> Self {
        self.size = s.into();
        self
    }

    pub fn modified(mut self, s: impl Into<String>) -> Self {
        self.modified = s.into();
        self
    }

    /// Permission string; when set, the row shows the MODE column.
    pub fn mode(mut self, s: impl Into<String>) -> Self {
        self.mode = Some(s.into());
        self
    }

    /// The columns to show, from [`FileColumns::fit`].
    pub fn columns(mut self, c: FileColumns) -> Self {
        self.columns = c;
        self
    }

    pub fn selected(mut self, s: bool) -> Self {
        self.selected = s;
        self
    }

    /// Render quieter (hidden files).
    pub fn dimmed(mut self, d: bool) -> Self {
        self.dimmed = d;
        self
    }

    pub fn on_press(mut self, m: M) -> Self {
        self.on_press = Some(m);
        self
    }
}

impl<'a, M: Clone + 'a> From<FileRow<'a, M>> for Element<'a, M> {
    fn from(r: FileRow<'a, M>) -> Self {
        let (icon, tint) = r.kind.glyph(&r.name);
        let name_class = if r.dimmed {
            TextClass::Muted
        } else {
            TextClass::Primary
        };
        use crate::headless::list as ids;
        let content = row![
            container(icon.view(tokens::icon::MD, tint)).id(ids::LEAD),
            container(typography::fit(
                r.name.clone(),
                if r.kind == FileKind::Folder {
                    Type::LABEL
                } else {
                    Type::BODY
                },
                name_class,
            ))
            .id(ids::TITLE),
        ]
        .spacing(tokens::space::ICON_GAP)
        .align_y(alignment::Vertical::Center)
        .width(Length::Fill);
        let mut content = row![content]
            .spacing(tokens::space::MD)
            .align_y(alignment::Vertical::Center);
        if r.columns.size {
            content = content.push(
                typography::small(r.size)
                    .width(SIZE_W)
                    .align_x(alignment::Horizontal::Right)
                    .wrapping(text::Wrapping::None),
            );
        }
        if r.columns.modified {
            content = content.push(
                typography::small(r.modified)
                    .width(MODIFIED_W)
                    .class(TextClass::Muted)
                    .wrapping(text::Wrapping::None),
            );
        }
        if let Some(mode) = r.mode.filter(|_| r.columns.mode) {
            content = content.push(
                typography::mono(mode)
                    .size(tokens::text::CAPTION)
                    .width(MODE_W)
                    .class(TextClass::Muted)
                    .wrapping(text::Wrapping::None),
            );
        }
        container(
            button(content)
                .padding(tokens::inset::FILE_ROW)
                .width(Length::Fill)
                .class(Class::Row {
                    selected: r.selected,
                })
                .on_press_maybe(r.on_press),
        )
        .id(ids::ROW)
        .width(Length::Fill)
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::FileColumns;

    #[test]
    fn columns_drop_out_as_the_list_narrows() {
        let all = FileColumns::fit(800.0, true);
        assert!(all.size && all.modified && all.mode);
        let local = FileColumns::fit(800.0, false);
        assert!(local.size && local.modified && !local.mode);
        let narrow = FileColumns::fit(420.0, true);
        assert!(narrow.size && narrow.modified && !narrow.mode);
        let tight = FileColumns::fit(280.0, true);
        assert!(tight.size && !tight.modified && !tight.mode);
        let none = FileColumns::fit(180.0, true);
        assert_eq!(
            none,
            FileColumns {
                size: false,
                modified: false,
                mode: false
            }
        );
    }
}

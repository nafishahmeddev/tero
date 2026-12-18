//! Drawing the browser: two panes, the transfer queue and dialogs.
use super::ops::valid_name;
use super::{Ask, Browser, Dialog, Location, Message, PATH_FIELD, Progress, Remote, Side};
use iced::widget::tooltip::Position;
use iced::widget::{column, container, mouse_area, responsive, row, rule, space, text};
use iced::{Length, Padding, alignment};
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use tero_core::Safe;
use tero_core::sftp::{Entry, Kind};
use tero_ui::components::typography::Type;
use tero_ui::components::{
    Button, FileColumns, FileKind, FileRow, ListRow, Size, TextField, Transfer, TransferState,
    breadcrumbs, dialog, file_header, list_card, scroll, search_field, tip, typography,
};
use tero_ui::drag::{self, Zones};
use tero_ui::style::{button::Class as Btn, container::Class as Box_, text::Class as TextClass};
use tero_ui::{Element, Icon, Tone, format, tokens};

impl Browser {
    /// Both sides and the transfers; `safe` gives the remote side's host
    /// picker its hosts.
    pub fn view<'a>(&'a self, safe: &'a Safe) -> Element<'a, Message> {
        let panes = row![
            self.pane_view(Side::Local, safe),
            rule::vertical(1),
            self.pane_view(Side::Remote, safe),
        ]
        .height(Length::Fill);
        let mut col = column![panes];
        if !self.jobs.is_empty() {
            col = col.push(rule::horizontal(1)).push(self.jobs_view());
        }
        col.into()
    }

    pub(super) fn pane_view<'a>(&'a self, side: Side, safe: &'a Safe) -> Element<'a, Message> {
        let pane = self.pane(side);
        let (title, subtitle, icon) = match (side, &self.remote) {
            (Side::Local, _) => ("This computer", "Local", Icon::ThisComputer),
            (Side::Remote, Remote::Picking) => ("Remote", "Pick a host to connect", Icon::Host),
            (Side::Remote, Remote::Connecting(h)) => (h.as_str(), "Connecting", Icon::Host),
            (Side::Remote, _) => (self.host.as_str(), "Remote", Icon::Host),
        };
        let has_sel = pane.selected.is_some();
        let ready =
            pane.location.is_some() && !matches!(side, Side::Remote if self.sftp().is_none());
        let tool = |i: Icon, m: Message, enabled: bool| {
            Button::icon_only(i)
                .size(Size::Sm)
                .class(Btn::Ghost)
                .on_press_maybe(enabled.then_some(m))
        };
        let (send_label, send_icon) = match side {
            Side::Local => ("Upload", Icon::Upload),
            Side::Remote => ("Download", Icon::Download),
        };
        let send_to = (has_sel && self.sftp().is_some()).then_some(Message::Send(side));
        // A narrow pane keeps the title readable: the button loses its label
        // and says it in a tooltip instead.
        let head = responsive(move |space| {
            let send: Element<'_, Message> = if space.width >= tokens::layout::FILE_PANE_LABELS_MIN
            {
                Button::new(send_label, Btn::Soft(Tone::Accent))
                    .icon(send_icon)
                    .size(Size::Sm)
                    .on_press_maybe(send_to.clone())
                    .into()
            } else {
                tip(
                    Button::icon_only(send_icon)
                        .class(Btn::Soft(Tone::Accent))
                        .size(Size::Sm)
                        .on_press_maybe(send_to.clone()),
                    send_label,
                    Position::Bottom,
                )
            };
            let disconnect = (side == Side::Remote && self.is_connected()).then(|| {
                tip(
                    Button::icon_only(Icon::Disconnect)
                        .size(Size::Sm)
                        .class(Btn::Ghost)
                        .on_press(Message::Disconnect),
                    "Disconnect",
                    Position::Bottom,
                )
            });
            row![
                Icon::view(icon, tokens::icon::MD, TextClass::Secondary),
                column![
                    typography::fit(title, Type::LABEL, TextClass::Primary),
                    typography::fit(subtitle, Type::CAPTION, TextClass::Muted),
                ]
                .spacing(tokens::space::XXS)
                .width(Length::Fill),
            ]
            .push(disconnect)
            .push(send)
            .spacing(tokens::space::MD)
            .align_y(alignment::Vertical::Center)
            .into()
        })
        .height(Length::Shrink);

        let toolbar = row![
            tool(Icon::ParentFolder, Message::Up(side), ready),
            tool(Icon::Home, Message::Home(side), ready),
            // Said in words: every reload drawing is a turning arrow.
            Button::ghost("Reload")
                .size(Size::Sm)
                .on_press_maybe(ready.then_some(Message::Refresh(side))),
            container(rule::vertical(1))
                .height(tokens::icon::MD)
                .padding([0.0, tokens::space::XS]),
            self.path_bar(side),
            tool(Icon::NewFolder, Message::Ask(side, Ask::NewFolder), ready),
            tool(Icon::Edit, Message::Ask(side, Ask::Rename), has_sel),
            tool(Icon::Delete, Message::Ask(side, Ask::Delete), has_sel),
        ]
        .spacing(tokens::space::XXS)
        .align_y(alignment::Vertical::Center);

        let body: Element<'_, Message> = match (side, &self.remote) {
            (Side::Remote, Remote::Picking) => self.host_picker(safe),
            (Side::Remote, Remote::Connecting(_)) => centered(
                Icon::Spinner,
                Tone::Accent,
                "Connecting",
                "Signing in to the server",
            ),
            (Side::Remote, Remote::Opening) => centered(
                Icon::Spinner,
                Tone::Accent,
                "Opening SFTP",
                "Starting a file channel on this connection",
            ),
            (Side::Remote, Remote::Failed(e)) => column![
                centered(Icon::Disconnect, Tone::Danger, "Couldn't open SFTP", e),
                container(
                    Button::secondary("Pick another host")
                        .icon(Icon::Host)
                        .size(Size::Sm)
                        .on_press(Message::Disconnect)
                )
                .center_x(Length::Fill),
            ]
            .into(),
            _ => self.list_view(side),
        };

        container(
            // The folder tools only once there is a folder to act on.
            column![head]
                .push(pane.location.is_some().then_some(toolbar))
                .push(body)
                .spacing(tokens::space::SM)
                .height(Length::Fill),
        )
        .padding(tokens::space::LG)
        .width(Length::FillPortion(1))
        .height(Length::Fill)
        .into()
    }

    /// The remote side before a server is chosen: every host, searchable;
    /// a press connects.
    fn host_picker<'a>(&'a self, safe: &'a Safe) -> Element<'a, Message> {
        let hosts: Vec<Element<'a, Message>> = safe
            .hosts
            .iter()
            .filter(|h| crate::screen::hosts::matches_query(h, &self.host_query))
            .map(|h| {
                ListRow::new(crate::screen::host_glyph(h), h.label.as_str())
                    .icon_class(TextClass::Tone(crate::screen::host_tone(h)))
                    .subtitle(crate::screen::hosts::address(h))
                    .on_press(Message::PickHost(h.id))
                    .into()
            })
            .collect();
        let list: Element<'a, Message> = if safe.hosts.is_empty() {
            centered(
                Icon::Host,
                Tone::Neutral,
                "No hosts yet",
                "Add a host in the Safe to browse its files.",
            )
        } else if hosts.is_empty() {
            centered(
                Icon::Search,
                Tone::Neutral,
                "No matches",
                "Try part of a name, address or tag.",
            )
        } else {
            scroll(column(hosts).spacing(tokens::space::XXS)).into()
        };
        column![
            search_field("Search hosts", &self.host_query, Message::HostQuery, None),
            list,
        ]
        .spacing(tokens::space::SM)
        .height(Length::Fill)
        .into()
    }

    /// The folder's path: crumbs to click, or (a click beside them) a
    /// field to type a path in; Return goes there, Esc puts the crumbs
    /// back.
    fn path_bar(&self, side: Side) -> Element<'_, Message> {
        if let Some(typed) = self.typing.as_ref().filter(|t| t.side == side) {
            return container(
                TextField::new("~/path/to/folder", &typed.text)
                    .id(PATH_FIELD)
                    .mono()
                    .on_input(Message::PathInput)
                    .on_submit(Message::PathSubmit),
            )
            .width(Length::Fill)
            .into();
        }
        tip(
            mouse_area(
                container(self.path_view(side))
                    .width(Length::Fill)
                    .height(tokens::control::SM)
                    .align_y(alignment::Vertical::Center),
            )
            .on_press(Message::EditPath(side))
            .interaction(iced::mouse::Interaction::Text),
            "Click beside the path to type one",
            Position::Bottom,
        )
    }

    pub(super) fn path_view(&self, side: Side) -> Element<'_, Message> {
        let pane = self.pane(side);
        let Some(at) = &pane.location else {
            return space().into();
        };
        // Under home: start from `~`; otherwise from the root.
        let (root_label, root, rest) = match (at, &pane.home) {
            (Location::Local(p), Some(Location::Local(h))) if p.starts_with(h) => (
                "~".to_string(),
                Location::Local(h.clone()),
                p.strip_prefix(h).unwrap_or(Path::new("")).to_path_buf(),
            ),
            (Location::Remote(p), Some(Location::Remote(h)))
                if p == h || p.starts_with(&format!("{}/", h.trim_end_matches('/'))) =>
            {
                (
                    "~".to_string(),
                    Location::Remote(h.clone()),
                    PathBuf::from(p[h.len()..].trim_start_matches('/')),
                )
            }
            (Location::Local(p), _) => {
                let root: PathBuf = p.ancestors().last().unwrap_or(p).into();
                let rest = p.strip_prefix(&root).unwrap_or(p).to_path_buf();
                (root.display().to_string(), Location::Local(root), rest)
            }
            (Location::Remote(p), _) => (
                "/".to_string(),
                Location::Remote("/".into()),
                PathBuf::from(p.trim_start_matches('/')),
            ),
        };
        let mut crumbs = Vec::new();
        let mut cur = root.clone();
        for part in rest.components() {
            let name = part.as_os_str().to_string_lossy().into_owned();
            cur = cur.join(&name);
            crumbs.push((name, Message::Navigate(cur.clone())));
        }
        breadcrumbs((root_label, Message::Navigate(root)), crumbs)
    }

    pub(super) fn list_view(&self, side: Side) -> Element<'_, Message> {
        let pane = self.pane(side);
        if let Some(e) = &pane.error {
            return column![
                centered(Icon::Warning, Tone::Danger, "Can't open this folder", e),
                container(
                    Button::secondary("Go up")
                        .icon(Icon::ParentFolder)
                        .size(Size::Sm)
                        .on_press(Message::Up(side))
                )
                .center_x(Length::Fill),
            ]
            .into();
        }
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let visible: Vec<&Entry> = pane
            .entries
            .iter()
            .filter(|e| self.show_hidden || !e.is_hidden())
            .collect();
        let hidden = pane.entries.len() - visible.len();
        let shown = visible.len();
        let show_mode = side == Side::Remote;

        let rows: Element<'_, Message> = if shown == 0 && !pane.loading {
            centered(
                Icon::Files,
                Tone::Neutral,
                "This folder is empty",
                if hidden > 0 {
                    "Only hidden files here"
                } else {
                    "Upload or create a folder to start"
                },
            )
        } else {
            let list = move |cols: FileColumns| {
                column(visible.iter().map(move |e| {
                    let kind = match e.kind {
                        Kind::Dir => FileKind::Folder,
                        Kind::File => FileKind::File,
                        Kind::Symlink => FileKind::Link,
                    };
                    let mut r = FileRow::new(kind, e.name.as_str())
                        .size(if e.kind == Kind::File {
                            format::bytes(e.size)
                        } else {
                            "\u{2014}".into()
                        })
                        .modified(e.modified.map(|m| format::ago(m, now)).unwrap_or_default())
                        .dimmed(e.is_hidden())
                        .selected(pane.selected.as_deref() == Some(e.name.as_str()))
                        .columns(cols)
                        .on_press(Message::Press(side, e.name.clone()));
                    if show_mode {
                        r = r.mode(e.permissions.map(format::mode).unwrap_or_default());
                    }
                    // Drag a row to the other side to copy it there;
                    // right-click for its menu.
                    let name = e.name.clone();
                    drag::source(r, (side, e.name.clone()), Message::Drag)
                        .on_menu(move |p| Message::Menu(side, name.clone(), p))
                        .into()
                }))
                .spacing(tokens::space::XXS)
            };
            // Rows give the scrollbar its gutter; the header keeps the same
            // gutter so its columns line up with theirs.
            responsive(move |space| {
                let cols = FileColumns::fit(space.width - tokens::layout::SCROLL_GUTTER, show_mode);
                column![
                    container(file_header(cols))
                        .padding(Padding::ZERO.right(tokens::layout::SCROLL_GUTTER)),
                    rule::horizontal(1),
                    scroll(list(cols))
                ]
                .spacing(tokens::space::XXS)
                .into()
            })
            .into()
        };

        let selection = pane.selected_entry().map(|e| match e.kind {
            Kind::File => format!("{} selected \u{b7} {}", e.name, format::bytes(e.size)),
            _ => format!("{} selected", e.name),
        });
        let footer = row![
            typography::small(match selection {
                Some(s) => s,
                None => format::count(shown, "item"),
            })
            .wrapping(text::Wrapping::None),
            space::horizontal(),
            Button::new(
                if self.show_hidden {
                    "Hide hidden".to_string()
                } else {
                    format!("{hidden} hidden")
                },
                Btn::Link
            )
            .icon(if self.show_hidden {
                Icon::Hide
            } else {
                Icon::Show
            })
            .size(Size::Sm)
            .on_press_maybe((hidden > 0 || self.show_hidden).then_some(Message::ToggleHidden)),
        ]
        .align_y(alignment::Vertical::Center);

        column![
            // A row from the other side, dropped here, is copied here.
            drag::target(
                list_card(rows).height(Length::Fill),
                self.dragging
                    .clone()
                    .filter(|(from, _)| *from != side && self.sftp().is_some()),
                Zones::Whole,
                |row, _| Message::Dropped(row),
            )
            .hint(move |_| match side {
                Side::Local => "Download here".to_owned(),
                Side::Remote => "Upload here".to_owned(),
            }),
            footer
        ]
        .spacing(tokens::space::SM)
        .height(Length::Fill)
        .into()
    }

    pub(super) fn jobs_view(&self) -> Element<'_, Message> {
        let items = self.jobs.iter().rev().map(|j| {
            let (state, detail) = match &j.progress {
                Progress::Running => {
                    let secs = j.started.elapsed().as_secs_f64().max(0.1);
                    let rate = format::rate(j.done as f64 / secs);
                    let detail = match j.total {
                        Some(t) => format!(
                            "{} of {} \u{b7} {rate}",
                            format::bytes(j.done),
                            format::bytes(t)
                        ),
                        None => "Preparing\u{2026}".into(),
                    };
                    (TransferState::Running, detail)
                }
                Progress::Done => (
                    TransferState::Done,
                    format!("{} \u{b7} {}", format::bytes(j.done), j.dest.display()),
                ),
                Progress::Failed(e) => (TransferState::Failed, e.clone()),
            };
            let progress = match (j.total, &j.progress) {
                (_, Progress::Done) => 1.0,
                (Some(t), _) if t > 0 => j.done as f32 / t as f32,
                _ => 0.0,
            };
            Element::from(Transfer {
                direction: j.direction,
                name: j.name.as_str(),
                detail,
                progress,
                state,
                on_dismiss: Some(Message::Dismiss(j.id)),
            })
        });
        let finished = self.jobs.len() - self.running();
        let head = row![
            typography::caption("TRANSFERS"),
            space::horizontal(),
            Button::new("Clear finished", Btn::Link)
                .size(Size::Sm)
                .on_press_maybe((finished > 0).then_some(Message::ClearFinished)),
        ]
        .align_y(alignment::Vertical::Center);
        container(
            column![
                head,
                scroll(column(items).spacing(tokens::space::MD)).height(Length::Shrink)
            ]
            .spacing(tokens::space::SM),
        )
        .padding([tokens::space::MD, tokens::space::LG])
        .max_height(tokens::layout::TRANSFERS_MAX_HEIGHT)
        .width(Length::Fill)
        .class(Box_::Panel)
        .into()
    }

    /// The open dialog, for the app to layer over the whole window.
    pub fn dialog_view(&self) -> Option<Element<'_, Message>> {
        let where_ = |side: Side| match side {
            Side::Local => "this computer",
            Side::Remote => self.host.as_str(),
        };
        let d = self.dialog.as_ref()?;
        Some(match d {
            Dialog::NewFolder { side, name } | Dialog::Rename { side, name, .. } => {
                let renaming = matches!(d, Dialog::Rename { .. });
                let title = if renaming { "Rename" } else { "New folder" };
                let ok = valid_name(name.trim());
                let note = if ok || name.is_empty() {
                    None
                } else {
                    Some("Names can't contain / or be . or ..")
                };
                dialog(
                    title,
                    column![
                        TextField::new("Folder name", name)
                            .label(if renaming { "New name" } else { "Name" })
                            .icon(if renaming { Icon::Edit } else { Icon::Folder })
                            .error(note)
                            .on_input(Message::DialogInput)
                            .on_submit(Message::DialogSubmit),
                        typography::small(format!("On {}", where_(*side))),
                    ]
                    .spacing(tokens::form::FIELD_GAP),
                    vec![
                        Button::secondary("Cancel")
                            .on_press(Message::DialogCancel)
                            .into(),
                        Button::primary(if renaming { "Rename" } else { "Create" })
                            .on_press_maybe(ok.then_some(Message::DialogSubmit))
                            .into(),
                    ],
                    Message::DialogCancel,
                )
                .into()
            }
            Dialog::Delete { side, entry } => dialog(
                "Delete permanently?",
                typography::body(if entry.is_dir() {
                    format!(
                        "\u{201c}{}\u{201d} and everything inside it will be deleted from {}. This can't be undone.",
                        entry.name,
                        where_(*side)
                    )
                } else {
                    format!(
                        "\u{201c}{}\u{201d} will be deleted from {}. This can't be undone.",
                        entry.name,
                        where_(*side)
                    )
                })
                .wrapping(text::Wrapping::Word),
                vec![
                    Button::secondary("Cancel")
                        .on_press(Message::DialogCancel)
                        .into(),
                    Button::danger("Delete")
                        .icon(Icon::Delete)
                        .on_press(Message::DialogSubmit)
                        .into(),
                ],
                Message::DialogCancel,
            )
            .into(),
        })
    }
}

fn centered<'a>(
    icon: Icon,
    tone: Tone,
    title: &'a str,
    body: impl text::IntoFragment<'a>,
) -> Element<'a, Message> {
    container(
        column![
            icon.view(tokens::icon::XL, TextClass::Tone(tone)),
            typography::label(title).class(TextClass::Primary),
            container(
                typography::small(body)
                    .wrapping(text::Wrapping::WordOrGlyph)
                    .align_x(alignment::Horizontal::Center)
            )
            .max_width(tokens::layout::NOTE_WIDTH),
        ]
        .spacing(tokens::space::SM)
        .align_x(alignment::Horizontal::Center),
    )
    .center(Length::Fill)
    .into()
}

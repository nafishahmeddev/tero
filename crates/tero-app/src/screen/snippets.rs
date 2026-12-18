//! Saved commands that can be sent to the active session.
use super::listing::{self, Listing, Page};
use iced::widget::column;
use iced::widget::tooltip::Position;
use tero_core::{Safe, Snippet};
use tero_ui::components::library::{self, Item};
use tero_ui::components::{
    Button, SidePane, Size, TextField, empty_state, form_section, scroll_padded, tip,
};
use tero_ui::style::button::Class as Btn;
use tero_ui::{Element, Icon, Tone, tokens};
use uuid::Uuid;

#[derive(Debug, Default)]
pub struct State {
    pub draft: Option<Draft>,
    pub listing: Listing,
    /// The snippet last clicked.
    pub selected: Option<Uuid>,
}

#[derive(Debug, Clone, Default)]
pub struct Draft {
    pub id: Option<Uuid>,
    pub label: String,
    pub command: String,
}

#[derive(Debug, Clone)]
pub enum Message {
    New,
    /// A click: picks it, and the open editor (if any) follows.
    Select(Uuid),
    Edit(Uuid),
    Label(String),
    Command(String),
    Save,
    Cancel,
    Delete(Uuid),
    Run(Uuid),
    /// Search, view and sort, shared with every safe page.
    List(listing::Message),
    /// Right-click on a snippet: select it and open its menu here.
    Menu(Uuid, iced::Point),
}

pub enum Action {
    None,
    Save(Snippet),
    Delete(Uuid),
    Run(Uuid),
    Menu(Uuid, iced::Point),
}

pub fn update(state: &mut State, safe: &Safe, msg: Message) -> Action {
    match msg {
        Message::New => state.draft = Some(Draft::default()),
        Message::Select(id) => {
            state.selected = Some(id);
            if state.draft.is_some() {
                return update(state, safe, Message::Edit(id));
            }
        }
        Message::Edit(id) => {
            state.selected = Some(id);
            if let Some(s) = safe.snippets.iter().find(|s| s.id == id) {
                state.draft = Some(Draft {
                    id: Some(id),
                    label: s.label.clone(),
                    command: s.command.clone(),
                });
            }
        }
        Message::Label(v) => {
            if let Some(d) = &mut state.draft {
                d.label = v;
            }
        }
        Message::Command(v) => {
            if let Some(d) = &mut state.draft {
                d.command = v;
            }
        }
        Message::Cancel => state.draft = None,
        Message::Save => {
            if let Some(d) = state.draft.take() {
                if d.command.trim().is_empty() {
                    state.draft = Some(d);
                    return Action::None;
                }
                let label = if d.label.trim().is_empty() {
                    d.command.trim().chars().take(32).collect()
                } else {
                    d.label.trim().to_string()
                };
                return Action::Save(Snippet {
                    id: d.id.unwrap_or_else(Uuid::new_v4),
                    label,
                    command: d.command,
                });
            }
        }
        Message::Delete(id) => {
            state.draft = None;
            return Action::Delete(id);
        }
        // The app handles the list's messages for every page alike.
        Message::List(_) => {}
        Message::Run(id) => return Action::Run(id),
        Message::Menu(id, at) => {
            state.selected = Some(id);
            return Action::Menu(id, at);
        }
    }
    Action::None
}

pub fn view<'a>(state: &'a State, safe: &'a Safe, can_run: bool) -> Element<'a, Message> {
    let bar = listing::bar(
        Page::Snippets,
        &state.listing,
        Some("Find a snippet or command…"),
        |labelled| {
            let new = if labelled {
                Button::secondary("New snippet")
            } else {
                Button::icon_only(Icon::Add).class(Btn::Secondary)
            };
            vec![new.icon(Icon::Add).on_press(Message::New).into()]
        },
        Vec::new,
        Message::List,
    );
    let body: Element<'a, Message> = if safe.snippets.is_empty() {
        empty_state(
            Icon::Snippet,
            "Create a snippet",
            "Save the commands you type every day and run them in a session with one click.",
            Some(
                Button::secondary("New snippet")
                    .icon(Icon::Add)
                    .on_press(Message::New)
                    .into(),
            ),
        )
    } else {
        let selected = state.selected;
        let q = state.listing.query();
        let found: Vec<&Snippet> = safe
            .snippets
            .iter()
            .filter(|s| listing::finds(&q, [s.label.as_str(), s.command.as_str()]))
            .collect();
        let found = listing::ordered(&state.listing, found, |s| s.label.clone());
        if found.is_empty() {
            return column![bar, listing::no_matches(Message::List)].into();
        }
        let cards = found
            .into_iter()
            .map(|s| {
                let id = s.id;
                let mut item = Item::new(Icon::Snippet, Tone::Accent, &s.label, s.command.clone())
                    .selected(selected == Some(s.id))
                    .on_select(Message::Select(s.id))
                    .on_edit(Message::Edit(s.id))
                    .on_menu(move |at| Message::Menu(id, at));
                if can_run {
                    item = item.on_open(Message::Run(s.id));
                }
                item.view(state.listing.view)
            })
            .collect();
        scroll_padded(
            library::section("Snippets", None, library::items(state.listing.view, cards)),
            tokens::inset::SCREEN,
        )
        .into()
    };
    column![bar, body].into()
}

/// The snippet being made or changed, in the side pane.
pub fn pane(state: &State, can_run: bool) -> Option<Element<'_, Message>> {
    let d = state.draft.as_ref()?;
    // A saved snippet can be run (double-click on its card does the same)
    // or deleted from here.
    let actions = match d.id {
        Some(id) => vec![
            tip(
                Button::icon_only(Icon::Run)
                    .size(Size::Sm)
                    .on_press_maybe(can_run.then_some(Message::Run(id))),
                if can_run {
                    "Run in the session"
                } else {
                    "Open a session to run it"
                },
                Position::Bottom,
            ),
            tip(
                Button::icon_only(Icon::Delete)
                    .size(Size::Sm)
                    .on_press(Message::Delete(id)),
                "Delete",
                Position::Bottom,
            ),
        ],
        None => vec![],
    };
    let body = form_section(
        None,
        column![
            TextField::new("Name, e.g. Restart API", &d.label)
                .icon(Icon::Tag)
                .tall()
                .on_input(Message::Label),
            TextField::new("docker compose restart api", &d.command)
                .icon(Icon::Terminal)
                .mono()
                .tall()
                .on_input(Message::Command)
                .on_submit(Message::Save),
        ]
        .spacing(tokens::form::FIELD_GAP),
    );
    Some(
        SidePane {
            title: if d.id.is_some() {
                "Edit snippet"
            } else {
                "New snippet"
            },
            actions,
            on_close: Message::Cancel,
            body,
            footer: Some(
                Button::primary("Save snippet")
                    .fill()
                    .on_press(Message::Save)
                    .into(),
            ),
        }
        .into(),
    )
}

#[cfg(test)]
mod tests {
    use super::{Action, Message, State, update};
    use tero_core::{Safe, Snippet};

    #[test]
    fn a_click_opens_the_editor_only_when_it_is_already_open() {
        let mut safe = Safe::default();
        let snippet = |label: &str, command: &str| Snippet {
            id: uuid::Uuid::new_v4(),
            label: label.into(),
            command: command.into(),
        };
        let (a, b) = (snippet("disk", "df -h"), snippet("load", "uptime"));
        let (ia, ib) = (a.id, b.id);
        safe.snippets = vec![a, b];
        let mut s = State::default();
        update(&mut s, &safe, Message::Select(ia));
        assert!(s.draft.is_none());
        update(&mut s, &safe, Message::Edit(ia));
        update(&mut s, &safe, Message::Select(ib));
        assert_eq!(s.draft.as_ref().and_then(|d| d.id), Some(ib));
    }

    #[test]
    fn a_right_click_selects_the_snippet_and_asks_for_its_menu() {
        let safe = Safe::default();
        let id = uuid::Uuid::new_v4();
        let at = iced::Point::new(10.0, 20.0);
        let mut s = State::default();
        let action = update(&mut s, &safe, Message::Menu(id, at));
        assert_eq!(s.selected, Some(id));
        assert!(matches!(action, Action::Menu(i, p) if i == id && p == at));
        assert!(s.draft.is_none(), "a menu does not open the editor");
    }
}

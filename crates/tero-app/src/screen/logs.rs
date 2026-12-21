//! Logs: every session opened, under its local day. Double-click
//! connects again; a click shows the session's details, where it can be
//! bookmarked with a note; right-click offers Connect, Bookmark and
//! Remove. Bookmarks can be shown alone or first, and the log filtered
//! by safe.
use super::host_glyph;
use super::listing::{self, Listing, Page};
use iced::Point;
use iced::widget::column;
use tero_core::Safe;
use tero_core::history::{Entry, Event, History, Outcome};
use tero_core::safe::shelf::Shelf;
use tero_ui::components::library::{self, Item, ViewMode};
use tero_ui::components::{
    Button, Presence, SidePane, TextField, button_row, empty_state, field_row, field_rows, form,
    form_section, menu_picker, scroll_padded, segmented, typography,
};
use tero_ui::format::{self, TimeZone};
use tero_ui::{Element, Glyph, Icon, Tone, tokens};
use uuid::Uuid;

/// Which entries show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Filter {
    #[default]
    All,
    Bookmarked,
}

/// The order entries show in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Order {
    #[default]
    Newest,
    Oldest,
    /// Bookmarked entries in a section of their own, then the rest.
    BookmarksFirst,
}

impl Order {
    pub const ALL: [Order; 3] = [Order::Newest, Order::Oldest, Order::BookmarksFirst];

    pub fn label(self) -> &'static str {
        match self {
            Order::Newest => "Newest first",
            Order::Oldest => "Oldest first",
            Order::BookmarksFirst => "Bookmarks first",
        }
    }
}

#[derive(Debug, Default)]
pub struct State {
    /// The search (the log keeps its own order and its list view).
    pub listing: Listing,
    pub selected: Option<Uuid>,
    pub filter: Filter,
    pub order: Order,
    /// Only sessions opened from this safe.
    pub safe: Option<Uuid>,
    /// The selected entry's bookmark note, as typed.
    pub note: String,
}

#[derive(Debug, Clone)]
pub enum Message {
    /// The search, shared with every safe page.
    List(listing::Message),
    Select(Uuid),
    /// Close the entry's details.
    Close,
    /// Open a session to the entry's host again.
    Connect(Uuid),
    Menu(Uuid, iced::Point),
    Filter(Filter),
    Order(Order),
    OrderMenu(Point),
    Safe(Option<Uuid>),
    SafeMenu(Point),
    Note(String),
    /// Bookmark the entry with the note typed (or keep the new note).
    Bookmark(Uuid),
    Unbookmark(Uuid),
}

pub enum Action {
    None,
    Connect(Uuid),
    Menu(Uuid, iced::Point),
    OrderMenu(Point),
    SafeMenu(Point),
    /// Mark (`Some(note)`) or unmark an entry.
    Bookmark(Uuid, Option<String>),
}

pub fn update(state: &mut State, history: &History, msg: Message) -> Action {
    let note_of = |id: Uuid| {
        history
            .entries
            .iter()
            .find(|e| e.id == id)
            .and_then(|e| e.bookmark.clone())
            .unwrap_or_default()
    };
    match msg {
        // The app handles the list's messages for every page alike.
        Message::List(_) => {}
        Message::Select(id) => {
            state.note = note_of(id);
            state.selected = Some(id);
        }
        Message::Close => state.selected = None,
        Message::Connect(host) => return Action::Connect(host),
        Message::Menu(id, at) => {
            state.note = note_of(id);
            state.selected = Some(id);
            return Action::Menu(id, at);
        }
        Message::Filter(f) => state.filter = f,
        Message::Order(o) => state.order = o,
        Message::OrderMenu(at) => return Action::OrderMenu(at),
        Message::Safe(s) => state.safe = s,
        Message::SafeMenu(at) => return Action::SafeMenu(at),
        Message::Note(n) => state.note = n,
        Message::Bookmark(id) => return Action::Bookmark(id, Some(state.note.trim().to_owned())),
        Message::Unbookmark(id) => {
            state.note.clear();
            return Action::Bookmark(id, None);
        }
    }
    Action::None
}

/// The entries that show, in their order: the search, the bookmark
/// filter and the safe filter applied.
pub fn shown<'a>(state: &State, history: &'a History) -> Vec<&'a Entry> {
    let q = state.listing.query();
    let mut list: Vec<&Entry> = history
        .entries
        .iter()
        .filter(|e| matches(e, &q))
        .filter(|e| state.filter == Filter::All || e.bookmark.is_some())
        .filter(|e| state.safe.is_none() || e.safe == state.safe)
        .collect();
    if state.order == Order::Oldest {
        list.reverse();
    }
    list
}

/// The safes the log has sessions from, as the shelf names them.
pub fn safes_in_log<'a>(history: &History, shelf: &'a Shelf) -> Vec<(Uuid, &'a str)> {
    shelf
        .safes
        .iter()
        .filter(|s| history.entries.iter().any(|e| e.safe == Some(s.id)))
        .map(|s| (s.id, s.name.as_str()))
        .collect()
}

/// Whether an entry matches what is typed: its label, user or address.
fn matches(e: &Entry, q: &str) -> bool {
    q.is_empty()
        || [&e.label, &e.user, &e.address]
            .iter()
            .any(|f| f.to_ascii_lowercase().contains(q))
}

/// "deploy@10.0.4.12 · 14:02 · 12 min", or how it ended without signing
/// in.
fn subtitle(e: &Entry, tz: &TimeZone) -> String {
    let at = format::clock(e.started, tz);
    let how = match (&e.outcome, e.duration()) {
        (Outcome::Connecting, _) => "Connecting".to_owned(),
        (Outcome::Connected, None) => "Open now".to_owned(),
        (Outcome::Connected, Some(d)) if e.ended_dropped() => {
            format!("Dropped after {}", format::span(d))
        }
        (Outcome::Connected, Some(d)) => format::span(d),
        (Outcome::Failed(why), _) => format!("Failed: {why}"),
        (Outcome::Cancelled, _) => "Cancelled".to_owned(),
    };
    format!("{}@{} · {at} · {how}", e.user, e.address)
}

/// Each drop and return: "Dropped · 21:38 · no answer to keepalive",
/// "Reconnected · 21:40".
fn event_words(event: &Event, tz: &TimeZone) -> String {
    let at = format::clock(event.at(), tz);
    match event {
        Event::Dropped { why, .. } => format!("Dropped · {at} · {why}"),
        Event::Reconnected { .. } => format!("Reconnected · {at}"),
    }
}

fn presence(e: &Entry) -> Presence {
    match (&e.outcome, e.ended) {
        (Outcome::Connecting, None) => Presence::Working,
        (Outcome::Connected, None) => Presence::Live,
        (Outcome::Failed(_), _) => Presence::Failed,
        _ => Presence::Idle,
    }
}

/// Consecutive entries of the same local day, with that day's heading.
fn by_day<'a>(entries: &[&'a Entry], now: u64, tz: &TimeZone) -> Vec<(String, Vec<&'a Entry>)> {
    let mut days: Vec<(String, Vec<&Entry>)> = Vec::new();
    for e in entries {
        let day = format::day(e.started, now, tz);
        match days.last_mut() {
            Some((d, list)) if *d == day => list.push(e),
            _ => days.push((day, vec![e])),
        }
    }
    days
}

pub fn view<'a>(
    state: &'a State,
    history: &'a History,
    safe: &'a Safe,
    shelf: &'a Shelf,
    tz: &TimeZone,
    now: u64,
) -> Element<'a, Message> {
    let many_safes = safes_in_log(history, shelf).len() > 1;
    let safe_label = state
        .safe
        .and_then(|id| shelf.safes.iter().find(|s| s.id == id))
        .map_or("All safes", |s| s.name.as_str());
    let order_label = state.order.label();
    let bar = listing::bar(
        Page::Logs,
        &state.listing,
        Some("Find a host or user…"),
        move |_| {
            let mut lead = vec![segmented(
                &[(Filter::All, "All"), (Filter::Bookmarked, "Bookmarked")],
                state.filter,
                Message::Filter,
            )];
            if many_safes {
                lead.push(menu_picker(Icon::Safe, safe_label, Message::SafeMenu));
            }
            lead
        },
        move || vec![menu_picker(Icon::Sort, order_label, Message::OrderMenu)],
        Message::List,
    );
    let shown = shown(state, history);
    let body: Element<'a, Message> = if shown.is_empty() {
        let (title, note) = if history.entries.is_empty() {
            (
                "No sessions yet",
                "Each session you open is listed here: when, for how long, and how it ended.",
            )
        } else if state.filter == Filter::Bookmarked && state.listing.query().is_empty() {
            (
                "No bookmarks yet",
                "Bookmark a session from its details or its menu to find it here, with a note of what happened.",
            )
        } else {
            (
                "No matches",
                "Try part of a host name, a user or an address.",
            )
        };
        empty_state(
            if state.filter == Filter::Bookmarked {
                Icon::Bookmark
            } else {
                Icon::History
            },
            title,
            note,
            None,
        )
    } else {
        let row = |e: &'a Entry| {
            let glyph: Glyph = safe
                .host(e.host)
                .map_or(Glyph::Plain(Icon::Host), host_glyph);
            let (id, host) = (e.id, e.host);
            let mut item = Item::new(glyph, Tone::Neutral, e.label.as_str(), subtitle(e, tz))
                .presence(presence(e))
                .mark(e.bookmark.is_some().then_some(Icon::Bookmark))
                .selected(state.selected == Some(id))
                .on_select(Message::Select(id))
                .on_menu(move |at| Message::Menu(id, at));
            if let Some(note) = e.bookmark.as_deref().filter(|n| !n.is_empty()) {
                item = item.status(note.to_owned());
            }
            if safe.host(host).is_some() {
                item = item.on_open(Message::Connect(host));
            }
            item.view(ViewMode::List)
        };
        let mut sections: Vec<Element<'a, Message>> = Vec::new();
        let (marked, rest): (Vec<&Entry>, Vec<&Entry>) = if state.order == Order::BookmarksFirst {
            shown.into_iter().partition(|e| e.bookmark.is_some())
        } else {
            (Vec::new(), shown)
        };
        if !marked.is_empty() {
            sections.push(library::section(
                "Bookmarked",
                None,
                library::items(ViewMode::List, marked.into_iter().map(row).collect()),
            ));
        }
        sections.extend(by_day(&rest, now, tz).into_iter().map(|(day, list)| {
            library::section(
                day,
                None,
                library::items(ViewMode::List, list.into_iter().map(row).collect()),
            )
        }));
        scroll_padded(
            column(sections).spacing(tokens::space::SECTION_GAP),
            tokens::inset::SCREEN,
        )
        .into()
    };
    column![bar, body].into()
}

/// The selected entry's details, and its bookmark.
pub fn pane<'a>(
    state: &'a State,
    history: &'a History,
    safe: &'a Safe,
    tz: &TimeZone,
    now: u64,
) -> Option<Element<'a, Message>> {
    let id = state.selected?;
    let e = history.entries.iter().find(|e| e.id == id)?;
    let how = match (&e.outcome, e.duration()) {
        (Outcome::Connecting, _) => "Connecting".to_owned(),
        (Outcome::Connected, None) => "Open now".to_owned(),
        (Outcome::Connected, Some(d)) if e.ended_dropped() => {
            format!("Dropped after {}", format::span(d))
        }
        (Outcome::Connected, Some(d)) => format!("Closed after {}", format::span(d)),
        (Outcome::Failed(why), _) => format!("Failed: {why}"),
        (Outcome::Cancelled, _) => "Cancelled".to_owned(),
    };
    let mut rows = vec![
        field_row("Host", typography::small(e.label.clone())),
        field_row("Signed in as", typography::small(e.user.clone())),
        field_row("Address", typography::small(e.address.clone())),
        field_row(
            "Started",
            typography::small(format!(
                "{}, {}",
                format::day(e.started, now, tz),
                format::clock(e.started, tz)
            )),
        ),
        field_row("How it went", typography::small(how)),
    ];
    if !e.events.is_empty() {
        let events = e
            .events
            .iter()
            .map(|ev| typography::small(event_words(ev, tz)).into());
        rows.push(field_row(
            "On the way",
            column(events).spacing(tokens::space::HAIRLINE),
        ));
    }
    let facts = field_rows(rows);
    let marked = e.bookmark.is_some();
    let note_changed = e.bookmark.as_deref().unwrap_or_default() != state.note.trim();
    let actions = if marked {
        button_row([
            Button::ghost("Remove bookmark")
                .on_press(Message::Unbookmark(id))
                .into(),
            Button::secondary("Save note")
                .on_press_maybe(note_changed.then_some(Message::Bookmark(id)))
                .into(),
        ])
    } else {
        button_row([Button::secondary("Bookmark")
            .icon(Icon::Bookmark)
            .on_press(Message::Bookmark(id))
            .into()])
    };
    let bookmark = form_section(
        Some("Bookmark"),
        form([
            TextField::new("What happened in this session?", &state.note)
                .icon(Icon::Bookmark)
                .tall()
                .on_input(Message::Note)
                .on_submit(Message::Bookmark(id))
                .into(),
            actions,
        ]),
    );
    let footer = safe.host(e.host).map(|_| {
        Button::primary("Connect again")
            .icon(Icon::Connect)
            .fill()
            .on_press(Message::Connect(e.host))
            .into()
    });
    Some(
        SidePane {
            title: "Session",
            actions: vec![],
            on_close: Message::Close,
            body: column![form_section(None, facts), bookmark]
                .spacing(tokens::form::GROUP_GAP)
                .into(),
            footer,
        }
        .into(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use tero_core::Host;

    fn log() -> History {
        let mut h = History::default();
        let web = Host::new("web", "10.0.4.12", "deploy");
        let db = Host::new("db", "10.0.4.20", "postgres");
        // Thursday 2026-12-17 15:00 UTC is "now" below.
        let a = h.start(&web, None, 1_797_519_600 - 3 * 86_400);
        h.connected(a);
        h.end(a, 1_797_519_600 - 3 * 86_400 + 12 * 60, None);
        let b = h.start(&db, None, 1_797_519_600 - 3_600);
        h.end(
            b,
            1_797_519_600 - 3_590,
            Some(Outcome::Failed("refused".into())),
        );
        h.start(&web, None, 1_797_519_600 - 60);
        h
    }

    #[test]
    fn entries_are_grouped_under_their_local_day() {
        let h = log();
        let all: Vec<&Entry> = h.entries.iter().collect();
        let days = by_day(&all, 1_797_519_600, &TimeZone::UTC);
        let heads: Vec<(&str, usize)> = days.iter().map(|(d, l)| (d.as_str(), l.len())).collect();
        assert_eq!(heads, vec![("Today", 2), ("Monday", 1)]);
    }

    #[test]
    fn a_row_says_who_when_and_how_it_went() {
        let h = log();
        let tz = TimeZone::UTC;
        assert_eq!(
            subtitle(&h.entries[0], &tz),
            "deploy@10.0.4.12 · 14:59 · Connecting"
        );
        assert_eq!(
            subtitle(&h.entries[1], &tz),
            "postgres@10.0.4.20 · 14:00 · Failed: refused"
        );
        assert_eq!(
            subtitle(&h.entries[2], &tz),
            "deploy@10.0.4.12 · 15:00 · 12 min"
        );
        assert_eq!(presence(&h.entries[0]), Presence::Working);
        assert_eq!(presence(&h.entries[1]), Presence::Failed);
        assert_eq!(presence(&h.entries[2]), Presence::Idle);
    }

    #[test]
    fn drops_are_told_with_their_time_and_reason() {
        let mut h = History::default();
        let web = Host::new("web", "10.0.4.12", "deploy");
        let e = h.start(&web, None, 1_797_519_600);
        h.connected(e);
        h.dropped(e, 1_797_519_600 + 600, "no answer to keepalive".into());
        h.end(e, 1_797_519_600 + 7_440, None);
        let tz = TimeZone::UTC;
        assert_eq!(
            subtitle(&h.entries[0], &tz),
            "deploy@10.0.4.12 · 15:00 · Dropped after 2 h 4 min"
        );
        assert_eq!(
            event_words(&h.entries[0].events[0], &tz),
            "Dropped · 15:10 · no answer to keepalive"
        );
        assert_eq!(
            event_words(
                &Event::Reconnected {
                    at: 1_797_519_600 + 720
                },
                &tz
            ),
            "Reconnected · 15:12"
        );
    }

    #[test]
    fn the_search_finds_a_label_a_user_or_an_address() {
        let h = log();
        let n = |q: &str| h.entries.iter().filter(|e| matches(e, q)).count();
        assert_eq!(n(""), 3);
        assert_eq!(n("web"), 2);
        assert_eq!(n("postgres"), 1);
        assert_eq!(n("10.0.4.20"), 1);
    }

    #[test]
    fn a_right_click_selects_the_entry_and_asks_for_its_menu() {
        let mut s = State::default();
        let id = Uuid::new_v4();
        let at = iced::Point::new(1.0, 2.0);
        assert!(
            matches!(update(&mut s, &History::default(), Message::Menu(id, at)), Action::Menu(i, p) if i == id && p == at)
        );
        assert_eq!(s.selected, Some(id));
    }

    #[test]
    fn bookmarks_show_alone_first_or_in_place_and_the_note_follows_the_pick() {
        let mut h = log();
        let failed = h.entries[1].id;
        h.bookmark(failed, Some("db refused after the upgrade"));
        let mut s = State::default();
        let ids = |s: &State| shown(s, &h).iter().map(|e| e.id).collect::<Vec<_>>();
        assert_eq!(ids(&s).len(), 3);
        update(&mut s, &h, Message::Filter(Filter::Bookmarked));
        assert_eq!(ids(&s), vec![failed]);
        update(&mut s, &h, Message::Filter(Filter::All));
        update(&mut s, &h, Message::Order(Order::Oldest));
        assert_eq!(ids(&s)[0], h.entries[2].id);
        update(&mut s, &h, Message::Select(failed));
        assert_eq!(s.note, "db refused after the upgrade");
        update(&mut s, &h, Message::Note(" new note ".into()));
        assert!(matches!(
            update(&mut s, &h, Message::Bookmark(failed)),
            Action::Bookmark(id, Some(n)) if id == failed && n == "new note"
        ));
        assert!(matches!(
            update(&mut s, &h, Message::Unbookmark(failed)),
            Action::Bookmark(id, None) if id == failed
        ));
        assert!(s.note.is_empty());
    }

    #[test]
    fn the_safe_filter_keeps_sessions_from_that_safe() {
        let mut h = History::default();
        let (work, home) = (Uuid::new_v4(), Uuid::new_v4());
        h.start(&Host::new("a", "1", "u"), Some(work), 1);
        h.start(&Host::new("b", "2", "u"), Some(home), 2);
        h.start(&Host::new("c", "3", "u"), None, 3);
        let mut s = State::default();
        update(&mut s, &h, Message::Safe(Some(work)));
        let labels: Vec<&str> = shown(&s, &h).iter().map(|e| e.label.as_str()).collect();
        assert_eq!(labels, vec!["a"]);
    }
}

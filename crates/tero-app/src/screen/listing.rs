//! What every safe page shares about its list: what is searched, whether
//! the search field is open in a narrow band, grid or list, and the sort
//! order; and the band that controls them (`library::Bar`).
use super::view_toggle;
use iced::Point;
use std::rc::Rc;
use tero_ui::Element;
use tero_ui::components::library::{self, Bar, Search, Sort, ViewMode};
use tero_ui::components::menu_button;

/// The safe pages, for the app to route a list's messages and menus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Hosts,
    Keychain,
    Snippets,
    Tunnels,
    KnownHosts,
    Logs,
}

impl Page {
    /// Pages whose items can show as a grid or a list.
    pub fn has_views(self) -> bool {
        self != Page::Logs
    }

    /// Pages that can be put in name or age order. The log is a timeline:
    /// it keeps its days.
    pub fn sorts(self) -> bool {
        self != Page::Logs
    }
}

#[derive(Debug, Clone, Default)]
pub struct Listing {
    pub search: String,
    /// The field is open in a band too narrow to keep it open always.
    pub search_open: bool,
    pub view: ViewMode,
    pub sort: Sort,
}

impl Listing {
    /// What is searched, trimmed and lower-case; empty finds everything.
    pub fn query(&self) -> String {
        self.search.trim().to_lowercase()
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    Search(String),
    /// Open the search field from its icon, or close it (which clears it).
    SearchOpen(bool),
    View(ViewMode),
    Sort(Sort),
    SortMenu(Point),
    /// The ⋯ of a narrow band: view and sort in one menu.
    MoreMenu(Point),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    None,
    SortMenu(Point),
    MoreMenu(Point),
}

pub fn update(l: &mut Listing, msg: Message) -> Action {
    match msg {
        Message::Search(q) => l.search = q,
        Message::SearchOpen(open) => {
            l.search_open = open;
            if !open {
                l.search.clear();
            }
        }
        Message::View(v) => l.view = v,
        Message::Sort(s) => l.sort = s,
        Message::SortMenu(at) => return Action::SortMenu(at),
        Message::MoreMenu(at) => return Action::MoreMenu(at),
    }
    Action::None
}

/// Whether `query` (from [`Listing::query`]) finds an item with these
/// words: any of them contains it, ignoring case.
pub fn finds<'s>(query: &str, words: impl IntoIterator<Item = &'s str>) -> bool {
    query.is_empty() || words.into_iter().any(|w| w.to_lowercase().contains(query))
}

/// The band of a safe page: its `actions` (with labels, or icons only),
/// a search field when `placeholder` is given, then `extra` tools (a tag
/// filter), sort and the view toggle, each as the page allows. Messages
/// go out through `wrap`.
pub fn bar<'a, M: Clone + 'a>(
    page: Page,
    l: &'a Listing,
    placeholder: Option<&'a str>,
    actions: impl Fn(bool) -> Vec<Element<'a, M>> + 'a,
    extra: impl Fn() -> Vec<Element<'a, M>> + 'a,
    wrap: impl Fn(Message) -> M + Clone + 'a,
) -> Bar<'a, M> {
    let search = placeholder.map(|placeholder| {
        let (input, open) = (wrap.clone(), wrap.clone());
        Search {
            placeholder,
            query: &l.search,
            on_input: Rc::new(move |q| input(Message::Search(q))),
            open: l.search_open,
            on_open: Rc::new(move |o| open(Message::SearchOpen(o))),
        }
    });
    let tools = {
        let wrap = wrap.clone();
        move || {
            let mut t = extra();
            if page.sorts() {
                let w = wrap.clone();
                t.push(menu_button(tero_ui::Icon::Sort, "Sort", move |p| {
                    w(Message::SortMenu(p))
                }));
            }
            if page.has_views() {
                let w = wrap.clone();
                t.push(view_toggle(l.view, move |v| w(Message::View(v))));
            }
            t
        }
    };
    let folds = page.sorts() || page.has_views();
    Bar {
        actions: Box::new(actions),
        search,
        tools: Box::new(tools),
        on_more: folds.then(|| -> Rc<dyn Fn(Point) -> M + 'a> {
            Rc::new(move |p| wrap(Message::MoreMenu(p)))
        }),
    }
}

/// What a page shows when its search finds nothing: a way back.
pub fn no_matches<'a, M: Clone + 'a>(wrap: impl Fn(Message) -> M) -> Element<'a, M> {
    tero_ui::components::empty_state(
        tero_ui::Icon::Search,
        "No matches",
        "Nothing here matches this search.",
        Some(
            tero_ui::components::Button::secondary("Clear search")
                .on_press(wrap(Message::SearchOpen(false)))
                .into(),
        ),
    )
}

/// `items` in the list's order (they come in the order they were added).
pub fn ordered<T>(l: &Listing, items: Vec<T>, name: impl Fn(&T) -> String) -> Vec<T> {
    library::sorted(items, l.sort, name)
}

#[cfg(test)]
mod tests {
    use super::{Action, Listing, Message, Page, finds, ordered, update};
    use tero_ui::components::library::{Sort, ViewMode};

    #[test]
    fn closing_the_search_clears_it_and_menus_go_to_the_app() {
        let mut l = Listing::default();
        assert_eq!(update(&mut l, Message::SearchOpen(true)), Action::None);
        update(&mut l, Message::Search("Prod".into()));
        assert_eq!(l.query(), "prod");
        update(&mut l, Message::SearchOpen(false));
        assert!(!l.search_open && l.search.is_empty());
        update(&mut l, Message::View(ViewMode::List));
        update(&mut l, Message::Sort(Sort::Newest));
        assert_eq!((l.view, l.sort), (ViewMode::List, Sort::Newest));
        let at = iced::Point::new(1.0, 2.0);
        assert_eq!(update(&mut l, Message::SortMenu(at)), Action::SortMenu(at));
        assert_eq!(update(&mut l, Message::MoreMenu(at)), Action::MoreMenu(at));
    }

    #[test]
    fn a_search_finds_any_word_ignoring_case_and_an_empty_one_finds_all() {
        assert!(finds("", ["anything"]));
        assert!(finds("ed25519", ["deploy key", "ED25519"]));
        assert!(!finds("rsa", ["deploy key", "ED25519"]));
    }

    #[test]
    fn items_sort_by_name_or_by_when_they_were_added() {
        let added = vec!["web", "Bastion", "api"];
        let l = |sort| Listing {
            sort,
            ..Listing::default()
        };
        let name = |s: &&str| s.to_string();
        assert_eq!(
            ordered(&l(Sort::AToZ), added.clone(), name),
            ["api", "Bastion", "web"]
        );
        assert_eq!(
            ordered(&l(Sort::ZToA), added.clone(), name),
            ["web", "Bastion", "api"]
        );
        assert_eq!(
            ordered(&l(Sort::Newest), added.clone(), name),
            ["api", "Bastion", "web"]
        );
        assert_eq!(
            ordered(&l(Sort::Oldest), added, name),
            ["web", "Bastion", "api"]
        );
    }

    #[test]
    fn the_log_neither_sorts_nor_switches_views() {
        assert!(!Page::Logs.sorts() && !Page::Logs.has_views());
        assert!(Page::Keychain.sorts() && Page::Keychain.has_views());
    }
}

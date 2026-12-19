//! The window driven as a person drives it: keys through the same
//! routing as the real keyboard, and pointer presses, moves and releases
//! sent to the drawn view, the app updated after each step and drawn
//! again. Runs on a profile folder of its own, with sessions that are
//! never started (nothing connects).
use super::shortcuts::shortcut;
use super::view::SETTINGS_BUTTON;
use super::{App, Message, Screen};
use crate::screen::sessions::{pane_mark, tab_mark};
use crate::session::SessionId;
use crate::workspace::TabId;
use iced::advanced::widget::operation::focusable;
use iced::keyboard::{self, Key, Location, Modifiers, key::Named};
use iced::mouse::{Button, Event as Mouse};
use iced::widget::pane_grid;
use iced::{Point, Rectangle, Size};
use tero_ui::headless::{Canvas, Scene};
use tero_ui::tokens;

const WINDOW: Size = Size::new(1280.0, 800.0);

/// An app on a fresh profile folder, removed when dropped.
struct Fixture {
    app: App,
    dir: std::path::PathBuf,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn fixture(name: &str) -> Fixture {
    let dir = std::env::temp_dir().join(format!("tero-input-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("profile folder");
    let (app, _) = App::boot_in(tero_core::home::Home::profile(dir.clone()), None);
    Fixture { app, dir }
}

impl Fixture {
    /// A tab holding a local session that is not started.
    fn tab(&mut self) -> (TabId, SessionId) {
        let s = self.app.new_session(None).expect("session");
        let tab = self.app.id();
        self.app.tabs.open(tab, s);
        self.app.screen = Screen::Sessions;
        (tab, s)
    }

    /// A second session split into the active tab.
    fn split(&mut self, axis: pane_grid::Axis) -> SessionId {
        let s = self.app.new_session(None).expect("session");
        self.app.tabs.active_mut().expect("a tab").split(axis, s);
        s
    }

    fn send(&mut self, messages: Vec<Message>) {
        for m in messages {
            let _ = self.app.update(m);
        }
    }

    /// A key as the keyboard sends it, routed as the window routes it.
    fn key(&mut self, key: Key, modifiers: Modifiers) {
        let event = keyboard::Event::KeyPressed {
            modified_key: key.clone(),
            key,
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: Location::Standard,
            modifiers,
            text: None,
            repeat: false,
        };
        if let Some(m) = shortcut(event) {
            self.send(vec![m]);
        }
    }

    fn bounds(&self, scene: &mut Scene<'_>, id: iced::widget::Id) -> Rectangle {
        scene
            .bounds(self.app.view(), id.clone())
            .unwrap_or_else(|| panic!("{id:?} is not on screen"))
    }

    /// One pointer event at `at`, then the app takes what it sent.
    fn pointer(&mut self, scene: &mut Scene<'_>, event: Mouse, at: Point) {
        let sent = scene.event(self.app.view(), iced::Event::Mouse(event), at);
        self.send(sent);
    }

    /// Press at `from`, move in steps to `to`, release there.
    fn drag(&mut self, scene: &mut Scene<'_>, from: Point, to: Point) {
        self.pointer(scene, Mouse::CursorMoved { position: from }, from);
        self.pointer(scene, Mouse::ButtonPressed(Button::Left), from);
        const STEPS: u8 = 8;
        for i in 1..=STEPS {
            let t = f32::from(i) / f32::from(STEPS);
            let p = Point::new(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
            self.pointer(scene, Mouse::CursorMoved { position: p }, p);
        }
        self.pointer(scene, Mouse::ButtonReleased(Button::Left), to);
    }

    fn click(&mut self, scene: &mut Scene<'_>, at: Point) {
        let sent = scene.click(self.app.view(), at);
        self.send(sent);
    }

    fn tab_order(&self) -> Vec<TabId> {
        self.app.tabs.iter().map(|t| t.id).collect()
    }
}

/// The modifiers of the shortcut Settings › Shortcuts names `name`, on
/// the platform the tests run on, so each test presses the chord the
/// keymap defines there.
fn held(name: &str) -> Modifiers {
    let binding = crate::keymap::BINDINGS
        .iter()
        .find(|b| b.name == name)
        .unwrap_or_else(|| panic!("no shortcut named {name}"));
    let mods = binding.chords(crate::keymap::Platform::CURRENT)[0].mods;
    let mut m = Modifiers::empty();
    m.set(Modifiers::LOGO, mods.cmd);
    m.set(Modifiers::CTRL, mods.ctrl);
    m.set(Modifiers::ALT, mods.alt);
    m.set(Modifiers::SHIFT, mods.shift);
    m
}

/// A point inside `r`, at fractions of its width and height.
fn at(r: Rectangle, x: f32, y: f32) -> Point {
    Point::new(r.x + r.width * x, r.y + r.height * y)
}

#[test]
fn settings_opens_by_key_and_gear_and_closes_by_escape_and_scrim() {
    let Some(mut canvas) = Canvas::new() else {
        return;
    };
    let mut scene = canvas.scene(WINDOW);
    let mut f = fixture("settings");
    // ⌘, opens; Esc closes.
    f.key(Key::Character(",".into()), held("Settings"));
    assert!(f.app.settings_open(), "the shortcut opens Settings");
    f.key(Key::Named(Named::Escape), Modifiers::empty());
    assert!(!f.app.settings_open(), "Esc closes Settings");
    // The gear opens it; a click on the dimmed window closes it.
    let gear = f.bounds(&mut scene, SETTINGS_BUTTON.into());
    f.click(&mut scene, gear.center());
    assert!(f.app.settings_open(), "the gear opens Settings");
    let corner = Point::new(tokens::space::MD, WINDOW.height - tokens::space::MD);
    f.click(&mut scene, corner);
    assert!(!f.app.settings_open(), "a click outside closes Settings");
    // The gear again: it toggles shut.
    f.click(&mut scene, gear.center());
    f.click(&mut scene, gear.center());
    assert!(!f.app.settings_open(), "the gear closes Settings");
}

#[test]
fn tab_walks_every_settings_field_in_order_and_back() {
    let Some(mut canvas) = Canvas::new() else {
        return;
    };
    let mut scene = canvas.scene(WINDOW);
    let mut f = fixture("focus");
    f.key(Key::Character(",".into()), held("Settings"));
    assert!(f.app.settings_open());
    // Tab reaches the app only when no field took it: it asks to move on.
    let tab = |shift: bool| {
        shortcut(keyboard::Event::KeyPressed {
            key: Key::Named(Named::Tab),
            modified_key: Key::Named(Named::Tab),
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: Location::Standard,
            modifiers: if shift {
                Modifiers::SHIFT
            } else {
                Modifiers::empty()
            },
            text: None,
            repeat: false,
        })
    };
    assert!(matches!(
        tab(false),
        Some(Message::Shortcut(super::Shortcut::NextField(true)))
    ));
    assert!(matches!(
        tab(true),
        Some(Message::Shortcut(super::Shortcut::NextField(false)))
    ));
    // The move itself: every field once, in order, then round again.
    let count = scene
        .operate(f.app.view(), focusable::count())
        .expect("a count");
    assert!(count.total > 1, "Settings has fields to move through");
    for step in 0..=count.total {
        scene.operate(f.app.view(), tero_ui::focus::next::<()>());
        let now = scene
            .operate(f.app.view(), focusable::count())
            .expect("a count");
        assert_eq!(now.focused, Some(step % count.total), "Tab {step}");
    }
    let mut want = 0;
    for _ in 0..count.total {
        want = (want + count.total - 1) % count.total;
        scene.operate(f.app.view(), tero_ui::focus::previous::<()>());
        let now = scene
            .operate(f.app.view(), focusable::count())
            .expect("a count");
        assert_eq!(now.focused, Some(want), "Shift-Tab back to {want}");
    }
    // Back on the first field (the first section); one Tab on, Return
    // opens the second section.
    scene.operate(f.app.view(), tero_ui::focus::next::<()>());
    let enter = iced::Event::Keyboard(keyboard::Event::KeyPressed {
        key: Key::Named(Named::Enter),
        modified_key: Key::Named(Named::Enter),
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: Location::Standard,
        modifiers: Modifiers::empty(),
        text: None,
        repeat: false,
    });
    let sent = scene.event(f.app.view(), enter, Point::ORIGIN);
    f.send(sent);
    assert_eq!(
        f.app.preferences.section,
        crate::screen::settings::Section::ALL[1],
        "Return pressed the section Tab landed on"
    );
}

#[test]
fn a_tab_dragged_along_the_strip_moves_there() {
    let Some(mut canvas) = Canvas::new() else {
        return;
    };
    let mut scene = canvas.scene(WINDOW);
    let mut f = fixture("reorder");
    let (a, _) = f.tab();
    let (b, _) = f.tab();
    let (c, _) = f.tab();
    let first = f.bounds(&mut scene, tab_mark(a));
    let last = f.bounds(&mut scene, tab_mark(c));
    // The first tab dropped on the right half of the last.
    f.drag(&mut scene, at(first, 0.6, 0.5), at(last, 0.8, 0.5));
    assert_eq!(f.tab_order(), vec![b, c, a]);
    assert!(f.app.drag.is_none(), "the drag is over");
}

#[test]
fn a_tab_dropped_on_each_side_of_a_pane_splits_it_there() {
    let Some(mut canvas) = Canvas::new() else {
        return;
    };
    // Left, right, top, bottom: where the dropped tab's pane lands.
    for (x, y, before, horizontal) in [
        (0.05, 0.5, true, false),
        (0.95, 0.5, false, false),
        (0.5, 0.08, true, true),
        (0.5, 0.95, false, true),
    ] {
        let mut scene = canvas.scene(WINDOW);
        let mut f = fixture("tab-onto-pane");
        let (from, moved) = f.tab();
        let (into, kept) = f.tab();
        let handle = f.bounds(&mut scene, tab_mark(from));
        let pane = f.bounds(&mut scene, pane_mark(kept));
        f.drag(&mut scene, at(handle, 0.6, 0.5), at(pane, x, y));
        assert_eq!(
            f.tab_order(),
            vec![into],
            "the dragged tab joined ({x}, {y})"
        );
        let tab = f.app.tabs.get(into).expect("the tab");
        assert!(tab.contains(moved) && tab.contains(kept));
        // Drawn again, the moved pane sits on the side it was dropped.
        let new = f.bounds(&mut scene, pane_mark(moved));
        let old = f.bounds(&mut scene, pane_mark(kept));
        let (a, b) = if before { (new, old) } else { (old, new) };
        if horizontal {
            assert!(a.y + a.height <= b.y, "({x}, {y}): one above the other");
        } else {
            assert!(a.x + a.width <= b.x, "({x}, {y}): side by side");
        }
    }
}

#[test]
fn a_pane_dragged_by_its_header_moves_to_the_other_side() {
    let Some(mut canvas) = Canvas::new() else {
        return;
    };
    let mut scene = canvas.scene(WINDOW);
    let mut f = fixture("rearrange");
    let (_, left) = f.tab();
    let right = f.split(pane_grid::Axis::Vertical);
    let l = f.bounds(&mut scene, pane_mark(left));
    let r = f.bounds(&mut scene, pane_mark(right));
    assert!(l.x < r.x);
    // The left pane's header, dropped on the right edge of the right pane.
    let header = Point::new(l.center_x(), l.y + tokens::layout::PANE_HEADER_HEIGHT / 2.0);
    f.drag(&mut scene, header, at(r, 0.95, 0.5));
    let l = f.bounds(&mut scene, pane_mark(left));
    let r = f.bounds(&mut scene, pane_mark(right));
    assert!(r.x < l.x, "the panes swapped sides");
    assert!(f.app.drag.is_none());
}

#[test]
fn dragging_the_gap_between_panes_resizes_them() {
    let Some(mut canvas) = Canvas::new() else {
        return;
    };
    let mut scene = canvas.scene(WINDOW);
    let mut f = fixture("resize");
    let (_, left) = f.tab();
    let right = f.split(pane_grid::Axis::Vertical);
    let l = f.bounds(&mut scene, pane_mark(left));
    let r = f.bounds(&mut scene, pane_mark(right));
    let gap = Point::new((l.x + l.width + r.x) / 2.0, l.center_y());
    let width = l.width;
    f.drag(&mut scene, gap, Point::new(gap.x + 200.0, gap.y));
    let l = f.bounds(&mut scene, pane_mark(left));
    assert!(
        (l.width - (width + 200.0)).abs() < 2.0,
        "the left pane grew by the drag: {width} → {}",
        l.width
    );
}

#[test]
fn only_empty_title_bar_moves_the_window() {
    let Some(mut canvas) = Canvas::new() else {
        return;
    };
    let mut scene = canvas.scene(WINDOW);
    let mut f = fixture("window-drag");
    let (a, _) = f.tab();
    let tab = f.bounds(&mut scene, tab_mark(a));
    let gear = f.bounds(&mut scene, SETTINGS_BUTTON.into());
    let moves = |sent: &[Message]| sent.iter().any(|m| matches!(m, Message::DragWindow));
    let press = Mouse::ButtonPressed(Button::Left);
    for (what, p, want) in [
        ("a tab", at(tab, 0.6, 0.5), false),
        ("the gear", gear.center(), false),
        // Between the last tab and the gear: free title bar.
        (
            "free space",
            Point::new((tab.x + tab.width + gear.x) / 2.0, tab.center_y()),
            true,
        ),
        // Under the title bar: the window's body.
        (
            "the body",
            Point::new(WINDOW.width / 2.0, WINDOW.height / 2.0),
            false,
        ),
    ] {
        scene.event(
            f.app.view(),
            iced::Event::Mouse(Mouse::CursorMoved { position: p }),
            p,
        );
        let sent = scene.event(f.app.view(), iced::Event::Mouse(press), p);
        assert_eq!(moves(&sent), want, "a press on {what}");
        let release = Mouse::ButtonReleased(Button::Left);
        scene.event(f.app.view(), iced::Event::Mouse(release), p);
    }
}

/// A tab whose session is connected (its terminal takes keys).
fn live(f: &mut Fixture) -> SessionId {
    let (_, s) = f.tab();
    if let Some(x) = f.app.session_mut(s) {
        x.status = crate::session::Status::Connected;
    }
    s
}

fn key_event(key: Key, modifiers: Modifiers, text: Option<&str>) -> iced::Event {
    iced::Event::Keyboard(keyboard::Event::KeyPressed {
        modified_key: key.clone(),
        key,
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: Location::Standard,
        modifiers,
        text: text.map(Into::into),
        repeat: false,
    })
}

#[test]
fn a_terminal_types_plain_keys_and_leaves_shortcuts_to_the_window() {
    let Some(mut canvas) = Canvas::new() else {
        return;
    };
    let mut scene = canvas.scene(WINDOW);
    let mut f = fixture("routing");
    let s = live(&mut f);
    let typed = |sent: &[Message]| {
        sent.iter().any(|m| {
            matches!(
                m,
                Message::Session(id, crate::session::Message::Input(_)) if *id == s
            )
        })
    };
    let k = Key::Character("k".into());
    let sent = scene.event(
        f.app.view(),
        key_event(k.clone(), Modifiers::empty(), Some("k")),
        Point::ORIGIN,
    );
    assert!(typed(&sent), "k goes to the shell");
    // The shell's own Ctrl+K (kill line) goes to it on every platform.
    let sent = scene.event(
        f.app.view(),
        key_event(k.clone(), Modifiers::CTRL, None),
        Point::ORIGIN,
    );
    assert!(typed(&sent), "Ctrl+K goes to the shell");
    // Clear is Tero's: the terminal does not type it.
    let sent = scene.event(
        f.app.view(),
        key_event(k, held("Clear scrollback"), None),
        Point::ORIGIN,
    );
    assert!(!typed(&sent), "the clear shortcut is not typed");
}

#[test]
fn clear_find_and_zoom_act_on_the_terminal_with_the_keyboard() {
    fn session(f: &Fixture, s: SessionId) -> &crate::session::Session {
        f.app.sessions.iter().find(|x| x.id == s).expect("session")
    }
    let mut f = fixture("terminal-keys");
    let s = live(&mut f);
    if let Some(x) = f.app.session_mut(s) {
        x.terminal.feed(&b"line\r\n".repeat(80));
        x.terminal.feed(b"error here\r\n$ ");
    }
    assert!(session(&f, s).terminal.scrollback_len() > 0);
    // Larger text, twice, then as set.
    f.key(Key::Character("=".into()), held("Larger text"));
    f.key(Key::Character("=".into()), held("Larger text"));
    assert_eq!(session(&f, s).zoom, 2);
    f.key(Key::Character("0".into()), held("Text size as set"));
    assert_eq!(session(&f, s).zoom, 0);
    // Find opens the bar; typing finds; Esc closes the bar only.
    f.key(Key::Character("f".into()), held("Find"));
    assert!(session(&f, s).find.is_some());
    f.send(vec![Message::Session(
        s,
        crate::session::Message::Find(crate::session::Find::Query("error".into())),
    )]);
    assert_eq!(
        session(&f, s).find.as_ref().and_then(|x| x.found),
        Some(true)
    );
    assert_eq!(
        session(&f, s).terminal.selection_text().as_deref(),
        Some("error")
    );
    f.key(Key::Named(Named::Escape), Modifiers::empty());
    assert!(session(&f, s).find.is_none());
    assert_eq!(f.app.screen, Screen::Sessions);
    // Clear: the scrollback goes, the prompt stays.
    f.key(Key::Character("k".into()), held("Clear scrollback"));
    assert_eq!(session(&f, s).terminal.scrollback_len(), 0);
    assert_eq!(session(&f, s).terminal.screen_text().trim(), "$");
}

#[test]
fn terminal_keys_do_nothing_away_from_a_terminal() {
    let mut f = fixture("no-terminal");
    let s = live(&mut f);
    f.app.screen = Screen::Hosts;
    f.key(Key::Character("=".into()), held("Larger text"));
    assert_eq!(
        f.app.sessions.iter().find(|x| x.id == s).map(|x| x.zoom),
        Some(0)
    );
}

#[test]
fn next_and_previous_tab_keys_go_round() {
    let mut f = fixture("tab-keys");
    let (a, _) = f.tab();
    let (b, _) = f.tab();
    let shown = |f: &Fixture| f.app.tabs.active().map(|t| t.id);
    assert_eq!(shown(&f), Some(b));
    let (next, mods) = if cfg!(target_os = "macos") {
        (
            Key::Character("}".into()),
            Modifiers::LOGO | Modifiers::SHIFT,
        )
    } else {
        (Key::Named(Named::Tab), Modifiers::CTRL)
    };
    f.key(next, mods);
    assert_eq!(shown(&f), Some(a));
}

#[test]
fn a_group_typed_in_the_host_editor_shows_at_once() {
    use crate::screen::editor;
    let mut f = fixture("group-edit");
    let host = tero_core::Host::new("web", "10.0.0.1", "deploy");
    let id = host.id;
    f.app.safe.hosts.push(host);
    f.send(vec![
        Message::Navigate(Screen::Hosts),
        Message::EditHost(id),
    ]);
    let mut typed = String::new();
    for c in "Prod".chars() {
        typed.push(c);
        f.send(vec![Message::Editor(editor::Message::Group(typed.clone()))]);
    }
    assert_eq!(f.app.safe.groups(), vec!["Prod"]);
    // Drawn with the editor still open: the group's card is there, next
    // to the host's.
    assert_eq!(cards(&mut f), 2, "the Prod group card and the host");
    f.send(vec![Message::Editor(editor::Message::Group(String::new()))]);
    assert!(f.app.safe.groups().is_empty());
    assert_eq!(cards(&mut f), 1, "the host alone");
}

/// How many cards the window shows.
fn cards(f: &mut Fixture) -> usize {
    let Some(mut canvas) = Canvas::new() else {
        return 0;
    };
    let theme = f.app.theme();
    let (_, report) = canvas.draw(f.app.view(), WINDOW, 1.0, &theme);
    report
        .marked
        .iter()
        .filter(|(id, _)| *id == iced::widget::Id::new(tero_ui::headless::list::CARD))
        .count()
}

#[test]
fn a_host_drag_ends_when_the_button_comes_up() {
    let Some(mut canvas) = Canvas::new() else {
        return;
    };
    let mut f = fixture("host-drag");
    for (i, name) in ["web", "db", "cache"].into_iter().enumerate() {
        f.app
            .safe
            .hosts
            .push(tero_core::Host::new(name, format!("10.0.0.{i}"), "deploy"));
    }
    f.send(vec![Message::Navigate(Screen::Hosts)]);
    let theme = f.app.theme();
    let (_, report) = canvas.draw(f.app.view(), WINDOW, 1.0, &theme);
    let cards: Vec<Rectangle> = report
        .marked
        .iter()
        .filter(|(id, _)| *id == iced::widget::Id::new(tero_ui::headless::list::CARD))
        .map(|(_, r)| *r)
        .collect();
    assert!(cards.len() >= 2, "{cards:?}");
    let mut scene = canvas.scene(WINDOW);
    // Released on another card, and released on the gap between cards.
    for to in [
        cards[1].center(),
        Point::new(cards[0].x + cards[0].width + 4.0, cards[0].center_y()),
    ] {
        f.drag(&mut scene, cards[0].center(), to);
        assert!(
            f.app.hosts.dragging.is_none(),
            "a drag released at {to:?} still shows its ghost"
        );
    }
}

#[test]
fn a_group_is_made_from_the_new_menu_or_free_space_and_removed_from_its_card() {
    let Some(mut canvas) = Canvas::new() else {
        return;
    };
    use super::MenuFor;
    use crate::screen::hosts;
    let mut f = fixture("new-group");
    let web = tero_core::Host::new("web", "10.0.0.1", "deploy");
    let web_id = web.id;
    f.app.safe.hosts.push(web);
    f.send(vec![Message::Navigate(Screen::Hosts)]);
    // A right click on free space opens the New menu, which has New group.
    let mut scene = canvas.scene(WINDOW);
    let free = Point::new(WINDOW.width * 0.6, WINDOW.height - 40.0);
    let sent = scene.event(
        f.app.view(),
        iced::Event::Mouse(Mouse::ButtonPressed(Button::Right)),
        free,
    );
    f.send(sent);
    assert!(
        matches!(f.app.menu, Some((MenuFor::NewHost, _))),
        "{:?}",
        f.app.menu
    );
    // Make an empty group: it shows at once, as "Empty".
    f.send(vec![
        Message::CloseMenu,
        Message::Hosts(hosts::Message::NewGroup(Vec::new())),
        Message::Hosts(hosts::Message::GroupName(" Staging ".into())),
        Message::Hosts(hosts::Message::GroupSave),
    ]);
    assert_eq!(f.app.safe.group_counts(), vec![("Staging", 0)]);
    assert_eq!(cards(&mut f), 2, "the Staging card and the host");
    // Hosts moved in and out leave it standing.
    f.send(vec![Message::Hosts(hosts::Message::Drop(
        vec![web_id],
        Some("Staging".into()),
    ))]);
    assert_eq!(f.app.safe.group_counts(), vec![("Staging", 1)]);
    f.send(vec![Message::Hosts(hosts::Message::Drop(
        vec![web_id],
        None,
    ))]);
    assert_eq!(f.app.safe.group_counts(), vec![("Staging", 0)]);
    // Its card's menu removes it.
    f.send(vec![
        Message::Hosts(hosts::Message::GroupMenu("Staging".into(), Point::ORIGIN)),
        Message::Hosts(hosts::Message::RemoveGroup("Staging".into())),
    ]);
    assert!(f.app.safe.groups().is_empty());
    assert_eq!(cards(&mut f), 1);
}

/// Every safe page, in grid and in list, at two widths: a section's
/// heading starts on the edge of what it heads (the first card, or the
/// list's card). Measured on the laid-out view of the real app, not on a
/// sample of components.
#[test]
fn every_section_heading_lines_up_with_what_it_heads() {
    use crate::screen::listing::Page;
    use tero_ui::components::library::ViewMode;
    use tero_ui::headless::list;
    let Some(mut canvas) = Canvas::new() else {
        return;
    };
    let mut f = fixture("section-edges");
    for (i, (name, group)) in [("web", Some("Prod")), ("db", Some("Prod")), ("cache", None)]
        .into_iter()
        .enumerate()
    {
        let mut h = tero_core::Host::new(name, format!("10.0.0.{i}"), "deploy");
        h.group = group.map(str::to_owned);
        f.app.safe.hosts.push(h);
    }
    f.app.safe.add_group("Staging");
    f.app.safe.identities.push(tero_core::Identity {
        id: uuid::Uuid::new_v4(),
        label: "deploy key".into(),
        private_key_path: "/nonexistent/id_ed25519".into(),
        has_passphrase: false,
    });
    f.app.safe.snippets.push(tero_core::Snippet {
        id: uuid::Uuid::new_v4(),
        label: "Disk use".into(),
        command: "df -h".into(),
    });
    let pages = [
        (Page::Hosts, Screen::Hosts),
        (Page::Keychain, Screen::Keychain),
        (Page::Snippets, Screen::Snippets),
        (Page::Tunnels, Screen::Tunnels),
        (Page::KnownHosts, Screen::KnownHosts),
        (Page::Logs, Screen::Logs),
    ];
    let mut checked = 0;
    for (page, screen) in pages {
        for mode in [ViewMode::Grid, ViewMode::List] {
            f.app.listing_mut(page).view = mode;
            f.send(vec![Message::Navigate(screen)]);
            for width in [1100.0, 1440.0] {
                let theme = f.app.theme();
                let size = Size::new(width, 900.0);
                let (_, r) = canvas.draw(f.app.view(), size, 1.0, &theme);
                let of = |id: &'static str| {
                    r.marked
                        .iter()
                        .filter(move |(m, _)| *m == iced::widget::Id::new(id))
                        .map(|(_, b)| *b)
                };
                let surfaces: Vec<Rectangle> = of(list::CARD).chain(of(list::SURFACE)).collect();
                for head in of(list::HEAD) {
                    // What it heads: the nearest surface below it. Every
                    // heading heads a surface: rows floating on the page
                    // with no edge of their own can't line up with it.
                    let first = surfaces
                        .iter()
                        .filter(|s| s.y >= head.y + head.height)
                        .min_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)))
                        .unwrap_or_else(|| {
                            panic!("{screen:?} {mode:?}: a heading with no card under it")
                        });
                    assert!(
                        (first.x - head.x).abs() < 0.5,
                        "{screen:?} {mode:?} at {width}: heading at x {} but its content at x {}",
                        head.x,
                        first.x
                    );
                    checked += 1;
                }
            }
        }
    }
    assert!(checked >= 8, "only {checked} sections were measured");
}

/// A new safe is asked for in a modal over the page: Tab goes round its
/// own controls only, Esc and a
/// click on the dimmed page close it, and the page's state is kept.
#[test]
fn new_safe_is_a_modal_that_keeps_tab_inside_and_closes_on_esc_and_scrim() {
    use super::{SafeForm, SafeMessage};
    let Some(mut canvas) = Canvas::new() else {
        return;
    };
    let mut scene = canvas.scene(WINDOW);
    let mut f = fixture("new-safe");
    f.send(vec![Message::Navigate(Screen::Hosts)]);
    let page_stops = scene
        .operate(f.app.view(), focusable::count())
        .expect("a count")
        .total;
    let open = || {
        Message::Safe(SafeMessage::Form(SafeForm::New {
            name: String::new(),
        }))
    };
    f.send(vec![open()]);
    assert!(f.app.side_pane().is_none(), "not a side pane");
    let stops = scene
        .operate(f.app.view(), focusable::count())
        .expect("a count")
        .total;
    assert!(stops < page_stops, "only the modal's controls take Tab");
    // Make safe waits for a name, so it is not a stop yet.
    assert_eq!(stops, 3, "the name, Close and Cancel");
    f.key(Key::Named(Named::Escape), Modifiers::empty());
    assert!(f.app.safe_form.is_none(), "Esc closes it");
    f.send(vec![open()]);
    f.click(
        &mut scene,
        Point::new(tokens::space::MD, WINDOW.height - tokens::space::MD),
    );
    assert!(f.app.safe_form.is_none(), "a click on the scrim closes it");
}

/// A menu opens beside the control that opened it, in the window that
/// is really kept between frames: after other layers (a toast, another
/// menu) came and went, and with the window's state carried over.
#[test]
fn the_new_host_menu_opens_under_its_button() {
    let Some(mut canvas) = Canvas::new() else {
        return;
    };
    for (size, toast) in [
        (WINDOW, false),
        (WINDOW, true),
        (Size::new(900.0, 700.0), true),
        (Size::new(640.0, 520.0), false),
        (Size::new(1800.0, 1100.0), false),
    ] {
        let mut scene = canvas.scene(size);
        let mut f = fixture("new-host-menu");
        f.send(vec![Message::Navigate(Screen::Hosts)]);
        if toast {
            f.app
                .toast(tero_ui::Tone::Neutral, "Hello", "A toast is up");
        }
        let split = f.bounds(&mut scene, crate::screen::hosts::NEW_MENU.into());
        // Its ⌄, at the right end.
        let caret = Rectangle {
            x: split.x + split.width - split.height,
            width: split.height,
            ..split
        };
        for _ in 0..2 {
            f.pointer(
                &mut scene,
                Mouse::CursorMoved {
                    position: caret.center(),
                },
                caret.center(),
            );
            f.click(&mut scene, caret.center());
            assert!(matches!(f.app.menu, Some((super::MenuFor::NewHost, _))));
            let menu = f.bounds(&mut scene, tero_ui::headless::MENU.into());
            assert!(
                (menu.x - caret.x).abs() <= caret.width
                    && (menu.y - (caret.y + caret.height)).abs() <= tokens::space::SM,
                "{size:?} toast {toast}: the menu at {menu:?}, its button at {caret:?}"
            );
            f.key(Key::Named(Named::Escape), Modifiers::empty());
            assert!(f.app.menu.is_none());
        }
    }
}

/// Every menu opens where it was asked for: by the pointer or under the
/// control pressed, inside the window and below the title band, where
/// the window's own buttons and tabs sit. Swept over the whole window on every
/// safe page, with an empty safe and a filled one, by left and right
/// clicks.
#[test]
fn every_menu_opens_beside_what_opened_it() {
    let Some(mut canvas) = Canvas::new() else {
        return;
    };
    const STEP: usize = 40;
    let screens = [
        Screen::Hosts,
        Screen::Keychain,
        Screen::Snippets,
        Screen::Tunnels,
        Screen::KnownHosts,
        Screen::Logs,
    ];
    let margin = tokens::layout::MENU_MARGIN;
    let mut wrong = Vec::new();
    let mut opened = 0;
    for (filled, screen, button) in [false, true].into_iter().flat_map(|filled| {
        screens.into_iter().flat_map(move |screen| {
            [Button::Left, Button::Right].map(|button| (filled, screen, button))
        })
    }) {
        {
            let mut f = fixture(&format!("menus-{filled}-{screen:?}-{button:?}"));
            if filled {
                for (i, name) in ["web", "db", "cache"].into_iter().enumerate() {
                    let mut h = tero_core::Host::new(name, format!("10.0.0.{i}"), "deploy");
                    h.group = (i > 0).then(|| "Backend".to_string());
                    f.app.safe.hosts.push(h);
                }
                f.app.safe.identities.push(tero_core::Identity {
                    id: uuid::Uuid::new_v4(),
                    label: "deploy key".into(),
                    private_key_path: "/nonexistent/id_ed25519".into(),
                    has_passphrase: false,
                });
                f.app.safe.snippets.push(tero_core::Snippet {
                    id: uuid::Uuid::new_v4(),
                    label: "Disk use".into(),
                    command: "df -h".into(),
                });
            }
            for y in (STEP / 2..WINDOW.height as usize).step_by(STEP) {
                for x in (STEP / 2..WINDOW.width as usize).step_by(STEP) {
                    let at = Point::new(x as f32, y as f32);
                    f.send(vec![Message::Navigate(screen)]);
                    let mut scene = canvas.scene(WINDOW);
                    f.pointer(&mut scene, Mouse::CursorMoved { position: at }, at);
                    f.pointer(&mut scene, Mouse::ButtonPressed(button), at);
                    f.pointer(&mut scene, Mouse::ButtonReleased(button), at);
                    if f.app.menu.is_some() {
                        opened += 1;
                        let Some(menu) = scene
                            .bounds(f.app.view(), iced::widget::Id::new(tero_ui::headless::MENU))
                        else {
                            wrong.push(format!("{button:?} at {at:?}: a menu with no box"));
                            f.app.menu = None;
                            continue;
                        };
                        let inside = menu.x >= margin
                            && menu.y >= tokens::layout::MENU_TOP
                            && menu.x + menu.width <= WINDOW.width - margin + 0.5
                            && menu.y + menu.height <= WINDOW.height - margin + 0.5;
                        // By the pointer: the menu starts within a control's
                        // reach of where the click was, or was moved back
                        // against an edge to fit.
                        let reach = tokens::layout::MENU_WIDTH;
                        let near = (menu.x - at.x).abs() <= reach
                            && (menu.y - at.y).abs() <= reach.max(menu.height);
                        if !inside || !near {
                            wrong.push(format!(
                                "{screen:?} filled {filled}, {button:?} at {at:?}: {:?} at {menu:?}",
                                f.app.menu.map(|m| m.0)
                            ));
                        }
                        f.app.menu = None;
                    }
                    f.app.prompts.clear();
                    f.app.editor = None;
                    f.app.drag = None;
                    if f.app.settings_open() {
                        f.key(Key::Named(Named::Escape), Modifiers::empty());
                    }
                }
            }
        }
    }
    assert!(opened > 4, "the sweep opened menus ({opened})");
    assert!(
        wrong.is_empty(),
        "menus away from their trigger:\n{}",
        wrong.join("\n")
    );
}

/// Safes are switched from the safe tab in the title bar: its caret sits
/// on the band's centre line with the tab and the gear, opens the list of
/// safes under itself from any screen, and leaves the screen as it was.
#[test]
fn the_safe_list_opens_from_the_safe_tab_caret() {
    let Some(mut canvas) = Canvas::new() else {
        return;
    };
    let mut scene = canvas.scene(WINDOW);
    let mut f = fixture("safe-caret");
    for screen in [Screen::Hosts, Screen::Logs, Screen::Sftp] {
        f.send(vec![Message::Navigate(screen)]);
        let caret = f.bounds(&mut scene, tero_ui::headless::CHROME_CARET.into());
        let gear = f.bounds(&mut scene, super::view::SETTINGS_BUTTON.into());
        assert!(
            (caret.center_y() - gear.center_y()).abs() < 0.5,
            "the caret at {caret:?}, the gear at {gear:?}"
        );
        assert!(caret.y + caret.height <= tokens::layout::CHROME_HEIGHT);
        f.pointer(
            &mut scene,
            Mouse::CursorMoved {
                position: caret.center(),
            },
            caret.center(),
        );
        f.click(&mut scene, caret.center());
        assert!(
            matches!(f.app.menu, Some((super::MenuFor::Safes, _))),
            "{screen:?}"
        );
        assert_eq!(f.app.screen, screen, "the caret does not change the screen");
        let menu = f.bounds(&mut scene, tero_ui::headless::MENU.into());
        assert!(
            (menu.x - caret.x).abs() <= tokens::layout::MENU_MARGIN
                && menu.y >= tokens::layout::MENU_TOP
                && menu.y - (caret.y + caret.height) <= tokens::space::LG,
            "{screen:?}: the list at {menu:?}, the caret at {caret:?}"
        );
        f.key(Key::Named(Named::Escape), Modifiers::empty());
        assert!(f.app.menu.is_none());
    }
}

/// First run on an empty profile, driven by keys as a person would: no
/// safe exists until it is made with its password; Esc and the app's
/// shortcuts do nothing meanwhile; the hosts and keys picked are added
/// and the ssh files stay as they were.
#[test]
fn first_run_makes_a_password_safe_and_brings_in_what_was_picked() {
    use super::SafeMessage;
    use super::safes::{Handoff, open_blocking, seal_first_safe};
    use crate::screen::onboarding::{Message as Step, Step as At};
    const PASSWORD: &str = "quiet harbour lights 42";
    const CONFIG: &str =
        "Host web-1\n  HostName 10.0.1.21\n  User deploy\n\nHost old\n  HostName 10.9.9.9\n";

    let mut fx = fixture("first-run");
    let ssh = fx.dir.join("ssh");
    std::fs::create_dir_all(&ssh).expect("ssh folder");
    std::fs::write(ssh.join("config"), CONFIG).expect("config");
    std::fs::write(ssh.join("id_test"), "not a real key").expect("key");
    std::fs::write(ssh.join("id_test.pub"), "not a real key").expect("pub");

    // Start as the app starts: nothing to open.
    let (home, keys) = (fx.app.home.clone(), std::sync::Arc::clone(&fx.app.keys));
    let opened = open_blocking(&home, keys.as_ref(), fx.app.settings.shelf.clone(), None);
    fx.send(vec![Message::Safe(SafeMessage::Opened(Handoff::new(
        opened,
    )))]);
    let step = |fx: &Fixture| fx.app.onboarding.as_ref().map(|f| f.step);
    assert_eq!(step(&fx), Some(At::Welcome));
    assert!(!fx.dir.join("safes").exists(), "no safe is made by itself");

    fx.key(Key::Named(Named::Escape), Modifiers::empty());
    fx.key(Key::Character("t".into()), held("New tab"));
    assert_eq!(
        step(&fx),
        Some(At::Welcome),
        "Esc does not dismiss first run"
    );
    assert_eq!(fx.app.tabs.iter().count(), 0, "app shortcuts wait");

    fx.key(Key::Named(Named::Enter), Modifiers::empty());
    assert_eq!(step(&fx), Some(At::Safe));
    fx.key(Key::Named(Named::Enter), Modifiers::empty());
    assert_eq!(step(&fx), Some(At::Safe), "Return waits for the rules");
    fx.send(vec![
        Message::Onboarding(Step::Password(PASSWORD.into())),
        Message::Onboarding(Step::Again(PASSWORD.into())),
        Message::Onboarding(Step::Understood(true)),
    ]);
    fx.key(Key::Named(Named::Enter), Modifiers::empty());
    let flow = fx.app.onboarding.as_ref().expect("first run");
    assert!(
        flow.busy && flow.password.is_empty(),
        "handed over, not kept"
    );

    // What the sealing task does off the UI thread, then its result.
    let made = seal_first_safe(
        &home,
        keys.as_ref(),
        fx.app.settings.shelf.clone(),
        "Personal",
        PASSWORD.into(),
        true,
    );
    fx.send(vec![Message::FirstSafe(Handoff::new(made))]);
    assert_eq!(step(&fx), Some(At::Hosts));
    let found = fx
        .app
        .onboarding
        .as_ref()
        .and_then(|f| f.found.clone())
        .expect("scanned");
    assert_eq!((found.hosts.len(), found.keys.len()), (2, 1));
    assert!(fx.app.file.as_ref().is_some_and(|f| f.has_password()));

    fx.send(vec![Message::Onboarding(Step::Host(1, false))]);
    fx.key(Key::Named(Named::Enter), Modifiers::empty());
    let labels: Vec<&str> = fx.app.safe.hosts.iter().map(|h| h.label.as_str()).collect();
    assert_eq!(labels, ["web-1"], "only what was picked");
    assert_eq!(fx.app.safe.identities.len(), 1);
    assert_eq!(step(&fx), Some(At::Look));

    fx.key(Key::Named(Named::Enter), Modifiers::empty());
    assert_eq!(step(&fx), Some(At::Ready));
    fx.key(Key::Named(Named::Enter), Modifiers::empty());
    assert!(fx.app.onboarding.is_none());
    assert_eq!(fx.app.screen, Screen::Hosts);

    // Remembered: this computer opens it without the password.
    let id = fx.app.settings.shelf.current.expect("a safe in use");
    let entry = fx
        .app
        .settings
        .shelf
        .entry(id)
        .expect("on the list")
        .clone();
    let bytes = std::fs::read(fx.dir.join(&entry.file)).expect("its file");
    assert!(!String::from_utf8_lossy(&bytes).contains(PASSWORD));
    assert!(keys.get(id).is_some());
    assert_eq!(
        std::fs::read_to_string(ssh.join("config")).ok().as_deref(),
        Some(CONFIG)
    );
}

/// Every first-run step fits the smallest window and the usual one:
/// nothing is laid out where the window cannot show it.
#[test]
fn every_first_run_step_fits_the_window() {
    use crate::screen::onboarding::{Flow, Found, Step};
    let mut fx = fixture("first-run-fit");
    let mut canvas = Canvas::new().expect("renderer");
    let small = Size::new(
        tokens::layout::MIN_WINDOW_WIDTH,
        tokens::layout::MIN_WINDOW_HEIGHT,
    );
    for step in [
        Step::Welcome,
        Step::Safe,
        Step::Hosts,
        Step::Look,
        Step::Ready,
    ] {
        let mut flow = Flow {
            step,
            ..Flow::default()
        };
        flow.caps_lock = true;
        flow.error = Some("The keychain refused to store the safe's key.".into());
        flow.scanned(Found::default());
        fx.app.onboarding = Some(flow);
        for size in [small, WINDOW] {
            let theme = fx.app.theme.clone();
            let (_, report) = canvas.draw(fx.app.view(), size, 1.0, &theme);
            assert!(
                report.spills.is_empty(),
                "{step:?} at {size:?}: {:?}",
                report.spills
            );
        }
    }
}

/// A key as the window delivers it: first to the drawn widgets, then, if
/// none took it, to the app's shortcuts. Returns the session it was typed
/// into, if any.
fn press(
    f: &mut Fixture,
    scene: &mut Scene<'_>,
    key: Key,
    modifiers: Modifiers,
) -> Option<SessionId> {
    // As the Mac sends it: a ⌘ letter carries its letter as text.
    let text = match &key {
        Key::Character(c) if !modifiers.control() => Some(c.to_string()),
        _ => None,
    };
    let event = key_event(key.clone(), modifiers, text.as_deref());
    let (sent, status) = scene.event_status(f.app.view(), event.clone(), Point::ORIGIN);
    let typed = sent.iter().find_map(|m| match m {
        Message::Session(id, crate::session::Message::Input(_)) => Some(*id),
        _ => None,
    });
    f.send(sent);
    // The window's own listeners, as the real one runs them.
    match status {
        iced::event::Status::Ignored => f.key(key, modifiers),
        iced::event::Status::Captured => {
            let window = iced::window::Id::unique();
            let sent = super::shortcuts::escape_taken(event, status, window);
            f.send(sent.into_iter().collect());
        }
    }
    typed
}

/// After every way of moving around the window, a plain key is typed into
/// the shell in front: the active tab's focused pane.
#[test]
fn typing_reaches_the_shell_in_front_after_every_switch() {
    let Some(mut canvas) = Canvas::new() else {
        return;
    };
    let mut scene = canvas.scene(WINDOW);
    let mut f = fixture("focus-after-switch");
    let a = live(&mut f);
    let tab_a = f.app.tabs.active().map(|t| t.id).expect("tab a");
    let b = live(&mut f);
    let typed = |f: &mut Fixture, scene: &mut Scene<'_>| {
        press(f, scene, Key::Character("x".into()), Modifiers::empty())
    };
    assert_eq!(typed(&mut f, &mut scene), Some(b), "the new tab");

    // A click on the other tab.
    let r = f.bounds(&mut scene, tab_mark(tab_a));
    f.click(&mut scene, r.center());
    assert_eq!(typed(&mut f, &mut scene), Some(a), "after clicking tab a");

    // Tab keys: the next tab, and the first by number.
    f.key(Key::Character("2".into()), held("Show tab 1–9"));
    assert_eq!(typed(&mut f, &mut scene), Some(b), "after ⌘2");
    f.key(Key::Character("1".into()), held("Show tab 1–9"));
    assert_eq!(typed(&mut f, &mut scene), Some(a), "after ⌘1");

    // Away to Hosts and back.
    f.send(vec![Message::Navigate(Screen::Hosts)]);
    assert_eq!(typed(&mut f, &mut scene), None, "nothing types on Hosts");
    f.send(vec![Message::Navigate(Screen::Sessions)]);
    assert_eq!(typed(&mut f, &mut scene), Some(a), "back from Hosts");

    // Settings opened by key and closed by Esc.
    press(
        &mut f,
        &mut scene,
        Key::Character(",".into()),
        held("Settings"),
    );
    assert!(f.app.settings_open());
    assert_eq!(typed(&mut f, &mut scene), None, "Settings has the keys");
    press(
        &mut f,
        &mut scene,
        Key::Named(Named::Escape),
        Modifiers::empty(),
    );
    assert!(!f.app.settings_open());
    assert_eq!(typed(&mut f, &mut scene), Some(a), "after Settings");

    // A menu, closed by Esc.
    f.send(vec![Message::OpenMenu(
        super::MenuFor::AllTabs,
        Point::ORIGIN,
    )]);
    assert_eq!(typed(&mut f, &mut scene), None, "the menu has the keys");
    press(
        &mut f,
        &mut scene,
        Key::Named(Named::Escape),
        Modifiers::empty(),
    );
    assert_eq!(typed(&mut f, &mut scene), Some(a), "after the menu");

    // The find bar: its field takes the keyboard (as the app's focus
    // task does); Esc in the field closes the bar in one press.
    let find_field =
        || focusable::focus::<()>(iced::widget::Id::new(crate::screen::sessions::FIND_FIELD));
    press(&mut f, &mut scene, Key::Character("f".into()), held("Find"));
    scene.operate(f.app.view(), find_field());
    assert_eq!(typed(&mut f, &mut scene), None, "find has the keys");
    press(
        &mut f,
        &mut scene,
        Key::Named(Named::Escape),
        Modifiers::empty(),
    );
    let find_open = |f: &Fixture| f.app.active_session().is_some_and(|s| s.find.is_some());
    assert!(!find_open(&f), "one Esc closes find");
    assert_eq!(typed(&mut f, &mut scene), Some(a), "after find");

    // Find open, then a press in the terminal: the terminal types (Esc
    // included, for the program in it); a press back in the field gives
    // the field the keys again.
    press(&mut f, &mut scene, Key::Character("f".into()), held("Find"));
    scene.operate(f.app.view(), find_field());
    let pane = f.bounds(&mut scene, pane_mark(a));
    f.click(&mut scene, at(pane, 0.5, 0.75));
    assert_eq!(
        typed(&mut f, &mut scene),
        Some(a),
        "after a press in the terminal"
    );
    let esc = press(
        &mut f,
        &mut scene,
        Key::Named(Named::Escape),
        Modifiers::empty(),
    );
    assert_eq!(esc, Some(a), "Esc is the shell's while the terminal types");
    assert!(find_open(&f), "and the bar stays");
    let field = f.bounds(
        &mut scene,
        iced::widget::Id::new(crate::screen::sessions::FIND_FIELD),
    );
    f.click(&mut scene, field.center());
    assert_eq!(
        typed(&mut f, &mut scene),
        None,
        "the field has the keys again"
    );
    press(
        &mut f,
        &mut scene,
        Key::Named(Named::Escape),
        Modifiers::empty(),
    );
    assert!(!find_open(&f));
    assert_eq!(typed(&mut f, &mut scene), Some(a), "after the second find");

    // The window losing and getting back focus.
    for e in [iced::window::Event::Unfocused, iced::window::Event::Focused] {
        let sent = scene.event(f.app.view(), iced::Event::Window(e), Point::ORIGIN);
        f.send(sent);
    }
    assert_eq!(
        typed(&mut f, &mut scene),
        Some(a),
        "after the window came back"
    );

    // A split, then a click in the other pane.
    let c = f.split(pane_grid::Axis::Vertical);
    if let Some(s) = f.app.session_mut(c) {
        s.status = crate::session::Status::Connected;
    }
    let r = f.bounds(&mut scene, pane_mark(a));
    f.click(&mut scene, r.center());
    assert_eq!(typed(&mut f, &mut scene), Some(a), "after clicking pane a");
    let r = f.bounds(&mut scene, pane_mark(c));
    f.click(&mut scene, r.center());
    assert_eq!(typed(&mut f, &mut scene), Some(c), "after clicking pane c");
}

/// A ⌘ shortcut pressed while typing in a field does what it does
/// everywhere, and is not typed into the field as a letter.
#[test]
fn a_shortcut_in_a_field_is_not_typed_into_it() {
    let Some(mut canvas) = Canvas::new() else {
        return;
    };
    let mut scene = canvas.scene(WINDOW);
    let mut f = fixture("shortcut-in-field");
    f.app.screen = Screen::Hosts;
    let field = iced::widget::Id::new(crate::screen::hosts::QUICK_CONNECT);
    scene.operate(f.app.view(), focusable::focus::<()>(field));
    press(
        &mut f,
        &mut scene,
        Key::Character("w".into()),
        Modifiers::empty(),
    );
    assert_eq!(f.app.hosts.search, "w", "plain keys type");
    let tabs = f.app.tabs.iter().count();
    press(
        &mut f,
        &mut scene,
        Key::Character("l".into()),
        held("Local terminal"),
    );
    assert_eq!(f.app.hosts.search, "w", "⌘L is not typed");
    assert_eq!(
        f.app.tabs.iter().count(),
        tabs + 1,
        "⌘L opened a local terminal"
    );
}

// ---- AI ------------------------------------------------------------------

use super::{AiMessage, AiOn};
use crate::assist::{Stage, Use};
use tero_ai::provider::fake::Fake;
use tero_ai::{Answer, Availability, Event as AiEvent, TaskKind};

/// A live session on a saved host, AI on, with a model that is ready.
fn with_ai(name: &str) -> (Fixture, SessionId) {
    let mut f = fixture(name);
    let host = tero_core::Host::new("web", "10.0.0.1", "deploy");
    let id = host.id;
    f.app.safe.hosts.push(host);
    f.app.settings.ai.enabled = true;
    // The same on every system CI runs.
    f.app.settings.ai.provider = ProviderKind::OnDevice;
    f.app.settle_ai();
    f.app.ai.model = Some(std::sync::Arc::new(Fake::answering("ls\nLists files.")));
    f.app.ai.status = Some(Availability::Ready);
    let s = live(&mut f);
    f.app.session_mut(s).expect("session").host = Some(id);
    f.app.settle_ai();
    (f, s)
}

impl Fixture {
    fn prints(&mut self, s: SessionId, text: &str) {
        self.send(vec![Message::Session(
            s,
            crate::session::Message::Shell(tero_core::shell::ShellEvent::Output(text.into())),
        )]);
    }

    fn ai_on(&mut self, s: SessionId, on: AiOn) {
        self.send(vec![Message::Ai(AiMessage::Block(s, on))]);
    }

    /// The model brings `event` for the request out on `s`.
    fn model_says(&mut self, s: SessionId, event: AiEvent) {
        let run = self.block(s).and_then(|b| b.work()).expect("a request").run;
        self.send(vec![Message::Ai(AiMessage::Reply(
            s,
            run,
            super::ai::Reply::Event(event),
        ))]);
    }

    fn block(&self, s: SessionId) -> Option<&crate::assist::Block> {
        self.app.sessions.iter().find(|x| x.id == s)?.ai.as_ref()
    }
}

fn suggests(line: &str) -> AiEvent {
    AiEvent::Done(Answer::Command {
        why: None,
        line: line.into(),
        note: "It does.".into(),
        danger: tero_ai::danger::classify(line),
    })
}

const FAILED: &str =
    "\x1b]133;B\x07ls nope\r\n\x1b]133;C\x07ls: nope: No such file\r\n\x1b]133;D;2\x07";

#[test]
fn ask_opens_by_its_key_takes_the_typing_and_gives_it_back() {
    let Some(mut canvas) = Canvas::new() else {
        return;
    };
    let mut scene = canvas.scene(WINDOW);
    let (mut f, s) = with_ai("ai-ask");
    let x = Key::Character("x".into());
    assert_eq!(
        press(&mut f, &mut scene, x.clone(), Modifiers::empty()),
        Some(s)
    );
    press(
        &mut f,
        &mut scene,
        Key::Character("i".into()),
        held("Ask AI"),
    );
    assert!(f.block(s).is_some_and(|b| b.has_field()));
    assert_eq!(
        press(&mut f, &mut scene, x.clone(), Modifiers::empty()),
        None,
        "typing is the field's"
    );
    // A press in the terminal takes the keyboard back.
    f.send(vec![Message::Session(
        s,
        crate::session::Message::Select(tero_term::Select::Start {
            column: 2,
            line: 1,
            right_half: false,
            kind: tero_term::SelectKind::Chars,
        }),
    )]);
    assert_eq!(press(&mut f, &mut scene, x, Modifiers::empty()), Some(s));
    // The key again goes to the field, and once more closes it.
    for open in [true, false] {
        press(
            &mut f,
            &mut scene,
            Key::Character("i".into()),
            held("Ask AI"),
        );
        assert_eq!(f.block(s).is_some(), open);
    }
}

/// Whatever is pressed after an answer, Return is never among what
/// reaches the shell, and a held Return stays out of it.
#[test]
fn an_answer_goes_to_the_prompt_by_return_without_running() {
    let Some(mut canvas) = Canvas::new() else {
        return;
    };
    let mut scene = canvas.scene(WINDOW);
    let (mut f, s) = with_ai("ai-put");
    f.send(vec![Message::Ai(AiMessage::Ask)]);
    f.ai_on(s, AiOn::Pick("Free up disk space"));
    f.model_says(s, suggests("df -h"));
    let enter = || Key::Named(Named::Enter);
    // At once: the Return was meant for something else.
    press(&mut f, &mut scene, enter(), Modifiers::empty());
    assert!(f.block(s).is_some(), "an unread answer is not taken");
    std::thread::sleep(crate::assist::READ_FIRST);
    assert_eq!(
        press(&mut f, &mut scene, enter(), Modifiers::empty()),
        None,
        "Return itself is not typed"
    );
    assert!(f.block(s).is_none(), "it went to the prompt");
    // Still held: the terminal has the keyboard, and does not type it.
    let repeat = iced::Event::Keyboard(keyboard::Event::KeyPressed {
        key: enter(),
        modified_key: enter(),
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: Location::Standard,
        modifiers: Modifiers::empty(),
        text: Some("\r".into()),
        repeat: true,
    });
    let sent = scene.event(f.app.view(), repeat, Point::ORIGIN);
    assert!(
        !sent
            .iter()
            .any(|m| matches!(m, Message::Session(_, crate::session::Message::Input(_)))),
        "a held Return runs nothing"
    );
    // Pressed anew, it is the person's own.
    assert_eq!(
        press(&mut f, &mut scene, enter(), Modifiers::empty()),
        Some(s)
    );
}

#[test]
fn a_dangerous_answer_takes_its_button_and_a_full_screen_program_takes_none() {
    let (mut f, s) = with_ai("ai-danger");
    f.send(vec![Message::Ai(AiMessage::Ask)]);
    f.ai_on(s, AiOn::Pick("Free up disk space"));
    f.model_says(s, suggests("rm -rf /srv"));
    std::thread::sleep(crate::assist::READ_FIRST);
    f.key(Key::Named(Named::Enter), Modifiers::empty());
    assert!(f.block(s).is_some(), "Return does not take it");
    f.prints(s, "\x1b[?1049h");
    f.ai_on(s, AiOn::Put);
    assert!(f.block(s).is_some(), "an editor is open");
    f.prints(s, "\x1b[?1049l");
    f.ai_on(s, AiOn::Put);
    assert!(f.block(s).is_none());
}

#[test]
fn a_failed_command_offers_a_fix_and_the_request_is_noted_without_its_text() {
    let (mut f, s) = with_ai("ai-fix");
    f.prints(s, FAILED);
    f.send(vec![Message::Ai(AiMessage::FixFailed(s))]);
    assert_eq!(f.block(s).map(|b| b.kind()), Some(TaskKind::Fix));
    f.model_says(s, suggests("ls"));
    let noted = &f.app.safe.ai_requests;
    assert_eq!(noted.len(), 1);
    let text = format!("{noted:?}");
    assert!(
        !text.contains("nope") && !text.contains("No such"),
        "{text}"
    );
}

#[test]
fn escape_stops_the_model_then_closes() {
    let (mut f, s) = with_ai("ai-esc");
    f.send(vec![Message::Ai(AiMessage::Ask)]);
    f.ai_on(s, AiOn::Pick("Free up disk space"));
    f.key(Key::Named(Named::Escape), Modifiers::empty());
    assert!(matches!(f.block(s).map(|b| &b.stage), Some(Stage::Typing)));
    assert_eq!(
        f.app.safe.ai_requests[0].outcome,
        tero_ai::audit::Outcome::Cancelled
    );
    f.key(Key::Named(Named::Escape), Modifiers::empty());
    assert!(f.block(s).is_none());
}

#[test]
fn a_host_set_to_never_send_stops_at_once_and_sends_nothing_after() {
    let (mut f, s) = with_ai("ai-never");
    f.prints(s, FAILED);
    f.send(vec![Message::Ai(AiMessage::Ask)]);
    f.app.safe.hosts[0].ai = tero_ai::AiPolicy::NeverSend;
    f.app.restyle_terminals();
    assert!(f.block(s).is_none(), "its block closes");
    let x = f.app.sessions.iter().find(|x| x.id == s).expect("session");
    assert_eq!(f.app.ai_use(x), Use::Never);
    assert!(x.terminal.failed().is_none(), "its output is not kept");
    f.prints(s, FAILED);
    f.send(vec![
        Message::Ai(AiMessage::Ask),
        Message::Ai(AiMessage::FixFailed(s)),
        Message::Session(s, crate::session::Message::SelectAll),
        Message::Ai(AiMessage::Selected(s, TaskKind::Explain)),
    ]);
    assert!(f.block(s).is_none());
    assert!(f.app.safe.ai_requests.is_empty());
}

use crate::screen::settings::{AiAction, Message as Pref};
use tero_ai::provider::Unready;
use tero_ai::{AiError, ProviderKind};

/// [`with_ai`], with a cloud provider chosen. Its model is a fake still.
fn with_cloud(name: &str) -> (Fixture, SessionId) {
    let (mut f, s) = with_ai(name);
    f.app.settings.ai.provider = ProviderKind::Anthropic;
    f.app.settle_ai();
    f.app.ai.model = Some(std::sync::Arc::new(
        Fake::answering("ls\nLists files.").kind(ProviderKind::Anthropic),
    ));
    (f, s)
}

#[test]
fn a_cloud_request_is_shown_first_and_sent_once_agreed() {
    let (mut f, s) = with_cloud("ai-preview");
    f.send(vec![Message::Ai(AiMessage::Ask)]);
    f.ai_on(s, AiOn::Pick("Free up disk space"));
    assert!(f.block(s).is_some_and(|b| b.previewing()), "not sent yet");
    // The Return that asked is not also the one that sends.
    f.key(Key::Named(Named::Enter), Modifiers::empty());
    assert!(f.block(s).is_some_and(|b| b.previewing()));
    // Esc goes back to the words, and nothing was sent.
    f.key(Key::Named(Named::Escape), Modifiers::empty());
    assert!(f.block(s).is_some_and(|b| b.has_field()));
    assert!(f.app.safe.ai_requests.is_empty());
    f.ai_on(s, AiOn::Submit);
    f.ai_on(s, AiOn::Send);
    f.model_says(s, AiEvent::Failed(AiError::Refused));
    let noted = &f.app.safe.ai_requests;
    assert_eq!(noted[0].provider, ProviderKind::Anthropic);
    // Once per opening.
    f.ai_on(s, AiOn::Retry);
    assert!(f.block(s).is_some_and(|b| b.work().is_some()));
}

#[test]
fn an_explanation_from_the_cloud_shows_the_masked_text() {
    let (mut f, s) = with_cloud("ai-preview-text");
    f.prints(s, "DB_PASSWORD=hunter2hunter2\r\n");
    f.send(vec![
        Message::Session(s, crate::session::Message::SelectAll),
        Message::Ai(AiMessage::Selected(s, TaskKind::Explain)),
    ]);
    let Some(Stage::Preview { sends, .. }) = f.block(s).map(|b| &b.stage) else {
        panic!("a preview")
    };
    assert!(sends.text.contains("DB_PASSWORD=‹secret›"), "{sends:?}");
    assert!(!sends.text.contains("hunter2"));
    f.ai_on(s, AiOn::Cancel);
    assert!(f.block(s).is_none());
    assert!(f.app.safe.ai_requests.is_empty());
}

#[test]
fn with_the_preview_switched_off_it_is_sent_at_once() {
    let (mut f, s) = with_cloud("ai-no-preview");
    f.send(vec![Message::Settings(Pref::PreviewCloud(false))]);
    assert!(f.app.ai.model.is_some(), "the same model");
    f.send(vec![Message::Ai(AiMessage::Ask)]);
    f.ai_on(s, AiOn::Pick("Free up disk space"));
    assert!(f.block(s).is_some_and(|b| b.work().is_some()));
}

/// An answer from this computer doesn't agree to sending the same text
/// to a service chosen after it.
#[test]
fn choosing_another_provider_asks_again_and_forgets_the_last() {
    let (mut f, s) = with_ai("ai-switch");
    f.prints(s, FAILED);
    f.send(vec![Message::Ai(AiMessage::FixFailed(s))]);
    assert!(f.block(s).is_some_and(|b| b.source == "On this Mac"));
    f.model_says(s, AiEvent::Failed(AiError::Other));
    let round = f.app.ai.round();
    f.send(vec![Message::Settings(Pref::Provider(
        ProviderKind::Anthropic,
    ))]);
    assert!(f.app.ai.model.is_none() && f.app.ai.status.is_none());
    // What was still being looked up about the last one says nothing.
    f.send(vec![Message::Ai(AiMessage::Checked(
        round,
        Availability::Ready,
        super::ai::Then::Show,
    ))]);
    assert!(f.app.ai.status.is_none());
    f.ai_on(s, AiOn::Retry);
    assert!(f.block(s).is_some_and(|b| b.previewing()));
    // And a preview for one is not a preview for the next.
    f.send(vec![Message::Settings(Pref::Provider(
        ProviderKind::LocalServer,
    ))]);
    assert!(f.block(s).is_none());
}

#[test]
fn a_provider_not_set_up_opens_its_settings_instead() {
    let (mut f, s) = with_cloud("ai-not-set-up");
    f.prints(s, FAILED);
    f.send(vec![Message::Ai(AiMessage::FixFailed(s))]);
    let round = f.app.ai.round();
    f.send(vec![Message::Ai(AiMessage::Checked(
        round,
        Availability::Unavailable(Unready::NotSetUp),
        super::ai::Then::Preview(s),
    ))]);
    assert!(f.block(s).is_none() && f.app.settings_open());
}

#[test]
fn a_typed_key_is_kept_nowhere_but_the_keychain() {
    let (mut f, _) = with_cloud("ai-key");
    let save = |f: &mut Fixture| {
        crate::screen::settings::update(&mut f.app.preferences, &f.app.settings, Pref::SaveKey)
    };
    f.send(vec![Message::Settings(Pref::Key("  ".into()))]);
    assert!(matches!(
        save(&mut f),
        crate::screen::settings::Action::None
    ));
    f.send(vec![Message::Settings(Pref::Key(" made-up ".into()))]);
    assert!(matches!(
        save(&mut f),
        crate::screen::settings::Action::Ai(AiAction::SaveKey(k)) if k == "made-up"
    ));
    assert!(!format!("{:?}", f.app.preferences).contains("made-up"));
    assert!(!format!("{:?}", f.app.settings).contains("made-up"));
    // Left unsaved, it goes with the dialog.
    f.send(vec![
        Message::Settings(Pref::Key("made-up".into())),
        Message::Settings(Pref::Close),
    ]);
    assert!(!format!("{:?}", f.app.preferences).contains("made-up"));
}

#[test]
fn with_ai_off_there_is_no_button_no_model_and_no_watching() {
    let Some(mut canvas) = Canvas::new() else {
        return;
    };
    let mut scene = canvas.scene(WINDOW);
    let (mut f, s) = with_ai("ai-off");
    let button = || iced::widget::Id::new(crate::screen::sessions::ASK_BUTTON);
    assert!(scene.bounds(f.app.view(), button()).is_some());
    f.send(vec![Message::Settings(
        crate::screen::settings::Message::Assist(false),
    )]);
    assert!(scene.bounds(f.app.view(), button()).is_none());
    assert!(f.app.ai.model.is_none());
    f.prints(s, FAILED);
    f.send(vec![Message::Ai(AiMessage::Ask)]);
    assert!(f.block(s).is_none());
    assert!(f.app.sessions[0].terminal.failed().is_none());
}

#[test]
fn a_terminals_menu_opens_at_the_pointer_inside_the_window() {
    let Some(mut canvas) = Canvas::new() else {
        return;
    };
    let (mut f, s) = with_ai("ai-menu");
    f.prints(s, "some output");
    f.send(vec![Message::Session(
        s,
        crate::session::Message::SelectAll,
    )]);
    for at in [
        Point::new(400.0, 300.0),
        Point::new(WINDOW.width - 30.0, WINDOW.height - 60.0),
    ] {
        let mut scene = canvas.scene(WINDOW);
        f.pointer(&mut scene, Mouse::CursorMoved { position: at }, at);
        f.pointer(&mut scene, Mouse::ButtonPressed(Button::Right), at);
        assert!(matches!(
            f.app.menu,
            Some((super::MenuFor::Terminal(id), _)) if id == s
        ));
        let menu = f.bounds(&mut scene, iced::widget::Id::new(tero_ui::headless::MENU));
        assert!(menu.x + menu.width <= WINDOW.width && menu.y + menu.height <= WINDOW.height);
        assert!((menu.x - at.x).abs() <= tokens::layout::MENU_WIDTH);
        f.app.menu = None;
    }
}

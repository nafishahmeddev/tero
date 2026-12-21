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
fn with_the_keyboard_protocol_on_shortcuts_stay_the_windows() {
    let Some(mut canvas) = Canvas::new() else {
        return;
    };
    let mut scene = canvas.scene(WINDOW);
    let mut f = fixture("protocol");
    let s = live(&mut f);
    // A program asks for every key, with releases.
    if let Some(x) = f.app.session_mut(s) {
        x.terminal.feed(b"\x1b[>11u");
    }
    let typed = |sent: &[Message]| -> Vec<Vec<u8>> {
        sent.iter()
            .filter_map(|m| match m {
                Message::Session(id, crate::session::Message::Input(b)) if *id == s => {
                    Some(b.clone())
                }
                _ => None,
            })
            .collect()
    };
    let physical = |c: keyboard::key::Code| keyboard::key::Physical::Code(c);
    let event = |key: &str, m: Modifiers, code, pressed: bool| {
        let key = Key::Character(key.into());
        iced::Event::Keyboard(if pressed {
            keyboard::Event::KeyPressed {
                modified_key: key.clone(),
                key,
                physical_key: physical(code),
                location: Location::Standard,
                modifiers: m,
                text: None,
                repeat: false,
            }
        } else {
            keyboard::Event::KeyReleased {
                modified_key: key.clone(),
                key,
                physical_key: physical(code),
                location: Location::Standard,
                modifiers: m,
            }
        })
    };
    use keyboard::key::Code;
    let mut send = |e| scene.event(f.app.view(), e, Point::ORIGIN);
    // A plain key: its press and its release, as codes.
    let sent = send(event("k", Modifiers::empty(), Code::KeyK, true));
    assert_eq!(typed(&sent), [b"\x1b[107u".to_vec()]);
    let sent = send(event("k", Modifiers::empty(), Code::KeyK, false));
    assert_eq!(typed(&sent), [b"\x1b[107;1:3u".to_vec()]);
    // Clear is Tero's: neither its press nor its release is typed.
    let clear = held("Clear scrollback");
    assert!(typed(&send(event("k", clear, Code::KeyK, true))).is_empty());
    assert!(typed(&send(event("k", clear, Code::KeyK, false))).is_empty());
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

use super::{AiMessage, OnAnswer, OnQuestion};
use crate::assist::{Exchange, Offer, Stage, StepState, Talk, Use};
use iced::widget::text_editor::{Action as Edit, Edit as Typed};
use tero_ai::provider::fake::Fake;
use tero_ai::{Answer, Availability, Event as AiEvent, TaskKind};

/// A live session on a saved host, AI on, with a model that is ready.
fn with_ai(name: &str) -> (Fixture, SessionId) {
    let mut f = fixture(name);
    let host = tero_core::Host::new("web", "10.0.0.1", "deploy");
    let id = host.id;
    f.app.safe.hosts.push(host);
    f.app.settings.ai.enabled = true;
    f.app.settings.ai.introduced = true;
    // The same on every system CI runs.
    f.app.settings.ai.provider = ProviderKind::OnDevice;
    f.app.settle_ai();
    f.app.ai.model = Some(std::sync::Arc::new(Fake::answering("It lists files.")));
    f.app.ai.status = Some(Availability::Ready);
    let s = live_on(&mut f, id);
    (f, s)
}

/// A live session on saved host `host`, at its prompt.
fn live_on(f: &mut Fixture, host: uuid::Uuid) -> SessionId {
    let s = live(f);
    let label = f.app.safe.host(host).expect("host").label.clone();
    let x = f.app.session_mut(s).expect("session");
    x.host = Some(host);
    x.label = label;
    f.app.settle_ai();
    f.prints(s, PROMPT);
    s
}

impl Fixture {
    fn prints(&mut self, s: SessionId, text: &str) {
        self.send(vec![Message::Session(
            s,
            crate::session::Message::Shell(0, tero_core::shell::ShellEvent::Output(text.into())),
        )]);
    }

    /// The shell starts a command and it ends with `exit`.
    fn runs(&mut self, s: SessionId, command: &str, output: &str, exit: i32) {
        self.prints(s, &format!("{command}\r\n\x1b]133;C\x07"));
        self.prints(s, &format!("{output}\x1b]133;D;{exit}\x07{PROMPT}"));
    }

    fn ask(&mut self, s: SessionId, words: &str) {
        self.send(vec![Message::Ai(AiMessage::AskHere(s))]);
        self.types_question(s, words);
        self.on_question(s, OnQuestion::Ask);
    }

    fn types_question(&mut self, s: SessionId, words: &str) {
        let words = std::sync::Arc::new(words.to_owned());
        self.on_question(s, OnQuestion::Edit(Edit::Edit(Typed::Paste(words))));
    }

    fn on_question(&mut self, s: SessionId, on: OnQuestion) {
        self.send(vec![Message::Ai(AiMessage::Question(s, on))]);
    }

    fn on_answer(&mut self, s: SessionId, on: OnAnswer) {
        let block = self.answer(s).block;
        self.send(vec![Message::Ai(AiMessage::Answer(s, block, on))]);
    }

    fn run(&mut self, s: SessionId) {
        let block = self.answer(s).block;
        self.send(vec![Message::Ai(AiMessage::Run(s, block))]);
    }

    /// The model brings `event` for the request out on `s`.
    fn model_says(&mut self, s: SessionId, event: AiEvent) {
        let run = self.answer(s).work().expect("a request").run;
        self.send(vec![Message::Ai(AiMessage::Reply(
            s,
            run,
            super::ai::Reply::Event(event),
        ))]);
    }

    fn session(&self, s: SessionId) -> &crate::session::Session {
        let of = |x: &&crate::session::Session| x.id == s;
        self.app.sessions.iter().find(of).expect("session")
    }

    fn talk(&self, s: SessionId) -> &Talk {
        &self.session(s).ai
    }

    /// The newest answer.
    fn answer(&self, s: SessionId) -> &Exchange {
        self.talk(s).newest().expect("an answer")
    }

    /// Where the newest answer's step stands.
    fn step(&self, s: SessionId) -> &StepState {
        &self.answer(s).step().expect("a step").state
    }

    /// What the model is sent for the newest answer.
    fn sent_for(&self, s: SessionId) -> String {
        tero_ai::prompt::shown(&self.answer(s).task)
    }

    /// What is sent to `s`'s shell from now on.
    fn listen(&mut self, s: SessionId) -> Sent {
        let (link, sent) = crate::net::Local::fake();
        self.app.session_mut(s).expect("session").link = Some(crate::net::Transport::Local(link));
        Sent(sent)
    }
}

struct Sent(tokio::sync::mpsc::UnboundedReceiver<tero_core::shell::ShellInput>);

impl Sent {
    /// All that was typed since the last look.
    fn typed(&mut self) -> String {
        let mut all = Vec::new();
        while let Ok(i) = self.0.try_recv() {
            if let tero_core::shell::ShellInput::Data(b) = i {
                all.extend(b);
            }
        }
        String::from_utf8(all).expect("text")
    }
}

/// An answer that gives `line` as its step, for `host`.
fn suggests_on(host: Option<&str>, line: &str) -> AiEvent {
    AiEvent::Done(Answer {
        text: "Try this.".into(),
        command: Some(tero_ai::Command {
            line: line.into(),
            host: host.map(Into::into),
            danger: tero_ai::danger::classify(line),
        }),
    })
}

fn suggests(line: &str) -> AiEvent {
    suggests_on(None, line)
}

/// An answer that gives no step.
fn says(text: &str) -> AiEvent {
    AiEvent::Done(Answer {
        text: text.into(),
        command: None,
    })
}

const PROMPT: &str = "\x1b]133;A\x07deploy@web:~$ \x1b]133;B\x07";
const ESC: Key = Key::Named(Named::Escape);
const ENTER: Key = Key::Named(Named::Enter);

fn plain() -> Modifiers {
    Modifiers::empty()
}

#[test]
fn the_sign_at_an_empty_prompt_asks_and_escape_gives_the_prompt_back() {
    let Some(mut canvas) = Canvas::new() else {
        return;
    };
    let mut scene = canvas.scene(WINDOW);
    let (mut f, s) = with_ai("ai-sign");
    let (sign, x) = (Key::Character("#".into()), Key::Character("x".into()));
    assert_eq!(press(&mut f, &mut scene, sign.clone(), plain()), None);
    assert!(f.talk(s).asking());
    assert_eq!(
        press(&mut f, &mut scene, x.clone(), plain()),
        None,
        "typing is the question's"
    );
    f.on_question(s, OnQuestion::Back);
    assert!(!f.talk(s).asking());
    assert_eq!(press(&mut f, &mut scene, x, plain()), Some(s));
    // With something typed the sign is the shell's: a comment.
    f.prints(s, "ls ");
    assert_eq!(press(&mut f, &mut scene, sign, plain()), Some(s));
    assert!(!f.talk(s).asking());
}

#[test]
fn its_key_asks_beside_what_is_typed_and_a_second_press_stops() {
    let Some(mut canvas) = Canvas::new() else {
        return;
    };
    let mut scene = canvas.scene(WINDOW);
    let (mut f, s) = with_ai("ai-ask");
    f.prints(s, "half a comm");
    for open in [true, false] {
        press(
            &mut f,
            &mut scene,
            Key::Character("i".into()),
            held("Ask AI"),
        );
        assert_eq!(f.talk(s).asking(), open);
    }
    f.send(vec![Message::Ai(AiMessage::Ask)]);
    let ask = f.talk(s).ask.as_ref().expect("asking");
    assert!(!ask.at_prompt, "what is typed stays in sight");
}

#[test]
fn the_sign_twice_is_the_sign_itself() {
    let (mut f, s) = with_ai("ai-sign-twice");
    let mut sent = f.listen(s);
    f.send(vec![Message::Ai(AiMessage::AskHere(s))]);
    f.on_question(s, OnQuestion::Sign);
    assert!(!f.talk(s).asking());
    assert_eq!(sent.typed(), "#");
}

#[test]
fn a_press_in_the_terminal_leaves_a_question_that_is_being_typed() {
    let (mut f, s) = with_ai("ai-press");
    let press = || {
        vec![Message::Session(
            s,
            crate::session::Message::Select(tero_term::Select::Start {
                column: 2,
                line: 0,
                right_half: false,
                kind: tero_term::SelectKind::Chars,
            }),
        )]
    };
    f.send(vec![Message::Ai(AiMessage::AskHere(s))]);
    f.types_question(s, "why");
    f.send(press());
    assert!(f.talk(s).asking(), "words typed are kept");
    f.on_question(s, OnQuestion::Back);
    f.send(vec![Message::Ai(AiMessage::AskHere(s))]);
    f.send(press());
    assert!(!f.talk(s).asking(), "nothing typed: the prompt is back");
}

/// The one rule above all: a command runs from a press on Run, once, in
/// its own session, and from nothing else.
#[test]
fn only_run_runs_a_command_and_only_in_its_session() {
    let Some(mut canvas) = Canvas::new() else {
        return;
    };
    let mut scene = canvas.scene(WINDOW);
    let (mut f, s) = with_ai("ai-run");
    let host = f.session(s).host.expect("host");
    let other = f.split(pane_grid::Axis::Vertical);
    let x = f.app.session_mut(other).expect("session");
    x.status = crate::session::Status::Connected;
    x.host = Some(host);
    f.app.tabs.active_mut().expect("tab").focus_session(s);
    f.send(vec![Message::ToggleBroadcast]);
    let (mut here, mut there) = (f.listen(s), f.listen(other));
    f.ask(s, "disk space");
    f.model_says(s, suggests("df -h"));
    assert_eq!(here.typed(), "", "an answer types nothing");
    f.run(s);
    assert_eq!(here.typed(), "df -h\r");
    assert_eq!(there.typed(), "", "a broadcast doesn't carry it");
    assert_eq!(f.step(s), &StepState::Running);
    f.run(s);
    assert_eq!(here.typed(), "", "not twice");
    f.runs(s, "df -h", "78G\r\n", 0);
    // What it printed is read by itself, and the model says what follows.
    assert!(f.answer(s).question.is_none() && f.talk(s).working());
    f.model_says(s, says("It is half full."));
    assert_eq!(here.typed(), "");
    // Return at the prompt afterwards is the person's own.
    f.send(vec![Message::ToggleBroadcast]);
    assert_eq!(press(&mut f, &mut scene, ENTER, plain()), Some(s));
}

#[test]
fn the_run_key_runs_what_is_offered() {
    let Some(mut canvas) = Canvas::new() else {
        return;
    };
    let mut scene = canvas.scene(WINDOW);
    let (mut f, s) = with_ai("ai-run-key");
    let mut sent = f.listen(s);
    let run = held("Run the suggested command");
    press(&mut f, &mut scene, ENTER, run);
    // With nothing offered, Ctrl+Return is the shell's own key.
    let shells = if cfg!(target_os = "macos") { "" } else { "\r" };
    assert_eq!(sent.typed(), shells, "nothing is offered");
    f.ask(s, "disk space");
    f.model_says(s, suggests("df -h"));
    press(&mut f, &mut scene, ENTER, run);
    assert_eq!(sent.typed(), "df -h\r");
}

#[test]
fn what_cannot_be_undone_asks_and_keys_never_answer_it() {
    let (mut f, s) = with_ai("ai-danger");
    let mut sent = f.listen(s);
    f.ask(s, "free space");
    f.model_says(s, suggests("rm -rf /srv"));
    f.run(s);
    f.send(vec![Message::Ai(AiMessage::RunKey)]);
    f.send(vec![Message::Ai(AiMessage::RunKey)]);
    assert!(matches!(f.step(s), StepState::Confirm(w) if w.starts_with("Run on web?")));
    assert_eq!(sent.typed(), "");
    // Esc takes it back and leaves the step where it was.
    f.key(ESC, plain());
    assert!(f.answer(s).step().is_some_and(|s| s.waits));
    assert_eq!(f.step(s), &StepState::Ready);
    f.run(s);
    let block = f.answer(s).block;
    f.send(vec![Message::Ai(AiMessage::RunAnyway(s, block))]);
    assert_eq!(sent.typed(), "rm -rf /srv\r");
}

#[test]
fn text_dragged_over_in_an_answer_is_what_copy_takes() {
    let Some(mut canvas) = Canvas::new() else {
        return;
    };
    let (mut f, s) = with_ai("ai-pick");
    f.ask(s, "free space");
    f.model_says(s, suggests("df -h"));
    let mut scene = canvas.scene(WINDOW);
    // Laid out twice: the block's height is known after the first.
    f.pointer(
        &mut scene,
        Mouse::CursorMoved {
            position: Point::ORIGIN,
        },
        Point::ORIGIN,
    );
    // From the bottom up: a press on the question above the answer folds
    // the conversation.
    let start = (0..120)
        .rev()
        .map(|y| Point::new(36.0, y as f32 * 6.0))
        .find(|p| {
            f.drag(&mut scene, *p, *p + iced::Vector::new(300.0, 0.0));
            f.talk(s).picked().is_some()
        });
    assert!(start.is_some(), "nothing in the answer was selected");
    let text = f.session(s).selected().expect("selected");
    assert!("Try this.".contains(text.trim()), "{text}");
    // A press elsewhere lets go of it.
    f.click(&mut scene, Point::new(400.0, WINDOW.height - 40.0));
    assert_eq!(f.talk(s).picked(), None);
}

#[test]
fn a_production_host_asks_before_every_command() {
    let (mut f, s) = with_ai("ai-production");
    f.app.safe.hosts[0].group = Some("Production".into());
    let mut sent = f.listen(s);
    f.ask(s, "disk space");
    f.model_says(s, suggests("df -h"));
    f.run(s);
    assert!(matches!(f.step(s), StepState::Confirm(_)));
    assert_eq!(sent.typed(), "");
}

#[test]
fn nothing_runs_into_a_program_or_what_is_typed() {
    let (mut f, s) = with_ai("ai-busy");
    let mut sent = f.listen(s);
    f.ask(s, "disk space");
    f.model_says(s, suggests("df -h"));
    f.prints(s, "half a comm");
    f.run(s);
    f.prints(s, "\x1b[?1049h");
    f.run(s);
    f.prints(s, "\x1b[?1049l");
    f.prints(s, "\r\n\x1b]133;C\x07");
    f.run(s);
    assert_eq!(sent.typed(), "");
    assert_eq!(f.step(s), &StepState::Ready);
}

/// T11 to T14: each step is run by a press, read by itself, and followed
/// by the next, until an answer gives none.
#[test]
fn a_problem_is_worked_on_step_by_step_until_it_is_solved() {
    let (mut f, s) = with_ai("ai-loop");
    let mut sent = f.listen(s);
    f.ask(s, "why is the site down?");
    f.model_says(s, suggests("systemctl status api"));
    f.run(s);
    assert_eq!(sent.typed(), "systemctl status api\r");
    f.runs(s, "systemctl status api", "failed, code 1\r\n", 3);
    assert!(f.talk(s).hint.is_none(), "it is being looked into already");
    assert_eq!(f.answer(s).task.kind, TaskKind::Next);
    let shown = f.sent_for(s);
    assert!(shown.contains("why is the site down?") && shown.contains("failed, code 1"));
    assert_eq!(sent.typed(), "", "nothing runs by itself");
    f.model_says(s, suggests("journalctl -u api"));
    assert!(f.answer(s).step().is_some_and(|s| s.waits));
    f.run(s);
    f.runs(s, "journalctl -u api", "port in use\r\n", 0);
    f.model_says(s, says("Port 8080 is taken."));
    // It rests now: one's own command sends nothing.
    f.runs(s, "uptime", "up 3 days\r\n", 0);
    assert!(!f.talk(s).working());
    assert_eq!(f.talk(s).chats.len(), 1);
    assert_eq!(f.talk(s).chats[0].said.len(), 3);
    // Nor is one stopped by hand read.
    f.ask(s, "watch it");
    f.model_says(s, suggests("ping web"));
    f.run(s);
    f.runs(s, "ping web", "^C", 130);
    assert!(!f.talk(s).working());
}

#[test]
fn a_cloud_model_is_shown_a_steps_output_once_before_it_goes() {
    let (mut f, s) = with_cloud("ai-loop-cloud");
    let _sent = f.listen(s);
    f.ask(s, "why?");
    f.on_answer(s, OnAnswer::Send);
    f.model_says(s, suggests("df -h"));
    f.run(s);
    f.runs(s, "df -h", "78G\r\n", 0);
    assert!(f.answer(s).previewing(), "output is a new kind of text");
    f.on_answer(s, OnAnswer::Send);
    f.model_says(s, suggests("df -i"));
    f.run(s);
    f.runs(s, "df -i", "9%\r\n", 0);
    assert!(f.answer(s).work().is_some(), "agreed to once");
}

#[test]
fn a_new_conversation_sends_nothing_of_the_last_and_stops_it() {
    let Some(mut canvas) = Canvas::new() else {
        return;
    };
    let mut scene = canvas.scene(WINDOW);
    let (mut f, s) = with_ai("ai-anew");
    f.runs(s, "cat plan", "old plan\r\n", 0);
    f.ask(s, "first?");
    press(
        &mut f,
        &mut scene,
        Key::Character("i".into()),
        held("New conversation with AI"),
    );
    assert!(f.talk(s).asking() && !f.talk(s).working());
    f.types_question(s, "second?");
    f.on_question(s, OnQuestion::Ask);
    let shown = f.sent_for(s);
    assert!(shown.contains("second?"));
    assert!(
        !shown.contains("first?") && !shown.contains("old plan"),
        "{shown}"
    );
}

#[test]
fn what_ai_sees_is_listed_and_can_be_taken_out() {
    let (mut f, s) = with_ai("ai-sees");
    f.runs(s, "cat plan", "old plan\r\n", 0);
    f.send(vec![Message::Ai(AiMessage::AskHere(s))]);
    f.on_question(s, OnQuestion::List);
    let all = f.talk(s).talk.entries(usize::MAX);
    assert_eq!(all.len(), 1);
    f.on_question(s, OnQuestion::TakeOut(all[0].id));
    f.types_question(s, "why?");
    f.on_question(s, OnQuestion::Ask);
    assert!(!f.sent_for(s).contains("old plan"));
}

/// T9 and T10: the last conversation on a host is offered at the first
/// prompt of the next session there, and sends nothing until a question.
#[test]
fn the_last_conversation_on_a_host_goes_on_in_the_next_session() {
    let (mut f, s) = with_ai("ai-kept");
    let _sent = f.listen(s);
    f.ask(s, "why is it down?");
    f.model_says(s, suggests("df -h"));
    f.run(s);
    f.runs(s, "df -h", "78G full\r\n", 0);
    f.model_says(s, says("The disk is full."));
    let host = f.session(s).host.expect("host");
    assert!(f.app.safe.talk(host, tero_core::history::now()).is_some());

    let next = live_on(&mut f, host);
    f.prints(next, PROMPT);
    let hint = f.talk(next).hint.as_ref().expect("an offer");
    assert!(matches!(&hint.offers, Offer::GoOn { what, .. } if what == "why is it down?"));
    f.send(vec![Message::Ai(AiMessage::GoOn(next))]);
    assert!(f.talk(next).asking() && !f.talk(next).working());
    f.types_question(next, "and now?");
    f.on_question(next, OnQuestion::Ask);
    let shown = f.sent_for(next);
    assert!(shown.contains("why is it down?") && shown.contains("78G full"));

    // Not taken, it goes with the first command and isn't offered again.
    let third = live_on(&mut f, host);
    f.prints(third, PROMPT);
    assert!(f.talk(third).hint.is_some());
    f.runs(third, "ls", "a\r\n", 0);
    assert!(f.talk(third).hint.is_none());
    f.ask(third, "what is here?");
    assert!(!f.sent_for(third).contains("78G full"));
}

#[test]
fn what_was_kept_goes_with_the_setting_and_with_a_new_conversation() {
    let kept = |f: &Fixture| f.app.safe.ai_talks.len();
    let (mut f, s) = with_ai("ai-forget");
    f.ask(s, "why?");
    assert_eq!(kept(&f), 0, "nothing was answered yet");
    f.model_says(s, says("Because."));
    assert_eq!(kept(&f), 1);
    f.send(vec![Message::Ai(AiMessage::Anew(s))]);
    assert_eq!(kept(&f), 0);
    f.types_question(s, "and?");
    f.on_question(s, OnQuestion::Ask);
    f.model_says(s, says("So."));
    assert_eq!(kept(&f), 1);
    f.send(vec![Message::Settings(
        crate::screen::settings::Message::Remember(false),
    )]);
    assert_eq!(kept(&f), 0);
    f.ask(s, "again?");
    f.model_says(s, says("No."));
    assert_eq!(kept(&f), 0);
}

#[test]
fn a_press_on_the_question_folds_the_conversation_and_finding_opens_it() {
    let Some(mut canvas) = Canvas::new() else {
        return;
    };
    let mut scene = canvas.scene(WINDOW);
    let (mut f, s) = with_ai("ai-fold");
    f.ask(s, "why?");
    f.model_says(s, suggests("df -h"));
    let block = f.answer(s).block;
    let fold = vec![Message::Ai(AiMessage::Answer(s, block, OnAnswer::Fold))];
    f.send(fold.clone());
    assert!(f.talk(s).chats[0].folded);
    assert!(
        !f.answer(s).step().expect("a step").waits,
        "the prompt is free"
    );
    assert_eq!(press(&mut f, &mut scene, ESC, plain()), Some(s));
    f.send(vec![Message::Session(
        s,
        crate::session::Message::Find(crate::session::Find::Open),
    )]);
    assert!(!f.talk(s).chats[0].folded);
}

#[test]
fn edit_types_the_command_without_running_it() {
    let (mut f, s) = with_ai("ai-edit");
    let mut sent = f.listen(s);
    f.ask(s, "disk space");
    f.model_says(s, suggests("df -h\r"));
    f.on_answer(s, OnAnswer::Edit);
    assert_eq!(sent.typed(), "df -h");
}

#[test]
fn a_failed_command_offers_a_fix_and_the_request_is_noted_without_its_text() {
    let (mut f, s) = with_ai("ai-fix");
    f.runs(s, "ls", "a b\r\n", 0);
    assert!(f.talk(s).hint.is_none(), "it went well");
    f.runs(s, "ls nope", "ls: nope: No such file\r\n", 2);
    assert!(f.talk(s).hint.is_some());
    f.send(vec![Message::Ai(AiMessage::RunKey)]);
    assert!(f.talk(s).hint.is_none(), "the answer took its place");
    assert_eq!(f.answer(s).task.kind, TaskKind::Fix);
    let shown = tero_ai::prompt::shown(&f.answer(s).task);
    assert!(shown.contains("ls nope") && shown.contains("No such file"));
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
fn the_next_command_takes_the_offer_away() {
    let (mut f, s) = with_ai("ai-hint-gone");
    f.runs(s, "ls nope", "ls: nope: No such file\r\n", 2);
    let block = f.talk(s).hint.as_ref().expect("offered").block;
    f.prints(s, "ls\r\n\x1b]133;C\x07");
    assert!(f.talk(s).hint.is_none());
    assert!(!f.session(s).terminal.has_block(block));
}

#[test]
fn escape_stops_the_model_and_gives_the_question_back() {
    let Some(mut canvas) = Canvas::new() else {
        return;
    };
    let mut scene = canvas.scene(WINDOW);
    let (mut f, s) = with_ai("ai-esc");
    f.ask(s, "disk space");
    press(&mut f, &mut scene, ESC, plain());
    let ask = f.talk(s).ask.as_ref().expect("its question again");
    assert_eq!(ask.text(), "disk space");
    assert_eq!(
        f.app.safe.ai_requests[0].outcome,
        tero_ai::audit::Outcome::Cancelled
    );
    // With an answer Esc sets its step aside, and then is the shell's.
    f.on_question(s, OnQuestion::Ask);
    f.model_says(s, suggests("df -h"));
    assert_eq!(press(&mut f, &mut scene, ESC, plain()), None);
    assert!(!f.answer(s).step().expect("a step").waits);
    assert_eq!(press(&mut f, &mut scene, ESC, plain()), Some(s));
}

#[test]
fn once_something_is_typed_the_keys_are_the_shells() {
    let Some(mut canvas) = Canvas::new() else {
        return;
    };
    let mut scene = canvas.scene(WINDOW);
    let (mut f, s) = with_ai("ai-held");
    f.ask(s, "disk space");
    f.model_says(s, suggests("df -h"));
    press(&mut f, &mut scene, Key::Character("l".into()), plain());
    assert_eq!(press(&mut f, &mut scene, ESC, plain()), Some(s));
    assert!(
        f.answer(s).step().is_some_and(|s| !s.waits),
        "the answer stays to read, its step under it"
    );
}

#[test]
fn a_follow_up_carries_all_that_happened_in_the_session() {
    let (mut f, s) = with_ai("ai-follow-up");
    f.runs(s, "df -h /", "/ 100%\r\n", 0);
    f.ask(s, "disk space");
    f.model_says(s, suggests("du -sh"));
    let _ = f.listen(s);
    f.run(s);
    f.runs(s, "du -sh", "78G full\r\n", 0);
    f.model_says(s, says("It is full."));
    // More than the terminal itself remembers.
    for i in 0..9 {
        f.runs(s, &format!("ls {i}"), "a b\r\n", 0);
    }
    f.ask(s, "and now?");
    let shown = tero_ai::prompt::shown(&f.answer(s).task);
    let mut at = 0;
    for part in [
        "/ 100%",
        "disk space",
        "Try this.",
        "Your command was run",
        "78G full",
        "The person ran a command",
        "ls 0",
        "ls 8",
        "and now?",
    ] {
        at += shown[at..]
            .find(part)
            .unwrap_or_else(|| panic!("{part} in {shown}"));
    }
    // Another session knows nothing of it.
    let host = f.app.safe.hosts[0].id;
    let other = live_on(&mut f, host);
    f.ask(other, "and here?");
    let shown = tero_ai::prompt::shown(&f.answer(other).task);
    assert!(!shown.contains("78G") && shown.contains("and here?"));
}

#[test]
fn a_command_for_another_host_runs_there() {
    let (mut f, s) = with_ai("ai-other-host");
    let db = tero_core::Host::new("db-1", "10.0.0.2", "deploy");
    let id = db.id;
    f.app.safe.hosts.push(db);
    let on = live_on(&mut f, id);

    let (mut here, mut there) = (f.listen(s), f.listen(on));
    f.ask(s, "is db-1 up?");
    assert_eq!(f.answer(s).task.host.named, ["db-1"]);
    f.model_says(s, suggests_on(Some("db-1"), "uptime"));
    f.run(s);
    assert_eq!(
        (here.typed(), there.typed()),
        ("".into(), "uptime\r".into())
    );
    f.runs(on, "uptime", "up 9 days\r\n", 0);
    assert!(f.talk(s).working(), "its output is read here");
    f.model_says(s, says("It is up."));
    f.ask(s, "so?");
    let shown = tero_ai::prompt::shown(&f.answer(s).task);
    assert!(shown.contains("Your command was run on db-1"), "{shown}");
    assert!(shown.contains("up 9 days"));
}

#[test]
fn what_a_never_send_host_printed_is_not_remembered_elsewhere() {
    let (mut f, s) = with_ai("ai-never-elsewhere");
    let db = tero_core::Host::new("db-1", "10.0.0.2", "deploy");
    let id = db.id;
    f.app.safe.hosts.push(db);
    let on = live_on(&mut f, id);
    let (_here, _there) = (f.listen(s), f.listen(on));
    f.ask(s, "is db-1 up?");
    f.model_says(s, suggests_on(Some("db-1"), "uptime"));
    f.run(s);
    f.app.safe.hosts.iter_mut().for_each(|h| {
        if h.id == id {
            h.ai = tero_ai::AiPolicy::NeverSend;
        }
    });
    f.runs(on, "uptime", "up 9 days\r\n", 0);
    assert!(!f.talk(s).working(), "nor does it go by itself");
    f.ask(s, "so?");
    let shown = tero_ai::prompt::shown(&f.answer(s).task);
    assert!(!shown.contains("up 9 days"), "{shown}");
}

#[test]
fn a_host_is_named_only_by_its_whole_name() {
    let (mut f, _) = with_ai("ai-named");
    let db = tero_core::Host::new("db-1", "10.0.0.2", "deploy");
    f.app.safe.hosts.push(db);
    for (words, named) in [
        ("is DB-1 up?", true),
        ("restart db-1.", true),
        ("is db-10 up?", false),
        ("look at db-1.old", false),
        ("my-db-1", false),
    ] {
        assert_eq!(f.app.named(words, None).len() == 1, named, "{words}");
    }
}

#[test]
fn a_host_set_to_never_send_stops_at_once_and_sends_nothing_after() {
    let (mut f, s) = with_ai("ai-never");
    f.ask(s, "disk space");
    f.app.safe.hosts[0].ai = tero_ai::AiPolicy::NeverSend;
    f.app.restyle_terminals();
    assert!(f.talk(s).chats.is_empty(), "its answer closes");
    assert_eq!(f.app.session_cx().ai_use(f.session(s)), Use::Never);
    f.runs(s, "ls nope", "No such file\r\n", 2);
    assert!(f.talk(s).hint.is_none(), "its output is not kept");
    // Asking says why it can't, and does nothing.
    f.ask(s, "why?");
    assert!(f.talk(s).asking());
    f.send(vec![
        Message::Session(s, crate::session::Message::SelectAll),
        Message::Ai(AiMessage::Selected(s, TaskKind::Explain)),
    ]);
    assert!(f.talk(s).chats.is_empty());
    assert!(f.app.safe.ai_requests.is_empty());
}

#[test]
fn a_session_that_ends_stops_its_answer() {
    let (mut f, s) = with_ai("ai-ended");
    f.ask(s, "disk space");
    f.send(vec![Message::Session(
        s,
        crate::session::Message::Shell(
            0,
            tero_core::shell::ShellEvent::Ended(tero_core::shell::Ending::Exited(0)),
        ),
    )]);
    assert!(!f.talk(s).working() && !f.talk(s).asking());
    assert_eq!(f.app.safe.ai_requests.len(), 1);
}

#[test]
fn how_to_ask_is_shown_once_and_only_when_a_model_is_ready() {
    let (mut f, s) = with_ai("ai-introduced");
    f.app.settings.ai.introduced = false;
    f.app.ai.status = None;
    f.prints(s, "\r\n");
    f.prints(s, PROMPT);
    assert!(f.talk(s).hint.is_none(), "no model is known to be ready");
    f.app.ai.status = Some(Availability::Ready);
    f.prints(s, "\r\n");
    f.prints(s, PROMPT);
    assert!(matches!(&f.talk(s).hint, Some(h) if h.offers == Offer::HowToAsk));
    f.prints(s, "ls\r\n\x1b]133;C\x07");
    f.prints(s, PROMPT);
    assert!(f.talk(s).hint.is_none());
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
        Fake::answering("It lists files.").kind(ProviderKind::Anthropic),
    ));
    (f, s)
}

#[test]
fn a_cloud_request_is_shown_first_and_sent_once_agreed() {
    let Some(mut canvas) = Canvas::new() else {
        return;
    };
    let mut scene = canvas.scene(WINDOW);
    let (mut f, s) = with_cloud("ai-preview");
    f.ask(s, "disk space");
    assert!(f.answer(s).previewing(), "not sent yet");
    // The Return that asked is not also the one that sends.
    assert_eq!(press(&mut f, &mut scene, ENTER, plain()), None);
    assert!(f.answer(s).previewing());
    // Esc goes back to the words, and nothing was sent.
    press(&mut f, &mut scene, ESC, plain());
    assert!(f.talk(s).asking());
    assert!(f.app.safe.ai_requests.is_empty());
    f.on_question(s, OnQuestion::Ask);
    std::thread::sleep(crate::assist::READ_FIRST);
    press(&mut f, &mut scene, ENTER, plain());
    f.model_says(s, AiEvent::Failed(AiError::Refused));
    let noted = &f.app.safe.ai_requests;
    assert_eq!(noted[0].provider, ProviderKind::Anthropic);
    // Once for each kind of thing that goes.
    f.ask(s, "free space");
    assert!(f.answer(s).work().is_some());
    f.model_says(s, AiEvent::Failed(AiError::Refused));
    f.runs(s, "ls nope", "No such file\r\n", 2);
    f.send(vec![Message::Ai(AiMessage::FixFailed(s))]);
    assert!(f.answer(s).previewing(), "a command's output is new");
}

#[test]
fn an_explanation_from_the_cloud_shows_the_masked_text() {
    let (mut f, s) = with_cloud("ai-preview-text");
    f.prints(s, "DB_PASSWORD=hunter2hunter2\r\n");
    f.send(vec![
        Message::Session(s, crate::session::Message::SelectAll),
        Message::Ai(AiMessage::Selected(s, TaskKind::Explain)),
    ]);
    let Stage::Preview { sends, .. } = &f.answer(s).stage else {
        panic!("a preview")
    };
    assert!(sends.text.contains("DB_PASSWORD=‹secret›"), "{sends:?}");
    assert!(!sends.text.contains("hunter2"));
    f.on_answer(s, OnAnswer::Stop);
    assert!(f.talk(s).chats.is_empty());
    assert!(f.app.safe.ai_requests.is_empty());
}

#[test]
fn with_the_preview_switched_off_it_is_sent_at_once() {
    let (mut f, s) = with_cloud("ai-no-preview");
    f.send(vec![Message::Settings(Pref::PreviewCloud(false))]);
    assert!(f.app.ai.model.is_some(), "the same model");
    f.ask(s, "disk space");
    assert!(f.answer(s).work().is_some());
}

/// An answer from this computer doesn't agree to sending the same text
/// to a service chosen after it.
#[test]
fn choosing_another_provider_asks_again_and_forgets_the_last() {
    let (mut f, s) = with_ai("ai-switch");
    f.runs(s, "ls nope", "No such file\r\n", 2);
    f.send(vec![Message::Ai(AiMessage::FixFailed(s))]);
    assert_eq!(f.answer(s).source, "On this Mac");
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
    f.on_answer(s, OnAnswer::Retry);
    assert!(f.answer(s).previewing());
    // And a preview for one is not a preview for the next.
    f.send(vec![Message::Settings(Pref::Provider(
        ProviderKind::LocalServer,
    ))]);
    assert!(f.talk(s).newest().is_none());
}

#[test]
fn a_model_that_is_not_ready_says_so_in_place_and_nothing_goes() {
    let (mut f, s) = with_cloud("ai-not-set-up");
    f.runs(s, "ls nope", "No such file\r\n", 2);
    f.send(vec![Message::Ai(AiMessage::FixFailed(s))]);
    let (round, block) = (f.app.ai.round(), f.answer(s).block);
    f.send(vec![Message::Ai(AiMessage::Checked(
        round,
        Availability::Unavailable(Unready::NotSetUp),
        super::ai::Then::Preview(s, block),
    ))]);
    assert!(matches!(
        f.answer(s).stage,
        Stage::Failed(AiError::Unavailable)
    ));
    // Asking keeps the words and sends none.
    f.ask(s, "disk space");
    assert!(f.talk(s).asking());
    f.on_question(s, OnQuestion::Settings);
    assert!(f.app.settings_open());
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
fn an_open_question_notices_when_the_systems_model_is_ready() {
    let (mut f, s) = with_ai("ai-not-ready");
    f.app.ai.status = Some(Availability::Unavailable(Unready::Preparing));
    assert!(!f.app.awaits_model(), "nothing on screen waits for it");
    f.send(vec![Message::Ai(AiMessage::AskHere(s))]);
    assert!(f.app.awaits_model());
    let round = f.app.ai.round();
    f.send(vec![Message::Ai(AiMessage::Checked(
        round,
        Availability::Ready,
        super::ai::Then::Show,
    ))]);
    assert!(f.talk(s).asking() && !f.app.awaits_model());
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
    f.runs(s, "ls nope", "No such file\r\n", 2);
    f.send(vec![Message::Ai(AiMessage::Ask)]);
    assert!(!f.talk(s).asking() && f.talk(s).hint.is_none());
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

mod reconnecting {
    use super::*;
    use crate::app::AwayMessage;
    use crate::session::{Message as SessionMessage, Phase, Status};
    use tero_core::Lost;
    use tero_core::reconnect::Stop;
    use tero_core::shell::{Ending, ShellEvent};

    /// A live session on a saved host that has signed in once.
    fn signed_in(name: &str, reconnect: Option<bool>) -> (Fixture, SessionId) {
        let mut f = fixture(name);
        let mut host = tero_core::Host::new("web", "10.0.0.1", "deploy");
        host.reconnect = reconnect;
        let id = host.id;
        f.app.safe.hosts.push(host);
        let s = live_on(&mut f, id);
        if let Some(x) = f.app.session_mut(s) {
            x.signed_in = true;
        }
        (f, s)
    }

    fn ends(f: &mut Fixture, s: SessionId, generation: u32, how: Ending) {
        f.send(vec![Message::Session(
            s,
            SessionMessage::Shell(generation, ShellEvent::Ended(how)),
        )]);
    }

    fn status(f: &Fixture, s: SessionId) -> &Status {
        &f.app
            .sessions
            .iter()
            .find(|x| x.id == s)
            .expect("session")
            .status
    }

    #[test]
    fn a_lost_connection_waits_its_turn_keeps_its_terminal_and_stops_when_told() {
        let (mut f, s) = signed_in("reconnect-lost", None);
        f.prints(s, "build finished\r\n");
        ends(&mut f, s, 0, Ending::Lost(Lost::NoAnswer));
        assert!(
            matches!(status(&f, s), Status::Away(a) if matches!(a.now, Phase::Waiting(_))),
            "{:?}",
            status(&f, s)
        );
        let x = f.app.sessions.iter().find(|x| x.id == s).expect("session");
        assert!(x.terminal.screen_text().contains("build finished"));
        assert!(!x.takes_keys(), "a terminal that is away takes no typing");
        f.send(vec![Message::Away(AwayMessage::Stop(s))]);
        assert!(matches!(
            status(&f, s),
            Status::Away(a) if a.now == Phase::Stopped(Stop::ByYou)
        ));
    }

    #[test]
    fn only_a_lost_connection_of_a_host_that_allows_it_is_tried_again() {
        let (mut f, s) = signed_in("reconnect-exit", None);
        ends(&mut f, s, 0, Ending::Exited(0));
        assert_eq!(status(&f, s), &Status::Closed(Ending::Exited(0)));

        let (mut f, s) = signed_in("reconnect-off", Some(false));
        ends(&mut f, s, 0, Ending::Lost(Lost::NoAnswer));
        assert!(matches!(status(&f, s), Status::Closed(_)));

        let (mut f, s) = signed_in("reconnect-setting-off", None);
        f.app.settings.terminal.reconnect = false;
        ends(&mut f, s, 0, Ending::Lost(Lost::NoAnswer));
        assert!(matches!(status(&f, s), Status::Closed(_)));

        // A host's own "on" wins over Settings' "off".
        let (mut f, s) = signed_in("reconnect-host-on", Some(true));
        f.app.settings.terminal.reconnect = false;
        ends(&mut f, s, 0, Ending::Lost(Lost::NoAnswer));
        assert!(matches!(status(&f, s), Status::Away(_)));
    }

    #[test]
    fn a_session_that_never_signed_in_is_not_tried_again() {
        let (mut f, s) = signed_in("reconnect-first", None);
        if let Some(x) = f.app.session_mut(s) {
            x.signed_in = false;
        }
        ends(&mut f, s, 0, Ending::Lost(Lost::NoAnswer));
        assert!(matches!(status(&f, s), Status::Closed(_)));
    }

    #[test]
    fn an_old_connection_is_not_heard_once_a_new_one_is_live() {
        let (mut f, s) = signed_in("reconnect-old", None);
        if let Some(x) = f.app.session_mut(s) {
            x.generation = 2;
        }
        f.send(vec![Message::Session(
            s,
            SessionMessage::Shell(1, ShellEvent::Output(b"stale output".to_vec())),
        )]);
        ends(&mut f, s, 1, Ending::Lost(Lost::NoAnswer));
        assert_eq!(status(&f, s), &Status::Connected);
        let x = f.app.sessions.iter().find(|x| x.id == s).expect("session");
        assert!(!x.terminal.screen_text().contains("stale output"));
    }
}

mod watching {
    use super::*;
    use crate::session::Message as SessionMessage;
    use tero_core::shell::ShellEvent;
    use tero_ui::components::Activity;

    fn prints(f: &mut Fixture, s: SessionId, text: &str) {
        f.send(vec![Message::Session(
            s,
            SessionMessage::Shell(0, ShellEvent::Output(text.as_bytes().to_vec())),
        )]);
    }

    fn mark(f: &Fixture, s: SessionId) -> Option<Activity> {
        let x = f.app.sessions.iter().find(|x| x.id == s).expect("session");
        x.marks.shown(x.terminal.running().map(|_| None))
    }

    /// Two live tabs: the first out of sight behind the second.
    fn two_tabs(name: &str) -> (Fixture, (TabId, SessionId), (TabId, SessionId)) {
        let mut f = fixture(name);
        let a = f.tab();
        let b = f.tab();
        for s in [a.1, b.1] {
            if let Some(x) = f.app.session_mut(s) {
                x.status = crate::session::Status::Connected;
                x.terminal.watch(true);
            }
        }
        f.send(vec![Message::SelectTab(b.0)]);
        (f, a, b)
    }

    const PROMPT: &str = "\x1b]133;A\x07web$ \x1b]133;B\x07";

    #[test]
    fn what_happens_behind_another_tab_is_marked_until_it_is_looked_at() {
        let (mut f, (tab_a, a), (_, b)) = two_tabs("watch-tabs");
        prints(&mut f, a, "12:01 GET /health 200\r\n");
        assert_eq!(mark(&f, a), Some(Activity::NewOutput));
        // The tab in front is never marked.
        prints(&mut f, b, "hello\r\n");
        assert_eq!(mark(&f, b), None);
        prints(&mut f, a, &format!("{PROMPT}make\r\n\x1b]133;C\x07"));
        prints(&mut f, a, "error\r\n\x1b]133;D;2\x07");
        assert_eq!(mark(&f, a), Some(Activity::Failed(2)));
        prints(&mut f, a, "\x07");
        assert_eq!(mark(&f, a), Some(Activity::Failed(2)));
        f.send(vec![Message::SelectTab(tab_a)]);
        assert_eq!(mark(&f, a), None);
    }

    #[test]
    fn behind_another_app_even_the_tab_in_front_is_out_of_sight() {
        let (mut f, _, (_, b)) = two_tabs("watch-focus");
        f.send(vec![Message::WindowFocus(false)]);
        prints(
            &mut f,
            b,
            &format!("{PROMPT}make\r\n\x1b]133;C\x07done\r\n\x1b]133;D;0\x07"),
        );
        assert_eq!(mark(&f, b), Some(Activity::Done));
        f.send(vec![Message::WindowFocus(true)]);
        assert_eq!(mark(&f, b), None);
    }

    #[test]
    fn a_running_command_is_a_ring_and_a_quiet_question_waits_for_you() {
        let (mut f, _, (_, b)) = two_tabs("watch-asks");
        f.send(vec![Message::WindowFocus(false)]);
        prints(
            &mut f,
            b,
            &format!("{PROMPT}sudo apt upgrade\r\n\x1b]133;C\x07"),
        );
        prints(&mut f, b, "Do you want to continue? [Y/n] ");
        // Not yet quiet for long enough.
        f.send(vec![Message::Quiet]);
        assert_eq!(mark(&f, b), Some(Activity::NewOutput));
        if let Some(x) = f.app.session_mut(b) {
            x.last_output -= crate::activity::QUIET;
            x.marks.seen();
        }
        assert_eq!(mark(&f, b), Some(Activity::Running(None)));
        f.send(vec![Message::Quiet]);
        assert_eq!(mark(&f, b), Some(Activity::Waiting));
        // Output moving on: no longer waiting.
        prints(&mut f, b, "y\r\nUnpacking…\r\n");
        assert_eq!(mark(&f, b), Some(Activity::NewOutput));
    }

    /// Whether session `s` raised a notification just now: its pace
    /// then holds back the next.
    fn notified(f: &mut Fixture, s: SessionId) -> bool {
        let x = f.app.session_mut(s).expect("session");
        !x.notify_gate
            .clone()
            .pass(crate::notify::Kind::Waiting, std::time::Instant::now())
    }

    fn long_command(f: &mut Fixture, s: SessionId) {
        prints(f, s, &format!("{PROMPT}make build\r\n\x1b]133;C\x07"));
        if let Some(x) = f.app.session_mut(s) {
            x.command_started = x
                .command_started
                .map(|t| t - crate::notify::LONG - std::time::Duration::from_secs(1));
        }
        prints(f, s, "done\r\n\x1b]133;D;0\x07");
    }

    #[test]
    fn a_long_command_behind_another_tab_raises_a_notification() {
        let (mut f, (_, a), (_, b)) = two_tabs("notify-long");
        long_command(&mut f, a);
        assert!(notified(&mut f, a));
        // The tab in front, with Tero in front, never does.
        long_command(&mut f, b);
        assert!(!notified(&mut f, b));
    }

    #[test]
    fn a_short_command_or_a_kind_turned_off_raises_none() {
        let (mut f, (_, a), _) = two_tabs("notify-off");
        prints(
            &mut f,
            a,
            &format!("{PROMPT}ls\r\n\x1b]133;C\x07a b\r\n\x1b]133;D;0\x07"),
        );
        assert!(!notified(&mut f, a));
        f.app.settings.notify.long_commands = false;
        long_command(&mut f, a);
        assert!(!notified(&mut f, a));
        // A program's own notification follows the bell's switch.
        prints(&mut f, a, "\x1b]9;Backup finished\x07");
        assert!(notified(&mut f, a));
    }

    mod copying {
        use super::*;
        use crate::app::CopyAnswer;
        use tero_core::model::CopyPolicy;

        /// "hello\nworld", as a program sends it.
        const COPY: &str = "\x1b]52;c;aGVsbG8Kd29ybGQ=\x07";

        fn asked(f: &Fixture, s: SessionId) -> Option<String> {
            f.app.sessions.iter().find(|x| x.id == s)?.copy_ask.clone()
        }

        fn toasts(f: &Fixture) -> Vec<String> {
            f.app.toasts.iter().map(|t| t.title.clone()).collect()
        }

        #[test]
        fn a_program_asks_and_the_answer_decides() {
            let (mut f, _, (_, b)) = two_tabs("copy-ask");
            prints(&mut f, b, COPY);
            assert_eq!(asked(&f, b).as_deref(), Some("hello\nworld"));
            // A newer request takes the place of the older.
            prints(&mut f, b, "\x1b]52;c;bmV3\x07");
            assert_eq!(asked(&f, b).as_deref(), Some("new"));
            f.send(vec![Message::CopyAnswer(b, CopyAnswer::Refuse)]);
            assert_eq!(asked(&f, b), None);
            assert!(toasts(&f).is_empty(), "nothing copied");
            prints(&mut f, b, COPY);
            f.send(vec![Message::CopyAnswer(b, CopyAnswer::Allow)]);
            assert_eq!(asked(&f, b), None);
            assert!(toasts(&f).iter().any(|t| t.starts_with("Copied from")));
        }

        #[test]
        fn the_question_goes_when_the_session_ends() {
            let (mut f, _, (_, b)) = two_tabs("copy-ends");
            prints(&mut f, b, COPY);
            f.send(vec![Message::Session(
                b,
                SessionMessage::Shell(
                    0,
                    ShellEvent::Ended(tero_core::shell::Ending::ChannelClosed),
                ),
            )]);
            assert_eq!(asked(&f, b), None);
        }

        #[test]
        fn more_than_a_megabyte_is_refused_with_a_word() {
            let (mut f, _, (_, b)) = two_tabs("copy-big");
            let big = format!(
                "\x1b]52;c;{}\x07",
                "QUFB".repeat(tero_term::COPY_MAX / 3 + 1)
            );
            prints(&mut f, b, &big);
            assert_eq!(asked(&f, b), None);
            assert_eq!(toasts(&f), ["Copy refused"]);
        }

        #[test]
        fn always_allow_sets_the_host_and_never_refuses_without_asking() {
            let mut f = fixture("copy-host");
            let host = tero_core::Host::new("web-1", "10.0.0.1", "deploy");
            let h = host.id;
            f.app.safe.hosts.push(host);
            let s = f.app.new_session(Some(h)).expect("session");
            if let Some(x) = f.app.session_mut(s) {
                x.status = crate::session::Status::Connected;
            }
            prints(&mut f, s, COPY);
            f.send(vec![Message::CopyAnswer(s, CopyAnswer::AlwaysAllow)]);
            assert_eq!(f.app.safe.host(h).map(|x| x.copy), Some(CopyPolicy::Allow));
            // Allowed: copied without a question.
            prints(&mut f, s, COPY);
            assert_eq!(asked(&f, s), None);
            assert_eq!(toasts(&f).len(), 2);
            if let Some(x) = f.app.safe.hosts.iter_mut().find(|x| x.id == h) {
                x.copy = CopyPolicy::Never;
            }
            prints(&mut f, s, COPY);
            assert_eq!(asked(&f, s), None);
            assert_eq!(toasts(&f).len(), 2, "refused without a word");
        }
    }

    mod links {
        use super::*;
        use tero_term::Target;

        /// A web address long enough to fill the terminal's first row.
        fn address() -> String {
            format!("https://tero.dev/{}", "a".repeat(400))
        }

        fn hovered(f: &Fixture, s: SessionId) -> Option<Target> {
            let x = f.app.sessions.iter().find(|x| x.id == s)?;
            x.link_hover.as_ref().map(|l| l.target.clone())
        }

        fn command(f: &mut Fixture, scene: &mut Scene<'_>, on: bool, at: Point) {
            let m = if on {
                Modifiers::COMMAND
            } else {
                Modifiers::empty()
            };
            let event = iced::Event::Keyboard(keyboard::Event::ModifiersChanged(m));
            let sent = scene.event(f.app.view(), event, at);
            f.send(sent);
        }

        /// The first point down the middle of the pane where ⌘ shows a
        /// link, moving the pointer there.
        fn over_link(f: &mut Fixture, scene: &mut Scene<'_>, s: SessionId) -> Option<Point> {
            let pane = f.bounds(scene, pane_mark(s));
            let mut y = pane.y;
            while y < pane.y + pane.height / 2.0 {
                let p = Point::new(pane.center_x(), y);
                f.pointer(scene, Mouse::CursorMoved { position: p }, p);
                if hovered(f, s).is_some() {
                    return Some(p);
                }
                y += tokens::space::XS;
            }
            None
        }

        #[test]
        fn command_held_over_a_link_names_it_and_letting_go_hides_it() {
            let Some(mut canvas) = Canvas::new() else {
                return;
            };
            let mut scene = canvas.scene(WINDOW);
            let (mut f, _, (_, b)) = two_tabs("link-hover");
            prints(&mut f, b, &address());
            let pane = f.bounds(&mut scene, pane_mark(b));
            // Without ⌘ the pointer only points.
            let p = pane.center();
            f.pointer(&mut scene, Mouse::CursorMoved { position: p }, p);
            assert_eq!(hovered(&f, b), None);
            command(&mut f, &mut scene, true, p);
            let on = over_link(&mut f, &mut scene, b).expect("a link under ⌘");
            assert_eq!(hovered(&f, b), Some(Target::Url(address())));
            command(&mut f, &mut scene, false, on);
            assert_eq!(hovered(&f, b), None, "letting go of ⌘ hides it");
        }

        #[test]
        fn the_menu_over_a_link_copies_it() {
            let Some(mut canvas) = Canvas::new() else {
                return;
            };
            let mut scene = canvas.scene(WINDOW);
            let (mut f, _, (_, b)) = two_tabs("link-menu");
            prints(&mut f, b, &address());
            command(&mut f, &mut scene, true, Point::ORIGIN);
            let on = over_link(&mut f, &mut scene, b).expect("a link");
            command(&mut f, &mut scene, false, on);
            f.pointer(&mut scene, Mouse::ButtonPressed(Button::Right), on);
            let menu_link = |f: &Fixture| {
                let x = f.app.sessions.iter().find(|x| x.id == b)?;
                x.menu_link.as_ref().map(|l| l.target.clone())
            };
            assert_eq!(menu_link(&f), Some(Target::Url(address())));
            f.send(vec![Message::CopyMenuLink(b)]);
            assert_eq!(menu_link(&f), None);
            assert!(f.app.toasts.iter().any(|t| t.title == "Copied"));
        }
    }
}

mod updating {
    use super::*;
    use crate::app::{Check, UpdateMessage};
    use semver::Version;
    use tero_core::updates::{Failure, Found};

    fn answer(f: &mut Fixture, quiet: bool, result: Result<Found, Failure>) {
        f.send(vec![Message::Update(UpdateMessage::Checked {
            quiet,
            result,
        })]);
    }

    fn found(v: &str) -> Result<Found, Failure> {
        Ok(Found {
            latest: Some(Version::parse(v).expect("version")),
            etag: Some("\"t\"".into()),
        })
    }

    fn news(f: &Fixture) -> usize {
        f.app
            .toasts
            .iter()
            .filter(|t| t.title.ends_with("is available"))
            .count()
    }

    #[test]
    fn a_newer_version_is_told_once_and_marks_the_gear() {
        let mut f = fixture("update-news");
        f.send(vec![Message::Update(UpdateMessage::Now)]);
        assert_eq!(f.app.update, Check::Checking { quiet: false });
        answer(&mut f, false, found("999.0.0"));
        assert_eq!(f.app.update, Check::Available(Version::new(999, 0, 0)));
        assert_eq!(news(&f), 1);
        assert!(f.app.toasts.iter().all(|t| t.action.is_some()), "it waits");
        assert_eq!(f.app.settings.updates.latest.as_deref(), Some("999.0.0"));
        // Closed, it doesn't come back for that version.
        let id = f.app.toasts[0].id;
        f.send(vec![Message::DismissToast(id)]);
        answer(&mut f, true, found("999.0.0"));
        assert_eq!(news(&f), 0);
        // A newer one brings it back.
        answer(&mut f, true, found("999.1.0"));
        assert_eq!(news(&f), 1);
    }

    #[test]
    fn the_running_version_is_up_to_date() {
        let mut f = fixture("update-same");
        answer(&mut f, false, found(crate::app::RUNNING));
        assert!(matches!(f.app.update, Check::UpToDate { .. }));
        assert_eq!(news(&f), 0);
        assert!(f.app.settings.updates.checked.is_some());
    }

    #[test]
    fn a_quiet_check_that_fails_says_nothing_and_an_asked_one_says_why() {
        let mut f = fixture("update-fail");
        f.app.update = Check::UpToDate { at: 5 };
        f.send(vec![Message::Update(UpdateMessage::Due)]);
        assert_eq!(f.app.update, Check::Checking { quiet: true });
        answer(&mut f, true, Err(Failure::Offline));
        assert_eq!(f.app.update, Check::UpToDate { at: 5 }, "as before");
        assert!(f.app.toasts.is_empty());
        f.send(vec![Message::Update(UpdateMessage::Now)]);
        answer(&mut f, false, Err(Failure::Wait));
        assert_eq!(f.app.update, Check::Failed(Failure::Wait));
    }

    #[test]
    fn no_quiet_check_when_off_or_not_yet_due() {
        let mut f = fixture("update-off");
        f.app.settings.updates.automatic = false;
        f.send(vec![Message::Update(UpdateMessage::Due)]);
        assert_eq!(f.app.update, Check::Never);
        f.app.settings.updates.automatic = true;
        f.app.settings.updates.checked = Some(tero_core::history::now());
        f.send(vec![Message::Update(UpdateMessage::Due)]);
        assert_eq!(f.app.update, Check::Never);
        // Asked, it checks whenever the last one was.
        f.send(vec![Message::Update(UpdateMessage::Now)]);
        assert_eq!(f.app.update, Check::Checking { quiet: false });
    }
}

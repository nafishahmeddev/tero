//! The first-run steps, each a [`Step`]: Welcome, Create your safe,
//! Bring your hosts, Make it yours, Ready. What they say and the rules
//! behind them: docs/research/onboarding.md. The app owns the state and
//! the rules (when a button is enabled, the strength of a password); these
//! only draw what they are given.
use super::firstrun::{Action, Scene, Stage, Step};
use super::setup::{choice_row, notice, segment_meter};
use super::typography;
use super::{Button, Size, TextField, check_maybe, list_card, scroll};
use crate::style::button::Class as Btn;
use crate::style::text::Class as TextClass;
use crate::{Element, Glyph, Icon, Tone, tokens};
use iced::alignment;
use iced::widget::{column, container, row, space};

/// The numbered steps.
pub const STEPS: [&str; 3] = ["Safe", "Hosts", "Look"];

/// Step 0: what Tero is, and the way in.
pub struct Welcome<M> {
    pub on_start: M,
}

impl<'a, M: Clone + 'a> From<Welcome<M>> for Step<'a, M> {
    fn from(w: Welcome<M>) -> Self {
        Step {
            scene: Scene::Welcome,
            steps: &STEPS,
            stage: Stage::Welcome,
            title: "Welcome to Tero",
            line: "Your servers, keys and snippets in one place, encrypted on this Mac.",
            features: vec![
                (Icon::Host, "Connect over SSH, split panes, work in tabs."),
                (
                    Icon::Safe,
                    "Everything is kept in a safe: an encrypted file you own.",
                ),
                (Icon::Files, "Move files with SFTP and forward ports."),
            ],
            shortcuts: Vec::new(),
            body: None,
            back: None,
            other: None,
            main: Action::new("Get started", Some(w.on_start)),
        }
    }
}

/// How strong a password reads: segments lit of four, their tone, and
/// the words beside them.
#[derive(Debug, Clone)]
pub struct Meter {
    pub lit: usize,
    pub tone: Tone,
    pub words: String,
}

/// Step 1: the safe's name and password, whether this Mac remembers it,
/// and the one thing to understand about it.
pub struct CreateSafe<'a, M> {
    pub name: &'a str,
    pub name_error: Option<&'a str>,
    pub password: &'a str,
    pub again: &'a str,
    /// The two passwords are shown as text.
    pub shown: bool,
    pub caps_lock: bool,
    pub meter: Meter,
    /// "Again" was typed and differs.
    pub mismatch: bool,
    pub remember: bool,
    pub understood: bool,
    /// Sealing the safe: everything waits.
    pub busy: bool,
    /// What went wrong making it (the disk, the keychain).
    pub error: Option<&'a str>,
    pub on_name: Box<dyn Fn(String) -> M + 'a>,
    pub on_password: Box<dyn Fn(String) -> M + 'a>,
    pub on_again: Box<dyn Fn(String) -> M + 'a>,
    pub on_show: Box<dyn Fn(bool) -> M + 'a>,
    pub on_remember: Box<dyn Fn(bool) -> M + 'a>,
    pub on_understood: Box<dyn Fn(bool) -> M + 'a>,
    pub on_back: M,
    /// `None` until every rule is met.
    pub on_create: Option<M>,
}

/// Field ids, to put the cursor in a field from code.
pub const NAME_FIELD: &str = "setup.name";
pub const PASSWORD_FIELD: &str = "setup.password";
pub const AGAIN_FIELD: &str = "setup.again";

impl<'a, M: Clone + 'a> From<CreateSafe<'a, M>> for Step<'a, M> {
    fn from(s: CreateSafe<'a, M>) -> Self {
        let live = !s.busy;
        let caps = s.caps_lock.then_some("Caps Lock is on");
        let mut name = TextField::new("Personal", s.name)
            .id(NAME_FIELD)
            .label("Name")
            .icon(Icon::Safe)
            .error(s.name_error);
        let mut password = TextField::new("12 characters at least", s.password)
            .id(PASSWORD_FIELD)
            .label("Password")
            .icon(Icon::Key)
            .reveal(s.shown, s.on_show)
            .note(caps);
        let mut again = TextField::new("Type it once more", s.again)
            .id(AGAIN_FIELD)
            .label("Password again")
            .icon(Icon::Key)
            .secure(!s.shown)
            .error(s.mismatch.then_some("The two don’t match"));
        if live {
            name = name.on_input(s.on_name);
            password = password.on_input(s.on_password);
            again = again.on_input(s.on_again);
            if let Some(m) = &s.on_create {
                again = again.on_submit(m.clone());
            }
        }
        let remember = column![
            check_maybe(
                "Remember on this Mac",
                s.remember,
                live.then_some(s.on_remember)
            ),
            container(typography::small(
                "This Mac’s keychain opens the safe, so you type the password only elsewhere."
            ))
            .padding(iced::Padding::ZERO.left(tokens::control::CHECK_INDENT)),
        ]
        .spacing(tokens::form::LABEL_GAP);
        let warning = notice(
            Tone::Warning,
            Icon::Warning,
            "Tero can’t recover a forgotten password. Keep it somewhere safe.",
            Some(check_maybe(
                "I understand",
                s.understood,
                live.then_some(s.on_understood),
            )),
        );
        let mut body = column![
            name,
            column![
                password,
                segment_meter(s.meter.lit, 4, s.meter.tone, s.meter.words)
            ]
            .spacing(tokens::form::LABEL_GAP),
            again,
            remember,
            warning,
        ]
        .spacing(tokens::form::FIELD_GAP);
        if let Some(e) = s.error {
            body = body.push(notice(Tone::Danger, Icon::Error, e, None));
        }
        let name = if s.name.trim().is_empty() {
            "Personal".to_string()
        } else {
            s.name.trim().to_string()
        };
        Step {
            scene: Scene::Safe { name },
            steps: &STEPS,
            stage: Stage::At(0),
            title: "Create your safe",
            line: "A safe is an encrypted file that holds your hosts, keys and snippets.",
            features: Vec::new(),
            shortcuts: Vec::new(),
            body: Some(body.into()),
            back: live.then_some(s.on_back),
            other: None,
            main: if s.busy {
                Action::new("Creating…", None).busy(true)
            } else {
                Action::new("Create safe", s.on_create)
            },
        }
    }
}

/// One thing found on this computer to bring in.
pub struct Found<'a> {
    pub glyph: Glyph,
    pub title: &'a str,
    pub detail: String,
    pub checked: bool,
}

/// Step 2: hosts from the ssh config and keys from the ssh folder, each
/// to take or leave.
pub struct BringHosts<'a, M> {
    pub hosts: Vec<Found<'a>>,
    pub keys: Vec<Found<'a>>,
    pub on_host: Box<dyn Fn(usize, bool) -> M + 'a>,
    pub on_key: Box<dyn Fn(usize, bool) -> M + 'a>,
    pub on_all_hosts: Box<dyn Fn(bool) -> M + 'a>,
    pub on_all_keys: Box<dyn Fn(bool) -> M + 'a>,
    /// "Add 4 hosts and 2 keys", made by the app (plurals).
    pub add_label: String,
    /// `None` while nothing is picked.
    pub on_add: Option<M>,
    pub on_skip: M,
}

/// A list of things found, under a line with its count and a way to pick
/// all or none.
fn found_list<'a, M: Clone + 'a>(
    title: &'a str,
    items: Vec<Found<'a>>,
    on_item: Box<dyn Fn(usize, bool) -> M + 'a>,
    on_all: Box<dyn Fn(bool) -> M + 'a>,
) -> Element<'a, M> {
    let picked = items.iter().filter(|f| f.checked).count();
    let all = picked == items.len();
    let head = row![
        typography::label(title),
        typography::small(format!("{picked} of {}", items.len())).class(TextClass::Muted),
        space::horizontal(),
        Button::new(if all { "Select none" } else { "Select all" }, Btn::Link)
            .size(Size::Sm)
            .on_press(on_all(!all)),
    ]
    .spacing(tokens::space::SM)
    .align_y(alignment::Vertical::Center);
    let on_item = std::rc::Rc::new(on_item);
    let rows = column(items.into_iter().enumerate().map(|(i, f)| {
        let on_item = on_item.clone();
        choice_row(f.checked, f.glyph, f.title, f.detail, move |on| {
            on_item(i, on)
        })
    }));
    column![
        head,
        list_card(container(scroll(rows)).max_height(tokens::layout::SETUP_LIST_HEIGHT)),
    ]
    .spacing(tokens::space::SM)
    .into()
}

impl<'a, M: Clone + 'a> From<BringHosts<'a, M>> for Step<'a, M> {
    fn from(b: BringHosts<'a, M>) -> Self {
        let nothing = b.hosts.is_empty() && b.keys.is_empty();
        let found = b
            .hosts
            .iter()
            .map(|f| (f.title.to_string(), f.detail.clone(), f.checked))
            .collect();
        let mut body = column![].spacing(tokens::form::SECTION_GAP);
        if !b.hosts.is_empty() {
            body = body.push(found_list("Hosts", b.hosts, b.on_host, b.on_all_hosts));
        }
        if !b.keys.is_empty() {
            body = body.push(found_list("Keys", b.keys, b.on_key, b.on_all_keys));
        }
        Step {
            scene: Scene::Hosts { found },
            steps: &STEPS,
            stage: Stage::At(1),
            title: "Bring your hosts",
            line: if nothing {
                "Nothing to bring in from ~/.ssh yet. Add hosts any time from Hosts › New host."
            } else {
                "Found on this Mac. Pick what to add: the files themselves stay as they are."
            },
            features: Vec::new(),
            shortcuts: Vec::new(),
            body: (!nothing).then(|| body.into()),
            back: None,
            other: (!nothing).then(|| Action::new("Skip", Some(b.on_skip.clone()))),
            main: if nothing {
                Action::new("Continue", Some(b.on_skip))
            } else {
                Action::new(b.add_label, b.on_add)
            },
        }
    }
}

/// Step 3: the app's light or dark look, the terminal's colours and
/// size, and how they look together.
pub struct LookAndFeel<'a, M> {
    /// The System / Light / Dark choice.
    pub theme: Element<'a, M>,
    /// The scheme swatches, laid out.
    pub schemes: Element<'a, M>,
    /// The text size stepper.
    pub size: Element<'a, M>,
    pub on_continue: M,
}

impl<'a, M: Clone + 'a> From<LookAndFeel<'a, M>> for Step<'a, M> {
    fn from(l: LookAndFeel<'a, M>) -> Self {
        let body = column![
            super::field_row("Theme", l.theme),
            column![
                typography::field_label("Terminal colours"),
                l.schemes,
                typography::small("More schemes, fonts and cursors in Settings."),
            ]
            .spacing(tokens::form::LABEL_GAP),
            super::field_row("Text size", l.size),
        ]
        .spacing(tokens::form::FIELD_GAP);
        Step {
            scene: Scene::Look,
            steps: &STEPS,
            stage: Stage::At(2),
            title: "Make it yours",
            line: "Change any of this later in Settings.",
            features: Vec::new(),
            shortcuts: Vec::new(),
            body: Some(body.into()),
            back: None,
            other: None,
            main: Action::new("Continue", Some(l.on_continue)),
        }
    }
}

/// The last card: a few keys to start with, and the way in.
pub struct Ready<'a, M> {
    /// Each shortcut's keys and what it does, from the app's keymap.
    pub shortcuts: Vec<(Vec<&'a str>, &'a str)>,
    pub on_open: M,
}

impl<'a, M: Clone + 'a> From<Ready<'a, M>> for Step<'a, M> {
    fn from(r: Ready<'a, M>) -> Self {
        Step {
            scene: Scene::Ready,
            steps: &STEPS,
            stage: Stage::Done,
            title: "Tero is ready",
            line: "A few keys to get around.",
            features: Vec::new(),
            shortcuts: r.shortcuts,
            body: None,
            back: None,
            other: None,
            main: Action::new("Open Tero", Some(r.on_open)),
        }
    }
}

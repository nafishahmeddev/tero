//! `--screenshot <dir>`: drive the real app through a short script and save
//! PNGs of each screen. Used for design review and visual regression.
//!
//! Set `TERO_SHOT_CONNECT=<host label>` to include a live terminal session
//! and the file browser (it stays in the remote home unless
//! `TERO_SHOT_REMOTE_DIR` names a folder; a local `release.tar.gz` in
//! `$HOME` is uploaded to show a transfer). Demo runs set `HOME` to the
//! profile's `home/` (see `scripts/demo-profile.sh`), so no real files
//! show. `TERO_SHOT_FROM=<step>` starts the script there: 72 connects to a
//! demo host of its own, for the find bar and the AI screens.
use crate::app::{
    AiMessage, AiOn, App, MenuFor, Message, SafeForm, SafeMessage, Screen, SplitTo,
    WorkspaceMessage,
};
use crate::look::LookEdit;
use crate::screen::files::{self, Location, Side};
use crate::screen::sessions::SideTab;
use crate::screen::{editor, hosts, keychain, listing, logs, settings, snippets, tunnels};
use crate::session;
use iced::widget::pane_grid;
use iced::{Task, window};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tero_ai::prompt::Prompt;
use tero_ai::provider::fake::{Fake, Script};
use tero_ai::{Provider, ProviderKind, TaskKind};
use tero_core::settings::Appearance;
use tero_ui::headless::Scrolled;

#[derive(Debug, Clone)]
pub enum Event {
    Next,
    Capture(&'static str),
    Captured(&'static str, window::Screenshot),
}

pub struct Shooter {
    dir: PathBuf,
    step: usize,
    /// `TERO_SHOT_SIZES=900x600,1280x800,...`: draw each capture off screen
    /// at every size instead of grabbing the window, so sizes larger than
    /// the display can be checked too.
    sizes: Vec<iced::Size>,
    canvas: Option<tero_ui::headless::Canvas>,
}

impl Shooter {
    pub fn from_args() -> Option<Self> {
        let mut args = std::env::args().skip_while(|a| a != "--screenshot");
        args.next()?;
        let dir = PathBuf::from(args.next().unwrap_or_else(|| "screenshots".into()));
        std::fs::create_dir_all(&dir).ok()?;
        let sizes: Vec<iced::Size> = std::env::var("TERO_SHOT_SIZES")
            .map(|v| v.split(',').filter_map(parse_size).collect())
            .unwrap_or_default();
        let canvas = if sizes.is_empty() {
            None
        } else {
            tero_ui::headless::Canvas::new()
        };
        Some(Self {
            dir,
            step: std::env::var("TERO_SHOT_FROM")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0),
            sizes,
            canvas,
        })
    }
}

pub fn start() -> Task<Message> {
    wait(1500, Event::Next)
}

fn wait(ms: u64, ev: Event) -> Task<Message> {
    Task::perform(tokio::time::sleep(Duration::from_millis(ms)), move |_| {
        Message::Shot(ev.clone())
    })
}

/// One step: messages to send, how long to let things settle, and the file
/// name to capture (if any).
/// Where the safe tab's list opens: under its caret, found by drawing
/// the window as it is now (off-screen runs only).
fn safe_caret(app: &mut App) -> iced::Point {
    let Some((size, mut canvas)) = app
        .shooter_mut()
        .and_then(|s| Some((*s.sizes.first()?, s.canvas.take()?)))
    else {
        return iced::Point::ORIGIN;
    };
    let theme = app.theme();
    let (_, report) = canvas.draw(app.view(), size, 1.0, &theme);
    if let Some(s) = app.shooter_mut() {
        s.canvas = Some(canvas);
    }
    report
        .bounds(tero_ui::headless::CHROME_CARET)
        .map_or(iced::Point::ORIGIN, |b| {
            iced::Point::new(b.x, b.y + b.height + tero_ui::tokens::space::XS)
        })
}

fn script(
    app: &App,
    step: usize,
    caret: iced::Point,
) -> Option<(Vec<Message>, u64, Option<&'static str>)> {
    let target = std::env::var("TERO_SHOT_CONNECT")
        .ok()
        .and_then(|l| app.host_by_label(&l));
    let first = app.first_host();
    Some(match step {
        0 => (vec![look(Appearance::Night)], 400, Some("hosts")),
        1 => (vec![Message::Hosts(hosts::Message::List(listing::Message::View(hosts::ViewMode::List)))], 300, Some("hosts-list")),
        2 => (
            vec![Message::Hosts(hosts::Message::List(listing::Message::View(hosts::ViewMode::Grid))), first.map(|h| Message::Hosts(hosts::Message::Edit(h))).unwrap_or(Message::Tick)],
            400,
            Some("editor"),
        ),
        3 => (
            vec![Message::Editor(editor::Message::Page(editor::Page::Appearance))],
            400,
            Some("editor-appearance"),
        ),
        4 => (
            vec![
                Message::Editor(editor::Message::Close),
                Message::Navigate(Screen::Keychain),
                Message::Keychain(keychain::Message::Adding(true)),
                Message::Keychain(keychain::Message::Comment("me@laptop".into())),
                Message::Keychain(keychain::Message::Passphrase("correct horse".into())),
                Message::Keychain(keychain::Message::Again("correct hors".into())),
            ],
            300,
            Some("keychain"),
        ),
        5 => (
            vec![Message::Navigate(Screen::Tunnels), Message::Tunnels(tunnels::Message::New)],
            300,
            Some("tunnels"),
        ),
        6 => (
            vec![
                Message::Navigate(Screen::Snippets),
                app.first_snippet().map(|id| Message::Snippets(snippets::Message::Edit(id))).unwrap_or(Message::Tick),
            ],
            300,
            Some("snippets"),
        ),
        7 => (
            vec![Message::Settings(settings::Message::Open)],
            300,
            Some("settings"),
        ),
        8 => (
            vec![Message::Settings(settings::Message::Section(settings::Section::Terminal))],
            400,
            Some("settings-terminal"),
        ),
        9 => (
            vec![Message::Navigate(Screen::KnownHosts)],
            300,
            Some("known-hosts"),
        ),
        10 => match target {
            Some(h) => (vec![Message::Hosts(hosts::Message::Connect(h))], 3000, None),
            None => (vec![], 0, None),
        },
        11 => match (target, app.active_id()) {
            (Some(_), Some(id)) => (
                vec![Message::Session(
                    id,
                    session::Message::Input(b"clear; uname -srm; echo; ls -la --color=always /etc | head -n 14; echo; printf '\\e[1;34mtero\\e[0m \\e[32mok\\e[0m\\n'\r".to_vec()),
                )],
                1500,
                Some("session"),
            ),
            _ => (vec![], 0, None),
        },
        12 => (
            vec![Message::SideTab(SideTab::Snippets)],
            300,
            Some("session-snippets"),
        ),
        13 => (
            vec![Message::SideTab(SideTab::Host)],
            300,
            Some("session-host"),
        ),
        14 => (
            vec![Message::SideTab(SideTab::Look), Message::Split(pane_grid::Axis::Vertical)],
            400,
            Some("split-picker"),
        ),
        15 => (
            vec![
                app.host_by_label("bastion")
                    .map_or(Message::Tick, |h| Message::SplitWith(SplitTo::Host(h))),
            ],
            3000,
            None,
        ),
        16 => match app.active_id() {
            Some(id) => (
                vec![
                    Message::Session(
                        id,
                        session::Message::Input(b"clear; uptime; echo; df -h / | tail -n 2; echo; free -h\r".to_vec()),
                    ),
                    Message::ToggleBroadcast,
                ],
                1500,
                Some("split"),
            ),
            None => (vec![], 0, None),
        },
        17 => (
            vec![Message::ToggleBroadcast, app.first_tab_left_pane().map(|(t, p)| Message::FocusPane(t, p)).unwrap_or(Message::Tick)],
            300,
            None,
        ),
        18 => match app.active_id() {
            Some(id) => (vec![Message::OpenSftp(id)], 2500, None),
            None => (vec![], 0, None),
        },
        19 => (
            std::env::var("TERO_SHOT_REMOTE_DIR")
                .ok()
                .map(|dir| Message::Sftp(files::Message::Navigate(Location::Remote(dir))))
                .into_iter()
                .chain([
                    Message::Sftp(files::Message::Press(Side::Local, "release.tar.gz".into())),
                    Message::Sftp(files::Message::Send(Side::Local)),
                ])
                .collect(),
            700,
            Some("files"),
        ),
        20 => (
            vec![
                Message::Sftp(files::Message::Press(Side::Remote, "backups".into())),
                Message::Sftp(files::Message::Ask(Side::Remote, files::Ask::Delete)),
            ],
            400,
            Some("files-delete"),
        ),
        21 => (
            vec![
                Message::Sftp(files::Message::DialogCancel),
                look(Appearance::Day),
            ],
            3000,
            Some("files-day"),
        ),
        22 => (
            vec![Message::Navigate(Screen::Sessions)],
            400,
            Some("session-day"),
        ),
        23 => (vec![Message::Navigate(Screen::Hosts)], 400, Some("hosts-day")),
        24 => (
            vec![first.map(|h| Message::Hosts(hosts::Message::Edit(h))).unwrap_or(Message::Tick)],
            400,
            Some("editor-day"),
        ),
        25 => (
            vec![
                Message::Editor(editor::Message::Close),
                Message::Settings(settings::Message::Open),
                Message::Settings(settings::Message::Section(settings::Section::General)),
            ],
            400,
            Some("settings-day"),
        ),
        // The whole window wears the session's scheme: one dark, one
        // light, one warm, one bright, split with the side panel open.
        26..=29 => {
            let (id, name) = TINT_SCHEMES[step - 26];
            (
                [Message::Navigate(Screen::Sessions), Message::SideTab(SideTab::Look)]
                    .into_iter()
                    .chain(scheme_for(app, &["api-prod-01", "bastion"], Some(id)))
                    .collect(),
                500,
                Some(name),
            )
        }
        // Each pane wears its own scheme; the chrome follows the focused
        // one (api-prod-01, light Kanagawa Lotus) and bastion stays dark.
        30 => (
            scheme_for(app, &["api-prod-01"], Some("kanagawa-lotus"))
                .chain(scheme_for(app, &["bastion"], Some("tero-night")))
                .collect(),
            500,
            Some("split-mixed"),
        ),
        // Leave the demo profile as it was: hosts on the default scheme,
        // following the system.
        31 => (
            scheme_for(app, &["api-prod-01", "bastion"], None)
                .chain([look(Appearance::System)])
                .collect(),
            0,
            None,
        ),
        32 => (
            vec![
                Message::Settings(settings::Message::Open),
                Message::Settings(settings::Message::Section(settings::Section::Shortcuts)),
            ],
            300,
            Some("settings-shortcuts"),
        ),
        33 => (
            vec![Message::Settings(settings::Message::Section(settings::Section::About))],
            300,
            Some("settings-about"),
        ),
        34 => (
            vec![
                Message::Navigate(Screen::Snippets),
                app.first_snippet()
                    .map(|id| {
                        Message::Snippets(snippets::Message::Menu(id, iced::Point::new(330.0, 250.0)))
                    })
                    .unwrap_or(Message::Tick),
            ],
            300,
            Some("snippet-menu"),
        ),
        35 => (
            vec![
                Message::CloseMenu,
                Message::Navigate(Screen::Hosts),
                first
                    .map(|h| Message::Hosts(hosts::Message::HostMenu(h, iced::Point::new(330.0, 440.0))))
                    .unwrap_or(Message::Tick),
            ],
            300,
            Some("host-menu"),
        ),
        36 => (
            vec![Message::CloseMenu, Message::Navigate(Screen::Logs)],
            300,
            Some("logs"),
        ),
        37 => (vec![look(Appearance::Day)], 300, Some("logs-day")),
        38 => (
            vec![
                Message::Navigate(Screen::Hosts),
                Message::OpenMenu(MenuFor::Tags, iced::Point::new(1150.0, 110.0)),
            ],
            300,
            Some("tag-menu"),
        ),
        39 => (
            vec![
                Message::CloseMenu,
                Message::Hosts(hosts::Message::Tag(Some("production".into()))),
            ],
            300,
            Some("tag-filter"),
        ),
        40 => (
            vec![
                Message::Hosts(hosts::Message::Tag(None)),
                look(Appearance::Night),
                Message::Hosts(hosts::Message::LocalTerminal),
            ],
            1500,
            None,
        ),
        41 => match app.active_id() {
            Some(id) => (
                vec![Message::Session(
                    id,
                    session::Message::Input(
                        b"clear; printf 'Local Terminal: '; uname -sm; echo $TERM $COLORTERM; ls /; ls -G /usr; printf 'a\\tb\\tc\\n'; echo 'e\xcc\x81 \xe6\x97\xa5\xe6\x9c\xac'\r".to_vec(),
                    ),
                )],
                1200,
                Some("local-terminal"),
            ),
            None => (vec![], 0, None),
        },
        42 => (
            vec![Message::SideTab(SideTab::Font)],
            300,
            Some("local-font"),
        ),
        43 => (
            vec![
                Message::SideTab(SideTab::Look),
                Message::Split(pane_grid::Axis::Vertical),
            ],
            300,
            Some("split-picker-local"),
        ),
        44 => (
            // Sessions on the demo hosts, never local shells: a local
            // prompt shows this computer's name.
            std::iter::once(Message::SplitCancel)
                .chain(
                    ["api-prod-01", "bastion"]
                        .iter()
                        .filter_map(|l| app.host_by_label(l))
                        .cycle()
                        .take(MANY_TABS)
                        .map(|h| Message::Hosts(hosts::Message::Connect(h))),
                )
                .collect(),
            4000,
            Some("many-tabs"),
        ),
        45 => (
            vec![Message::OpenMenu(
                MenuFor::AllTabs,
                iced::Point::new(1100.0, 40.0),
            )],
            300,
            Some("all-tabs-menu"),
        ),
        46 => (
            std::iter::once(Message::CloseMenu)
                .chain(app.tab_ids().into_iter().map(Message::CloseTab))
                .chain([
                    Message::Navigate(Screen::Hosts),
                    Message::Safe(SafeMessage::Menu(caret)),
                ])
                .collect(),
            300,
            Some("safes-menu"),
        ),
        47 => (
            vec![
                Message::CloseMenu,
                Message::Safe(SafeMessage::Form(SafeForm::New {
                    name: "Work".into(),
                })),
            ],
            300,
            Some("safe-new"),
        ),
        48 => (vec![Message::Safe(SafeMessage::FormSave)], 1200, Some("safe-empty")),
        // The New host menu of an empty safe, opened from its ⌄.
        49 => (
            vec![Message::OpenMenu(
                MenuFor::NewHost,
                iced::Point::new(305.0, 144.0),
            )],
            300,
            Some("safe-empty-new-menu"),
        ),
        50 => (
            vec![
                Message::CloseMenu,
                Message::Safe(SafeMessage::Form(SafeForm::Password {
                    password: "correct horse".into(),
                    again: "correct hors".into(),
                    busy: false,
                })),
            ],
            300,
            Some("safe-password"),
        ),
        51 => (
            vec![
                Message::Safe(SafeMessage::FormClose),
                look(Appearance::Day),
                Message::Safe(SafeMessage::Menu(caret)),
            ],
            300,
            Some("safes-menu-day"),
        ),
        52 => (
            std::iter::once(Message::CloseMenu)
                .chain(app.first_safe().map(|id| Message::Safe(SafeMessage::Switch(id))))
                .chain([look(Appearance::System)])
                .collect(),
            1200,
            None,
        ),
        53 => (
            vec![
                Message::Navigate(Screen::Keychain),
                Message::Keychain(keychain::Message::Adding(true)),
                Message::Keychain(keychain::Message::Source(keychain::Source::File)),
                Message::Keychain(keychain::Message::Path("~/keys/work.ppk".into())),
            ],
            300,
            Some("keychain-file"),
        ),
        // Several hosts picked with ⌘-click: the selection bar.
        54 => {
            let ids = app.shown_hosts(3);
            let held = |m| Message::Hosts(hosts::Message::Modifiers(m));
            let mut steps = vec![
                Message::Keychain(keychain::Message::Adding(false)),
                Message::Navigate(Screen::Hosts),
                held(iced::keyboard::Modifiers::empty()),
            ];
            for (i, id) in ids.into_iter().enumerate() {
                if i == 1 {
                    steps.push(held(iced::keyboard::Modifiers::LOGO));
                }
                steps.push(Message::Hosts(hosts::Message::Select(id)));
            }
            steps.push(held(iced::keyboard::Modifiers::empty()));
            (steps, 300, Some("hosts-picked"))
        }
        55 => (
            vec![Message::Hosts(hosts::Message::MoveMenu(iced::Point::new(1180.0, 132.0)))],
            300,
            Some("hosts-group-menu"),
        ),
        56 => (
            vec![
                Message::CloseMenu,
                Message::Hosts(hosts::Message::NewGroup(app.picked_hosts())),
                Message::Hosts(hosts::Message::GroupName("Staging".into())),
            ],
            300,
            Some("hosts-new-group"),
        ),
        57 => (
            vec![
                Message::Hosts(hosts::Message::GroupSave),
                Message::Hosts(hosts::Message::ClearPick),
            ],
            600,
            Some("hosts-grouped"),
        ),
        58 => (
            std::iter::once(Message::Navigate(Screen::Logs))
                .chain(app.first_log_entry().into_iter().flat_map(|id| {
                    [
                        Message::Logs(logs::Message::Select(id)),
                        Message::Logs(logs::Message::Note("Rolled out 4.2, watched the queue drain".into())),
                        Message::Logs(logs::Message::Bookmark(id)),
                    ]
                }))
                .collect(),
            400,
            Some("logs-bookmark"),
        ),
        59 => (
            vec![
                Message::Logs(logs::Message::Close),
                Message::Logs(logs::Message::Filter(logs::Filter::Bookmarked)),
            ],
            300,
            Some("logs-bookmarked"),
        ),
        // A tab of three local panes: focus mode, then kept as a workspace.
        60 => (
            vec![
                Message::Hosts(hosts::Message::LocalTerminal),
                Message::Split(pane_grid::Axis::Vertical),
                Message::SplitWith(SplitTo::Local),
                Message::Split(pane_grid::Axis::Horizontal),
                Message::SplitWith(SplitTo::Local),
            ],
            2500,
            None,
        ),
        61 => (vec![Message::ToggleMaximize], 600, Some("focus-mode")),
        62 => (
            vec![
                Message::ToggleMaximize,
                Message::Workspace(WorkspaceMessage::Save),
            ],
            600,
            Some("workspace-saved"),
        ),
        63 => (
            vec![Message::Navigate(Screen::Hosts)],
            400,
            Some("hosts-workspaces"),
        ),
        64 => (
            app.first_workspace()
                .map(|id| Message::Workspace(WorkspaceMessage::Open(id)))
                .into_iter()
                .collect(),
            2500,
            Some("workspace-opened"),
        ),
        // SFTP: a typed path, a row's menu.
        65 => (
            vec![
                Message::Navigate(Screen::Sftp),
                Message::Sftp(files::Message::EditPath(Side::Local)),
                Message::Sftp(files::Message::PathInput("~/Downloads/releases".into())),
            ],
            400,
            Some("files-path"),
        ),
        66 => (
            vec![
                Message::Sftp(files::Message::PathCancel),
                Message::Sftp(files::Message::Menu(
                    Side::Local,
                    "release.tar.gz".into(),
                    iced::Point::new(300.0, 300.0),
                )),
            ],
            400,
            Some("files-menu"),
        ),
        67 => (
            vec![
                Message::Navigate(Screen::Hosts),
                Message::Settings(settings::Message::Open),
                Message::Settings(settings::Message::Section(settings::Section::Appearance)),
            ],
            400,
            Some("settings-appearance"),
        ),
        68 => (
            vec![Message::Settings(settings::Message::Section(settings::Section::Safes))],
            300,
            Some("settings-safes"),
        ),
        // Long pages, at their end (a capture named `…-end`).
        69 => (
            vec![Message::Settings(settings::Message::Section(settings::Section::Terminal))],
            400,
            Some("settings-terminal-end"),
        ),
        70 => (
            vec![
                Message::Settings(settings::Message::Section(settings::Section::General)),
                Message::Settings(settings::Message::Close),
                first.map(|h| Message::Hosts(hosts::Message::Edit(h))).unwrap_or(Message::Tick),
                Message::Editor(editor::Message::Page(editor::Page::Appearance)),
            ],
            400,
            Some("editor-appearance-end"),
        ),
        71 => (vec![Message::Editor(editor::Message::Close)], 0, None),
        // A demo session of its own, so the find bar never shows a local
        // shell.
        72 => match target {
            Some(h) => (
                vec![
                    look(Appearance::System),
                    Message::Hosts(hosts::Message::Connect(h)),
                ],
                3000,
                None,
            ),
            None => (vec![], 0, None),
        },
        73 => match (target, app.active_id()) {
            (Some(_), Some(id)) => (
                vec![
                    Message::Session(id, session::Message::Find(session::Find::Open)),
                    Message::Session(id, session::Message::Find(session::Find::Query("updates".into()))),
                ],
                1500,
                Some("session-find"),
            ),
            _ => (vec![], 0, None),
        },
        74 => match app.active_id() {
            Some(id) => (vec![Message::Session(id, session::Message::Find(session::Find::Close))], 0, None),
            None => (vec![], 0, None),
        },
        // AI, answered by the demo model.
        75 => match app.active_id() {
            Some(id) => (
                vec![
                    Message::Settings(settings::Message::Assist(true)),
                    Message::SideTab(SideTab::Host),
                    Message::ToggleSidePanel,
                    printed(id, FAILED_RUN),
                ],
                600,
                Some("ai-failed"),
            ),
            None => (vec![], 0, None),
        },
        76 => (ai(app, AiMessage::FixFailed), 1400, Some("ai-fix-working")),
        77 => (vec![], 5000, Some("ai-fix")),
        78 => (
            [block(app, AiOn::Close), vec![Message::Ai(AiMessage::Ask)]].concat(),
            500,
            Some("ai-ask"),
        ),
        79 => (block(app, AiOn::Pick("What's using port 8080?")), 350, Some("ai-asking")),
        80 => (vec![], 4000, Some("ai-answer")),
        81 => (
            [block(app, AiOn::Edit), block(app, AiOn::Pick("Free up disk space"))].concat(),
            4000,
            Some("ai-answer-danger"),
        ),
        82 => match app.active_id() {
            Some(id) => (
                [
                    block(app, AiOn::Close),
                    vec![
                        Message::Session(id, session::Message::SelectAll),
                        Message::Ai(AiMessage::Selected(id, TaskKind::Explain)),
                    ],
                ]
                .concat(),
                2200,
                Some("ai-explain-working"),
            ),
            None => (vec![], 0, None),
        },
        83 => (vec![], 5000, Some("ai-explain")),
        84 => match app.active_id() {
            Some(id) => (
                [
                    block(app, AiOn::Close),
                    vec![Message::Session(id, session::Message::SelectAll), Message::OpenMenu(MenuFor::Terminal(id), iced::Point::new(620.0, 320.0))],
                ]
                .concat(),
                300,
                Some("terminal-menu"),
            ),
            None => (vec![], 0, None),
        },
        85 => (
            vec![
                Message::CloseMenu,
                Message::Settings(settings::Message::Open),
                Message::Settings(settings::Message::Section(settings::Section::Ai)),
                Message::Settings(settings::Message::Ai(settings::AiAction::Test)),
            ],
            1500,
            Some("settings-ai"),
        ),
        86 => (
            vec![Message::Settings(settings::Message::Assist(false))],
            300,
            Some("settings-ai-off"),
        ),
        87 => (
            [
                vec![
                    Message::Settings(settings::Message::Assist(true)),
                    Message::Settings(settings::Message::Close),
                    Message::Navigate(Screen::Hosts),
                ],
                target
                    .map(|h| {
                        vec![
                            Message::Hosts(hosts::Message::Edit(h)),
                            Message::Editor(editor::Message::NeverSend(true)),
                        ]
                    })
                    .unwrap_or_default(),
            ]
            .concat(),
            400,
            Some("editor-ai-end"),
        ),
        88 => (
            vec![
                Message::Editor(editor::Message::Close),
                Message::Navigate(Screen::Sessions),
            ],
            400,
            Some("ai-never"),
        ),
        // Another provider: its setup, then what it would be sent.
        89 => (
            vec![
                Message::Settings(settings::Message::Open),
                Message::Settings(settings::Message::Section(settings::Section::Ai)),
                Message::Settings(settings::Message::Provider(ProviderKind::LocalServer)),
                Message::Settings(settings::Message::Address("localhost:11434/v1".into())),
            ],
            400,
            Some("settings-ai-address"),
        ),
        90 => (
            vec![
                Message::Settings(settings::Message::Address("http://localhost:11434/v1".into())),
                Message::Settings(settings::Message::ModelName("llama3.2".into())),
                Message::Settings(settings::Message::Ai(settings::AiAction::Test)),
            ],
            1500,
            Some("settings-ai-local"),
        ),
        91 => (
            vec![
                Message::Settings(settings::Message::Provider(ProviderKind::Anthropic)),
                key_found(false),
                Message::Settings(settings::Message::Key("not a real key".into())),
            ],
            400,
            Some("settings-ai-key"),
        ),
        92 => (
            vec![key_found(true), Message::Settings(settings::Message::Ai(settings::AiAction::Test))],
            1500,
            Some("settings-ai-cloud"),
        ),
        93 => (vec![], 100, Some("settings-ai-cloud-end")),
        94 => (
            [
                vec![
                    Message::Settings(settings::Message::Close),
                    Message::Navigate(Screen::Hosts),
                ],
                target
                    .map(|h| {
                        vec![
                            Message::Hosts(hosts::Message::Edit(h)),
                            Message::Editor(editor::Message::NeverSend(false)),
                            Message::Editor(editor::Message::Close),
                        ]
                    })
                    .unwrap_or_default(),
                vec![Message::Navigate(Screen::Sessions)],
            ]
            .concat(),
            400,
            None,
        ),
        95 => match app.active_id() {
            Some(id) => (
                vec![printed(id, SECRET_RUN), Message::Ai(AiMessage::FixFailed(id))],
                400,
                Some("ai-preview"),
            ),
            None => (vec![], 0, None),
        },
        96 => (
            [
                block(app, AiOn::Close),
                vec![Message::Ai(AiMessage::Ask)],
                block(app, AiOn::Pick("What's using port 8080?")),
            ]
            .concat(),
            400,
            None,
        ),
        97 => (
            block(app, AiOn::Pick("What's using port 8080?")),
            400,
            Some("ai-ask-preview"),
        ),
        _ => return None,
    })
}

/// What a failed command prints, as a shell that marks its commands
/// sends it.
const FAILED_RUN: &str = "\x1b[2J\x1b[H\x1b]133;A\x07\x1b[32mdeploy@api-prod-01\x1b[0m:\x1b[34m~\x1b[0m$ \x1b]133;B\x07\
sudo systemctl restart ngnix\r\n\x1b]133;C\x07\
Failed to restart ngnix.service: Unit ngnix.service not found.\r\n\x1b]133;D;5\x07\
\x1b]133;A\x07\x1b[32mdeploy@api-prod-01\x1b[0m:\x1b[34m~\x1b[0m$ \x1b]133;B\x07";

/// The same, with a secret in what it prints.
const SECRET_RUN: &str = "\x1b[2J\x1b[H\x1b]133;A\x07\x1b[32mdeploy@api-prod-01\x1b[0m:\x1b[34m~\x1b[0m$ \x1b]133;B\x07\
./migrate.sh\r\n\x1b]133;C\x07\
Connecting with DB_PASSWORD=correct-horse-battery\r\n\
psql: error: connection to server at \"10.0.4.12\", port 5432 failed: Connection refused\r\n\x1b]133;D;2\x07\
\x1b]133;A\x07\x1b[32mdeploy@api-prod-01\x1b[0m:\x1b[34m~\x1b[0m$ \x1b]133;B\x07";

/// Whether the chosen service's key is saved, said without looking in
/// the keychain.
fn key_found(found: bool) -> Message {
    let service = tero_core::keychain::ApiKey::of("api.anthropic.com");
    Message::Ai(AiMessage::KeyFound(service, found))
}

/// `text` arriving in session `id`, as from its server.
fn printed(id: session::SessionId, text: &str) -> Message {
    Message::Session(
        id,
        session::Message::Shell(tero_core::shell::ShellEvent::Output(text.into())),
    )
}

/// An AI message to the session in front.
fn ai(app: &App, m: fn(session::SessionId) -> AiMessage) -> Vec<Message> {
    app.active_id()
        .map(|id| Message::Ai(m(id)))
        .into_iter()
        .collect()
}

/// Something done to the AI block of the session in front.
fn block(app: &App, on: AiOn) -> Vec<Message> {
    app.active_id()
        .map(|id| Message::Ai(AiMessage::Block(id, on)))
        .into_iter()
        .collect()
}

/// The model of a screenshot run: written answers, at a model's pace.
pub fn demo_model() -> Arc<dyn Provider> {
    Arc::new(Fake::new(Script::By {
        answer: demo_answer,
        gap: Duration::from_millis(60),
    }))
}

fn demo_answer(p: &Prompt) -> String {
    let asked = |words: &str| p.user.contains(words);
    if asked("Request: What's using port 8080?") {
        "sudo ss -ltnp 'sport = :8080'\nLists the program listening on port 8080."
    } else if asked("Request: Free up disk space") {
        "sudo rm -rf /var/cache/apt/archives\nDeletes every downloaded package file."
    } else if asked("Request:") {
        "pwd\nPrints the folder you are in."
    } else if asked("Explain this:") {
        "`systemctl` was asked to restart a service named `ngnix`, and this server has none by that name.\n\nThe web server's unit is `nginx`. Nothing was changed: the running service was not touched."
    } else {
        "The service is called nginx; \"ngnix\" swaps two letters, so systemd found no unit by that name.\nsudo systemctl restart nginx\nRestarts the nginx web server."
    }
    .to_owned()
}

/// Demo sessions the many-tabs capture adds to the tabs open.
const MANY_TABS: usize = 19;

/// Show the file browser (`None`) or send it a message.
/// Schemes the tint captures use, and the capture names.
const TINT_SCHEMES: [(&str, &str); 4] = [
    ("dracula", "tint-dracula"),
    ("solarized-light", "tint-solarized-light"),
    ("gruvbox-dark", "tint-gruvbox-dark"),
    ("cyberpunk", "tint-cyberpunk"),
];

/// Set (`Some`) or reset (`None`) the scheme of the hosts named `labels`.
fn scheme_for<'a>(
    app: &'a App,
    labels: &'a [&str],
    scheme: Option<&'a str>,
) -> impl Iterator<Item = Message> + 'a {
    labels.iter().filter_map(move |l| {
        let host = app.host_by_label(l)?;
        Some(Message::HostLook(
            host,
            match scheme {
                Some(s) => LookEdit::Scheme(s.into()),
                None => LookEdit::Reset(tero_core::appearance::Field::Scheme),
            },
        ))
    })
}

/// Switch the app's appearance.
/// The app's look for a capture. `TERO_SHOT_LOOK=day` (or `night`)
/// holds the whole run in one look, to check every screen in it.
fn look(a: Appearance) -> Message {
    let held = match std::env::var("TERO_SHOT_LOOK").as_deref() {
        Ok("day") => Some(Appearance::Day),
        Ok("night") => Some(Appearance::Night),
        _ => None,
    };
    Message::Settings(settings::Message::Appearance(held.unwrap_or(a)))
}

pub fn update(app: &mut App, ev: Event) -> Task<Message> {
    match ev {
        Event::Next => {
            let Some(step) = app.shooter_mut().map(|s| s.step) else {
                return Task::none();
            };
            let caret = safe_caret(app);
            let Some((messages, settle, capture)) = script(app, step, caret) else {
                return iced::exit();
            };
            if let Some(s) = app.shooter_mut() {
                s.step += 1;
            }
            let tasks: Vec<_> = messages.into_iter().map(|m| app.update(m)).collect();
            let after = match capture {
                Some(name) => wait(settle, Event::Capture(name)),
                None => wait(settle, Event::Next),
            };
            Task::batch(tasks.into_iter().chain([after]))
        }
        Event::Capture(name) if app.shooter_mut().is_some_and(|s| s.canvas.is_some()) => {
            draw_off_screen(app, name);
            Task::done(Message::Shot(Event::Next))
        }
        Event::Capture(name) => window::latest()
            .and_then(window::screenshot)
            .map(move |shot| Message::Shot(Event::Captured(name, shot))),
        Event::Captured(name, shot) => {
            if let Some(s) = app.shooter_mut() {
                let path = s.dir.join(format!("{name}.png"));
                match save_png(&path, shot.size.width, shot.size.height, &shot.rgba) {
                    Ok(()) => println!("saved {}", path.display()),
                    Err(e) => eprintln!("failed to save {}: {e}", path.display()),
                }
            }
            Task::done(Message::Shot(Event::Next))
        }
    }
}

/// Draw the current view at every size in `TERO_SHOT_SIZES`, at 2x, into
/// `<dir>/<w>x<h>/<name>.png`; print anything that spills out of the window
/// and every scrolling body, with whether its content scrolls.
fn draw_off_screen(app: &mut App, name: &str) {
    let Some((dir, sizes, mut canvas)) = app
        .shooter_mut()
        .and_then(|s| Some((s.dir.clone(), s.sizes.clone(), s.canvas.take()?)))
    else {
        return;
    };
    let theme = app.theme();
    for size in sizes {
        let at = if name.ends_with("-end") {
            Scrolled::End
        } else {
            Scrolled::Start
        };
        let (frame, report) = canvas.draw_scrolled(app.view(), size, scale(), &theme, at);
        let folder = dir.join(format!("{}x{}", size.width, size.height));
        let path = folder.join(format!("{name}.png"));
        let saved = std::fs::create_dir_all(&folder)
            .map_err(Into::into)
            .and_then(|()| save_png(&path, frame.size.width, frame.size.height, &frame.rgba));
        match saved {
            Ok(()) => println!("saved {}", path.display()),
            Err(e) => eprintln!("failed to save {}: {e}", path.display()),
        }
        for (a, b) in report.touching(tero_ui::tokens::form::MIN_GAP) {
            println!(
                "touching {name} @{}x{}: {:.0},{:.0} {:.0}x{:.0} / {:.0},{:.0} {:.0}x{:.0}",
                size.width, size.height, a.x, a.y, a.width, a.height, b.x, b.y, b.width, b.height
            );
        }
        for m in report.misaligned() {
            println!("misaligned {name} @{}x{}: {m}", size.width, size.height);
        }
        for r in report.spills {
            println!(
                "overflow {name} @{}x{}: x {:.0} w {:.0} (y {:.0} h {:.0})",
                size.width, size.height, r.x, r.width, r.y, r.height
            );
        }
        for s in report.scrolls {
            let b = s.bounds;
            println!(
                "scroll {name} @{}x{}: x {:.0} y {:.0} w {:.0} h {:.0}, content {:.0}: {}",
                size.width,
                size.height,
                b.x,
                b.y,
                b.width,
                b.height,
                s.content.height,
                if s.scrolls() { "scrolls" } else { "fits" }
            );
        }
    }
    if let Some(s) = app.shooter_mut() {
        s.canvas = Some(canvas);
    }
}

/// Off-screen captures are drawn at Retina density.
const SCALE: f32 = 2.0;

/// `TERO_SHOT_SCALE=1` draws at 1x, to compare with a 1x display.
fn scale() -> f32 {
    std::env::var("TERO_SHOT_SCALE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(SCALE)
}

fn save_png(
    path: &std::path::Path,
    width: u32,
    height: u32,
    rgba: &[u8],
) -> Result<(), Box<dyn std::error::Error>> {
    let file = std::fs::File::create(path)?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), width, height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()?.write_image_data(rgba)?;
    Ok(())
}

/// `TERO_SHOT_SIZE=<w>x<h>`: the window size for a screenshot run, so every
/// screen can be checked at each breakpoint.
pub fn window_size() -> Option<iced::Size> {
    let v = std::env::var("TERO_SHOT_SIZE").ok()?;
    parse_size(&v)
}

/// Where a QA run puts the window, from `TERO_SHOT_AT=x,y` (logical
/// points on the desktop), so it can be captured on a chosen display.
pub fn window_position() -> Option<iced::Point> {
    let v = std::env::var("TERO_SHOT_AT").ok()?;
    let (x, y) = v.split_once(',')?;
    Some(iced::Point::new(
        x.trim().parse().ok()?,
        y.trim().parse().ok()?,
    ))
}

fn parse_size(v: &str) -> Option<iced::Size> {
    let (w, h) = v.split_once('x')?;
    Some(iced::Size::new(
        w.trim().parse().ok()?,
        h.trim().parse().ok()?,
    ))
}

#[cfg(test)]
mod tests {
    use super::parse_size;

    #[test]
    fn sizes_parse_as_width_x_height() {
        assert_eq!(parse_size("900x600"), Some(iced::Size::new(900.0, 600.0)));
        assert_eq!(
            parse_size("1280 x 800"),
            Some(iced::Size::new(1280.0, 800.0))
        );
        assert_eq!(parse_size("900"), None);
        assert_eq!(parse_size("wide"), None);
    }
}

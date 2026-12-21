//! Session tabs: each tab is a workspace of one or more split panes.
use super::connecting;
use crate::app::AwayMessage;
use crate::app::{
    AiMessage, CopyAnswer, LOCAL_LABEL, MenuFor, Message, SplitTo, link_icon, link_words, opening,
};
use crate::assist::{self, Use};
use crate::keymap::{self, Action, Platform};
use crate::look;
use crate::net::Transport;
use crate::screen::{appearance, settings};
use crate::session::{self, Find, Phase, Session, SessionId, Status};
use crate::workspace::{Dragged, DropAt, TabId, Tabs, Workspace};
use iced::keyboard::{Key, key::Named};
use iced::widget::pane_grid::{self, PaneGrid};
use iced::widget::tooltip::Position;
use iced::widget::{column, container, row, rule, space};
use iced::{Length, alignment};
use std::time::Instant;
use tero_core::Safe;
use tero_core::appearance::LookOverride;
use tero_core::safe::Lookup;
use tero_core::settings::Settings;
use tero_term::TerminalView;
use tero_ui::components::{
    ANEW_KEYS, Activity, Button, ChallengeCard, ChromeTab, FindBar, Hop, HostKeyCard, ListRow,
    MenuEntry, MenuItem, PaneChoice, PanelTab, Presence, SecretCard, Size, StepState, Stop,
    TextField, TileSize, button_row, centered_scroll, challenge_card, check, chrome_toggle,
    chrome_unavailable, code_block, empty_state, field_row, field_rows, form_card, glimpse,
    host_key_card, link_hint, pane_frame, pane_header, pane_switcher, panel_disclosure,
    panel_section, panel_title, progress_line, quiet_tile, rail_color, route, route_line, scroll,
    search_field, secret_card, session_bar, session_divider, session_question, side_panel, status,
    steps, tile, tip, typography,
};
use tero_ui::drag::{self, Zone, Zones};
use tero_ui::style::{button::Class as Btn, container::Class as Box_, text::Class as TextClass};
use tero_ui::{Element, Icon, Theme, Tone, tokens};
use uuid::Uuid;

/// What the sessions screen draws from, besides the tabs themselves.
#[derive(Clone, Copy)]
pub struct Context<'a> {
    pub sessions: &'a [Session],
    pub safe: Lookup<'a>,
    pub side_panel: bool,
    pub side_tab: SideTab,
    pub snippet_query: &'a str,
    /// Whether the focused terminal receives keystrokes (no dialog open).
    pub keyboard: bool,
    /// The app-wide terminal look, which each host's own look sits on.
    pub settings: &'a Settings,
    pub theme: &'a Theme,
    /// Monospace families installed on this computer (side panel picker).
    pub installed_fonts: &'a [String],
    /// The tab or pane being dragged, if any.
    pub drag: Option<Dragged>,
    /// A question for one session, asked inside its pane.
    pub asking: Option<Asking<'a>>,
    /// AI is switched on, and the clock its blocks move by.
    pub ai_on: bool,
    pub ai_t: f32,
    /// Whether the model can answer, once looked at.
    pub ai_status: Option<tero_ai::Availability>,
}

/// A question a connecting session waits on, asked in its own pane
/// instead of a dialog over the window.
#[derive(Clone, Copy)]
pub struct Asking<'a> {
    pub session: SessionId,
    pub question: Question<'a>,
}

#[derive(Clone, Copy)]
pub enum Question<'a> {
    HostKey {
        host: &'a str,
        port: u16,
        algorithm: &'a str,
        fingerprint: &'a str,
        changed: bool,
    },
    Secret {
        /// "Password" or "Passphrase".
        what: &'static str,
        /// Whose: user@host, or the key's file.
        whose: &'a str,
        value: &'a str,
        remember: bool,
    },
    /// The server's sign-in questions (2FA), one answer per prompt.
    Challenge {
        challenge: &'a tero_core::Challenge,
        answers: &'a [String],
    },
}

impl Context<'_> {
    /// Whether session `s` may use AI.
    pub fn ai_use(&self, s: &Session) -> Use {
        assist::allowed(self.ai_on, s.host, self.safe)
    }

    /// The active drag, if it may be dropped `at`: what a drop target
    /// there should light up for.
    fn accepts(&self, tabs: &Tabs, at: DropAt) -> Option<Dragged> {
        self.drag.filter(|d| tabs.accepts(*d, at))
    }
}

pub fn view<'a>(tabs: &'a Tabs, cx: Context<'a>) -> Element<'a, Message> {
    let Context {
        sessions,
        side_panel,
        ..
    } = cx;
    let find = |id: SessionId| sessions.iter().find(|s| s.id == id);
    let Some((tab, current)) = tabs
        .active()
        .and_then(|t| t.focused().and_then(find).map(|s| (t, s)))
    else {
        return empty_state(
            Icon::Terminal,
            "No open sessions",
            "Pick a host and connect. Split a tab to work on several servers side by side.",
            Some(
                Button::primary("Browse hosts")
                    .icon(Icon::Host)
                    .on_press(Message::Navigate(crate::app::Screen::Hosts))
                    .into(),
            ),
        );
    };

    let main: Element<'a, Message> = if tab.is_split() {
        split_view(tabs, tab, cx)
    } else {
        container(pane_target(
            tabs,
            current,
            cx,
            pane_body(current, cx, cx.keyboard, true),
        ))
        .padding(tokens::space::MD)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    };
    let mut body = row![main];
    if side_panel {
        // The panel floats beside the pane, with the pane's own margin.
        body = body.push(
            container(side(current, cx))
                .padding(tokens::inset::SIDE_PANEL)
                .height(Length::Fill),
        );
    }

    // The terminal runs to the window's edge: the session's
    // state lives on its tab and in the panel's Host page.
    body.height(Length::Fill).into()
}

/// One chrome tab per workspace, named after its focused session; `in_front`
/// is whether the sessions screen is showing.
/// A tab's title: its focused session's label, and a tail that is never
/// cut: the session's number while another shares its label, "+n" for
/// the other panes.
pub fn tab_title(w: &Workspace, sessions: &[Session]) -> Option<(String, String)> {
    let lead = w.focused()?;
    let lead = sessions.iter().find(|s| s.id == lead)?;
    let tail = [
        lead.tag(sessions),
        (w.sessions().count() > 1).then(|| format!("+{}", w.sessions().count() - 1)),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" ");
    Some((lead.label.clone(), tail))
}

/// [`tab_title`] in one line.
pub fn tab_title_line(w: &Workspace, sessions: &[Session]) -> Option<String> {
    let (label, tail) = tab_title(w, sessions)?;
    Some(if tail.is_empty() {
        label
    } else {
        format!("{label} {tail}")
    })
}

pub fn chrome_tabs<'a>(
    tabs: &'a Tabs,
    cx: Context<'a>,
    in_front: bool,
) -> Vec<(TabId, ChromeTab<'a, Message>)> {
    let find = |id: SessionId| cx.sessions.iter().find(|s| s.id == id);
    let active = tabs.active().map(|t| t.id);
    tabs.iter()
        .filter_map(|w| {
            let lead = w.focused().and_then(find)?;
            let (label, tail) = tab_title(w, cx.sessions)?;
            let mut tab = ChromeTab::new(label, Message::SelectTab(w.id))
                .tail(tail)
                .session()
                .active(in_front && active == Some(w.id))
                .on_close(Message::CloseTab(w.id));
            match lead.host.and_then(|h| cx.safe.host(h)) {
                Some(h) => tab = tab.icon(super::host_glyph(h)),
                None if lead.is_local() => tab = tab.icon(Icon::Terminal),
                None => {}
            }
            tab = tab.activity(tab_activity(w, cx.sessions));
            if tab_presence(w, cx.sessions) == Presence::Failed {
                tab = tab.tone(Tone::Danger);
            }
            Some((w.id, tab))
        })
        .collect()
}

/// A drawn chrome tab made draggable: a tab takes a dragged tab (reorder)
/// or pane (join that tab), the half it lands on deciding the side; right-
/// click opens its menu.
pub fn tab_handle<'a>(
    tabs: &'a Tabs,
    cx: Context<'a>,
    id: TabId,
    item: Element<'a, Message>,
) -> Element<'a, Message> {
    let accepts = cx
        .accepts(tabs, DropAt::Tab(id, Zone::Left))
        .or(cx.accepts(tabs, DropAt::Tab(id, Zone::Right)));
    // A drag that rests on another tab brings it to the front, so the drag
    // can go on into one of its panes and split it.
    let target = drag::target(item, accepts, Zones::Sides, move |d, z| {
        Message::Drop(d, DropAt::Tab(id, z))
    })
    .on_rest(Message::SelectTab(id));
    let handle = drag::source(target, Dragged::Tab(id), Message::Drag)
        .on_menu(move |p| Message::OpenMenu(MenuFor::Tab(id), p));
    container(handle).id(tab_mark(id)).into()
}

/// Ask AI in the title bar, by its layout id.
pub const ASK_BUTTON: &str = "ask-ai";

const NEVER_SENT: &str = "This host is set to never send output to AI";

/// The find bar's field, to give it the keyboard when it opens.
pub const FIND_FIELD: &str = "terminal-find";

/// The id a tab's handle is laid out under, to find it on screen.
pub fn tab_mark(id: TabId) -> iced::widget::Id {
    iced::widget::Id::from(format!("tab-{id}"))
}

/// The id a pane's card is laid out under, to find it on screen.
pub fn pane_mark(id: SessionId) -> iced::widget::Id {
    iced::widget::Id::from(format!("pane-{id}"))
}

/// The free chrome after the tabs: dropping a tab or pane there opens it
/// in a new tab.
pub fn new_tab_drop<'a>(
    tabs: &'a Tabs,
    cx: Context<'a>,
) -> impl Fn(Element<'a, Message>) -> Element<'a, Message> {
    move |space| {
        drag::target(
            space,
            cx.accepts(tabs, DropAt::NewTab),
            Zones::Whole,
            |d, _| Message::Drop(d, DropAt::NewTab),
        )
        .hint(|_| "Move to new tab".to_owned())
        .into()
    }
}

/// The tab's dot: the most pressing state of its panes (failed, then
/// waiting for you, then connecting, then live).
/// The most pressing activity of a tab's sessions.
fn tab_activity(w: &Workspace, sessions: &[Session]) -> Option<Activity> {
    let marks = w
        .sessions()
        .filter_map(|id| sessions.iter().find(|s| s.id == id))
        .filter_map(|s| s.marks.shown(crate::activity::running(&s.terminal)));
    Activity::first(marks)
}

fn tab_presence(w: &Workspace, sessions: &[Session]) -> Presence {
    let states: Vec<Presence> = w
        .sessions()
        .filter_map(|id| sessions.iter().find(|s| s.id == id))
        .map(|s| s.status.presence())
        .collect();
    [
        Presence::Failed,
        Presence::NeedsYou,
        Presence::Working,
        Presence::Live,
    ]
    .into_iter()
    .find(|p| states.contains(p))
    .unwrap_or_default()
}

/// A pane as a drop target: a dragged tab or pane splits it on the side
/// the pointer is nearest; a pane of the same tab dropped in the middle
/// swaps with it.
fn pane_target<'a>(
    tabs: &'a Tabs,
    s: &'a Session,
    cx: Context<'a>,
    body: Element<'a, Message>,
) -> Element<'a, Message> {
    let id = s.id;
    let accepts = [Zone::Left, Zone::Center]
        .into_iter()
        .find_map(|z| cx.accepts(tabs, DropAt::Pane(id, z)));
    let center = cx
        .drag
        .is_some_and(|d| tabs.accepts(d, DropAt::Pane(id, Zone::Center)));
    let target = drag::target(body, accepts, Zones::Edges { center }, move |d, z| {
        Message::Drop(d, DropAt::Pane(id, z))
    })
    .hint(drag::split_hint);
    container(target).id(pane_mark(id)).into()
}

fn split_view<'a>(tabs: &'a Tabs, tab: &'a Workspace, cx: Context<'a>) -> Element<'a, Message> {
    let Context {
        sessions,
        safe,
        keyboard,
        ..
    } = cx;
    let tab_id = tab.id;
    let maximized = tab.panes.maximized().is_some();
    let grid = PaneGrid::new(&tab.panes, move |pane, id, _| {
        let focused = pane == tab.focus;
        let Some(s) = sessions.iter().find(|s| s.id == *id) else {
            return pane_grid::Content::new(space());
        };
        let host = s.host.and_then(|h| safe.host(h));
        // "ssh, <user>"; a title the shell set wins.
        let detail = s.title.clone().or_else(|| match host {
            Some(h) => Some(format!("ssh, {}", h.username)),
            None => s.is_local().then(|| "local".to_owned()),
        });
        let action = |icon: Icon, label: &'a str, msg: Message| -> Element<'a, Message> {
            tip(
                Button::icon_only(icon)
                    .size(Size::Sm)
                    .class(Btn::Ghost)
                    .on_press(msg),
                label,
                Position::Bottom,
            )
        };
        let mut actions: Vec<Element<'a, Message>> = vec![];
        if tab.broadcast && s.is_live() {
            actions.push(tip(
                Icon::Broadcast.view(tokens::icon::SM, TextClass::Tone(Tone::Warning)),
                "Receiving broadcast",
                Position::Bottom,
            ));
        }
        actions.push(action(
            if maximized {
                Icon::Restore
            } else {
                Icon::Focus
            },
            if maximized {
                "Back to all panes  ⌘⇧M"
            } else {
                "Focus on this pane  ⌘⇧M"
            },
            Message::ToggleMaximize,
        ));
        actions.push(action(Icon::Close, "Close  ⌘W", Message::ClosePane(*id)));
        let session = *id;
        let glyph = host.map_or(Icon::Terminal.into(), super::host_glyph);
        // The header is the pane's handle: drag it to move the pane, right-
        // click it for the pane's menu.
        let header = drag::source(
            pane_header(glyph, s.name(sessions), detail, focused, actions),
            Dragged::Pane(session),
            Message::Drag,
        )
        .on_menu(move |p| Message::OpenMenu(MenuFor::Pane(session), p))
        .grab_cursor(true);
        // The card: the pane's own scheme fills it and colours its frame
        // (the accent while focused).
        let body = container(pane_body(s, cx, keyboard && focused, false))
            .padding(
                iced::Padding::ZERO
                    .left(tokens::inset::PANE_HEADER[1])
                    .right(tokens::inset::PANE_HEADER[1])
                    .bottom(tokens::space::XS),
            )
            .height(Length::Fill);
        let card = container(column![header, body])
            .width(Length::Fill)
            .height(Length::Fill)
            .class(Box_::Pane { focused });
        let card = tero_ui::wear(pane_theme(s, cx), card);
        pane_grid::Content::new(pane_target(tabs, s, cx, card))
    })
    .spacing(tokens::space::SM)
    .min_size(tokens::layout::PANE_MIN_HEIGHT)
    .on_click(move |p| Message::FocusPane(tab_id, p))
    .on_resize(tokens::space::SM, move |e| Message::ResizePane(tab_id, e));
    // Focus mode: one pane large, the tab's others a click away above it.
    let switcher = maximized.then(|| {
        let panes = tab
            .reading_order()
            .into_iter()
            .filter_map(|p| {
                let s = sessions.iter().find(|s| Some(&s.id) == tab.panes.get(p))?;
                Some(PaneChoice {
                    presence: s.status.presence(),
                    name: s.name(sessions).into(),
                    shown: p == tab.focus,
                    on_press: Message::FocusOnPane(tab_id, p),
                })
            })
            .collect();
        pane_switcher(panes)
    });
    container(
        column![switcher, grid]
            .spacing(tokens::space::SM)
            .height(Length::Fill),
    )
    .padding(tokens::space::SM)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

/// The app theme a pane wears: derived from its own terminal scheme.
fn pane_theme(s: &Session, cx: Context<'_>) -> tero_ui::Theme {
    let look = look::for_host(cx.settings, s.host.and_then(|h| cx.safe.host(h)));
    cx.theme.for_session(&look::style(&look, cx.theme).colors)
}

/// What one session shows: its terminal, or its connection state.
/// `framed`: draw the sunken frame (single pane); split panes already have one.
fn pane_body<'a>(
    s: &'a Session,
    cx: Context<'a>,
    keyboard: bool,
    framed: bool,
) -> Element<'a, Message> {
    let safe = cx.safe;
    let id = s.id;
    match &s.status {
        Status::Connected | Status::Closed(_) | Status::Away(_) => {
            let mut shown = look::for_host(cx.settings, s.host.and_then(|h| safe.host(h)));
            shown.font_size = session::zoomed(shown.font_size, s.zoom);
            let look = look::style(&shown, cx.theme);
            let used = cx.ai_use(s);
            let offers = s.ai.key_runs().is_some() && !s.terminal.full_screen();
            let escapes = s.ai.takes_escape() && !s.terminal.full_screen();
            // What stands between its lines is the terminal's own.
            let theme = cx.theme.in_terminal(&look.colors);
            let ai = super::ai::shown(s, cx, &theme, look);
            let dividers = s
                .dividers
                .iter()
                .filter(|(b, _)| s.terminal.has_block(*b))
                .map(|(b, words)| {
                    let line = container(session_divider(words.as_str()))
                        .padding([tokens::space::SM, tokens::space::LG]);
                    (*b, line.into())
                });
            let between = ai
                .blocks
                .into_iter()
                .chain(dividers)
                .map(|(b, e)| (b, tero_ui::wear(theme.clone(), e)));
            let view = TerminalView::new(
                &s.terminal,
                move |b| Message::Session(id, session::Message::Input(b)),
                move |c, r| Message::Session(id, session::Message::Resize(c, r)),
            )
            .on_scroll(move |l| Message::Session(id, session::Message::Scroll(l)))
            .on_select(move |c| Message::Session(id, session::Message::Select(c)))
            .on_menu(move |p| Message::OpenMenu(MenuFor::Terminal(id), p))
            .on_link(move |e| Message::Link(id, e))
            .blocks(between, move |b, rows| {
                Message::Session(id, session::Message::Measured(b, rows))
            })
            .over(ai.marks)
            .rails(ai.rails, rail_color(&theme))
            .takes(move |key, mods, text| super::ai::key(s, used, key, mods, text).map(Message::Ai))
            .style(look)
            .leaves(move |key, mods| {
                let escape = *key == Key::Named(Named::Escape) && mods.is_empty();
                keymap::taken_from_terminal(Platform::CURRENT, key, mods, offers)
                    || (escape && escapes)
            })
            .alt_is_meta(Platform::CURRENT == Platform::Other)
            .focused(keyboard && s.takes_keys());
            let mut col = column![].spacing(tokens::space::SM);
            if let Some(f) = &s.find {
                let find = move |m: Find| Message::Session(id, session::Message::Find(m));
                col = col.push(FindBar {
                    id: FIND_FIELD,
                    query: &f.query,
                    missing: f.found == Some(false),
                    on_input: Box::new(move |q| find(Find::Query(q))),
                    on_older: find(Find::Step(false)),
                    on_newer: find(Find::Step(true)),
                    on_close: find(Find::Close),
                    on_focus: find(Find::Typing(true)),
                });
            }
            let asked = cx.asking.filter(|a| a.session == id);
            // A question a try waits on, other than a password (which the
            // foot asks), stands over the terminal.
            let try_question = asked
                .filter(|a| !matches!(a.question, Question::Secret { .. }))
                .filter(|_| s.is_away())
                .map(|a| question(a.question));
            // A program asking to copy, while its shell is live.
            let copy = s
                .copy_ask
                .as_deref()
                .filter(|_| s.status == Status::Connected)
                .map(|text| copy_question(s, text));
            let over = try_question.or(copy).map(|q| {
                container(q)
                    .padding(tokens::space::MD)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(alignment::Horizontal::Right)
                    .align_y(alignment::Vertical::Bottom)
            });
            // A program's progress runs along the pane's top.
            let line = s.terminal.progress().map(|p| {
                container(progress_line(crate::activity::progress(p)))
                    .padding([0.0, tokens::radius::LG])
                    .width(Length::Fill)
            });
            // ⌘ held over a link: where it goes, in the top right corner.
            let hint = s
                .link_hover
                .as_ref()
                .and_then(|l| opening(&l.target, s.is_local()))
                .map(|o| {
                    container(link_hint(link_icon(&o), link_words(&o)))
                        .padding(tokens::space::SM)
                        .width(Length::Fill)
                        .align_x(alignment::Horizontal::Right)
                });
            let mut layers: Vec<Element<'a, Message>> = vec![view.into()];
            layers.extend(line.map(Into::into));
            layers.extend(hint.map(Into::into));
            layers.extend(over.map(Into::into));
            let term: Element<'a, Message> = iced::widget::Stack::with_children(layers).into();
            let body: Element<'a, Message> = match foot(s, cx, asked) {
                Some(f) => column![container(term).height(Length::Fill), f].into(),
                None => term,
            };
            col = col.push(pane_frame(body, framed));
            col.into()
        }
        Status::Connecting | Status::NeedsInput => connect_view(s, cx, framed, None),
        Status::Failed(err) => connect_view(s, cx, framed, Some(err)),
    }
}

/// A program in `s` asks to copy `text`: how much, a glimpse of it, and
/// your answers. "Always allow" only where there is a host to keep it.
fn copy_question<'a>(s: &Session, text: &str) -> Element<'a, Message> {
    let id = s.id;
    let answer = move |a| Message::CopyAnswer(id, a);
    let mut answers = vec![
        Button::primary("Allow")
            .size(Size::Md)
            .on_press(answer(CopyAnswer::Allow))
            .into(),
    ];
    if s.host.is_some() {
        answers.push(
            Button::secondary("Always allow for this host")
                .size(Size::Md)
                .on_press(answer(CopyAnswer::AlwaysAllow))
                .into(),
        );
    }
    answers.push(
        Button::ghost("Don't allow")
            .size(Size::Md)
            .on_press(answer(CopyAnswer::Refuse))
            .into(),
    );
    session_question(
        format!(
            "{} wants to copy {} to your clipboard.",
            s.label,
            tero_ui::format::bytes(text.len() as u64)
        ),
        Some(glimpse(text, COPY_GLIMPSE_LINES, COPY_GLIMPSE_WIDTH)),
        answers,
    )
}

/// How much of what a program would copy the question shows.
const COPY_GLIMPSE_LINES: usize = 3;
const COPY_GLIMPSE_WIDTH: usize = 48;

/// The way to `s`'s server, small, each hop as `hops` says (this
/// computer first).
fn way_line<'a>(s: &Session, cx: Context<'_>, hops: Vec<Hop>) -> Element<'a, Message> {
    let chain = s
        .host
        .and_then(|h| cx.safe.chain(h).ok())
        .unwrap_or_default();
    let mut stops = vec![Stop {
        glyph: Icon::ThisComputer.into(),
        tone: Tone::Accent,
        label: "This computer".to_owned(),
        hop: hops.first().copied().unwrap_or(Hop::Reached),
    }];
    for (h, hop) in chain.iter().zip(hops.into_iter().skip(1)) {
        stops.push(Stop {
            glyph: super::host_glyph(h),
            tone: super::host_tone(h),
            label: h.label.clone(),
            hop,
        });
    }
    route_line(stops)
}

/// The foot of a pane that isn't live: the way to the server, where it
/// broke, what is happening and what can be done. `None` while live.
fn foot<'a>(
    s: &'a Session,
    cx: Context<'a>,
    asked: Option<Asking<'a>>,
) -> Option<Element<'a, Message>> {
    let id = s.id;
    let btn = |b: Button<'a, Message>, m: Message| -> Element<'a, Message> {
        b.size(Size::Md).on_press(m).into()
    };
    let stop = || btn(Button::ghost("Stop"), Message::Away(AwayMessage::Stop(id)));
    let reconnect = || {
        btn(
            Button::secondary("Reconnect").icon(Icon::Connect),
            Message::Reconnect(id),
        )
    };
    match &s.status {
        Status::Away(away) => {
            let chain_len = s
                .host
                .and_then(|h| cx.safe.chain(h).ok())
                .map_or(0, |c| c.len());
            let seen: Vec<_> = s.steps.iter().map(|(step, _)| step.clone()).collect();
            let plan = s
                .host
                .and_then(|h| cx.safe.chain(h).ok())
                .map(|c| connecting::plan(&c))
                .unwrap_or_default();
            let now = connecting::current(&plan, &seen);
            let lead = way_line(s, cx, connecting::away_hops(chain_len, now, away));
            let host = s.label.as_str();
            let (words, field, actions) = match away.now {
                Phase::Waiting(_) if away.retry.local => {
                    (away.words(host, Instant::now()), None, vec![stop()])
                }
                Phase::Waiting(_) => (
                    away.words(host, Instant::now()),
                    None,
                    vec![
                        btn(
                            Button::secondary("Reconnect now"),
                            Message::Away(AwayMessage::Now(id)),
                        ),
                        stop(),
                    ],
                ),
                Phase::Trying => (away.words(host, Instant::now()), None, vec![stop()]),
                Phase::AskingYou => match asked.map(|a| a.question) {
                    Some(Question::Secret {
                        what,
                        value,
                        remember,
                        ..
                    }) => (
                        format!("Enter the {} to reconnect.", what.to_lowercase()),
                        Some(
                            row![
                                TextField::new(what, value)
                                    .secure(true)
                                    .on_input(Message::SecretInput)
                                    .on_submit(Message::SecretSubmit),
                                check("Remember", remember, Message::SecretRemember),
                            ]
                            .spacing(tokens::space::MD)
                            .align_y(alignment::Vertical::Center)
                            .into(),
                        ),
                        vec![
                            btn(Button::primary("Reconnect"), Message::SecretSubmit),
                            stop(),
                        ],
                    ),
                    _ => (away.words(host, Instant::now()), None, vec![stop()]),
                },
                Phase::Stopped(_) => (away.words(host, Instant::now()), None, vec![reconnect()]),
            };
            Some(session_bar(lead, words, field, actions))
        }
        Status::Closed(ending) => {
            let glyph = match s.host.and_then(|h| cx.safe.host(h)) {
                Some(h) => super::host_glyph(h),
                None => Icon::ThisComputer.into(),
            };
            Some(session_bar(
                quiet_tile(glyph, TileSize::Xs),
                ending.words(),
                None,
                vec![reconnect()],
            ))
        }
        _ => None,
    }
}

/// Connecting, waiting for the user, or failed: the way to the server
/// (this computer, each jump host, the server) lighting up hop by hop,
/// any question the connection waits on, asked right here, then every
/// step with where it stands and how long it took; on failure the error,
/// what to do next and a log to copy.
fn connect_view<'a>(
    s: &'a Session,
    cx: Context<'a>,
    framed: bool,
    error: Option<&'a str>,
) -> Element<'a, Message> {
    pane_frame(centered_scroll(move || connect_body(s, cx, error)), framed).into()
}

fn connect_body<'a>(
    s: &'a Session,
    cx: Context<'a>,
    error: Option<&'a str>,
) -> Element<'a, Message> {
    let safe = cx.safe;
    let host = s.host.and_then(|h| safe.host(h));
    let chain = s.host.and_then(|h| safe.chain(h).ok()).unwrap_or_default();
    let plan = connecting::plan(&chain);
    let seen: Vec<_> = s.steps.iter().map(|(step, _)| step.clone()).collect();
    let now = connecting::current(&plan, &seen);
    let times = connecting::durations(&s.steps);
    let rows: Vec<_> = connecting::rows(&plan, &seen, &s.status)
        .into_iter()
        .zip(&plan)
        .map(|((label, state), step)| {
            let took = (state == StepState::Done)
                .then(|| times.iter().find(|(t, _)| t == step))
                .flatten()
                .map(|(_, d)| tero_ui::format::seconds(*d));
            (label, state, took)
        })
        .collect();

    // The way there.
    let hops = connecting::hops(chain.len(), now, &s.status);
    let mut stops = vec![Stop {
        glyph: Icon::ThisComputer.into(),
        tone: Tone::Accent,
        label: "This computer".to_owned(),
        hop: Hop::Reached,
    }];
    for (h, hop) in chain.iter().zip(hops) {
        stops.push(Stop {
            glyph: super::host_glyph(h),
            tone: super::host_tone(h),
            label: h.label.clone(),
            hop,
        });
    }

    let title = match error {
        Some(_) => format!("Couldn't connect to {}", s.label),
        None => format!("Connecting to {}", s.label),
    };
    let head = column![
        typography::fit(title, typography::Type::LABEL, TextClass::Primary),
        typography::mono_fit(
            host.map(super::hosts::address).unwrap_or_default(),
            tokens::text::SMALL,
            TextClass::Muted,
        ),
    ]
    .spacing(tokens::space::HAIRLINE);

    let mut col = column![route(stops), head].spacing(tokens::form::SECTION_GAP);
    let asked = cx.asking.filter(|a| a.session == s.id);
    if let Some(a) = asked {
        col = col.push(question(a.question));
    }
    col = col.push(steps(rows));
    col = match error {
        Some(err) => col
            .push(form_card(
                column![
                    row![
                        typography::small(connecting::explain(&chain, &plan[now], err))
                            .class(TextClass::Primary)
                            .wrapping(iced::widget::text::Wrapping::Word)
                            .width(Length::Fill),
                        tip(
                            Button::icon_only(Icon::Copy)
                                .size(Size::Sm)
                                .on_press(Message::Copy(
                                    log(s, &plan, err),
                                    "The connection log is on the clipboard."
                                )),
                            "Copy the log",
                            iced::widget::tooltip::Position::Top,
                        ),
                    ]
                    .spacing(tokens::space::SM),
                    code_block(typography::mono_small(err).class(TextClass::Muted)),
                ]
                .spacing(tokens::space::SM),
            ))
            .push(button_row([
                Button::secondary("Close")
                    .on_press(Message::ClosePane(s.id))
                    .into(),
                Button::secondary("Edit host")
                    .icon(Icon::Edit)
                    .on_press_maybe(s.host.map(Message::EditHost))
                    .into(),
                Button::primary("Retry")
                    .icon(Icon::Connect)
                    .on_press(Message::Reconnect(s.id))
                    .into(),
            ])),
        // A question carries its own Cancel: one is enough.
        None if asked.is_some() => col,
        None => col.push(button_row([Button::secondary("Cancel")
            .on_press(Message::ClosePane(s.id))
            .into()])),
    };
    container(col)
        .width(tokens::layout::CONNECT_WIDTH)
        .padding(tokens::space::XL)
        .into()
}

/// The connection's story as text: each step and how long it took, then
/// the error. For pasting into a ticket or a chat.
fn log(s: &Session, plan: &[crate::net::Step], err: &str) -> String {
    let seen: Vec<_> = s.steps.iter().map(|(step, _)| step.clone()).collect();
    let times = connecting::durations(&s.steps);
    let mut out = format!("Tero: connecting to {}\n", s.label);
    for (label, state) in connecting::rows(plan, &seen, &s.status) {
        let mark = match state {
            StepState::Done => "ok  ",
            StepState::Failed => "FAIL",
            StepState::Now | StepState::Waiting => "... ",
            StepState::Ahead => "    ",
        };
        out.push_str(&format!("[{mark}] {label}\n"));
    }
    for (step, d) in times {
        out.push_str(&format!("  {step:?}: {}\n", tero_ui::format::seconds(d)));
    }
    out.push_str(&format!("Error: {err}\n"));
    out
}

/// A question the connection waits on, as a card in the pane.
fn question(q: Question<'_>) -> Element<'_, Message> {
    match q {
        Question::HostKey {
            host,
            port,
            algorithm,
            fingerprint,
            changed,
        } => host_key_card(HostKeyCard {
            address: format!("{host}:{port}"),
            algorithm,
            fingerprint,
            changed,
            on_trust: Message::HostKeyAnswer(true),
            on_cancel: Message::HostKeyAnswer(false),
        }),
        Question::Secret {
            what,
            whose,
            value,
            remember,
        } => secret_card(SecretCard {
            what,
            whose,
            value,
            remember,
            on_input: Message::SecretInput,
            on_remember: Message::SecretRemember,
            on_submit: Message::SecretSubmit,
            on_cancel: Message::PromptCancel,
        }),
        Question::Challenge { challenge, answers } => challenge_card(ChallengeCard {
            name: &challenge.name,
            host: &challenge.host,
            instructions: &challenge.instructions,
            prompts: challenge
                .prompts
                .iter()
                .map(|p| (p.text.as_str(), p.echo))
                .collect(),
            answers,
            on_input: Message::ChallengeInput,
            on_submit: Message::ChallengeSubmit,
            on_cancel: Message::PromptCancel,
        }),
    }
}

/// The tab in front's own controls, at the right of the chrome:
/// broadcast (only while split) and the side panel. Splitting
/// lives in the pane menus and shortcuts (⌘D, ⌘⇧D).
pub fn chrome_tools<'a>(tabs: &'a Tabs, cx: Context<'a>) -> Option<Element<'a, Message>> {
    let tab = tabs.active()?;
    let mut r = row![]
        .spacing(tokens::space::XS)
        .align_y(alignment::Vertical::Center);
    if tab.is_split() {
        r = r.push(chrome_toggle(
            Icon::Broadcast,
            if tab.broadcast {
                "Broadcasting to all panes"
            } else {
                "Type in all panes at once  ⌘B"
            },
            tab.broadcast,
            Message::ToggleBroadcast,
        ));
    }
    if let Some(s) = tab
        .focused()
        .and_then(|id| cx.sessions.iter().find(|s| s.id == id))
    {
        match (cx.ai_use(s), s.is_live()) {
            (Use::Off, _) => {}
            (Use::Never, _) => {
                r = r.push(chrome_unavailable(Icon::Sparkle, NEVER_SENT));
            }
            (Use::Allowed, false) => {
                r = r.push(chrome_unavailable(
                    Icon::Sparkle,
                    "Ask AI works once the session is connected",
                ));
            }
            (Use::Allowed, true) => {
                r = r.push(
                    container(chrome_toggle(
                        Icon::Sparkle,
                        "Ask AI  ⌘I",
                        s.ai.asking(),
                        Message::Ai(AiMessage::Ask),
                    ))
                    .id(ASK_BUTTON),
                );
            }
        }
    }
    r = r.push(chrome_toggle(
        Icon::SidePanel,
        "Theme, snippets and host  ⌘.",
        cx.side_panel,
        Message::ToggleSidePanel,
    ));
    Some(r.into())
}

/// The pages of the session side panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SideTab {
    /// This host's terminal look.
    #[default]
    Look,
    /// [`SideTab::Look`] with its Font section open (font, size, line
    /// height, cursor).
    Font,
    Snippets,
    /// The host: address, sign-in, tunnels.
    Host,
}

impl SideTab {
    /// The strip tab that stays lit while this page shows.
    fn strip(self) -> Self {
        match self {
            SideTab::Font => SideTab::Look,
            t => t,
        }
    }
}

/// A local terminal has no host page: its look is the app's own.
const LOCAL_SIDE_TABS: &[PanelTab<'static, SideTab>] = &[
    PanelTab {
        value: SideTab::Snippets,
        icon: Icon::Snippet,
        label: "Snippets",
    },
    PanelTab {
        value: SideTab::Look,
        icon: Icon::Palette,
        label: "Theme",
    },
];

const SIDE_TABS: &[PanelTab<'static, SideTab>] = &[
    PanelTab {
        value: SideTab::Host,
        icon: Icon::Info,
        label: "Host",
    },
    PanelTab {
        value: SideTab::Snippets,
        icon: Icon::Snippet,
        label: "Snippets",
    },
    PanelTab {
        value: SideTab::Look,
        icon: Icon::Palette,
        label: "Theme",
    },
];

fn side<'a>(s: &'a Session, cx: Context<'a>) -> Element<'a, Message> {
    let (tabs, shown) = match (s.is_local(), cx.side_tab) {
        (true, SideTab::Host) => (LOCAL_SIDE_TABS, SideTab::Snippets),
        (true, t) => (LOCAL_SIDE_TABS, t),
        (false, t) => (SIDE_TABS, t),
    };
    let body = match shown {
        SideTab::Look | SideTab::Font => look_page(s, &cx),
        SideTab::Snippets => snippets_page(s, &cx),
        SideTab::Host => host_page(s, &cx),
    };
    side_panel(tabs, shown.strip(), Message::SideTab, body)
}

/// What the session's theme page edits: its host's look, saved on the
/// host (`Some` id), or for a local terminal the app's own terminal look
/// (`None`), as Settings → Terminal edits it.
fn host_look<'a>(s: &Session, cx: &Context<'a>) -> Option<(Option<Uuid>, appearance::Look<'a>)> {
    if s.is_local() {
        let own = &cx.settings.terminal.look;
        return Some((
            None,
            appearance::Look {
                effective: own.clone(),
                host: None,
                below: own,
                installed: cx.installed_fonts,
                theme: cx.theme,
                picker: appearance::Picker::List,
                word: "",
            },
        ));
    }
    let host = s.host.and_then(|h| cx.safe.host(h))?;
    Some((
        Some(host.id),
        appearance::Look {
            effective: look::for_host(cx.settings, Some(host)),
            host: Some(&host.appearance),
            below: &cx.settings.terminal.look,
            installed: cx.installed_fonts,
            theme: cx.theme,
            picker: appearance::Picker::List,
            word: "",
        },
    ))
}

/// The theme page: a "Font" row that opens the text settings in
/// place, then "Themes": every scheme as a row.
fn look_page<'a>(s: &'a Session, cx: &Context<'a>) -> Element<'a, Message> {
    let Some((host_id, look)) = host_look(s, cx) else {
        return space().into();
    };
    let on = move |e| match host_id {
        Some(h) => Message::HostLook(h, e),
        None => Message::Settings(settings::Message::Look(e)),
    };
    let open = cx.side_tab == SideTab::Font;
    let mut page = column![panel_disclosure(
        "Font",
        open,
        Message::SideTab(if open { SideTab::Look } else { SideTab::Font })
    )]
    .spacing(tokens::space::MD);
    if open {
        // A host's own choices can be dropped; the app's look has nothing
        // below it to fall back to.
        let reset = host_id
            .filter(|_| !look.host.is_some_and(LookOverride::is_empty))
            .map(|h| {
                Button::ghost("Reset")
                    .size(Size::Sm)
                    .on_press(Message::HostLook(h, look::LookEdit::ResetAll))
            });
        page = page.push(appearance::text_fields(&look, &on));
        if let Some(r) = reset {
            page = page.push(r);
        }
    }
    page.push(rule::horizontal(1))
        .push(
            column![panel_title("Themes"), appearance::theme_list(&look, &on)]
                .spacing(tokens::space::SM),
        )
        .into()
}

fn snippets_page<'a>(s: &'a Session, cx: &Context<'a>) -> Element<'a, Message> {
    let safe = cx.safe;
    let add = Button::icon_only(Icon::Add)
        .size(Size::Sm)
        .class(Btn::Ghost)
        .on_press(Message::Navigate(crate::app::Screen::Snippets))
        .into();
    if safe.snippets.is_empty() {
        return panel_section(
            "SNIPPETS",
            Some(add),
            typography::small("Save commands in Snippets to run them here in one click."),
        );
    }
    let query = cx.snippet_query.trim().to_lowercase();
    let mut list = column![].spacing(tokens::space::HAIRLINE);
    let mut shown = 0;
    for sn in safe.open.snippets.iter().filter(|sn| {
        query.is_empty()
            || sn.label.to_lowercase().contains(&query)
            || sn.command.to_lowercase().contains(&query)
    }) {
        shown += 1;
        let mut row = ListRow::new(Icon::Snippet, sn.label.as_str())
            .subtitle(sn.command.clone())
            .mono_subtitle();
        if s.is_live() {
            row = row
                .on_double_press(Message::RunSnippet(sn.id))
                .hover_action(
                    row![
                        Button::secondary("Paste")
                            .size(Size::Sm)
                            .on_press(Message::PasteSnippet(sn.id)),
                        Button::primary("Run")
                            .size(Size::Sm)
                            .icon(Icon::Run)
                            .on_press(Message::RunSnippet(sn.id)),
                    ]
                    .spacing(tokens::space::XS),
                );
        }
        list = list.push(row);
    }
    let body: Element<'a, Message> = if shown == 0 {
        typography::small("No snippet matches.").into()
    } else {
        list.into()
    };
    panel_section(
        "SNIPPETS",
        Some(add),
        column![
            search_field(
                "Search snippets",
                cx.snippet_query,
                Message::SnippetQuery,
                None
            ),
            body,
        ]
        .spacing(tokens::space::SM),
    )
}

fn host_page<'a>(s: &'a Session, cx: &Context<'a>) -> Element<'a, Message> {
    let safe = cx.safe;
    let Some(h) = s.host.and_then(|h| safe.host(h)) else {
        return space().into();
    };
    let head = row![
        tile(super::host_glyph(h), super::host_tone(h), TileSize::Md),
        column![
            typography::fit(
                h.label.as_str(),
                typography::Type::LABEL,
                TextClass::Primary
            ),
            typography::mono_fit(
                super::hosts::address(h),
                tokens::text::SMALL,
                TextClass::Muted
            ),
        ]
        .spacing(tokens::space::HAIRLINE)
        .width(Length::Fill),
        tip(
            Button::icon_only(Icon::Edit)
                .size(Size::Sm)
                .class(Btn::Ghost)
                .on_press(Message::EditHost(h.id)),
            "Edit host",
            Position::Bottom,
        ),
    ]
    .spacing(tokens::space::ICON_GAP)
    .align_y(alignment::Vertical::Center);

    let (sign_icon, sign_text) = super::hosts::sign_in(h, |k| safe.identity(k));
    let mut facts = vec![
        fact(Icon::User, "User", h.username.clone()),
        fact(sign_icon, "Sign in", sign_text),
    ];
    if let Some(j) = h.jump_via.and_then(|j| safe.host(j)) {
        facts.push(fact(Icon::JumpHost, "Via", j.label.clone()));
    }
    let facts = field_rows(facts);

    let mut tunnels = column![].spacing(tokens::space::HAIRLINE);
    match s.link.as_ref().and_then(Transport::ssh) {
        Some(live) if !live.tunnels.is_empty() => {
            for t in &live.tunnels {
                let (icon, tone, text, _) = super::tunnels::describe(&t.spec);
                let (sub, tone) = match &t.result {
                    Ok(_) => ("Running".to_string(), tone),
                    Err(e) => (e.clone(), Tone::Danger),
                };
                tunnels = tunnels.push(
                    ListRow::new(icon, text)
                        .icon_class(TextClass::Tone(tone))
                        .subtitle(sub),
                );
            }
        }
        _ => {
            tunnels = tunnels.push(typography::small(if h.tunnels.is_empty() {
                "No tunnels on this host."
            } else {
                "Tunnels start once connected."
            }))
        }
    }

    column![
        head,
        panel_section("SESSION", None, session_facts(s)),
        panel_section("CONNECTION", None, facts),
        panel_section("TUNNELS", None, tunnels),
    ]
    .spacing(tokens::space::LG)
    .into()
}

/// One fact about the host: icon, name, value.
fn fact<'a>(icon: Icon, name: &'a str, value: String) -> Element<'a, Message> {
    field_row(
        name,
        row![
            icon.view(tokens::icon::SM, TextClass::Muted),
            typography::fit(value, typography::Type::SMALL, TextClass::Primary),
        ]
        .spacing(tokens::space::XS)
        .align_y(alignment::Vertical::Center),
    )
}

/// The session's own state: connection, title, time connected, terminal.
fn session_facts<'a>(s: &'a Session) -> Element<'a, Message> {
    let (label, tone) = match &s.status {
        Status::Connected => ("Connected", Tone::Success),
        Status::Connecting => ("Connecting", Tone::Warning),
        Status::NeedsInput => ("Waiting for input", Tone::Warning),
        Status::Failed(_) => ("Failed", Tone::Danger),
        Status::Closed(_) => ("Closed", Tone::Neutral),
        Status::Away(a) if matches!(a.now, Phase::Stopped(_)) => ("Connection lost", Tone::Danger),
        Status::Away(_) => ("Reconnecting", Tone::Warning),
    };
    let mut facts = vec![field_row("State", status(label, tone))];
    if let Status::Away(a) = &s.status {
        facts.push(field_row("Lost", typography::small(a.lost.words())));
    }
    if let Some(p) = s.terminal.progress() {
        facts.push(field_row(
            "Progress",
            typography::small(crate::activity::progress(p).words()),
        ));
    }
    if let Some(t) = &s.title {
        facts.push(field_row(
            "Title",
            typography::fit(t.as_str(), typography::Type::SMALL, TextClass::Primary),
        ));
    }
    if s.is_live() {
        let secs = s.started.elapsed().as_secs();
        facts.push(field_row(
            "Connected",
            typography::small(format!(
                "{}:{:02}:{:02}",
                secs / 3600,
                secs / 60 % 60,
                secs % 60
            )),
        ));
    }
    facts.push(field_row(
        "Terminal",
        typography::small(format!(
            "xterm-256color · UTF-8 · {}×{}",
            s.terminal.columns(),
            s.terminal.lines()
        )),
    ));
    field_rows(facts)
}

/// Host picker for a new split pane: the same host again, or any other.
pub fn split_picker<'a>(
    picker: &'a crate::app::SplitPicker,
    safe: &'a Safe,
    current: Option<&'a Session>,
) -> Element<'a, Message> {
    let mut list = column![].spacing(tokens::space::XXS);
    if let Some(s) = current.filter(|_| picker.search.trim().is_empty()) {
        list = list.push(
            ListRow::new(
                Icon::Copy,
                if s.is_local() {
                    "Another local terminal".to_owned()
                } else {
                    format!("Another {} session", s.label)
                },
            )
            .subtitle(if s.is_local() {
                "A new shell on this computer"
            } else {
                "Same host, new connection"
            })
            .on_press(Message::SplitWith(SplitTo::Same)),
        );
    }
    if picker.search.trim().is_empty() && !current.is_some_and(Session::is_local) {
        list = list.push(
            ListRow::new(Icon::Terminal, LOCAL_LABEL)
                .subtitle("A shell on this computer")
                .on_press(Message::SplitWith(SplitTo::Local)),
        );
    }
    let mut matches = 0;
    for h in safe
        .hosts
        .iter()
        .filter(|h| super::hosts::matches_query(h, &picker.search))
    {
        matches += 1;
        list = list.push(
            ListRow::new(super::host_glyph(h), h.label.as_str())
                .icon_class(TextClass::Tone(super::host_tone(h)))
                .subtitle(super::hosts::address(h))
                .on_press(Message::SplitWith(SplitTo::Host(h.id))),
        );
    }
    if matches == 0 {
        list = list.push(typography::small("No hosts match."));
    }
    let title = match picker.axis {
        pane_grid::Axis::Vertical => "Split right",
        pane_grid::Axis::Horizontal => "Split down",
    };
    tero_ui::components::dialog(
        title,
        column![
            tero_ui::components::search_field(
                "Search hosts",
                &picker.search,
                Message::SplitSearch,
                None
            ),
            scroll(list).height(tokens::layout::PICKER_HEIGHT),
        ]
        .spacing(tokens::space::MD),
        vec![],
        Message::SplitCancel,
    )
    .into()
}

/// The context menu for a tab or a pane (other menus belong elsewhere).
pub fn menu<'a>(target: MenuFor, tabs: &'a Tabs, cx: Context<'a>) -> Option<Element<'a, Message>> {
    let sessions = cx.sessions;
    let pick = |m: Message| Message::FromMenu(Box::new(m));
    let split_items = |entries: &mut Vec<MenuEntry<'a, Message>>| {
        entries.push(
            MenuItem::new(Icon::SplitRight, "Split right…")
                .shortcut(&["⌘", "D"])
                .on_press(pick(Message::Split(pane_grid::Axis::Vertical)))
                .into(),
        );
        entries.push(
            MenuItem::new(Icon::SplitDown, "Split down…")
                .shortcut(&["⌘", "⇧", "D"])
                .on_press(pick(Message::Split(pane_grid::Axis::Horizontal)))
                .into(),
        );
    };
    let mut entries: Vec<MenuEntry<'a, Message>> = vec![];
    match target {
        MenuFor::NewHost
        | MenuFor::Tags
        | MenuFor::Safes
        | MenuFor::Group
        | MenuFor::GroupCard
        | MenuFor::LogOrder
        | MenuFor::LogSafe
        | MenuFor::Workspace(_)
        | MenuFor::File(_)
        | MenuFor::AllTabs
        | MenuFor::Sort(_)
        | MenuFor::More(_)
        | MenuFor::Host(_)
        | MenuFor::Key(_)
        | MenuFor::Snippet(_)
        | MenuFor::Forward(..)
        | MenuFor::LogEntry(_) => return None,
        MenuFor::Tab(tab) => {
            let w = tabs.get(tab)?;
            let lead = w.focused()?;
            split_items(&mut entries);
            entries.push(
                MenuItem::new(Icon::Copy, "Duplicate in new tab")
                    .on_press(pick(Message::DuplicateTab(lead)))
                    .into(),
            );
            entries.push(
                MenuItem::new(Icon::SaveLayout, "Save as workspace")
                    .shortcut(&["⌘", "S"])
                    .on_press(pick(Message::Workspace(crate::app::WorkspaceMessage::Save)))
                    .into(),
            );
            entries.push(MenuEntry::Separator);
            let others = tabs.iter().count() > 1;
            entries.push(
                MenuItem::new(Icon::Close, "Close other tabs")
                    .on_press_maybe(others.then(|| pick(Message::CloseOtherTabs(tab))))
                    .into(),
            );
            entries.push(
                MenuItem::new(Icon::Close, "Close tab")
                    .danger()
                    .on_press(pick(Message::CloseTab(tab)))
                    .into(),
            );
        }
        MenuFor::Terminal(s) => {
            let s = sessions.iter().find(|x| x.id == s)?;
            let keys = |mac: &'static [&'static str], other: &'static [&'static str]| {
                match Platform::CURRENT {
                    Platform::Mac => mac,
                    Platform::Other => other,
                }
            };
            let copies = s.selected().is_some();
            let selected = s.terminal.selection_text().is_some();
            let act = |a: Action| pick(Message::Action(a));
            // Over a link: open it (where Tero opens such links), copy it.
            if let Some(link) = &s.menu_link {
                let opens = opening(&link.target, s.is_local()).is_some();
                entries.push(
                    MenuItem::new(Icon::Link, "Open link")
                        .on_press_maybe(opens.then(|| pick(Message::OpenMenuLink(s.id))))
                        .into(),
                );
                entries.push(
                    MenuItem::new(Icon::Copy, "Copy link")
                        .on_press(pick(Message::CopyMenuLink(s.id)))
                        .into(),
                );
                entries.push(MenuEntry::Separator);
            }
            entries.push(
                MenuItem::new(Icon::Copy, "Copy")
                    .shortcut(keys(&["⌘", "C"], &["Ctrl", "Shift", "C"]))
                    .on_press_maybe(copies.then(|| act(Action::Copy)))
                    .into(),
            );
            entries.push(
                MenuItem::new(Icon::Paste, "Paste")
                    .shortcut(keys(&["⌘", "V"], &["Ctrl", "Shift", "V"]))
                    .on_press_maybe(s.is_live().then(|| act(Action::Paste)))
                    .into(),
            );
            entries.push(
                MenuItem::new(Icon::Search, "Find")
                    .shortcut(keys(&["⌘", "F"], &["Ctrl", "Shift", "F"]))
                    .on_press(act(Action::Find))
                    .into(),
            );
            let used = cx.ai_use(s);
            let goes_on = s.ai.goes_on();
            if used != Use::Off && (selected || goes_on) {
                entries.push(MenuEntry::Separator);
            }
            if goes_on {
                entries.push(
                    MenuItem::new(Icon::Sparkle, "New conversation")
                        .shortcut(ANEW_KEYS)
                        .on_press_maybe(
                            (used == Use::Allowed && s.is_live()).then(|| act(Action::AskAnew)),
                        )
                        .into(),
                );
            }
            if used != Use::Off && selected {
                for (label, kind) in [
                    ("Explain", tero_ai::TaskKind::Explain),
                    ("Suggest a fix", tero_ai::TaskKind::Fix),
                ] {
                    entries.push(
                        MenuItem::new(Icon::Sparkle, label)
                            .on_press_maybe(
                                (used == Use::Allowed)
                                    .then(|| pick(Message::Ai(AiMessage::Selected(s.id, kind)))),
                            )
                            .into(),
                    );
                }
            }
        }
        MenuFor::Pane(s) => {
            let w = tabs.of_session(s)?;
            sessions.iter().find(|x| x.id == s)?;
            let split = w.is_split();
            split_items(&mut entries);
            entries.push(
                MenuItem::new(Icon::Copy, "Duplicate session")
                    .on_press(pick(Message::Duplicate(s)))
                    .into(),
            );
            entries.push(
                MenuItem::new(Icon::Files, "Open SFTP")
                    .on_press_maybe(
                        sessions
                            .iter()
                            .any(|x| x.id == s && x.is_live())
                            .then(|| pick(Message::OpenSftp(s))),
                    )
                    .into(),
            );
            entries.push(
                MenuItem::new(Icon::NewTab, "Move to new tab")
                    .on_press_maybe(split.then(|| pick(Message::MoveToNewTab(s))))
                    .into(),
            );
            entries.push(MenuEntry::Separator);
            let maximized = w.panes.maximized().is_some();
            entries.push(
                MenuItem::new(
                    if maximized {
                        Icon::Restore
                    } else {
                        Icon::Focus
                    },
                    if maximized {
                        "Back to all panes"
                    } else {
                        "Focus on this pane"
                    },
                )
                .shortcut(&["⌘", "⇧", "M"])
                .on_press_maybe(split.then(|| pick(Message::ToggleMaximize)))
                .into(),
            );
            entries.push(
                MenuItem::new(Icon::Grid, "Even out panes")
                    .on_press_maybe(split.then(|| pick(Message::EqualizePanes)))
                    .into(),
            );
            entries.push(MenuEntry::Separator);
            entries.push(
                MenuItem::new(Icon::Close, "Close pane")
                    .shortcut(&["⌘", "W"])
                    .danger()
                    .on_press(pick(Message::ClosePane(s)))
                    .into(),
            );
        }
    }
    Some(tero_ui::components::menu(entries))
}

/// What the chip under the pointer shows while `item` is dragged.
pub fn ghost<'a>(
    item: Dragged,
    tabs: &'a Tabs,
    sessions: &'a [Session],
) -> Option<(Presence, String)> {
    let find = |id: SessionId| sessions.iter().find(|s| s.id == id);
    match item {
        Dragged::Pane(id) => find(id).map(|s| (s.status.presence(), s.name(sessions))),
        Dragged::Tab(tab) => {
            let w = tabs.get(tab)?;
            Some((tab_presence(w, sessions), tab_title_line(w, sessions)?))
        }
    }
}

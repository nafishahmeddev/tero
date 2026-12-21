//! The window chrome: a band across the top of the window with the safe
//! and SFTP tabs, then one tab per open session. It doubles as the title
//! bar (drag to move, double-click to zoom).
use super::typography::{self, Type};
use super::{tip, titlebar};
use crate::style::{button::Class, container::Class as Box_, text::Class as TextClass};
use crate::{Element, Glyph, Icon, Tone, tokens};
use iced::widget::tooltip::Position;
use iced::widget::{button, container, row, space};
use iced::{Length, alignment};

/// One tab on the chrome. The safe and SFTP tabs are segments of one
/// control ([`chrome_home`]), hugging their label, the current one
/// raised. A session tab ([`ChromeTab::session`]) is sized to its title
/// between [`CHROME_TAB_MIN`] and [`CHROME_TAB_MAX`] (shrinking evenly
/// when the strip runs short, see [`tab_widths`]): bare at rest, softly
/// filled under the pointer, raised with a Sapphire line along its foot
/// in front. Its close button sits at the trailing end, shown in front
/// and under the pointer. No status animation: a failed session's glyph
/// turns the danger colour.
///
/// A tab out of sight says what its session did since it was last seen
/// ([`ChromeTab::activity`]): a mark in the close button's place, which
/// the button covers under the pointer; the tab in front shows none,
/// since its pane is in view. A running command's progress fills its
/// ring there, and the tooltip says the number.
///
/// [`CHROME_TAB_MIN`]: tokens::layout::CHROME_TAB_MIN
/// [`CHROME_TAB_MAX`]: tokens::layout::CHROME_TAB_MAX
#[derive(Clone)]
pub struct ChromeTab<'a, M> {
    pub glyph: Option<Glyph>,
    pub label: std::borrow::Cow<'a, str>,
    /// What follows the label and is never cut: "(2)" for the second
    /// session of a host, "+1" for a split tab.
    pub tail: String,
    /// Colour of the glyph when not the tab's own (a failed session).
    pub tone: Option<Tone>,
    pub active: bool,
    pub session: bool,
    pub on_select: M,
    pub on_close: Option<M>,
    /// A list of choices behind a caret at the label's end (the safe
    /// tab: every safe). Gets where the list should open.
    pub on_menu: Option<std::rc::Rc<dyn Fn(iced::Point) -> M + 'a>>,
    /// That list is showing.
    pub menu_open: bool,
    /// What its session did out of sight.
    pub activity: Option<super::Activity>,
}

impl<'a, M> ChromeTab<'a, M> {
    pub fn new(label: impl Into<std::borrow::Cow<'a, str>>, on_select: M) -> Self {
        Self {
            glyph: None,
            label: label.into(),
            tail: String::new(),
            tone: None,
            active: false,
            session: false,
            on_select,
            on_close: None,
            on_menu: None,
            menu_open: false,
            activity: None,
        }
    }

    /// A caret after the label opening a list under it; `open` while the
    /// list shows. Pressing the label still selects the tab.
    pub fn menu(mut self, on_menu: impl Fn(iced::Point) -> M + 'a, open: bool) -> Self {
        self.on_menu = Some(std::rc::Rc::new(on_menu));
        self.menu_open = open;
        self
    }

    pub fn icon(mut self, g: impl Into<Glyph>) -> Self {
        self.glyph = Some(g.into());
        self
    }

    pub fn tail(mut self, t: impl Into<String>) -> Self {
        self.tail = t.into();
        self
    }

    pub fn tone(mut self, t: Tone) -> Self {
        self.tone = Some(t);
        self
    }

    pub fn active(mut self, a: bool) -> Self {
        self.active = a;
        self
    }

    /// A session's tab: sized to its title and wearing the accent.
    pub fn session(mut self) -> Self {
        self.session = true;
        self
    }

    pub fn on_close(mut self, m: M) -> Self {
        self.on_close = Some(m);
        self
    }

    /// What its session did out of sight; shown while the tab rests.
    pub fn activity(mut self, a: Option<super::Activity>) -> Self {
        self.activity = a;
        self
    }

    /// The width this tab would like: its title in full, between the
    /// strip's limits.
    /// The label with its tail, as it reads uncut.
    pub fn whole(&self) -> String {
        if self.tail.is_empty() {
            self.label.to_string()
        } else {
            format!("{} {}", self.label, self.tail)
        }
    }

    pub fn natural_width(&self) -> f32 {
        use tokens::layout::{CHROME_TAB_MAX, CHROME_TAB_MIN};
        (tokens::inset::CHROME_TAB_LEFT
            + tokens::icon::MD
            + tokens::space::ICON_GAP
            + typography::measure(&self.whole(), Type::BODY)
            + tokens::space::XS
            + tokens::size::CHROME_CLOSE
            + tokens::inset::CHROME_TAB_RIGHT)
            .clamp(CHROME_TAB_MIN, CHROME_TAB_MAX)
    }
}

impl<'a, M: Clone + 'a> ChromeTab<'a, M> {
    /// The tab at `width` (session tabs), or hugging its label.
    pub fn view(self, width: Option<f32>) -> Element<'a, M> {
        let class = Class::ChromeTab {
            active: self.active,
            session: self.session,
        };
        let glyph_class = self.tone.map_or(TextClass::Inherit, TextClass::Tone);
        let glyph: Option<Element<'a, M>> =
            self.glyph.map(|g| g.view(tokens::icon::MD, glyph_class));
        let label: Element<'a, M> = match width {
            Some(_) => typography::fit_tail(self.label, self.tail, Type::BODY, TextClass::Inherit),
            None => typography::clamp_tail(
                &self.label,
                &self.tail,
                Type::BODY,
                tokens::layout::CHROME_LABEL_MAX,
            )
            .into(),
        };
        let closes = self.on_close.is_some();
        let mut body = row![]
            .spacing(tokens::space::ICON_GAP)
            .align_y(alignment::Vertical::Center);
        if let Some(g) = glyph {
            body = body.push(g);
        }
        body = body.push(container(label).width(Length::Fill));
        if let Some(f) = self.on_menu.clone() {
            // Its own press, taken before the tab's: the list opens, the
            // tab stays where it is.
            body = body.push(
                super::Pressable::new(
                    container(Icon::ChevronDown.view(tokens::icon::SM, TextClass::Inherit))
                        .center(tokens::size::CHROME_CLOSE)
                        .id(crate::headless::CHROME_CARET),
                    Class::ChromeCaret {
                        open: self.menu_open,
                    },
                )
                .width(Length::Shrink)
                .on_press_at(move |at| f(at)),
            );
        }
        let resting = self.session && !self.active;
        let mark = self.activity.filter(|_| resting);
        if (closes && self.active) || mark.is_some() {
            // The close button's room in front (or the activity mark's,
            // which takes the same place), so the title never runs
            // under it. Behind, the title has the room until the pointer
            // comes, and the close button then veils its end.
            body = body.push(space().width(tokens::size::CHROME_CLOSE));
        }
        let height = if self.session {
            tokens::layout::CHROME_TAB_HEIGHT
        } else {
            tokens::layout::CHROME_SEGMENT_HEIGHT
        };
        let tab: Element<'a, M> = button(container(body).center_y(Length::Fill))
            .padding(
                iced::Padding::ZERO
                    .left(tokens::inset::CHROME_TAB_LEFT)
                    .right(tokens::inset::CHROME_TAB_RIGHT),
            )
            .width(width.map_or(Length::Shrink, Length::Fixed))
            .height(height)
            .class(class)
            .on_press(self.on_select)
            .into();
        if !self.session {
            return tab;
        }
        // Over the tab: the Sapphire foot line in front, and the close
        // button at the trailing end (in front always, else under the
        // pointer). Neither takes a click meant for the tab.
        let active = self.active;
        let close = self.on_close.map(|m| {
            let button = button(
                container(Icon::Close.view(tokens::icon::SM, TextClass::Inherit))
                    .center(Length::Fill),
            )
            .padding(0)
            .width(tokens::size::CHROME_CLOSE)
            .height(tokens::size::CHROME_CLOSE)
            .class(Class::ChromeIcon)
            .on_press(m);
            let end = container(button)
                .padding(iced::Padding::ZERO.right(tokens::inset::CHROME_TAB_RIGHT))
                .height(Length::Fill)
                .align_x(alignment::Horizontal::Right)
                .center_y(Length::Fill);
            let end = if active {
                end
            } else {
                // Fades the title out under the button, in the tab's
                // hover fill.
                end.width(tokens::layout::CHROME_CLOSE_VEIL)
                    .class(Box_::ChromeCloseVeil)
            };
            row![space::horizontal(), end].height(Length::Fill)
        });
        // At rest: the activity mark where the close button comes. It
        // takes no click.
        let tab: Element<'a, M> = if let Some(a) = mark {
            let end = container(container(super::activity(a)).center(tokens::size::CHROME_CLOSE))
                .padding(iced::Padding::ZERO.right(tokens::inset::CHROME_TAB_RIGHT))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(alignment::Horizontal::Right)
                .center_y(Length::Fill);
            let layered: Element<'a, M> = container(iced::widget::stack![tab, end])
                .width(width.map_or(Length::Shrink, Length::Fixed))
                .height(height)
                .into();
            tip(layered, a.words(), Position::Bottom)
        } else {
            tab
        };
        let fit = |e: Element<'a, M>| -> Element<'a, M> {
            container(e)
                .width(width.map_or(Length::Shrink, Length::Fixed))
                .height(height)
                .into()
        };
        if self.active {
            let marker = container(
                container(space())
                    .width(Length::Fill)
                    .height(tokens::size::CHROME_MARKER)
                    .class(Box_::ChromeMarker),
            )
            .padding([0.0, tokens::radius::MD])
            .height(Length::Fill)
            .align_y(alignment::Vertical::Bottom);
            let mut layers = iced::widget::stack![tab, marker];
            if let Some(c) = close {
                layers = layers.push(c);
            }
            fit(layers.into())
        } else if let Some(c) = close {
            fit(iced::widget::hover(tab, c))
        } else {
            tab
        }
    }
}

/// The safe and SFTP tabs as one segmented control: a recessed track
/// with the current segment raised in it.
pub fn chrome_home<'a, M: 'a>(tabs: Vec<Element<'a, M>>) -> Element<'a, M> {
    container(row(tabs).spacing(tokens::space::XXS))
        .padding(tokens::inset::CHROME_HOME)
        .class(Box_::ChromeHome)
        .into()
}

impl<'a, M: Clone + 'a> From<ChromeTab<'a, M>> for Element<'a, M> {
    fn from(t: ChromeTab<'a, M>) -> Self {
        t.view(None)
    }
}

/// An icon button for the chrome, with its name in a tooltip.
pub fn chrome_icon<'a, M: Clone + 'a>(icon: Icon, label: &'a str, on_press: M) -> Element<'a, M> {
    tip(
        button(container(icon.view(tokens::icon::CHROME, TextClass::Inherit)).center(Length::Fill))
            .padding(0)
            .width(tokens::layout::CHROME_TAB_HEIGHT)
            .height(tokens::layout::CHROME_TAB_HEIGHT)
            .class(Class::ChromeIcon)
            .on_press(on_press),
        label,
        Position::Bottom,
    )
}

/// A chrome icon button that stays lit (accent) while `on`: broadcast,
/// the side panel.
pub fn chrome_toggle<'a, M: Clone + 'a>(
    icon: Icon,
    label: &'a str,
    on: bool,
    on_press: M,
) -> Element<'a, M> {
    tip(
        button(container(icon.view(tokens::icon::CHROME, TextClass::Inherit)).center(Length::Fill))
            .padding(0)
            .width(tokens::layout::CHROME_TAB_HEIGHT)
            .height(tokens::layout::CHROME_TAB_HEIGHT)
            .class(if on {
                Class::ChromeTab {
                    active: true,
                    session: false,
                }
            } else {
                Class::ChromeIcon
            })
            .on_press(on_press),
        label,
        Position::Bottom,
    )
}

/// A [`chrome_toggle`] with news: a small accent dot on its icon's corner
/// (Settings, while a newer Tero is out).
pub fn chrome_toggle_noted<'a, M: Clone + 'a>(
    icon: Icon,
    label: &'a str,
    on: bool,
    noted: bool,
    on_press: M,
) -> Element<'a, M> {
    let glyph = container(icon.view(tokens::icon::CHROME, TextClass::Inherit)).center(Length::Fill);
    let face: Element<'a, M> = if noted {
        iced::widget::stack![glyph, super::note_dot(Tone::Accent, on)].into()
    } else {
        glyph.into()
    };
    tip(
        button(face)
            .padding(0)
            .width(tokens::layout::CHROME_TAB_HEIGHT)
            .height(tokens::layout::CHROME_TAB_HEIGHT)
            .class(if on {
                Class::ChromeTab {
                    active: true,
                    session: false,
                }
            } else {
                Class::ChromeIcon
            })
            .on_press(on_press),
        label,
        Position::Bottom,
    )
}

/// A [`chrome_toggle`] that does nothing now; the tip says why.
pub fn chrome_unavailable<'a, M: Clone + 'a>(icon: Icon, why: &'a str) -> Element<'a, M> {
    tip(
        button(
            container(icon.view(tokens::icon::CHROME, TextClass::Disabled)).center(Length::Fill),
        )
        .padding(0)
        .width(tokens::layout::CHROME_TAB_HEIGHT)
        .height(tokens::layout::CHROME_TAB_HEIGHT)
        .class(Class::ChromeIcon),
        why,
        Position::Bottom,
    )
}

/// The band: `lead` (the macOS traffic lights' room,
/// or the logo), the `fixed` tabs (safe, SFTP), a divider, the session
/// `tabs`, the new-tab button, then free space that drags the window
/// (double-click zooms it; `filler` may wrap it, for example as a drop
/// target), and the `trailing` controls pinned at the right end.
///
/// Session tabs take their own width while they fit, with + right after
/// the last one. With more, they shrink evenly toward
/// [`CHROME_TAB_SQUEEZE`]; past that the strip scrolls sideways (a wheel
/// or a swipe), soft edges show that more tabs lie past either end, and
/// a ⌄ button lists every tab. `decorate` wraps each session tab (drag
/// source, drop target, menu).
///
/// [`CHROME_TAB_SQUEEZE`]: tokens::layout::CHROME_TAB_SQUEEZE
pub struct ChromeBar<'a, M> {
    pub lead: Element<'a, M>,
    pub fixed: Vec<Element<'a, M>>,
    pub tabs: Vec<ChromeTab<'a, M>>,
    pub decorate: Box<dyn Fn(usize, Element<'a, M>) -> Element<'a, M> + 'a>,
    pub new_tab: M,
    pub filler: Box<dyn Fn(Element<'a, M>) -> Element<'a, M> + 'a>,
    /// Controls at the right end: the session in front's tools.
    pub trailing: Option<Element<'a, M>>,
    pub on_drag: M,
    pub on_zoom: M,
    /// The scrolling strip: its id (to scroll a tab into view), where it
    /// is, and what to send as it scrolls.
    pub strip: Strip<'a, M>,
    /// The ⌄ button, shown while the strip scrolls: open the list of every
    /// tab at this point.
    pub on_list: std::rc::Rc<dyn Fn(iced::Point) -> M + 'a>,
}

/// The tab strip's scrolling: its id, its last known position, and the
/// message for a new one.
pub struct Strip<'a, M> {
    pub id: iced::widget::Id,
    pub view: StripView,
    pub on_scroll: std::rc::Rc<dyn Fn(StripView) -> M + 'a>,
}

/// Where a scrolling tab strip is: how far it is scrolled, how wide it
/// shows, and how wide its tabs are together.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct StripView {
    pub offset: f32,
    pub width: f32,
    pub content: f32,
}

impl StripView {
    pub fn from_viewport(v: &iced::widget::scrollable::Viewport) -> Self {
        Self {
            offset: v.absolute_offset().x,
            width: v.bounds().width,
            content: v.content_bounds().width,
        }
    }

    /// The offset kept within what the content allows.
    pub fn settled(self) -> Self {
        Self {
            offset: self.offset.clamp(0.0, (self.content - self.width).max(0.0)),
            ..self
        }
    }

    /// Tabs lie past the left edge.
    pub fn more_left(&self) -> bool {
        self.offset > SLACK
    }

    /// Tabs lie past the right edge.
    pub fn more_right(&self) -> bool {
        self.offset + self.width < self.content - SLACK
    }

    /// The offset that shows tab `i` clear of the soft edges, moving as
    /// little as possible; `None` when it already shows. While the strip
    /// scrolls, every tab is [`CHROME_TAB_SQUEEZE`] wide.
    ///
    /// [`CHROME_TAB_SQUEEZE`]: tokens::layout::CHROME_TAB_SQUEEZE
    pub fn reveal(&self, i: usize) -> Option<f32> {
        use tokens::layout::{CHROME_FADE, CHROME_TAB_SQUEEZE};
        let start = i as f32 * (CHROME_TAB_SQUEEZE + tokens::space::XS);
        if self.width <= 0.0 {
            // Not scrolled yet, so not measured: bring the tab to the left
            // edge (the strip stops at its end).
            return (start > 0.0).then_some((start - CHROME_FADE).max(0.0));
        }
        let end = start + CHROME_TAB_SQUEEZE;
        let max = (self.content - self.width).max(0.0);
        let to = if start - CHROME_FADE < self.offset {
            start - CHROME_FADE
        } else if end + CHROME_FADE > self.offset + self.width {
            end + CHROME_FADE - self.width
        } else {
            return None;
        };
        Some(to.clamp(0.0, max))
    }
}

/// Sub-pixel scroll positions count as the edge.
const SLACK: f32 = 0.5;

/// Widths for session tabs that would like `natural` widths, in `room`:
/// each its own when they fit; otherwise the widest give way first, all
/// shrinking toward one shared width, never below [`CHROME_TAB_SQUEEZE`]
/// (then the strip scrolls, the second value).
///
/// [`CHROME_TAB_SQUEEZE`]: tokens::layout::CHROME_TAB_SQUEEZE
pub fn tab_widths(natural: &[f32], room: f32) -> (Vec<f32>, bool) {
    use tokens::layout::CHROME_TAB_SQUEEZE;
    let n = natural.len();
    if n == 0 {
        return (Vec::new(), false);
    }
    let room = room - tokens::space::XS * (n - 1) as f32;
    if natural.iter().sum::<f32>() <= room {
        return (natural.to_vec(), false);
    }
    // The cap c where every tab is min(natural, c) and the sum is `room`.
    let mut sorted = natural.to_vec();
    sorted.sort_by(f32::total_cmp);
    let mut left = room;
    let mut cap = CHROME_TAB_SQUEEZE;
    for (i, w) in sorted.iter().enumerate() {
        let share = left / (n - i) as f32;
        if *w > share {
            cap = share;
            break;
        }
        left -= w;
    }
    let cap = cap.max(CHROME_TAB_SQUEEZE);
    let overflow = natural
        .iter()
        .map(|w| w.min(CHROME_TAB_SQUEEZE))
        .sum::<f32>()
        > room;
    (natural.iter().map(|w| w.min(cap)).collect(), overflow)
}

impl<'a, M: Clone + 'a> From<ChromeBar<'a, M>> for Element<'a, M> {
    fn from(bar: ChromeBar<'a, M>) -> Self {
        let ChromeBar {
            lead,
            fixed,
            tabs,
            decorate,
            new_tab,
            filler,
            trailing,
            on_drag,
            on_zoom,
            strip,
            on_list,
        } = bar;
        let drag = on_drag.clone();
        let zoom = on_zoom.clone();
        // Session tabs, the new-tab button and the free space share what
        // is left between the fixed tabs and the trailing controls.
        let sessions = iced::widget::responsive(move |size| {
            let button = tokens::layout::CHROME_TAB_HEIGHT + tokens::space::XS;
            let room = size.width - button - tokens::layout::CHROME_FREE_MIN - tokens::space::XS;
            let natural: Vec<f32> = tabs.iter().map(ChromeTab::natural_width).collect();
            let (mut widths, overflow) = tab_widths(&natural, room);
            if overflow {
                // The ⌄ button takes its room from the strip.
                widths = tab_widths(&natural, room - button).0;
            }
            let content = widths.iter().sum::<f32>()
                + tokens::space::XS * widths.len().saturating_sub(1) as f32;
            let strip_row = row(tabs
                .iter()
                .cloned()
                .zip(widths)
                .enumerate()
                .map(|(i, (t, w))| decorate(i, t.view(Some(w)))))
            .spacing(tokens::space::XS)
            .align_y(alignment::Vertical::Center);
            let free = filler(titlebar(
                space(),
                tokens::layout::CHROME_HEIGHT,
                drag.clone(),
                zoom.clone(),
            ));
            let plus = chrome_icon(Icon::Add, "New tab", new_tab.clone());
            if !overflow {
                return row![strip_row, plus, free]
                    .spacing(tokens::space::XS)
                    .align_y(alignment::Vertical::Center)
                    .height(Length::Fill)
                    .into();
            }
            let on_scroll = strip.on_scroll.clone();
            let scroller = iced::widget::scrollable(strip_row)
                .id(strip.id.clone())
                .direction(iced::widget::scrollable::Direction::Horizontal(
                    iced::widget::scrollable::Scrollbar::hidden(),
                ))
                .on_scroll(move |v| on_scroll(StripView::from_viewport(&v)))
                .width(Length::Fill);
            let fade = |left: bool, on: bool| -> Element<'a, M> {
                let edge = container(space())
                    .width(tokens::layout::CHROME_FADE)
                    .height(tokens::layout::CHROME_TAB_HEIGHT);
                if on {
                    edge.class(Box_::ChromeFade { left }).into()
                } else {
                    edge.into()
                }
            };
            // Where the strip is: its scrolled offset as last reported, on
            // the widths laid out now (before the first scroll the strip
            // has reported nothing, and it starts at the left).
            let view = StripView {
                offset: strip.view.offset,
                width: room - button,
                content,
            }
            .settled();
            let edges = row![
                fade(true, view.more_left()),
                space::horizontal(),
                fade(false, view.more_right()),
            ]
            .align_y(alignment::Vertical::Center)
            .height(Length::Fill);
            let scrolling = iced::widget::stack![
                container(super::sideways(scroller))
                    .height(Length::Fill)
                    .align_y(alignment::Vertical::Center),
                // The fades draw over the tabs; they take no input.
                edges,
            ]
            .width(Length::Fill)
            .height(Length::Fill);
            let list = super::tip(
                super::Pressable::new(
                    container(Icon::ChevronDown.view(tokens::icon::CHROME, TextClass::Inherit))
                        .center(tokens::layout::CHROME_TAB_HEIGHT),
                    Class::ChromeIcon,
                )
                .width(Length::Shrink)
                .on_press_at({
                    let on_list = on_list.clone();
                    move |p| on_list(p)
                }),
                "All tabs",
                Position::Bottom,
            );
            // While the strip scrolls, the drag space keeps only its minimum.
            let free = container(free).width(tokens::layout::CHROME_FREE_MIN);
            row![scrolling, list, plus, free]
                .spacing(tokens::space::XS)
                .align_y(alignment::Vertical::Center)
                .height(Length::Fill)
                .into()
        });
        let mut r = row![lead]
            .spacing(tokens::space::SM)
            .align_y(alignment::Vertical::Center);
        if !fixed.is_empty() {
            r = r.push(chrome_home(fixed));
        }
        let mut r = r.push(sessions);
        if let Some(t) = trailing {
            r = r.push(t);
        }
        titlebar(
            container(r)
                .padding([0.0, tokens::inset::CHROME_X])
                .height(Length::Fill)
                .align_y(alignment::Vertical::Center)
                .class(Box_::Chrome),
            tokens::layout::CHROME_HEIGHT,
            on_drag,
            on_zoom,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::tab_widths;
    use crate::tokens::layout::{CHROME_TAB_MAX, CHROME_TAB_MIN, CHROME_TAB_SQUEEZE};

    #[test]
    fn a_scrolled_strip_knows_which_edges_hide_tabs() {
        use super::StripView;
        let start = StripView {
            offset: 0.0,
            width: 400.0,
            content: 1000.0,
        };
        assert!(!start.more_left() && start.more_right());
        let mid = StripView {
            offset: 300.0,
            ..start
        };
        assert!(mid.more_left() && mid.more_right());
        let end = StripView {
            offset: 600.0,
            ..start
        };
        assert!(end.more_left() && !end.more_right());
    }

    #[test]
    fn the_tab_in_front_is_scrolled_into_view_as_little_as_needed() {
        use super::StripView;
        use crate::tokens::{layout::CHROME_FADE, space::XS};
        let v = StripView {
            offset: 0.0,
            width: 400.0,
            content: 2000.0,
        };
        // Tab 1 already shows.
        assert_eq!(v.reveal(1), None);
        // Tab 10 ends at 10·(120+XS)+120; it is brought to the right edge.
        let end = 10.0 * (CHROME_TAB_SQUEEZE + XS) + CHROME_TAB_SQUEEZE;
        assert_eq!(v.reveal(10), Some(end + CHROME_FADE - 400.0));
        // Back to the first, and never past either end.
        let far = StripView {
            offset: 1500.0,
            ..v
        };
        assert_eq!(far.reveal(0), Some(0.0));
        assert_eq!(v.reveal(500), Some(1600.0));
    }

    #[test]
    fn tabs_keep_their_own_width_while_they_fit() {
        let (w, over) = tab_widths(&[180.0, 240.0], 2000.0);
        assert_eq!(w, vec![180.0, 240.0]);
        assert!(!over);
        assert_eq!(tab_widths(&[], 100.0), (vec![], false));
    }

    #[test]
    fn the_widest_tabs_give_way_first() {
        let gap = crate::tokens::space::XS;
        // 3 tabs in 500 (+ gaps): the narrow one keeps 140, the others share.
        let (w, over) = tab_widths(&[140.0, 240.0, 240.0], 500.0 + 2.0 * gap);
        assert!(!over);
        assert_eq!(w[0], 140.0);
        assert!((w[1] - 180.0).abs() < 0.01 && (w[2] - 180.0).abs() < 0.01);
    }

    #[test]
    fn too_many_tabs_stop_at_the_squeeze_width_and_scroll() {
        let (w, over) = tab_widths(&[CHROME_TAB_MAX; 20], 900.0);
        assert!(over);
        assert!(w.iter().all(|x| *x == CHROME_TAB_SQUEEZE));
        const { assert!(CHROME_TAB_SQUEEZE < CHROME_TAB_MIN) };
    }
}

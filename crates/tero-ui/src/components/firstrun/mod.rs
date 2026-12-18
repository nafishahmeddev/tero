//! First run, as whole windows: the step at the left, and at the right a
//! picture of what it makes, drawn from what was typed (the safe shows
//! its name, the hosts list shows the hosts found). A [`Step`] says what
//! a step is; [`screen`] lays it out. The reasoning:
//! docs/design/onboarding.md.
pub mod scene;

pub use scene::Scene;

use super::typography;
use super::{Button, Size, list_card, logo};
use crate::style::container::Class;
use crate::style::text::Class as TextClass;
use crate::{Element, Icon, fonts, tokens};
use iced::widget::{column, container, row, space, stack, text};
use iced::{Length, alignment};

/// Where the run of steps stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Before the first numbered step (the welcome).
    Welcome,
    /// On numbered step `n`, from 0.
    At(usize),
    /// Past the last one (ready).
    Done,
}

impl Stage {
    /// Step `i`'s state: done, the one on screen, or still to come.
    pub fn of(self, i: usize) -> Mark {
        match self {
            Stage::Welcome => Mark::Ahead,
            Stage::Done => Mark::Done,
            Stage::At(n) if i < n => Mark::Done,
            Stage::At(n) if i == n => Mark::Here,
            Stage::At(_) => Mark::Ahead,
        }
    }

    fn numbered(self) -> Option<usize> {
        match self {
            Stage::At(n) => Some(n),
            _ => None,
        }
    }
}

/// A numbered step's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Done,
    Here,
    Ahead,
}

/// A button a step offers: its words, a glyph, whether it is working,
/// and what it sends (`None` while it cannot be used).
pub struct Action<M> {
    pub label: String,
    pub busy: bool,
    pub on: Option<M>,
}

impl<M> Action<M> {
    pub fn new(label: impl Into<String>, on: Option<M>) -> Self {
        Self {
            label: label.into(),
            busy: false,
            on,
        }
    }

    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }
}

/// One first-run step, as data.
pub struct Step<'a, M> {
    pub scene: Scene,
    /// The numbered steps' names, in order.
    pub steps: &'a [&'a str],
    pub stage: Stage,
    pub title: &'a str,
    pub line: &'a str,
    /// What Tero does, three lines (the welcome).
    pub features: Vec<(Icon, &'a str)>,
    /// A few keys to start with (the finish).
    pub shortcuts: Vec<(Vec<&'a str>, &'a str)>,
    /// A form step's fields and lists.
    pub body: Option<Element<'a, M>>,
    pub back: Option<M>,
    /// A quieter way on (Skip).
    pub other: Option<Action<M>>,
    pub main: Action<M>,
}

impl<M> Step<'_, M> {
    fn solo(&self) -> bool {
        self.stage.numbered().is_none()
    }
}

/// The main button: working (a spinner, nothing to press) or ready.
fn main_button<'a, M: Clone + 'a>(a: Action<M>, size: Size) -> Button<'a, M> {
    if a.busy {
        Button::primary(a.label).size(size).icon(Icon::Spinner)
    } else {
        Button::primary(a.label).size(size).on_press_maybe(a.on)
    }
}

/// Back at the left, the quieter way and the main button at the right.
fn step_buttons<'a, M: Clone + 'a>(
    back: Option<M>,
    other: Option<Action<M>>,
    main: Action<M>,
) -> Element<'a, M> {
    let mut r = row![]
        .spacing(tokens::form::BUTTON_GAP)
        .align_y(alignment::Vertical::Center);
    if let Some(back) = back {
        r = r.push(Button::ghost("Back").on_press(back));
    }
    r = r.push(space::horizontal());
    if let Some(o) = other {
        r = r.push(Button::secondary(o.label).on_press_maybe(o.on));
    }
    r.push(main_button(main, Size::Md))
        .width(Length::Fill)
        .into()
}

/// The title and its one line. `hero` sets the welcome's and the
/// finish's larger size.
pub fn head<'a, M: 'a>(title: &'a str, line: &'a str, hero: bool) -> Element<'a, M> {
    column![
        text(title)
            .size(if hero {
                tokens::text::HERO
            } else {
                tokens::text::DISPLAY
            })
            .font(fonts::UI_BOLD)
            .class(TextClass::Primary),
        typography::body(line).class(TextClass::Secondary),
    ]
    .spacing(tokens::firstrun::TITLE_GAP)
    .width(Length::Fill)
    .into()
}

/// The welcome's three lines, one under the other, each with its glyph.
fn feature_list<'a, M: 'a>(features: &[(Icon, &'a str)]) -> Element<'a, M> {
    column(
        features
            .iter()
            .map(|(icon, words)| super::feature_line(*icon, words)),
    )
    .spacing(tokens::space::MD)
    .into()
}

/// The finish's keys in a list card.
fn shortcut_card<'a, M: 'a>(shortcuts: Vec<(Vec<&'a str>, &'a str)>) -> Element<'a, M> {
    let keys = column(
        shortcuts
            .into_iter()
            .map(|(keys, what)| super::shortcut_line(&keys, what)),
    )
    .spacing(tokens::space::MD);
    list_card(container(keys).padding(tokens::space::MD)).into()
}

/// Where the run of steps stands: short pills, one per step, lit up to
/// the one on screen, and "Step 2 of 3 · Hosts" beside them.
pub fn progress<'a, M: 'a>(steps: &[&str], stage: Stage) -> Element<'a, M> {
    let pills = row((0..steps.len()).map(|i| {
        container(space())
            .width(tokens::firstrun::PILL_W)
            .height(tokens::firstrun::PILL_H)
            .class(Class::Progress {
                reached: stage.of(i) != Mark::Ahead,
            })
            .into()
    }))
    .spacing(tokens::space::XS);
    let mut r = row![pills]
        .spacing(tokens::space::MD)
        .align_y(alignment::Vertical::Center);
    if let Some(n) = stage.numbered() {
        r = r.push(typography::small(where_words(steps, n)));
    }
    r.into()
}

/// "Step 2 of 3 · Hosts".
fn where_words(steps: &[&str], n: usize) -> String {
    format!("Step {} of {} · {}", n + 1, steps.len(), steps[n])
}

/// First run's whole window: the step at the left, at the right the
/// picture of what it makes, with `band` (the traffic lights and the place
/// to drag the window by) over the top.
pub fn screen<'a, M: Clone + 'a>(
    band: impl Into<Element<'a, M>>,
    s: Step<'a, M>,
) -> Element<'a, M> {
    let band = container(band)
        .height(tokens::layout::CHROME_HEIGHT)
        .width(Length::Fill);
    let solo = s.solo();
    let top: Element<'a, M> = match s.stage.numbered() {
        Some(_) => progress(s.steps, s.stage),
        None => logo(tokens::size::LOGO_SIDEBAR),
    };
    let mut col = column![top, head(s.title, s.line, solo),].spacing(tokens::firstrun::SECTION);
    if !s.features.is_empty() {
        col = col.push(feature_list(&s.features));
    }
    if !s.shortcuts.is_empty() {
        col = col.push(shortcut_card(s.shortcuts));
    }
    if let Some(body) = s.body {
        col = col.push(body);
    }
    col = col.push(if solo {
        main_button(s.main, Size::Lg).into()
    } else {
        step_buttons(s.back, s.other, s.main)
    });
    let page = split(
        col,
        s.scene,
        tokens::layout::CHROME_HEIGHT + tokens::firstrun::MARGIN,
    );
    container(stack![page, band])
        .width(Length::Fill)
        .height(Length::Fill)
        .class(Class::App)
        .into()
}

/// A form column at the left, centred in its half and scrolling when
/// short of room, and `scene` filling the right half on a panel: the
/// first-run steps and a locked safe. `top` keeps the form clear of what
/// is above it (the title band).
pub fn split<'a, M: 'a>(form: impl Into<Element<'a, M>>, scene: Scene, top: f32) -> Element<'a, M> {
    let form = super::centered_fit(
        container(container(form).max_width(tokens::firstrun::COLUMN))
            .center_x(Length::Fill)
            .padding(iced::Padding::new(tokens::firstrun::MARGIN).top(top)),
    );
    let picture = container(scene::scene(scene, Length::Fill, Length::Fill))
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(tokens::firstrun::PANE_PADDING)
        .class(Class::Panel);
    row![
        container(form).width(Length::FillPortion(1)),
        container(picture).width(Length::FillPortion(1)),
    ]
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stage_marks_the_steps_before_it_done_and_the_rest_ahead() {
        let marks = |s: Stage| (0..3).map(|i| s.of(i)).collect::<Vec<_>>();
        assert_eq!(marks(Stage::Welcome), [Mark::Ahead; 3]);
        assert_eq!(marks(Stage::At(1)), [Mark::Done, Mark::Here, Mark::Ahead]);
        assert_eq!(marks(Stage::Done), [Mark::Done; 3]);
    }

    #[test]
    fn where_a_step_stands_reads_as_words() {
        assert_eq!(
            where_words(&["Safe", "Hosts", "Look"], 1),
            "Step 2 of 3 · Hosts"
        );
    }
}

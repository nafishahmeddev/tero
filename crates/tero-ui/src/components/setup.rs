//! First-run parts: the card each step sits in, the window around it, a
//! step track, a meter, a notice, a choice row, a feature line and a
//! shortcut line. The steps themselves are in [`super::onboarding`].
use super::typography::{self, Type};
use super::{Button, keycaps, logo};
use crate::style::container::Class;
use crate::style::text::Class as TextClass;
use crate::{Element, Glyph, Icon, Tone, fonts, tokens};
use iced::widget::{checkbox, column, container, row, space, text};
use iced::{Length, alignment};

/// Where a run of steps stands: `labels` in order, `current` the one on
/// screen. Steps before it show a tick, it and the ones before are joined
/// in the accent, the rest wait in a hairline ring.
pub fn step_track<'a, M: 'a>(labels: &[&'a str], current: usize) -> Element<'a, M> {
    let mut track = row![]
        .spacing(tokens::space::SM)
        .align_y(alignment::Vertical::Center);
    for (i, label) in labels.iter().enumerate() {
        if i > 0 {
            track = track.push(
                container(space())
                    .width(Length::Fill)
                    .height(tokens::size::STEP_JOINT)
                    .class(Class::StepJoint {
                        reached: i <= current,
                    }),
            );
        }
        let reached = i <= current;
        let mark: Element<'a, M> = if i < current {
            Icon::Check.view(tokens::icon::SM, TextClass::Inherit)
        } else {
            text((i + 1).to_string())
                .size(tokens::text::CAPTION)
                .font(fonts::UI_SEMIBOLD)
                .into()
        };
        let name = typography::fit(
            *label,
            Type::SMALL_LABEL,
            if i == current {
                TextClass::Primary
            } else if reached {
                TextClass::Secondary
            } else {
                TextClass::Muted
            },
        );
        track = track.push(
            row![
                container(mark)
                    .center(tokens::size::STEP_MARK)
                    .class(Class::StepMark { reached }),
                name,
            ]
            .spacing(tokens::space::SM)
            .align_y(alignment::Vertical::Center),
        );
    }
    track.width(Length::Fill).into()
}

/// A meter of `of` segments with `lit` of them in `tone`, and its words
/// beside it (a password's strength).
pub fn segment_meter<'a, M: 'a>(
    lit: usize,
    of: usize,
    tone: Tone,
    words: impl text::IntoFragment<'a>,
) -> Element<'a, M> {
    let bars = row((0..of).map(|i| {
        container(space())
            .width(Length::Fill)
            .height(tokens::size::METER)
            .class(Class::MeterSegment((i < lit).then_some(tone)))
            .into()
    }))
    .spacing(tokens::space::XS)
    .width(Length::FillPortion(1));
    let words = typography::small(words).class(if lit == 0 {
        TextClass::Muted
    } else {
        TextClass::Tone(tone)
    });
    row![bars, container(words).width(Length::FillPortion(1))]
        .spacing(tokens::space::MD)
        .align_y(alignment::Vertical::Center)
        .into()
}

/// A short note set apart on its tone's tint, for the one thing on a
/// step that must not be missed. `then` sits under the words (a check
/// box that confirms them).
pub fn notice<'a, M: 'a>(
    tone: Tone,
    icon: Icon,
    words: &'a str,
    then: Option<Element<'a, M>>,
) -> Element<'a, M> {
    let mut body = column![typography::body(words)].spacing(tokens::space::SM);
    if let Some(t) = then {
        body = body.push(t);
    }
    container(
        row![
            Icon::view(icon, tokens::icon::MD, TextClass::Tone(tone)),
            body.width(Length::Fill),
        ]
        .spacing(tokens::space::SM),
    )
    .padding(tokens::space::MD)
    .width(Length::Fill)
    .class(Class::Notice(tone))
    .into()
}

/// One thing to take or leave in a list (a host or a key found on this
/// computer): a check box, its glyph, a name and a quiet line. The whole
/// row toggles.
pub fn choice_row<'a, M: Clone + 'a>(
    checked: bool,
    glyph: impl Into<Glyph>,
    title: &'a str,
    detail: impl Into<String>,
    on_toggle: impl Fn(bool) -> M + 'a,
) -> Element<'a, M> {
    let toggle = on_toggle(!checked);
    let body = row![
        checkbox(checked).on_toggle(on_toggle),
        super::tile(glyph, Tone::Neutral, super::TileSize::Xs),
        column![
            typography::fit(title, Type::LABEL, TextClass::Primary),
            typography::fit(detail, Type::SMALL_MONO, TextClass::Muted),
        ]
        .spacing(tokens::space::HAIRLINE)
        .width(Length::Fill),
    ]
    .spacing(tokens::space::SM)
    .align_y(alignment::Vertical::Center);
    super::Pressable::new(
        container(body)
            .padding([tokens::space::SM, tokens::inset::ROW[1]])
            .width(Length::Fill),
        crate::style::button::Class::Row { selected: false },
    )
    .on_press(toggle)
    .into()
}

/// A line on the welcome card: what Tero does, with its glyph.
pub fn feature_line<'a, M: 'a>(icon: Icon, words: &'a str) -> Element<'a, M> {
    row![
        container(icon.view(tokens::icon::MD, TextClass::Tone(Tone::Accent)))
            .center(tokens::size::TILE_SM)
            .class(Class::Tint(Tone::Accent)),
        typography::body(words).width(Length::Fill),
    ]
    .spacing(tokens::space::MD)
    .align_y(alignment::Vertical::Center)
    .into()
}

/// A shortcut and what it does, the keys at the right.
pub fn shortcut_line<'a, M: 'a>(keys: &[&'a str], what: &'a str) -> Element<'a, M> {
    row![typography::body(what).width(Length::Fill), keycaps(keys),]
        .spacing(tokens::space::MD)
        .align_y(alignment::Vertical::Center)
        .into()
}

/// What opens a first-run card: the logo, or a step's glyph on a tile.
pub enum Lead {
    Logo,
    Tile(Icon, Tone),
}

/// The card a first-run step sits in: a step track (numbered steps
/// only), an opening mark (welcome and finish only, then the title is
/// centred), the title and one line under it, the step's body, and the
/// buttons: Back at the left, the rest at the right with the main one
/// last.
pub struct SetupCard<'a, M> {
    track: Option<(&'a [&'a str], usize)>,
    lead: Option<Lead>,
    title: &'a str,
    line: &'a str,
    body: Option<Element<'a, M>>,
    back: Option<M>,
    actions: Vec<Element<'a, M>>,
}

pub fn setup_card<'a, M: Clone + 'a>(title: &'a str, line: &'a str) -> SetupCard<'a, M> {
    SetupCard {
        track: None,
        lead: None,
        title,
        line,
        body: None,
        back: None,
        actions: Vec::new(),
    }
}

impl<'a, M: Clone + 'a> SetupCard<'a, M> {
    pub fn track(mut self, labels: &'a [&'a str], current: usize) -> Self {
        self.track = Some((labels, current));
        self
    }
    pub fn lead(mut self, lead: Lead) -> Self {
        self.lead = Some(lead);
        self
    }
    pub fn body(mut self, body: impl Into<Element<'a, M>>) -> Self {
        self.body = Some(body.into());
        self
    }
    /// Back, at the left; `None` while it cannot be used (a step is busy).
    pub fn back(mut self, back: Option<M>) -> Self {
        self.back = back;
        self
    }
    pub fn actions(mut self, actions: Vec<Element<'a, M>>) -> Self {
        self.actions = actions;
        self
    }
}

impl<'a, M: Clone + 'a> From<SetupCard<'a, M>> for Element<'a, M> {
    fn from(c: SetupCard<'a, M>) -> Self {
        let centred = c.lead.is_some();
        let align = if centred {
            alignment::Horizontal::Center
        } else {
            alignment::Horizontal::Left
        };
        let mut parts = column![].spacing(tokens::form::SECTION_GAP);
        if let Some((labels, current)) = c.track {
            parts = parts.push(step_track(labels, current));
        }
        let mut head = column![].spacing(tokens::space::SM).align_x(align);
        if let Some(lead) = c.lead {
            let mark: Element<'a, M> = match lead {
                Lead::Logo => logo(tokens::size::LOGO_SETUP),
                Lead::Tile(icon, tone) => super::tile(icon, tone, super::TileSize::Lg),
            };
            head =
                head.push(container(mark).padding(iced::Padding::ZERO.bottom(tokens::space::SM)));
        }
        head = head.push(typography::title(c.title)).push(
            typography::body(c.line)
                .class(TextClass::Secondary)
                .align_x(align),
        );
        parts = parts.push(head.width(Length::Fill));
        if let Some(body) = c.body {
            parts = parts.push(body);
        }
        let mut buttons = row![]
            .spacing(tokens::form::BUTTON_GAP)
            .align_y(alignment::Vertical::Center);
        if let Some(back) = c.back {
            buttons = buttons.push(Button::ghost("Back").on_press(back));
        }
        // A centred card's button spans it; a step's sit at the right.
        if !centred {
            buttons = buttons.push(space::horizontal());
        }
        for a in c.actions {
            buttons = buttons.push(a);
        }
        parts = parts.push(buttons);
        container(parts)
            .padding(tokens::space::XL)
            .width(Length::Fixed(tokens::layout::SETUP_WIDTH))
            .class(Class::Modal)
            .into()
    }
}

/// The window during first run: the title band (traffic lights and a
/// place to drag the window by, nothing else to reach yet) over the card,
/// centred, scrolling when the window is short.
pub fn setup_screen<'a, M: 'a>(
    band: impl Into<Element<'a, M>>,
    card: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    let card = container(card).padding(tokens::layout::SETUP_MARGIN);
    container(column![
        container(band)
            .height(tokens::layout::CHROME_HEIGHT)
            .width(Length::Fill),
        super::centered_fit(container(card).center_x(Length::Fill)),
    ])
    .width(Length::Fill)
    .height(Length::Fill)
    .class(Class::App)
    .into()
}

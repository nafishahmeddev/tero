//! First-run parts: a step track, a meter, a notice, a choice row, a feature line and a
//! shortcut line. The steps themselves are in [`super::onboarding`].
use super::keycaps;
use super::typography::{self, Type};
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

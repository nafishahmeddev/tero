//! A conversation with AI as part of the session: one thin line down the
//! terminal's edge joins the questions, the answers, and the real
//! commands with their output (docs/design/ai-thread.md). It stands in the
//! room the terminal leaves beside its text, so nothing is moved: answers
//! start where the terminal's lines do.
use super::answer::{Risk, risk_line};
use super::{Button, Size, kbd, tip, typography};
use crate::style::{button::Class as Btn, container::Class, text::Class as TextClass};
use crate::{Element, Icon, Theme, Tone, tokens};
use iced::widget::tooltip::Position;
use iced::widget::{column, container, row, space, stack};
use iced::{Length, alignment};

/// What a turn is, as its mark on the line says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    /// A question: the line starts here.
    Asked,
    /// What the model said.
    Said,
    /// A command that ended well.
    Done,
    /// A command that failed.
    Failed,
    /// Lines that go on from the turn above.
    Goes,
}

/// `body` as a turn of a conversation, with the line beside it. `last`:
/// the line ends at its mark.
pub fn turn<'a, M: 'a>(what: Turn, last: bool, body: impl Into<Element<'a, M>>) -> Element<'a, M> {
    // A question has its sparkle in its own line; here the line begins.
    let node: Option<Element<'a, M>> = match what {
        Turn::Asked => Some(
            container(
                space()
                    .width(tokens::rail::START)
                    .height(tokens::rail::START),
            )
            .class(Class::RailStart)
            .into(),
        ),
        Turn::Said => Some(Icon::Sparkle.view(tokens::icon::XS, TextClass::Tone(Tone::Accent))),
        Turn::Done => Some(Icon::Check.view(tokens::icon::XS, TextClass::Tone(Tone::Success))),
        Turn::Failed => Some(Icon::Close.view(tokens::icon::XS, TextClass::Tone(Tone::Danger))),
        Turn::Goes => None,
    };
    let line = |height: Length| {
        container(space().width(tokens::rail::LINE).height(height)).class(Class::Rail)
    };
    // The mark stands beside the first line of what it marks. Above the
    // first and below the last there is no line.
    let above: Element<'a, M> = match what {
        Turn::Asked => space().height(tokens::rail::ABOVE_START).into(),
        Turn::Said => line(tokens::rail::ABOVE_WORDS.into()).into(),
        _ => line(tokens::rail::ABOVE_LINE.into()).into(),
    };
    let below: Element<'a, M> = if last && node.is_some() {
        space().height(Length::Fill).into()
    } else {
        line(Length::Fill).into()
    };
    let rail = column![above]
        .push(node)
        .push(below)
        .width(tokens::space::LG)
        .align_x(alignment::Horizontal::Center);
    stack![container(body).width(Length::Fill), rail].into()
}

/// What the model said, between the terminal's lines: its words on the
/// terminal's own background.
pub fn turn_words<'a, M: 'a>(words: impl Into<Element<'a, M>>) -> Element<'a, M> {
    container(container(words).max_width(tokens::prose::MEASURE))
        .padding([tokens::space::SM, tokens::space::LG])
        .width(Length::Fill)
        .into()
}

/// Where the next step stands.
pub enum NextState<'a, M> {
    Ready {
        on_run: M,
    },
    /// It can do harm: what it does and where, and the second press.
    Confirm {
        asks: &'a str,
        on_run: M,
        on_cancel: M,
    },
}

/// The step the model suggests, waiting on the prompt line. Run makes it
/// the real line.
pub struct NextStep<'a, M> {
    /// The shell's prompt, as the terminal draws it.
    pub prompt: Element<'a, M>,
    pub line: &'a str,
    pub risk: Risk,
    pub reason: Option<&'a str>,
    pub state: NextState<'a, M>,
    pub on_edit: M,
    pub on_dismiss: M,
}

impl<'a, M: Clone + 'a> NextStep<'a, M> {
    pub fn view(self, theme: &Theme) -> Element<'a, M> {
        let icon = |i: Icon, does: &'a str, m: M| {
            tip(
                Button::icon_only(i)
                    .size(Size::Sm)
                    .class(Btn::Ghost)
                    .on_press(m),
                does,
                Position::Top,
            )
        };
        let mut head = row![
            self.prompt,
            container(super::markdown::shell_line(theme, self.line)).width(Length::Fill),
        ]
        .align_y(alignment::Vertical::Center);
        let foot: Option<Element<'a, M>> = match self.state {
            NextState::Ready { on_run } => {
                head = head.push(
                    row![
                        icon(Icon::Edit, "Edit at the prompt", self.on_edit),
                        icon(Icon::Close, "Not this  Esc", self.on_dismiss),
                        Button::primary("Run")
                            .icon(Icon::Run)
                            .size(Size::Sm)
                            .on_press(on_run),
                        kbd(super::inline::RUN_KEYS),
                    ]
                    .spacing(tokens::space::XS)
                    .align_y(alignment::Vertical::Center),
                );
                risk_line(self.risk, self.reason)
            }
            NextState::Confirm {
                asks,
                on_run,
                on_cancel,
            } => {
                head = head.push(
                    row![
                        Button::ghost("Cancel").size(Size::Sm).on_press(on_cancel),
                        Button::danger("Run anyway")
                            .icon(Icon::Run)
                            .size(Size::Sm)
                            .on_press(on_run),
                    ]
                    .spacing(tokens::space::XS)
                    .align_y(alignment::Vertical::Center),
                );
                Some(
                    row![
                        Icon::Warning.view(tokens::icon::SM, TextClass::Tone(Tone::Danger)),
                        typography::small(asks).class(TextClass::Primary),
                    ]
                    .spacing(tokens::space::INLINE)
                    .align_y(alignment::Vertical::Center)
                    .into(),
                )
            }
        };
        container(column![head].push(foot).spacing(tokens::space::XS))
            .padding([tokens::space::SM, tokens::space::LG])
            .width(Length::Fill)
            .class(Class::AiBand)
            .into()
    }
}

/// What the model can still see, and how much of its room that takes.
pub struct Sees<M> {
    /// "5 commands, 3 answers".
    pub what: String,
    /// 0 to 1.
    pub full: f32,
    pub on_open: M,
}

impl<M: Clone + 'static> Sees<M> {
    pub fn view<'a>(self) -> Element<'a, M> {
        let full = self.full.clamp(0.0, 1.0);
        let part = |x: f32| (x * 1000.0).round().max(1.0) as u16;
        let bar = row![
            container(space().height(tokens::rail::METER[1]))
                .width(Length::FillPortion(part(full)))
                .class(Class::Progress { reached: true }),
            container(space().height(tokens::rail::METER[1]))
                .width(Length::FillPortion(part(1.0 - full)))
                .class(Class::Progress { reached: false }),
        ]
        .width(tokens::rail::METER[0]);
        iced::widget::button(
            row![
                typography::small(format!("Sees {}", self.what)),
                bar,
                typography::small(format!("{}% full", (full * 100.0).round())),
            ]
            .spacing(tokens::space::SM)
            .align_y(alignment::Vertical::Center),
        )
        .padding(tokens::inset::CHIP)
        .class(Btn::Ghost)
        .on_press(self.on_open)
        .into()
    }
}

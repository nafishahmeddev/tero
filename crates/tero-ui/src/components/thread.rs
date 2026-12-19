//! A conversation with AI as part of the session: one thin line down the
//! terminal's edge joins the questions, the answers, and the real
//! commands with their output (docs/design/ai-thread.md). It stands in the
//! room the terminal leaves beside its text, so nothing is moved: answers
//! start where the terminal's lines do.
use super::ai::{mark, thinking};
use super::answer::{Risk, risk_line};
use super::inline::{RUN_KEYS, keys};
use super::markdown::{markdown_partial, typed_line};
use super::{Button, Size, chip, kbd, tip, typography};
use crate::style::{button::Class as Btn, container::Class, text::Class as TextClass};
use crate::theme::TerminalStyle;
use crate::{Element, Icon, Theme, Tone, tokens};
use iced::widget::tooltip::Position;
use iced::widget::{column, container, hover, row, rule, scrollable, space, stack, text};
use iced::{Color, Length, alignment};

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
    /// A command that runs, or ended without saying how; or lines that
    /// go on from the turn above.
    Goes,
}

/// What the line down the terminal's edge is drawn in, beside the
/// terminal's own rows.
pub fn rail_color(theme: &Theme) -> Color {
    crate::style::container::rail(theme)
}

/// `body` as a turn of a conversation, with the line beside it. `last`:
/// the line ends at its mark. `middle`: how far down the middle of its
/// first line is, where the mark stands.
pub fn turn<'a, M: 'a>(
    what: Turn,
    last: bool,
    middle: f32,
    body: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    let icon = |i: Icon, tone| i.view(tokens::icon::XS, TextClass::Tone(tone));
    // A question has its sparkle in its own line; here the line begins.
    let (node, high): (Option<Element<'a, M>>, f32) = match what {
        Turn::Asked => (
            Some(
                container(
                    space()
                        .width(tokens::rail::START)
                        .height(tokens::rail::START),
                )
                .class(Class::RailStart)
                .into(),
            ),
            tokens::rail::START,
        ),
        Turn::Said => (Some(icon(Icon::Sparkle, Tone::Accent)), tokens::icon::XS),
        Turn::Done => (Some(icon(Icon::Check, Tone::Success)), tokens::icon::XS),
        Turn::Failed => (Some(icon(Icon::Close, Tone::Danger)), tokens::icon::XS),
        Turn::Goes => (None, 0.0),
    };
    let line = |height: Length| {
        container(space().width(tokens::rail::LINE).height(height)).class(Class::Rail)
    };
    // Above the first and below the last there is no line.
    let above = (middle - high / 2.0).max(0.0);
    let above: Element<'a, M> = match what {
        Turn::Asked => space().height(above).into(),
        _ => line(above.into()).into(),
    };
    let below: Element<'a, M> = if last && node.is_some() {
        space().height(Length::Fill).into()
    } else {
        line(Length::Fill).into()
    };
    let rail = column![above]
        .push(node)
        .push(below)
        .width(tokens::rail::WIDTH)
        .align_x(alignment::Horizontal::Center);
    stack![container(body).width(Length::Fill), rail].into()
}

/// The mark beside a line of the terminal itself, `high` as that is: a
/// command an answer gave.
pub fn turn_mark<'a, M: 'a>(what: Turn, high: f32) -> Element<'a, M> {
    let line = space().height(high).width(tokens::space::LG);
    container(turn(what, false, high / 2.0, line))
        .width(tokens::space::LG)
        .into()
}

/// What the model said, between the terminal's lines: its words on the
/// terminal's own background.
pub fn turn_words<'a, M: 'a>(words: impl Into<Element<'a, M>>) -> Element<'a, M> {
    container(container(words).max_width(tokens::prose::MEASURE))
        .padding([tokens::space::SM, tokens::space::LG])
        .width(Length::Fill)
        .into()
}

/// A whole answer. Who wrote it and a way to copy it show while the
/// pointer is on it.
pub fn answer_words<'a, M: Clone + 'a>(
    words: impl Into<Element<'a, M>>,
    source: &'a str,
    on_copy: M,
) -> Element<'a, M> {
    let about = container(
        row![
            typography::small(source),
            tip(
                Button::icon_only(Icon::Copy)
                    .size(Size::Sm)
                    .class(Btn::Ghost)
                    .on_press(on_copy),
                "Copy the answer",
                Position::Top,
            ),
        ]
        .spacing(tokens::space::SM)
        .align_y(alignment::Vertical::Center),
    )
    .align_right(Length::Fill)
    .padding([0.0, tokens::space::LG]);
    hover(turn_words(words), about)
}

/// The answer on its way: what is being done, or the words so far.
pub fn turn_working<'a, M: Clone + 'a>(
    theme: &Theme,
    t: f32,
    doing: &'a str,
    so_far: Option<(&'a str, f32)>,
    on_stop: M,
) -> Element<'a, M> {
    let stop = keys([("Stop", &["Esc"], on_stop)]);
    let words: Element<'a, M> = match so_far {
        Some((text, since)) => markdown_partial(theme, text, since),
        None => thinking(theme, t, doing),
    };
    turn_words(
        row![container(words).width(Length::Fill), stop]
            .spacing(tokens::space::SM)
            .align_y(alignment::Vertical::Top),
    )
}

/// What a cloud model would be sent, before it goes.
pub fn turn_preview<'a, M: Clone + 'a>(
    sent: Element<'a, M>,
    to: &'a str,
    counts: &'a str,
    on_send: M,
    on_cancel: M,
) -> Element<'a, M> {
    turn_words(
        column![
            row![
                Icon::Cloud.view(tokens::icon::SM, TextClass::Muted),
                typography::small(to).class(TextClass::Primary),
            ]
            .spacing(tokens::space::INLINE)
            .align_y(alignment::Vertical::Center),
            sent,
            row![
                typography::small(counts).width(Length::Fill),
                keys([
                    ("Send", &["Return"], on_send),
                    ("Cancel", &["Esc"], on_cancel),
                ]),
            ]
            .align_y(alignment::Vertical::Center),
        ]
        .spacing(tokens::space::SM),
    )
}

/// Why no answer came, and what to do about it.
pub fn turn_failed<'a, M: Clone + 'a>(
    why: String,
    way_out: Option<(&'a str, M)>,
    on_retry: Option<M>,
) -> Element<'a, M> {
    turn_words(
        row![typography::small(why).class(TextClass::Primary)]
            .push(way_out.map(|(label, m)| Button::ghost(label).size(Size::Sm).on_press(m)))
            .push(on_retry.map(|m| Button::secondary("Try again").size(Size::Sm).on_press(m)))
            .spacing(tokens::space::SM)
            .align_y(alignment::Vertical::Center),
    )
}

/// A question as the line of the terminal it was asked on. A press
/// closes its conversation to this one line, and opens it again.
pub struct AskedLine<'a, M> {
    /// The shell's prompt as it stood, without its sign.
    pub prompt: Option<Element<'a, M>>,
    pub words: &'a str,
    pub look: TerminalStyle,
    /// The conversation is closed, and came to this.
    pub came_to: Option<String>,
    pub on_press: M,
}

impl<'a, M: Clone + 'a> AskedLine<'a, M> {
    pub fn view(self) -> Element<'a, M> {
        let l = self.look;
        let high = l.size * l.line_height;
        let words = text(self.words)
            .font(l.font)
            .size(l.size)
            .line_height(l.line_height)
            .class(TextClass::Primary);
        let folded = self.came_to.is_some();
        let line = row![]
            .push(self.prompt)
            .push(container(mark()).center_y(high))
            .push(container(words).width(if folded { Length::Shrink } else { Length::Fill }))
            .push(
                self.came_to
                    .map(|c| container(typography::small(c)).center_y(high)),
            )
            .spacing(tokens::space::SM);
        iced::widget::button(line)
            .padding([0.0, tokens::space::LG])
            .width(Length::Fill)
            .class(Btn::Row { selected: false })
            .on_press(self.on_press)
            .into()
    }
}

/// Where the step stands.
pub enum NextState<'a, M> {
    /// `does`: what the press does ("Run", "Connect and run"). `keys`:
    /// ⌘Return does it too.
    Ready {
        does: &'a str,
        keys: bool,
        on_run: M,
    },
    /// Why it can't run now ("A program is running in this session").
    Blocked(&'a str),
    /// It can do harm, or its host asks every time: what it does and
    /// where, and the second press.
    Confirm {
        asks: &'a str,
        harm: bool,
        on_run: M,
        on_cancel: M,
    },
    /// On its way, or running in another session.
    Busy(&'a str),
    /// It ended in another session: how, and the way there.
    Ended {
        how: &'a str,
        well: bool,
        on_show: M,
    },
}

/// The step the model suggests, waiting on the prompt line. Run makes it
/// the real line. Set aside, it stands quietly under its answer.
pub struct NextStep<'a, M> {
    /// The shell's prompt, as the terminal draws it, when it waits there.
    pub prompt: Option<Element<'a, M>>,
    pub line: &'a str,
    pub look: TerminalStyle,
    pub risk: Risk,
    pub reason: Option<&'a str>,
    /// The other host it is for.
    pub on_host: Option<&'a str>,
    pub state: NextState<'a, M>,
    pub on_edit: M,
    pub on_copy: M,
    /// Sets it aside.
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
        let waits = self.prompt.is_some();
        let mut acts = row![]
            .spacing(tokens::space::XS)
            .align_y(alignment::Vertical::Center);
        let about = risk_line(self.risk, self.reason);
        let mut foot: Option<Element<'a, M>> = None;
        match self.state {
            NextState::Ready { does, keys, on_run } => {
                let run = if waits {
                    Button::primary(does)
                } else {
                    Button::ghost(does)
                };
                acts = acts
                    .push(icon(Icon::Copy, "Copy", self.on_copy))
                    .push(icon(Icon::Edit, "Edit at the prompt", self.on_edit))
                    .push(waits.then(|| icon(Icon::Close, "Not now  Esc", self.on_dismiss)))
                    .push(run.icon(Icon::Run).size(Size::Sm).on_press(on_run))
                    .push(keys.then(|| kbd(RUN_KEYS)));
                foot = about;
            }
            NextState::Blocked(why) => {
                acts = acts.push(icon(Icon::Copy, "Copy", self.on_copy)).push(tip(
                    Button::ghost("Run").icon(Icon::Run).size(Size::Sm),
                    why,
                    Position::Top,
                ));
                foot = about;
            }
            NextState::Confirm {
                asks,
                harm,
                on_run,
                on_cancel,
            } => {
                let (tone, sure) = if harm {
                    (Tone::Danger, Button::danger("Run anyway"))
                } else {
                    (Tone::Warning, Button::primary("Run"))
                };
                acts = acts
                    .push(Button::ghost("Cancel").size(Size::Sm).on_press(on_cancel))
                    .push(sure.icon(Icon::Run).size(Size::Sm).on_press(on_run));
                // It says what it does; the badge would say it twice.
                foot = Some(
                    row![
                        Icon::Warning.view(tokens::icon::SM, TextClass::Tone(tone)),
                        typography::small(asks).class(TextClass::Primary),
                    ]
                    .spacing(tokens::space::INLINE)
                    .align_y(alignment::Vertical::Center)
                    .into(),
                );
            }
            NextState::Busy(doing) => acts = acts.push(super::status(doing, Tone::Accent)),
            NextState::Ended { how, well, on_show } => {
                let said = if well {
                    Button::ghost(how).icon(Icon::Success)
                } else {
                    Button::new(how, Btn::Soft(Tone::Danger))
                };
                acts = acts.push(said.size(Size::Sm).on_press(on_show));
            }
        }
        let host = self
            .on_host
            .map(|h| super::ai::attached(format!("On {h}"), false));
        let foot = (host.is_some() || foot.is_some()).then(|| {
            row![]
                .push(host)
                .push(foot)
                .spacing(tokens::space::SM)
                .align_y(alignment::Vertical::Center)
        });
        let head = row![]
            .push(self.prompt)
            .push(container(typed_line(theme, &self.look, self.line)).width(Length::Fill))
            .push(
                container(acts)
                    .height(tokens::control::SM)
                    .padding(iced::Padding::ZERO.left(tokens::space::SM)),
            )
            .align_y(alignment::Vertical::Center);
        container(column![head].push(foot).spacing(tokens::space::XS))
            .padding(iced::Padding {
                top: if waits {
                    tokens::space::SM
                } else {
                    tokens::space::XXS
                },
                bottom: tokens::space::SM,
                left: tokens::space::LG,
                right: tokens::space::LG,
            })
            .width(Length::Fill)
            .class(if waits {
                Class::AiBand
            } else {
                Class::Transparent
            })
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
            row![typography::small(format!("Sees {}", self.what)), bar]
                .spacing(tokens::space::SM)
                .align_y(alignment::Vertical::Center),
        )
        .padding(tokens::inset::CHIP)
        .class(Btn::Ghost)
        .on_press(self.on_open)
        .into()
    }
}

/// One thing the model sees.
pub struct Seen<M> {
    pub icon: Icon,
    pub what: String,
    /// A command, in the terminal's font.
    pub command: bool,
    /// Its size, or that its text was left out.
    pub note: String,
    /// `None`: it always goes.
    pub on_remove: Option<M>,
}

/// Everything the model sees, oldest first, each to be taken out.
fn seen_list<'a, M: Clone + 'a>(all: Vec<Seen<M>>) -> Element<'a, M> {
    let rows = all.into_iter().map(|s| {
        let what = if s.command {
            typography::mono_small(s.what)
        } else {
            typography::small(s.what)
        };
        row![
            s.icon.view(tokens::icon::XS, TextClass::Muted),
            container(
                what.class(TextClass::Primary)
                    .wrapping(text::Wrapping::None)
            )
            .width(Length::Fill)
            .clip(true),
            typography::small(s.note),
        ]
        .push(match s.on_remove {
            Some(m) => Element::from(tip(
                Button::icon_only(Icon::Close)
                    .size(Size::Sm)
                    .class(Btn::Ghost)
                    .on_press(m),
                "Take out",
                Position::Top,
            )),
            None => space().width(tokens::control::SM).into(),
        })
        .height(tokens::control::SM)
        .spacing(tokens::space::SM)
        .align_y(alignment::Vertical::Center)
        .into()
    });
    container(
        scrollable(
            container(column(rows).spacing(tokens::space::XXS))
                .padding(iced::Padding::ZERO.right(tokens::space::MD)),
        )
        .anchor_bottom()
        .height(Length::Shrink),
    )
    .max_height(tokens::layout::SENT_PREVIEW_HEIGHT)
    .into()
}

/// The prompt line while it takes a question: the shell's own prompt,
/// the mark where its sign was, then what is typed.
pub struct AskLine<'a, M> {
    /// `None`: the question stands under what is typed or runs there.
    pub prompt: Option<Element<'a, M>>,
    pub field: Element<'a, M>,
    pub look: TerminalStyle,
    /// Lines selected for it ("3 lines selected"), and what lets go of
    /// them.
    pub picked: Option<(&'a str, M)>,
    /// What of the session goes with it.
    pub sees: Option<Sees<M>>,
    /// The same one by one, while that is open.
    pub list: Option<Vec<Seen<M>>>,
    /// Where it goes ("On this Mac").
    pub goes_to: String,
    pub on_ask: M,
    pub on_back: M,
    /// Starts a new conversation, when there is one to leave.
    pub on_anew: Option<M>,
    /// Why it can't be asked now, and the way out if there is one.
    pub blocked: Option<(String, Option<(&'a str, M)>)>,
}

/// ⌘⇧I, or Ctrl+Shift+Alt+I where there is no ⌘.
pub const ANEW_KEYS: &[&str] = if cfg!(target_os = "macos") {
    &["⌘", "⇧", "I"]
} else {
    &["Ctrl", "Shift", "Alt", "I"]
};

impl<'a, M: Clone + 'static> AskLine<'a, M> {
    pub fn view(self) -> Element<'a, M> {
        let high = self.look.size * self.look.line_height;
        let line = row![]
            .push(self.prompt)
            .push(container(mark()).center_y(high))
            .push(container(self.field).width(Length::Fill))
            .spacing(tokens::space::SM)
            .align_y(alignment::Vertical::Top);
        let under: Element<'a, M> = if let Some((why, way_out)) = self.blocked {
            row![
                Icon::Warning.view(tokens::icon::SM, TextClass::Tone(Tone::Warning)),
                typography::small(why)
                    .class(TextClass::Primary)
                    .width(Length::Fill),
            ]
            .push(way_out.map(|(label, go)| Button::secondary(label).size(Size::Sm).on_press(go)))
            .spacing(tokens::space::SM)
            .align_y(alignment::Vertical::Center)
            .into()
        } else {
            let mut left = row![]
                .spacing(tokens::space::XS)
                .align_y(alignment::Vertical::Center);
            if let Some((label, off)) = self.picked {
                left = left.push(chip(label, Tone::Accent, off));
            }
            left = left
                .push(self.sees.map(Sees::view))
                .push(container(typography::small(self.goes_to)).padding(tokens::inset::CHIP));
            let mut right = row![keys([("Ask", &["Return"], self.on_ask)])]
                .spacing(tokens::space::XXS)
                .align_y(alignment::Vertical::Center);
            if let Some(m) = self.on_anew {
                right = right.push(keys([("New conversation", ANEW_KEYS, m)]));
            }
            right = right.push(keys([("Back", &["Esc"], self.on_back)]));
            // On a narrow pane the keys go under what it sees.
            row![left, right]
                .spacing(tokens::space::MD)
                .align_y(alignment::Vertical::Center)
                .wrap()
                .vertical_spacing(tokens::space::XS)
                .into()
        };
        let hairline = || rule::horizontal(1);
        let band = container(column![
            hairline(),
            container(
                column![line]
                    .push(self.list.map(seen_list))
                    .push(under)
                    .spacing(tokens::space::SM)
            )
            .padding([tokens::space::SM, tokens::space::LG]),
            hairline(),
        ])
        .width(Length::Fill)
        .class(Class::AiBand);
        band.into()
    }
}

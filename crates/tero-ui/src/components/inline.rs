//! AI inside the terminal's own flow: the question on the prompt line,
//! the answer between the lines it is about, the offer under a failed
//! command. Nothing here is docked or floats (docs/design/ai-v0.3.md).
use super::ai::{mark, progress, thinking};
use super::answer::{Risk, risk_line};
use super::markdown::{OnCopy, markdown, markdown_partial};
use super::{Button, Size, chip, kbd, tip, typography};
use crate::style::{button::Class as Btn, container::Class, text::Class as TextClass};
use crate::{Element, Icon, Theme, Tone, tokens};
use iced::widget::tooltip::Position;
use iced::widget::{Column, column, container, row, space};
use iced::{Length, alignment};

/// What every inline piece sits on: the terminal's width, a quiet fill
/// and a hairline above and below, so it reads as part of the scrollback.
/// While `busy` the progress line runs along its top.
pub fn inline_band<'a, M: 'a>(
    t: f32,
    busy: bool,
    body: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    let line = || iced::widget::rule::horizontal(1);
    let top: Element<'a, M> = if busy {
        progress(t, true)
    } else {
        line().into()
    };
    let band = container(column![
        top,
        container(body)
            .width(Length::Fill)
            .padding([tokens::space::MD, tokens::space::LG]),
        line(),
    ])
    .width(Length::Fill)
    .class(Class::AiBand);
    // Clear of the lines it sits between.
    container(band).padding([tokens::space::SM, 0.0]).into()
}

/// One thing that goes with a question; `on_remove` takes it off.
pub struct Attached<'a, M> {
    pub label: &'a str,
    pub on_remove: Option<M>,
}

/// The prompt line while it takes a question: the shell's own prompt,
/// then the mark where its `$` was, then what is typed.
pub struct InlineAsk<'a, M> {
    /// The shell's prompt as it stands on that line. `None`: the question
    /// stands under what is typed or runs there.
    pub prompt: Option<Element<'a, M>>,
    /// The question's field.
    pub field: Element<'a, M>,
    pub attached: Vec<Attached<'a, M>>,
    /// Where it goes ("On this Mac").
    pub goes_to: String,
    pub on_ask: M,
    pub on_new_line: M,
    pub on_back: M,
    /// Why it can't be asked now, and the way out if there is one.
    pub blocked: Option<(String, Option<(&'a str, M)>)>,
}

impl<'a, M: Clone + 'a> InlineAsk<'a, M> {
    pub fn view(self, t: f32) -> Element<'a, M> {
        let line = row![]
            .push(self.prompt)
            .push(mark())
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
            let (chips, goes_to) = (self.attached, self.goes_to);
            let (ask, new_line, back) = (self.on_ask, self.on_new_line, self.on_back);
            iced::widget::responsive(move |room| {
                let mut all = row![].spacing(tokens::space::XS);
                for a in &chips {
                    all = all.push(match a.on_remove.clone() {
                        Some(m) => chip(a.label, Tone::Neutral, m),
                        None => super::ai::attached(a.label, false),
                    });
                }
                let all = container(all.wrap().vertical_spacing(tokens::space::XS));
                let foot = row![
                    typography::small(goes_to.clone()),
                    keys([
                        ("Ask", &["Return"], ask.clone()),
                        ("New line", &["Shift", "Return"], new_line.clone()),
                        ("Back", &["Esc"], back.clone()),
                    ]),
                ]
                .spacing(tokens::space::SM)
                .align_y(alignment::Vertical::Center);
                // Narrow, the keys go under the chips rather than beside.
                if room.width >= tokens::prose::MEASURE {
                    row![all.width(Length::Fill), foot]
                        .spacing(tokens::space::SM)
                        .align_y(alignment::Vertical::Center)
                        .into()
                } else {
                    column![all, container(foot).align_right(Length::Fill)]
                        .spacing(tokens::space::XS)
                        .into()
                }
            })
            .height(Length::Shrink)
            .into()
        };
        inline_band(t, false, column![line, under].spacing(tokens::space::SM))
    }
}

/// Where a suggested command stands.
pub enum CommandState<'a, M> {
    /// Ready. `keys`: ⌘Return runs this one, so it says so. `does`: what
    /// the press does ("Run", "Connect and run").
    Ready {
        does: &'a str,
        keys: bool,
        on_run: M,
    },
    /// Waits for its session's prompt ("Connecting", "Waiting").
    Waiting(&'a str),
    /// Run was pressed and it can do harm, or its host asks every time:
    /// what it does and where, and the second press.
    Confirm {
        asks: &'a str,
        /// It can do harm; otherwise it is the host that asks.
        harm: bool,
        on_run: M,
        on_cancel: M,
    },
    Running,
    /// It ran: how it ended, and the way to its output.
    Ran {
        ended: &'a str,
        on_show: M,
    },
    Failed {
        ended: &'a str,
        on_show: M,
        /// `None`: there is nothing to look into.
        on_fix: Option<M>,
    },
    /// A step before it failed.
    NotRun,
    /// Why it can't run now ("A program is running in this session").
    Blocked(&'a str),
}

/// A command an answer suggests: the line, what can be done with it, and
/// once it ran, how it ended. Nothing here runs without a press.
pub struct InlineCommand<'a, M> {
    /// Its place among several, from 1.
    pub step: Option<usize>,
    pub line: &'a str,
    pub risk: Risk,
    pub reason: Option<&'a str>,
    /// The other host it is for.
    pub on_host: Option<String>,
    pub state: CommandState<'a, M>,
    pub on_edit: M,
    pub on_copy: M,
}

impl<'a, M: Clone + 'a> InlineCommand<'a, M> {
    fn view(self, theme: &Theme) -> Element<'a, M> {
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
        let mut head = row![]
            .spacing(tokens::space::XS)
            .align_y(alignment::Vertical::Center);
        if let Some(n) = self.step {
            head = head.push(
                container(typography::small(n.to_string()).class(TextClass::Muted))
                    .width(tokens::prose::INDENT),
            );
        }
        head = head
            .push(container(super::markdown::shell_line(theme, self.line)).width(Length::Fill))
            .push(icon(Icon::Copy, "Copy", self.on_copy))
            .push(icon(Icon::Edit, "Edit at the prompt", self.on_edit));
        let note = |icon: Icon, tone: Tone, words: &'a str| {
            row![
                icon.view(tokens::icon::SM, TextClass::Tone(tone)),
                typography::small(words).class(TextClass::Primary),
            ]
            .spacing(tokens::space::INLINE)
            .align_y(alignment::Vertical::Center)
        };
        let mut foot: Option<Element<'a, M>> = None;
        let mut asking = false;
        match self.state {
            CommandState::Ready { does, keys, on_run } => {
                // One main button in an answer: the one ⌘Return presses.
                let run = if keys {
                    Button::primary(does)
                } else {
                    Button::secondary(does)
                };
                head = head.push(run.icon(Icon::Run).size(Size::Sm).on_press(on_run));
                if keys {
                    head = head.push(kbd(RUN_KEYS));
                }
            }
            CommandState::Confirm {
                asks,
                harm,
                on_run,
                on_cancel,
            } => {
                asking = true;
                let (tone, sure) = if harm {
                    (Tone::Danger, Button::danger("Run anyway"))
                } else {
                    (Tone::Warning, Button::primary("Run"))
                };
                foot = Some(
                    row![
                        container(note(Icon::Warning, tone, asks)).width(Length::Fill),
                        Button::ghost("Cancel").size(Size::Sm).on_press(on_cancel),
                        sure.icon(Icon::Run).size(Size::Sm).on_press(on_run),
                    ]
                    .spacing(tokens::space::SM)
                    .align_y(alignment::Vertical::Center)
                    .into(),
                );
            }
            CommandState::Waiting(why) => head = head.push(super::status(why, Tone::Accent)),
            CommandState::Running => head = head.push(super::status("Running", Tone::Accent)),
            CommandState::Ran { ended, on_show } => {
                head = head.push(
                    Button::ghost(ended)
                        .icon(Icon::Success)
                        .size(Size::Sm)
                        .on_press(on_show),
                );
            }
            CommandState::Failed {
                ended,
                on_show,
                on_fix,
            } => {
                head = head
                    .push(
                        Button::new(ended, Btn::Soft(Tone::Danger))
                            .size(Size::Sm)
                            .on_press(on_show),
                    )
                    .push(on_fix.map(fix_button));
            }
            CommandState::NotRun => head = head.push(typography::small("Not run")),
            CommandState::Blocked(why) => {
                head = head.push(tip(
                    Button::primary("Run").icon(Icon::Run).size(Size::Sm),
                    why,
                    Position::Top,
                ));
            }
        }
        // The confirmation says what it does; the badge would say it twice.
        if !asking {
            let mut about = row![]
                .spacing(tokens::space::SM)
                .align_y(alignment::Vertical::Center);
            let rated = risk_line(self.risk, self.reason);
            let has = rated.is_some() || self.on_host.is_some();
            if let Some(h) = self.on_host {
                about = about.push(super::ai::attached(h, false));
            }
            about = about.push(rated);
            foot = has.then(|| about.into());
        }
        container(column![head].push(foot).spacing(tokens::space::XS))
            .padding(tokens::prose::COMMAND)
            .width(Length::Fill)
            .class(Class::Sunken)
            .into()
    }
}

/// What came back for a question.
pub enum InlineBody<'a, M> {
    /// Nothing yet: what it is doing, in its own words.
    Thinking { doing: &'a str },
    /// The answer so far.
    Streaming { text: &'a str, since: f32 },
    /// The whole answer, and the commands it suggests.
    Answer {
        text: &'a str,
        /// Copies the answer, or a piece of code in it.
        on_copy: OnCopy<'a, M>,
        /// Hears what of its text is selected.
        on_pick: Box<dyn Fn(Option<String>) -> M + 'a>,
        commands: Vec<InlineCommand<'a, M>>,
        /// Runs every step in turn, stopping at the first that fails;
        /// offered when all of them only read.
        on_run_all: Option<M>,
        /// Questions that follow from it, asked with a press.
        next: Vec<(&'a str, M)>,
    },
    /// What a cloud model would be sent, before it goes.
    Preview {
        sent: Element<'a, M>,
        to: &'a str,
        counts: &'a str,
        on_send: M,
    },
    /// What went wrong, and what to do about it.
    Failed {
        why: String,
        way_out: Option<(&'a str, M)>,
        on_retry: Option<M>,
    },
}

/// A question and its answer, between the terminal's lines.
pub struct InlineAnswer<'a, M> {
    pub question: &'a str,
    /// Where the answer came from.
    pub source: &'a str,
    pub body: InlineBody<'a, M>,
    /// Stops it while it works, closes it after.
    pub on_close: M,
}

impl<'a, M: Clone + 'a> InlineAnswer<'a, M> {
    pub fn view(self, theme: &Theme, t: f32) -> Element<'a, M> {
        let working = matches!(
            self.body,
            InlineBody::Thinking { .. } | InlineBody::Streaming { .. }
        );
        let mut head = row![
            mark(),
            typography::label(self.question)
                .class(TextClass::Primary)
                .width(Length::Fill),
            typography::small(self.source),
        ]
        .spacing(tokens::space::SM)
        .align_y(alignment::Vertical::Center);
        if working {
            head = head.push(keys([("Stop", &["Esc"], self.on_close.clone())]));
        } else {
            if let InlineBody::Answer { text, on_copy, .. } = &self.body {
                head = head.push(tip(
                    Button::icon_only(Icon::Copy)
                        .size(Size::Sm)
                        .class(Btn::Ghost)
                        .on_press(on_copy((*text).to_owned())),
                    "Copy the answer",
                    Position::Top,
                ));
            }
            head = head.push(tip(
                Button::icon_only(Icon::Close)
                    .size(Size::Sm)
                    .class(Btn::Ghost)
                    .on_press(self.on_close.clone()),
                "Close  Esc",
                Position::Top,
            ));
        }
        let mut body = Column::new()
            .spacing(tokens::space::MD)
            .max_width(tokens::prose::MEASURE);
        match self.body {
            InlineBody::Thinking { doing } => body = body.push(thinking(theme, t, doing)),
            InlineBody::Streaming { text, since } => {
                body = body.push(markdown_partial(theme, text, since));
            }
            InlineBody::Answer {
                text,
                on_copy,
                on_pick,
                commands,
                on_run_all,
                next,
            } => {
                body = body.push(markdown(theme, text, Some(&on_copy), on_pick));
                if !commands.is_empty() {
                    let all = commands.into_iter().map(|c| c.view(theme));
                    body = body.push(column(all).spacing(tokens::space::SM));
                }
                if on_run_all.is_some() || !next.is_empty() {
                    let mut line = row![].spacing(tokens::space::SM);
                    if let Some(m) = on_run_all {
                        line = line.push(
                            Button::secondary("Run all")
                                .icon(Icon::Run)
                                .size(Size::Sm)
                                .on_press(m),
                        );
                    }
                    for (label, m) in next {
                        line = line.push(
                            Button::new(label, Btn::Soft(Tone::Neutral))
                                .size(Size::Sm)
                                .on_press(m),
                        );
                    }
                    body = body.push(line.wrap().vertical_spacing(tokens::space::SM));
                }
            }
            InlineBody::Preview {
                sent,
                to,
                counts,
                on_send,
            } => {
                body = body
                    .push(
                        row![
                            Icon::Cloud.view(tokens::icon::SM, TextClass::Muted),
                            typography::small(to).class(TextClass::Primary),
                        ]
                        .spacing(tokens::space::INLINE)
                        .align_y(alignment::Vertical::Center),
                    )
                    .push(sent)
                    .push(
                        row![
                            typography::small(counts).width(Length::Fill),
                            keys([
                                ("Send", &["Return"], on_send),
                                ("Cancel", &["Esc"], self.on_close),
                            ]),
                        ]
                        .align_y(alignment::Vertical::Center),
                    );
            }
            InlineBody::Failed {
                why,
                way_out,
                on_retry,
            } => {
                body = body.push(
                    row![
                        Icon::Warning.view(tokens::icon::SM, TextClass::Tone(Tone::Danger)),
                        typography::small(why)
                            .class(TextClass::Primary)
                            .width(Length::Fill),
                    ]
                    .push(way_out.map(|(label, m)| Button::ghost(label).size(Size::Sm).on_press(m)))
                    .push(
                        on_retry.map(|m| Button::secondary("Try again").size(Size::Sm).on_press(m)),
                    )
                    .spacing(tokens::space::SM)
                    .align_y(alignment::Vertical::Center),
                );
            }
        }
        // Every state's first line is as tall, so nothing jumps when the
        // answer lands.
        inline_band(
            t,
            working,
            column![
                head.height(tokens::control::SM),
                row![
                    space().width(tokens::icon::SM),
                    // One column: words, tables and commands end together.
                    container(body).max_width(tokens::prose::MEASURE)
                ]
                .spacing(tokens::space::SM)
            ]
            .spacing(tokens::space::XS),
        )
    }
}

/// ⌘Return, or Ctrl+Return where there is no ⌘.
pub(super) const RUN_KEYS: &[&str] = if cfg!(target_os = "macos") {
    &["⌘", "Return"]
} else {
    &["Ctrl", "Return"]
};

/// An earlier answer on one line: what was asked, and what it came to.
/// A press opens it again.
pub fn inline_past<'a, M: Clone + 'a>(
    question: &'a str,
    came_to: String,
    on_open: M,
) -> Element<'a, M> {
    iced::widget::button(
        row![
            mark(),
            typography::small(question).class(TextClass::Secondary),
            typography::small(came_to).class(TextClass::Muted),
        ]
        .spacing(tokens::space::SM)
        .align_y(alignment::Vertical::Center),
    )
    .padding([tokens::space::XS, tokens::space::LG])
    .width(Length::Fill)
    .class(Btn::Row { selected: false })
    .on_press(on_open)
    .into()
}

/// The one line under a failed command's output. `says`: how it ended,
/// or what its output shows ("Command not found"). `keys`: ⌘Return
/// presses it.
pub fn fix_hint<'a, M: Clone + 'a>(says: &'a str, keys: bool, on_fix: M) -> Element<'a, M> {
    container(
        row![super::status(says, Tone::Danger), fix_button(on_fix)]
            .push(keys.then(|| kbd(RUN_KEYS)))
            .spacing(tokens::space::SM)
            .align_y(alignment::Vertical::Center),
    )
    .padding([tokens::space::SM, tokens::space::LG])
    .into()
}

/// The line at the prompt that says, once, how to ask.
pub fn ask_hint<'a, M: Clone + 'a>(on_ask: M) -> Element<'a, M> {
    container(
        row![
            mark(),
            typography::small("To ask about this session, or for a command, type"),
            kbd(&["#"]),
            Button::new("Ask", Btn::Soft(Tone::Accent))
                .size(Size::Sm)
                .on_press(on_ask),
        ]
        .spacing(tokens::space::SM)
        .align_y(alignment::Vertical::Center),
    )
    .padding([tokens::space::SM, tokens::space::LG])
    .into()
}

fn fix_button<'a, M: Clone + 'a>(on_fix: M) -> Element<'a, M> {
    Button::new("Suggest a fix", Btn::Soft(Tone::Accent))
        .icon(Icon::Sparkle)
        .size(Size::Sm)
        .on_press(on_fix)
        .into()
}

/// What each key does, quiet, for the end of a line. Each can be pressed.
fn keys<'a, M: Clone + 'a, const N: usize>(all: [(&'a str, &[&'a str], M); N]) -> Element<'a, M> {
    row(all.into_iter().map(|(does, key, m)| {
        iced::widget::button(
            row![typography::small(does), kbd(key)]
                .spacing(tokens::space::XS)
                .align_y(alignment::Vertical::Center),
        )
        .padding(tokens::inset::CHIP)
        .class(Btn::Ghost)
        .on_press(m)
        .into()
    }))
    .spacing(tokens::space::XXS)
    .align_y(alignment::Vertical::Center)
    .into()
}

/// The prompt while a suggestion waits on it: `line` as the terminal
/// draws it, then the key that takes it.
pub fn prompt_hint<'a, M: Clone + 'a>(
    line: impl Into<Element<'a, M>>,
    key: &'a str,
    on_take: M,
) -> Element<'a, M> {
    row![
        container(line).width(Length::Fill),
        container(keys([("Take it", &[key], on_take)])).padding([0.0, tokens::space::LG]),
    ]
    .align_y(alignment::Vertical::Center)
    .into()
}

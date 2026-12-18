//! What a model's answer looks like in Tero: a suggested command with
//! its risk and the actions on it, the Ask bar it lands in, the exchanges
//! on the session panel's Answers page, and the exact text sent off this
//! computer with its secrets masked.
//!
//! These are AI surfaces, so they wear the AI layer (`super::ai`): the
//! glowing ring while working, the assistant's mark, bubbles. Each answer
//! is something to read or to put at the prompt; nothing here runs a
//! command.
use super::ai::{
    ai_ring, assistant_mark, bubble_mine, bubble_theirs, quiet, quote, streaming, suggestion,
    thinking,
};
use super::{Button, Size, TextField, badge, button_row, code_block, tip, typography};
use crate::style::{button::Class as Btn, container::Class, text::Class as TextClass};
use crate::theme::ai::AiLook;
use crate::{Element, Icon, Theme, Tone, fonts, tokens};
use iced::widget::text::{Span, Wrapping};
use iced::widget::tooltip::Position;
use iced::widget::{Column, column, container, rich_text, row, scrollable, space, span};
use iced::{Font, Length, alignment, border};

/// What running a suggested command can do, as Tero's own rules rate it
/// (never the model).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Risk {
    /// Reads only.
    #[default]
    Safe,
    /// Changes files, services or settings.
    Changes,
    /// Cannot be taken back.
    Danger,
}

impl Risk {
    /// The badge's words, none while safe.
    pub const fn badge(self) -> Option<&'static str> {
        match self {
            Risk::Safe => None,
            Risk::Changes => Some("Changes the system"),
            Risk::Danger => Some("Can't be undone"),
        }
    }

    const fn tone(self) -> Tone {
        match self {
            Risk::Safe => Tone::Neutral,
            Risk::Changes => Tone::Warning,
            Risk::Danger => Tone::Danger,
        }
    }
}

/// The badge for `risk`, with the rule's reason beside it; nothing for a
/// safe command.
pub fn risk_line<'a, M: 'a>(risk: Risk, reason: Option<&'a str>) -> Option<Element<'a, M>> {
    let words = risk.badge()?;
    let mut line = row![badge(words, risk.tone())]
        .spacing(tokens::space::SM)
        .align_y(alignment::Vertical::Center);
    if let Some(r) = reason {
        let why = typography::small(r);
        line = line.push(if risk == Risk::Danger {
            why.class(TextClass::Tone(Tone::Danger))
        } else {
            why
        });
    }
    Some(line.into())
}

/// A suggested command: the line in the terminal font, the model's one
/// sentence, the risk, and what can be done with it. Put at prompt types
/// the line without Enter; on a dangerous line it says "anyway".
pub struct CommandAnswer<'a, M> {
    pub line: &'a str,
    pub note: &'a str,
    pub risk: Risk,
    /// Why the rules rated it so ("Deletes files").
    pub reason: Option<&'a str>,
    pub on_put: M,
    pub on_copy: M,
    /// Back into the Ask field as text; none in a fix card.
    pub on_edit: Option<M>,
}

impl<'a, M: Clone + 'a> From<CommandAnswer<'a, M>> for Element<'a, M> {
    fn from(a: CommandAnswer<'a, M>) -> Self {
        iced::widget::responsive(move |room| {
            let wide = room.width >= tokens::layout::ANSWER_WIDE;
            // Wide, one line cut in the middle (the full line shows when
            // put at the prompt); narrow, the whole line, wrapped, so
            // nothing is hidden in a bubble.
            let line = code_block::<M>(if wide {
                typography::mono_fit(a.line.to_owned(), tokens::text::MONO, TextClass::Primary)
            } else {
                typography::mono(a.line)
                    .class(TextClass::Primary)
                    .wrapping(Wrapping::WordOrGlyph)
                    .into()
            });
            let mut about = column![typography::small(a.note)].spacing(tokens::space::SM);
            if let Some(r) = risk_line(a.risk, a.reason) {
                about = about.push(r);
            }
            let mut actions: Vec<Element<'a, M>> = vec![];
            if let Some(edit) = a.on_edit.clone() {
                actions.push(
                    Button::ghost("Edit")
                        .icon(Icon::Edit)
                        .size(Size::Sm)
                        .on_press(edit)
                        .into(),
                );
            }
            actions.push(
                Button::secondary("Copy")
                    .icon(Icon::Copy)
                    .size(Size::Sm)
                    .on_press(a.on_copy.clone())
                    .into(),
            );
            let put = if a.risk == Risk::Danger {
                Button::danger("Put at prompt anyway")
            } else {
                Button::primary("Put at prompt")
            };
            actions.push(
                put.icon(Icon::Terminal)
                    .size(Size::Sm)
                    .on_press(a.on_put.clone())
                    .into(),
            );
            // Wide (the Ask bar): what it does at the left, the actions at
            // the right, on one band. Narrow (a panel card): stacked.
            let foot: Element<'a, M> = if wide {
                row![
                    container(about).width(Length::Fill),
                    row(actions)
                        .spacing(tokens::form::BUTTON_GAP)
                        .align_y(alignment::Vertical::Center),
                ]
                .spacing(tokens::space::LG)
                .align_y(alignment::Vertical::Center)
                .into()
            } else {
                column![about, button_row(actions)]
                    .spacing(tokens::space::SM)
                    .into()
            };
            column![line, foot].spacing(tokens::space::SM).into()
        })
        .height(Length::Shrink)
        .into()
    }
}

/// Where an Ask request stands.
pub enum AskState<'a, M> {
    /// Writing the request; with nothing typed yet, `picks` offers a few.
    Typing { picks: Vec<(&'a str, M)> },
    /// The request is out: the ring lights, the field waits, Stop cancels.
    Thinking { on_stop: M },
    /// The command came back.
    Answer(CommandAnswer<'a, M>),
    /// It failed: the error's own sentence, and a way to try again.
    Failed { message: &'a str, on_retry: M },
    /// A cloud model is set and previews are on: what will be sent, and
    /// where, before anything goes.
    Preview {
        sends: &'a str,
        on_send: M,
        on_cancel: M,
    },
}

/// The Ask bar: one AI surface docked under the terminal, nearest the
/// prompt the command will land at. The answer opens above the field, so
/// the field keeps its place.
pub struct AskBar<'a, M> {
    pub id: &'static str,
    pub look: AiLook,
    /// Seconds on the app's clock, for the ring and the thinking state.
    pub t: f32,
    pub query: &'a str,
    pub state: AskState<'a, M>,
    pub on_input: Box<dyn Fn(String) -> M + 'a>,
    pub on_submit: M,
    pub on_close: M,
    /// The field was pressed: the keyboard is the field's now.
    pub on_focus: M,
}

impl<'a, M: Clone + 'a> AskBar<'a, M> {
    pub fn view(self, theme: &Theme) -> Element<'a, M> {
        let a = self;
        let thinking_now = matches!(a.state, AskState::Thinking { .. });
        // The ring lights while the bar is being used: typing or waiting.
        let lit = thinking_now || matches!(a.state, AskState::Typing { .. });
        let ready = !a.query.trim().is_empty();
        let mut field = TextField::new("Ask for a command, e.g. what's using port 8080", a.query)
            .id(a.id)
            .bare();
        if !thinking_now {
            field = field.on_input(a.on_input).on_submit(a.on_submit.clone());
        }
        let field = super::touched(field, a.on_focus);
        let mut line = row![
            assistant_mark(a.look, tokens::ai::MARK, a.t, false),
            container(field).width(Length::Fill),
        ]
        .spacing(tokens::space::SM)
        .align_y(alignment::Vertical::Center);

        let mut above: Option<Element<'a, M>> = None;
        let mut below: Option<Element<'a, M>> = None;
        match a.state {
            AskState::Typing { picks } => {
                line = line.push(tip(
                    Button::primary("")
                        .icon(Icon::Upload)
                        .size(Size::Sm)
                        .on_press_maybe(ready.then_some(a.on_submit)),
                    "Ask  ↵",
                    Position::Top,
                ));
                if !ready && !picks.is_empty() {
                    below = Some(
                        row(picks.into_iter().map(|(l, m)| suggestion(l, m)))
                            .spacing(tokens::space::XS)
                            .wrap()
                            .vertical_spacing(tokens::space::XS)
                            .into(),
                    );
                }
            }
            AskState::Thinking { on_stop } => {
                line = line.push(thinking(theme, a.t, "Thinking")).push(
                    Button::secondary("Stop")
                        .icon(Icon::Square)
                        .size(Size::Sm)
                        .on_press(on_stop),
                );
            }
            AskState::Answer(answer) => above = Some(answer.into()),
            AskState::Failed { message, on_retry } => {
                above = Some(failure(message, on_retry));
            }
            AskState::Preview {
                sends,
                on_send,
                on_cancel,
            } => {
                above = Some(
                    row![
                        Icon::Cloud.view(tokens::icon::SM, TextClass::Muted),
                        typography::small(sends).width(Length::Fill),
                        Button::ghost("Cancel").size(Size::Sm).on_press(on_cancel),
                        Button::primary("Send")
                            .icon(Icon::Upload)
                            .size(Size::Sm)
                            .on_press(on_send),
                    ]
                    .spacing(tokens::space::SM)
                    .align_y(alignment::Vertical::Center)
                    .into(),
                );
            }
        }
        line = line.push(tip(
            Button::icon_only(Icon::Close)
                .size(Size::Sm)
                .class(Btn::Ghost)
                .on_press(a.on_close),
            "Close  Esc",
            Position::Top,
        ));

        let mut body = Column::new().spacing(tokens::space::MD);
        if let Some(above) = above {
            body = body.push(above).push(iced::widget::rule::horizontal(1));
        }
        body = body.push(line);
        if let Some(below) = below {
            body = body.push(below);
        }
        ai_ring(a.look, a.t, lit, container(body).padding(tokens::space::MD))
    }
}

/// An error's own sentence and Try again.
fn failure<'a, M: Clone + 'a>(message: &'a str, on_retry: M) -> Element<'a, M> {
    row![
        Icon::Warning.view(tokens::icon::SM, TextClass::Tone(Tone::Danger)),
        typography::small(message)
            .class(TextClass::Primary)
            .width(Length::Fill),
        Button::secondary("Try again")
            .size(Size::Sm)
            .on_press(on_retry),
    ]
    .spacing(tokens::space::SM)
    .align_y(alignment::Vertical::Center)
    .into()
}

/// Under the terminal after a command fails: what happened, and the
/// offer of a fix. It sits where "Session ended" does, so the terminal
/// keeps its place, and goes when the next command starts.
pub fn failed_line<'a, M: Clone + 'a>(
    exit: i32,
    on_fix: Option<M>,
    on_dismiss: M,
) -> Element<'a, M> {
    let fix = Button::new("Suggest a fix", Btn::Soft(Tone::Accent))
        .icon(Icon::Sparkle)
        .size(Size::Sm);
    let fix: Element<'a, M> = match on_fix {
        Some(m) => fix.on_press(m).into(),
        // A host that never sends: shown, with the reason, never pressable.
        None => tip(
            fix,
            "This host is set to never send output to AI",
            Position::Top,
        ),
    };
    row![
        super::status("Command failed", Tone::Danger),
        typography::small(format!("Exit {exit}")),
        space::horizontal(),
        fix,
        tip(
            Button::icon_only(Icon::Close)
                .size(Size::Sm)
                .class(Btn::Ghost)
                .on_press(on_dismiss),
            "Dismiss",
            Position::Top,
        ),
    ]
    .spacing(tokens::space::SM)
    .align_y(alignment::Vertical::Center)
    .into()
}

/// Which request an exchange answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardKind {
    Explain,
    Fix,
}

impl CardKind {
    /// What the person's bubble says they asked.
    pub const fn request(self) -> &'static str {
        match self {
            CardKind::Explain => "Explain this",
            CardKind::Fix => "Why did this fail?",
        }
    }
}

/// Where an exchange's answer stands.
pub enum CardBody<'a, M> {
    /// Before sending to a cloud model: the exact text, and its counts.
    Preview {
        /// The text as it will be sent, `mark` where a secret was.
        text: &'a str,
        mark: &'a str,
        /// "5 lines · 1 secret masked".
        counts: &'a str,
        /// "Sends to Anthropic".
        to: &'a str,
        on_send: M,
        on_cancel: M,
    },
    /// The answer so far; empty until the first words come. `since` is
    /// how long ago the last piece came.
    Streaming {
        text: &'a str,
        since: f32,
        on_stop: M,
    },
    /// A finished explanation.
    Explained {
        text: &'a str,
        on_copy: M,
    },
    /// A finished fix: why it failed, then the command.
    Fixed {
        text: &'a str,
        command: CommandAnswer<'a, M>,
    },
    Failed {
        message: &'a str,
        on_retry: M,
    },
    /// The session closed before the answer came.
    Closed,
}

/// One exchange on the Answers page: what was asked (a bubble at the
/// right, with the text it was about), then what came back (a bubble at
/// the left with the assistant's mark).
pub struct Exchange<'a, M> {
    pub kind: CardKind,
    pub look: AiLook,
    pub t: f32,
    /// The selection or the failed command, a few lines of it.
    pub about: &'a str,
    /// "api-prod-01 · On this Mac".
    pub source: &'a str,
    /// Said when the text was cut to fit ("Only the last 120 lines were
    /// sent").
    pub cut: Option<&'a str>,
    pub body: CardBody<'a, M>,
}

impl<'a, M: Clone + 'a> Exchange<'a, M> {
    pub fn view(self, theme: &Theme) -> Element<'a, M> {
        let asked = bubble_mine(
            column![
                typography::body(self.kind.request()).class(TextClass::Primary),
                quote(self.about),
            ]
            .spacing(tokens::space::XS),
        );
        let mut thread = column![asked].spacing(tokens::space::MD);
        let mut meta = row![typography::small(self.source)].spacing(tokens::space::SM);
        if let Some(cut) = self.cut {
            meta = meta
                .push(typography::small("·"))
                .push(typography::small(cut));
        }
        let (live, answer): (bool, Element<'a, M>) = match self.body {
            CardBody::Preview {
                text,
                mark,
                counts,
                to,
                on_send,
                on_cancel,
            } => {
                // Nothing has gone yet: Tero's own card, not the
                // assistant's bubble.
                thread = thread.push(
                    container(
                        column![
                            row![
                                Icon::Cloud.view(tokens::icon::SM, TextClass::Muted),
                                typography::label(to).class(TextClass::Primary),
                            ]
                            .spacing(tokens::space::INLINE)
                            .align_y(alignment::Vertical::Center),
                            sent_text(theme, text, mark),
                            typography::small(counts),
                            button_row([
                                Button::ghost("Cancel")
                                    .size(Size::Sm)
                                    .on_press(on_cancel)
                                    .into(),
                                Button::primary("Send")
                                    .icon(Icon::Upload)
                                    .size(Size::Sm)
                                    .on_press(on_send)
                                    .into(),
                            ]),
                        ]
                        .spacing(tokens::space::SM),
                    )
                    .padding(tokens::space::MD)
                    .width(Length::Fill)
                    .class(Class::Card),
                );
                return thread.into();
            }
            CardBody::Streaming {
                text,
                since,
                on_stop,
            } => {
                let words: Element<'a, M> = if text.is_empty() {
                    thinking(theme, self.t, "Thinking")
                } else {
                    streaming(theme, text, since)
                };
                (
                    true,
                    column![
                        words,
                        row![
                            meta,
                            space::horizontal(),
                            Button::secondary("Stop")
                                .icon(Icon::Square)
                                .size(Size::Sm)
                                .on_press(on_stop),
                        ]
                        .align_y(alignment::Vertical::Center),
                    ]
                    .spacing(tokens::space::SM)
                    .into(),
                )
            }
            CardBody::Explained { text, on_copy } => (
                false,
                column![
                    prose(theme, text),
                    row![
                        meta,
                        space::horizontal(),
                        quiet("Copy", Icon::Copy, on_copy)
                    ]
                    .align_y(alignment::Vertical::Center),
                ]
                .spacing(tokens::space::SM)
                .into(),
            ),
            CardBody::Fixed { text, command } => (
                false,
                column![prose(theme, text), Element::from(command), meta]
                    .spacing(tokens::space::MD)
                    .into(),
            ),
            CardBody::Failed { message, on_retry } => (
                false,
                column![failure(message, on_retry), meta]
                    .spacing(tokens::space::SM)
                    .into(),
            ),
            CardBody::Closed => (
                false,
                column![typography::small("Session closed"), meta]
                    .spacing(tokens::space::XS)
                    .into(),
            ),
        };
        thread
            .push(bubble_theirs(self.look, self.t, live, answer))
            .into()
    }
}

/// A model's text: paragraphs, with `code` in the terminal font on a
/// quiet fill. Nothing in it is a link or a control.
pub fn prose<'a, M: 'a>(theme: &Theme, text: &'a str) -> Element<'a, M> {
    column(text.split("\n\n").map(|para| {
        rich_text(super::ai::code_spans(theme, para))
            .size(tokens::text::BODY)
            .line_height(tokens::text::PROSE_LINE)
            .wrapping(Wrapping::WordOrGlyph)
            .into()
    }))
    .spacing(tokens::space::SM)
    .into()
}

/// The exact text that will be sent, in the terminal font, each `mark`
/// shown as a quiet "secret" chip so what was taken out is plain to see.
/// Long text scrolls inside a well.
pub fn sent_text<'a, M: 'a>(theme: &Theme, text: &'a str, mark: &'a str) -> Element<'a, M> {
    let c = &theme.colors;
    let mut spans: Vec<Span<'a, (), Font>> = vec![];
    for (i, piece) in text.split(mark).enumerate() {
        if i > 0 {
            spans.push(
                span("secret")
                    .font(fonts::UI_MEDIUM)
                    .color(c.text_secondary)
                    .background(c.surface_3)
                    .border(border::rounded(tokens::radius::XS))
                    .padding(tokens::inset::CODE_SPAN),
            );
        }
        if !piece.is_empty() {
            spans.push(span(piece).font(fonts::MONO).color(c.text_secondary));
        }
    }
    container(
        scrollable(
            container(
                rich_text(spans)
                    .size(tokens::text::SMALL)
                    .wrapping(Wrapping::WordOrGlyph),
            )
            .padding(tokens::space::MD)
            .width(Length::Fill),
        )
        .height(Length::Shrink),
    )
    .max_height(tokens::layout::SENT_PREVIEW_HEIGHT)
    .width(Length::Fill)
    .class(Class::Sunken)
    .into()
}

/// The title bar's mark while AI is on: where text goes (this Mac, a
/// server, a service), with the model in its tooltip. It opens
/// Settings › AI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Destination {
    ThisComputer,
    LocalServer,
    Cloud,
}

impl Destination {
    pub const fn icon(self) -> Icon {
        match self {
            Destination::ThisComputer => Icon::ThisComputer,
            Destination::LocalServer => Icon::Host,
            Destination::Cloud => Icon::Cloud,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_risky_commands_carry_a_badge() {
        assert_eq!(Risk::Safe.badge(), None);
        assert_eq!(Risk::Changes.badge(), Some("Changes the system"));
        assert_eq!(Risk::Danger.badge(), Some("Can't be undone"));
        assert!(risk_line::<()>(Risk::Safe, Some("x")).is_none());
    }
}

//! AI under a session's terminal: the Ask bar, Explain and Suggest a
//! fix, and the line offered after a command fails.
use crate::app::{AiMessage, AiOn as On, Message};
use crate::assist::{self, About, Block, Chip, Stage, Suggestion, Use};
use crate::session::Session;
use tero_ai::{TaskKind, danger, mask};
use tero_ui::components::{
    AskBar, AskState, CardAbout, CardBody, CardKind, CommandAnswer, Exchange, Risk, failed_line,
};
use tero_ui::{Element, Theme, tokens};

/// Ask's field, to give it the keyboard.
pub const ASK_FIELD: &str = "ai-ask";

/// Requests to send with one press while the field is empty.
const PICKS: [&str; 3] = [
    "What's using port 8080?",
    "Free up disk space",
    "Show failed services",
];

/// What docks under `s`'s terminal, if anything. `t` is the blocks'
/// clock.
pub fn dock<'a>(s: &'a Session, used: Use, t: f32, theme: &Theme) -> Option<Element<'a, Message>> {
    if used == Use::Off {
        return None;
    }
    if let Some(b) = &s.ai {
        return Some(block(s, b, t, theme));
    }
    let f = s.terminal.failed().filter(|_| s.is_live())?;
    Some(failed_line(
        f.exit,
        (used == Use::Allowed).then_some(Message::Ai(AiMessage::FixFailed(s.id))),
        Message::Ai(AiMessage::DismissFailed(s.id)),
    ))
}

fn block<'a>(s: &'a Session, b: &'a Block, t: f32, theme: &Theme) -> Element<'a, Message> {
    let id = s.id;
    let on = move |on: On| Message::Ai(AiMessage::Block(id, on));
    let t = if tokens::motion::reduced() {
        tokens::ai::STILL
    } else {
        t
    };
    match &b.about {
        About::Ask { words } => AskBar {
            id: ASK_FIELD,
            t,
            focused: b.keyboard,
            query: words,
            state: match &b.stage {
                Stage::Working { .. } => AskState::Thinking {
                    on_stop: on(On::Stop),
                },
                Stage::Suggested { command, .. } => {
                    AskState::Answer(answer(s, command, Some(on(On::Edit))))
                }
                Stage::Failed(e) => AskState::Failed {
                    message: e.words(TaskKind::Ask).into(),
                    on_retry: on(On::Retry),
                },
                Stage::Preview { sends, .. } => AskState::Preview {
                    sends: &sends.to,
                    on_send: on(On::Send),
                    on_cancel: on(On::Cancel),
                },
                // An Ask never explains, and closes with its session.
                Stage::Typing | Stage::Explained(_) | Stage::Closed => AskState::Typing {
                    picks: PICKS.map(|p| (p, on(On::Pick(p)))).to_vec(),
                },
            },
            on_input: Box::new(move |w| on(On::Words(w))),
            on_submit: on(On::Submit),
            on_close: on(On::Close),
            on_focus: on(On::Field),
        }
        .view(theme),
        About::Output { chip, cut, .. } => Exchange {
            kind: match b.kind() {
                TaskKind::Fix => CardKind::Fix,
                _ => CardKind::Explain,
            },
            t,
            about: match chip {
                Chip::Command(c) => CardAbout::Command(c),
                Chip::Selected(n) => CardAbout::Output(n),
            },
            source: &b.source,
            cut: cut.as_deref(),
            body: match &b.stage {
                Stage::Working { text, last, .. } => CardBody::Streaming {
                    text,
                    since: if tokens::motion::reduced() {
                        tokens::ai::FADE_IN
                    } else {
                        last.elapsed().as_secs_f32()
                    },
                    on_stop: on(On::Stop),
                },
                Stage::Suggested { command, .. } => CardBody::Fixed {
                    text: command.why.as_deref().unwrap_or_default(),
                    command: answer(s, command, None),
                },
                Stage::Explained(text) => CardBody::Explained {
                    text,
                    on_copy: on(On::Copy),
                },
                Stage::Failed(e) => CardBody::Failed {
                    message: e.words(b.kind()).into(),
                    on_retry: on(On::Retry),
                },
                Stage::Preview { sends, .. } => CardBody::Preview {
                    text: &sends.text,
                    mark: mask::MARK,
                    counts: &sends.counts,
                    to: &sends.to,
                    on_send: on(On::Send),
                    on_cancel: on(On::Cancel),
                },
                Stage::Typing | Stage::Closed => CardBody::Closed,
            },
            on_close: on(On::Close),
        }
        .view(theme),
    }
}

fn answer<'a>(
    s: &Session,
    c: &'a Suggestion,
    on_edit: Option<Message>,
) -> CommandAnswer<'a, Message> {
    let on = |on: On| Message::Ai(AiMessage::Block(s.id, on));
    CommandAnswer {
        line: &c.line,
        note: &c.note,
        risk: match c.danger.level {
            danger::Level::Safe => Risk::Safe,
            danger::Level::Changes => Risk::Changes,
            danger::Level::Danger => Risk::Danger,
        },
        reason: c.danger.reason,
        on_put: assist::prompt_open(s).map(|()| on(On::Put)),
        on_copy: on(On::Copy),
        on_edit,
    }
}

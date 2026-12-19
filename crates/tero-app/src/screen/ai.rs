//! AI in a session's terminal, drawn between its lines: the question at
//! its prompt, the answers and their commands, and the line under a
//! command that failed. What each key means there is here too.
use crate::app::{AiMessage, AiTarget, Message, OnAnswer, OnQuestion, ai_target, asks_first};
use crate::assist::{self, Ask, Exchange, Hint, KeyRuns, READ_FIRST, Stage, Step, StepState, Use};
use crate::screen::sessions::Context;
use crate::session::{Session, SessionId};
use iced::keyboard::{Key, Modifiers, key::Named};
use tero_ai::provider::Unready;
use tero_ai::{AiError, Availability, ProviderKind, danger, mask};
use tero_core::settings::AiSettings;
use tero_term::{BlockId, Prompt, prompt_line};
use tero_ui::components::{
    Attached, CommandState, InlineAnswer, InlineAsk, InlineBody, InlineCommand, QuestionField,
    Risk, ask_hint, fix_hint, inline_past, sent_text,
};
use tero_ui::theme::TerminalStyle;
use tero_ui::{Element, Theme, tokens};

/// The question's field, to give it the keyboard.
pub const ASK_FIELD: &str = "ai-ask";

/// What AI shows in `s`'s terminal, each piece with its place there.
/// `theme` is the pane's own and `look` its terminal's.
pub fn blocks<'a>(
    s: &'a Session,
    cx: Context<'a>,
    theme: &Theme,
    look: TerminalStyle,
) -> Vec<(BlockId, Element<'a, Message>)> {
    let used = cx.ai_use(s);
    if used == Use::Off {
        return Vec::new();
    }
    let t = if tokens::motion::reduced() {
        tokens::ai::STILL
    } else {
        cx.ai_t
    };
    let mut all: Vec<_> =
        s.ai.said
            .iter()
            .map(|e| {
                let drawn = if s.ai.open == Some(e.block) {
                    answer(s, e, cx, theme, t)
                } else {
                    let open = AiMessage::Answer(s.id, e.block, OnAnswer::Open);
                    inline_past(&e.question, e.came_to(), Message::Ai(open))
                };
                (e.block, drawn)
            })
            .collect();
    if let Some(h) = &s.ai.hint {
        all.push((h.block, hint(s, h)));
    }
    if let Some(a) = &s.ai.ask {
        all.push((a.block, question(s, a, cx, used, look, t)));
    }
    all.retain(|(b, _)| s.terminal.has_block(*b));
    all
}

fn hint<'a>(s: &'a Session, h: &'a Hint) -> Element<'a, Message> {
    match &h.failed {
        Some(ran) => fix_hint(
            ran.failed.as_deref().unwrap_or("Failed"),
            s.ai.key_runs() == Some(KeyRuns::FixHint),
            Message::Ai(AiMessage::FixFailed(s.id)),
        ),
        None => ask_hint(Message::Ai(AiMessage::AskHere(s.id))),
    }
}

fn question<'a>(
    s: &'a Session,
    a: &'a Ask,
    cx: Context<'a>,
    used: Use,
    look: TerminalStyle,
    t: f32,
) -> Element<'a, Message> {
    let id = s.id;
    let on = move |on: OnQuestion| Message::Ai(AiMessage::Question(id, on));
    let set = &cx.settings.ai;
    let blocked = match (used, cx.ai_status) {
        (Use::Never, _) => Some((
            "This host is set to never send anything to AI.".to_owned(),
            Some(("Edit host", on(OnQuestion::EditHost))),
        )),
        (_, Some(Availability::Unavailable(why))) => Some((
            unready(set, why).to_owned(),
            Some(("Choose another model", on(OnQuestion::Settings))),
        )),
        _ => None,
    };
    let host = Attached {
        label: &a.host,
        on_remove: None,
    };
    let carried = a.chips.iter().enumerate().map(|(i, c)| Attached {
        label: &c.label,
        on_remove: Some(on(OnQuestion::TakeOff(i))),
    });
    InlineAsk {
        prompt: a
            .at_prompt
            .then(|| prompt_line(&s.terminal, &look))
            .flatten(),
        field: QuestionField {
            id: ASK_FIELD,
            content: &a.words,
            placeholder: "Ask about this session, or for a command",
            look,
            on_edit: Box::new(move |e| on(OnQuestion::Edit(e))),
            on_ask: on(OnQuestion::Ask),
            on_back: on(OnQuestion::Back),
            on_recall: Box::new(move |up| on(OnQuestion::Recall(up))),
            on_sign: on(OnQuestion::Sign),
        }
        .into(),
        attached: std::iter::once(host).chain(carried).collect(),
        goes_to: assist::source(set),
        on_ask: on(OnQuestion::Ask),
        on_new_line: on(OnQuestion::NewLine),
        on_back: on(OnQuestion::Back),
        blocked,
    }
    .view(t)
}

/// Why the chosen model can't answer, and what would change that.
fn unready(set: &AiSettings, why: Unready) -> &'static str {
    match (set.provider, why) {
        (ProviderKind::OnDevice, Unready::Preparing) => {
            "macOS is still getting this Mac's model ready. It works by itself once that is done."
        }
        (ProviderKind::OnDevice, Unready::TurnedOff) => {
            "Apple Intelligence is turned off in System Settings."
        }
        (ProviderKind::OnDevice, _) => "This computer has no model of its own.",
        (_, Unready::NotSetUp) => "The model isn't set up yet.",
        _ => "The model can't be reached.",
    }
}

fn answer<'a>(
    s: &'a Session,
    e: &'a Exchange,
    cx: Context<'a>,
    theme: &Theme,
    t: f32,
) -> Element<'a, Message> {
    let (id, block) = (s.id, e.block);
    let on = move |on: OnAnswer| Message::Ai(AiMessage::Answer(id, block, on));
    let body = match &e.stage {
        Stage::Preview { sends, .. } => InlineBody::Preview {
            sent: sent_text(theme, &sends.text, mask::MARK),
            to: &sends.to,
            counts: &sends.counts,
            on_send: on(OnAnswer::Send),
        },
        Stage::Working {
            started,
            text,
            last,
            ..
        } => {
            if text.trim().is_empty() {
                InlineBody::Thinking {
                    doing: match (started, e.task.ran.is_empty()) {
                        (false, false) => "Reading the last command",
                        _ => "Thinking",
                    },
                }
            } else {
                InlineBody::Streaming {
                    text,
                    since: if tokens::motion::reduced() {
                        tokens::ai::FADE_IN
                    } else {
                        last.elapsed().as_secs_f32()
                    },
                }
            }
        }
        Stage::Answered { text, steps, .. } => InlineBody::Answer {
            text,
            on_copy: Box::new(move |text| on(OnAnswer::Copy(text))),
            on_pick: Box::new(move |text| on(OnAnswer::Picked(text))),
            commands: steps
                .iter()
                .enumerate()
                .map(|(i, step)| command(s, e, i, step, cx))
                .collect(),
            on_run_all: (e.can_run_all()
                && s.ai.run.is_none()
                && !asks_first(s, cx.safe)
                && assist::blocked(s).is_none())
            .then_some(Message::Ai(AiMessage::RunAll(id, block))),
            next: if s.is_live() {
                let asked = |q: &&'static str| (*q, on(OnAnswer::Next(q)));
                e.next().iter().map(asked).collect()
            } else {
                Vec::new()
            },
        },
        Stage::Failed(why) => InlineBody::Failed {
            why: why.words(e.task.kind),
            way_out: match why {
                AiError::Offline | AiError::Unavailable | AiError::NotFound | AiError::Auth => {
                    Some(("Open Settings", on(OnAnswer::Settings)))
                }
                AiError::Limit => Some(("Choose another model", on(OnAnswer::Settings))),
                _ => None,
            },
            on_retry: s.is_live().then(|| on(OnAnswer::Retry)),
        },
    };
    InlineAnswer {
        question: &e.question,
        source: &e.source,
        body,
        on_close: on(OnAnswer::Close),
    }
    .view(theme, t)
}

fn command<'a>(
    s: &'a Session,
    e: &'a Exchange,
    i: usize,
    step: &'a Step,
    cx: Context<'a>,
) -> InlineCommand<'a, Message> {
    let (id, block) = (s.id, e.block);
    let on = move |on: OnAnswer| Message::Ai(AiMessage::Answer(id, block, on));
    let c = &step.command;
    let target = ai_target(s, c.host.as_deref(), cx.sessions, cx.safe);
    let there = match target {
        AiTarget::Open(on) => cx.sessions.iter().find(|s| s.id == on),
        _ => None,
    };
    let state = match &step.state {
        StepState::Ready => {
            let why = match target {
                _ if s.ai.run.is_some() => Some("Another command is running"),
                AiTarget::Unknown => Some("No saved host has that name"),
                AiTarget::Open(_) => there.and_then(assist::blocked),
                AiTarget::Closed(_) => None,
            };
            match why {
                Some(why) => CommandState::Blocked(why),
                None => CommandState::Ready {
                    does: match target {
                        AiTarget::Closed(_) => "Connect and run",
                        _ => "Run",
                    },
                    keys: s.ai.key_runs() == Some(KeyRuns::Step(block, i)),
                    on_run: Message::Ai(AiMessage::Run(id, block, i)),
                },
            }
        }
        StepState::Confirm(asks) => CommandState::Confirm {
            asks,
            harm: c.danger.level == danger::Level::Danger,
            on_run: Message::Ai(AiMessage::RunAnyway(id, block, i)),
            on_cancel: on(OnAnswer::Cancel),
        },
        StepState::Waiting => {
            let connected = s.ai.run.is_some_and(|r| {
                let on = cx.sessions.iter().find(|s| s.id == r.on);
                on.is_some_and(Session::is_live)
            });
            CommandState::Waiting(if connected { "Waiting" } else { "Connecting" })
        }
        StepState::Running => CommandState::Running,
        StepState::Ran(ended) => CommandState::Ran {
            ended,
            on_show: on(OnAnswer::Show(i)),
        },
        StepState::Failed { said, ran } => CommandState::Failed {
            ended: said,
            on_show: on(OnAnswer::Show(i)),
            on_fix: ran.is_some().then(|| on(OnAnswer::Fix(i))),
        },
        StepState::NotRun => CommandState::NotRun,
    };
    InlineCommand {
        step: (e.steps().len() > 1).then_some(i + 1),
        line: &c.line,
        risk: match c.danger.level {
            danger::Level::Safe => Risk::Safe,
            danger::Level::Changes => Risk::Changes,
            danger::Level::Danger => Risk::Danger,
        },
        reason: c.danger.reason,
        on_host: c.host.clone(),
        state,
        on_edit: on(OnAnswer::Edit(i)),
        on_copy: on(OnAnswer::Copy(c.line.clone())),
    }
}

/// What a key means to AI while `s`'s terminal has the keyboard. `None`:
/// it is the shell's. `#` at a free prompt asks, and while nothing was
/// typed since an answer opened, Tab and Return are the answer's (and Esc,
/// which the window takes: [`crate::assist::Talk::takes_escape`]).
pub fn key(
    s: &Session,
    used: Use,
    key: &Key,
    mods: Modifiers,
    text: Option<&str>,
) -> Option<AiMessage> {
    if used != Use::Allowed || !s.is_live() || s.terminal.full_screen() {
        return None;
    }
    let id: SessionId = s.id;
    // What makes the sign differs by keyboard: only a bound key is not it.
    let sign = text == Some("#") && !mods.command() && !mods.control();
    if sign && s.terminal.prompt() == Prompt::Empty {
        return Some(AiMessage::AskHere(id));
    }
    if !s.ai.held {
        return None;
    }
    let opened = s.ai.opened();
    match key.as_ref() {
        Key::Named(Named::Tab) if mods.is_empty() || mods == Modifiers::SHIFT => {
            let ready = opened?
                .steps()
                .iter()
                .filter(|s| s.state == StepState::Ready)
                .count();
            (ready > 1).then(|| AiMessage::Choose(id, !mods.shift()))
        }
        Key::Named(Named::Enter) if mods.is_empty() => {
            let e = opened?;
            match &e.stage {
                Stage::Preview { since, .. } => Some(if since.elapsed() >= READ_FIRST {
                    AiMessage::Answer(id, e.block, OnAnswer::Send)
                } else {
                    // Taken, so it doesn't reach the shell either.
                    AiMessage::Frame
                }),
                _ => None,
            }
        }
        _ => None,
    }
}

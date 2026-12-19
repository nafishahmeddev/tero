//! AI in a session's terminal, drawn between its lines: the question at
//! its prompt, the answers and their steps, the line that joins them, and
//! the offer under a command that failed. What each key means there is
//! here too.
use crate::app::{AiMessage, AiTarget, Message, OnAnswer, OnQuestion, ai_target};
use crate::assist::{
    self, Ask, Chat, Exchange, Hint, KeyRuns, Offer, READ_FIRST, Stage, Step, StepState, Use,
};
use crate::conversation::Kind;
use crate::screen::sessions::Context;
use crate::screen::settings::system_settings_help;
use crate::session::{Session, SessionId};
use iced::keyboard::{Key, Modifiers, key::Named};
use tero_ai::provider::Unready;
use tero_ai::{AiError, Availability, ProviderKind, danger, mask};
use tero_core::settings::AiSettings;
use tero_term::{BlockId, Prompt, PromptLine, Rail};
use tero_ui::components::{
    AskLine, AskedLine, NextState, NextStep, QuestionField, Risk, Seen, Sees, Turn, answer_words,
    ask_hint, fix_hint, go_on_hint, markdown, sent_text, turn, turn_failed, turn_mark,
    turn_preview, turn_working,
};
use tero_ui::format::{ago, bytes, count};
use tero_ui::theme::TerminalStyle;
use tero_ui::{Element, Icon, Theme, tokens};

/// The question's field, to give it the keyboard.
pub const ASK_FIELD: &str = "ai-ask";

/// What AI shows in a terminal.
#[derive(Default)]
pub struct Shown<'a> {
    /// Each piece, with its place between the rows.
    pub blocks: Vec<(BlockId, Element<'a, Message>)>,
    /// Those of them that mark a row and take no room.
    pub marks: Vec<BlockId>,
    /// The line beside each conversation.
    pub rails: Vec<Rail>,
}

/// How AI's pieces are drawn in one terminal.
#[derive(Clone, Copy)]
struct Draw<'a, 't> {
    s: &'a Session,
    cx: Context<'a>,
    /// The terminal's own colours.
    theme: &'t Theme,
    look: TerminalStyle,
    /// Seconds on the clock of what moves.
    t: f32,
    used: Use,
}

/// What AI shows in `s`'s terminal. `theme` is the pane's own and `look`
/// its terminal's.
pub fn shown<'a>(s: &'a Session, cx: Context<'a>, theme: &Theme, look: TerminalStyle) -> Shown<'a> {
    let used = cx.ai_use(s);
    if used == Use::Off {
        return Shown::default();
    }
    let t = if tokens::motion::reduced() {
        tokens::ai::STILL
    } else {
        cx.ai_t
    };
    let draw = Draw {
        s,
        cx,
        theme,
        look,
        t,
        used,
    };
    let mut all = Shown {
        rails: s.ai.rails(s.id),
        ..Shown::default()
    };
    for c in &s.ai.chats {
        draw.chat(c, &mut all);
    }
    if let Some(h) = &s.ai.hint {
        all.blocks.push((h.block, draw.hint(h)));
    }
    if let Some(a) = &s.ai.ask {
        all.blocks.push((a.block, draw.question(a)));
    }
    all.blocks.retain(|(b, _)| s.terminal.has_block(*b));
    all
}

/// Why the chosen model can't answer, and what would change that.
fn unready(set: &AiSettings, why: Unready) -> &'static str {
    match (set.provider, why) {
        (ProviderKind::OnDevice, Unready::Preparing) => {
            "macOS hasn't finished setting up this Mac's model."
        }
        (ProviderKind::OnDevice, Unready::TurnedOff) => {
            "Apple Intelligence is turned off in System Settings."
        }
        (ProviderKind::OnDevice, Unready::Unknown) => "macOS says its model can't be used now.",
        (ProviderKind::OnDevice, _) => "This computer has no model of its own.",
        (_, Unready::NotSetUp) => "The model isn't set up yet.",
        _ => "The model can't be reached.",
    }
}

impl<'a> Draw<'a, '_> {
    /// The height of one of the terminal's rows.
    fn row(&self) -> f32 {
        self.look.size * self.look.line_height
    }

    fn on_answer(&self, block: BlockId, on: OnAnswer) -> Message {
        Message::Ai(AiMessage::Answer(self.s.id, block, on))
    }

    fn chat(&self, c: &'a Chat, all: &mut Shown<'a>) {
        let Some(first) = c.said.first() else {
            return;
        };
        if c.folded {
            let line = self.asked(first, first.block, Some(c.came_to()));
            all.blocks.extend(line.map(|l| (first.block, l)));
            return;
        }
        let ends = all.rails.iter().find(|r| r.from == first.block);
        let ends = ends.and_then(|r| r.to);
        for e in &c.said {
            let last = ends == Some(e.block);
            let answer = self.answer(e, last);
            let drawn = match self.asked(e, first.block, None) {
                Some(line) => iced::widget::column![line, answer].into(),
                None => answer,
            };
            all.blocks.push((e.block, drawn));
            let Some(step) = e.step() else { continue };
            match step.place.filter(|p| p.on == self.s.id) {
                Some(place) => {
                    let how = match &step.state {
                        StepState::Ended {
                            well: Some(true), ..
                        } => Turn::Done,
                        StepState::Ended {
                            well: Some(false), ..
                        } => Turn::Failed,
                        _ => Turn::Goes,
                    };
                    all.marks.push(place.mark);
                    all.blocks.push((place.mark, turn_mark(how, self.row())));
                }
                None => {
                    let drawn = turn(Turn::Goes, false, 0.0, self.step(e, step));
                    all.blocks.push((step.block, drawn));
                }
            }
        }
    }

    /// The line `e` was asked on. A press closes the conversation that
    /// begins at `first`, or opens it.
    fn asked(
        &self,
        e: &'a Exchange,
        first: BlockId,
        came_to: Option<String>,
    ) -> Option<Element<'a, Message>> {
        let q = e.question.as_ref()?;
        let alone = came_to.is_some();
        let line = AskedLine {
            prompt: q.prompt.as_ref().map(|p| p.view(&self.look)),
            words: &q.words,
            look: self.look,
            came_to,
            on_press: self.on_answer(first, OnAnswer::Fold),
        };
        let what = if e.block == first {
            Turn::Asked
        } else {
            Turn::Goes
        };
        Some(turn(what, alone, self.row() / 2.0, line.view()))
    }

    fn answer(&self, e: &'a Exchange, last: bool) -> Element<'a, Message> {
        let on = |on| self.on_answer(e.block, on);
        let block = e.block;
        let id = self.s.id;
        let what = match &e.stage {
            Stage::Failed(_) => Turn::Failed,
            _ => Turn::Said,
        };
        let body = match &e.stage {
            Stage::Preview { sends, .. } => turn_preview(
                sent_text(self.theme, &sends.text, mask::MARK),
                &sends.to,
                &sends.counts,
                on(OnAnswer::Send),
                on(OnAnswer::Stop),
            ),
            Stage::Working {
                started,
                text,
                last,
                ..
            } => {
                let doing = if !started && e.reads_a_command() {
                    "Reading the output"
                } else {
                    "Thinking"
                };
                let since = if tokens::motion::reduced() {
                    tokens::ai::FADE_IN
                } else {
                    last.elapsed().as_secs_f32()
                };
                let so_far = (!text.trim().is_empty()).then_some((text.as_str(), since));
                turn_working(self.theme, self.t, doing, so_far, on(OnAnswer::Stop))
            }
            Stage::Answered { text, .. } => {
                let copy: tero_ui::components::OnCopy<'_, Message> = Box::new(move |text| {
                    Message::Ai(AiMessage::Answer(id, block, OnAnswer::Copy(text)))
                });
                let words = markdown(self.theme, text, Some(&copy), move |text| {
                    Message::Ai(AiMessage::Answer(id, block, OnAnswer::Picked(text)))
                });
                answer_words(words, &e.source, on(OnAnswer::Copy(text.clone())))
            }
            Stage::Failed(why) => {
                let way_out = match why {
                    AiError::Offline | AiError::Unavailable | AiError::NotFound | AiError::Auth => {
                        Some("Open Settings")
                    }
                    AiError::Limit => Some("Choose another model"),
                    _ => None,
                };
                turn_failed(
                    why.words(e.asks.kind),
                    way_out.map(|w| (w, on(OnAnswer::Settings))),
                    self.s.is_live().then(|| on(OnAnswer::Retry)),
                )
            }
        };
        turn(what, last, tokens::rail::WORDS_MIDDLE, body)
    }

    fn step(&self, e: &'a Exchange, step: &'a Step) -> Element<'a, Message> {
        let (s, cx) = (self.s, self.cx);
        let (id, block) = (s.id, e.block);
        let on = |on| self.on_answer(block, on);
        let c = &step.command;
        let state = match &step.state {
            StepState::Ready => {
                let target = ai_target(s, c.host.as_deref(), cx.sessions, cx.safe);
                let there = match target {
                    AiTarget::Open(on) => cx.sessions.iter().find(|s| s.id == on),
                    _ => None,
                };
                let why = match target {
                    _ if s.ai.run.is_some() => Some("Another command is running"),
                    AiTarget::Unknown => Some("No saved host has that name"),
                    AiTarget::Open(_) => there.and_then(assist::blocked),
                    AiTarget::Closed(_) => None,
                };
                match why {
                    Some(why) => NextState::Blocked(why),
                    None => NextState::Ready {
                        does: match target {
                            AiTarget::Closed(_) => "Connect and run",
                            _ => "Run",
                        },
                        keys: s.ai.key_runs() == Some(KeyRuns::Step(block)),
                        on_run: Message::Ai(AiMessage::Run(id, block)),
                    },
                }
            }
            StepState::Confirm(asks) => NextState::Confirm {
                asks,
                harm: c.danger.level == danger::Level::Danger,
                on_run: Message::Ai(AiMessage::RunAnyway(id, block)),
                on_cancel: on(OnAnswer::Cancel),
            },
            StepState::Waiting => {
                let connected = s.ai.run.is_some_and(|r| {
                    let on = cx.sessions.iter().find(|s| s.id == r.on);
                    on.is_some_and(Session::is_live)
                });
                NextState::Busy(if connected { "Waiting" } else { "Connecting" })
            }
            StepState::Running => NextState::Busy("Running"),
            StepState::Ended { how, well } => NextState::Ended {
                how,
                well: *well != Some(false),
                on_show: on(OnAnswer::Show),
            },
        };
        NextStep {
            prompt: step
                .waits
                .then(|| PromptLine::whole(&s.terminal).view(&self.look)),
            line: &c.line,
            look: self.look,
            risk: match c.danger.level {
                danger::Level::Safe => Risk::Safe,
                danger::Level::Changes => Risk::Changes,
                danger::Level::Danger => Risk::Danger,
            },
            reason: c.danger.reason,
            on_host: c.host.as_deref(),
            state,
            on_edit: on(OnAnswer::Edit),
            on_copy: on(OnAnswer::Copy(c.line.clone())),
            on_dismiss: on(OnAnswer::Dismiss),
        }
        .view(self.theme)
    }

    fn hint(&self, h: &'a Hint) -> Element<'a, Message> {
        let s = self.s;
        match &h.offers {
            Offer::Fix(ran) => fix_hint(
                ran.failed.as_deref().unwrap_or("Failed"),
                s.ai.key_runs() == Some(KeyRuns::FixHint),
                Message::Ai(AiMessage::FixFailed(s.id)),
            ),
            Offer::HowToAsk => ask_hint(Message::Ai(AiMessage::AskHere(s.id))),
            Offer::GoOn { what, at } => go_on_hint(
                what,
                ago(*at, tero_core::history::now()),
                Message::Ai(AiMessage::GoOn(s.id)),
                Message::Ai(AiMessage::NotNow(s.id)),
            ),
        }
    }

    fn question(&self, a: &'a Ask) -> Element<'a, Message> {
        let s = self.s;
        let id = s.id;
        let on = move |on: OnQuestion| Message::Ai(AiMessage::Question(id, on));
        let set = &self.cx.settings.ai;
        let blocked = match (self.used, self.cx.ai_status) {
            (Use::Never, _) => Some((
                "This host is set to never send anything to AI.".to_owned(),
                Some(("Edit host", on(OnQuestion::EditHost))),
            )),
            (_, Some(Availability::Unavailable(why))) => Some((
                unready(set, why).to_owned(),
                Some((
                    if system_settings_help(set, self.cx.ai_status) {
                        "See what it needs"
                    } else {
                        "Choose another model"
                    },
                    on(OnQuestion::Settings),
                )),
            )),
            _ => None,
        };
        let goes_on = s.ai.begins().is_some();
        let line = AskLine {
            prompt: a
                .at_prompt
                .then(|| PromptLine::of(&s.terminal))
                .flatten()
                .map(|p| p.view(&self.look)),
            field: QuestionField {
                id: ASK_FIELD,
                content: &a.words,
                placeholder: "Ask about this session, or for a command",
                look: self.look,
                on_edit: Box::new(move |e| on(OnQuestion::Edit(e))),
                on_ask: on(OnQuestion::Ask),
                on_back: on(OnQuestion::Back),
                on_recall: Box::new(move |up| on(OnQuestion::Recall(up))),
                on_sign: on(OnQuestion::Sign),
            }
            .into(),
            look: self.look,
            picked: a
                .lines
                .is_some()
                .then(|| (a.picked.as_str(), on(OnQuestion::LetGo))),
            sees: self.sees(),
            list: a.listed.then(|| self.list(a)),
            goes_to: assist::source(set),
            on_ask: on(OnQuestion::Ask),
            on_back: on(OnQuestion::Back),
            on_anew: s.ai.goes_on().then_some(Message::Ai(AiMessage::Anew(id))),
            blocked,
        }
        .view();
        if goes_on {
            turn(Turn::Goes, false, 0.0, line)
        } else {
            line
        }
    }

    /// What of the session goes with a question, if anything.
    fn sees(&self) -> Option<Sees<Message>> {
        let talk = &self.s.ai.talk;
        if talk.is_empty() {
            return None;
        }
        let room = self.cx.settings.ai.provider.room();
        let sight = talk.sight(room);
        let parts = [(sight.commands, "command"), (sight.answers, "answer")];
        let mut what: Vec<String> = parts
            .into_iter()
            .filter(|(n, _)| *n > 0)
            .map(|(n, noun)| count(n, noun))
            .collect();
        if what.is_empty() {
            what.push("your question".to_owned());
        }
        if sight.left_out > 0 {
            what.push(format!("{} left out", sight.left_out));
        }
        Some(Sees {
            what: what.join(", "),
            full: sight.size as f32 / room as f32,
            on_open: Message::Ai(AiMessage::Question(self.s.id, OnQuestion::List)),
        })
    }

    /// The same one by one, and what always goes first.
    fn list(&self, a: &Ask) -> Vec<Seen<Message>> {
        let s = self.s;
        let on = |on| Message::Ai(AiMessage::Question(s.id, on));
        let always = || "Always goes".to_owned();
        let mut all = vec![Seen {
            icon: Icon::Host,
            what: s.label.clone(),
            command: false,
            note: always(),
            on_remove: None,
        }];
        if let Some(folder) = &a.folder {
            all.push(Seen {
                icon: Icon::Folder,
                what: folder.clone(),
                command: true,
                note: String::new(),
                on_remove: Some(on(OnQuestion::NoFolder)),
            });
        }
        let room = self.cx.settings.ai.provider.room();
        all.extend(s.ai.talk.entries(room).into_iter().map(|e| Seen {
            icon: match e.kind {
                Kind::Question => Icon::User,
                Kind::Answer => Icon::Sparkle,
                Kind::Command => Icon::Terminal,
            },
            command: e.kind == Kind::Command,
            note: match (e.stays, e.left_out) {
                (true, _) => always(),
                (_, true) => "Left out to make room".to_owned(),
                _ => bytes(e.size as u64),
            },
            on_remove: (!e.stays).then(|| on(OnQuestion::TakeOut(e.id))),
            what: e.what,
        }));
        all
    }
}

/// What a key means to AI while `s`'s terminal has the keyboard. `None`:
/// it is the shell's. `#` at a free prompt asks; Return sends what a
/// preview shows; Alt with Up and Down goes from turn to turn while the
/// shell has no use for them. Esc the window takes
/// ([`crate::assist::Talk::takes_escape`]).
pub fn key(
    s: &Session,
    used: Use,
    key: &Key,
    mods: Modifiers,
    text: Option<&str>,
) -> Option<AiMessage> {
    if used != Use::Allowed || s.terminal.full_screen() {
        return None;
    }
    let id: SessionId = s.id;
    let turns =
        mods == Modifiers::ALT && (s.ai.held || s.terminal.is_scrolled()) && !s.ai.chats.is_empty();
    match key.as_ref() {
        Key::Named(Named::ArrowUp) if turns => return Some(AiMessage::Turn(id, true)),
        Key::Named(Named::ArrowDown) if turns => return Some(AiMessage::Turn(id, false)),
        _ if !s.is_live() => return None,
        _ => {}
    }
    // What makes the sign differs by keyboard: only a bound key is not it.
    let sign = text == Some("#") && !mods.command() && !mods.control();
    if sign && s.terminal.prompt() == Prompt::Empty {
        return Some(AiMessage::AskHere(id));
    }
    let enter = *key == Key::Named(Named::Enter) && mods.is_empty();
    let e = s.ai.newest().filter(|_| enter && s.ai.held)?;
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

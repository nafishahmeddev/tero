//! A lost connection, tried again by itself: the drop, each try, the
//! wake check after sleep, and Reconnect now / Stop. The rules are
//! `tero_core::reconnect`'s; this is where the app follows them.
use super::{App, Message, Prompt};
use crate::net::{ConnectError, Transport};
use crate::session::{Phase, SessionId, Status};
use iced::Task;
use std::sync::Arc;
use std::time::{Instant, SystemTime};
use tero_core::Lost;
use tero_core::history;
use tero_core::reconnect::{self, Failure, Next, Retry, Stop};
use tero_core::shell::Ending;

/// What drives tries.
#[derive(Debug, Clone)]
pub enum AwayMessage {
    /// The clock: a try that is due starts, and a long gap means the
    /// computer slept.
    Tick,
    /// Try now, without waiting.
    Now(SessionId),
    Stop(SessionId),
    /// The wake check of connection number `.1` answered (`true`) or not.
    Checked(SessionId, u32, bool),
}

/// The words between old output and new: the clock when the gap was
/// short, how long it lasted when it was a minute or more.
pub fn divider_words(gap_secs: u64, clock: &str) -> String {
    if gap_secs >= 60 {
        format!("Reconnected · after {}", tero_ui::format::span(gap_secs))
    } else {
        format!("Reconnected · {clock}")
    }
}

/// How a failed try counts, by its error.
pub fn failure(e: &ConnectError) -> Failure {
    match e {
        ConnectError::NeedPassword(_) | ConnectError::NeedPassphrase(_) => Failure::NeedsSecret,
        ConnectError::Refused(_) => Failure::Refused,
        ConnectError::Failed(m) if reconnect::is_local(m) => Failure::Local,
        ConnectError::Failed(_) | ConnectError::Cancelled => Failure::Remote,
    }
}

/// A number from -1 to 1, by chance: how far a wait moves.
fn dice() -> f32 {
    let bits = (uuid::Uuid::new_v4().as_u128() & 0xFFFF) as f32;
    bits / f32::from(u16::MAX) * 2.0 - 1.0
}

impl App {
    /// Whether a shell's ending is a drop to try again, for session `id`.
    fn retries(&self, id: SessionId, ending: &Ending) -> bool {
        let Some(s) = self.sessions.iter().find(|s| s.id == id) else {
            return false;
        };
        let Some(host) = s.host.and_then(|h| self.lookup().host(h)) else {
            return false;
        };
        let allowed = host.reconnects(self.settings.terminal.reconnect);
        reconnect::may_retry(ending.reconnects(), allowed, s.signed_in)
    }

    /// The shell of `id` ended. A drop that may be tried again starts the
    /// tries and is handled (`Some`); anything else is the caller's.
    pub(super) fn on_ended(&mut self, id: SessionId, ending: &Ending) -> Option<Task<Message>> {
        let Ending::Lost(lost) = ending else {
            return None;
        };
        if !self.retries(id, ending) {
            return None;
        }
        self.log_dropped(id, lost);
        self.session_gone_ai(id);
        let s = self.session_mut(id)?;
        let now = Instant::now();
        s.go_away(lost.clone(), now);
        s.away_since = Some(SystemTime::now());
        if let Status::Away(away) = &mut s.status {
            away.now = Phase::Waiting(now + away.retry.wait(dice()));
        }
        Some(Task::none())
    }

    /// After a drop or a failed try: wait for the next, or stop.
    fn wait_or_stop(&mut self, id: SessionId, how: Failure) -> Task<Message> {
        let now = Instant::now();
        let Some(Status::Away(away)) = self.session_mut(id).map(|s| &mut s.status) else {
            return Task::none();
        };
        match away.retry.failed(how, now, dice()) {
            Next::Wait(d) => away.now = Phase::Waiting(now + d),
            Next::AskYou => away.now = Phase::AskingYou,
            Next::Stop(stop) => return self.stop_trying(id, stop),
        }
        Task::none()
    }

    /// No more tries: the session waits for Reconnect.
    pub(super) fn stop_trying(&mut self, id: SessionId, stop: Stop) -> Task<Message> {
        if let Some(Status::Away(away)) = self.session_mut(id).map(|s| &mut s.status) {
            away.now = Phase::Stopped(stop);
        }
        self.drop_prompts_of(id);
        self.log_end(id, None);
        Task::none()
    }

    /// Questions a try left waiting are no longer asked.
    fn drop_prompts_of(&mut self, id: SessionId) {
        self.prompts.retain(|p| match p {
            Prompt::HostKey { session, req } if *session == id => {
                req.answer(false);
                false
            }
            Prompt::Challenge { session, req, .. } if *session == id => {
                req.answer(None);
                false
            }
            Prompt::Secret { session, .. } => *session != id,
            _ => true,
        });
    }

    /// Start a try for `id` now.
    pub(super) fn try_now(&mut self, id: SessionId) -> Task<Message> {
        let Some(s) = self.session_mut(id) else {
            return Task::none();
        };
        if let Status::Away(away) = &mut s.status
            && let Phase::Stopped(_) = away.now
        {
            // Asked again after stopping: a new 15 minutes.
            away.retry = Retry::new(Instant::now());
            self.log_start(id);
        }
        if let Some(s) = self.session_mut(id) {
            s.try_again();
        }
        self.start(id)
    }

    /// A try of `id` failed with `e`.
    pub(super) fn try_failed(&mut self, id: SessionId, e: &ConnectError) -> Task<Message> {
        let how = failure(e);
        let forget = match (&how, self.session_host(id)) {
            (Failure::Refused, Some(host)) => self.sign_in_failed(id, host),
            _ => Task::none(),
        };
        let then = match (how, e) {
            (Failure::NeedsSecret, ConnectError::NeedPassword(host)) => {
                let _ = self.wait_or_stop(id, Failure::NeedsSecret);
                self.find_secret(id, tero_core::keychain::SecretKind::Password(*host))
            }
            (Failure::NeedsSecret, ConnectError::NeedPassphrase(i)) => {
                let _ = self.wait_or_stop(id, Failure::NeedsSecret);
                self.find_secret(id, tero_core::keychain::SecretKind::Passphrase(*i))
            }
            (how, _) => self.wait_or_stop(id, how),
        };
        Task::batch([forget, then])
    }

    /// A try of `id` came back: the divider goes between old output and
    /// new, and the log says so.
    pub(super) fn came_back(&mut self, id: SessionId) {
        let block = self.id();
        let tz = self.time_zone.clone();
        let now = history::now();
        let Some(s) = self.session_mut(id) else {
            return;
        };
        let gap = s
            .away_since
            .take()
            .and_then(|t| SystemTime::now().duration_since(t).ok())
            .map_or(0, |d| d.as_secs());
        let words = divider_words(gap, &tero_ui::format::clock(now, &tz));
        s.came_back(block, words);
        if let Some(e) = s.log {
            self.history.reconnected(e, now);
            self.save_history();
        }
    }

    fn log_dropped(&mut self, id: SessionId, lost: &Lost) {
        if let Some(e) = self
            .sessions
            .iter()
            .find(|s| s.id == id)
            .and_then(|s| s.log)
        {
            self.history.dropped(e, history::now(), lost.words());
            self.save_history();
        }
    }

    fn session_host(&self, id: SessionId) -> Option<uuid::Uuid> {
        self.sessions.iter().find(|s| s.id == id)?.host
    }

    pub(super) fn on_away(&mut self, msg: AwayMessage) -> Task<Message> {
        match msg {
            AwayMessage::Tick => self.away_tick(),
            AwayMessage::Now(id) => self.try_now(id),
            AwayMessage::Stop(id) => self.stop_trying(id, Stop::ByYou),
            AwayMessage::Checked(id, generation, answered) => {
                self.wake_checked(id, generation, answered)
            }
        }
    }

    /// Start the tries that are due; after sleep, check every live
    /// connection and try the waiting ones now.
    fn away_tick(&mut self) -> Task<Message> {
        let wall = SystemTime::now();
        let woke = self
            .last_tick
            .replace(wall)
            .is_some_and(|last| reconnect::slept(last, wall));
        let now = Instant::now();
        let due: Vec<SessionId> = self
            .sessions
            .iter()
            .filter(|s| match &s.status {
                Status::Away(a) => match a.now {
                    Phase::Waiting(at) => woke || at <= now,
                    _ => false,
                },
                _ => false,
            })
            .map(|s| s.id)
            .collect();
        let mut tasks: Vec<Task<Message>> = due.into_iter().map(|id| self.try_now(id)).collect();
        if woke {
            tasks.extend(self.wake_checks());
        }
        Task::batch(tasks)
    }

    /// One wake check per live SSH session: its server must answer within
    /// [`reconnect::WAKE_CHECK`].
    fn wake_checks(&self) -> Vec<Task<Message>> {
        self.sessions
            .iter()
            .filter(|s| s.is_live())
            .filter_map(|s| {
                let Some(Transport::Ssh(live)) = &s.link else {
                    return None;
                };
                let (id, generation, conn) = (s.id, s.generation, Arc::clone(&live.conn));
                Some(Task::perform(
                    async move { conn.probe(reconnect::WAKE_CHECK).await },
                    move |ok| Message::Away(AwayMessage::Checked(id, generation, ok)),
                ))
            })
            .collect()
    }

    /// No answer after sleep: the connection is closed as lost now, and
    /// its shell's ending starts the tries.
    fn wake_checked(&mut self, id: SessionId, generation: u32, answered: bool) -> Task<Message> {
        let Some(s) = self.sessions.iter().find(|s| s.id == id) else {
            return Task::none();
        };
        if answered || s.generation != generation || !s.is_live() {
            return Task::none();
        }
        let Some(Transport::Ssh(live)) = &s.link else {
            return Task::none();
        };
        let conn = Arc::clone(&live.conn);
        Task::future(async move { conn.give_up().await }).discard()
    }

    /// Whether the clock must run for tries: one is waiting, or a live
    /// SSH connection needs the sleep watch.
    pub(super) fn away_clock(&self) -> Option<std::time::Duration> {
        let waiting = self
            .sessions
            .iter()
            .any(|s| matches!(&s.status, Status::Away(a) if matches!(a.now, Phase::Waiting(_))));
        if waiting {
            return Some(reconnect::COUNTDOWN);
        }
        let watched = self
            .sessions
            .iter()
            .any(|s| s.is_live() && matches!(s.link, Some(Transport::Ssh(_))));
        watched.then_some(reconnect::TICK)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn the_divider_gives_the_clock_or_how_long_it_was_away() {
        assert_eq!(divider_words(12, "21:40"), "Reconnected · 21:40");
        assert_eq!(divider_words(59, "21:40"), "Reconnected · 21:40");
        assert_eq!(divider_words(190, "21:43"), "Reconnected · after 3 min");
        assert_eq!(
            divider_words(4_000, "23:00"),
            "Reconnected · after 1 h 6 min"
        );
    }

    #[test]
    fn a_failed_try_counts_by_its_error() {
        let id = Uuid::nil();
        assert_eq!(
            failure(&ConnectError::NeedPassword(id)),
            Failure::NeedsSecret
        );
        assert_eq!(
            failure(&ConnectError::NeedPassphrase(id)),
            Failure::NeedsSecret
        );
        assert_eq!(
            failure(&ConnectError::Refused("no".into())),
            Failure::Refused
        );
        assert_eq!(
            failure(&ConnectError::Failed(
                "connecting to db:22: Network is unreachable".into()
            )),
            Failure::Local
        );
        assert_eq!(
            failure(&ConnectError::Failed(
                "Connection refused (os error 61)".into()
            )),
            Failure::Remote
        );
    }

    #[test]
    fn dice_stay_within_one_either_way() {
        for _ in 0..200 {
            let d = dice();
            assert!((-1.0..=1.0).contains(&d), "{d}");
        }
    }
}

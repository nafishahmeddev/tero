//! When a lost connection is tried again, and when it stops trying. Pure:
//! the clock and the dice are passed in, so every rule is tested exactly.
use std::time::{Duration, Instant, SystemTime};

/// The first wait after a drop.
pub const FIRST: Duration = Duration::from_secs(1);
/// The longest wait between tries.
pub const LONGEST: Duration = Duration::from_secs(30);
/// The wait while this computer has no way out (no network, no route,
/// the name can't be looked up): short, and it doesn't grow.
pub const LOCAL: Duration = Duration::from_secs(2);
/// How long tries go on before they stop.
pub const GIVE_UP: Duration = Duration::from_secs(15 * 60);
/// How long one try may take.
pub const TRY_FOR: Duration = Duration::from_secs(15);
/// How far a wait is moved at random, either way, so many tabs don't try
/// in the same moment.
pub const JITTER: f32 = 0.2;
/// How often a waiting session looks at its clock: the countdown it
/// shows, and whether its next try is due.
pub const COUNTDOWN: Duration = Duration::from_millis(500);
/// How often the sleep watch ticks.
pub const TICK: Duration = Duration::from_secs(2);
/// A gap between ticks, on the wall clock, longer than this means the
/// computer slept.
pub const SLEPT: Duration = Duration::from_secs(10);
/// How long the wake check waits for each server's answer.
pub const WAKE_CHECK: Duration = Duration::from_secs(5);

/// Whether a session that ended may be tried again by itself.
pub fn may_retry(lost: bool, setting_on: bool, signed_in_before: bool) -> bool {
    lost && setting_on && signed_in_before
}

/// How a try failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// This computer couldn't get out: no network, no route, no name.
    Local,
    /// The server, or the way to it, didn't let it through.
    Remote,
    /// It needs a password or passphrase that isn't saved.
    NeedsSecret,
    /// The server refused the sign-in.
    Refused,
}

/// Why tries stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    /// You chose Stop.
    ByYou,
    /// 15 minutes went by.
    TimedOut,
    /// The server refused the sign-in.
    Refused,
}

impl Stop {
    pub fn words(self, host: &str) -> String {
        match self {
            Stop::ByYou => "Reconnecting stopped.".into(),
            Stop::TimedOut => "Couldn't reconnect for 15 minutes.".into(),
            Stop::Refused => format!("{host} refused the sign-in."),
        }
    }
}

/// What comes after a failed try.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    /// Try again after this long.
    Wait(Duration),
    /// Wait for you (a secret to type).
    AskYou,
    Stop(Stop),
}

/// The tries for one lost connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Retry {
    /// When the connection was lost.
    pub since: Instant,
    /// Tries that failed for the server's sake, in a row: the wait
    /// doubles with each.
    pub failed: u32,
    /// The last failure was this computer's own.
    pub local: bool,
}

impl Retry {
    pub fn new(since: Instant) -> Self {
        Self {
            since,
            failed: 0,
            local: false,
        }
    }

    /// The wait before the next try, before jitter: 1 s, then doubling
    /// to 30 s; 2 s while the failure is this computer's.
    pub fn base_wait(&self) -> Duration {
        if self.local {
            return LOCAL;
        }
        let doubled = FIRST.saturating_mul(1u32 << self.failed.min(16));
        doubled.min(LONGEST)
    }

    /// The next wait, moved by `dice` (-1 to 1) times [`JITTER`].
    pub fn wait(&self, dice: f32) -> Duration {
        jittered(self.base_wait(), dice)
    }

    /// A try failed at `now`: what comes next.
    pub fn failed(&mut self, how: Failure, now: Instant, dice: f32) -> Next {
        match how {
            Failure::NeedsSecret => return Next::AskYou,
            Failure::Refused => return Next::Stop(Stop::Refused),
            Failure::Local => self.local = true,
            Failure::Remote => {
                if !self.local {
                    self.failed += 1;
                }
                self.local = false;
            }
        }
        if self.timed_out(now) {
            Next::Stop(Stop::TimedOut)
        } else {
            Next::Wait(self.wait(dice))
        }
    }

    /// Tries have gone on for 15 minutes.
    pub fn timed_out(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.since) >= GIVE_UP
    }
}

/// `base` moved by up to ±[`JITTER`], `dice` from -1 to 1.
pub fn jittered(base: Duration, dice: f32) -> Duration {
    let factor = 1.0 + f64::from(JITTER) * f64::from(dice.clamp(-1.0, 1.0));
    Duration::from_millis((base.as_millis() as f64 * factor).round() as u64)
}

/// Whether the computer slept between two ticks: the wall clock moved on
/// more than [`SLEPT`] while the tick, which doesn't run asleep, came
/// once. A clock set back counts as no sleep.
pub fn slept(last: SystemTime, now: SystemTime) -> bool {
    now.duration_since(last).is_ok_and(|gap| gap > SLEPT)
}

/// Whether a failure to reach a server was this computer's own, by the
/// error's words: no network, no route, or a name that can't be looked
/// up.
pub fn is_local(error: &str) -> bool {
    const LOCAL_WORDS: [&str; 7] = [
        "network is unreachable",
        "no route to host",
        "network is down",
        "failed to lookup address",
        "nodename nor servname",
        "name or service not known",
        "temporary failure in name resolution",
    ];
    let e = error.to_lowercase();
    LOCAL_WORDS.iter().any(|w| e.contains(w))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_lost_session_that_signed_in_retries_and_only_when_allowed() {
        assert!(may_retry(true, true, true));
        assert!(!may_retry(false, true, true));
        assert!(!may_retry(true, false, true));
        // A first connection that fails is a failure, not a drop.
        assert!(!may_retry(true, true, false));
    }

    #[test]
    fn waits_double_from_one_second_to_thirty() {
        let t = Instant::now();
        let mut r = Retry::new(t);
        let mut seen = vec![r.base_wait()];
        for _ in 0..7 {
            r.failed(Failure::Remote, t, 0.0);
            seen.push(r.base_wait());
        }
        let secs: Vec<u64> = seen.iter().map(Duration::as_secs).collect();
        assert_eq!(secs, [1, 2, 4, 8, 16, 30, 30, 30]);
    }

    #[test]
    fn this_computers_own_failures_wait_two_seconds_without_growing() {
        let t = Instant::now();
        let mut r = Retry::new(t);
        r.failed(Failure::Remote, t, 0.0);
        r.failed(Failure::Remote, t, 0.0);
        for _ in 0..5 {
            assert_eq!(r.failed(Failure::Local, t, 0.0), Next::Wait(LOCAL));
        }
        // The network is back but the server isn't: back to the doubling.
        assert_eq!(
            r.failed(Failure::Remote, t, 0.0),
            Next::Wait(Duration::from_secs(4))
        );
    }

    #[test]
    fn jitter_stays_within_a_fifth() {
        let base = Duration::from_secs(10);
        assert_eq!(jittered(base, 0.0), base);
        assert_eq!(jittered(base, 1.0), Duration::from_secs(12));
        assert_eq!(jittered(base, -1.0), Duration::from_secs(8));
        assert_eq!(jittered(base, 7.0), Duration::from_secs(12));
    }

    #[test]
    fn tries_stop_after_fifteen_minutes() {
        let t = Instant::now();
        let mut r = Retry::new(t);
        let almost = t + GIVE_UP - Duration::from_secs(1);
        assert!(matches!(
            r.failed(Failure::Remote, almost, 0.0),
            Next::Wait(_)
        ));
        assert_eq!(
            r.failed(Failure::Remote, t + GIVE_UP, 0.0),
            Next::Stop(Stop::TimedOut)
        );
        assert_eq!(
            r.failed(Failure::Local, t + GIVE_UP, 0.0),
            Next::Stop(Stop::TimedOut)
        );
    }

    #[test]
    fn a_missing_secret_waits_for_you_and_a_refusal_stops() {
        let t = Instant::now();
        let mut r = Retry::new(t);
        assert_eq!(r.failed(Failure::NeedsSecret, t, 0.0), Next::AskYou);
        assert_eq!(
            r.failed(Failure::Refused, t, 0.0),
            Next::Stop(Stop::Refused)
        );
        assert_eq!(Stop::Refused.words("web-1"), "web-1 refused the sign-in.");
        assert_eq!(
            Stop::TimedOut.words("web-1"),
            "Couldn't reconnect for 15 minutes."
        );
    }

    #[test]
    fn a_long_wall_clock_gap_means_the_computer_slept() {
        let t = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        assert!(!slept(t, t + TICK));
        assert!(!slept(t, t + SLEPT));
        assert!(slept(t, t + SLEPT + Duration::from_secs(1)));
        // The clock was set back: no sleep.
        assert!(!slept(t, t - Duration::from_secs(3600)));
    }

    #[test]
    fn local_failures_are_known_by_their_words() {
        assert!(is_local(
            "connecting to db:22: Network is unreachable (os error 51)"
        ));
        assert!(is_local(
            "failed to lookup address information: nodename nor servname provided"
        ));
        assert!(is_local("No route to host (os error 65)"));
        assert!(!is_local("Connection refused (os error 61)"));
        assert!(!is_local("handshake with 10.0.0.1:22"));
    }
}

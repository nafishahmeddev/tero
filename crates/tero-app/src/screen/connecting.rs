//! The steps a session shows while it connects: every step of the host's
//! jump chain (reach, check the key, sign in), then the shell, each with
//! where it stands.
use crate::net::Step;
use crate::session::{Away, Phase, Status};
use std::time::{Duration, Instant};
use tero_core::reconnect::Stop;
use tero_core::{Host, SignInMethod, Stage};
use tero_ui::components::{Hop, StepState};

/// The steps for reaching the last host of `chain` (jump hosts first),
/// in the order they happen.
pub fn plan(chain: &[Host]) -> Vec<Step> {
    let mut out = Vec::new();
    for (i, h) in chain.iter().enumerate() {
        out.push(Step::Connect(Stage::Reach {
            host: h.label.clone(),
            via: i.checked_sub(1).map(|p| chain[p].label.clone()),
        }));
        out.push(Step::Connect(Stage::Verify {
            host: h.label.clone(),
        }));
        out.push(Step::Connect(Stage::SignIn {
            host: h.label.clone(),
            user: h.username.clone(),
            method: match h.auth {
                tero_core::Auth::Password => SignInMethod::Password,
                tero_core::Auth::Key { .. } => SignInMethod::Key,
                tero_core::Auth::Agent => SignInMethod::Agent,
            },
        }));
    }
    out.push(Step::Shell);
    out
}

/// Where the session is in `plan`: the last step reported, found in it.
pub fn current(plan: &[Step], seen: &[Step]) -> usize {
    seen.last()
        .and_then(|last| plan.iter().position(|p| p == last))
        .unwrap_or(0)
}

/// How long each finished step took, from when steps started (`seen`,
/// with their start times): a step ends when the next one starts.
pub fn durations(seen: &[(Step, Instant)]) -> Vec<(Step, Duration)> {
    seen.windows(2)
        .map(|w| (w[0].0.clone(), w[1].1.saturating_duration_since(w[0].1)))
        .collect()
}

/// What went wrong, in a sentence: from the step that failed (`step`)
/// and the error's own words (`raw`), which stay shown under it.
pub fn explain(chain: &[Host], step: &Step, raw: &str) -> String {
    let raw = raw.to_lowercase();
    let addr = |label: &str| {
        chain.iter().find(|h| h.label == label).map_or_else(
            || label.to_owned(),
            |h| format!("{}:{}", h.hostname, h.port),
        )
    };
    match step {
        Step::Connect(Stage::Reach {
            host,
            via: Some(via),
        }) => format!(
            "{via} couldn't open a connection to {host} ({}). Check the address and port, and that {via} may forward connections.",
            addr(host)
        ),
        Step::Connect(Stage::Reach { host, via: None }) => {
            if raw.contains("refused") {
                format!(
                    "Nothing answered on {}. Check the port, and that SSH is running on {host}.",
                    addr(host)
                )
            } else if raw.contains("lookup") || raw.contains("nodename") || raw.contains("resolve")
            {
                format!("Couldn't find {host}'s address. Check its spelling.")
            } else if raw.contains("timed out") || raw.contains("unreachable") {
                format!("{host} didn't answer. Check that it is on and on your network.")
            } else {
                format!("Couldn't reach {host} at {}.", addr(host))
            }
        }
        Step::Connect(Stage::Verify { host }) => {
            if raw.contains("rejected")
                || raw.contains("not trusted")
                || raw.contains("unknown server key")
            {
                format!("{host}'s key wasn't trusted, so Tero stopped before signing in.")
            } else {
                format!("Couldn't agree on a secure connection with {host}.")
            }
        }
        Step::Connect(Stage::SignIn { host, user, method }) => {
            let with = match method {
                SignInMethod::Password => "this password",
                SignInMethod::Key => "this key",
                SignInMethod::Agent => "the keys in ssh-agent",
            };
            format!("{host} didn't let {user} sign in with {with}. Check the user name and {with}.")
        }
        Step::Shell => "Signed in, but the server didn't open a shell.".to_owned(),
    }
}

/// The hop of each host in `chain` (jump hosts first): reached once its
/// three steps are past, under way while one of them is current.
pub fn hops(chain_len: usize, now: usize, status: &Status) -> Vec<Hop> {
    (0..chain_len)
        .map(|i| {
            let (first, last) = (i * 3, i * 3 + 2);
            if now > last || matches!(status, Status::Connected | Status::Closed(_)) {
                Hop::Reached
            } else if now < first {
                Hop::Ahead
            } else if matches!(status, Status::Failed(_)) {
                Hop::Failed
            } else {
                Hop::Now
            }
        })
        .collect()
}

/// The way drawn in the foot of a pane whose connection is away: this
/// computer's hop first, then each host of a chain `chain_len` long.
/// `now`: the step a try has reached.
pub fn away_hops(chain_len: usize, now: usize, away: &Away) -> Vec<Hop> {
    let all = |hop| vec![hop; chain_len + 1];
    // Reached up to the server, the last stretch as `last`.
    let ending = |last| {
        let mut h = all(Hop::Reached);
        if let Some(l) = h.last_mut() {
            *l = last;
        }
        h
    };
    match away.now {
        // No network: this computer's side is down, so every stop is quiet.
        Phase::Waiting(_) if away.retry.local => all(Hop::Ahead),
        Phase::Waiting(_) => ending(Hop::Failed),
        Phase::Trying => {
            let mut h = vec![Hop::Reached];
            h.extend(hops(chain_len, now, &Status::Connecting));
            h
        }
        Phase::AskingYou => all(Hop::Reached),
        Phase::Stopped(Stop::ByYou) => ending(Hop::Ahead),
        Phase::Stopped(Stop::Refused | Stop::TimedOut) => ending(Hop::Failed),
    }
}

/// Each planned step with its label and state, given the steps `seen` so
/// far and the session's status.
pub fn rows(plan: &[Step], seen: &[Step], status: &Status) -> Vec<(String, StepState)> {
    let now = current(plan, seen);
    plan.iter()
        .enumerate()
        .map(|(i, step)| {
            let state = match i.cmp(&now) {
                std::cmp::Ordering::Less => StepState::Done,
                std::cmp::Ordering::Greater => StepState::Ahead,
                std::cmp::Ordering::Equal => match status {
                    Status::Connected | Status::Closed(_) => StepState::Done,
                    Status::Connecting | Status::Away(_) => StepState::Now,
                    Status::NeedsInput => StepState::Waiting,
                    Status::Failed(_) => StepState::Failed,
                },
            };
            (label(step, state == StepState::Waiting), state)
        })
        .collect()
}

fn label(step: &Step, waiting: bool) -> String {
    match step {
        Step::Connect(Stage::Reach { host, via: None }) => format!("Reaching {host}"),
        Step::Connect(Stage::Reach {
            host,
            via: Some(via),
        }) => format!("Reaching {host} through {via}"),
        Step::Connect(Stage::Verify { host }) => format!("Checking {host}'s host key"),
        Step::Connect(Stage::SignIn { user, method, .. }) => match (method, waiting) {
            (SignInMethod::Password, true) => format!("Waiting for {user}'s password"),
            (SignInMethod::Key, true) => "Waiting for the key's passphrase".to_owned(),
            (SignInMethod::Password, false) => format!("Signing in as {user} with a password"),
            (SignInMethod::Key, false) => format!("Signing in as {user} with a key"),
            (SignInMethod::Agent, _) => format!("Signing in as {user} with ssh-agent"),
        },
        Step::Shell => "Opening the shell".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tero_core::Auth;

    fn host(label: &str, auth: Auth) -> Host {
        let mut h = Host::new(label, "10.0.0.1", "deploy");
        h.auth = auth;
        h
    }

    #[test]
    fn the_foot_draws_where_the_way_broke() {
        use tero_core::Lost;
        let mut a = Away::new(Lost::NoAnswer, Instant::now());
        a.now = Phase::Waiting(Instant::now());
        // This computer, a jump host, the server.
        assert_eq!(
            away_hops(2, 0, &a),
            [Hop::Reached, Hop::Reached, Hop::Failed]
        );
        a.retry.local = true;
        assert_eq!(away_hops(2, 0, &a), [Hop::Ahead; 3]);
        a.retry.local = false;
        a.now = Phase::Trying;
        // The try has reached the second host's key check.
        assert_eq!(away_hops(2, 4, &a), [Hop::Reached, Hop::Reached, Hop::Now]);
        a.now = Phase::AskingYou;
        assert_eq!(away_hops(1, 0, &a), [Hop::Reached; 2]);
        a.now = Phase::Stopped(Stop::Refused);
        assert_eq!(away_hops(1, 0, &a), [Hop::Reached, Hop::Failed]);
        a.now = Phase::Stopped(Stop::ByYou);
        assert_eq!(away_hops(1, 0, &a), [Hop::Reached, Hop::Ahead]);
    }

    #[test]
    fn a_jump_chain_plans_three_steps_per_hop_then_the_shell() {
        let chain = [host("bastion", Auth::Agent), host("db", Auth::Password)];
        let p = plan(&chain);
        assert_eq!(p.len(), 7);
        assert_eq!(p[6], Step::Shell);
        let rows = rows(&p, &[], &Status::Connecting);
        assert_eq!(rows[0].0, "Reaching bastion");
        assert_eq!(rows[3].0, "Reaching db through bastion");
        assert_eq!(rows[0].1, StepState::Now);
        assert!(rows[1..].iter().all(|r| r.1 == StepState::Ahead));
    }

    #[test]
    fn a_failure_is_explained_by_the_step_it_stopped_at() {
        let chain = vec![
            host("bastion", Auth::Agent),
            host(
                "db",
                Auth::Key {
                    identity: uuid::Uuid::nil(),
                },
            ),
        ];
        let through = plan(&chain)[3].clone();
        assert!(explain(&chain, &through, "ConnectFailed").starts_with("bastion couldn't open"));
        let first = plan(&chain)[0].clone();
        assert!(
            explain(&chain, &first, "Connection refused (os error 61)")
                .starts_with("Nothing answered")
        );
        assert!(explain(&chain, &first, "failed to lookup address").contains("address"));
        let sign = plan(&chain)[2].clone();
        assert!(explain(&chain, &sign, "auth failed").contains("deploy"));
    }

    #[test]
    fn hops_light_up_as_the_chain_is_crossed() {
        let s = Status::Connecting;
        assert_eq!(hops(2, 0, &s), vec![Hop::Now, Hop::Ahead]);
        assert_eq!(hops(2, 3, &s), vec![Hop::Reached, Hop::Now]);
        assert_eq!(
            hops(2, 4, &Status::Failed("x".into())),
            vec![Hop::Reached, Hop::Failed]
        );
        assert_eq!(
            hops(2, 6, &Status::Connected),
            vec![Hop::Reached, Hop::Reached]
        );
    }

    #[test]
    fn a_step_lasts_until_the_next_starts() {
        let t = Instant::now();
        let seen = vec![
            (Step::Shell, t),
            (Step::Shell, t + Duration::from_millis(120)),
        ];
        assert_eq!(durations(&seen)[0].1, Duration::from_millis(120));
    }

    #[test]
    fn steps_before_the_current_one_are_done_and_its_state_follows_the_session() {
        let p = plan(&[host("db", Auth::Password)]);
        let seen = &p[..3];
        let waiting = rows(&p, seen, &Status::NeedsInput);
        assert_eq!(waiting[0].1, StepState::Done);
        assert_eq!(waiting[1].1, StepState::Done);
        assert_eq!(
            waiting[2],
            ("Waiting for deploy's password".into(), StepState::Waiting)
        );
        assert_eq!(waiting[3].1, StepState::Ahead);
        let failed = rows(&p, seen, &Status::Failed("denied".into()));
        assert_eq!(failed[2].1, StepState::Failed);
    }
}

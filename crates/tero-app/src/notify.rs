//! System notifications for what happens out of sight: when one is
//! raised, what it says, and how often. Raising it is the platform's
//! (`platform::notify`).
use std::time::{Duration, Instant};
use tero_core::settings::NotifySettings;

/// A command that ran at least this long is worth a notification when it
/// ends.
pub const LONG: Duration = Duration::from_secs(10);
/// At most one notification per tab in this long.
pub const GAP: Duration = Duration::from_secs(10);
/// A command is named by its first line, cut to this many characters.
const COMMAND_MAX: usize = 60;
/// A program's text is cut to this many characters.
const BODY_MAX: usize = 200;

/// What a notification is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Ended,
    Waiting,
    Bell,
    /// A program sent one (OSC 9, OSC 777).
    Program,
}

/// One notification to raise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub kind: Kind,
    pub title: String,
    pub body: String,
}

/// Whether notifications of `kind` are wanted, by Settings and the
/// host's own switch (`None`: as in Settings).
pub fn wanted(kind: Kind, set: &NotifySettings, host: Option<bool>) -> bool {
    match host {
        Some(on) => on,
        None => match kind {
            Kind::Ended => set.long_commands,
            Kind::Waiting => set.waiting,
            Kind::Bell | Kind::Program => set.bell,
        },
    }
}

/// `text` cut to `max` characters, with "…" when cut.
fn cut(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((at, _)) => format!("{}…", text[..at].trim_end()),
        None => text.to_owned(),
    }
}

/// How a command is named: its first line, cut, in backticks; "A
/// command" when its line isn't known.
fn named(command: Option<&str>) -> String {
    match command.and_then(|c| c.lines().next()).map(str::trim) {
        Some(line) if !line.is_empty() => format!("`{}`", cut(line, COMMAND_MAX)),
        _ => "A command".to_owned(),
    }
}

/// A command ended with `exit` after running `took`: worth saying only
/// when it ran long.
pub fn ended(
    tab: &str,
    command: Option<&str>,
    exit: Option<i32>,
    took: Duration,
) -> Option<Notice> {
    if took < LONG {
        return None;
    }
    let span = tero_ui::format::span(took.as_secs());
    let name = named(command);
    let body = match exit {
        Some(code) if code != 0 => format!("{name} failed (exit {code}) after {span}"),
        _ => format!("{name} finished in {span}"),
    };
    Some(Notice {
        kind: Kind::Ended,
        title: tab.to_owned(),
        body,
    })
}

pub fn waiting(tab: &str, command: Option<&str>) -> Notice {
    Notice {
        kind: Kind::Waiting,
        title: tab.to_owned(),
        body: format!("{} is waiting for you", named(command)),
    }
}

pub fn bell(tab: &str) -> Notice {
    Notice {
        kind: Kind::Bell,
        title: tab.to_owned(),
        body: "Rang the bell".to_owned(),
    }
}

/// What a program sent: its own title, else the tab's.
pub fn program(tab: &str, title: Option<&str>, body: &str) -> Notice {
    Notice {
        kind: Kind::Program,
        title: title.map_or_else(|| tab.to_owned(), |t| cut(t, COMMAND_MAX)),
        body: cut(body, BODY_MAX),
    }
}

/// One tab's pace: at most one notification every [`GAP`], but a command
/// ending replaces a bell shown just before.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Gate {
    last: Option<(Instant, Kind)>,
}

impl Gate {
    /// Whether a notification of `kind` may be raised at `now`; it counts
    /// as raised if so.
    pub fn pass(&mut self, kind: Kind, now: Instant) -> bool {
        let open = match self.last {
            None => true,
            Some((at, _)) if now.saturating_duration_since(at) >= GAP => true,
            Some((_, Kind::Bell)) => kind == Kind::Ended,
            Some(_) => false,
        };
        if open {
            self.last = Some((now, kind));
        }
        open
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_command_says_how_it_ended_and_how_long_it_took() {
        let n = ended(
            "build-01",
            Some("make build"),
            Some(0),
            Duration::from_secs(192),
        );
        assert_eq!(
            n.map(|n| (n.title, n.body)),
            Some(("build-01".into(), "`make build` finished in 3 min".into()))
        );
        let n = ended(
            "build-01",
            Some("make build"),
            Some(2),
            Duration::from_secs(40),
        );
        assert_eq!(
            n.map(|n| n.body),
            Some("`make build` failed (exit 2) after 40 s".into())
        );
        assert_eq!(
            ended("b", Some("ls"), Some(0), Duration::from_secs(9)),
            None
        );
        let n = ended("b", None, None, LONG);
        assert_eq!(n.map(|n| n.body), Some("A command finished in 10 s".into()));
    }

    #[test]
    fn a_command_is_named_by_its_first_line_cut_to_sixty() {
        let long = "x".repeat(80);
        assert_eq!(named(Some(&long)), format!("`{}…`", "x".repeat(60)));
        assert_eq!(
            named(Some("for h in a b\ndo ssh $h; done")),
            "`for h in a b`"
        );
        assert_eq!(named(Some("  ")), "A command");
    }

    #[test]
    fn waiting_bell_and_programs_have_their_words() {
        assert_eq!(
            waiting("db", Some("apt upgrade")).body,
            "`apt upgrade` is waiting for you"
        );
        assert_eq!(bell("db").body, "Rang the bell");
        let n = program("db", Some("Deploy"), &"y".repeat(300));
        assert_eq!(n.title, "Deploy");
        assert_eq!(n.body.chars().count(), 201);
        assert_eq!(program("db", None, "done").title, "db");
    }

    #[test]
    fn one_per_tab_every_ten_seconds_but_an_ending_replaces_a_bell() {
        let t = Instant::now();
        let mut g = Gate::default();
        assert!(g.pass(Kind::Bell, t));
        assert!(!g.pass(Kind::Bell, t + Duration::from_secs(2)));
        assert!(!g.pass(Kind::Waiting, t + Duration::from_secs(3)));
        assert!(g.pass(Kind::Ended, t + Duration::from_secs(4)));
        assert!(!g.pass(Kind::Ended, t + Duration::from_secs(5)));
        assert!(g.pass(Kind::Program, t + Duration::from_secs(14)));
    }

    #[test]
    fn settings_choose_by_kind_until_the_host_says() {
        let mut set = NotifySettings::default();
        assert!(wanted(Kind::Ended, &set, None));
        set.bell = false;
        assert!(!wanted(Kind::Bell, &set, None));
        assert!(!wanted(Kind::Program, &set, None));
        assert!(wanted(Kind::Bell, &set, Some(true)));
        assert!(!wanted(Kind::Ended, &set, Some(false)));
    }
}

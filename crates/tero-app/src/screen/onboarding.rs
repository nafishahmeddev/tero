//! First run: Welcome, the safe and its password, hosts and keys found on
//! this computer, the look, then Ready. The steps, fields, rules and words
//! are in docs/research/onboarding.md; the cards are
//! `tero_ui::components::onboarding`. This holds the state and the rules;
//! the app does what an [`Action`] asks.
use std::path::PathBuf;
use tero_core::password::{MIN_LEN, Strength};
use tero_core::ssh_config::ConfigHost;
use tero_ui::Tone;

/// Where the flow is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Welcome,
    Safe,
    Hosts,
    Look,
    Ready,
}

/// The longest a safe's name may be.
pub const NAME_MAX: usize = 40;

/// A key pair found in the ssh folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundKey {
    pub name: String,
    /// "ED25519 · ~/.ssh/id_ed25519".
    pub detail: String,
    pub path: PathBuf,
}

/// What was found to bring in, each with whether it is picked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    pub hosts: Vec<(ConfigHost, bool)>,
    pub keys: Vec<(FoundKey, bool)>,
}

impl Found {
    /// Everything found starts picked.
    pub fn new(hosts: Vec<ConfigHost>, keys: Vec<FoundKey>) -> Self {
        Self {
            hosts: hosts.into_iter().map(|h| (h, true)).collect(),
            keys: keys.into_iter().map(|k| (k, true)).collect(),
        }
    }
    pub fn is_empty(&self) -> bool {
        self.hosts.is_empty() && self.keys.is_empty()
    }
    pub fn picked(&self) -> (usize, usize) {
        (
            self.hosts.iter().filter(|(_, on)| *on).count(),
            self.keys.iter().filter(|(_, on)| *on).count(),
        )
    }
    /// "Add 4 hosts and 2 keys", "Add 1 key".
    pub fn add_label(&self) -> String {
        use tero_ui::format::count;
        match self.picked() {
            (0, 0) => "Add".into(),
            (h, 0) => format!("Add {}", count(h, "host")),
            (0, k) => format!("Add {}", count(k, "key")),
            (h, k) => format!("Add {} and {}", count(h, "host"), count(k, "key")),
        }
    }
}

#[derive(Debug)]
pub struct Flow {
    pub step: Step,
    pub name: String,
    pub password: String,
    pub again: String,
    pub shown: bool,
    pub caps_lock: bool,
    pub remember: bool,
    pub understood: bool,
    /// Sealing the safe.
    pub busy: bool,
    pub error: Option<String>,
    /// Read when the Hosts step is reached; `None` until then.
    pub found: Option<Found>,
}

impl Default for Flow {
    fn default() -> Self {
        Self {
            step: Step::Welcome,
            name: tero_core::safe::shelf::FIRST_SAFE.into(),
            password: String::new(),
            again: String::new(),
            shown: false,
            caps_lock: false,
            remember: true,
            understood: false,
            busy: false,
            error: None,
            found: None,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    Start,
    Back,
    Name(String),
    Password(String),
    Again(String),
    Show(bool),
    Remember(bool),
    Understood(bool),
    /// A key went down or up: Caps Lock may have changed.
    Keys,
    Create,
    Host(usize, bool),
    Key(usize, bool),
    AllHosts(bool),
    AllKeys(bool),
    Add,
    Skip,
    /// From the Look step.
    Continue,
    Open,
    /// Return, where no field took it: the step's main button.
    Enter,
}

/// What the app does for the flow.
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    None,
    /// Seal the first safe. The password goes with it and is not kept
    /// here.
    CreateSafe {
        name: String,
        password: String,
        remember: bool,
    },
    /// Read the ssh folder for the Hosts step.
    Scan,
    /// Add these hosts (by alias) and keys to the safe.
    Import {
        hosts: Vec<String>,
        keys: Vec<PathBuf>,
    },
    /// Read Caps Lock.
    CheckCapsLock,
    /// First run is over.
    Finish,
}

impl Flow {
    pub fn strength(&self) -> Strength {
        Strength::of(&self.password)
    }

    pub fn name_error(&self) -> Option<&'static str> {
        let n = self.name.trim();
        if n.is_empty() {
            Some("Give the safe a name")
        } else if n.chars().count() > NAME_MAX {
            Some("40 characters at most")
        } else {
            None
        }
    }

    /// "Again" was typed and differs.
    pub fn mismatch(&self) -> bool {
        !self.again.is_empty() && self.again != self.password
    }

    /// Every rule of the safe step is met.
    pub fn can_create(&self) -> bool {
        !self.busy
            && self.name_error().is_none()
            && self.strength().acceptable()
            && self.again == self.password
            && self.understood
    }

    /// The Add button: something picked.
    pub fn can_add(&self) -> bool {
        self.found.as_ref().is_some_and(|f| f.picked() != (0, 0))
    }

    pub fn update(&mut self, msg: Message) -> Action {
        // While the safe is being sealed, only its result moves the flow.
        if self.busy {
            return Action::None;
        }
        match msg {
            Message::Start if self.step == Step::Welcome => self.step = Step::Safe,
            Message::Back if self.step == Step::Safe => {
                self.step = Step::Welcome;
                self.error = None;
            }
            Message::Name(n) if self.step == Step::Safe => self.name = n,
            Message::Password(p) if self.step == Step::Safe => {
                self.password = p;
                return Action::CheckCapsLock;
            }
            Message::Again(p) if self.step == Step::Safe => {
                self.again = p;
                return Action::CheckCapsLock;
            }
            Message::Show(on) => self.shown = on,
            Message::Remember(on) => self.remember = on,
            Message::Understood(on) => self.understood = on,
            Message::Keys if self.step == Step::Safe => return Action::CheckCapsLock,
            Message::Create if self.step == Step::Safe && self.can_create() => {
                self.busy = true;
                self.error = None;
                return Action::CreateSafe {
                    name: self.name.trim().to_owned(),
                    password: std::mem::take(&mut self.password),
                    remember: self.remember,
                };
            }
            Message::Host(i, on) => {
                if let Some((_, h)) = self.found.as_mut().and_then(|f| f.hosts.get_mut(i)) {
                    *h = on;
                }
            }
            Message::Key(i, on) => {
                if let Some((_, k)) = self.found.as_mut().and_then(|f| f.keys.get_mut(i)) {
                    *k = on;
                }
            }
            Message::AllHosts(on) => {
                for (_, h) in self.found.iter_mut().flat_map(|f| f.hosts.iter_mut()) {
                    *h = on;
                }
            }
            Message::AllKeys(on) => {
                for (_, k) in self.found.iter_mut().flat_map(|f| f.keys.iter_mut()) {
                    *k = on;
                }
            }
            Message::Add if self.step == Step::Hosts && self.can_add() => {
                let found = self.found.take().unwrap_or_default();
                self.step = Step::Look;
                return Action::Import {
                    hosts: found
                        .hosts
                        .into_iter()
                        .filter(|(_, on)| *on)
                        .map(|(h, _)| h.alias)
                        .collect(),
                    keys: found
                        .keys
                        .into_iter()
                        .filter(|(_, on)| *on)
                        .map(|(k, _)| k.path)
                        .collect(),
                };
            }
            Message::Skip if self.step == Step::Hosts => self.step = Step::Look,
            Message::Continue if self.step == Step::Look => self.step = Step::Ready,
            Message::Open if self.step == Step::Ready => return Action::Finish,
            Message::Enter => {
                return match self.step {
                    Step::Welcome => self.update(Message::Start),
                    Step::Safe => self.update(Message::Create),
                    Step::Hosts if self.found.as_ref().is_some_and(Found::is_empty) => {
                        self.update(Message::Skip)
                    }
                    Step::Hosts => self.update(Message::Add),
                    Step::Look => self.update(Message::Continue),
                    Step::Ready => self.update(Message::Open),
                };
            }
            _ => {}
        }
        Action::None
    }

    /// The safe is made: on to the hosts, which are read now.
    pub fn created(&mut self) -> Action {
        self.busy = false;
        self.again.clear();
        self.password.clear();
        self.step = Step::Hosts;
        Action::Scan
    }

    /// The safe could not be made: back to the form, with why. The
    /// password was handed over and is typed again.
    pub fn failed(&mut self, why: String) {
        self.busy = false;
        self.again.clear();
        self.error = Some(why);
    }

    pub fn scanned(&mut self, found: Found) {
        self.found = Some(found);
    }

    /// The meter under the password field.
    pub fn meter(&self) -> (usize, Tone, String) {
        meter(self.strength())
    }
}

/// A password's strength as a meter: segments lit of four, their tone,
/// and the words beside them. Shared by every field that sets a safe's
/// password.
pub fn meter(strength: Strength) -> (usize, Tone, String) {
    match strength {
        Strength::Empty => (0, Tone::Neutral, format!("{MIN_LEN} characters at least")),
        Strength::TooShort { missing } => (
            1,
            Tone::Danger,
            format!(
                "Too short: {}",
                tero_ui::format::count(missing, "more character")
            ),
        ),
        Strength::Weak => (1, Tone::Danger, "Too easy to guess".into()),
        Strength::Fair => (2, Tone::Warning, "Fair: longer is stronger".into()),
        Strength::Good => (3, Tone::Success, "Good".into()),
        Strength::Strong => (4, Tone::Success, "Strong".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "quiet harbour lights 42";

    fn at_safe() -> Flow {
        let mut f = Flow::default();
        f.update(Message::Start);
        f
    }

    fn ready_to_create() -> Flow {
        let mut f = at_safe();
        f.update(Message::Password(GOOD.into()));
        f.update(Message::Again(GOOD.into()));
        f.update(Message::Understood(true));
        f
    }

    fn host(alias: &str) -> ConfigHost {
        ConfigHost {
            alias: alias.into(),
            user: "deploy".into(),
            hostname: "10.0.0.1".into(),
            port: 22,
        }
    }

    fn key(name: &str) -> FoundKey {
        FoundKey {
            name: name.into(),
            detail: String::new(),
            path: PathBuf::from(format!("/k/{name}")),
        }
    }

    #[test]
    fn the_steps_run_in_order() {
        let mut f = ready_to_create();
        assert_eq!(f.step, Step::Safe);
        assert!(matches!(
            f.update(Message::Create),
            Action::CreateSafe { .. }
        ));
        assert_eq!(f.created(), Action::Scan);
        assert_eq!(f.step, Step::Hosts);
        f.scanned(Found::default());
        f.update(Message::Skip);
        assert_eq!(f.step, Step::Look);
        f.update(Message::Continue);
        assert_eq!(f.step, Step::Ready);
        assert_eq!(f.update(Message::Open), Action::Finish);
    }

    #[test]
    fn back_works_only_before_anything_is_saved() {
        let mut f = at_safe();
        f.update(Message::Back);
        assert_eq!(f.step, Step::Welcome);
        let mut f = ready_to_create();
        f.update(Message::Create);
        f.created();
        for step in [Step::Hosts, Step::Look, Step::Ready] {
            f.step = step;
            f.update(Message::Back);
            assert_eq!(f.step, step, "no way back once the safe is made");
        }
    }

    #[test]
    fn the_name_starts_as_personal_and_must_be_given() {
        let mut f = at_safe();
        assert_eq!(f.name, "Personal");
        assert_eq!(f.name_error(), None);
        f.update(Message::Name("  ".into()));
        assert_eq!(f.name_error(), Some("Give the safe a name"));
        f.update(Message::Name("x".repeat(NAME_MAX + 1)));
        assert!(f.name_error().is_some());
        f.update(Message::Name("x".repeat(NAME_MAX)));
        assert_eq!(f.name_error(), None);
    }

    #[test]
    fn create_waits_for_every_rule() {
        let base = ready_to_create();
        assert!(base.can_create());

        let mut f = ready_to_create();
        f.update(Message::Understood(false));
        assert!(!f.can_create(), "the warning is understood");

        let mut f = ready_to_create();
        f.update(Message::Again("quiet harbour lights 4".into()));
        assert!(f.mismatch() && !f.can_create(), "the two match");

        let mut f = ready_to_create();
        f.update(Message::Password("password1234".into()));
        f.update(Message::Again("password1234".into()));
        assert!(!f.can_create(), "a weak password is refused");

        let mut f = ready_to_create();
        f.update(Message::Password("harbour9".into()));
        f.update(Message::Again("harbour9".into()));
        assert!(!f.can_create(), "a short one too");
        assert_eq!(f.update(Message::Create), Action::None);
        assert_eq!(f.step, Step::Safe);

        let mut f = ready_to_create();
        f.update(Message::Name(String::new()));
        assert!(!f.can_create(), "and the safe has a name");
    }

    #[test]
    fn mismatch_shows_only_once_the_second_is_typed() {
        let mut f = at_safe();
        f.update(Message::Password(GOOD.into()));
        assert!(!f.mismatch());
        f.update(Message::Again("q".into()));
        assert!(f.mismatch());
    }

    #[test]
    fn the_password_is_handed_over_not_kept() {
        let mut f = ready_to_create();
        let Action::CreateSafe {
            name,
            password,
            remember,
        } = f.update(Message::Create)
        else {
            panic!("no create");
        };
        assert_eq!(
            (name.as_str(), password.as_str(), remember),
            ("Personal", GOOD, true)
        );
        assert!(f.password.is_empty(), "the form no longer holds it");
        assert!(f.busy);
        f.created();
        assert!(f.password.is_empty() && f.again.is_empty());
    }

    #[test]
    fn remember_is_on_unless_turned_off() {
        let mut f = ready_to_create();
        f.update(Message::Remember(false));
        assert!(matches!(
            f.update(Message::Create),
            Action::CreateSafe {
                remember: false,
                ..
            }
        ));
    }

    #[test]
    fn nothing_moves_while_the_safe_is_sealed() {
        let mut f = ready_to_create();
        f.update(Message::Create);
        for m in [
            Message::Back,
            Message::Name("Other".into()),
            Message::Create,
            Message::Understood(false),
        ] {
            assert_eq!(f.update(m), Action::None);
        }
        assert_eq!(
            (f.step, f.name.as_str(), f.understood),
            (Step::Safe, "Personal", true)
        );
    }

    #[test]
    fn a_failure_keeps_the_form_and_says_why() {
        let mut f = ready_to_create();
        f.update(Message::Create);
        f.failed("The keychain said no".into());
        assert_eq!(f.step, Step::Safe);
        assert!(!f.busy);
        assert_eq!(f.error.as_deref(), Some("The keychain said no"));
        assert!(!f.can_create(), "the password is typed again");
    }

    #[test]
    fn typing_a_password_reads_caps_lock() {
        let mut f = at_safe();
        assert_eq!(
            f.update(Message::Password("a".into())),
            Action::CheckCapsLock
        );
        assert_eq!(f.update(Message::Keys), Action::CheckCapsLock);
        f.step = Step::Look;
        assert_eq!(f.update(Message::Keys), Action::None);
    }

    #[test]
    fn what_is_found_starts_picked_and_is_added_as_picked() {
        let mut f = Flow {
            step: Step::Hosts,
            ..Flow::default()
        };
        f.scanned(Found::new(
            vec![host("web-1"), host("web-2"), host("old")],
            vec![key("id_ed25519"), key("work_rsa")],
        ));
        assert_eq!(f.found.as_ref().map(Found::picked), Some((3, 2)));
        assert_eq!(
            f.found.as_ref().map(Found::add_label).as_deref(),
            Some("Add 3 hosts and 2 keys")
        );
        f.update(Message::Host(2, false));
        f.update(Message::Key(1, false));
        assert_eq!(
            f.found.as_ref().map(Found::add_label).as_deref(),
            Some("Add 2 hosts and 1 key")
        );
        assert_eq!(
            f.update(Message::Add),
            Action::Import {
                hosts: vec!["web-1".into(), "web-2".into()],
                keys: vec![PathBuf::from("/k/id_ed25519")],
            }
        );
        assert_eq!(f.step, Step::Look);
    }

    #[test]
    fn all_and_none_pick_a_whole_list() {
        let mut f = Flow {
            step: Step::Hosts,
            ..Flow::default()
        };
        f.scanned(Found::new(vec![host("a"), host("b")], vec![key("k")]));
        f.update(Message::AllHosts(false));
        assert_eq!(f.found.as_ref().map(Found::picked), Some((0, 1)));
        assert_eq!(
            f.found.as_ref().map(Found::add_label).as_deref(),
            Some("Add 1 key")
        );
        f.update(Message::AllKeys(false));
        assert!(!f.can_add());
        assert_eq!(f.update(Message::Add), Action::None, "nothing to add");
        f.update(Message::AllHosts(true));
        assert_eq!(
            f.found.as_ref().map(Found::add_label).as_deref(),
            Some("Add 2 hosts")
        );
    }

    #[test]
    fn return_presses_the_main_button() {
        let mut f = Flow::default();
        f.update(Message::Enter);
        assert_eq!(f.step, Step::Safe);
        assert_eq!(f.update(Message::Enter), Action::None, "not ready yet");
        let mut f = ready_to_create();
        assert!(matches!(
            f.update(Message::Enter),
            Action::CreateSafe { .. }
        ));
        f.created();
        f.scanned(Found::default());
        f.update(Message::Enter);
        assert_eq!(f.step, Step::Look, "nothing found: Continue");
        f.update(Message::Enter);
        assert_eq!(f.update(Message::Enter), Action::Finish);
    }

    #[test]
    fn the_meter_words_what_is_missing() {
        let mut f = at_safe();
        assert_eq!(f.meter().2, "12 characters at least");
        f.update(Message::Password("harbour9".into()));
        assert_eq!(
            f.meter(),
            (1, Tone::Danger, "Too short: 4 more characters".into())
        );
        f.update(Message::Password("harbourlight".into()));
        assert_eq!(f.meter().0, 2);
        f.update(Message::Password("harbourlights1".into()));
        f.update(Message::Password(format!("{GOOD}!")));
        assert_eq!(f.meter(), (4, Tone::Success, "Strong".into()));
    }
}

//! Checking for a newer Tero: a quiet check 10 s after start and once a
//! day (when on), one when asked, what About says, the toast once per
//! version and the dot on the gear. The rules are `tero_core::updates`.
use super::{App, Message};
use iced::Task;
use semver::Version;
use tero_core::history::now;
use tero_core::updates::{self, Failure, Found};
use tero_ui::Tone;

/// The version running.
pub const RUNNING: &str = env!("CARGO_PKG_VERSION");

/// Where a check stands, as About shows it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Check {
    /// Not checked in this run.
    #[default]
    Never,
    /// A check is out; `quiet` ones say nothing if they fail.
    Checking { quiet: bool },
    /// The newest release is this one (checked at, seconds).
    UpToDate { at: u64 },
    /// A newer one is out.
    Available(Version),
    /// The last check you asked for failed.
    Failed(Failure),
}

impl Check {
    /// What `kept` says before any check of this run: a newer version
    /// found earlier still shows until you update.
    pub fn from_kept(kept: &updates::UpdateSettings) -> Self {
        kept.latest
            .as_deref()
            .and_then(updates::version_of)
            .and_then(|v| updates::newer(RUNNING, &v))
            .map_or(Check::Never, Check::Available)
    }

    /// A newer Tero is out: the gear shows a dot.
    pub fn newer(&self) -> Option<&Version> {
        match self {
            Check::Available(v) => Some(v),
            _ => None,
        }
    }
}

/// What the app hears about checks.
#[derive(Debug, Clone)]
pub enum UpdateMessage {
    /// Time for a quiet check, if one is due.
    Due,
    /// Check now (About's button).
    Now,
    Checked {
        quiet: bool,
        result: Result<Found, Failure>,
    },
    /// Open the newer version's release page.
    SeeWhatsNew,
}

/// The first quiet check, a little after start.
pub fn after_start() -> Task<Message> {
    // The timer is made when the task runs, inside the runtime.
    Task::perform(
        async { tokio::time::sleep(updates::AFTER_START).await },
        |()| Message::Update(UpdateMessage::Due),
    )
}

impl App {
    pub(super) fn on_update(&mut self, msg: UpdateMessage) -> Task<Message> {
        match msg {
            UpdateMessage::Due => {
                if updates::due(&self.settings.updates, now()) {
                    return self.check_updates(true);
                }
                Task::none()
            }
            UpdateMessage::Now => self.check_updates(false),
            UpdateMessage::Checked { quiet, result } => {
                self.update_checked(quiet, result);
                Task::none()
            }
            UpdateMessage::SeeWhatsNew => match self.update.newer() {
                Some(v) => super::links::open_address(updates::release_page(v)),
                None => Task::none(),
            },
        }
    }

    fn check_updates(&mut self, quiet: bool) -> Task<Message> {
        if matches!(self.update, Check::Checking { .. }) {
            return Task::none();
        }
        let before = std::mem::replace(&mut self.update, Check::Checking { quiet });
        self.update_before = Some(before);
        let kept = self.settings.updates.clone();
        Task::perform(
            async move { updates::check(RUNNING, &kept).await },
            move |result| Message::Update(UpdateMessage::Checked { quiet, result }),
        )
    }

    /// A check answered: keep what it said, and say so.
    pub(super) fn update_checked(&mut self, quiet: bool, result: Result<Found, Failure>) {
        let before = self.update_before.take().unwrap_or_default();
        let found = match result {
            Ok(found) => found,
            // A quiet check that fails says nothing anywhere.
            Err(_) if quiet => {
                self.update = before;
                return;
            }
            Err(f) => {
                self.update = Check::Failed(f);
                return;
            }
        };
        let at = now();
        let kept = &mut self.settings.updates;
        kept.checked = Some(at);
        kept.etag = found.etag;
        kept.latest = found.latest.as_ref().map(ToString::to_string);
        let newer = found
            .latest
            .as_ref()
            .and_then(|v| updates::newer(RUNNING, v));
        self.update = match newer {
            Some(v) => {
                // Once per version: closed or gone, it isn't shown again.
                let shown = v.to_string();
                if self.settings.updates.shown.as_deref() != Some(shown.as_str()) {
                    self.settings.updates.shown = Some(shown);
                    self.toast_with(
                        Tone::Accent,
                        format!("Tero {v} is available"),
                        format!("You have {RUNNING}."),
                        (
                            "See what's new",
                            Message::Update(UpdateMessage::SeeWhatsNew),
                        ),
                    );
                }
                Check::Available(v)
            }
            None => Check::UpToDate { at },
        };
        self.save_settings();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Version {
        Version::parse(s).expect("version")
    }

    #[test]
    fn a_newer_version_found_before_shows_until_you_update() {
        let mut kept = updates::UpdateSettings::default();
        assert_eq!(Check::from_kept(&kept), Check::Never);
        kept.latest = Some("999.0.0".into());
        assert_eq!(Check::from_kept(&kept), Check::Available(v("999.0.0")));
        kept.latest = Some(RUNNING.into());
        assert_eq!(Check::from_kept(&kept), Check::Never, "this one");
    }
}

//! Tero's folder: settings, the connection log, known hosts and the
//! `safes/` folder live here.
//!
//! It is the system config folder (`~/Library/Application Support/
//! dev.tero.tero` on macOS), or `$TERO_HOME` when that is set: a separate
//! profile for demos and QA.
use anyhow::{Context, Result};
use std::ffi::OsString;
use std::path::PathBuf;

/// Points Tero at another folder (a profile).
pub const HOME_VAR: &str = "TERO_HOME";
/// Points Tero at a profile by one of its files: the file's folder is
/// used, and a plain legacy file there is migrated into a safe.
pub const SAFE_VAR: &str = "TERO_SAFE";
/// Migration: the name `SAFE_VAR` had before safes (read for one release).
pub const LEGACY_SAFE_VAR: &str = "TERO_VAULT";
/// Migration: the plain file the saved hosts lived in before safes.
pub const LEGACY_FILE: &str = "vault.json";

/// Tero's folder, and the plain legacy file to migrate if there is one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Home {
    pub dir: PathBuf,
    /// The plain JSON file of hosts from before safes (may not exist).
    pub legacy: PathBuf,
    /// A profile (`TERO_HOME`, `TERO_SAFE`): demos and QA, not the
    /// user's own data.
    pub profile: bool,
}

impl Home {
    /// From the environment.
    pub fn current() -> Result<Self> {
        Self::from_vars(
            std::env::var_os(HOME_VAR),
            std::env::var_os(SAFE_VAR).or_else(|| std::env::var_os(LEGACY_SAFE_VAR)),
        )
    }

    /// `home` wins; then a profile file's folder; then the system folder.
    /// An empty value counts as unset.
    pub fn from_vars(home: Option<OsString>, file: Option<OsString>) -> Result<Self> {
        let set = |v: Option<OsString>| v.filter(|v| !v.is_empty()).map(PathBuf::from);
        if let Some(dir) = set(home) {
            return Ok(Self::profile(dir));
        }
        if let Some(file) = set(file) {
            let dir = file
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."));
            return Ok(Self {
                dir,
                legacy: file,
                profile: true,
            });
        }
        let dirs = directories::ProjectDirs::from("dev", "tero", "tero")
            .context("could not determine config directory")?;
        let dir = dirs.config_dir().to_path_buf();
        Ok(Self {
            legacy: dir.join(LEGACY_FILE),
            dir,
            profile: false,
        })
    }

    /// A profile in `dir`.
    pub fn profile(dir: PathBuf) -> Self {
        Self {
            legacy: dir.join(LEGACY_FILE),
            dir,
            profile: true,
        }
    }

    pub fn settings(&self) -> PathBuf {
        self.dir.join("settings.json")
    }

    pub fn history(&self) -> PathBuf {
        self.dir.join("history.json")
    }

    pub fn known_hosts(&self) -> PathBuf {
        self.dir.join("known_hosts")
    }

    /// The OpenSSH folder Tero reads (keys, `config`, `known_hosts`) and
    /// makes new keys in: `~/.ssh`, or a profile's own `ssh/`, so a demo
    /// or QA profile never shows the user's real servers or keys.
    pub fn ssh_dir(&self) -> Result<PathBuf> {
        if self.profile {
            return Ok(self.dir.join("ssh"));
        }
        Ok(directories::BaseDirs::new()
            .context("could not determine home directory")?
            .home_dir()
            .join(".ssh"))
    }

    /// Where new safes are made.
    pub fn safes(&self) -> PathBuf {
        self.dir.join("safes")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_profile_reads_its_own_ssh_folder_never_the_users() {
        let p = Home::profile(PathBuf::from("/tmp/demo"));
        assert_eq!(p.ssh_dir().ok(), Some(PathBuf::from("/tmp/demo/ssh")));
        let own = Home::from_vars(None, None).ok();
        if let Some(own) = own {
            assert!(own.ssh_dir().is_ok_and(|d| d.ends_with(".ssh")));
        }
    }

    #[test]
    fn tero_home_moves_every_file() {
        let h = Home::from_vars(Some("/tmp/tero-demo".into()), None).unwrap();
        assert_eq!(h.dir, PathBuf::from("/tmp/tero-demo"));
        assert_eq!(h.settings(), PathBuf::from("/tmp/tero-demo/settings.json"));
        assert_eq!(h.safes(), PathBuf::from("/tmp/tero-demo/safes"));
        assert_eq!(h.legacy, PathBuf::from("/tmp/tero-demo/vault.json"));
        assert!(h.profile);
    }

    #[test]
    fn a_safe_file_variable_uses_its_folder_and_migrates_that_file() {
        let h = Home::from_vars(None, Some("/tmp/qa/hosts.json".into())).unwrap();
        assert_eq!(h.dir, PathBuf::from("/tmp/qa"));
        assert_eq!(h.legacy, PathBuf::from("/tmp/qa/hosts.json"));
        // The folder variable wins over the file one.
        let h = Home::from_vars(Some("/tmp/a".into()), Some("/tmp/b/x.json".into())).unwrap();
        assert_eq!(h.dir, PathBuf::from("/tmp/a"));
    }

    #[test]
    fn empty_variables_mean_the_system_folder() {
        let system = Home::from_vars(Some("".into()), Some("".into())).unwrap();
        assert_eq!(system, Home::from_vars(None, None).unwrap());
        assert!(!system.profile);
        assert!(system.dir.is_absolute());
    }
}

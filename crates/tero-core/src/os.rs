//! Which operating system a host runs, read once per connection from
//! `uname -s` and `/etc/os-release`.
use serde::{Deserialize, Serialize};

/// A host's operating system, as far as Tero tells them apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Os {
    AlmaLinux,
    Alpine,
    Arch,
    CentOs,
    Debian,
    Fedora,
    FreeBsd,
    Gentoo,
    Kali,
    Linux,
    MacOs,
    Manjaro,
    Mint,
    NixOs,
    OpenSuse,
    RaspberryPi,
    RedHat,
    Rocky,
    Ubuntu,
}

/// Run on the host after login. Read-only; prints the kernel name, then
/// os-release if there is one.
pub const DETECT_COMMAND: &str = "uname -s; cat /etc/os-release 2>/dev/null";

impl Os {
    /// From the output of [`DETECT_COMMAND`]. `None` when nothing known
    /// was printed (Windows, a restricted shell).
    pub fn detect(output: &str) -> Option<Os> {
        let mut lines = output.lines();
        let kernel = lines.next()?.trim();
        match kernel {
            "Darwin" => return Some(Os::MacOs),
            "FreeBSD" => return Some(Os::FreeBsd),
            "Linux" => {}
            _ => return None,
        }
        let mut id = None;
        let mut like = "";
        for line in lines {
            if let Some(v) = line.strip_prefix("ID=") {
                id = Some(unquote(v));
            } else if let Some(v) = line.strip_prefix("ID_LIKE=") {
                like = unquote(v);
            }
        }
        // The distribution's own id first, then the families it names.
        let known = id
            .into_iter()
            .chain(like.split_whitespace())
            .find_map(Os::from_release_id);
        Some(known.unwrap_or(Os::Linux))
    }

    fn from_release_id(id: &str) -> Option<Os> {
        Some(match id {
            "almalinux" => Os::AlmaLinux,
            "alpine" => Os::Alpine,
            "arch" | "archarm" => Os::Arch,
            "centos" => Os::CentOs,
            "debian" => Os::Debian,
            "fedora" => Os::Fedora,
            "gentoo" => Os::Gentoo,
            "kali" => Os::Kali,
            "linuxmint" => Os::Mint,
            "manjaro" | "manjaro-arm" => Os::Manjaro,
            "nixos" => Os::NixOs,
            "opensuse" | "opensuse-leap" | "opensuse-tumbleweed" | "sles" | "suse" => Os::OpenSuse,
            "raspbian" => Os::RaspberryPi,
            "rhel" => Os::RedHat,
            "rocky" => Os::Rocky,
            "ubuntu" => Os::Ubuntu,
            _ => return None,
        })
    }
}

fn unquote(v: &str) -> &str {
    v.trim().trim_matches(|c| c == '"' || c == '\'')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_distribution_id() {
        let out = "Linux\nNAME=\"Ubuntu\"\nID=ubuntu\nID_LIKE=debian\n";
        assert_eq!(Os::detect(out), Some(Os::Ubuntu));
    }

    #[test]
    fn quoted_ids_are_read() {
        let out = "Linux\nID=\"rocky\"\nID_LIKE=\"rhel centos fedora\"\n";
        assert_eq!(Os::detect(out), Some(Os::Rocky));
    }

    #[test]
    fn unknown_distribution_falls_back_to_its_family() {
        let out = "Linux\nID=pop\nID_LIKE=\"ubuntu debian\"\n";
        assert_eq!(Os::detect(out), Some(Os::Ubuntu));
    }

    #[test]
    fn linux_without_os_release_is_linux() {
        assert_eq!(Os::detect("Linux\n"), Some(Os::Linux));
        assert_eq!(Os::detect("Linux\nID=somethingnew\n"), Some(Os::Linux));
    }

    #[test]
    fn kernels_other_than_linux() {
        assert_eq!(Os::detect("Darwin\n"), Some(Os::MacOs));
        assert_eq!(Os::detect("FreeBSD\n"), Some(Os::FreeBsd));
        assert_eq!(Os::detect("MINGW64_NT-10.0\n"), None);
        assert_eq!(Os::detect(""), None);
    }

    #[test]
    fn id_like_never_overrides_a_known_id() {
        let out = "Linux\nID=linuxmint\nID_LIKE=\"ubuntu debian\"\n";
        assert_eq!(Os::detect(out), Some(Os::Mint));
    }
}

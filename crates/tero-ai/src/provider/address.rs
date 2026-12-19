//! The address of a model's server, as typed in Settings › AI, and
//! whether it is on this computer or network.

use hyper::Uri;
use std::net::{IpAddr, Ipv6Addr};

/// Where Anthropic's API is.
pub const ANTHROPIC: &str = "https://api.anthropic.com/v1";

/// A server's base address, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    base: String,
    authority: String,
    local: bool,
}

/// What is wrong with a typed address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadAddress {
    Scheme,
    Malformed,
    Credentials,
    /// Text, and the key, would cross the internet unencrypted.
    Unencrypted,
}

impl BadAddress {
    /// The words shown under the field.
    pub fn words(self) -> &'static str {
        match self {
            BadAddress::Scheme => "Start with http:// or https://",
            BadAddress::Malformed => "This isn't a web address",
            BadAddress::Credentials => "Leave the name and password out of the address",
            BadAddress::Unencrypted => "Use https:// for a server outside your network",
        }
    }
}

impl Address {
    pub fn parse(typed: &str) -> Result<Self, BadAddress> {
        let typed = typed.trim();
        let lower = typed.to_ascii_lowercase();
        let secure = lower.starts_with("https://");
        if !secure && !lower.starts_with("http://") {
            return Err(BadAddress::Scheme);
        }
        let typed = typed.trim_end_matches('/');
        let uri: Uri = typed.parse().map_err(|_| BadAddress::Malformed)?;
        // "http:" alone reads as a host of that name.
        uri.scheme().ok_or(BadAddress::Malformed)?;
        let authority = uri.authority().ok_or(BadAddress::Malformed)?;
        if authority.as_str().contains('@') {
            return Err(BadAddress::Credentials);
        }
        let host = authority.host();
        // Whatever follows the host must be a port that exists.
        let port_is_bad = authority.as_str() != host && authority.port_u16().is_none();
        if host.is_empty() || port_is_bad || uri.query().is_some() || typed.contains('#') {
            return Err(BadAddress::Malformed);
        }
        let local = is_local(host);
        if !secure && !local {
            return Err(BadAddress::Unencrypted);
        }
        Ok(Self {
            base: typed.to_owned(),
            authority: authority.as_str().to_ascii_lowercase(),
            local,
        })
    }

    /// Host and port, as shown: "localhost:11434".
    pub fn authority(&self) -> &str {
        &self.authority
    }

    /// Whether it is this computer or one on its own network. Text sent
    /// anywhere else crosses the internet.
    pub fn is_local(&self) -> bool {
        self.local
    }

    /// The address of `path` under it.
    pub(super) fn join(&self, path: &str) -> String {
        format!("{}/{path}", self.base)
    }
}

/// This computer or its network, by the host's name alone (nothing is
/// looked up). A name that isn't clearly local counts as the internet.
fn is_local(host: &str) -> bool {
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = bare.parse::<IpAddr>() {
        return match ip {
            IpAddr::V4(v4) => v4.is_loopback() || v4.is_private() || v4.is_link_local(),
            IpAddr::V6(v6) => v6.is_loopback() || v6.is_unique_local() || link_local(v6),
        };
    }
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    !host.contains('.')
        || [".localhost", ".local", ".lan", ".internal", ".home.arpa"]
            .iter()
            .any(|end| host.ends_with(end))
}

fn link_local(ip: Ipv6Addr) -> bool {
    ip.is_unicast_link_local()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_address_is_kept_without_its_trailing_slash() {
        let a = Address::parse(" http://localhost:11434/v1/ ").expect("address");
        assert_eq!(
            a.join("chat/completions"),
            "http://localhost:11434/v1/chat/completions"
        );
        assert_eq!(a.authority(), "localhost:11434");
        assert!(Address::parse(ANTHROPIC).is_ok_and(|a| !a.is_local()));
    }

    #[test]
    fn what_is_wrong_is_said() {
        for (typed, why) in [
            ("", BadAddress::Scheme),
            ("localhost:11434/v1", BadAddress::Scheme),
            ("ftp://box/v1", BadAddress::Scheme),
            ("http://", BadAddress::Malformed),
            ("http://a b/v1", BadAddress::Malformed),
            ("http://localhost:99999", BadAddress::Malformed),
            ("https://x.example/v1?key=1", BadAddress::Malformed),
            ("https://me:pw@x.example/v1", BadAddress::Credentials),
            ("http://x.example/v1", BadAddress::Unencrypted),
            ("http://8.8.8.8/v1", BadAddress::Unencrypted),
        ] {
            assert_eq!(Address::parse(typed), Err(why), "{typed:?}");
        }
    }

    #[test]
    fn only_this_computer_and_its_network_are_local() {
        for host in [
            "localhost",
            "127.0.0.1",
            "[::1]",
            "192.168.1.20:8080",
            "10.0.0.4",
            "[fd00::1]",
            "workstation",
            "workstation.local",
        ] {
            let a = Address::parse(&format!("http://{host}/v1")).expect(host);
            assert!(a.is_local(), "{host}");
        }
        for host in [
            "api.example.com",
            "8.8.8.8",
            "localhost.example.com",
            "172.32.0.1",
        ] {
            let a = Address::parse(&format!("https://{host}/v1")).expect(host);
            assert!(!a.is_local(), "{host}");
        }
    }
}

//! Checking for a newer Tero: when to ask, the one request, reading its
//! answer, and the release page. It sends nothing about you or your
//! hosts, opens only Tero's own release page (built here, never taken
//! from the answer), and never installs anything.
use semver::Version;
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Where the newest release is asked for. Drafts and pre-releases are
/// never the answer here.
pub const LATEST: &str = "https://api.github.com/repos/nafishahmeddev/tero/releases/latest";
/// A release's page, before its version.
const RELEASE_PAGE: &str = "https://github.com/nafishahmeddev/tero/releases/tag/v";
/// How long after start the first quiet check waits.
pub const AFTER_START: Duration = Duration::from_secs(10);
/// How often a quiet check runs.
pub const EVERY: u64 = 24 * 60 * 60;
/// How long a check may take.
pub const TIMEOUT: Duration = Duration::from_secs(10);

/// What is kept between runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateSettings {
    /// Check once a day by itself.
    pub automatic: bool,
    /// When the last check answered (seconds since the epoch).
    pub checked: Option<u64>,
    /// The last answer's tag, so an unchanged one costs nothing.
    pub etag: Option<String>,
    /// The newest version that answer named.
    pub latest: Option<String>,
    /// The version whose news was shown: never shown again.
    pub shown: Option<String>,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self {
            automatic: true,
            checked: None,
            etag: None,
            latest: None,
            shown: None,
        }
    }
}

/// Whether a quiet check is due at `now`.
pub fn due(s: &UpdateSettings, now: u64) -> bool {
    s.automatic && s.checked.is_none_or(|at| now.saturating_sub(at) >= EVERY)
}

/// The version a release tag names: `v0.3.1` or `0.3.1`. A tag that
/// isn't a version, or names a pre-release, names none.
pub fn version_of(tag: &str) -> Option<Version> {
    let v = Version::parse(tag.trim().strip_prefix('v').unwrap_or(tag.trim())).ok()?;
    v.pre.is_empty().then_some(v)
}

/// `found` if it is newer than `running`.
pub fn newer(running: &str, found: &Version) -> Option<Version> {
    let running = Version::parse(running).ok()?;
    (*found > running).then(|| found.clone())
}

/// The release page of `version`, built here.
pub fn release_page(version: &Version) -> String {
    format!("{RELEASE_PAGE}{version}")
}

/// Why a check didn't answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// No connection to GitHub.
    Offline,
    /// GitHub answered with something else, or not in time.
    NoAnswer,
    /// GitHub asked to wait (its limit).
    Wait,
}

impl Failure {
    /// The end of "Couldn't check for updates: …".
    pub fn words(self) -> &'static str {
        match self {
            Failure::Offline => "no network",
            Failure::NoAnswer => "GitHub didn't answer",
            Failure::Wait => "GitHub asked to wait",
        }
    }
}

/// What a check found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The newest release's version; `None` when its tag isn't one.
    pub latest: Option<Version>,
    /// The answer's tag, to send next time.
    pub etag: Option<String>,
}

/// The part of the answer read: everything else is left alone.
#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

/// Read an answer: its status, its tag and its body. `kept` is what the
/// last answer named, for an unchanged one.
pub fn read(
    status: u16,
    etag: Option<String>,
    body: &[u8],
    kept: &UpdateSettings,
) -> Result<Found, Failure> {
    match status {
        200 => {
            let release: Release = serde_json::from_slice(body).map_err(|_| Failure::NoAnswer)?;
            let latest = (!release.draft && !release.prerelease)
                .then(|| version_of(&release.tag_name))
                .flatten();
            Ok(Found { latest, etag })
        }
        304 => Ok(Found {
            latest: kept.latest.as_deref().and_then(version_of),
            etag: kept.etag.clone(),
        }),
        403 | 429 => Err(Failure::Wait),
        _ => Err(Failure::NoAnswer),
    }
}

/// Ask GitHub for the newest release, as Tero `running`.
pub async fn check(running: &str, kept: &UpdateSettings) -> Result<Found, Failure> {
    let ask = fetch(running, kept.etag.as_deref());
    let (status, etag, body) = tokio::time::timeout(TIMEOUT, ask)
        .await
        .map_err(|_| Failure::NoAnswer)??;
    read(status, etag, &body, kept)
}

#[expect(
    deprecated,
    reason = "ring has no post-quantum key exchange; SSH already brings \
              ring, and a second cipher library isn't worth its size"
)]
async fn fetch(
    running: &str,
    etag: Option<&str>,
) -> Result<(u16, Option<String>, Vec<u8>), Failure> {
    use http_body_util::{BodyExt, Empty};
    use hyper::body::Bytes;
    use hyper::header::{ACCEPT, ETAG, IF_NONE_MATCH, USER_AGENT};
    use hyper_util::client::legacy::Client;
    use hyper_util::rt::TokioExecutor;
    let connector = tokio::task::spawn_blocking(|| {
        hyper_rustls::HttpsConnectorBuilder::new()
            .with_provider_and_native_roots(rustls::crypto::ring::default_provider())
            .map(|b| b.https_only().enable_http1().build())
    })
    .await
    .map_err(|_| Failure::NoAnswer)?
    .map_err(|_| Failure::NoAnswer)?;
    let client: Client<_, Empty<Bytes>> = Client::builder(TokioExecutor::new())
        .pool_max_idle_per_host(0)
        .build(connector);
    let mut request = hyper::Request::get(LATEST)
        .header(USER_AGENT, format!("Tero/{running}"))
        .header(ACCEPT, "application/vnd.github+json");
    if let Some(tag) = etag {
        request = request.header(IF_NONE_MATCH, tag);
    }
    let request = request.body(Empty::new()).map_err(|_| Failure::NoAnswer)?;
    let response = client
        .request(request)
        .await
        .map_err(|_| Failure::Offline)?;
    let status = response.status().as_u16();
    let tag = response
        .headers()
        .get(ETAG)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let body = response
        .into_body()
        .collect()
        .await
        .map_err(|_| Failure::NoAnswer)?
        .to_bytes();
    Ok((status, tag, body.to_vec()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Version {
        Version::parse(s).expect("version")
    }

    #[test]
    fn a_quiet_check_is_due_a_day_after_the_last_and_never_when_off() {
        let mut s = UpdateSettings::default();
        assert!(due(&s, 1_000), "never checked");
        s.checked = Some(1_000);
        assert!(!due(&s, 1_000 + EVERY - 1));
        assert!(due(&s, 1_000 + EVERY));
        assert!(!due(&s, 10), "a clock set back waits");
        s.automatic = false;
        assert!(!due(&s, 1_000 + EVERY * 9));
    }

    #[test]
    fn a_tag_names_a_version_only_when_it_reads_as_one() {
        assert_eq!(version_of("v0.3.1"), Some(v("0.3.1")));
        assert_eq!(version_of("0.3.1"), Some(v("0.3.1")));
        for not in ["latest", "v0.3", "release-1", "v0.4.0-beta.1", ""] {
            assert_eq!(version_of(not), None, "{not}");
        }
    }

    #[test]
    fn versions_compare_as_versions() {
        assert_eq!(newer("0.9.9", &v("0.10.0")), Some(v("0.10.0")));
        assert_eq!(newer("0.3.0", &v("0.3.0")), None);
        assert_eq!(newer("0.3.1", &v("0.3.0")), None);
        assert_eq!(newer("0.2.0", &v("1.0.0")), Some(v("1.0.0")));
    }

    #[test]
    fn the_release_page_is_built_from_the_version() {
        assert_eq!(
            release_page(&v("0.3.1")),
            "https://github.com/nafishahmeddev/tero/releases/tag/v0.3.1"
        );
    }

    #[test]
    fn an_answer_is_read_for_its_tag_only() {
        let kept = UpdateSettings::default();
        let body = br#"{"tag_name":"v0.3.1","html_url":"https://example.com/x","draft":false,"prerelease":false}"#;
        let found = read(200, Some("\"abc\"".into()), body, &kept);
        assert_eq!(
            found,
            Ok(Found {
                latest: Some(v("0.3.1")),
                etag: Some("\"abc\"".into())
            })
        );
        let pre = br#"{"tag_name":"v0.4.0","prerelease":true}"#;
        assert_eq!(read(200, None, pre, &kept).map(|f| f.latest), Ok(None));
        let odd = br#"{"tag_name":"nightly"}"#;
        assert_eq!(read(200, None, odd, &kept).map(|f| f.latest), Ok(None));
        assert_eq!(read(200, None, b"<html>", &kept), Err(Failure::NoAnswer));
    }

    #[test]
    fn an_unchanged_answer_keeps_what_the_last_one_named() {
        let kept = UpdateSettings {
            etag: Some("\"abc\"".into()),
            latest: Some("0.3.1".into()),
            ..UpdateSettings::default()
        };
        assert_eq!(
            read(304, None, b"", &kept),
            Ok(Found {
                latest: Some(v("0.3.1")),
                etag: Some("\"abc\"".into())
            })
        );
    }

    #[test]
    fn each_failure_has_its_words() {
        let kept = UpdateSettings::default();
        assert_eq!(read(403, None, b"", &kept), Err(Failure::Wait));
        assert_eq!(read(429, None, b"", &kept), Err(Failure::Wait));
        assert_eq!(read(500, None, b"", &kept), Err(Failure::NoAnswer));
        assert_eq!(Failure::Offline.words(), "no network");
        assert_eq!(Failure::NoAnswer.words(), "GitHub didn't answer");
        assert_eq!(Failure::Wait.words(), "GitHub asked to wait");
    }
}

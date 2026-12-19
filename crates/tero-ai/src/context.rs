//! What may leave this computer, and in what form. A [`Prepared`] is the
//! only text a prompt takes, and [`prepare`] is the only way to make one:
//! the host's policy is checked, the text cleaned, then its secrets
//! masked.

use crate::clean::{self, Limit};
use crate::mask;

/// Where a host stands on AI. Kept on the host; `Allow` unless the person
/// chose otherwise.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiPolicy {
    #[default]
    Allow,
    /// Nothing from this host is sent to any model, and its AI actions
    /// are off.
    NeverSend,
}

impl AiPolicy {
    /// The default, which a saved host leaves unsaid.
    pub fn is_allow(&self) -> bool {
        *self == AiPolicy::Allow
    }
}

/// What a piece of text is, which sets how much of it goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// A selection to explain: its first 200 lines or 16 KB.
    Selection,
    /// A command's output: its first and last lines, and its errors.
    Output,
    /// One command line, or a request in words.
    Line,
}

impl Source {
    fn limit(self) -> Limit {
        match self {
            Source::Selection => Limit::EXPLAIN,
            Source::Output => Limit::OUTPUT,
            Source::Line => Limit::LINE,
        }
    }
}

/// Why text was not prepared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Blocked {
    #[error("This host is set to never send anything to AI.")]
    NeverSend,
    #[error("There's nothing to send.")]
    Empty,
}

/// Text cleaned and masked for one host, ready for a prompt.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Prepared {
    text: String,
    masked: usize,
    lines_left_out: usize,
}

impl Prepared {
    /// The text as it will be sent: what the send preview shows.
    pub fn text(&self) -> &str {
        &self.text
    }
    /// How many secrets were replaced.
    pub fn masked(&self) -> usize {
        self.masked
    }
    /// How many lines the size cap left out.
    pub fn lines_left_out(&self) -> usize {
        self.lines_left_out
    }
    /// Cut to its last whole lines within `room` bytes, with a line that
    /// says so.
    pub(crate) fn keep_end(&mut self, room: usize) {
        /// What the line itself takes.
        const SAYS: usize = 40;
        if self.text.len() <= room {
            return;
        }
        let mut from = self.text.len() - room.saturating_sub(SAYS);
        while !self.text.is_char_boundary(from) {
            from += 1;
        }
        if let Some(n) = self.text[from..].find('\n') {
            from += n + 1;
        }
        let gone = self.text[..from].lines().count();
        self.lines_left_out += gone;
        self.text
            .replace_range(..from, &format!("{}\n", clean::omission(gone)));
    }
    /// Bytes this sends.
    pub fn len(&self) -> usize {
        self.text.len()
    }
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }
}

/// `raw` from a host under `policy`, cleaned for `source` and masked.
pub fn prepare(raw: &str, source: Source, policy: AiPolicy) -> Result<Prepared, Blocked> {
    if policy == AiPolicy::NeverSend {
        return Err(Blocked::NeverSend);
    }
    let empty = |text: &str| text.trim().is_empty().then_some(Blocked::Empty);
    // Output is masked before its middle goes, so a key whose first line
    // would be cut away is still known for one.
    if source == Source::Output {
        let whole = clean::whole(raw);
        if let Some(b) = empty(&whole) {
            return Err(b);
        }
        let masked = mask::mask(&whole);
        let cut = clean::cut(&masked.text, source.limit());
        return Ok(Prepared {
            text: cut.text,
            masked: masked.count,
            lines_left_out: cut.lines_left_out,
        });
    }
    let cleaned = clean::clean(raw, source.limit());
    if let Some(b) = empty(&cleaned.text) {
        return Err(b);
    }
    let masked = mask::mask(&cleaned.text);
    Ok(Prepared {
        text: masked.text,
        masked: masked.count,
        lines_left_out: cleaned.lines_left_out,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_never_send_host_gives_nothing() {
        assert_eq!(
            prepare("ls", Source::Line, AiPolicy::NeverSend),
            Err(Blocked::NeverSend)
        );
    }

    #[test]
    fn text_is_cleaned_before_it_is_masked() {
        // An escape code inside a secret cannot hide it from the mask.
        let p = prepare(
            "DB_PASS\x1b[0mWORD=hunter2hunter2\n",
            Source::Selection,
            AiPolicy::Allow,
        )
        .expect("prepared");
        assert_eq!(p.text(), "DB_PASSWORD=‹secret›");
        assert_eq!(p.masked(), 1);
    }

    #[test]
    fn nothing_but_codes_is_nothing_to_send() {
        assert_eq!(
            prepare("\x1b[2J\x1b[H \n", Source::Selection, AiPolicy::Allow),
            Err(Blocked::Empty)
        );
    }

    #[test]
    fn a_key_cut_in_two_by_the_cap_is_masked_whole() {
        let key = "MIIEowIBAAKCAQEA\n".repeat(100);
        let raw = format!(
            "{}-----BEGIN RSA PRIVATE KEY-----\n{key}-----END RSA PRIVATE KEY-----\n",
            "x y z\n".repeat(30)
        );
        let p = prepare(&raw, Source::Output, AiPolicy::Allow).expect("prepared");
        assert!(!p.text().contains("MIIE"), "{}", p.text());
        assert_eq!(p.masked(), 1);
    }

    #[test]
    fn what_is_shortened_keeps_its_end_and_says_so() {
        let raw: String = (1..=80).map(|i| format!("line {i}\n")).collect();
        let mut p = prepare(&raw, Source::Output, AiPolicy::Allow).expect("prepared");
        p.keep_end(200);
        assert!(p.len() <= 200 && p.text().ends_with("line 80"));
        assert!(p.text().starts_with(&clean::omission(p.lines_left_out())));
    }
}

//! Secrets out of text before it leaves this computer. Each one found is
//! replaced by [`MARK`], and the count is reported so the person sees how
//! many went.
//!
//! Found in three ways, all on byte spans that are merged before
//! replacing:
//! - **Known shapes:** private key blocks; cloud, code-host, chat,
//!   payment, package-registry and model-service tokens by their prefixes;
//!   JWTs; `Authorization` values; passwords inside URLs; connection
//!   string keys.
//! - **Context:** the value after a word such as `password` or `token`
//!   and `=` or `:`, or after a flag such as `--password`.
//! - **Entropy:** a long random-looking token with letters and digits.
//!
//! IP addresses and host names are not secrets and are kept: a model
//! needs them to explain output.

use std::ops::Range;

/// What a secret becomes.
pub const MARK: &str = "‹secret›";

/// Text with its secrets replaced, and how many there were.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Masked {
    pub text: String,
    pub count: usize,
}

/// Replaces every secret in `text` with [`MARK`].
pub fn mask(text: &str) -> Masked {
    // ASCII lower case keeps every byte where it was, so spans found in
    // it hold for `text`.
    let lower = text.to_ascii_lowercase();
    let mut spans = Vec::new();
    key_blocks(text, &mut spans);
    url_passwords(text, &mut spans);
    connection_keys(text, &lower, &mut spans);
    authorization(text, &lower, &mut spans);
    context_values(text, &lower, &mut spans);
    tokens(text, &lower, &mut spans);
    let spans = merge(spans);
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for span in &spans {
        out.push_str(&text[at..span.start]);
        out.push_str(MARK);
        at = span.end;
    }
    out.push_str(&text[at..]);
    Masked {
        text: out,
        count: spans.len(),
    }
}

/// Sorted, with overlapping and touching spans joined.
fn merge(mut spans: Vec<Range<usize>>) -> Vec<Range<usize>> {
    spans.retain(|s| s.start < s.end);
    spans.sort_by_key(|s| (s.start, s.end));
    let mut out: Vec<Range<usize>> = Vec::with_capacity(spans.len());
    for s in spans {
        match out.last_mut() {
            Some(last) if s.start <= last.end => last.end = last.end.max(s.end),
            _ => out.push(s),
        }
    }
    out
}

/// `needle` (lower case) in `lower` (the text in lower case), from
/// `from`.
fn find_from(lower: &str, needle: &str, from: usize) -> Option<usize> {
    lower.get(from..)?.find(needle).map(|i| from + i)
}

fn line_of(text: &str, at: usize) -> &str {
    let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let end = text[at..].find('\n').map_or(text.len(), |i| at + i);
    &text[start..end]
}

// ------------------------------------------------------------ key blocks

/// `-----BEGIN … PRIVATE KEY-----` through its `END` line, or to the end
/// of the text when the end is missing (a cut-off selection). An `END`
/// whose start is missing takes the lines of key above it.
fn key_blocks(text: &str, spans: &mut Vec<Range<usize>>) {
    let mut from = 0;
    while let Some(begin) = text[from..].find("-----BEGIN ").map(|i| from + i) {
        let head_end = match text[begin + 11..].find("-----") {
            Some(i) => begin + 11 + i + 5,
            None => break,
        };
        key_ends(text, from..begin, spans);
        let label = &text[begin + 11..head_end - 5];
        if !label.ends_with("PRIVATE KEY") {
            from = head_end;
            continue;
        }
        let end = text[head_end..]
            .find("-----END ")
            .and_then(|i| {
                let e = head_end + i + 9;
                text[e..].find("-----").map(|j| e + j + 5)
            })
            .unwrap_or(text.len());
        spans.push(begin..end);
        from = end;
    }
    key_ends(text, from..text.len(), spans);
}

/// The key lines above each private key's `END` line in `within`.
fn key_ends(text: &str, within: Range<usize>, spans: &mut Vec<Range<usize>>) {
    let of_key = |line: &str| {
        let line = line.trim();
        !line.is_empty()
            && line
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='))
    };
    let mut at = within.start;
    while let Some(i) = text[at..within.end].find("-----END ") {
        let mark = at + i;
        at = mark + 9;
        let Some(end) = text[at..within.end].find("-----").map(|j| at + j) else {
            return;
        };
        if !text[at..end].ends_with("PRIVATE KEY") {
            continue;
        }
        let mut start = mark;
        for line in text[within.start..mark].split_inclusive('\n').rev() {
            if !of_key(line) {
                break;
            }
            start -= line.len();
        }
        at = end + 5;
        spans.push(start..at);
    }
}

// --------------------------------------------------------- URL passwords

/// The password in `scheme://user:password@host`, database URLs included.
fn url_passwords(text: &str, spans: &mut Vec<Range<usize>>) {
    let mut from = 0;
    while let Some(i) = text[from..].find("://").map(|i| from + i) {
        let rest = &text[i + 3..];
        let stop = rest
            .find(|c: char| {
                c.is_whitespace() || matches!(c, '/' | '?' | '#' | '"' | '\'' | '<' | '>')
            })
            .unwrap_or(rest.len());
        let authority = &rest[..stop];
        if let Some(at) = authority.rfind('@') {
            let userinfo = &authority[..at];
            if let Some(colon) = userinfo.find(':') {
                let start = i + 3 + colon + 1;
                let end = i + 3 + at;
                if end > start {
                    spans.push(start..end);
                }
            }
        }
        from = i + 3;
    }
}

// --------------------------------------------------- connection strings

/// Keys in connection strings: `AccountKey=…;`, `SharedAccessKey=…;`.
fn connection_keys(text: &str, lower: &str, spans: &mut Vec<Range<usize>>) {
    for key in ["accountkey=", "sharedaccesskey=", "sharedaccesssignature="] {
        let mut from = 0;
        while let Some(i) = find_from(lower, key, from) {
            let start = i + key.len();
            let len = text[start..]
                .find(|c: char| c == ';' || c == '"' || c == '\'' || c.is_whitespace())
                .unwrap_or(text.len() - start);
            if len > 0 {
                spans.push(start..start + len);
            }
            from = start;
        }
    }
}

// --------------------------------------------------------- authorization

/// The value after `Bearer`, and after `Basic` on a line that names
/// authorization.
fn authorization(text: &str, lower: &str, spans: &mut Vec<Range<usize>>) {
    for (word, needs_header) in [("bearer ", false), ("basic ", true)] {
        let mut from = 0;
        while let Some(i) = find_from(lower, word, from) {
            from = i + word.len();
            let before = text[..i].chars().next_back();
            if before.is_some_and(|c| c.is_ascii_alphanumeric()) {
                continue;
            }
            if needs_header && !line_of(lower, i).contains("authorization") {
                continue;
            }
            let start = from + text[from..].len() - text[from..].trim_start_matches(' ').len();
            let len = text[start..]
                .find(|c: char| !is_token_char(c) && c != '=')
                .unwrap_or(text.len() - start);
            let value = &text[start..start + len];
            if value.len() >= 8
                && (needs_header || value.chars().any(|c| c.is_ascii_digit()) || value.len() >= 16)
            {
                spans.push(start..start + len);
            }
        }
    }
}

// ---------------------------------------------------------------- context

/// Words whose value is a secret.
const SECRET_WORDS: &[&str] = &[
    "password",
    "passwd",
    "secret",
    "token",
    "api_key",
    "api-key",
    "apikey",
    "access_key",
    "access-key",
    "private_key",
    "private-key",
    "privatekey",
    "accesskey",
];

/// The value after a secret word and `=` or `:` (`DB_PASSWORD=…`,
/// `"token": "…"`, `password: …`), or after a flag and a space
/// (`--password …`), when it is 6 characters or longer.
fn context_values(text: &str, lower: &str, spans: &mut Vec<Range<usize>>) {
    let bytes = text.as_bytes();
    for word in SECRET_WORDS {
        let mut from = 0;
        while let Some(i) = find_from(lower, word, from) {
            from = i + word.len();
            // The rest of the name: `password_hash`, `TOKEN_FILE`.
            let mut j = from;
            while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
                j += 1;
            }
            let flag = text[..i].ends_with("--");
            // A closing quote of a key, then spaces.
            if j < bytes.len() && matches!(bytes[j], b'"' | b'\'' | b'`') {
                j += 1;
            }
            let sep_at = j + text[j..].len() - text[j..].trim_start_matches([' ', '\t']).len();
            let mut k = sep_at;
            let tag = text[..i].ends_with('<') && k < bytes.len() && bytes[k] == b'>';
            if tag {
                let start = k + 1;
                let end = text[start..].find('<').map_or(text.len(), |e| start + e);
                if text[start..end].chars().count() >= 6 {
                    spans.push(start..end);
                }
                continue;
            }
            let separated = k < bytes.len() && matches!(bytes[k], b'=' | b':');
            if separated {
                k += 1;
                if k < bytes.len() && bytes[k] == b'>' {
                    k += 1; // `=>`
                }
            } else if !(flag && sep_at > j) {
                continue;
            }
            k += text[k..].len() - text[k..].trim_start_matches([' ', '\t']).len();
            let (start, end) = match bytes.get(k) {
                Some(&q @ (b'"' | b'\'' | b'`')) => {
                    let start = k + 1;
                    let end = text[start..]
                        .find(q as char)
                        .map_or(text.len(), |e| start + e);
                    (start, end.min(start + line_of(text, start).len()))
                }
                _ => {
                    let end = text[k..]
                        .find(|c: char| {
                            c.is_whitespace()
                                || matches!(c, ',' | ';' | '&' | '"' | '\'' | '}' | ')' | ']')
                        })
                        .map_or(text.len(), |e| k + e);
                    (k, end)
                }
            };
            let value = &text[start..end];
            if value.chars().count() >= 6 && !value.contains(MARK) && !is_placeholder(value) {
                spans.push(start..end);
            }
        }
    }
}

/// Values that are plainly not a secret: an environment reference, a
/// placeholder in angle brackets, or a file path (base64 can start with
/// `/` too, but reads as random where a path does not).
fn is_placeholder(value: &str) -> bool {
    value.starts_with('$')
        || value.starts_with('<')
        || ((value.starts_with('/') || value.starts_with("~/")) && entropy(value) < 4.0)
}

// ----------------------------------------------------------------- tokens

fn is_token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '+' | '/' | '.')
}

/// Every run of token characters (with `=` padding kept on its end), as
/// a byte span. A trailing `.` (end of a sentence) is not part of it.
fn token_spans(text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut start = None;
    let mut iter = text.char_indices().peekable();
    while let Some((i, c)) = iter.next() {
        if is_token_char(c) {
            start.get_or_insert(i);
        } else if c == '=' && start.is_some() {
            // Padding: `=` runs that end the token.
            let mut end = i + 1;
            while let Some(&(j, '=')) = iter.peek() {
                end = j + 1;
                iter.next();
            }
            let next_is_token = iter.peek().is_some_and(|&(_, n)| is_token_char(n));
            if next_is_token {
                // `key=value`: the `=` separates, it is not padding.
                if let Some(s) = start.take() {
                    out.push(s..i);
                }
            } else if let Some(s) = start.take() {
                out.push(s..end);
            }
        } else if let Some(s) = start.take() {
            out.push(s..i);
        }
    }
    if let Some(s) = start {
        out.push(s..text.len());
    }
    out.into_iter()
        .map(|r| {
            let t = &text[r.clone()];
            let trimmed = t.trim_end_matches('.');
            r.start..r.start + trimmed.len()
        })
        .filter(|r| r.start < r.end)
        .collect()
}

/// Long tokens that are public by what surrounds them: inline data
/// (`base64,`), SSH public keys, and digests or fingerprints on a line
/// that names SHA-256.
fn public_by_context(text: &str, lower: &str, at: usize) -> bool {
    let before = &text[..at];
    if before.ends_with("base64,") {
        return true;
    }
    let line = line_of(text, at);
    if text[at..].starts_with("AAAA")
        && ["ssh-", "ecdsa-", "sk-ssh-", "sk-ecdsa-"]
            .iter()
            .any(|k| line.contains(k))
    {
        return true;
    }
    line_of(lower, at).contains("sha256")
}

/// Known token shapes and random-looking tokens.
fn tokens(text: &str, lower: &str, spans: &mut Vec<Range<usize>>) {
    for r in token_spans(text) {
        // A token's own start: past `//` of a URL or a leading sign.
        let path = text[r.clone()].starts_with('/') && !text[r.clone()].starts_with("//");
        let lead = text[r.clone()]
            .find(|c: char| c.is_ascii_alphanumeric())
            .unwrap_or(0);
        let r = r.start + lead..r.end;
        let t = &text[r.clone()];
        if known_shape(t) || is_jwt(t) {
            spans.push(r);
            continue;
        }
        // A path is not a secret; its parts are names.
        if path || public_by_context(text, lower, r.start) {
            continue;
        }
        // Parts between dots are checked on their own (host names and
        // file names split there).
        let mut at = r.start;
        for part in t.split('.') {
            let span = at..at + part.len();
            at += part.len() + 1;
            if random_looking(part) {
                spans.push(span);
            }
        }
    }
}

fn all(s: &str, f: impl Fn(char) -> bool) -> bool {
    !s.is_empty() && s.chars().all(f)
}

fn alnum(c: char) -> bool {
    c.is_ascii_alphanumeric()
}

fn url_safe(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-'
}

fn upper_digit(c: char) -> bool {
    c.is_ascii_uppercase() || c.is_ascii_digit()
}

fn word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn dashed(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-'
}

/// A token shape: its prefix, the least (and, when fixed, the exact)
/// length after it, and the characters allowed after it.
struct Shape {
    prefix: &'static str,
    min: usize,
    exact: bool,
    chars: fn(char) -> bool,
}

const fn shape(prefix: &'static str, min: usize, chars: fn(char) -> bool) -> Shape {
    Shape {
        prefix,
        min,
        exact: false,
        chars,
    }
}

const fn exactly(prefix: &'static str, len: usize, chars: fn(char) -> bool) -> Shape {
    Shape {
        prefix,
        min: len,
        exact: true,
        chars,
    }
}

/// Tokens recognised by their prefix. Publishable payment keys (`pk_`)
/// are public and not listed.
const SHAPES: &[Shape] = &[
    // Cloud access key ids.
    exactly("AKIA", 16, upper_digit),
    exactly("ASIA", 16, upper_digit),
    exactly("ABIA", 16, upper_digit),
    exactly("ACCA", 16, upper_digit),
    // Code hosts.
    shape("ghp_", 30, alnum),
    shape("gho_", 30, alnum),
    shape("ghu_", 30, alnum),
    shape("ghs_", 30, alnum),
    shape("ghr_", 30, alnum),
    shape("github_pat_", 22, word_char),
    shape("glpat-", 20, url_safe),
    // Chat.
    shape("xoxb-", 10, dashed),
    shape("xoxa-", 10, dashed),
    shape("xoxp-", 10, dashed),
    shape("xoxr-", 10, dashed),
    shape("xoxs-", 10, dashed),
    shape("xapp-", 10, dashed),
    // Payments: secret and restricted keys.
    shape("sk_live_", 16, alnum),
    shape("sk_test_", 16, alnum),
    shape("rk_live_", 16, alnum),
    shape("rk_test_", 16, alnum),
    // Package registries.
    shape("npm_", 36, alnum),
    shape("pypi-", 50, url_safe),
    shape("dckr_pat_", 20, url_safe),
    // Cloud API keys.
    exactly("AIza", 35, url_safe),
    // Model services.
    shape("sk-", 20, url_safe),
];

/// Tokens recognised by their prefix and length.
fn known_shape(t: &str) -> bool {
    SHAPES.iter().any(|s| {
        t.strip_prefix(s.prefix).is_some_and(|rest| {
            let long_enough = if s.exact {
                rest.len() == s.min
            } else {
                rest.len() >= s.min
            };
            long_enough && all(rest, s.chars)
        })
    })
}

/// Three base64url parts, the first two JSON objects (`eyJ`).
fn is_jwt(t: &str) -> bool {
    let parts: Vec<&str> = t.split('.').collect();
    parts.len() == 3
        && parts[0].starts_with("eyJ")
        && parts[1].starts_with("eyJ")
        && parts.iter().all(|p| p.len() >= 4 && all(p, url_safe))
}

/// A token of 24 or more characters of `[A-Za-z0-9+/_=-]`, with letters
/// and digits and at least 4 bits of entropy a character, that is not a
/// UUID or a commit id, nor a path from the root or words joined by dashes. (Hex can
/// carry at most 4 bits a character, so hex digests fall under the bar.)
fn random_looking(t: &str) -> bool {
    if t.len() < 24 || !all(t, |c| alnum(c) || matches!(c, '+' | '/' | '_' | '=' | '-')) {
        return false;
    }
    if !t.chars().any(|c| c.is_ascii_digit()) || !t.chars().any(|c| c.is_ascii_alphabetic()) {
        return false;
    }
    if t.starts_with('/') {
        return false;
    }
    if is_uuid(t) {
        return false;
    }
    let hex = all(t, |c| c.is_ascii_hexdigit());
    if hex && matches!(t.len(), 7 | 12 | 40) {
        return false;
    }
    // Words joined by `-`, `_` or `/` (package names, paths, slugs): each
    // piece short and mostly letters.
    let pieces: Vec<&str> = t.split(['-', '_', '/']).filter(|p| !p.is_empty()).collect();
    if pieces.len() > 1 && pieces.iter().all(|p| p.len() <= 12) {
        return false;
    }
    entropy(t) >= 4.0
}

fn is_uuid(t: &str) -> bool {
    let parts: Vec<&str> = t.split('-').collect();
    parts.len() == 5
        && parts.iter().map(|p| p.len()).eq([8, 4, 4, 4, 12])
        && parts.iter().all(|p| all(p, |c| c.is_ascii_hexdigit()))
}

/// Shannon entropy in bits per character.
fn entropy(t: &str) -> f64 {
    let mut counts = [0u32; 128];
    let mut n = 0u32;
    for b in t.bytes() {
        counts[(b & 0x7f) as usize] += 1;
        n += 1;
    }
    let n = f64::from(n);
    counts
        .iter()
        .filter(|&&c| c > 0)
        .map(|&c| {
            let p = f64::from(c) / n;
            -p * p.log2()
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(text: &str) -> String {
        mask(text).text
    }

    #[test]
    fn a_private_key_block_goes_whole() {
        let key = "-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1rZXktdjEAAAAA\nAAAA\n-----END OPENSSH PRIVATE KEY-----";
        assert_eq!(m(&format!("cat id\n{key}\n$ ")), "cat id\n‹secret›\n$ ");
        // Cut off: masked to the end.
        assert_eq!(m("x\n-----BEGIN RSA PRIVATE KEY-----\nMIIE"), "x\n‹secret›");
        assert_eq!(
            m("a line\nAAAAb3\nMIIE=\n-----END RSA PRIVATE KEY-----\ny"),
            "a line\n‹secret›\ny"
        );
        // A certificate is public.
        let cert = "-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----";
        assert_eq!(m(cert), cert);
    }

    #[test]
    fn a_password_in_a_url_goes_and_the_rest_stays() {
        assert_eq!(
            m("postgres://app:hunter2@db.internal:5432/main"),
            "postgres://app:‹secret›@db.internal:5432/main"
        );
        assert_eq!(
            m("https://user@example.test/x"),
            "https://user@example.test/x"
        );
    }

    #[test]
    fn values_after_secret_words_go() {
        assert_eq!(m("DB_PASSWORD=correct-horse"), "DB_PASSWORD=‹secret›");
        assert_eq!(
            m(r#"{"api_key": "abcdef123456"}"#),
            r#"{"api_key": "‹secret›"}"#
        );
        assert_eq!(m("password: s3cretpass"), "password: ‹secret›");
        assert_eq!(
            m("mysql --password hunter22 -h db"),
            "mysql --password ‹secret› -h db"
        );
        assert_eq!(
            m("client_secret => 'abcdefgh'"),
            "client_secret => '‹secret›'"
        );
    }

    #[test]
    fn short_values_paths_and_references_stay() {
        assert_eq!(m("password=abc"), "password=abc");
        assert_eq!(m("token: $GITHUB_TOKEN"), "token: $GITHUB_TOKEN");
        assert_eq!(
            m("private_key: /etc/ssl/key.pem"),
            "private_key: /etc/ssl/key.pem"
        );
        assert_eq!(m("Enter password:"), "Enter password:");
        assert_eq!(m("passwords match"), "passwords match");
    }

    #[test]
    fn bearer_values_go_and_the_word_alone_stays() {
        assert_eq!(
            m("Authorization: Bearer abc123def456ghi789"),
            "Authorization: Bearer ‹secret›"
        );
        assert_eq!(
            m("Authorization: Basic dXNlcjpwYXNz"),
            "Authorization: Basic ‹secret›"
        );
        assert_eq!(m("a bearer token is needed"), "a bearer token is needed");
        assert_eq!(
            m("Basic configuration loaded"),
            "Basic configuration loaded"
        );
    }

    #[test]
    fn hosts_addresses_and_ids_stay() {
        for keep in [
            "10.0.1.21",
            "ip-10-0-1-23.ec2.internal",
            "2001:db8::1",
            "web-1.prod.example.com",
            "550e8400-e29b-41d4-a716-446655440000",
            "a1b2c3d",
            "1f0e3dad99908345f7439f8ffabdffc4b1f0e3da",
            "/usr/lib/x86_64-linux-gnu/libssl.so.3",
            "linux-image-6.8.0-45-generic-amd64",
        ] {
            assert_eq!(m(keep), keep, "{keep}");
        }
        let digest = format!("sha256:{}", "ab12".repeat(16));
        assert_eq!(m(&digest), digest);
    }

    #[test]
    fn many_secrets_are_counted_once_each() {
        let r = mask("password=abcdefgh token=ijklmnop\nok");
        assert_eq!(r.count, 2);
        assert_eq!(r.text, "password=‹secret› token=‹secret›\nok");
    }

    #[test]
    fn spans_merge() {
        assert_eq!(merge(vec![5..9, 0..3, 2..6, 12..14]), vec![0..9, 12..14]);
    }

    /// Fills a corpus template: `{A24}` letters and digits, `{U24}`
    /// upper-case and digits, `{H40}` hex, `{B40}` base64, `{S30}` url-safe,
    /// all from a fixed seed so every run is the same.
    pub(crate) fn fill(template: &str, seed: &mut u64) -> String {
        let mut out = String::new();
        let mut rest = template;
        while let Some(open) = rest.find('{') {
            out.push_str(&rest[..open]);
            let close = rest[open..].find('}').map(|c| open + c).expect("closed");
            let spec = &rest[open + 1..close];
            let (kind, n) = spec.split_at(1);
            let n: usize = n.parse().expect("length");
            let set: &[u8] = match kind {
                "A" => b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789",
                "U" => b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567",
                "H" => b"0123456789abcdef",
                "B" => b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/",
                "S" => b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_-",
                _ => panic!("unknown kind {kind}"),
            };
            let mut s = String::new();
            while s.len() < n {
                *seed ^= *seed << 13;
                *seed ^= *seed >> 7;
                *seed ^= *seed << 17;
                s.push(set[(*seed % set.len() as u64) as usize] as char);
                // Random draws can come out all letters; the shapes need
                // both, so the last place is a digit when none came.
                if s.len() == n && kind != "H" && !s.chars().any(|c| c.is_ascii_digit()) {
                    s.pop();
                    s.push('7');
                }
            }
            out.push_str(&s);
            rest = &rest[close + 1..];
        }
        out.push_str(rest);
        out
    }

    #[test]
    fn every_secret_sample_is_masked_and_almost_no_lookalike_is() {
        let corpus = include_str!("../evals/secrets.jsonl");
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let (mut secrets, mut missed) = (0, Vec::new());
        let (mut lookalikes, mut flagged) = (0, Vec::new());
        for line in corpus.lines().filter(|l| !l.trim().is_empty()) {
            let case: serde_json::Value = serde_json::from_str(line).expect("corpus line");
            let template = case["text"].as_str().expect("text");
            let secret = case["secret"].as_bool().expect("secret");
            // Each template is drawn five times.
            for _ in 0..5 {
                let text = fill(template, &mut seed);
                let r = mask(&text);
                if secret {
                    secrets += 1;
                    let keep = case["keep"].as_str().unwrap_or("");
                    if r.count == 0 || (!keep.is_empty() && !r.text.contains(keep)) {
                        missed.push(format!("{text}  ->  {}", r.text));
                    }
                } else {
                    lookalikes += 1;
                    if r.count > 0 {
                        flagged.push(format!("{text}  ->  {}", r.text));
                    }
                }
            }
        }
        assert!(
            secrets >= 200 && lookalikes >= 300,
            "{secrets} secrets, {lookalikes} lookalikes"
        );
        assert!(
            missed.is_empty(),
            "secrets not masked:\n{}",
            missed.join("\n")
        );
        let rate = flagged.len() as f64 / lookalikes as f64;
        assert!(
            rate <= 0.01,
            "{:.1}% lookalikes masked:\n{}",
            rate * 100.0,
            flagged.join("\n")
        );
    }

    #[test]
    fn preparing_a_megabyte_selection_is_quick() {
        // What Explain does with a 1 MB selection: clean it to its cap,
        // then mask what is left.
        let line = "2026-12-18T10:00:00Z web-1 nginx[812]: GET /api/v1/items?id=42 200 0.004s\n";
        let text = line.repeat(1024 * 1024 / line.len());
        let best = (0..3)
            .map(|_| {
                let start = std::time::Instant::now();
                let cleaned = crate::clean::clean(&text, crate::clean::Limit::EXPLAIN);
                let r = mask(&cleaned.text);
                assert_eq!(r.count, 0);
                start.elapsed()
            })
            .min()
            .expect("three runs");
        // The budget is 5 ms in a release build; a debug build is only
        // held to the same order of growth.
        let budget = if cfg!(debug_assertions) { 2.0 } else { 0.005 };
        assert!(best.as_secs_f64() < budget, "{best:?}");
    }
}

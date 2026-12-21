//! Links in a terminal's text: OSC 8 links a program set, web
//! addresses, and paths. [`Terminal::link_at`](crate::Terminal::link_at)
//! finds the one under a cell; what opens it, and how, is the app's.

/// Where a link goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// An address with its scheme, as written or as a program set it.
    Url(String),
    /// An absolute path, on the side the session runs on.
    Path(String),
}

/// A link under the pointer: where it sits and where it goes. A long one
/// runs on over the rows its line wraps onto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// Its first cell, and the cell after its last, as (line, column).
    pub start: (i32, usize),
    pub end: (i32, usize),
    pub target: Target,
    /// A program set it (OSC 8): its text may differ from its target.
    pub set: bool,
}

impl Link {
    /// Whether the cell at `column` of `line` is part of it.
    pub fn covers(&self, line: i32, column: usize) -> bool {
        (self.start..self.end).contains(&(line, column))
    }
}

/// What text alone shows at a column, before paths are resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Found {
    Url(String),
    /// A path as written: absolute, or relative to the shell's folder.
    Path(String),
}

/// Characters that end a written address.
fn ends_url(c: char) -> bool {
    c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>' | '`')
}

/// Characters a written path is made of.
fn in_path(c: char) -> bool {
    c.is_alphanumeric()
        || matches!(
            c,
            '.' | '_' | '-' | '/' | '~' | '+' | '@' | '%' | '=' | ',' | ':' | '#'
        )
}

/// Punctuation that closes a sentence, not an address or path.
const TRAILING: &[char] = &['.', ',', ';', ':', '!', '?'];

/// `text[start..end]` without trailing punctuation and without closing
/// brackets that have no opening one inside it.
fn trimmed(text: &[char], start: usize, mut end: usize) -> usize {
    loop {
        let Some(&last) = text[start..end].last() else {
            return end;
        };
        let open = match last {
            ')' => Some('('),
            ']' => Some('['),
            '}' => Some('{'),
            _ => None,
        };
        let unopened = open.is_some_and(|o| {
            let inside = &text[start..end];
            inside.iter().filter(|c| **c == o).count()
                < inside.iter().filter(|c| **c == last).count()
        });
        if TRAILING.contains(&last) || unopened {
            end -= 1;
        } else {
            return end;
        }
    }
}

/// The web address or path that `text` shows at `col`, with its span.
pub(crate) fn find(text: &[char], col: usize) -> Option<(usize, usize, Found)> {
    if col >= text.len() {
        return None;
    }
    // Web addresses first: they hold slashes too.
    for scheme in ["https://", "http://"] {
        let s: Vec<char> = scheme.chars().collect();
        let mut i = 0;
        while i + s.len() <= text.len() {
            if text[i..].starts_with(&s) {
                let raw = text[i..]
                    .iter()
                    .position(|c| ends_url(*c))
                    .map_or(text.len(), |n| i + n);
                let end = trimmed(text, i, raw);
                if end > i + s.len() && (i..end).contains(&col) {
                    return Some((i, end, Found::Url(text[i..end].iter().collect())));
                }
                i = raw.max(i + 1);
            } else {
                i += 1;
            }
        }
    }
    if !in_path(text[col]) {
        return None;
    }
    let start = text[..col]
        .iter()
        .rposition(|c| !in_path(*c))
        .map_or(0, |n| n + 1);
    let raw = text[col..]
        .iter()
        .position(|c| !in_path(*c))
        .map_or(text.len(), |n| col + n);
    let end = trimmed(text, start, raw);
    let word: String = text[start..end].iter().collect();
    let path = word.contains('/') && !word.contains("://") && !word.starts_with('~') && word != "/";
    (path && (start..end).contains(&col)).then_some((start, end, Found::Path(word)))
}

/// `path` made absolute against `folder`, with `.` and `..` worked out;
/// `None` for a relative path when the folder isn't known.
pub(crate) fn resolved(path: &str, folder: Option<&str>) -> Option<String> {
    let whole = if path.starts_with('/') {
        path.to_owned()
    } else {
        format!("{}/{path}", folder?.trim_end_matches('/'))
    };
    let mut parts: Vec<&str> = Vec::new();
    for p in whole.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    Some(format!("/{}", parts.join("/")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(line: &str, col: usize) -> Option<Found> {
        let text: Vec<char> = line.chars().collect();
        find(&text, col).map(|(_, _, f)| f)
    }

    fn url(s: &str) -> Option<Found> {
        Some(Found::Url(s.into()))
    }

    fn path(s: &str) -> Option<Found> {
        Some(Found::Path(s.into()))
    }

    #[test]
    fn a_web_address_ends_at_a_space_without_trailing_punctuation() {
        let line = "See https://example.com/docs?a=1. Then go.";
        assert_eq!(at(line, 10), url("https://example.com/docs?a=1"));
        assert_eq!(at(line, 1), None);
        assert_eq!(at(line, 36), None);
    }

    #[test]
    fn a_closing_bracket_ends_it_only_when_it_has_no_opening_one() {
        assert_eq!(
            at("(see http://a.io/x)", 6),
            url("http://a.io/x"),
            "the sentence's bracket"
        );
        assert_eq!(
            at("http://wiki.org/Rust_(language) ok", 3),
            url("http://wiki.org/Rust_(language)")
        );
    }

    #[test]
    fn paths_absolute_and_relative_but_not_bare_words() {
        let line = "open /var/log/syslog, then src/main.rs: or README";
        assert_eq!(at(line, 8), path("/var/log/syslog"));
        assert_eq!(at(line, 29), path("src/main.rs"));
        assert_eq!(at(line, 46), None);
        assert_eq!(at("cd ~/app", 5), None, "home isn't known");
        assert_eq!(at("a / b", 2), None);
    }

    #[test]
    fn relative_paths_resolve_only_against_a_known_folder() {
        assert_eq!(
            resolved("../etc/./hosts", Some("/home/deploy/")),
            Some("/home/etc/hosts".into())
        );
        assert_eq!(resolved("/var//log", None), Some("/var/log".into()));
        assert_eq!(resolved("src/a.rs", None), None);
    }
}

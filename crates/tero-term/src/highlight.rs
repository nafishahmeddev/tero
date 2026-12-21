//! Words recoloured in a terminal's text: whole words, any case, a word
//! may hold spaces. Each has one of the scheme's sixteen colours. Never
//! inside full-screen programs (the view checks that).

/// The words, ready to match.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Highlights {
    /// Each word in lower case, as characters, with its colour's place
    /// among the scheme's sixteen; longest first, so "connection
    /// refused" wins over "refused".
    words: Vec<(Vec<char>, usize)>,
}

/// One character in lower case, for matching (a character whose lower
/// case is several keeps its first).
fn folded(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

/// Whether `c` is part of a word, so a match can't start or end beside it.
fn wordish(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl Highlights {
    /// `words` with their colours (0 to 15).
    pub fn new<'a>(words: impl IntoIterator<Item = (&'a str, usize)>) -> Self {
        let mut words: Vec<(Vec<char>, usize)> = words
            .into_iter()
            .map(|(w, colour)| (w.trim().chars().map(folded).collect::<Vec<_>>(), colour))
            .filter(|(w, _)| !w.is_empty())
            .collect();
        words.sort_by_key(|(w, _)| std::cmp::Reverse(w.len()));
        Self { words }
    }

    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// The colour each character of `line` takes, if any.
    pub fn colours(&self, line: &[char]) -> Vec<Option<usize>> {
        let mut out = vec![None; line.len()];
        if self.words.is_empty() {
            return out;
        }
        let low: Vec<char> = line.iter().copied().map(folded).collect();
        let mut i = 0;
        while i < low.len() {
            let starts = i == 0 || !wordish(low[i - 1]);
            let found = starts
                .then(|| {
                    self.words.iter().find(|(w, _)| {
                        low[i..].starts_with(w) && low.get(i + w.len()).is_none_or(|c| !wordish(*c))
                    })
                })
                .flatten();
            match found {
                Some((w, colour)) => {
                    out[i..i + w.len()].fill(Some(*colour));
                    i += w.len();
                }
                None => i += 1,
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(h: &Highlights, line: &str) -> String {
        let chars: Vec<char> = line.chars().collect();
        h.colours(&chars)
            .iter()
            .zip(&chars)
            .map(|(c, ch)| {
                if c.is_some() {
                    ch.to_ascii_uppercase()
                } else {
                    '.'
                }
            })
            .collect()
    }

    #[test]
    fn whole_words_match_in_any_case() {
        let h = Highlights::new([("error", 1)]);
        assert_eq!(shown(&h, "Error: errors ERROR"), "ERROR.........ERROR");
    }

    #[test]
    fn a_word_beside_letters_or_underscores_is_not_matched() {
        let h = Highlights::new([("error", 1)]);
        assert_eq!(
            shown(&h, "my_error terror error."),
            "................ERROR."
        );
    }

    #[test]
    fn the_longest_word_wins_and_spaces_count() {
        let h = Highlights::new([("refused", 1), ("connection refused", 3)]);
        let chars: Vec<char> = "ssh: Connection refused".chars().collect();
        let c = h.colours(&chars);
        assert_eq!(c[5], Some(3));
        assert_eq!(c[22], Some(3));
        assert_eq!(c[4], None);
    }

    #[test]
    fn no_words_colour_nothing() {
        let h = Highlights::new([("  ", 1)]);
        assert!(h.is_empty());
        assert_eq!(shown(&h, "error"), ".....");
    }
}

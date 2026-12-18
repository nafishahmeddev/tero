//! How strong a safe's password is. Reasons in docs/research/onboarding.md:
//! length counts, composition rules do not, and a few well-known
//! passwords and patterns are weak at any length.

/// The least a safe's password may be, in characters.
pub const MIN_LEN: usize = 12;
/// From here a password reads "Good".
pub const GOOD_LEN: usize = 15;
/// From here, "Strong".
pub const STRONG_LEN: usize = 20;

/// Words that make a password easy to guess whatever is added around
/// them (digits, symbols, letter case).
const COMMON: &[&str] = &[
    "password",
    "passw0rd",
    "qwerty",
    "qwertyuiop",
    "letmein",
    "welcome",
    "iloveyou",
    "admin",
    "administrator",
    "trustno1",
    "football",
    "baseball",
    "dragon",
    "monkey",
    "sunshine",
    "princess",
    "starwars",
    "whatever",
    "changeme",
    "secret",
    "master",
    "shadow",
    "superman",
    "computer",
    "internet",
    "tero",
    "personal",
    "abc",
    "test",
];

/// Keyboard rows and counting, for runs like "qwertyui" or "12345678".
const RUNS: &[&str] = &[
    "1234567890",
    "abcdefghijklmnopqrstuvwxyz",
    "qwertyuiop",
    "asdfghjkl",
    "zxcvbnm",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strength {
    /// Nothing typed yet.
    Empty,
    /// Under [`MIN_LEN`]; `missing` more characters are needed.
    TooShort {
        missing: usize,
    },
    /// Long enough, but a well-known password or a pattern.
    Weak,
    /// [`MIN_LEN`] to [`GOOD_LEN`] − 1.
    Fair,
    /// [`GOOD_LEN`] to [`STRONG_LEN`] − 1.
    Good,
    Strong,
}

impl Strength {
    pub fn of(password: &str) -> Self {
        let len = password.chars().count();
        if len == 0 {
            return Self::Empty;
        }
        if len < MIN_LEN {
            return Self::TooShort {
                missing: MIN_LEN - len,
            };
        }
        if guessable(password) {
            return Self::Weak;
        }
        match len {
            l if l >= STRONG_LEN => Self::Strong,
            l if l >= GOOD_LEN => Self::Good,
            _ => Self::Fair,
        }
    }

    /// Whether a safe may be sealed with it.
    pub fn acceptable(self) -> bool {
        matches!(self, Self::Fair | Self::Good | Self::Strong)
    }
}

/// A well-known word with only digits and symbols around it, a few
/// characters repeated, one short piece over and over, or mostly a run
/// along the keyboard or the alphabet.
fn guessable(password: &str) -> bool {
    let lower = password.to_lowercase();
    let core: String = lower
        .trim_matches(|c: char| !c.is_alphabetic())
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    if core.is_empty() || COMMON.contains(&core.as_str()) {
        return true;
    }
    let chars: Vec<char> = lower.chars().collect();
    let mut distinct = chars.clone();
    distinct.sort_unstable();
    distinct.dedup();
    if distinct.len() < 5 {
        return true;
    }
    if (1..=chars.len() / 2)
        .filter(|k| chars.len().is_multiple_of(*k))
        .any(|k| chars.chunks(k).all(|c| c == &chars[..k]))
    {
        return true;
    }
    let steps = chars.windows(2).filter(|w| in_run(w[0], w[1])).count();
    steps * 4 >= (chars.len() - 1) * 3
}

/// `b` follows or precedes `a` in a keyboard row or in counting.
fn in_run(a: char, b: char) -> bool {
    RUNS.iter().any(|run| {
        let r: Vec<char> = run.chars().collect();
        r.windows(2)
            .any(|w| (w[0] == a && w[1] == b) || (w[0] == b && w[1] == a))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn length_sets_the_level() {
        assert_eq!(Strength::of(""), Strength::Empty);
        assert_eq!(Strength::of("harbour9"), Strength::TooShort { missing: 4 });
        assert_eq!(Strength::of("harbourlight"), Strength::Fair);
        assert_eq!(Strength::of("harbour lights"), Strength::Fair);
        assert_eq!(Strength::of("quiet harbour 9"), Strength::Good);
        assert_eq!(Strength::of("quiet harbour lights 42"), Strength::Strong);
    }

    #[test]
    fn characters_not_bytes_are_counted() {
        assert_eq!(
            Strength::of("ñandú ñandú"),
            Strength::TooShort { missing: 1 }
        );
    }

    #[test]
    fn no_composition_rule_applies() {
        // All lower case, no digit, no symbol: long enough is fine.
        assert!(Strength::of("violet tram umbrella").acceptable());
    }

    #[test]
    fn well_known_words_and_patterns_are_weak_at_any_length() {
        for p in [
            "password1234",
            "Password!2024",
            "Qwertyuiop123",
            "aaaaaaaaaaaaaaaa",
            "abababababababab",
            "abcabcabcabcabc",
            "123456789012",
            "qwertyuiopasdf",
            "abcdefghijklmnop",
            "1234567890!!!!",
        ] {
            assert_eq!(Strength::of(p), Strength::Weak, "{p}");
            assert!(!Strength::of(p).acceptable(), "{p}");
        }
    }

    #[test]
    fn only_fair_and_up_may_seal_a_safe() {
        assert!(!Strength::Empty.acceptable());
        assert!(!Strength::TooShort { missing: 1 }.acceptable());
        assert!(!Strength::Weak.acceptable());
        assert!(Strength::Fair.acceptable());
        assert!(Strength::Good.acceptable());
        assert!(Strength::Strong.acceptable());
    }
}

//! Enough colour to read a short piece of code by: comments, strings,
//! numbers, options, keys and the words a language keeps for itself. It
//! reads one line at a time and knows no grammar; what it doesn't know
//! stays plain.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tint {
    Plain,
    Comment,
    Text,
    Number,
    Keyword,
    /// `-x`, `--long`.
    Option,
    /// A command at the start of a line, or a key before its value.
    Name,
    Added,
    Removed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Family {
    Shell,
    /// Keys and values: YAML, TOML, INI, JSON, a service's unit file.
    Data,
    Code,
    Diff,
    Plain,
}

fn family(language: &str) -> Family {
    match language {
        "" | "text" | "txt" | "plaintext" | "output" | "log" => Family::Plain,
        "diff" | "patch" => Family::Diff,
        "yaml" | "yml" | "toml" | "ini" | "json" | "conf" | "systemd" | "env" | "properties" => {
            Family::Data
        }
        l if is_shell(l) => Family::Shell,
        _ => Family::Code,
    }
}

/// Whether a block in `language` holds commands for a prompt.
fn is_shell(language: &str) -> bool {
    matches!(
        language,
        "sh" | "bash" | "zsh" | "fish" | "shell" | "console" | "shell-session"
    )
}

const SHELL: &[&str] = &[
    "if", "then", "else", "elif", "fi", "for", "in", "do", "done", "while", "case", "esac",
    "function", "export", "local", "return", "exit", "sudo",
];
const CODE: &[&str] = &[
    "and",
    "as",
    "async",
    "await",
    "break",
    "class",
    "const",
    "continue",
    "def",
    "elif",
    "else",
    "enum",
    "except",
    "false",
    "finally",
    "fn",
    "for",
    "from",
    "func",
    "function",
    "if",
    "impl",
    "import",
    "in",
    "interface",
    "let",
    "match",
    "mod",
    "mut",
    "new",
    "nil",
    "none",
    "not",
    "null",
    "or",
    "pub",
    "return",
    "self",
    "static",
    "struct",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "type",
    "use",
    "var",
    "void",
    "where",
    "while",
    "with",
    "yield",
    "select",
    "insert",
    "update",
    "delete",
    "create",
    "table",
    "join",
    "order",
    "group",
    "by",
    "limit",
    "None",
    "True",
    "False",
    "SELECT",
    "FROM",
    "WHERE",
    "AND",
    "OR",
    "JOIN",
    "ON",
    "ORDER",
    "GROUP",
    "BY",
    "LIMIT",
    "INSERT",
    "INTO",
    "VALUES",
    "UPDATE",
    "SET",
    "DELETE",
    "CREATE",
    "TABLE",
    "AS",
    "NOT",
    "NULL",
];

/// `line` cut into pieces with a tint each; together they are the line.
pub fn line<'a>(language: &str, line: &'a str) -> Vec<(&'a str, Tint)> {
    let family = family(language);
    match family {
        Family::Plain => return vec![(line, Tint::Plain)],
        Family::Diff => {
            let tint = match line.as_bytes().first() {
                Some(b'+') => Tint::Added,
                Some(b'-') => Tint::Removed,
                Some(b'@') => Tint::Name,
                _ => Tint::Plain,
            };
            return vec![(line, tint)];
        }
        Family::Shell | Family::Data | Family::Code => {}
    }
    let mut out: Vec<(&str, Tint)> = vec![];
    let mut push = |piece: &'a str, tint| {
        if !piece.is_empty() {
            out.push((piece, tint));
        }
    };
    // Whether the next word is a command: a line's first, or after a pipe.
    let mut command = family == Family::Shell;
    let mut before = ' ';
    let mut at = 0;
    while at < line.len() {
        let rest = &line[at..];
        let c = rest.chars().next().unwrap_or(' ');
        let hash = c == '#' && before.is_whitespace() && line_comments_with_hash(language);
        if hash || (family == Family::Code && rest.starts_with("//")) {
            push(rest, Tint::Comment);
            break;
        }
        let word = |c: char| c.is_alphanumeric() || "_-./~$@%+".contains(c);
        let (len, tint) = if c == '"' || (c == '\'' && !before.is_alphanumeric()) {
            let end = closing(rest, c);
            let key = family == Family::Data && rest[end..].trim_start().starts_with(':');
            (end, if key { Tint::Name } else { Tint::Text })
        } else if word(c) {
            let end = rest.find(|c| !word(c)).unwrap_or(rest.len());
            let w = &rest[..end];
            let key = family == Family::Data
                && rest[end..].trim_start().starts_with([':', '='])
                && line[..at].trim_matches([' ', '-']).is_empty();
            let tint = if key {
                Tint::Name
            } else if family == Family::Shell && w.starts_with('-') {
                Tint::Option
            } else if family == Family::Shell && SHELL.contains(&w) {
                Tint::Keyword
            } else if command {
                Tint::Name
            } else if family != Family::Shell && CODE.contains(&w) {
                Tint::Keyword
            } else if w.chars().all(|c| c.is_ascii_digit() || c == '.')
                && w.contains(|c: char| c.is_ascii_digit())
            {
                Tint::Number
            } else {
                Tint::Plain
            };
            // After `sudo` the command is still to come.
            command = command && tint == Tint::Keyword;
            (end, tint)
        } else {
            command |= family == Family::Shell && "|;&(".contains(c);
            (c.len_utf8(), Tint::Plain)
        };
        push(&rest[..len], tint);
        before = rest[..len].chars().last().unwrap_or(' ');
        at += len;
    }
    out
}

fn line_comments_with_hash(language: &str) -> bool {
    !matches!(
        language,
        "rust"
            | "rs"
            | "c"
            | "cpp"
            | "go"
            | "java"
            | "js"
            | "javascript"
            | "ts"
            | "typescript"
            | "json"
            | "sql"
            | "css"
            | "html"
            | "swift"
    )
}

/// Where the string `rest` starts with ends, past its closing quote.
fn closing(rest: &str, quote: char) -> usize {
    let mut escaped = false;
    for (i, c) in rest.char_indices().skip(1) {
        if escaped {
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if c == quote {
            return i + 1;
        }
    }
    rest.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tint_of(language: &str, text: &str, piece: &str) -> Tint {
        line(language, text)
            .into_iter()
            .find(|(p, _)| *p == piece)
            .unwrap_or_else(|| panic!("{piece:?} in {:?}", line(language, text)))
            .1
    }

    #[test]
    fn the_pieces_are_the_line() {
        for (l, t) in [
            ("bash", "sudo du -sh \"/var/a b\"/* | sort -h # über"),
            ("yaml", "  - name: 'web' # x"),
            ("rust", "let n = 42; // it's"),
            ("json", "{\"a\": [1, \"b\\\"c\"]}"),
            ("", "Permission denied"),
            ("bash", "echo \"open"),
        ] {
            let whole: String = line(l, t).iter().map(|(p, _)| *p).collect();
            assert_eq!(whole, t);
        }
    }

    #[test]
    fn a_shell_line_reads_by_its_parts() {
        let l = "sudo journalctl -u nginx --since \"1 hour ago\" | tail -n 20 # recent";
        assert_eq!(tint_of("bash", l, "sudo"), Tint::Keyword);
        assert_eq!(tint_of("bash", l, "journalctl"), Tint::Name);
        assert_eq!(tint_of("bash", l, "--since"), Tint::Option);
        assert_eq!(tint_of("bash", l, "\"1 hour ago\""), Tint::Text);
        assert_eq!(tint_of("bash", l, "tail"), Tint::Name);
        assert_eq!(tint_of("bash", l, "20"), Tint::Number);
        assert_eq!(tint_of("bash", l, "# recent"), Tint::Comment);
        assert_eq!(tint_of("bash", l, "nginx"), Tint::Plain);
    }

    #[test]
    fn keys_comments_and_changes() {
        assert_eq!(tint_of("yaml", "restart: always", "restart"), Tint::Name);
        assert_eq!(tint_of("json", "\"port\": 80", "\"port\""), Tint::Name);
        assert_eq!(tint_of("rust", "pub fn x() {} // y", "// y"), Tint::Comment);
        assert_eq!(tint_of("rust", "#[test]", "#"), Tint::Plain);
        assert_eq!(line("diff", "+ a"), [("+ a", Tint::Added)]);
    }
}

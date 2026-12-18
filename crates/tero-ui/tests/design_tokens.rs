//! The design system's rule, checked: components, styles and screens take
//! every size, gap, radius and colour from `tero_ui::tokens` or the theme.
//! A literal 0 or 1 is allowed (nothing, a hairline); anything larger must
//! be a named token. Colours are written only in the theme, the OS marks'
//! brand table and the scheme tables.
use std::path::{Path, PathBuf};

/// Methods whose argument is a size.
const SIZED: [&str; 8] = [
    "padding",
    "spacing",
    "size",
    "width",
    "height",
    "max_width",
    "max_height",
    "rounded",
];

/// Folders checked, from the workspace's `crates/`.
const CHECKED: [&str; 4] = [
    "tero-ui/src/components",
    "tero-ui/src/style",
    "tero-app/src/screen",
    "tero-app/src/app",
];

/// Files allowed to write colours: the palettes themselves.
const COLOUR_TABLES: [&str; 3] = ["theme/", "os_mark.rs", "schemes.rs"];

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let p = entry.path();
        if p.is_dir() {
            files(&p, out);
        } else if p.extension().is_some_and(|e| e == "rs") {
            out.push(p);
        }
    }
}

/// The code of a file without its tests and comments.
fn code(src: &str) -> Vec<(usize, &str)> {
    let end = src.find("#[cfg(test)]").unwrap_or(src.len());
    src[..end]
        .lines()
        .enumerate()
        .map(|(i, l)| (i + 1, l.split("//").next().unwrap_or("")))
        .collect()
}

/// A literal number of 2 or more passed straight to `.name(`.
fn literal_size(line: &str) -> Option<&'static str> {
    for name in SIZED {
        let pat = format!("{name}(");
        let mut rest = line;
        while let Some(at) = rest.find(&pat) {
            let before = rest[..at].chars().last();
            let arg = &rest[at + pat.len()..];
            rest = arg;
            // `.width(` or `::rounded(`, not `max_width(` matched as `width(`.
            if !matches!(before, Some('.') | Some(':')) {
                continue;
            }
            let num: String = arg
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect();
            let closes = arg[num.len()..].trim_start().starts_with(')');
            if !num.is_empty() && closes && num.parse::<f32>().is_ok_and(|n| n >= 2.0) {
                return Some(name);
            }
        }
    }
    None
}

#[test]
fn screens_and_components_use_tokens_not_literals() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut found = Vec::new();
    for dir in CHECKED {
        let mut list = Vec::new();
        files(&crates.join(dir), &mut list);
        for f in list {
            let src = std::fs::read_to_string(&f).unwrap();
            let name = f.display().to_string();
            let colours_ok = COLOUR_TABLES.iter().any(|t| name.contains(t));
            for (n, line) in code(&src) {
                if let Some(m) = literal_size(line) {
                    found.push(format!("{name}:{n}: literal in .{m}(): {}", line.trim()));
                }
                if !colours_ok
                    && ["Color::from_rgb", "Color::from_rgba", "rgb(0x"]
                        .iter()
                        .any(|c| line.contains(c))
                {
                    found.push(format!("{name}:{n}: literal colour: {}", line.trim()));
                }
            }
        }
    }
    assert!(found.is_empty(), "use tokens:\n{}", found.join("\n"));
}

#[test]
fn the_check_catches_what_it_should() {
    assert_eq!(literal_size("x.padding(12)"), Some("padding"));
    assert_eq!(literal_size("border::rounded(8.0)"), Some("rounded"));
    assert_eq!(literal_size("x.width(1)"), None);
    assert_eq!(literal_size("x.padding(0)"), None);
    assert_eq!(literal_size("x.spacing(tokens::space::MD)"), None);
    assert_eq!(literal_size("x.size(12.0 * scale)"), None);
}

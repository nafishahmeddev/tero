//! The app draws only with the design system: every size, gap and colour
//! comes from `tero_ui::tokens` or the theme, text sizes come from
//! `typography`, and surfaces (cards, wells, modals) from components.
//! This test reads the app's own source and fails on anything drawn by
//! hand, naming the file and line.
#![cfg(test)]

use std::path::{Path, PathBuf};

/// Files that are not view code: the screenshot script places windows
/// and pointers by number, and tests measure.
const SKIP: [&str; 3] = ["shot.rs", "input_tests.rs", "design_lint.rs"];

/// Calls that set a size, a gap or a corner.
const SIZED: [&str; 11] = [
    ".padding(",
    ".spacing(",
    ".width(",
    ".height(",
    ".size(",
    ".radius(",
    ".max_width(",
    ".max_height(",
    ".vertical_spacing(",
    "Length::Fixed(",
    "Padding::new(",
];

/// Surfaces only components may draw.
const SURFACES: [&str; 5] = [
    "Box_::Card",
    "Box_::Sunken",
    "Box_::ListCard",
    "Box_::Modal",
    "Box_::Raised",
];

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            sources(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") && !SKIP.iter().any(|s| p.ends_with(s)) {
            out.push(p);
        }
    }
}

/// The text after `call` starts with a number other than zero.
fn literal_after(line: &str, call: &str) -> bool {
    line.match_indices(call).any(|(i, _)| {
        let rest = line[i + call.len()..]
            .trim_start()
            .trim_start_matches('[')
            .trim_start();
        let num: String = rest
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        !num.is_empty() && num.parse::<f32>().is_ok_and(|n| n != 0.0)
    })
}

/// Everything wrong on one line of view code.
fn faults(line: &str) -> Vec<String> {
    let code = line.split("//").next().unwrap_or("");
    let mut out = Vec::new();
    for call in SIZED {
        if literal_after(code, call) {
            out.push(format!("a number in {call}…): use a token"));
        }
    }
    if code.contains("Color::from_rgb") || code.contains("Color {") || code.contains("color!(") {
        out.push("a colour by hand: use the theme".into());
    }
    if code.contains(".size(tokens::text::") {
        out.push("a text size set in a view: use a typography style".into());
    }
    // A menu opens where its control or the pointer is, which only the
    // control knows; a point made up in a view puts it in a corner.
    if code.contains("Menu(") && code.contains("Point::ORIGIN") {
        out.push("a menu opened at a made-up point: let the control give it".into());
    }
    for s in SURFACES {
        if code.contains(s) {
            out.push(format!("{s} drawn in a view: use its component"));
        }
    }
    out
}

#[test]
fn the_app_draws_only_with_the_design_system() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&root, &mut files);
    assert!(files.len() > 20, "found the sources");
    let mut found = Vec::new();
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap_or_default();
        // Tests below the code measure; only the code above is drawing.
        let code = text.split("#[cfg(test)]\nmod tests").next().unwrap_or("");
        for (n, line) in code.lines().enumerate() {
            for fault in faults(line) {
                let at = f.strip_prefix(&root).unwrap_or(&f).display();
                found.push(format!("{at}:{}: {fault}", n + 1));
            }
        }
    }
    assert!(found.is_empty(), "drawn by hand:\n{}", found.join("\n"));
}

#[test]
fn the_check_catches_what_it_looks_for() {
    assert!(!faults("container(x).padding(12.0)").is_empty());
    assert!(!faults(".spacing([8, tokens::space::SM])").is_empty());
    assert!(!faults("Length::Fixed(240.0)").is_empty());
    assert!(!faults("text(s).size(tokens::text::SMALL)").is_empty());
    assert!(!faults(".class(Box_::Card)").is_empty());
    assert!(!faults(".on_press(Message::Menu(iced::Point::ORIGIN))").is_empty());
    assert!(faults(".padding([tokens::space::XS, 0.0])").is_empty());
    assert!(faults(".padding(0)").is_empty());
    assert!(faults("// .padding(12.0) in a comment").is_empty());
}

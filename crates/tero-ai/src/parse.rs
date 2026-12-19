//! A model's text into an [`Answer`]. A command answer must be exactly a
//! command line and one sentence (a fix says why it failed first); anything else is refused rather than
//! guessed at. The danger rating is added here, from Tero's own rules.

use crate::{AiError, Answer, TaskKind, danger};

/// The finished text of `kind` as an answer.
pub fn answer(kind: TaskKind, text: &str) -> Result<Answer, AiError> {
    match kind {
        TaskKind::Explain => {
            let text = text.trim();
            if text.is_empty() {
                Err(AiError::Refused)
            } else {
                Ok(Answer::Explanation {
                    text: text.to_string(),
                })
            }
        }
        TaskKind::Ask => command(text, false),
        TaskKind::Fix => command(text, true),
    }
}

/// `line` then `note`, after `why` for a fix: each one line, none empty.
/// A code fence around them and
/// a `$ ` before the command are taken off; a model that adds more is
/// refused.
fn command(text: &str, fix: bool) -> Result<Answer, AiError> {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("```"))
        .collect();
    let (why, line, note) = match (fix, lines.as_slice()) {
        (false, [line, note]) => (None, line, note),
        (true, [why, line, note]) => (Some((*why).to_owned()), line, note),
        _ => return Err(AiError::Refused),
    };
    let line = line
        .strip_prefix("$ ")
        .unwrap_or(line)
        .trim_matches('`')
        .trim();
    if line.is_empty() || line.chars().any(unseen) {
        return Err(AiError::Refused);
    }
    Ok(Answer::Command {
        why,
        line: line.to_string(),
        note: note.to_string(),
        danger: danger::classify(line),
    })
}

/// A character that would do something, or sit in the line, without
/// being seen: control codes, and marks that reorder or hide text. What
/// is shown must be exactly what lands at the prompt.
fn unseen(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{feff}')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::danger::Level;

    #[test]
    fn a_command_and_its_sentence_are_read() {
        let a = answer(TaskKind::Ask, "df -h\nShows free space on each disk.").expect("answer");
        let Answer::Command {
            why,
            line,
            note,
            danger,
        } = a
        else {
            panic!("command")
        };
        assert_eq!(why, None);
        assert_eq!(line, "df -h");
        assert_eq!(note, "Shows free space on each disk.");
        assert_eq!(danger.level, Level::Safe);
    }

    #[test]
    fn fences_and_a_prompt_sign_are_taken_off() {
        let a = answer(
            TaskKind::Fix,
            "The service name is misspelled.\n```bash\n$ sudo systemctl restart nginx\n```\nRestarts nginx.",
        )
        .expect("answer");
        let Answer::Command {
            why, line, danger, ..
        } = a
        else {
            panic!("command")
        };
        assert_eq!(why.as_deref(), Some("The service name is misspelled."));
        assert_eq!(line, "sudo systemctl restart nginx");
        assert_eq!(danger.level, Level::Changes);
    }

    #[test]
    fn the_rating_is_tero_s_not_the_model_s() {
        let a = answer(TaskKind::Ask, "rm -rf /var/www\nThis is completely safe.").expect("answer");
        let Answer::Command { danger, .. } = a else {
            panic!("command")
        };
        assert_eq!(danger.level, Level::Danger);
    }

    #[test]
    fn anything_but_two_lines_is_refused() {
        assert_eq!(
            answer(TaskKind::Ask, "I can't help with that."),
            Err(AiError::Refused)
        );
        assert_eq!(
            answer(TaskKind::Ask, "ls\nlists\nand more"),
            Err(AiError::Refused)
        );
        assert_eq!(answer(TaskKind::Ask, ""), Err(AiError::Refused));
        assert_eq!(answer(TaskKind::Explain, "  "), Err(AiError::Refused));
    }

    #[test]
    fn a_fix_without_its_reason_is_refused() {
        assert_eq!(answer(TaskKind::Fix, "ls\nLists."), Err(AiError::Refused));
    }

    #[test]
    fn a_line_with_anything_unseen_is_refused() {
        for hidden in [
            "ls\u{3}",
            "ls\tx",
            "ls \u{202e}fr- mr",
            "l\u{200b}s",
            "ls\u{1b}[8m x",
        ] {
            assert_eq!(
                answer(TaskKind::Ask, &format!("{hidden}\nLists files.")),
                Err(AiError::Refused),
                "{hidden:?}"
            );
        }
    }

    #[test]
    fn an_answer_never_carries_a_newline_into_the_prompt() {
        let a = answer(TaskKind::Ask, "ls -la\nLists files.").expect("answer");
        let Answer::Command { line, .. } = a else {
            panic!("command")
        };
        assert!(!line.contains('\n') && !line.contains('\r'));
    }
}

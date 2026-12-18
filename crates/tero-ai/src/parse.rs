//! A model's text into an [`Answer`]. A command answer must be exactly a
//! command line and one sentence; anything else is refused rather than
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
        TaskKind::Fix | TaskKind::Ask => command(text),
    }
}

/// `line` then `note`: two non-empty lines. A code fence around them and
/// a `$ ` before the command are taken off; a model that adds more is
/// refused.
fn command(text: &str) -> Result<Answer, AiError> {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("```"))
        .collect();
    let [line, note] = lines.as_slice() else {
        return Err(AiError::Refused);
    };
    let line = line
        .strip_prefix("$ ")
        .unwrap_or(line)
        .trim_matches('`')
        .trim();
    if line.is_empty() || line.contains('\u{1b}') {
        return Err(AiError::Refused);
    }
    Ok(Answer::Command {
        line: line.to_string(),
        note: note.to_string(),
        danger: danger::classify(line),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::danger::Level;

    #[test]
    fn a_command_and_its_sentence_are_read() {
        let a = answer(TaskKind::Ask, "df -h\nShows free space on each disk.").expect("answer");
        let Answer::Command { line, note, danger } = a else {
            panic!("command")
        };
        assert_eq!(line, "df -h");
        assert_eq!(note, "Shows free space on each disk.");
        assert_eq!(danger.level, Level::Safe);
    }

    #[test]
    fn fences_and_a_prompt_sign_are_taken_off() {
        let a = answer(
            TaskKind::Fix,
            "```bash\n$ sudo systemctl restart nginx\n```\nRestarts nginx.",
        )
        .expect("answer");
        let Answer::Command { line, danger, .. } = a else {
            panic!("command")
        };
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
    fn an_answer_never_carries_a_newline_into_the_prompt() {
        let a = answer(TaskKind::Ask, "ls -la\nLists files.").expect("answer");
        let Answer::Command { line, .. } = a else {
            panic!("command")
        };
        assert!(!line.contains('\n') && !line.contains('\r'));
    }
}

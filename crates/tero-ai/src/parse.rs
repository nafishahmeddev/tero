//! A model's text into an [`Answer`]: its words, and the first command
//! it wrote as a one-line block of shell. Anything else it wrote in a
//! block, a second command too, stays in the words, to be read and
//! copied but never run: one step at a time. The danger rating is added
//! here, from Tero's own rules.

use crate::danger::{self, reason};
use crate::{AiError, Answer, Command};

/// The finished text as an answer, to a question that named the hosts
/// `named`.
pub fn answer(text: &str, named: &[String]) -> Result<Answer, AiError> {
    let (words, step) = split(text);
    let command = step.map(|b| Command {
        danger: danger::classify(&b.line),
        host: b.host.and_then(|h| {
            let same = |n: &&String| n.eq_ignore_ascii_case(&h);
            named.iter().find(same).cloned()
        }),
        line: b.line,
    });
    if words.is_empty() && command.is_none() {
        return Err(AiError::Refused);
    }
    Ok(Answer {
        text: words,
        command,
    })
}

/// The words of an answer that is still arriving: a command shows when
/// it is whole and rated, so one on its way is left out.
pub fn so_far(text: &str) -> String {
    split(text).0
}

#[derive(PartialEq)]
struct Runnable {
    line: String,
    host: Option<String>,
}

/// `text` without its first runnable block, and that.
fn split(text: &str) -> (String, Option<Runnable>) {
    let (mut words, mut step) = (String::new(), None);
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        let Some((fence, info)) = opening(line) else {
            words.push_str(line);
            words.push('\n');
            continue;
        };
        // Its language is still being typed.
        if lines.peek().is_none() && !text.ends_with('\n') {
            break;
        }
        let mut body = Vec::new();
        let mut closed = None;
        for l in lines.by_ref() {
            if l.trim_start().starts_with(&fence) && l.trim().chars().all(|c| fence.contains(c)) {
                closed = Some(l);
                break;
            }
            body.push(l);
        }
        match command(info, &body) {
            Some(c) if closed.is_some() && step.as_ref().is_none_or(|s| *s == c) => {
                step = Some(c);
            }
            // Not known yet whether it is one.
            _ if closed.is_none() && (shell(info) || info.is_empty()) => {}
            _ => {
                for l in std::iter::once(line).chain(body).chain(closed) {
                    words.push_str(l);
                    words.push('\n');
                }
            }
        }
    }
    // A block taken out leaves the blank lines around it.
    while words.contains("\n\n\n") {
        words = words.replace("\n\n\n", "\n\n");
    }
    (words.trim().to_owned(), step)
}

/// A line that opens a block: the fence that closes it, and what is said
/// after it.
fn opening(line: &str) -> Option<(String, &str)> {
    let l = line.trim_start();
    let mark = l.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let n = l.chars().take_while(|c| *c == mark).count();
    let info = l[n..].trim();
    (n >= 3 && !info.contains('`')).then(|| (mark.to_string().repeat(n), info))
}

fn shell(info: &str) -> bool {
    let language = info.split_whitespace().next().unwrap_or_default();
    ["sh", "bash", "zsh", "fish", "shell", "console"]
        .iter()
        .any(|s| language.eq_ignore_ascii_case(s))
}

/// A block that is one command: one line of shell with nothing unseen in
/// it. A block with no language is one only if it starts with a command
/// Tero knows.
fn command(info: &str, body: &[&str]) -> Option<Runnable> {
    let mut lines = body
        .iter()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    let line = lines.next()?;
    if lines.next().is_some() {
        return None;
    }
    let line = line.strip_prefix("$ ").unwrap_or(line).trim();
    let unfinished = line.ends_with('\\') || line.contains("<<");
    if line.is_empty() || unfinished || line.chars().any(unseen) {
        return None;
    }
    let known = || danger::classify(line).reason != Some(reason::UNKNOWN);
    (shell(info) || (info.is_empty() && known())).then(|| Runnable {
        line: line.to_owned(),
        host: info.split_whitespace().nth(1).map(str::to_owned),
    })
}

/// A character that would do something, or sit in the line, without
/// being seen: control codes, and marks that reorder or hide text. What
/// is shown must be exactly what is run.
fn unseen(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{feff}')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::danger::Level;

    fn read(text: &str) -> Answer {
        answer(text, &["api-2".to_owned()]).expect("answer")
    }

    fn rated(a: &Answer) -> Level {
        a.command.as_ref().expect("a command").danger.level
    }

    fn lines(a: &Answer) -> Vec<&str> {
        a.command.iter().map(|c| c.line.as_str()).collect()
    }

    #[test]
    fn the_first_command_is_the_step_and_the_rest_are_for_reading() {
        let a = read(
            "The name is misspelled.\n\n```bash\n$ sudo systemctl restart nginx\n```\n\nThen look:\n\n```sh\nsystemctl status nginx\n```\n",
        );
        assert_eq!(
            a.text,
            "The name is misspelled.\n\nThen look:\n\n```sh\nsystemctl status nginx\n```"
        );
        assert_eq!(lines(&a), ["sudo systemctl restart nginx"]);
        assert_eq!(rated(&a), Level::Changes);
    }

    #[test]
    fn words_alone_are_an_answer_and_nothing_is_not() {
        assert_eq!(read("It is fine.").text, "It is fine.");
        assert!(read("```sh\nls\n```").text.is_empty());
        assert_eq!(answer(" \n", &[]), Err(AiError::Refused));
    }

    #[test]
    fn the_rating_is_tero_s_not_the_model_s() {
        let a = read("This is completely safe.\n```sh\nrm -rf /var/www\n```");
        assert_eq!(rated(&a), Level::Danger);
    }

    #[test]
    fn several_lines_or_another_language_are_for_reading() {
        for block in [
            "```sh\ncd /srv\nrm -rf build\n```",
            "```sh\ncat <<EOF > x\n```",
            "```sh\nls \\\n```",
            "```json\n{ \"a\": 1 }\n```",
            "```\nactive (running)\n```",
            "```text\nls\n```",
        ] {
            let a = read(block);
            assert!(a.command.is_none(), "{block}");
            assert_eq!(a.text, block);
        }
        // Without its language, a command Tero knows is still one; and a
        // remark over it is not a line of it.
        assert_eq!(lines(&read("```\ndf -h\n```")), ["df -h"]);
        assert_eq!(lines(&read("```sh\n# space\ndf -h\n```")), ["df -h"]);
    }

    #[test]
    fn a_line_with_anything_unseen_can_never_be_run() {
        for hidden in [
            "ls\u{3}",
            "ls\tx",
            "ls \u{202e}fr- mr",
            "l\u{200b}s",
            "ls\u{1b}[8m x",
            "ls\rrm x",
        ] {
            let a = read(&format!("Look:\n```sh\n{hidden}\n```"));
            assert!(a.command.is_none(), "{hidden:?}");
        }
    }

    #[test]
    fn a_command_goes_to_another_host_only_if_the_question_named_it() {
        let host = |text| read(text).command.expect("a command").host;
        assert_eq!(host("```sh API-2\nuptime\n```").as_deref(), Some("api-2"));
        assert_eq!(host("```sh db-9\nuptime -p\n```"), None);
    }

    #[test]
    fn a_command_on_its_way_waits_and_the_words_around_it_never_jump() {
        let whole =
            "Restart it.\n\n```sh\nsudo reboot\n```\n\nIt takes a minute.\n\n```json\n{}\n```";
        let mut before = String::new();
        for (i, _) in whole.char_indices() {
            let now = so_far(&whole[..i]);
            assert!(!now.contains("reboot"), "{now:?}");
            let settled = before.trim_end_matches('`').trim_end();
            assert!(now.starts_with(settled), "{before:?} then {now:?}");
            before = now;
        }
    }

    #[test]
    fn the_same_command_twice_is_offered_once() {
        assert_eq!(lines(&read("```sh\nls\n```\nor\n```sh\nls\n```")), ["ls"]);
    }
}

//! What can be told from the screen alone, for a shell that doesn't say
//! where its commands begin and end: whether a line is a prompt, and
//! whether what a command printed is an error. Where it can't tell, it
//! says nothing: a missed hint costs little, a wrong one is worse.

/// What prompts end with. `>` is not here: databases and language shells
/// end with it, and a command for the shell is wrong there.
pub(crate) const ENDS: [char; 6] = ['$', '#', '%', '❯', '➜', 'λ'];

/// Whether `line`, up to the cursor, is a prompt with nothing typed.
pub(crate) fn is_prompt(line: &str) -> bool {
    let text = line.trim_end();
    // "45%" is progress, not a prompt.
    let counts = text
        .strip_suffix('%')
        .is_some_and(|t| t.ends_with(|c: char| c.is_ascii_digit()));
    line.len() - text.len() <= 1 && text.ends_with(ENDS) && !text.ends_with("##") && !counts
}

/// `line` as its prompt and the command typed at it.
pub(crate) fn typed(line: &str) -> Option<(&str, &str)> {
    let (at, end) = line
        .char_indices()
        .find(|(i, c)| ENDS.contains(c) && line[i + c.len_utf8()..].starts_with(' '))?;
    let from = at + end.len_utf8() + 1;
    let command = line[from..].trim();
    (!command.is_empty()).then_some((&line[..from], command))
}

/// Whether `line`, up to the cursor, looks like a running command asking
/// something: it ends in `?`, `:`, `]`, `)` or `>` (one space after may
/// follow), or it speaks of a password, a passphrase or "(y/n)".
pub(crate) fn asks(line: &str) -> bool {
    let text = line.strip_suffix(' ').unwrap_or(line);
    if text.trim().is_empty() || text.ends_with(' ') {
        return false;
    }
    let lower = text.to_lowercase();
    text.ends_with(['?', ':', ']', ')', '>'])
        || ["password", "passphrase", "(y/n)"]
            .iter()
            .any(|w| lower.contains(w))
}

/// Programs that print text others wrote: an error in it is not theirs.
const SHOW_OTHERS: [&str; 18] = [
    "awk",
    "bat",
    "cat",
    "diff",
    "dmesg",
    "echo",
    "git",
    "grep",
    "head",
    "history",
    "journalctl",
    "less",
    "man",
    "more",
    "printf",
    "sed",
    "tail",
    "zcat",
];

/// An error, as shells and common tools word it, and what to call it.
/// All lower case.
const ERRORS: [(&str, &str); 16] = [
    ("command not found", "Command not found"),
    (": not found", "Not found"),
    (".service not found", "Service not found"),
    ("could not be found", "Not found"),
    ("unknown command", "Unknown command"),
    ("permission denied", "Permission denied"),
    ("operation not permitted", "Not permitted"),
    ("no such file or directory", "No such file or folder"),
    ("could not resolve host", "Host not found"),
    ("name or service not known", "Host not found"),
    ("connection refused", "Connection refused"),
    ("connection timed out", "Timed out"),
    ("no space left on device", "Disk full"),
    ("address already in use", "Address in use"),
    ("traceback (most recent call last)", "Python error"),
    ("segmentation fault", "Crashed"),
];

/// How many of the last lines an error is looked for in.
const LOOKED_AT: usize = 12;

/// What went wrong, if the end of `output` says so in words known here.
pub(crate) fn error(command: &str, output: &str) -> Option<&'static str> {
    let program = command
        .split_whitespace()
        .find(|w| *w != "sudo" && !w.contains('='))?;
    let program = program.rsplit('/').next().unwrap_or(program);
    let shows_logs = command.split_whitespace().any(|w| w == "logs");
    if SHOW_OTHERS.contains(&program) || shows_logs {
        return None;
    }
    let lines: Vec<String> = output
        .lines()
        .rev()
        .filter(|l| !l.trim().is_empty())
        .take(LOOKED_AT)
        .map(str::to_lowercase)
        .collect();
    ERRORS
        .iter()
        .find(|(text, _)| lines.iter().any(|l| l.contains(text)))
        .map(|(_, says)| *says)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompts_are_known_by_how_they_end() {
        for p in [
            "deploy@api:~/app$ ",
            "root@db:/# ",
            "host% ",
            "~/app ❯ ",
            "$ ",
            "#",
        ] {
            assert!(is_prompt(p), "{p:?}");
        }
        for not in [
            "",
            "mysql> ",
            ">>> ",
            "Password: ",
            "100%  done",
            "45%",
            "## ",
            "a$ ls",
            "$  ",
        ] {
            assert!(!is_prompt(not), "{not:?}");
        }
    }

    #[test]
    fn a_typed_line_is_its_prompt_and_command() {
        assert_eq!(
            typed("deploy@api:~$ echo $HOME # x"),
            Some(("deploy@api:~$ ", "echo $HOME # x"))
        );
        assert_eq!(typed("deploy@api:~$ "), None);
        assert_eq!(typed("Continue? [y/N] y"), None);
    }

    #[test]
    fn errors_are_found_in_the_words_tools_use() {
        for (command, output, says) in [
            (
                "ngnix -t",
                "bash: ngnix: command not found",
                "Command not found",
            ),
            ("foo", "sh: 1: foo: not found", "Not found"),
            (
                "sudo systemctl restart ngnix",
                "Failed to restart ngnix.service: Unit ngnix.service not found.",
                "Service not found",
            ),
            (
                "cd /root",
                "-bash: cd: /root: Permission denied",
                "Permission denied",
            ),
            (
                "ls x",
                "ls: cannot access 'x': No such file or directory",
                "No such file or folder",
            ),
            (
                "curl http://a.b",
                "curl: (6) Could not resolve host: a.b",
                "Host not found",
            ),
            (
                "python3 x.py",
                "Traceback (most recent call last):\n  File \"x.py\"\nKeyError: 'a'",
                "Python error",
            ),
            (
                "sudo LANG=C /usr/bin/ls x",
                "ls: x: No such file or directory",
                "No such file or folder",
            ),
        ] {
            assert_eq!(error(command, output), Some(says), "{command}");
        }
    }

    #[test]
    fn what_only_shows_others_errors_did_not_fail() {
        let log = "12:04 ERROR connection refused";
        for command in [
            "cat app.log",
            "tail -n 5 app.log",
            "sudo journalctl -u nginx",
            "grep refused app.log",
            "docker logs api",
            "kubectl logs api-0",
        ] {
            assert_eq!(error(command, log), None, "{command}");
        }
        assert_eq!(error("ls", "a.txt\nb.txt"), None);
        // An error far above a long, fine end is history.
        let long = format!("permission denied\n{}", "ok\n".repeat(40));
        assert_eq!(error("make", &long), None);
    }
}

#[cfg(test)]
mod asks_tests {
    use super::asks;

    #[test]
    fn a_line_that_asks_ends_as_a_question_does() {
        for line in [
            "Do you want to continue? [Y/n] ",
            "Overwrite config.yml?",
            "Username: ",
            "Pick a number [1-3]",
            "Proceed (yes/no)",
            "mysql> ",
        ] {
            assert!(asks(line), "{line:?}");
        }
    }

    #[test]
    fn a_line_that_speaks_of_a_secret_asks() {
        assert!(asks("[sudo] Password for deploy"));
        assert!(asks(
            "Enter passphrase for key '/home/deploy/.ssh/id_ed25519'"
        ));
        assert!(asks("Delete everything (y/N)"));
    }

    #[test]
    fn output_that_goes_on_does_not_ask() {
        for line in [
            "",
            "   ",
            "Downloading 45%",
            "Building crate tero",
            "ends in two spaces:  ",
            "12:01 GET /health 200",
        ] {
            assert!(!asks(line), "{line:?}");
        }
    }
}

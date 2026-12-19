//! Starting a shell so that it reports its commands: where each prompt
//! and command begins, how it ended, and the folder (OSC 133 and OSC 7
//! marks). The scripts in `shell/` are handed over as the shell starts,
//! for that session only; nothing is written on a server. A shell they
//! don't know starts as it always does.
const START: &str = include_str!("../shell/start.sh");
const BASH: &str = include_str!("../shell/tero.bash");
const FISH: &str = include_str!("../shell/tero.fish");

#[cfg(unix)]
pub(crate) use own::{here, zsh_dir};

/// What the script prints before anything else.
pub(crate) const RUNS: &[u8] = b"\x1b]133;T\x07";

/// `text` as one word of a shell command.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// What a server is asked to run in place of its login shell.
pub(crate) fn on_server() -> String {
    let [start, bash, fish] = [START, BASH, FISH].map(quoted);
    format!("exec /bin/sh -c {start} tero {bash} {fish}")
}

/// A shell Tero starts on this computer. Where its terminal is not a
/// Unix one, none of these shells is started.
#[cfg(unix)]
mod own {
    use super::{BASH, FISH};
    use std::collections::HashMap;

    const ZSH: &str = include_str!("../shell/zsh/.zshenv");

    /// Reads its script through a pipe, so there is no file.
    const BASH_WITH_RC: &str = r#"exec "$0" --rcfile <(printf %s "$TERO_RC") -i"#;

    /// A shell on this computer: its arguments, and what is added to its
    /// environment. `zsh_dir` holds [`ZSH`]; without it zsh starts plainly.
    pub(crate) fn here(
        shell: &str,
        zsh_dir: Option<&std::path::Path>,
    ) -> (Vec<String>, HashMap<String, String>) {
        let args = |a: &[&str]| a.iter().map(|s| (*s).to_owned()).collect();
        let mut env = HashMap::new();
        match (shell.rsplit('/').next(), zsh_dir) {
            (Some("bash"), _) => {
                env.insert("TERO_LOGIN".to_owned(), "1".to_owned());
                env.insert("TERO_RC".to_owned(), BASH.to_owned());
                (args(&["-c", BASH_WITH_RC, shell]), env)
            }
            (Some("fish"), _) => (args(&["-l", "-i", "-C", FISH]), env),
            (Some("zsh"), Some(dir)) => {
                if let Ok(own) = std::env::var("ZDOTDIR") {
                    env.insert("TERO_ZDOTDIR".to_owned(), own);
                }
                env.insert("ZDOTDIR".to_owned(), dir.to_string_lossy().into_owned());
                (args(&["-l"]), env)
            }
            _ => (args(&["-l"]), env),
        }
    }

    /// Puts zsh's script in Tero's own folder, the one place zsh can be
    /// pointed at.
    pub(crate) fn zsh_dir(tero: &std::path::Path) -> std::io::Result<std::path::PathBuf> {
        let dir = tero.join("shell").join("zsh");
        let file = dir.join(".zshenv");
        if std::fs::read(&file).ok().as_deref() != Some(ZSH.as_bytes()) {
            std::fs::create_dir_all(&dir)?;
            std::fs::write(file, ZSH)?;
        }
        Ok(dir)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_script_is_one_word_whatever_is_in_it() {
        assert_eq!(quoted("it's $HOME"), r"'it'\''s $HOME'");
        // The whole command, read back by a shell.
        let words = on_server().replacen("exec /bin/sh -c", "printf '%s\\001'", 1);
        let out = std::process::Command::new("/bin/sh")
            .args(["-c", &words])
            .output()
            .expect("sh");
        let text = String::from_utf8(out.stdout).expect("text");
        let got: Vec<&str> = text.split_terminator('\u{1}').collect();
        assert_eq!(got, [START, "tero", BASH, FISH]);
    }

    #[test]
    fn an_unknown_shell_starts_as_ever() {
        let (args, env) = here("/bin/ksh", None);
        assert_eq!(args, ["-l"]);
        assert!(env.is_empty());
        let (args, env) = here("/bin/zsh", None);
        assert_eq!(args, ["-l"]);
        assert!(env.is_empty());
    }
}

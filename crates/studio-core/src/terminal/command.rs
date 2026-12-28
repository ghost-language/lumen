//! What is started in a terminal, from how somebody writes it.

use std::path::Path;

/// The shells that read what somebody has set up for their logins when they are told to.
const SHELLS: [&str; 8] = ["bash", "zsh", "fish", "sh", "ksh", "tcsh", "nu", "pwsh"];

/// The program and its arguments. What has a space in it is in quotes, and a backslash is only a
/// letter, as it is in the paths of Windows.
pub fn command(words: &str) -> Vec<String> {
    let words = words.trim();
    // A path with spaces in it can be written as it is.
    let mut parts = if Path::new(words).is_file() { vec![words.to_owned()] } else { split(words) };
    // An app on a Mac isn't started from a shell, so nobody has set anything up yet. Every terminal
    // there starts a login for that reason.
    if cfg!(target_os = "macos") && parts.len() == 1 && is_shell(&parts[0]) {
        parts.push("-l".to_owned());
    }
    parts
}

/// The shell that is started if no other is named, as far as that is known.
pub fn own_shell() -> Option<String> {
    if cfg!(windows) {
        return Some("powershell".to_owned());
    }
    std::env::var("SHELL").ok().filter(|it| !it.is_empty())
}

fn is_shell(program: &str) -> bool {
    let name = Path::new(program).file_name().and_then(|it| it.to_str());
    name.is_some_and(|it| SHELLS.contains(&it))
}

fn split(words: &str) -> Vec<String> {
    let mut parts = Vec::new();
    // An argument that is empty is there as well, if it is in quotes.
    let mut part: Option<String> = None;
    let mut quote = None;
    for letter in words.chars() {
        match quote {
            Some(it) if it == letter => quote = None,
            Some(_) => part.get_or_insert_default().push(letter),
            None if letter == '"' || letter == '\'' => {
                quote = Some(letter);
                part.get_or_insert_default();
            }
            None if letter.is_whitespace() => parts.extend(part.take()),
            None => part.get_or_insert_default().push(letter),
        }
    }
    parts.extend(part);
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_a_program_and_its_arguments() {
        let rows: [(&str, &[&str]); 7] = [
            ("", &[]),
            ("fish", &["fish"]),
            ("/bin/bash  --norc -i", &["/bin/bash", "--norc", "-i"]),
            ("\"/a folder/fish\" --private", &["/a folder/fish", "--private"]),
            (
                "'C:\\Program Files\\Git\\bin\\bash.exe' -i",
                &["C:\\Program Files\\Git\\bin\\bash.exe", "-i"],
            ),
            ("sh -c 'echo \"a b\"' ''", &["sh", "-c", "echo \"a b\"", ""]),
            // A quote that nobody has closed yet goes on to the end.
            ("sh \"a b", &["sh", "a b"]),
        ];
        for (words, parts) in rows {
            assert_eq!(split(words), parts, "{words}");
        }
    }

    #[test]
    fn a_file_with_spaces_needs_no_quotes() {
        let folder = std::env::temp_dir().join(format!("lumen a shell {}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("my shell");
        std::fs::write(&file, "").unwrap();
        let words = file.to_str().unwrap();
        assert_eq!(command(&format!(" {words} ")), [words]);
        std::fs::remove_dir_all(folder).unwrap();
    }
}

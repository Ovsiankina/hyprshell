//! The notes: one plain text file, `notes.txt` next to the config, that any
//! editor may open too. (`State::notes` are the notifications.)

use crate::config::{Config, real, write_atomic};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub fn path() -> PathBuf {
    Config::default_path().with_file_name("notes.txt")
}

/// `None` when there is a file and it cannot be read as text. Blocking.
pub fn load(path: &Path) -> Option<String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Some(text),
        Err(e) if e.kind() == ErrorKind::NotFound => Some(String::new()),
        Err(e) => {
            tracing::warn!("{}: {e}", path.display());
            None
        }
    }
}

/// Replaces the file in one step. One that cannot be read is moved to
/// `notes.txt.broken` first. Blocking, one call at a time.
// shortcut: what an editor wrote after the control menu was opened is lost to
// the next word typed there; watch the file if both are ever used at once.
pub fn save(path: &Path, text: &str) -> std::io::Result<()> {
    if load(path).is_none() {
        let path = real(path);
        std::fs::rename(&path, path.with_extension("txt.broken"))?;
    }
    write_atomic(path, text)
}

/// The lines that start with `- `, without it: each can be copied by itself.
/// With the number of its line, from 0.
pub fn bullets<'a>(text: &'a str) -> Vec<(usize, &'a str)> {
    let bullet = |line: &'a str| -> Option<&'a str> {
        let rest = line.trim_start().strip_prefix('-')?;
        Some(rest.trim()).filter(|words| rest.starts_with(char::is_whitespace) && !words.is_empty())
    };
    text.lines().enumerate().filter_map(|(i, line)| Some((i, bullet(line)?))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bullets_are_the_lines_with_a_dash_and_words() {
        let text = "sheep\n- 4x slab\n  -  1x end rod  \n-not one\n-\n- \n\t- ünï\r\n";
        assert_eq!(bullets(text), [(1, "4x slab"), (2, "1x end rod"), (6, "ünï")]);
        assert!(bullets("").is_empty());
    }

    #[test]
    fn the_file_keeps_the_text_and_a_broken_one_is_kept_aside() {
        let dir = std::env::temp_dir().join(format!("hyprshell-jotter-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("notes.txt");
        assert_eq!(load(&file).as_deref(), Some(""), "no file yet");
        save(&file, "a\n- b\n").unwrap();
        assert_eq!(load(&file).as_deref(), Some("a\n- b\n"));
        std::fs::write(&file, b"\xff\xfe").unwrap();
        assert_eq!(load(&file), None);
        save(&file, "new").unwrap();
        assert_eq!(std::fs::read(dir.join("notes.txt.broken")).unwrap(), b"\xff\xfe");
        assert_eq!(load(&file).as_deref(), Some("new"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

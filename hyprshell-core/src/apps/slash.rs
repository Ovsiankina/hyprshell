//! What a line that starts with `/` does: Quickshell's launcher actions, for
//! what this shell has of them, and the user's own scripts.

use crate::color::Rgba;
use crate::config::{Config, Mode};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

#[derive(Clone, PartialEq, Debug)]
pub enum Slash {
    /// The color of what is picked; `None` asks for one from the screen.
    Accent(Option<Rgba>),
    Mode(Mode),
    /// Paste this many of the last entries of the clipboard history.
    Paste { count: usize, images: bool },
    Todo(String),
    /// The other of the two wallpapers.
    Wallpaper,
    WipeClipboard,
    Script { path: PathBuf, args: Vec<String> },
}

/// What picking a row does.
#[derive(Clone, PartialEq, Debug)]
pub enum Pick {
    Do(Slash),
    /// Something is still to be typed: the field holds this from now on.
    Type(String),
}

const WORDS: [&str; 7] = ["accentcolor", "dark", "light", "superpaste", "todo", "wallpaper", "wipeclipboard"];

/// A file the user can run, by its name without the ending.
pub type Script = (String, PathBuf);

/// `actions` in the folder of the config.
pub fn folder() -> PathBuf {
    Config::default_path().with_file_name("actions")
}

/// The scripts in a folder, by name. None when there is no folder. Blocking.
pub fn scripts(dir: &Path) -> Vec<Script> {
    let mut found: Vec<Script> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|file| file.path())
        .filter(|path| path.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0))
        .filter_map(|path| Some((path.file_stem()?.to_str()?.to_string(), path)))
        .filter(|(name, _)| !name.starts_with('.') && !name.contains(char::is_whitespace) && !WORDS.contains(&name.as_str()))
        .collect();
    found.sort();
    found.dedup_by(|a, b| a.0 == b.0);
    found
}

/// `/name` and what follows it.
fn split(line: &str) -> Option<(&str, &str)> {
    let rest = line.trim().strip_prefix('/')?;
    Some(rest.split_once(char::is_whitespace).map_or((rest, ""), |(name, args)| (name, args.trim())))
}

/// The rows for a line: every action it can still become, or the one it
/// names, as it is typed. Empty for anything else, such as a path.
pub fn rows(line: &str, scripts: &[Script]) -> Vec<String> {
    let Some((name, args)) = split(line) else { return Vec::new() };
    let all = || WORDS.into_iter().chain(scripts.iter().map(|(name, _)| name.as_str()));
    if all().any(|n| n == name) && !args.is_empty() {
        return vec![line.trim().to_string()];
    }
    all().filter(|n| args.is_empty() && n.starts_with(name)).map(|n| format!("/{n}")).collect()
}

/// Picking `row` of the rows for `line`.
pub fn pick(row: &str, line: &str, scripts: &[Script]) -> Option<Pick> {
    let (name, args) = split(row)?;
    let more = || Pick::Type(format!("/{name} "));
    Some(match name {
        "accentcolor" if args.is_empty() => Pick::Do(Slash::Accent(None)),
        // An accent has no alpha: the config would be refused.
        "accentcolor" => match Rgba::parse_hex(args).ok().filter(|c| c.a == 1.0) {
            Some(color) => Pick::Do(Slash::Accent(Some(color))),
            None => more(),
        },
        "dark" => Pick::Do(Slash::Mode(Mode::Night)),
        "light" => Pick::Do(Slash::Mode(Mode::Day)),
        "superpaste" => {
            let (number, images) = args.strip_suffix('i').map_or((args, false), |n| (n, true));
            match number.parse().ok().filter(|n| *n > 0) {
                Some(count) => Pick::Do(Slash::Paste { count, images }),
                None => more(),
            }
        }
        "todo" if args.is_empty() => more(),
        "todo" => Pick::Do(Slash::Todo(args.to_string())),
        "wallpaper" => Pick::Do(Slash::Wallpaper),
        // It cannot be taken back: the whole word has to stand there first.
        "wipeclipboard" if line.trim() != row => Pick::Type(row.to_string()),
        "wipeclipboard" => Pick::Do(Slash::WipeClipboard),
        _ => {
            let path = scripts.iter().find(|(n, _)| n == name)?.1.clone();
            Pick::Do(Slash::Script { path, args: args.split_whitespace().map(String::from).collect() })
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mine() -> Vec<Script> {
        vec![("backup".into(), "/a/backup.sh".into())]
    }

    #[test]
    fn a_line_lists_what_it_can_become() {
        let rows = |line: &str| super::rows(line, &mine());
        assert_eq!(rows("/").len(), WORDS.len() + 1);
        assert_eq!(rows("/w"), ["/wallpaper", "/wipeclipboard"]);
        assert_eq!(rows(" /todo  buy milk "), ["/todo  buy milk"]);
        assert_eq!(rows("/backup now"), ["/backup now"]);
        for line in ["", "todo", "/usr/bin/vim", "/to do", "/x", "$/dark"] {
            assert_eq!(rows(line), [] as [&str; 0], "{line}");
        }
    }

    #[test]
    fn a_whole_line_is_done_and_a_part_is_completed() {
        let pick = |row: &str| super::pick(row, row, &mine());
        let done = |slash| Some(Pick::Do(slash));
        let typed = |text: &str| Some(Pick::Type(text.into()));
        assert_eq!(pick("/dark"), done(Slash::Mode(Mode::Night)));
        assert_eq!(pick("/light"), done(Slash::Mode(Mode::Day)));
        assert_eq!(pick("/accentcolor"), done(Slash::Accent(None)));
        assert_eq!(pick("/accentcolor 12b5ce"), done(Slash::Accent(Rgba::parse_hex("#12B5CE").ok())));
        assert_eq!(pick("/accentcolor blue"), typed("/accentcolor "));
        assert_eq!(pick("/accentcolor #12b5ce80"), typed("/accentcolor "));
        assert_eq!(pick("/superpaste 7"), done(Slash::Paste { count: 7, images: false }));
        assert_eq!(pick("/superpaste 4i"), done(Slash::Paste { count: 4, images: true }));
        for row in ["/superpaste", "/superpaste 0", "/superpaste i", "/superpaste x"] {
            assert_eq!(pick(row), typed("/superpaste "), "{row}");
        }
        assert_eq!(pick("/todo"), typed("/todo "));
        assert_eq!(pick("/todo buy milk"), done(Slash::Todo("buy milk".into())));
        assert_eq!(pick("/backup a b"), done(Slash::Script { path: "/a/backup.sh".into(), args: vec!["a".into(), "b".into()] }));
    }

    #[test]
    fn the_history_is_wiped_only_by_its_whole_word() {
        assert_eq!(pick("/wipeclipboard", "/wi", &[]), Some(Pick::Type("/wipeclipboard".into())));
        assert_eq!(pick("/wipeclipboard", "/wipeclipboard", &[]), Some(Pick::Do(Slash::WipeClipboard)));
    }

    #[test]
    fn scripts_are_the_files_that_can_run() {
        let dir = std::env::temp_dir().join(format!("hyprshell-actions-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("folder")).unwrap();
        for (name, mode) in [("b.sh", 0o755), ("a", 0o755), ("notes.txt", 0o644), ("dark.sh", 0o755), (".hidden", 0o755)] {
            std::fs::write(dir.join(name), "").unwrap();
            std::fs::set_permissions(dir.join(name), std::fs::Permissions::from_mode(mode)).unwrap();
        }
        let found = scripts(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(found, [("a".to_string(), dir.join("a")), ("b".to_string(), dir.join("b.sh"))]);
        assert_eq!(scripts(&dir), []);
    }
}

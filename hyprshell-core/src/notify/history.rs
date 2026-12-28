//! The list of notifications, kept across a restart in
//! `$XDG_STATE_HOME/hyprshell/notifications.json`: texts, times and which are
//! urgent. What a note offered to do is gone with the program that waited for
//! the answer, and pictures are not kept.

use std::io::ErrorKind;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};

use super::{CardText, HISTORY, Note};
use crate::config::write_atomic;

/// The server counts its ids up from 1 and takes a `replaces_id` only from
/// those it gave out. These are never given out, so no program can mean one.
const FIRST_ID: u32 = 1 << 31;

#[derive(Serialize, Deserialize)]
struct Kept {
    app: String,
    /// Unix time in milliseconds.
    time: i64,
    title: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    urgent: bool,
}

/// `None` when there is no place for it. A dry run has one only when it says
/// so itself: a test bench must not mix its notes with those of the user.
pub fn path() -> Option<PathBuf> {
    let named = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    let home = || std::env::home_dir().filter(|_| !crate::control::dry_run()).map(|h| h.join(".local/state"));
    Some(named.or_else(home)?.join("hyprshell/notifications.json"))
}

/// Newest first; nothing when the file is missing or broken. The texts still
/// have to be cut for a card. Blocking.
pub fn load(path: &Path) -> Vec<Note> {
    let kept: Vec<Kept> = match std::fs::read_to_string(path).map(|text| serde_json::from_str(&text)) {
        Ok(Ok(kept)) => kept,
        Ok(Err(e)) => {
            tracing::warn!("{}: {e}; starting with an empty list", path.display());
            Vec::new()
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Vec::new(),
        Err(e) => {
            tracing::warn!("{}: {e}", path.display());
            Vec::new()
        }
    };
    let note = |(id, k): (u32, Kept)| {
        Some(Note {
            id,
            app: k.app,
            time: DateTime::from_timestamp_millis(k.time)?.with_timezone(&Local),
            title: k.title,
            body: k.body,
            urgent: k.urgent,
            actions: Vec::new(),
            resident: false,
            transient: false,
            timeout: None,
            icon: None,
            card: CardText::default(),
        })
    };
    (FIRST_ID..).zip(kept).filter_map(note).take(HISTORY).collect()
}

/// Replaces the file in one step. The folder is for the user alone: anything
/// can be in a notification. Blocking; one call waits for another.
pub fn save(path: &Path, notes: &[Note]) -> std::io::Result<()> {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let kept: Vec<Kept> = notes
        .iter()
        .filter(|n| !n.transient)
        .map(|n| Kept { app: n.app.clone(), time: n.time.timestamp_millis(), title: n.title.clone(), body: n.body.clone(), urgent: n.urgent })
        .collect();
    if let Some(dir) = path.parent() {
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    }
    write_atomic(path, &serde_json::to_string(&kept)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notify::{Action, Icon, next_id};
    use std::os::unix::fs::PermissionsExt;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("hyprshell-history-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn note(title: &str) -> Note {
        Note {
            id: next_id(),
            app: "kitty".into(),
            time: DateTime::from_timestamp_millis(1_798_490_754_123).unwrap().into(),
            title: title.into(),
            body: "a < b & \"c\"\u{e9}".into(),
            urgent: true,
            actions: vec![Action { key: "open".into(), label: "open".into() }],
            resident: true,
            transient: false,
            timeout: None,
            icon: Some(Icon::Path("/tmp/a.png".into())),
            card: CardText::default(),
        }
    }

    #[test]
    fn the_texts_come_back_without_actions_and_pictures() {
        let dir = folder("texts");
        let file = dir.join("notifications.json");
        assert!(load(&file).is_empty());
        let (a, b) = (note("a"), Note { urgent: false, body: String::new(), ..note("b") });
        save(&file, &[a.clone(), Note { transient: true, ..note("gone") }, b.clone()]).unwrap();
        let old = |id, n: Note| Note { id, actions: vec![], resident: false, icon: None, ..n };
        assert_eq!(load(&file), [old(FIRST_ID, a), old(FIRST_ID + 1, b)]);
        assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_broken_file_is_an_empty_list_and_a_long_one_is_cut() {
        let dir = folder("broken");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("notifications.json");
        for broken in ["", "{", "[{\"app\":1}]", "[{\"app\":\"a\",\"time\":9223372036854775807,\"title\":\"t\"}]"] {
            std::fs::write(&file, broken).unwrap();
            assert!(load(&file).is_empty(), "{broken}");
        }
        save(&file, &vec![note("n"); HISTORY + 5]).unwrap();
        assert_eq!(load(&file).len(), HISTORY);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_linked_file_stays_a_link() {
        let dir = folder("link");
        std::fs::create_dir_all(dir.join("elsewhere")).unwrap();
        let (file, real) = (dir.join("notifications.json"), dir.join("elsewhere/n.json"));
        std::os::unix::fs::symlink(&real, &file).unwrap();
        save(&file, &[note("a")]).unwrap();
        assert!(std::fs::symlink_metadata(&file).unwrap().is_symlink());
        assert_eq!(load(&real).len(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

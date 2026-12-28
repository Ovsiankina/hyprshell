//! Conversations on the disk: the one that goes on after a restart, in
//! `$XDG_STATE_HOME/hyprshell/chat.json`, and those kept with `/save`, in
//! `chats/` beside it.

use super::{AskError, Exchange, Session};
use crate::config::{state_dir, write_atomic};
use serde::{Deserialize, Serialize};
use std::io::ErrorKind;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Chat {
    pub(super) thread: Vec<Exchange>,
    #[serde(default)]
    pub(super) session: Option<Session>,
}

impl Chat {
    /// `None` when there is no place for it, as for the notifications.
    pub fn path() -> Option<PathBuf> {
        Some(state_dir()?.join("chat.json"))
    }

    /// Empty when the file is missing or broken; a broken one is put aside.
    /// Blocking.
    pub fn load(path: &Path) -> Self {
        read(path).unwrap_or_else(|e| {
            if e.kind() != ErrorKind::NotFound {
                tracing::warn!("{}: {e}; starting with an empty conversation", path.display());
                let _ = std::fs::rename(path, path.with_extension("json.broken"));
            }
            Self::default()
        })
    }

    /// Replaces the file in one step. The folder is for the user alone.
    /// Blocking; one call waits for another.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        static ONE: Mutex<()> = Mutex::new(());
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(dir) = path.parent() {
            std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
        }
        write_atomic(path, &serde_json::to_string(self)?)
    }
}

fn read(path: &Path) -> std::io::Result<Chat> {
    Ok(serde_json::from_str(&std::fs::read_to_string(path)?)?)
}

/// It becomes a file's name.
pub(super) fn name_fits(name: &str) -> bool {
    !name.is_empty() && name.len() <= 100 && !name.starts_with('.') && !name.contains(|c: char| c == '/' || c.is_control())
}

fn folder() -> Result<PathBuf, AskError> {
    Ok(state_dir().ok_or_else(|| AskError::Local("there is no folder to keep it in".into()))?.join("chats"))
}

/// Kept under this name; one of the same name is replaced, as in Quickshell.
pub(super) fn keep(name: &str, chat: &Chat) -> Result<(), AskError> {
    chat.save(&folder()?.join(format!("{name}.json"))).map_err(|e| AskError::Local(e.to_string()))
}

pub(super) fn take(name: &str) -> Result<Chat, AskError> {
    read(&folder()?.join(format!("{name}.json"))).map_err(|e| {
        AskError::Local(match e.kind() {
            ErrorKind::NotFound => format!("nothing is kept as {name}"),
            _ => format!("{name}: {e}"),
        })
    })
}

/// The names, in order.
pub(super) fn list() -> Vec<String> {
    folder().map(|dir| names(&dir)).unwrap_or_default()
}

fn names(dir: &Path) -> Vec<String> {
    let files = std::fs::read_dir(dir).into_iter().flatten().flatten();
    let mut names: Vec<String> = files.filter_map(|f| Some(f.file_name().to_str()?.strip_suffix(".json")?.to_string())).collect();
    names.sort();
    names
}

#[cfg(test)]
mod tests {
    use super::super::{Ask, Event, Job, Reply, Settings, Status, Who};
    use super::*;
    use crate::config::Config;
    use std::os::unix::fs::PermissionsExt;

    fn claude() -> Config {
        Config { ask: Settings { backend: Who::Claude, ..Settings::default() }, ..Config::default() }
    }

    fn told(ask: &mut Ask, question: &str, answer: &str) {
        let Some(Job::Assistant(request)) = ask.put(question, &[], &claude()) else { panic!() };
        let id = request.id;
        let all: Vec<usize> = request.told.iter().copied().chain([id]).collect();
        for event in [Event::Session(Session { id: "s".into(), told: all }), Event::Piece(answer.into()), Event::Done] {
            assert_eq!(ask.apply(Reply { id, event }, &claude()), None);
        }
    }

    fn resumes(ask: &mut Ask) -> Option<String> {
        let Some(Job::Assistant(request)) = ask.put("next?", &[], &claude()) else { panic!() };
        request.resume
    }

    #[test]
    fn a_conversation_survives_a_restart_and_claude_goes_on_with_it() {
        let dir = std::env::temp_dir().join(format!("hyprshell-chats-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("chat.json");
        assert_eq!(Chat::load(&file), Chat::default());

        let mut ask = Ask::default();
        ask.put("/temp", &[], &claude());
        told(&mut ask, "one?", "1");
        ask.chat().save(&file).unwrap();
        assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);

        let mut later = Ask::default();
        later.restore(Chat::load(&file));
        assert_eq!(later.thread().iter().map(|e| e.question.as_str()).collect::<Vec<_>>(), ["/temp", "one?"]);
        assert_eq!(resumes(&mut later).as_deref(), Some("s"));

        // Asked before the file was read: both are there, and Claude is told.
        let mut quick = Ask::default();
        told(&mut quick, "zero?", "0");
        quick.restore(Chat::load(&file));
        assert_eq!(quick.thread().iter().map(|e| e.question.as_str()).collect::<Vec<_>>(), ["/temp", "one?", "zero?"]);
        let ids: std::collections::BTreeSet<usize> = quick.thread().iter().map(|e| e.id).collect();
        assert_eq!(ids.len(), 3);
        assert_eq!(resumes(&mut quick), None);

        // The question that was under way broke off with the shell.
        later.chat().save(&file).unwrap();
        let mut again = Ask::default();
        again.restore(Chat::load(&file));
        assert_eq!(again.thread()[2].status, Status::Failed(AskError::Cut));

        std::fs::write(&file, "{").unwrap();
        assert_eq!(Chat::load(&file), Chat::default());
        assert!(dir.join("chat.json.broken").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_kept_one_replaces_the_thread_and_claude_is_told_anew() {
        let mut ask = Ask::default();
        told(&mut ask, "one?", "1");
        let Some(Job::Save { id, name, chat }) = ask.put("/save sheep farm", &[], &claude()) else { panic!() };
        assert_eq!((name.as_str(), chat.thread.len()), ("sheep farm", 1));
        assert_eq!(ask.apply(Reply { id, event: Event::Done }, &claude()), None);
        told(&mut ask, "two?", "2");
        let Some(Job::Assistant(running)) = ask.put("three?", &[], &claude()) else { panic!() };
        let Some(Job::Load { id, .. }) = ask.put("/load sheep farm", &[], &claude()) else { panic!() };
        assert_eq!(ask.apply(Reply { id, event: Event::Loaded(chat) }, &claude()), None);
        assert_eq!(ask.thread().iter().map(|e| e.question.as_str()).collect::<Vec<_>>(), ["one?"]);
        assert!(!ask.pending(running.id));
        assert_eq!(ask.apply(Reply { id: running.id, event: Event::Piece("late".into()) }, &claude()), None);
        assert_eq!(ask.thread()[0].answer, "1");
        assert_eq!(resumes(&mut ask), None, "claude's own memory of it went on");
    }

    #[test]
    fn a_name_stays_in_its_folder() {
        for name in ["", ".", "../x", "a/b", ".hidden", "a\nb", &"x".repeat(101)] {
            assert!(!name_fits(name), "{name}");
        }
        assert!(name_fits("sheep farm 2.0") && name_fits("été"));
        let mut ask = Ask::default();
        assert_eq!(ask.put("/save ../../.bashrc", &[], &claude()), None);
        assert_eq!(ask.put("/load ../x", &[], &claude()), None);
    }

    #[test]
    fn the_names_are_listed_in_order() {
        let dir = std::env::temp_dir().join(format!("hyprshell-names-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for file in ["b.json", "a c.json", "b.json.tmp", "b.txt"] {
            std::fs::write(dir.join(file), "").unwrap();
        }
        assert_eq!(names(&dir), ["a c", "b"]);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(names(&dir).is_empty());
    }
}

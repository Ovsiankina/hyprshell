//! Conversations on the disk: the one that goes on after a restart, in
//! `$XDG_STATE_HOME/hyprshell/chat.json`, those kept with `/save`, in
//! `chats/` beside it, and every conversation there was, one file each in the
//! folder `[ask] chats` names: an exchange a line, for the page of chats.

use super::{AskError, Exchange, Session, Settings};
use crate::config::{state_dir, write_atomic};
use crate::control::dry_run;
use chrono::{DateTime, Local};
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
    /// Its file in the folder of chats, without the ending.
    #[serde(default)]
    pub(super) name: Option<String>,
}

/// A kept chat, for the page of chats.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Entry {
    /// Its file, without the ending.
    pub name: String,
    pub title: String,
    /// When it was last said something in.
    pub time: String,
    pub group: Group,
    /// All that was said in it, in lowercase: `find` looks here.
    pub text: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Today,
    Yesterday,
    Older,
}

impl Group {
    pub fn name(self) -> &'static str {
        match self {
            Group::Today => "today",
            Group::Yesterday => "yesterday",
            Group::Older => "older",
        }
    }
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

    /// Its file among the kept chats, whole; an empty one has none. A file
    /// that says the same already is left alone, and keeps its time.
    /// Blocking.
    pub fn keep(&self, settings: &Settings) -> std::io::Result<()> {
        let name = self.name.as_deref().filter(|name| name_fits(name) && !self.thread.is_empty());
        let (Some(dir), Some(name)) = (folder(settings), name) else { return Ok(()) };
        let lines: Result<Vec<String>, _> = self.thread.iter().map(serde_json::to_string).collect();
        let text = lines?.join("\n") + "\n";
        let path = dir.join(format!("{name}.jsonl"));
        if std::fs::read_to_string(&path).is_ok_and(|old| old == text) {
            return Ok(());
        }
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir)?;
        write_atomic(&path, &text)
    }
}

/// A name for the file of a chat that begins now.
pub(super) fn stamp() -> String {
    Local::now().format("%Y%m%d-%H%M%S-%6f").to_string()
}

/// What a conversation is called: its first question.
pub(super) fn title(thread: &[Exchange]) -> Option<String> {
    let first = thread.iter().map(|e| e.question.as_str()).find(|q| !q.starts_with('/'))?;
    Some(first.strip_suffix('?').unwrap_or(first).replace('`', ""))
}

/// The folder `[ask] chats` names. A dry run has none under the user's home:
/// a bench neither reads nor writes the chats of the user.
pub(super) fn folder(settings: &Settings) -> Option<PathBuf> {
    let home = std::env::home_dir()?;
    let dir = crate::snip::folder(settings.chats.trim(), &home);
    (dir.is_absolute() && !(dry_run() && dir.starts_with(&home))).then_some(dir)
}

fn lines(path: &Path) -> std::io::Result<Vec<Exchange>> {
    Ok(std::fs::read_to_string(path)?.lines().filter_map(|line| serde_json::from_str(line).ok()).collect())
}

/// The group and the time of a chat that was last touched at `at`.
fn when(at: DateTime<Local>, now: DateTime<Local>) -> (Group, String) {
    match (now.date_naive() - at.date_naive()).num_days() {
        ..=0 => (Group::Today, at.format("%H:%M").to_string()),
        1 => (Group::Yesterday, at.format("%H:%M").to_string()),
        _ => (Group::Older, at.format("%-d %b").to_string().to_lowercase()),
    }
}

/// The chats in `dir`, the last one touched first. Blocking.
pub(super) fn entries(dir: &Path) -> Vec<Entry> {
    let now = Local::now();
    let files = std::fs::read_dir(dir).into_iter().flatten().flatten();
    let mut all: Vec<_> = files
        .filter_map(|file| {
            let name = file.file_name().to_str()?.strip_suffix(".jsonl")?.to_string();
            let thread = lines(&file.path()).ok()?;
            let at = file.metadata().ok()?.modified().ok()?;
            let (group, time) = when(at.into(), now);
            let text: Vec<&str> = thread.iter().flat_map(|e| [e.question.as_str(), e.answer.as_str()]).collect();
            Some((at, Entry { title: title(&thread)?, name, time, group, text: text.join("\n").to_lowercase() }))
        })
        .collect();
    all.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.name.cmp(&a.1.name)));
    all.into_iter().map(|(_, entry)| entry).collect()
}

/// One of them, to go on with. Claude is told it anew.
pub(super) fn open(dir: &Path, name: &str) -> Result<Chat, AskError> {
    let thread = lines(&dir.join(format!("{name}.jsonl"))).ok().filter(|thread| name_fits(name) && !thread.is_empty());
    let thread = thread.ok_or_else(|| AskError::Local(format!("the chat {name} is gone")))?;
    Ok(Chat { thread, session: None, name: Some(name.into()) })
}

pub(super) fn forget(dir: &Path, name: &str) {
    if name_fits(name) {
        let _ = std::fs::remove_file(dir.join(format!("{name}.jsonl")));
    }
}

fn read(path: &Path) -> std::io::Result<Chat> {
    Ok(serde_json::from_str(&std::fs::read_to_string(path)?)?)
}

/// It becomes a file's name.
pub(super) fn name_fits(name: &str) -> bool {
    !name.is_empty() && name.len() <= 100 && !name.starts_with('.') && !name.contains(|c: char| c == '/' || c.is_control())
}

fn saved() -> Result<PathBuf, AskError> {
    Ok(state_dir().ok_or_else(|| AskError::Local("there is no folder to keep it in".into()))?.join("chats"))
}

/// Kept under this name; one of the same name is replaced, as in Quickshell.
pub(super) fn keep(name: &str, chat: &Chat) -> Result<(), AskError> {
    chat.save(&saved()?.join(format!("{name}.json"))).map_err(|e| AskError::Local(e.to_string()))
}

pub(super) fn take(name: &str) -> Result<Chat, AskError> {
    read(&saved()?.join(format!("{name}.json"))).map_err(|e| {
        AskError::Local(match e.kind() {
            ErrorKind::NotFound => format!("nothing is kept as {name}"),
            _ => format!("{name}: {e}"),
        })
    })
}

/// The names, in order.
pub(super) fn list() -> Vec<String> {
    saved().map(|dir| names(&dir)).unwrap_or_default()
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
    fn every_chat_has_a_file_of_its_own_with_a_line_for_each_exchange() {
        let dir = std::env::temp_dir().join(format!("hyprshell-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let settings = Settings { chats: dir.display().to_string(), ..Settings::default() };
        let mut ask = Ask::default();
        ask.chat().keep(&settings).unwrap();
        assert!(!dir.exists(), "an empty one has no file");
        ask.put("/temp", &[], &claude());
        told(&mut ask, "Why is the fan loud?", "the CPU is busy.");
        let first = ask.chat();
        let name = first.name.clone().unwrap();
        first.keep(&settings).unwrap();
        let file = dir.join(format!("{name}.jsonl"));
        assert_eq!(std::fs::read_to_string(&file).unwrap().lines().count(), 2);
        assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
        // The same again leaves the file, and its time, alone.
        let old = std::fs::File::open(&file).unwrap();
        old.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(3 * 86400)).unwrap();
        first.keep(&settings).unwrap();
        let [entry] = entries(&dir).try_into().unwrap();
        assert_eq!((entry.name.as_str(), entry.title.as_str(), entry.group), (name.as_str(), "Why is the fan loud", Group::Older));
        assert!(entry.text.contains("the cpu is busy"));

        // `new` begins another file; the page lists the last one first.
        ask.fresh();
        told(&mut ask, "sheep?", "wool.");
        let second = ask.chat();
        assert_ne!(second.name, first.name);
        second.keep(&settings).unwrap();
        for junk in ["x.json", ".hidden.jsonl.tmp", "empty.jsonl"] {
            std::fs::write(dir.join(junk), "").unwrap();
        }
        assert_eq!(entries(&dir).iter().map(|e| (e.title.as_str(), e.group)).collect::<Vec<_>>(), [("sheep", Group::Today), ("Why is the fan loud", Group::Older)]);

        // Going on with the first one: its thread, its file, and Claude is told anew.
        let chat = open(&dir, &name).unwrap();
        assert_eq!(ask.apply(Reply { id: super::super::NOBODY, event: Event::Loaded(chat) }, &claude()), None);
        assert_eq!(ask.thread().iter().map(|e| e.question.as_str()).collect::<Vec<_>>(), ["/temp", "Why is the fan loud?"]);
        assert_eq!(ask.chat().name.as_deref(), Some(name.as_str()));
        assert_eq!(ask.thread()[1].blocks().len(), 1);
        assert_eq!(resumes(&mut ask), None);

        forget(&dir, &name);
        forget(&dir, "../x");
        assert!(open(&dir, &name).is_err() && open(&dir, "../x").is_err() && open(&dir, "empty").is_err());
        assert_eq!(entries(&dir).len(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(entries(&dir).is_empty());
    }

    #[test]
    fn a_chat_says_when_it_was_last_touched() {
        use chrono::TimeZone;
        let at = |day: u32, hour: u32| Local.with_ymd_and_hms(2026, 12, day, hour, 5, 0).unwrap();
        let now = at(29, 0);
        assert_eq!(when(at(29, 0), now), (Group::Today, "00:05".into()));
        assert_eq!(when(at(28, 23), now), (Group::Yesterday, "23:05".into()));
        assert_eq!(when(at(9, 12), now), (Group::Older, "9 dec".into()));
        // A clock that was set back does not make a chat of tomorrow.
        assert_eq!(when(at(31, 1), now).0, Group::Today);
    }

    #[test]
    fn a_dry_run_has_no_folder_under_the_users_home() {
        let named = |chats: &str| folder(&Settings { chats: chats.into(), ..Settings::default() });
        assert_eq!(named("/tmp/x/chats"), Some("/tmp/x/chats".into()));
        assert_eq!(named("chats"), None);
        let home = std::env::home_dir().unwrap();
        assert_eq!(named("~/.local/share/hyprshell/chats"), (!dry_run()).then(|| home.join(".local/share/hyprshell/chats")));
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

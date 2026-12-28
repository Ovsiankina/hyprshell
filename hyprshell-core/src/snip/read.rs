//! What is read off the screen instead of kept as a picture: its text, its
//! text in another language, or where to search for it. Quickshell's recipes.
//!
//! Every function blocks, and says in words for a card what went wrong. The
//! picture is a file only for as long as that takes. What it says never goes
//! into the log: it can be a password.

use super::output::line;
use super::{Frame, Runner};
use crate::apps::exec;
use crate::config::{self, Ocr};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::time::Duration;

/// A text and what it means.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Translation {
    pub from: String,
    pub to: String,
}

impl Translation {
    /// Quickshell's rule: five seconds and the time to read it.
    pub fn reading_time(&self) -> Duration {
        Duration::from_millis((5000 + 60 * self.to.chars().count() as u64).clamp(8000, 30_000))
    }
}

/// The text in `picture`, which is on the clipboard then.
pub fn copy_text(runner: &dyn Runner, picture: &Frame, config: &Ocr, dir: &Path) -> Result<String, String> {
    let text = with_file(picture, dir, |path| tesseract(runner, path, &config.languages))?;
    let text = text.trim();
    if text.is_empty() {
        return Err("there is no text in it".into());
    }
    copy(runner, text)?;
    Ok(text.into())
}

/// The text in `picture` translated; the translation is on the clipboard then.
pub fn translate(runner: &dyn Runner, picture: &Frame, config: &Ocr, dir: &Path) -> Result<Translation, String> {
    let words = |text: &str| exec::argv(text).map_err(|e| e.to_string());
    let read = with_file(picture, dir, |path| {
        if config.reader.is_empty() {
            return tesseract(runner, path, &config.foreign);
        }
        let mut argv = words(&config.reader)?;
        argv.push(path.into());
        said(runner, &argv)
    })?;
    let from = sentences(&read);
    if from.is_empty() {
        return Err("there is no text in it".into());
    }
    let mut argv = words(&config.translate)?;
    // `trans` would take `-x` for an option and open a text that starts with
    // `file://` or `https://`; with a space in front it is only a text.
    argv.push(format!(" {from}"));
    let to = said(runner, &argv)?.trim().to_string();
    if to.is_empty() {
        return Err(format!("no translation came back for: {from}"));
    }
    copy(runner, &to)?;
    Ok(Translation { from, to })
}

/// Uploads `picture` to the host of the config and returns the page that
/// searches for it.
pub fn search(runner: &dyn Runner, picture: &Frame, config: &config::Snip, dir: &Path) -> Result<String, String> {
    #[derive(serde::Deserialize)]
    struct Reply {
        files: Vec<File>,
    }
    #[derive(serde::Deserialize)]
    struct File {
        url: String,
    }
    if config.search_host.is_empty() {
        return Err("no host is named in the config".into());
    }
    let reply = with_file(picture, dir, |path| {
        let form = format!("files[]=@{path}");
        said(runner, &line(&["curl", "--silent", "--show-error", "--fail", "--max-time", "60", "--form", &form, &config.search_host]))
    })?;
    let url = serde_json::from_str::<Reply>(&reply).ok().and_then(|r| r.files.into_iter().next()).map(|f| f.url);
    let url = url.filter(|u| u.starts_with("https://") || u.starts_with("http://")).ok_or("the host gave no address for the picture")?;
    Ok(format!("{}{}", config.search_page, crate::apps::percent_encode(&url)))
}

/// Runs `then` with `picture` in a file that nobody else can read.
fn with_file<T>(picture: &Frame, dir: &Path, then: impl FnOnce(&str) -> Result<T, String>) -> Result<T, String> {
    let file = tempname(dir);
    let bytes = picture.png().map_err(|e| e.to_string())?;
    let written = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&file).and_then(|mut f| f.write_all(&bytes));
    let done = written.map_err(|e| e.to_string()).and_then(|()| then(&file.to_string_lossy()));
    if let Err(e) = std::fs::remove_file(&file) {
        tracing::warn!("snip: {}: {e}", file.display());
    }
    done
}

fn tempname(dir: &Path) -> std::path::PathBuf {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    dir.join(format!("hyprshell-snip-{}-{}.png", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)))
}

/// `languages` as tesseract names them; none means every one it has.
fn tesseract(runner: &dyn Runner, path: &str, languages: &[String]) -> Result<String, String> {
    let mut all = languages.to_vec();
    if all.is_empty() {
        let list = said(runner, &line(&["tesseract", "--list-langs"]))?;
        // The first line is a heading, and `osd` finds only which way is up.
        all = list.lines().skip(1).map(str::trim).filter(|l| !l.is_empty() && *l != "osd").map(String::from).collect();
    }
    if all.is_empty() {
        return Err("tesseract has no language installed".into());
    }
    said(runner, &line(&["tesseract", path, "stdout", "-l", &all.join("+")]))
}

fn said(runner: &dyn Runner, argv: &[String]) -> Result<String, String> {
    let out = runner.read(argv).map_err(|e| failed(&argv[0], e))?;
    Ok(String::from_utf8_lossy(&out).into_owned())
}

fn copy(runner: &dyn Runner, text: &str) -> Result<(), String> {
    let argv = line(&["wl-copy", "-t", "text/plain;charset=utf-8"]);
    runner.feed(&argv, text.as_bytes()).map_err(|e| failed(&argv[0], e))
}

fn failed(program: &str, e: io::Error) -> String {
    match e.kind() {
        io::ErrorKind::NotFound => format!("{program} is not installed"),
        _ => format!("{program}: {e}"),
    }
}

/// Text as somebody wrote it, for a translator: without what a reader makes
/// of sliders, icons and borders, and with the lines of a paragraph joined.
fn sentences(text: &str) -> String {
    let mut all: Vec<String> = Vec::new();
    let mut open = false;
    for line in text.lines() {
        let noise = |w: &&str| w.chars().all(|c| "-—–_|=~.,".contains(c));
        let line = line.split_whitespace().filter(|w| !noise(w)).collect::<Vec<_>>().join(" ");
        if line.is_empty() {
            open = false;
            continue;
        }
        if line.chars().filter(|c| c.is_alphabetic()).count() < 3 {
            continue;
        }
        match all.last_mut().filter(|_| open) {
            Some(last) => {
                // `Fort-` and `schritt`.
                if last.strip_suffix('-').is_some_and(|l| l.ends_with(char::is_alphabetic)) {
                    last.pop();
                } else {
                    last.push(' ');
                }
                last.push_str(&line);
            }
            None => all.push(line),
        }
        open = true;
    }
    all.join("\n\n")
}

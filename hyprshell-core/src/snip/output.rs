//! The programs behind it: grim for the frames, wl-copy for the clipboard,
//! an editor. All of them through a [`Runner`], so tests start none.

use super::{Frame, How};
use chrono::NaiveDateTime;
use std::fmt::Debug;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, ExitStatus, Stdio};
use std::time::Duration;
use std::sync::Mutex;

/// Where the pictures go when the config does not say: where the shell before
/// this one put them.
pub const PICTURES: &str = "~/Pictures/Screenshots";
/// The editor's command line. The path of the picture is put after it.
pub const EDITOR: &str = "swappy -f";

#[derive(Debug, thiserror::Error)]
pub enum SnipError {
    #[error("cannot run {program}: {source}")]
    Run {
        program: String,
        #[source]
        source: io::Error,
    },
    #[error("grim gave no picture of {0}; Hyprland's permissions can forbid it")]
    Frame(String),
    #[error("cannot save {path}: {source}")]
    Save {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("saved to {path}, but: {source}")]
    Saved {
        path: PathBuf,
        #[source]
        source: Box<SnipError>,
    },
    #[error("no recorder: install gpu-screen-recorder or wf-recorder")]
    NoRecorder,
    #[error("a gif is made with ffmpeg, which is not installed")]
    NoGif,
}

/// Starts other programs. An `argv` is never empty. A program that ends with
/// anything but success is an error.
pub trait Runner: Send + Sync {
    fn has(&self, program: &str) -> bool;
    /// Waits, and returns what it printed.
    fn read(&self, argv: &[String]) -> io::Result<Vec<u8>>;
    /// Gives it `input` and waits.
    fn feed(&self, argv: &[String], input: &[u8]) -> io::Result<()>;
    /// Starts it so that it outlives the shell.
    fn launch(&self, argv: &[String]) -> io::Result<()>;
    /// Starts it and keeps hold of it.
    fn start(&self, argv: &[String]) -> io::Result<Box<dyn Process>>;
}

/// A running program. One thread waits while another may interrupt.
pub trait Process: Send + Sync + Debug {
    /// SIGINT, and blocks until it has ended. Does nothing when it already has.
    fn interrupt(&self) -> io::Result<()>;
    fn wait(&self) -> io::Result<()>;
}

/// The real [`Runner`]. What a program says on stderr goes to the shell's log.
pub struct System;

fn command(argv: &[String]) -> Command {
    let mut c = Command::new(&argv[0]);
    c.args(&argv[1..]).stdin(Stdio::null());
    c
}

fn ended(status: ExitStatus) -> io::Result<()> {
    if status.success() { Ok(()) } else { Err(io::Error::other(status.to_string())) }
}

impl Runner for System {
    fn has(&self, program: &str) -> bool {
        std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|dir| dir.join(program).is_file()))
    }

    fn read(&self, argv: &[String]) -> io::Result<Vec<u8>> {
        let out = command(argv).stderr(Stdio::inherit()).output()?;
        ended(out.status).map(|()| out.stdout)
    }

    fn feed(&self, argv: &[String], input: &[u8]) -> io::Result<()> {
        // No pipe to read from: wl-copy leaves a child behind that would hold
        // it open for as long as the picture is on the clipboard.
        let mut child = command(argv).stdin(Stdio::piped()).stdout(Stdio::null()).spawn()?;
        let written = child.stdin.take().map_or(Ok(()), |mut pipe| pipe.write_all(input));
        ended(child.wait()?)?;
        written
    }

    fn launch(&self, argv: &[String]) -> io::Result<()> {
        crate::apps::spawn(argv).map_err(io::Error::other)
    }

    fn start(&self, argv: &[String]) -> io::Result<Box<dyn Process>> {
        let mut child = command(argv).stdout(Stdio::piped()).spawn()?;
        let out = child.stdout.take();
        Ok(Box::new(Running { child: Mutex::new(child), out: Mutex::new(out) }))
    }
}

/// The real one, or in a dry run one that only reads.
pub fn runner() -> &'static dyn Runner {
    if crate::control::dry_run() { &Dry } else { &System }
}

/// Looks and takes frames, but gives nothing to the clipboard and starts
/// nothing, except a stand-in from `HYPRSHELL_FAKES`.
struct Dry;

impl Dry {
    fn stand_in(argv: &[String]) -> io::Result<Vec<String>> {
        let words: Vec<&str> = argv.iter().map(String::as_str).collect();
        let fake = crate::control::Dry::from_env().fake(&words).ok_or_else(|| {
            tracing::warn!("dry run, not started: {argv:?}");
            io::Error::other("dry run, not started")
        })?;
        Ok(std::iter::once(fake).chain(argv[1..].iter().cloned()).collect())
    }
}

impl Runner for Dry {
    fn has(&self, program: &str) -> bool {
        System.has(program) || crate::control::Dry::from_env().fake(&[program]).is_some()
    }

    fn read(&self, argv: &[String]) -> io::Result<Vec<u8>> {
        // Only what is known to look and change nothing. What the user has
        // copied is not for a bench to see, and no service is asked.
        let looks = ["grim", "pactl", "tesseract"].contains(&argv[0].as_str());
        if looks && crate::control::Dry::from_env().fake(&[&argv[0]]).is_none() {
            return System.read(argv);
        }
        System.read(&Self::stand_in(argv)?)
    }

    fn feed(&self, argv: &[String], input: &[u8]) -> io::Result<()> {
        // Nobody can tell a clipboard that got nothing: that is no failure.
        Self::stand_in(argv).map_or(Ok(()), |argv| System.feed(&argv, input))
    }

    fn launch(&self, argv: &[String]) -> io::Result<()> {
        System.launch(argv)
    }

    fn start(&self, argv: &[String]) -> io::Result<Box<dyn Process>> {
        System.start(&Self::stand_in(argv)?)
    }
}

/// Ten seconds for a recorder to finish its file.
const TRIES: u32 = 50;
const AGAIN: Duration = Duration::from_millis(200);

#[derive(Debug)]
struct Running {
    child: Mutex<Child>,
    out: Mutex<Option<ChildStdout>>,
}

fn held<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Process for Running {
    fn interrupt(&self) -> io::Result<()> {
        // Again and again: wf-recorder is deaf to it in its first moments, and
        // one that goes on records a screen that no longer says so. For the
        // same reason it is killed in the end, whatever becomes of the file.
        for again in 0..=TRIES {
            {
                // While the lock is held nobody reaps the child, so the pid is its own.
                let mut child = held(&self.child);
                if child.try_wait()?.is_some() {
                    return Ok(());
                }
                if again == TRIES {
                    return child.kill();
                }
                ended(Command::new("kill").args(["-INT", &child.id().to_string()]).status()?)?;
            }
            std::thread::sleep(AGAIN);
        }
        Ok(())
    }

    fn wait(&self) -> io::Result<()> {
        // Its stdout closes when it ends. Waiting for that leaves the lock
        // free for `interrupt`.
        if let Some(out) = held(&self.out).as_mut() {
            let mut buf = [0; 4096];
            while out.read(&mut buf)? > 0 {}
        }
        ended(held(&self.child).wait()?)
    }
}

pub(super) fn line(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| w.to_string()).collect()
}

/// Names the program in the error.
pub(super) fn ran<T>(argv: &[String], result: io::Result<T>) -> Result<T, SnipError> {
    result.map_err(|source| SnipError::Run { program: argv[0].clone(), source })
}

/// One output as it is now. Do this before the snip surfaces are mapped.
pub fn capture(runner: &dyn Runner, output: &str) -> Result<Frame, SnipError> {
    grim(runner, "-o", output)
}

/// One window as it last drew itself, by its `stable_id`. Also one that is
/// covered or on a workspace nobody sees.
pub fn capture_window(runner: &dyn Runner, id: &str) -> Result<Frame, SnipError> {
    grim(runner, "-T", id)
}

fn grim(runner: &dyn Runner, of: &str, name: &str) -> Result<Frame, SnipError> {
    let argv = line(&["grim", of, name, "-t", "ppm", "-"]);
    Frame::ppm(&ran(&argv, runner.read(&argv))?).ok_or_else(|| SnipError::Frame(name.to_string()))
}

/// A folder from the config: a leading `~/` is `home`.
pub fn folder(text: &str, home: &Path) -> PathBuf {
    text.strip_prefix("~/").map_or_else(|| PathBuf::from(text), |rest| home.join(rest))
}

/// `stem.ext` in `dir`, or `stem-2.ext` when that is taken.
pub(super) fn free_path(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let first = dir.join(format!("{stem}.{ext}"));
    if !first.exists() {
        return first;
    }
    (2..).map(|n| dir.join(format!("{stem}-{n}.{ext}"))).find(|p| !p.exists()).unwrap_or(first)
}

/// A picture that was taken.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Shot {
    pub path: PathBuf,
    /// For the notification: `936 × 1016 copied`.
    pub title: String,
}

/// Saves the picture into `dir`, then copies it, leaves it at that, or for any
/// other `how` opens it in `editor`.
/// A picture that cannot be saved is still copied.
pub fn save_shot(runner: &dyn Runner, picture: &Frame, how: How, dir: &Path, editor: &str, time: NaiveDateTime) -> Result<Shot, SnipError> {
    let path = free_path(dir, &time.format("screenshot-%Y-%m-%d_%H.%M.%S").to_string(), "png");
    let failed = |source| SnipError::Save { path: path.clone(), source };
    let bytes = picture.png().map_err(|e| failed(io::Error::other(e)))?;
    let saved = std::fs::create_dir_all(dir)
        .and_then(|()| std::fs::File::create_new(&path))
        .and_then(|mut file| file.write_all(&bytes))
        .map_err(failed);
    let (then, word) = match how {
        How::Copy => {
            let argv = line(&["wl-copy", "-t", "image/png"]);
            (ran(&argv, runner.feed(&argv, &bytes)), "copied")
        }
        How::Save => (Ok(()), "saved"),
        // Without a file there is nothing to open; `saved` says so below.
        _ if saved.is_err() => (Ok(()), ""),
        _ => (edit(runner, &path, editor), "in the editor"),
    };
    saved?;
    match then {
        Ok(()) => Ok(Shot { title: format!("{} × {} {word}", picture.width, picture.height), path }),
        Err(e) => Err(SnipError::Saved { path, source: Box::new(e) }),
    }
}

/// Opens a picture in the editor; also what `edit` on the notification does.
pub fn edit(runner: &dyn Runner, picture: &Path, editor: &str) -> Result<(), SnipError> {
    let mut argv = crate::apps::exec::argv(editor)
        .map_err(|e| SnipError::Run { program: editor.to_string(), source: io::Error::other(e) })?;
    argv.push(picture.display().to_string());
    ran(&argv, runner.launch(&argv))
}

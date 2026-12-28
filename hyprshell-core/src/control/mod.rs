//! The backends of the control menu's sliders and buttons, and of the game
//! menu's mixer. Everything is done by the programs that are installed, or
//! over D-Bus; nothing is polled.
//!
//! # How the shell wires it
//!
//! Make one `Arc<dyn Runner>` ([`System`]) and one [`Writer`] at start and
//! keep both for the life of the shell. Every function that takes a `&dyn
//! Runner` blocks: call it on the blocking pool, never in `update`.
//!
//! - **A slider that moves** (`light`, `volume`, `gamma`, `warmth`, one app in
//!   the mixer) calls [`Writer::set`] with a [`Write`] for every value. That
//!   returns at once; the writer drops what is overtaken and always writes the
//!   last value. The slider shows its own value while it is held and for a
//!   moment after: an older reading may still be on its way.
//! - **Light:** [`light::find`] at start and when an output comes or goes (it
//!   takes about a second), [`Light::read`] when the panel opens. An output
//!   without an entry cannot be dimmed: leave its slider out. The value is
//!   [`Light::value`], the write [`Light::write`]. Nothing reports a change
//!   made with the monitor's own buttons.
//! - **Audio:** [`AudioReader`] on its own plain thread, like `MediaReader`;
//!   each item is a whole [`Audio`] and crosses into the loop. It ends when
//!   the sound server does: connect again after a pause of some seconds.
//!   `volume` is `audio.output()`, the `mic` button `audio.input()`. A click
//!   on a button is [`Node::mute`], a choice in the little menu
//!   [`Node::choose`]; the reader reports the result. The mixer has one
//!   slider for each of `audio.playing` (or `recording`), and
//!   `Write::Volume(channel.node, v)` for all of them.
//! - **Gamma and night light:** [`night::start`] once at start,
//!   [`Night::read`] when the panel opens; hyprsunset reports no change. The
//!   gamma slider runs over [`Night::gamma_range`], `warmth` over
//!   [`night::KELVIN`]. Night light on is `Write::Warmth(kelvin)` with the
//!   last warmth the shell kept, off is [`night::off`].
//! - **Awake:** [`Awake::hold`] on the blocking pool; keep the value in the
//!   state while the button is on, drop it to let go.
//!
//! **Testing the shell in a nested Hyprland:** only gamma and night light stay
//! inside it. Light, audio and awake reach the real machine. For audio, start
//! `pipewire` and `pipewire-pulse` with an `XDG_RUNTIME_DIR` of their own and
//! give the shell that `PULSE_SERVER`.

pub mod audio;
pub mod awake;
pub mod light;
pub mod night;
#[cfg(test)]
mod tests;

pub use audio::{Audio, AudioReader, AudioStop, Channel, Node};
pub use awake::Awake;
pub use light::Light;
pub use night::Night;

use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

#[derive(Clone, PartialEq, Eq, Debug, thiserror::Error)]
#[error("{command}: {why}")]
pub struct RunError {
    pub command: String,
    pub why: String,
}

/// Every command to another program goes through this, so that a test can
/// stand in for the machine.
pub trait Runner: Send + Sync {
    /// Run to the end and return what it printed. Any other exit than 0 is an
    /// error.
    fn run(&self, argv: &[&str]) -> Result<String, RunError>;
    /// Start a program that stays.
    fn start(&self, argv: &[&str]) -> Result<(), RunError>;
}

/// The real machine.
#[derive(Clone, Copy, Debug)]
pub struct System;

impl Runner for System {
    fn run(&self, argv: &[&str]) -> Result<String, RunError> {
        let error = |why: String| RunError { command: argv.join(" "), why };
        // `timeout` so that a monitor or a server that hangs does not hold the
        // writer for good. The locale because pactl writes `0,00` into its
        // JSON where the decimal mark is a comma.
        let out = Command::new("timeout")
            .arg("10")
            .args(argv)
            .env("LC_ALL", "C.UTF-8")
            .stdin(Stdio::null())
            .output()
            .map_err(|e| error(e.to_string()))?;
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        if out.status.success() {
            Ok(text(&out.stdout))
        } else {
            Err(error(format!("{}: {}{}", out.status, text(&out.stderr).trim(), text(&out.stdout).trim())))
        }
    }

    fn start(&self, argv: &[&str]) -> Result<(), RunError> {
        let owned: Vec<String> = argv.iter().map(|s| s.to_string()).collect();
        crate::apps::spawn(&owned).map_err(|e| RunError { command: argv.join(" "), why: e.to_string() })
    }
}

/// The real machine to look at, and nothing changes: for a test bench. What
/// `pactl -f json` and the like only read is run, anything else is logged.
#[derive(Clone, Copy, Debug)]
pub struct DryRun;

impl Runner for DryRun {
    fn run(&self, argv: &[&str]) -> Result<String, RunError> {
        if argv.starts_with(&["pactl", "-f", "json"]) {
            return System.run(argv);
        }
        tracing::warn!("dry run, not done: {argv:?}");
        Ok(String::new())
    }

    fn start(&self, argv: &[&str]) -> Result<(), RunError> {
        tracing::warn!("dry run, not started: {argv:?}");
        Ok(())
    }
}

/// One value of one slider.
#[derive(Clone, PartialEq, Debug)]
pub enum Write {
    /// Made by [`Light::write`].
    Light { via: light::Via, raw: u32 },
    /// 0 to 1.
    Volume(Node, f32),
    /// 1 is neutral.
    Gamma(f32),
    /// Kelvin. Turns night light on.
    Warmth(u32),
}

impl Write {
    /// Blocking.
    pub fn apply(&self, runner: &dyn Runner) -> Result<(), RunError> {
        match self {
            Write::Light { via, raw } => light::write(runner, via, *raw),
            Write::Volume(node, volume) => node.set_volume(runner, *volume),
            Write::Gamma(gamma) => night::set_gamma(runner, *gamma),
            Write::Warmth(kelvin) => night::set_warmth(runner, *kelvin),
        }
    }

    /// Whether this value makes a waiting `other` pointless.
    fn replaces(&self, other: &Write) -> bool {
        match (self, other) {
            (Write::Light { via: a, .. }, Write::Light { via: b, .. }) => a == b,
            (Write::Volume(a, _), Write::Volume(b, _)) => a == b,
            (Write::Gamma(_), Write::Gamma(_)) | (Write::Warmth(_), Write::Warmth(_)) => true,
            _ => false,
        }
    }
}

/// The shortest time from the start of one write to the start of the next:
/// a hand on a slider sends a value per frame, and a fast backend would start
/// a program for each.
pub const GAP: Duration = Duration::from_millis(33);

#[derive(Clone, PartialEq, Debug)]
pub enum Next {
    /// Write this, then ask again.
    Write(Write),
    /// Ask again after this long.
    Wait(Duration),
    Idle,
}

/// What still has to be written: per target the last value asked for.
#[derive(Clone, Debug, Default)]
pub struct Queue {
    waiting: Vec<Write>,
    last: Option<Instant>,
}

impl Queue {
    pub fn push(&mut self, write: Write) {
        // In the place of the old value, so that no target waits for ever.
        match self.waiting.iter_mut().find(|w| write.replaces(w)) {
            Some(old) => *old = write,
            None => self.waiting.push(write),
        }
    }

    pub fn next(&mut self, now: Instant) -> Next {
        if self.waiting.is_empty() {
            return Next::Idle;
        }
        let left = self.last.map_or(Duration::ZERO, |last| (last + GAP).saturating_duration_since(now));
        if !left.is_zero() {
            return Next::Wait(left);
        }
        self.last = Some(now);
        Next::Write(self.waiting.remove(0))
    }
}

/// Writes the sliders' values on threads of its own, one write at a time.
/// Monitors have a thread to themselves: DDC takes a quarter of a second and
/// the volume must not wait for it. Both sleep while nothing moves. Dropping
/// it waits until the last values are written.
pub struct Writer {
    lanes: Option<[Sender<Write>; 2]>,
    threads: Vec<JoinHandle<()>>,
}

impl Writer {
    pub fn new(runner: Arc<dyn Runner>) -> Self {
        let mut threads = Vec::new();
        let lanes = [(); 2].map(|()| {
            let (tx, rx) = channel();
            let runner = runner.clone();
            threads.push(std::thread::spawn(move || write_all(&rx, &*runner)));
            tx
        });
        Self { lanes: Some(lanes), threads }
    }

    /// Returns at once. A write that fails is logged.
    pub fn set(&self, write: Write) {
        if let Some([light, rest]) = &self.lanes {
            let lane = if matches!(write, Write::Light { .. }) { light } else { rest };
            let _ = lane.send(write);
        }
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        self.lanes = None;
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

fn write_all(rx: &Receiver<Write>, runner: &dyn Runner) {
    let mut queue = Queue::default();
    while let Ok(first) = rx.recv() {
        queue.push(first);
        loop {
            rx.try_iter().for_each(|w| queue.push(w));
            match queue.next(Instant::now()) {
                Next::Write(write) => {
                    if let Err(e) = write.apply(runner) {
                        tracing::warn!("{e}");
                    }
                }
                Next::Wait(left) => match rx.recv_timeout(left) {
                    Ok(write) => queue.push(write),
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => std::thread::sleep(left),
                },
                Next::Idle => break,
            }
        }
    }
}

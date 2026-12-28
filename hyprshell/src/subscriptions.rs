//! Every event source, as an iced `Subscription`. None of them polls: the
//! config watcher sleeps on inotify, the Hyprland reader blocks on its
//! socket, the ctl server blocks on `accept`, and the ticker sleeps until the
//! next wall-clock boundary.

use crate::Message;
use hyprshell_core::apps;
use hyprshell_core::clock::ClockTime;
use hyprshell_core::config::Config;
use hyprshell_core::control::{AudioReader, System};
use hyprshell_core::ctl::{self, Command};
use hyprshell_core::hypr;
use hyprshell_core::media::MediaReader;
use hyprshell_core::system as machine;
use hyprshell_core::notify::{Event, Server};
use hyprshell_core::updates::Updates;
use hyprshell_core::view::TickRate;
use hyprshell_core::vitals::{Sampler, Vital};
use iced::futures::channel::mpsc;
use iced::futures::{SinkExt, StreamExt};
use iced::{Subscription, stream};
use std::hash::{Hash, Hasher};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};

/// Editors write in bursts (truncate, write, close; or write-temp, rename).
/// Reload once the file has been quiet this long.
const CONFIG_QUIET: Duration = Duration::from_millis(100);
/// Index the apps again once their folders have been quiet this long.
const APPS_QUIET: Duration = Duration::from_millis(500);
const MAX_EVENT_RECONNECTS: u32 = 5;
const ACCEPT_RETRY_DELAY: Duration = Duration::from_millis(200);
const TICK_MARGIN: Duration = Duration::from_millis(2);
const EVENT_RECONNECT_DELAY: Duration = Duration::from_secs(1);
const VITALS_EVERY: Duration = Duration::from_secs(1);
const MACHINE_FIRST: Duration = Duration::from_millis(200);
const AUDIO_RETRY: Duration = Duration::from_secs(5);

/// Re-read the config whenever its file changes. Watches the parent directory
/// so atomic-replace saves (a new inode under the same name) are seen.
pub fn config_file(path: PathBuf) -> Subscription<Message> {
    Subscription::run_with(path, |path| {
        let path = path.clone();
        stream::channel(4, async move |mut out| {
            let Some(dir) = path.parent().map(Path::to_path_buf) else {
                tracing::error!("config path {} has no parent directory", path.display());
                return;
            };
            let file_name = path.file_name().map(|n| n.to_os_string());
            let (mut tx, mut rx) = mpsc::channel::<()>(8);
            let watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| match res {
                Ok(ev) => {
                    use notify::EventKind::*;
                    let relevant = matches!(ev.kind, Create(_) | Modify(_) | Remove(_))
                        && ev.paths.iter().any(|p| p.file_name() == file_name.as_deref());
                    if relevant {
                        // A full channel already holds a pending reload.
                        let _ = tx.try_send(());
                    }
                }
                Err(e) => tracing::warn!("config watcher: {e}"),
            });
            let mut watcher = match watcher {
                Ok(w) => w,
                Err(e) => {
                    tracing::error!("cannot create config watcher: {e}");
                    return;
                }
            };
            if let Err(e) = notify::Watcher::watch(&mut watcher, &dir, notify::RecursiveMode::NonRecursive) {
                tracing::error!("cannot watch {}: {e}; live reload is off", dir.display());
                return;
            }
            tracing::info!("watching {} for changes", path.display());

            while rx.next().await.is_some() {
                // Coalesce the burst: wait until nothing arrives for a while.
                while tokio::time::timeout(CONFIG_QUIET, rx.next()).await.is_ok_and(|e| e.is_some()) {}
                let result = load(&path);
                if out.send(Message::ConfigLoaded(result)).await.is_err() {
                    break;
                }
            }
            drop(watcher);
        })
    })
}

/// The installed apps and their icons: once at start, and again whenever a
/// folder of desktop files changes.
pub fn apps() -> Subscription<Message> {
    Subscription::run(|| {
        stream::channel(1, async move |mut out| {
            let (mut tx, mut rx) = mpsc::channel::<()>(1);
            let watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
                // Reading a file is an event too; only a change counts.
                if res.is_ok_and(|ev| !matches!(ev.kind, notify::EventKind::Access(_))) {
                    let _ = tx.try_send(());
                }
            });
            let dirs = apps::application_dirs(|key| std::env::var(key).ok());
            // shortcut: a folder that does not exist yet is not watched; the
            // apps put there later show after a restart.
            let _watcher = watcher.map_err(|e| tracing::warn!("cannot watch the apps: {e}")).ok().map(|mut w| {
                for dir in dirs.iter().filter(|dir| dir.is_dir()) {
                    if let Err(e) = notify::Watcher::watch(&mut w, dir, notify::RecursiveMode::Recursive) {
                        tracing::warn!("cannot watch {}: {e}", dir.display());
                    }
                }
                w
            });
            loop {
                let scan = tokio::task::spawn_blocking(|| {
                    let apps = apps::installed();
                    let icons = apps::icons(&apps);
                    (apps, icons)
                });
                let Ok((apps, icons)) = scan.await else { return };
                if out.send(Message::Apps(apps, icons)).await.is_err() || rx.next().await.is_none() {
                    return;
                }
                // A package brings its files in a burst.
                while tokio::time::timeout(APPS_QUIET, rx.next()).await.is_ok_and(|e| e.is_some()) {}
            }
        })
    })
}

/// Load the file; a missing file is the default config, not an error.
pub fn load(path: &Path) -> Result<Config, String> {
    if !path.exists() {
        tracing::warn!("{} does not exist; using built-in defaults", path.display());
        return Ok(Config::default());
    }
    Config::load(path).map_err(|e| e.to_string())
}

/// Hyprland's event stream, read on its own thread because the socket API is
/// blocking. Ends with `HyprDisconnected` when Hyprland goes away.
pub fn hyprland_events() -> Subscription<Message> {
    Subscription::run(|| {
        stream::channel(32, async move |mut out| {
            let (tx, mut rx) = mpsc::channel::<Option<hypr::Event>>(32);
            std::thread::Builder::new()
                .name("hypr-events".into())
                .spawn(move || {
                    let mut tx = tx;
                    // Hyprland drops a client that falls 64 events behind, so
                    // an EOF is not always Hyprland exiting: reconnect a few
                    // times before giving up.
                    let mut failures = 0;
                    let mut connected = false;
                    loop {
                        let reader = match hypr::EventReader::connect() {
                            Ok(r) => r,
                            Err(e) => {
                                failures += 1;
                                tracing::error!("cannot connect to hyprland events ({failures}/{MAX_EVENT_RECONNECTS}): {e}");
                                if failures >= MAX_EVENT_RECONNECTS {
                                    break;
                                }
                                std::thread::sleep(EVENT_RECONNECT_DELAY);
                                continue;
                            }
                        };
                        failures = 0;
                        // Whatever happened while the socket was down was
                        // missed: any event that changes workspaces makes
                        // the shell ask for the state again.
                        if std::mem::replace(&mut connected, true)
                            && iced::futures::executor::block_on(tx.send(Some(hypr::Event::Fullscreen(false)))).is_err()
                        {
                            return;
                        }
                        for ev in reader {
                            match ev {
                                // Events the shell does not react to stay on
                                // this thread; crossing into the loop would
                                // rebuild every surface's widget tree.
                                // Nothing reacts to these: they stay in this thread.
                                Ok(hypr::Event::Other { .. } | hypr::Event::ActiveWindowAddress(_) | hypr::Event::FocusedMonitor { .. }) => continue,
                                Ok(ev) => {
                                    if iced::futures::executor::block_on(tx.send(Some(ev))).is_err() {
                                        return;
                                    }
                                }
                                Err(e) => {
                                    tracing::error!("hyprland event socket: {e}");
                                    break;
                                }
                            }
                        }
                        tracing::warn!("hyprland event socket closed; reconnecting");
                        std::thread::sleep(EVENT_RECONNECT_DELAY);
                    }
                    let _ = iced::futures::executor::block_on(tx.send(None));
                })
                .expect("spawn hypr-events thread");
            while let Some(item) = rx.next().await {
                let msg = match item {
                    Some(ev) => Message::Hypr(ev),
                    None => Message::HyprDisconnected,
                };
                if out.send(msg).await.is_err() {
                    break;
                }
            }
        })
    })
}

/// The vitals, sampled once per second while a bar can be seen. A new list
/// of vitals is a new sampler.
pub fn vitals(shown: Vec<Vital>) -> Subscription<Message> {
    Subscription::run_with(shown, |shown| {
        let shown = shown.clone();
        stream::channel(1, async move |mut out| {
            // Files and NVML block: keep them off the loop.
            let Ok(mut sampler) = tokio::task::spawn_blocking(move || Sampler::new(&shown)).await else { return };
            loop {
                let Ok((back, readings)) = tokio::task::spawn_blocking(move || {
                    let readings = sampler.sample();
                    (sampler, readings)
                })
                .await
                else {
                    return;
                };
                sampler = back;
                if out.send(Message::Vitals(readings)).await.is_err() {
                    return;
                }
                tokio::time::sleep(VITALS_EVERY).await;
            }
        })
    })
}

/// Which process the system panel wants to know more about: 0 for none. The
/// sampler reads it with every sample, so a new choice needs no new one.
#[derive(Clone, Debug, Default)]
pub struct Selected(pub Arc<AtomicI32>);

impl Hash for Selected {
    /// One subscription, whatever is selected.
    fn hash<H: Hasher>(&self, _: &mut H) {}
}

/// Everything the system panel shows, once a second while it is on screen.
/// Dropping this drops the sampler: closed, the panel has no thread.
pub fn machine(selected: Selected) -> Subscription<Message> {
    Subscription::run_with(selected, |selected| {
        let selected = selected.0.clone();
        stream::channel(1, async move |mut out| {
            // Loads and rates need two samples: the second one comes early.
            let mut wait = MACHINE_FIRST;
            let Ok(mut sampler) = tokio::task::spawn_blocking(machine::Sampler::new).await else { return };
            loop {
                let pid = Some(selected.load(Ordering::Relaxed)).filter(|p| *p != 0);
                let Ok((back, sample)) = tokio::task::spawn_blocking(move || {
                    let sample = sampler.sample(pid);
                    (sampler, sample)
                })
                .await
                else {
                    return;
                };
                sampler = back;
                if out.send(Message::Machine(sample.into())).await.is_err() {
                    return;
                }
                tokio::time::sleep(std::mem::replace(&mut wait, VITALS_EVERY)).await;
            }
        })
    })
}

/// The sound server, while something shows it. The reader blocks on `pactl
/// subscribe`; when this is dropped, that is stopped and the thread ends.
pub fn audio() -> Subscription<Message> {
    Subscription::run(|| {
        stream::channel(4, async move |mut out| {
            loop {
                let (mut tx, mut rx) = mpsc::channel(4);
                // The thread gets the reader only once its stop is in hand.
                match AudioReader::connect(Box::new(System)) {
                    Err(e) => tracing::warn!("sound: {e}"),
                    Ok(reader) => {
                        let _stop = StopAudio(reader.stop());
                        let spawned = std::thread::Builder::new().name("audio".into()).spawn(move || {
                            for item in reader {
                                match item {
                                    Ok(audio) => {
                                        if iced::futures::executor::block_on(tx.send(audio)).is_err() {
                                            return;
                                        }
                                    }
                                    Err(e) => tracing::warn!("sound: {e}"),
                                }
                            }
                        });
                        if let Err(e) = spawned {
                            tracing::error!("sound: {e}");
                            return;
                        }
                        while let Some(audio) = rx.next().await {
                            if out.send(Message::Audio(audio)).await.is_err() {
                                return;
                            }
                        }
                    }
                }
                // The sound server is gone: it comes back, or it does not.
                tokio::time::sleep(AUDIO_RETRY).await;
            }
        })
    })
}

struct StopAudio(Option<hyprshell_core::control::AudioStop>);

impl Drop for StopAudio {
    fn drop(&mut self) {
        if let Some(stop) = &self.0 {
            stop.stop();
        }
    }
}

/// What is playing, from MPRIS. The reader blocks on the session bus.
pub fn media() -> Subscription<Message> {
    Subscription::run(|| {
        stream::channel(4, async move |mut out| {
            let (tx, mut rx) = mpsc::channel(4);
            std::thread::Builder::new()
                .name("mpris".into())
                .spawn(move || {
                    let mut tx = tx;
                    // Failures in a row: a bus that answers again starts over.
                    let mut failures = 0;
                    while failures < MAX_EVENT_RECONNECTS {
                        failures += 1;
                        match MediaReader::connect() {
                            Ok(reader) => {
                                failures = 0;
                                for item in reader {
                                    let Ok(media) = item.map_err(|e| tracing::warn!("mpris: {e}")) else { break };
                                    if iced::futures::executor::block_on(tx.send(media)).is_err() {
                                        return;
                                    }
                                }
                            }
                            Err(e) => tracing::warn!("mpris: {e}"),
                        }
                        // The bus is gone: nothing is known to be playing.
                        if iced::futures::executor::block_on(tx.send(None)).is_err() {
                            return;
                        }
                        std::thread::sleep(EVENT_RECONNECT_DELAY);
                    }
                    tracing::error!("mpris: giving up on the session bus; the media cell stays empty");
                })
                .expect("spawn mpris thread");
            while let Some(media) = rx.next().await {
                if out.send(Message::Media(media)).await.is_err() {
                    break;
                }
            }
        })
    })
}

/// The notification server, on a thread of its own: it blocks until a
/// program asks for something. Another daemon that has the name keeps it;
/// a new `attempt` asks again.
pub fn notifications(attempt: u32) -> Subscription<Message> {
    Subscription::run_with(attempt, |_| {
        stream::channel(32, async move |mut out| {
            let (mut tx, mut rx) = mpsc::channel(32);
            std::thread::Builder::new()
                .name("notifications".into())
                .spawn(move || {
                    let mut send = move |message| iced::futures::executor::block_on(tx.send(message));
                    let events = match Server::start() {
                        Ok((server, events)) => {
                            tracing::info!("notifications: this shell shows them");
                            let _ = send(Message::NotesServer(Arc::new(server)));
                            events
                        }
                        Err(e) => return tracing::warn!("no notifications: {e}; `hyprshellctl reload` tries again"),
                    };
                    for event in events {
                        let message = match event {
                            Event::Arrived(mut note) => {
                                tracing::debug!("notification {} arrived", note.id);
                                crate::toasts::cut(&mut note);
                                // Asked here, so that notes stay in order.
                                Message::NoteArrived(note, hypr::ask_focused_monitor())
                            }
                            Event::Close(id) => Message::NoteWithdrawn(id),
                        };
                        if send(message).is_err() {
                            return;
                        }
                    }
                })
                .expect("spawn notifications thread");
            while let Some(message) = rx.next().await {
                if out.send(message).await.is_err() {
                    break;
                }
            }
        })
    })
}

/// One message when the shell's own time, counted from `epoch`, is `at`.
pub fn wake(epoch: Instant, at: Duration) -> Subscription<Message> {
    Subscription::run_with((epoch, at), |&(epoch, at)| {
        stream::channel(1, async move |mut out| {
            tokio::time::sleep_until((epoch + at).into()).await;
            let _ = out.send(Message::Wake).await;
        })
    })
}

/// Pending updates, counted on a long timer and never at start.
pub fn updates(minutes: u32) -> Subscription<Message> {
    Subscription::run_with(minutes, |minutes| {
        let every = Duration::from_secs(u64::from(*minutes) * 60);
        stream::channel(1, async move |mut out| {
            loop {
                tokio::time::sleep(every).await;
                let Ok(updates) = tokio::task::spawn_blocking(Updates::check).await else { return };
                if out.send(Message::Updates(updates)).await.is_err() {
                    return;
                }
            }
        })
    })
}

/// The `hyprshellctl` server: one line per connection, `ok` or `err ...` back.
pub fn ctl_server() -> Subscription<Message> {
    Subscription::run(|| {
        stream::channel(8, async move |mut out| {
            let (tx, mut rx) = mpsc::channel::<Command>(8);
            std::thread::Builder::new()
                .name("hyprshellctl".into())
                .spawn(move || {
                    let mut tx = tx;
                    let listener = match bind() {
                        Ok(l) => l,
                        Err(e) => {
                            tracing::error!("hyprshellctl socket: {e}");
                            return;
                        }
                    };
                    for conn in listener.incoming() {
                        let mut conn = match conn {
                            Ok(c) => c,
                            Err(e) => {
                                // A persistent error (fd exhaustion) must not spin.
                                tracing::warn!("hyprshellctl accept: {e}");
                                std::thread::sleep(ACCEPT_RETRY_DELAY);
                                continue;
                            }
                        };
                        let mut line = String::new();
                        let reply = match BufReader::new(&conn).read_line(&mut line) {
                            Ok(_) => match line.parse::<Command>() {
                                Ok(cmd) => match iced::futures::executor::block_on(tx.send(cmd)) {
                                    Ok(()) => ctl::reply_ok().to_string(),
                                    Err(_) => return,
                                },
                                Err(e) => ctl::reply_err(&e),
                            },
                            Err(e) => ctl::reply_err(&e.to_string()),
                        };
                        let _ = writeln!(conn, "{reply}");
                    }
                })
                .expect("spawn hyprshellctl thread");
            while let Some(cmd) = rx.next().await {
                if out.send(Message::Ctl(cmd)).await.is_err() {
                    break;
                }
            }
        })
    })
}

/// Bind the ctl socket, replacing a stale file left by a crashed instance but
/// refusing to steal it from a live one.
fn bind() -> std::io::Result<UnixListener> {
    let path = ctl::socket_path().map_err(std::io::Error::other)?;
    match UnixListener::bind(&path) {
        Ok(l) => Ok(l),
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
            if std::os::unix::net::UnixStream::connect(&path).is_ok() {
                return Err(std::io::Error::other(format!(
                    "another hyprshell is listening on {}",
                    path.display()
                )));
            }
            tracing::info!("removing stale socket {}", path.display());
            std::fs::remove_file(&path)?;
            UnixListener::bind(&path)
        }
        Err(e) => Err(e),
    }
}

/// One message per wall-clock second or minute, on the boundary. Changing the
/// rate replaces the subscription, so a stale sleep never fires.
pub fn ticks(rate: TickRate) -> Subscription<Message> {
    if rate == TickRate::Off {
        return Subscription::none();
    }
    Subscription::run_with(rate, |rate| {
        let rate = *rate;
        stream::channel(1, async move |mut out| {
            loop {
                let now = ClockTime::now();
                let wait = match rate {
                    TickRate::Second => now.until_next_second(),
                    TickRate::Minute => now.until_next_minute(),
                    TickRate::Off => return,
                };
                // A hair past the boundary so a timer that wakes exactly on
                // time never reads the old second.
                tokio::time::sleep(wait + TICK_MARGIN).await;
                if out.send(Message::Tick).await.is_err() {
                    return;
                }
            }
        })
    })
}

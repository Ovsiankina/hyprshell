//! Every event source, as an iced `Subscription`. None of them polls: the
//! config watcher sleeps on inotify, the Hyprland reader blocks on its
//! socket, the ctl server blocks on `accept`, and the ticker sleeps until the
//! next wall-clock boundary.

use crate::Message;
use hyprshell_core::agenda::Timer;
use crate::run::Want;
use hyprshell_core::apps;
use hyprshell_core::clock::ClockTime;
use hyprshell_core::bluetooth::BluetoothReader;
use hyprshell_core::config::Config;
use hyprshell_core::control::{self, AudioReader, light};
use hyprshell_core::ctl::{self, Command};
use hyprshell_core::hypr;
use hyprshell_core::media::MediaReader;
use hyprshell_core::net::NetReader;
use hyprshell_core::system as machine;
use hyprshell_core::notify::{Event, Server};
use hyprshell_core::snip;
use hyprshell_core::sysbus::Stop;
use hyprshell_core::updates::Updates;
use hyprshell_core::view::TickRate;
use hyprshell_core::vitals::{Sampler, Vital};
use iced::advanced::image::Handle;
use iced::futures::channel::mpsc;
use iced::futures::{SinkExt, StreamExt};
use iced::{Subscription, stream};
use std::collections::BTreeSet;
use std::hash::{Hash, Hasher};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant, SystemTime};

/// Editors write in bursts (truncate, write, close; or write-temp, rename).
/// Reload once the file has been quiet this long.
const CONFIG_QUIET: Duration = Duration::from_millis(100);
/// Index the apps again once their folders have been quiet this long.
const APPS_QUIET: Duration = Duration::from_millis(500);
const MAX_EVENT_RECONNECTS: u32 = 5;
const ACCEPT_RETRY_DELAY: Duration = Duration::from_millis(200);
const TICK_MARGIN: Duration = Duration::from_millis(2);
const EVENT_RECONNECT_DELAY: Duration = Duration::from_secs(1);
/// Outputs that come together are one search.
const LIGHTS_QUIET: Duration = Duration::from_millis(500);
const READER_RETRY: Duration = Duration::from_secs(3);
const VITALS_EVERY: Duration = Duration::from_secs(1);
const MACHINE_FIRST: Duration = Duration::from_millis(200);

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

/// The least from one picture of a window to the next.
const PICTURE_EVERY: Duration = Duration::from_millis(100);
/// After a failure, and how many times.
const PICTURE_RETRY: Duration = Duration::from_millis(500);
const PICTURE_TRIES: u32 = 3;

/// Pictures of the windows in run's row. The first round takes them all, the
/// next ones only those that can change; a picture like the last is not sent.
/// One at a time, and at rest for as long as a round took, so that Hyprland
/// has at most half of its time to spend on them.
pub fn pictures(wants: Vec<Want>) -> Subscription<Message> {
    if wants.is_empty() {
        return Subscription::none();
    }
    Subscription::run_with(wants, |wants| {
        let mut wants: Vec<_> = wants.iter().map(|w| (w.clone(), Vec::new(), 0)).collect();
        stream::channel(1, async move |mut out| {
            while !wants.is_empty() {
                let start = Instant::now();
                let mut next = Vec::new();
                for (want, last, failed) in wants {
                    let (id, size) = (want.id.clone(), want.size);
                    let Ok(taken) = tokio::task::spawn_blocking(move || picture(&id, size)).await else { return };
                    let Some(new) = taken else {
                        // It closed, or there is no grim: it keeps what it
                        // has. Not at the first failure: grim 1.5 crashes on
                        // a window that is changing size, and one does for
                        // most of a second when its neighbour comes or goes.
                        if failed < PICTURE_TRIES {
                            next.push((want, last, failed + 1));
                        }
                        continue;
                    };
                    if new != last && out.send(Message::RunPicture(want.id.clone(), Handle::from_rgba(size.0, size.1, new.clone()))).await.is_err() {
                        return;
                    }
                    if want.live {
                        next.push((want, new, 0));
                    }
                }
                wants = next;
                let spent = start.elapsed();
                tracing::debug!("run: pictures took {spent:?}, {} to take again", wants.len());
                let every = if wants.iter().any(|(_, _, failed)| *failed > 0) { PICTURE_RETRY } else { PICTURE_EVERY };
                tokio::time::sleep(spent.max(every.saturating_sub(spent))).await;
            }
        })
    })
}

/// A window as it is now, cut and shrunk to `size`, in RGBA.
fn picture(id: &str, (w, h): (u32, u32)) -> Option<Vec<u8>> {
    let frame = snip::capture_window(&snip::System, id).map_err(|e| tracing::debug!("run: {e}")).ok()?;
    let frame = frame.crop(frame.middle(w, h));
    let whole = image::RgbImage::from_raw(frame.width, frame.height, frame.rgb)?;
    let small = image::DynamicImage::ImageRgb8(image::imageops::thumbnail(&whole, w, h));
    Some(small.into_rgba8().into_raw())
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

/// Which outputs can be dimmed, looked up again when one comes or goes. Not
/// at once: they come one by one.
pub fn lights(outputs: BTreeSet<String>) -> Subscription<Message> {
    if outputs.is_empty() {
        return Subscription::none();
    }
    Subscription::run_with(outputs, |outputs| {
        let outputs = Vec::from_iter(outputs.clone());
        stream::channel(1, async move |mut out| {
            tokio::time::sleep(LIGHTS_QUIET).await;
            if let Ok(lights) = tokio::task::spawn_blocking(move || light::find(&*control::runner(), &outputs)).await {
                let _ = out.send(Message::Lights(lights)).await;
            }
        })
    })
}

/// A part of the machine, read on a thread of its own while something shows
/// it. The thread blocks until something changes, so it hands over what
/// ends it before it starts: that goes when the subscription does.
fn reader<R, T, E>(
    name: &'static str,
    connect: fn() -> Result<(R, Stop), String>,
    message: fn(Option<T>) -> Message,
) -> impl iced::futures::Stream<Item = Message>
where
    R: Iterator<Item = Result<T, E>> + 'static,
    T: Send + 'static,
    E: std::fmt::Display + 'static,
{
    enum Item<T> {
        Stop(Stop),
        Value(Option<T>),
    }
    stream::channel(4, async move |mut out| {
        let (mut tx, mut rx) = mpsc::channel(4);
        std::thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                let mut send = move |item| iced::futures::executor::block_on(tx.send(item)).is_ok();
                loop {
                    match connect() {
                        Ok((reader, stop)) => {
                            if !send(Item::Stop(stop)) {
                                return;
                            }
                            for item in reader {
                                match item {
                                    Ok(value) => {
                                        if !send(Item::Value(Some(value))) {
                                            return;
                                        }
                                    }
                                    Err(e) => {
                                        tracing::debug!("{name}: {e}");
                                        break;
                                    }
                                }
                            }
                        }
                        Err(e) => tracing::warn!("{name}: {e}"),
                    }
                    // It is not there, or no more.
                    if !send(Item::Value(None)) {
                        return;
                    }
                    std::thread::sleep(READER_RETRY);
                }
            })
            .expect("spawn a reader thread");
        let mut _stop = None;
        while let Some(item) = rx.next().await {
            match item {
                Item::Stop(stop) => _stop = Some(stop),
                Item::Value(value) => {
                    if out.send(message(value)).await.is_err() {
                        break;
                    }
                }
            }
        }
    })
}

pub fn audio() -> Subscription<Message> {
    Subscription::run(|| {
        let connect = || {
            let reader = AudioReader::connect(Box::new(control::runner())).map_err(|e| format!("pactl: {e}"))?;
            let stop = reader.stop();
            Ok((reader, stop))
        };
        reader("audio", connect, Message::Audio)
    })
}

pub fn net() -> Subscription<Message> {
    Subscription::run(|| {
        let connect = || {
            let reader = NetReader::connect().map_err(|e| e.to_string())?;
            let stop = reader.stop();
            Ok((reader, stop))
        };
        reader("internet", connect, |net| Message::Net(net.unwrap_or_default()))
    })
}

pub fn bluetooth() -> Subscription<Message> {
    Subscription::run(|| {
        let connect = || {
            let reader = BluetoothReader::connect().map_err(|e| e.to_string())?;
            let stop = reader.stop();
            Ok((reader, stop))
        };
        reader("bluetooth", connect, |bluetooth| Message::Bluetooth(bluetooth.unwrap_or_default()))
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

/// While the agenda's timer runs: a message when its face changes, if that is
/// seen, and one when it is over.
pub fn countdown(timer: Timer, seen: bool) -> Subscription<Message> {
    Subscription::run_with((timer, seen), |(timer, seen)| {
        let (timer, seen) = (timer.clone(), *seen);
        stream::channel(1, async move |mut out| {
            loop {
                let now = SystemTime::now();
                let wait = if seen { timer.next_change(now).unwrap_or_default() } else { timer.left(now) };
                // At its end it is another timer, and this one is over.
                tokio::time::sleep(wait.max(TICK_MARGIN)).await;
                if out.send(Message::Countdown).await.is_err() {
                    return;
                }
            }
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

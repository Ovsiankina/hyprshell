//! Every event source, as an iced `Subscription`. None of them polls: the
//! config watcher sleeps on inotify, the Hyprland reader blocks on its
//! socket, the ctl server blocks on `accept`, and the ticker sleeps until the
//! next wall-clock boundary.

use crate::Message;
use crate::run::Want;
use crate::slats::Picture;
use hyprshell_core::apps;
use hyprshell_core::clock::ClockTime;
use hyprshell_core::battery::BatteryReader;
use hyprshell_core::loudness::Listener;
use hyprshell_core::bluetooth::BluetoothReader;
use hyprshell_core::config::Config;
use hyprshell_core::control::{self, AudioReader, PowerReader, light};
use hyprshell_core::game_mode::GameReader;
use hyprshell_core::ctl::{self, Command};
use hyprshell_core::feed;
use hyprshell_core::hypr;
use hyprshell_core::logind::Logind;
use hyprshell_core::media::{MediaReader, cover};
use hyprshell_core::net::NetReader;
use hyprshell_core::system as machine;
use hyprshell_core::pictures;
use hyprshell_core::notify::{Event, Server};
use hyprshell_core::session;
use hyprshell_core::snip;
use hyprshell_core::sysbus::Stop;
use hyprshell_core::osk::touch::Touches;
use hyprshell_core::polkit;
use hyprshell_core::tray;
use hyprshell_core::updates::{self, Updates};
use hyprshell_core::vitals::fans::Fans;
use hyprshell_core::vitals::{Sampler, Vital};
use hyprshell_core::inks;
use hyprshell_core::wall;
use hyprshell_core::wall_menu::SLAT;
use iced::advanced::image::Handle;
use iced::futures::channel::mpsc;
use iced::futures::{SinkExt, StreamExt};
use iced::{Subscription, stream};
use std::collections::BTreeSet;
use std::hash::{Hash, Hasher};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant, SystemTime};

/// Editors write in bursts (truncate, write, close; or write-temp, rename).
/// Reload once the file has been quiet this long.
const CONFIG_QUIET: Duration = Duration::from_millis(100);
/// Index the apps again once their folders have been quiet this long.
const APPS_QUIET: Duration = Duration::from_millis(500);
const ACCEPT_RETRY_DELAY: Duration = Duration::from_millis(200);
const TICK_MARGIN: Duration = Duration::from_millis(2);
/// Outputs that come together are one search.
const LIGHTS_QUIET: Duration = Duration::from_millis(500);
const FEED_QUIET: Duration = Duration::from_millis(250);
const READER_RETRY: Duration = Duration::from_secs(3);
const VITALS_EVERY: Duration = Duration::from_secs(1);
const MACHINE_FIRST: Duration = Duration::from_millis(200);

/// Says so whenever the config file changes.
pub fn config_file(path: PathBuf) -> Subscription<Message> {
    Subscription::run_with(path, |path| {
        let path = path.clone();
        stream::channel(4, async move |mut out| {
            let (tx, mut rx) = mpsc::channel::<()>(8);
            let target = |path: &Path| std::fs::canonicalize(path).ok();
            let mut to = target(&path);
            let mut watcher = match watch_file(&path, to.as_deref(), tx.clone()) {
                Ok(w) => w,
                Err(e) => return tracing::error!("cannot watch {}: {e}; live reload is off", path.display()),
            };
            let local = hyprshell_core::config::local_path(&path);
            let _local = watch_file(&local, None, tx.clone()).map_err(|e| tracing::warn!("cannot watch {}: {e}", local.display()));
            tracing::info!("watching {} for changes", path.display());

            while rx.next().await.is_some() {
                // Coalesce the burst: wait until nothing arrives for a while.
                while tokio::time::timeout(CONFIG_QUIET, rx.next()).await.is_ok_and(|e| e.is_some()) {}
                // The link leads somewhere else now. Watched before it is
                // read, so that no change falls in between.
                let now = target(&path);
                if now != to {
                    match watch_file(&path, now.as_deref(), tx.clone()) {
                        Ok(w) => (watcher, to) = (w, now),
                        Err(e) => tracing::warn!("cannot watch {}: {e}", path.display()),
                    }
                }
                if out.send(Message::ConfigChanged).await.is_err() {
                    break;
                }
            }
            drop(watcher);
        })
    })
}

/// Tells `tx` of every change of the file, and of the file it links to: a
/// stowed config is a link, and its folder sees nothing of an edit. Watches the
/// folders, so that a save that puts a new file under the same name is seen.
pub fn watch_file(path: &Path, target: Option<&Path>, mut tx: mpsc::Sender<()>) -> notify::Result<notify::RecommendedWatcher> {
    let files: Vec<PathBuf> = std::iter::once(path).chain(target).map(Path::to_path_buf).collect();
    let dirs: Vec<PathBuf> = files.iter().filter_map(|f| f.parent()).map(Path::to_path_buf).collect();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| match res {
        Ok(ev) => {
            use notify::EventKind::*;
            if matches!(ev.kind, Create(_) | Modify(_) | Remove(_)) && ev.paths.iter().any(|p| files.contains(p)) {
                // A full channel already holds a pending reload.
                let _ = tx.try_send(());
            }
        }
        Err(e) => tracing::warn!("config watcher: {e}"),
    })?;
    for dir in &dirs {
        notify::Watcher::watch(&mut watcher, dir, notify::RecursiveMode::NonRecursive)?;
    }
    Ok(watcher)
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
    let frame = snip::capture_window(snip::runner(), id).map_err(|e| tracing::debug!("run: {e}")).ok()?;
    let frame = frame.crop(frame.middle(w, h));
    let whole = image::RgbImage::from_raw(frame.width, frame.height, frame.rgb)?;
    let small = image::DynamicImage::ImageRgb8(image::imageops::thumbnail(&whole, w, h));
    Some(small.into_rgba8().into_raw())
}

/// Load the file at start: a missing one is the default config, not an error.
/// For later see [`Config::again`].
pub fn load(path: &Path) -> Result<Config, String> {
    if !path.exists() {
        tracing::warn!("{} does not exist; using built-in defaults", path.display());
        return Ok(Config::default());
    }
    Config::load(path).map_err(|e| e.to_string())
}

/// Hyprland's event stream. Hyprland drops a client that falls 64 events
/// behind, so an EOF is not always Hyprland exiting.
pub fn hyprland_events() -> Subscription<Message> {
    Subscription::run(|| {
        let connect = || {
            let events = hypr::EventReader::connect().map_err(|e| e.to_string())?;
            let stop = events.stop().map_err(|e| e.to_string())?;
            // Whatever happened before was missed: any event that changes
            // workspaces makes the shell ask for the state again.
            let missed = std::iter::once(Ok(hypr::Event::Fullscreen(false)));
            // Nothing reacts to these. They stay on the reader's thread:
            // crossing into the loop would rebuild every widget tree.
            let mut focused = None;
            let used = move |event: &std::io::Result<hypr::Event>| {
                match event {
                    Ok(hypr::Event::Other { .. }) => false,
                    // It is said again with every new title.
                    Ok(hypr::Event::ActiveWindowAddress(window)) => window.is_some() && focused.replace(window.clone()) != Some(window.clone()),
                    Ok(hypr::Event::LayerOpened(namespace)) => namespace != crate::NAMESPACE,
                    _ => true,
                }
            };
            Ok((missed.chain(events.filter(used)), stop))
        };
        reader("hypr-events", connect, |event| event.map_or(Message::HyprDisconnected, Message::Hypr))
    })
}

/// The wallpaper's feed. Lines that come together are one message, and one
/// frame. Without the journal it is for the card `log`, which follows that by
/// itself.
pub fn feed(journal: bool) -> Subscription<Message> {
    Subscription::run_with(journal, |journal| {
        let journal = *journal;
        stream::channel(1, async move |mut out| {
            let (tx, mut rx) = mpsc::unbounded();
            let _stops = feed::listen(journal, move |line| drop(tx.unbounded_send(line)));
            while let Some(first) = rx.next().await {
                tokio::time::sleep(FEED_QUIET).await;
                let mut lines = vec![first];
                while let Ok(line) = rx.try_recv() {
                    lines.push(line);
                }
                if out.send(Message::Feed(lines)).await.is_err() {
                    break;
                }
            }
        })
    })
}

/// The journal for the card `log`, from its past on. The lines are in
/// [`feed::history`]; the message only says that there are new ones.
pub fn log() -> Subscription<Message> {
    Subscription::run(|| {
        stream::channel(1, async move |mut out| {
            let (tx, mut rx) = mpsc::unbounded();
            let _stop = feed::remember(move || drop(tx.unbounded_send(())));
            while rx.next().await.is_some() {
                tokio::time::sleep(FEED_QUIET).await;
                while rx.try_recv().is_ok() {}
                if out.send(Message::Logged).await.is_err() {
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

/// How fast the fans turn, once per second while their card is in sight.
pub fn fans() -> Subscription<Message> {
    Subscription::run(|| {
        stream::channel(1, async move |mut out| {
            let Ok(mut fans) = tokio::task::spawn_blocking(Fans::default).await else { return };
            loop {
                let Ok((back, speeds)) = tokio::task::spawn_blocking(move || {
                    let speeds = fans.read();
                    (fans, speeds)
                })
                .await
                else {
                    return;
                };
                fans = back;
                if out.send(Message::Fans(speeds)).await.is_err() {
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
        let connect = || {
            let reader = MediaReader::connect().map_err(|e| e.to_string())?;
            let stop = reader.stop();
            Ok((reader, stop))
        };
        reader("mpris", connect, |media| Message::Media(media.unwrap_or_default()))
    })
}

/// A cover on the web, fetched off the loop.
pub fn cover(url: String) -> Subscription<Message> {
    Subscription::run_with(url, |url| {
        let url = url.clone();
        stream::channel(1, async move |mut out| {
            let from = url.clone();
            let fetch = tokio::task::spawn_blocking(move || cover::fetch(&control::runner(), &from, &cover::folder()?));
            let _ = out.send(Message::Cover(url, fetch.await.ok().flatten())).await;
        })
    })
}

/// The wallpaper's picture, decoded once and cut for every size of output.
pub fn wallpaper(want: wall::Want) -> Subscription<Message> {
    Subscription::run_with(want, |want| {
        let want = want.clone();
        stream::channel(1, async move |mut out| {
            let of = want.clone();
            let made = tokio::task::spawn_blocking(move || {
                let start = Instant::now();
                let least = of.sizes.iter().fold((1, 1), |a, b| (a.0.max(b.0), a.1.max(b.1)));
                let picture = pictures::decode(&of.pic.path, least)?;
                let cut = |size: &(u32, u32)| (*size, Arc::new(Picture::new(*size, pictures::cover(&picture, *size).into_raw())));
                let all = of.sizes.iter().map(cut).collect();
                // The ones the menu shows for it.
                let inks = inks::of(&pictures::cover(&picture, SLAT));
                tracing::info!("wallpaper: {}x{} for {:?} in {:?}", picture.width(), picture.height(), of.sizes, start.elapsed());
                Ok((all, inks))
            });
            // An error here is a panic in a decoder: a file nobody can read.
            let made = made.await.unwrap_or_else(|e| Err(e.to_string()));
            let _ = out.send(Message::WallPicture(want, made)).await;
        })
    })
}

/// The pictures in this folder, now and after every change in it. A folder that
/// is not there is made.
pub fn wall_folder(folder: PathBuf) -> Subscription<Message> {
    Subscription::run_with(folder, |folder| {
        let folder = folder.clone();
        stream::channel(1, async move |mut out| {
            let (mut tx, mut rx) = mpsc::channel::<()>(1);
            let watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
                // Reading a file is an event too; only a change counts.
                if res.is_ok_and(|ev| !matches!(ev.kind, notify::EventKind::Access(_))) {
                    let _ = tx.try_send(());
                }
            });
            let mut watcher = match watcher {
                Ok(watcher) => watcher,
                Err(e) => return tracing::warn!("wallpaper: {e}"),
            };
            let dir = folder.clone();
            let Ok(made) = tokio::task::spawn_blocking(move || pictures::make(&dir)).await else { return };
            if let Err(e) = made {
                tracing::warn!("wallpaper: cannot make {}: {e}", folder.display());
                let _ = out.send(Message::WallFiles(Err("cannot be made"))).await;
                return;
            }
            if let Err(e) = notify::Watcher::watch(&mut watcher, &folder, notify::RecursiveMode::NonRecursive) {
                tracing::warn!("wallpaper: cannot watch {}: {e}", folder.display());
            }
            loop {
                let dir = folder.clone();
                let Ok(found) = tokio::task::spawn_blocking(move || pictures::list(&dir)).await else { return };
                let found = found.map_err(|e| {
                    tracing::warn!("wallpaper: {}: {e}", folder.display());
                    "cannot be read"
                });
                if out.send(Message::WallFiles(found)).await.is_err() || rx.next().await.is_none() {
                    return;
                }
                // A copy of many files says it many times.
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
        })
    })
}

/// The moment another wallpaper is to come.
pub fn wall_change(at: SystemTime) -> Subscription<Message> {
    Subscription::run_with(at, |at| {
        let at = *at;
        stream::channel(1, async move |mut out| {
            loop {
                // Not before now, which no timer can be set to; and a clock that
                // was set may end the sleep too early.
                until(at.max(SystemTime::now()) + TICK_MARGIN).await;
                if out.send(Message::WallChange).await.is_err() {
                    return;
                }
            }
        })
    })
}

/// The battery in this file, whenever UPower says that it changed.
pub fn battery(file: PathBuf) -> Subscription<Message> {
    Subscription::run_with(file, |file| {
        let file = file.clone();
        let connect = move || {
            let mut reader = BatteryReader::connect(file.clone()).map_err(|e| e.to_string())?;
            let stop = reader.stop().ok_or("it has no end")?;
            Ok((reader, stop))
        };
        reader("battery", connect, Message::Battery)
    })
}

/// The programs that block the shutdown, as logind says.
pub fn blockers() -> Subscription<Message> {
    Subscription::run(|| {
        let connect = || {
            let mut logind = Logind::connect().map_err(|e| e.to_string())?;
            let stop = logind.stop().ok_or("it has no end")?;
            Ok((logind, stop))
        };
        reader("logind", connect, |held| Message::QuitHeld(held.unwrap_or_default()))
    })
}

/// What runs, looked for again whenever pacman starts or ends a change.
pub fn package_lock() -> Subscription<Message> {
    Subscription::run(|| {
        stream::channel(1, async move |mut out| {
            let lock = session::pacman_lock();
            let Some(dir) = lock.parent().filter(|dir| dir.is_dir()).map(Path::to_path_buf) else { return };
            let (tx, mut rx) = mpsc::channel(1);
            let _watcher = match watch_file(&lock, None, tx) {
                Ok(watcher) => watcher,
                Err(e) => return tracing::warn!("cannot watch {}: {e}", dir.display()),
            };
            while rx.next().await.is_some() {
                let Ok(found) = tokio::task::spawn_blocking(session::running).await else { return };
                if out.send(Message::QuitFound(found)).await.is_err() {
                    return;
                }
            }
        })
    })
}

/// How many games run, as GameMode's daemon counts them.
pub fn games() -> Subscription<Message> {
    if !GameReader::allowed() {
        return Subscription::none();
    }
    Subscription::run(|| {
        let connect = || {
            let reader = GameReader::connect().map_err(|e| e.to_string())?;
            let stop = reader.stop();
            Ok((reader, stop))
        };
        reader("games", connect, Message::Games)
    })
}

/// The power profile, whoever turns it.
pub fn power() -> Subscription<Message> {
    Subscription::run(|| {
        let connect = || {
            let reader = PowerReader::connect().map_err(|e| e.to_string())?;
            let stop = reader.stop();
            Ok((reader, stop))
        };
        reader("power", connect, |power| Message::PowerRead(power.flatten()))
    })
}

/// The icons of other programs and their menus. The host blocks on the
/// session bus; it is one only while this subscription lives.
pub fn tray() -> Subscription<Message> {
    Subscription::run(|| {
        let connect = || {
            let host = tray::Host::connect().map_err(|e| e.to_string())?;
            let stop = host.stop();
            Ok((host, stop))
        };
        reader("tray", connect, Message::Tray)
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
    connect: impl Fn() -> Result<(R, Stop), String> + Send + 'static,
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

/// The sound server, with the volumes of the apps where something shows them.
pub fn audio(apps: bool) -> Subscription<Message> {
    Subscription::run_with(("audio", apps), |(_, apps)| {
        let apps = *apps;
        let connect = move || {
            let reader = AudioReader::connect(Box::new(control::runner()), apps).map_err(|e| format!("pactl: {e}"))?;
            let stop = reader.stop();
            Ok((reader, stop))
        };
        reader("audio", connect, Message::Audio)
    })
}

/// How loud the output in use is, each second while something plays.
pub fn loudness() -> Subscription<Message> {
    Subscription::run(|| reader("loudness", Listener::connect, Message::Heard))
}

/// The fields that a finger gave the focus, for the on-screen keyboard.
pub fn touches(devices: Vec<PathBuf>) -> Subscription<Message> {
    Subscription::run_with(devices, |devices| {
        let devices = devices.clone();
        let connect = move || Touches::connect(&devices);
        reader("touch", connect, Message::OskTouched)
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

/// The polkit agent of the session, on a thread of its own: it blocks until
/// polkit or a helper says something. Another agent that has the session
/// keeps it; a new `attempt` asks again. It ends when the shell drops the
/// door it was handed.
// shortcut: does not end when the system bus itself dies, which ends the
// session anyway.
pub fn polkit(attempt: u32) -> Subscription<Message> {
    Subscription::run_with(attempt, |_| {
        stream::channel(8, async move |mut out| {
            let (mut tx, mut rx) = mpsc::channel(8);
            std::thread::Builder::new()
                .name("polkit-events".into())
                .spawn(move || {
                    let mut send = move |message| iced::futures::executor::block_on(tx.send(message));
                    let events = match polkit::Door::open() {
                        Ok((door, events)) => {
                            tracing::info!("polkit: this shell is the agent of session {}", door.session());
                            let _ = send(Message::PolkitDoor(Some(door)));
                            events
                        }
                        Err(e) => return tracing::warn!("no polkit agent: {e}; `hyprshellctl reload` tries again"),
                    };
                    for event in events {
                        let focused = matches!(event, polkit::Event::Begin(_)).then(hypr::ask_focused_monitor).flatten();
                        if send(Message::Polkit(event, focused)).is_err() {
                            return;
                        }
                    }
                    let _ = send(Message::PolkitDoor(None));
                })
                .expect("spawn polkit thread");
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

/// One message at this moment, for the clocks of the agenda: what they show
/// next has a moment of its own.
pub fn beat(at: SystemTime) -> Subscription<Message> {
    Subscription::run_with(at, |at| {
        let at = *at;
        stream::channel(1, async move |mut out| {
            loop {
                until(at).await;
                // Said also when the clock was only set to another time.
                if out.send(Message::Beat).await.is_err() || SystemTime::now() >= at {
                    return;
                }
            }
        })
    })
}

/// Pending updates: a moment after the start, then on a long timer, and once
/// pacman has been quiet for a moment, whoever started it.
pub fn updates(minutes: u32) -> Subscription<Message> {
    /// For the whole process: the bar shown again, or a config read again,
    /// starts this stream anew and must not count anew.
    static LAST: Mutex<Option<(Instant, Updates)>> = Mutex::new(None);
    fn last() -> MutexGuard<'static, Option<(Instant, Updates)>> {
        LAST.lock().unwrap_or_else(PoisonError::into_inner)
    }
    Subscription::run_with(minutes, |minutes| {
        let every = Duration::from_secs(u64::from(*minutes) * 60);
        stream::channel(1, async move |mut out| {
            let lock = session::pacman_lock();
            let (tx, mut changes) = mpsc::channel(1);
            // Without pacman there is no such folder, and nothing to wait for.
            let _watcher = watch_file(&lock, None, tx.clone()).map_err(|e| tracing::debug!("cannot watch {}: {e}", lock.display()));
            let mut due = updates::next(*last(), every, Instant::now());
            loop {
                if tokio::time::timeout_at(due.into(), changes.next()).await.is_ok() {
                    // The lock comes and goes several times in one upgrade.
                    due = Instant::now() + if lock.exists() { every } else { updates::SOON };
                    continue;
                }
                let Ok(found) = tokio::task::spawn_blocking(Updates::check).await else { return };
                tracing::info!("updates: {found:?}");
                *last() = Some((Instant::now(), found));
                due = updates::next(*last(), every, Instant::now());
                if out.send(Message::Updates(found)).await.is_err() {
                    return;
                }
            }
        })
    })
}

/// Less than `hyprshellctl healthcheck` waits, so that it hears why.
const HEALTH_WAIT: Duration = Duration::from_secs(3);

/// The `hyprshellctl` server: one line per connection, `ok` or `err ...` back.
pub fn ctl_server() -> Subscription<Message> {
    Subscription::run(|| {
        stream::channel(8, async move |mut out| {
            let (tx, mut rx) = mpsc::channel::<Message>(8);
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
                            Ok(_) => match line.parse::<Command>().inspect(|c| feed::say("hyprshellctl", c.as_str())) {
                                // The loop itself has to say this one.
                                Ok(Command::Healthcheck(_)) => {
                                    let (answer, said) = std::sync::mpsc::channel();
                                    match iced::futures::executor::block_on(tx.send(Message::Health(answer))) {
                                        Ok(()) => said.recv_timeout(HEALTH_WAIT).unwrap_or_else(|_| ctl::reply_err("the shell's loop hangs")),
                                        Err(_) => return,
                                    }
                                }
                                Ok(cmd) => match iced::futures::executor::block_on(tx.send(Message::Ctl(cmd))) {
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
            while let Some(message) = rx.next().await {
                if out.send(message).await.is_err() {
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

/// Sleeps until the wall clock says `at`. Tokio's timers stand still while the
/// machine sleeps; this one is over at once when `at` passed meanwhile. It is
/// over early when somebody sets the clock: look at it again then.
async fn until(at: SystemTime) {
    use rustix::time::{Itimerspec, TimerfdClockId, TimerfdFlags, TimerfdTimerFlags, Timespec, timerfd_create, timerfd_settime};
    let timer = || {
        let fd = timerfd_create(TimerfdClockId::Realtime, TimerfdFlags::NONBLOCK | TimerfdFlags::CLOEXEC)?;
        let since = at.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
        let once = Itimerspec {
            it_interval: Timespec { tv_sec: 0, tv_nsec: 0 },
            it_value: Timespec { tv_sec: since.as_secs() as i64, tv_nsec: since.subsec_nanos().into() },
        };
        timerfd_settime(&fd, TimerfdTimerFlags::ABSTIME | TimerfdTimerFlags::CANCEL_ON_SET, &once)?;
        tokio::io::unix::AsyncFd::with_interest(fd, tokio::io::Interest::READABLE)
    };
    let over = match timer() {
        Ok(fd) => fd.readable().await.map(|_| ()),
        Err(e) => Err(e),
    };
    if let Err(e) = over {
        tracing::warn!("no timer on the wall clock: {e}");
        tokio::time::sleep(at.duration_since(SystemTime::now()).unwrap_or_default().max(TICK_MARGIN)).await;
    }
}

/// One message per wall-clock minute, on the boundary.
pub fn ticks() -> Subscription<Message> {
    Subscription::run(|| {
        stream::channel(1, async move |mut out| {
            loop {
                // A hair past the boundary so a timer that wakes exactly on
                // time never reads the old minute.
                until(SystemTime::now() + ClockTime::now().until_next_minute() + TICK_MARGIN).await;
                if out.send(Message::Tick).await.is_err() {
                    return;
                }
            }
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_sleeps_until_the_wall_clock_says_so() {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        for (ahead, least) in [(200, 200), (0, 0)] {
            let start = Instant::now();
            let at = SystemTime::now() + Duration::from_millis(ahead);
            runtime.block_on(async { tokio::time::timeout(Duration::from_secs(2), until(at)).await }).expect("it ends");
            let took = start.elapsed();
            assert!(took >= Duration::from_millis(least) && took < Duration::from_millis(least + 100), "{took:?}");
            assert!(SystemTime::now() >= at);
        }
    }

    #[test]
    fn an_edit_behind_a_linked_config_is_seen() {
        let dir = std::env::temp_dir().join(format!("hyprshell-watch-{}", std::process::id()));
        let (link, real) = (dir.join("config/hyprshell.toml"), dir.join("dots/hyprshell.toml"));
        for file in [&link, &real] {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        }
        std::fs::write(&real, "").unwrap();
        std::os::unix::fs::symlink("../dots/hyprshell.toml", &link).unwrap();
        let (tx, mut rx) = mpsc::channel(8);
        let _watcher = watch_file(&link, std::fs::canonicalize(&link).ok().as_deref(), tx).unwrap();
        let mut seen = || {
            std::thread::sleep(Duration::from_millis(100));
            std::iter::from_fn(|| rx.try_recv().ok()).count() > 0
        };
        std::fs::write(dir.join("dots/other.toml"), "x").unwrap();
        let other = seen();
        std::fs::write(&real, "[swirl]\n").unwrap();
        let edited = seen();
        std::fs::rename(dir.join("dots/other.toml"), &real).unwrap();
        let replaced = seen();
        std::fs::remove_file(&link).unwrap();
        let unlinked = seen();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!((other, edited, replaced, unlinked), (false, true, true, true));
    }
}

//! `hyprshell lock`: the lock screen, a process of its own. It is the same
//! executable as the shell, so it shares the palette, the fonts, the plates,
//! the paint and the marks without anything being moved; it shares no state
//! with a running shell, needs none to run, and neither takes the other down.
//!
//! The order, and why:
//! 1. Before anything of Wayland: only one lock at a time (a file lock), the
//!    user's name, the PAM service. What cannot work is refused here, while
//!    the session is still open, and never after it is locked.
//! 2. A still of every output (`grim`, in memory only), for under the dots.
//! 3. `ext-session-lock-v1` through `iced_exwlshell`'s daemon: one lock
//!    surface per output, also for one that comes later. Nothing is checked
//!    before the compositor says `locked`; if it says `finished` instead
//!    (another locker has the session), this process leaves at once.
//! 4. Keys go to `hyprshell_core::lock`, a password goes to the
//!    [`Authenticator`] on a blocking thread, its verdict comes back.
//! 5. Only `Verdict::Right` for a check that was asked leads on: an overlay
//!    surface per output takes over the picture, `unlock_and_destroy` is
//!    sent, the exit plays on the overlays, the process ends.
//!
//! What must never happen: an unlock without step 5. `iced::exit()` unlocks
//! a locked session (exwlshellev 0.21.4, `Request::Exit`), so it is called in
//! one place, [`App::after`], behind `Lock::gone`. Every other end of this
//! process (a refusal, a panic, a signal, a lost connection, a dead GPU) is
//! the process dying with the lock object alive, and the compositor then
//! keeps the session locked. Panics abort: no destructor runs.

mod dots;
mod look;
#[cfg(not(feature = "lock-stand-in-that-protects-nothing"))]
mod pam;
#[cfg(feature = "lock-stand-in-that-protects-nothing")]
mod stand_in;

use crate::freeze::Frozen;
use hyprshell_core::battery::Handover;
use hyprshell_core::game_mode;
use hyprshell_core::living::{self, Drawn, Field};
use hyprshell_core::feed::Line;
use hyprshell_core::lock::faillock::Record;
use hyprshell_core::lock::jokes::Jokes;
use hyprshell_core::clock::ClockTime;
use hyprshell_core::config::{self, Config, Look, SwirlMode};
use hyprshell_core::lock::readings::{Info, Vitals, readings, shown_on};
use hyprshell_core::lock::{self as core, Authenticator, Key, Lock, LockView, Password, Verdict, place};
use crate::cd;
use hyprshell_core::cd::{CASE, COVER, Cd, CdView, Disc};
use hyprshell_core::media::{self, Cover, Do, Media, MediaReader, Playback, PlayerView};
use hyprshell_core::system;
use hyprshell_core::view::{PAINT_PERIOD, PAINT_SPEED};
use hyprshell_core::vitals::fans::{Fans, Speeds};
use hyprshell_core::vitals::trace::STEP_MS;
use hyprshell_core::little::Secret;
use hyprshell_core::theme::Palette;
use hyprshell_core::{hypr, snip};
use iced::{Color, Element, Subscription, Task, window};
use iced_exwlshell::redraw::Scope;
use iced_exwlshell::reexport::{Anchor, KeyboardInteractivity, Layer, LayerSize, NewLayerShellSettings, OutputOption};
use iced_exwlshell::settings::{ExWlSettings, LayerShellSettings, StartMode};
use iced_exwlshell::to_exwlshell_message;
use iced_wayland_subscriber::shell::{ShellEvent, ShellReceiver, ShellType};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The process's name, for `pkill -x` and `pgrep -x`: not the shell's.
pub const COMM: &str = "hyprshell-lock";
/// A build that takes a fixed word in place of the password.
pub const STAND_IN: bool = cfg!(feature = "lock-stand-in-that-protects-nothing");
/// Where a stand-in build may start: this names the compositor of the bench.
const BENCH: &str = "HYPRSHELL_LOCK_BENCH";
/// The exit's surfaces are of the shell's kind: the user's rule for them
/// (`no_anim`) holds.
const NAMESPACE: &str = "hyprshell";
/// The stills are not waited for longer: a lock that comes late is worse
/// than one without a picture. An output without one gets plain ground.
const STILLS: Duration = Duration::from_millis(50);
/// The exit's surfaces get this long to show up before the session is
/// unlocked without them.
const HAND_OVER: Duration = Duration::from_millis(150);
/// Their first frame is on its way this long after they opened.
const FIRST_FRAME: Duration = Duration::from_millis(20);
/// The knob stays where the hand put it for this long, whatever the player says.
const HAND: Duration = Duration::from_secs(1);
/// More lines than an output has room for.
const JOKES: usize = 30;
const MOTION_FRAME: Duration = Duration::from_micros(8333);
const TICK_MARGIN: Duration = Duration::from_millis(2);

/// A stand-in build starts only on the bench, and says what it is. True when
/// this is one. Called before anything else, whatever the shell is asked to do.
pub fn guard() -> bool {
    if !STAND_IN {
        return false;
    }
    let here = std::env::var("HYPRLAND_INSTANCE_SIGNATURE").unwrap_or_default();
    if here.is_empty() || std::env::var(BENCH).unwrap_or_default() != here {
        eprintln!("hyprshell: this is a TEST BUILD whose lock protects nothing. It starts only on its bench ({BENCH} must name this compositor) and does not start here.");
        std::process::exit(3);
    }
    eprintln!("hyprshell: TEST BUILD. Its lock takes a fixed word in place of the password and PROTECTS NOTHING.");
    true
}

#[cfg(feature = "lock-stand-in-that-protects-nothing")]
fn authenticator(_config: &Config, _user: String) -> Result<Arc<dyn Authenticator>, String> {
    tracing::warn!("lock: TEST BUILD, a fixed word opens it: this protects nothing");
    Ok(Arc::new(stand_in::StandIn::default()))
}

#[cfg(not(feature = "lock-stand-in-that-protects-nothing"))]
fn authenticator(config: &Config, user: String) -> Result<Arc<dyn Authenticator>, String> {
    // A bench must not lock the machine it runs on, and must never ask PAM:
    // three misses lock the account. It uses a build with the stand-in.
    if hyprshell_core::control::dry_run() {
        return Err("this is a dry run: nothing is locked and PAM is not asked".into());
    }
    // PAM takes its `other` service for one that is missing, which lets
    // nobody in: a lock nobody could open.
    let service = config.lock.pam.clone();
    if !std::path::Path::new("/etc/pam.d").join(&service).is_file() {
        return Err(format!("/etc/pam.d/{service} does not exist: set [lock] pam to a service that does"));
    }
    Ok(Arc::new(pam::Pam { service, user }))
}

/// The name PAM is asked about: the one the process runs as, whatever the
/// environment says.
fn user() -> Result<String, String> {
    let uid = rustix::process::getuid().as_raw();
    let passwd = std::fs::read_to_string("/etc/passwd").map_err(|e| format!("/etc/passwd: {e}"))?;
    core::user_of(&passwd, uid).map(str::to_string).ok_or_else(|| format!("no user with id {uid} in /etc/passwd"))
}

/// `None`: another lock runs. The file stays locked for as long as it is held.
fn only_one() -> Option<Option<std::fs::File>> {
    let dir = hypr::instance_dir().ok().or_else(|| std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from))?;
    let file = std::fs::File::options().create(true).append(true).open(dir.join(".hyprshell-lock.lock")).ok()?;
    match rustix::fs::flock(&file, rustix::fs::FlockOperation::NonBlockingLockExclusive) {
        Ok(()) => Some(Some(file)),
        Err(rustix::io::Errno::WOULDBLOCK) => Some(None),
        Err(_) => None,
    }
}

/// Every output as it is now, in memory and nowhere else. Whatever is not
/// there in time is left out: its ground is then flat from the start.
fn stills(monitors: &[hypr::Monitor]) -> BTreeMap<String, Arc<Frozen>> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    let (tx, rx) = std::sync::mpsc::channel();
    let mut grims = Vec::new();
    let until = Instant::now() + STILLS;
    for name in monitors.iter().filter(|m| !m.disabled).map(|m| m.name.clone()) {
        // grim only looks, so it runs in a dry run too.
        let grim = Command::new("grim").args(["-o", &name, "-t", "ppm", "-"]).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
        let Ok(mut grim) = grim else { continue };
        let (Some(mut out), tx) = (grim.stdout.take(), tx.clone()) else { continue };
        grims.push(grim);
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = out.read_to_end(&mut bytes);
            let _ = tx.send((name, snip::Frame::ppm(&bytes)));
        });
    }
    drop(tx);
    let mut stills = BTreeMap::new();
    while let Ok((name, frame)) = rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
        match frame {
            Some(frame) => drop(stills.insert(name, Arc::new(Frozen::new(frame)))),
            None => tracing::warn!("lock: no still of {name}"),
        }
    }
    // An output that draws no frame (a monitor that is off) never answers,
    // and its grim would wait for ever.
    for mut grim in grims {
        let _ = grim.kill();
        let _ = grim.wait();
    }
    stills
}

/// Leave without having locked, or because the compositor took the lock
/// away. Never an unlock: the process ends and sends nothing.
fn refuse(why: &str) -> ! {
    tracing::error!("lock: {why}");
    eprintln!("hyprshell lock: {why}");
    std::process::exit(1)
}

/// `preview`: the same picture on ordinary layer surfaces, with nothing
/// locked. Only a stand-in build has it.
pub fn run(preview: bool) -> iced_exwlshell::Result {
    if preview && !STAND_IN {
        refuse("lock-preview exists in a test build only");
    }
    // libwayland prints every event with this set, key codes among them:
    // the password, key by key, on stderr. Not in a build that protects.
    if !STAND_IN {
        // SAFETY: nothing has started a thread yet.
        unsafe { std::env::remove_var("WAYLAND_DEBUG") };
    }
    let instance = match only_one() {
        Some(Some(file)) => Some(file),
        Some(None) => {
            tracing::info!("lock: one is running already");
            return Ok(());
        }
        // The compositor refuses a second lock by itself.
        None => None,
    };
    let config_path = Config::default_path();
    let config = crate::subscriptions::load(&config_path).unwrap_or_else(|e| {
        tracing::error!("{e}");
        Config::default()
    });
    let auth = user().and_then(|user| authenticator(&config, user)).unwrap_or_else(|why| refuse(&why));
    // `pkill -x hyprshell` must not end the lock, and the other way round.
    let _ = std::fs::write("/proc/self/comm", COMM);
    // A panic ends the process on the spot. Unwinding would run destructors
    // of the toolkit with the session locked; none of them unlocks today,
    // and this keeps it so whatever they do tomorrow.
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        default(info);
        std::process::abort();
    }));
    crate::grain::set_pace(config.motion.pace().controls);
    let monitors = hypr::monitors().unwrap_or_default();
    let main = monitors.iter().find(|m| m.focused).map(|m| m.name.clone());
    let started = Instant::now();
    let stills = stills(&monitors);
    tracing::info!("lock: {} stills in {} ms, asking the compositor", stills.len(), started.elapsed().as_millis());

    // Nothing typed here may ever reach the clipboard, and nothing is pasted.
    iced_exwlshell::disable_clipboard();
    let (shell_broadcast, shell_events) = iced_exwlshell::shell::channel();
    let boot = move || {
        // Held until the process ends.
        let _ = &instance;
        App::boot(config.clone(), config_path.clone(), auth.clone(), main.clone(), stills.clone(), shell_events.clone(), preview)
    };
    iced_exwlshell::daemon(boot, NAMESPACE, App::update, App::view)
        .style(|_, theme: &iced::Theme| iced::theme::Style { background_color: Color::TRANSPARENT, text_color: theme.palette().text })
        .subscription(App::subscription)
        .redraw_scope(|message: &Message| match message {
            Message::Redraw => Scope::All,
            _ => Scope::None,
        })
        .wl_settings(ExWlSettings {
            layer_settings: LayerShellSettings { start_mode: StartMode::Background, ..Default::default() },
            shell_broadcast,
            ..Default::default()
        })
        .font(include_bytes!("../../assets/fonts/SlateGrid-Regular.ttf").as_slice())
        .font(include_bytes!("../../assets/fonts/SlateDots-Regular.ttf").as_slice())
        .font(include_bytes!("../../assets/fonts/GemunuLibre-Regular.ttf").as_slice())
        .font(include_bytes!("../../assets/fonts/GemunuLibre-SemiBold.ttf").as_slice())
        .run()
}

/// A key, as the lock takes it.
#[derive(Clone)]
pub enum Stroke {
    /// What the key types. `Secret` is not printed.
    Text(Secret),
    Backspace,
    Clear,
    Enter,
    /// Caps lock went down or up: ask what it is now.
    Caps,
}

#[to_exwlshell_message]
#[derive(Clone)]
pub enum Message {
    Shell(ShellEvent),
    Opened(window::Id),
    Closed(window::Id),
    Stroke(Stroke),
    Verdict(Verdict),
    Caps(Option<bool>),
    /// The day and night button.
    Mode,
    /// The config file has the look.
    Saved,
    /// What the machine says now.
    Vitals(Vec<core::readings::Reading>, Speeds),
    /// The heartbeats go one step on.
    Beat,
    /// What plays.
    Media(media::Playing),
    /// The picture of this cover, or none that can be shown.
    Cover(Cover, Option<iced::widget::image::Handle>),
    /// The cover cut round, or why it cannot be.
    Disc(Disc, cd::Made),
    /// The pointer is over the player, or no more.
    Peek(bool),
    /// One of the player's three controls.
    Player(Do),
    /// The knob of the player's line: to this part of the track, or by so
    /// many steps of the wheel.
    Seek(f32),
    SeekBy(f32),
    /// The player was told.
    Told,
    /// The machine hibernates soon, or no longer does: the shell says so.
    Battery(Option<Handover>),
    /// Game mode went on or off.
    Gaming(bool),
    /// The record of failures blocks the account no more.
    Cleared,
    /// What the compositor says of its monitors, asked once a minute.
    Monitors(Vec<hypr::Monitor>),
    /// Somebody moved the pointer while the monitors were off.
    Stir,
    /// Time has passed: a frame of motion or of the paint, a wake.
    Frame,
    /// The picture changed: every surface is drawn again.
    Redraw,
}

/// Nothing of a message is ever printed: a key is a letter of the password.
impl std::fmt::Debug for Message {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("lock::Message")
    }
}

struct Surface {
    output: Option<String>,
    /// One of the exit's, not a lock surface.
    exit: bool,
    opened: Option<Duration>,
}

/// The way out, once the password was right.
#[derive(Clone, Copy, PartialEq)]
enum Exit {
    No,
    /// The overlays are being opened; unlock at `until` at the latest.
    Opening { until: Duration },
    /// `unlock_and_destroy` is sent. The exit plays.
    Playing,
    /// The exit has played and the process was told to end.
    Gone,
}

/// Everything a surface shows; a change is a redraw.
#[derive(Clone, PartialEq)]
struct Shown {
    view: LockView,
    palette: Palette,
    swirl: SwirlMode,
    date: String,
    time: String,
    uptime: String,
    mode: &'static str,
    vitals: Vitals,
    player: Option<look::Player>,
    cd: Option<CdView>,
    /// `hibernates in 42 s`.
    battery: Option<String>,
    jokes: Vec<Line>,
    /// The dot field of each output.
    dots: BTreeMap<String, Arc<Drawn>>,
}

/// The hand on the player's line. One order at a time: the knob follows the
/// hand, the player the last place it named.
#[derive(Default)]
struct Seeking {
    busy: bool,
    next: Option<Duration>,
    /// Where the hand put the knob, and until when that counts for more than
    /// what the player says.
    hand: Option<(f32, Duration)>,
}

struct App {
    lock: Lock,
    config: Config,
    config_path: PathBuf,
    auth: Arc<dyn Authenticator>,
    shell_events: ShellReceiver,
    preview: bool,
    epoch: Instant,
    /// Connected outputs: wl_registry global name -> output name.
    outputs: BTreeMap<u32, String>,
    surfaces: BTreeMap<window::Id, Surface>,
    /// The output that had the focus: the one with the field.
    main: Option<String>,
    /// The outputs whose ground comes as dots, and what they grow over until
    /// it is flat.
    stills: BTreeMap<String, Option<Arc<Frozen>>>,
    exit: Exit,
    shown: Option<Shown>,
    /// When the clock shows another minute, on the app's own time.
    minute: Duration,
    /// The look is being written; it changed again meanwhile.
    saving: (bool, bool),
    /// Something moves from frame to frame, as of the last message. Decided
    /// with the picture, at the same instant: decided a moment later, the
    /// last frame of a motion would never be asked for.
    moving: bool,
    /// When the picture changes by itself the next time.
    wake: Option<Duration>,
    vitals: Vitals,
    /// How many columns the heartbeats of each surface have, as its view
    /// found them: the view knows the size, the state does not.
    widths: Mutex<BTreeMap<window::Id, usize>>,
    /// The player that counts, and its picture.
    media: Option<(Media, Option<iced::widget::image::Handle>)>,
    /// The player in the column's paint, and the cover on it.
    cd: Cd,
    discs: Vec<cd::Cut>,
    seeking: Seeking,
    /// The first frame was built: the arrival's time runs.
    begun: bool,
    /// Every monitor is off: nothing is measured, nothing moves.
    asleep: bool,
    /// The countdown the shell told of.
    handover: Option<Handover>,
    /// The dot field of each output, and when they went on last.
    fields: BTreeMap<String, Field>,
    dotted: Duration,
    jokes: Jokes,
    /// Game mode is on: they stand still.
    gaming: bool,
    /// Where failures are counted.
    record: Option<Record>,
}

impl App {
    fn boot(
        config: Config,
        config_path: PathBuf,
        auth: Arc<dyn Authenticator>,
        main: Option<String>,
        stills: BTreeMap<String, Arc<Frozen>>,
        shell_events: ShellReceiver,
        preview: bool,
    ) -> (Self, Task<Message>) {
        let epoch = Instant::now();
        let record = auth.record();
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64) ^ u64::from(std::process::id());
        let mut lock = Lock::new(Duration::ZERO, config.motion.pace(), seed).with_shapes(config.lock.shapes.names());
        if preview {
            lock.locked();
        }
        let app = Self {
            lock,
            config,
            config_path,
            auth,
            shell_events,
            preview,
            epoch,
            outputs: BTreeMap::new(),
            surfaces: BTreeMap::new(),
            main,
            stills: stills.into_iter().map(|(name, still)| (name, Some(still))).collect(),
            exit: Exit::No,
            shown: None,
            minute: Duration::ZERO,
            saving: (false, false),
            moving: true,
            wake: None,
            vitals: Vitals::default(),
            widths: Mutex::default(),
            media: None,
            cd: Cd::default(),
            discs: Vec::new(),
            seeking: Seeking::default(),
            begun: false,
            asleep: false,
            handover: None,
            fields: BTreeMap::new(),
            dotted: Duration::ZERO,
            jokes: Jokes::new(include_str!("../../assets/lock-feed.txt")),
            gaming: game_mode::mark().is_some_and(|path| path.exists()),
            record,
        };
        // The lock is asked for with the first message; its surfaces follow.
        let ask = if preview { Task::none() } else { Task::done(Message::Lock) };
        (app, ask)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        // A redraw is the answer to a change, not a change: looking again
        // would find the paint a moment further and ask for the next one.
        if matches!(message, Message::Redraw) {
            return Task::none();
        }
        let now = self.epoch.elapsed();
        self.lock.advance(now);
        if !self.begun && !self.surfaces.is_empty() {
            // Without the dots nothing arrives, so there is nothing to wait for.
            self.begun = dots::DRAWN.load(std::sync::atomic::Ordering::Relaxed) || self.config.motion.decor_ms == 0;
            self.lock.begin(now);
        }
        let task = match message {
            Message::Shell(event) => self.shell(event, now),
            Message::Opened(id) => {
                if let Some(surface) = self.surfaces.get_mut(&id) {
                    surface.opened = Some(now);
                }
                self.shown = None;
                Task::none()
            }
            Message::Closed(id) => {
                self.surfaces.remove(&id);
                self.widths().remove(&id);
                Task::none()
            }
            Message::Vitals(now, fans) => {
                self.vitals.set(now);
                self.vitals.fans = hyprshell_core::vitals::fans::named(fans, &self.config.fans);
                Task::none()
            }
            Message::Beat => {
                self.vitals.step();
                Task::none()
            }
            Message::Media(playing) => {
                // As in the bar: a player with a title, or none.
                let current = playing.current().filter(|m| m.title.as_deref().is_some_and(|t| !t.trim().is_empty())).cloned();
                let same = self.media.take().filter(|(old, _)| current.as_ref().is_some_and(|m| m.cover == old.cover));
                let new = if same.is_none() { current.as_ref().and_then(|m| m.cover.clone()) } else { None };
                // One on the web comes by `awaited`.
                let file = |cover| if let Cover::File(path) = cover { Some(path) } else { None };
                self.media = current.map(|m| (m, same.and_then(|(_, picture)| picture)));
                new.and_then(file).map_or_else(Task::none, |path| {
                    blocking(move || {
                        let picture = crate::music::picture(&path);
                        Message::Cover(Cover::File(path), picture)
                    })
                })
            }
            Message::Cover(cover, picture) => {
                if let Some((m, shown)) = &mut self.media
                    && m.cover.as_ref() == Some(&cover)
                {
                    *shown = picture;
                }
                Task::none()
            }
            Message::Peek(on) => {
                self.cd.peek(on, self.epoch.elapsed());
                Task::none()
            }
            Message::Disc(disc, made) => {
                if let Err(e) = &made {
                    tracing::warn!("lock: a cover cannot be cut: {e}");
                }
                if self.cd.came(disc.clone(), matches!(made, Ok(Some(_))), self.epoch.elapsed()) {
                    cd::keep(&mut self.discs, disc, made, &self.cd);
                }
                Task::none()
            }
            Message::Player(what) => match (&self.media, what) {
                // The three controls and nothing else: never `Raise`.
                (Some((player, _)), Do::PlayPause | Do::Next | Do::Previous) => tell(player.clone(), what).map(|()| Message::Frame),
                _ => Task::none(),
            },
            Message::Seek(part) => self.seek(|_, length| length.mul_f32(part.clamp(0.0, 1.0)), now),
            Message::SeekBy(steps) => self.seek(|at, _| Duration::from_secs_f32((at.as_secs_f32() + steps).max(0.0)), now),
            Message::Told => {
                self.seeking.busy = false;
                match (self.seeking.next.take(), &self.media) {
                    (Some(to), Some((player, _))) => {
                        self.seeking.busy = true;
                        tell(player.clone(), Do::Seek(to)).map(|()| Message::Told)
                    }
                    _ => Task::none(),
                }
            }
            Message::Stroke(Stroke::Caps) => blocking(hypr::caps_lock).map(Message::Caps),
            Message::Monitors(monitors) => {
                self.asleep = core::asleep(&monitors);
                Task::none()
            }
            Message::Stir => {
                self.asleep = false;
                Task::none()
            }
            Message::Battery(handover) => {
                self.handover = handover;
                Task::none()
            }
            Message::Gaming(on) => {
                self.gaming = on;
                Task::none()
            }
            Message::Cleared => {
                tracing::info!("lock: the account takes a password again");
                self.lock.cleared();
                Task::none()
            }
            Message::Stroke(stroke) => {
                self.asleep = false;
                let asked = match stroke {
                    Stroke::Text(mut text) => {
                        let asked = self.lock.key(Key::Text(&text.0), now);
                        text.wipe();
                        asked
                    }
                    Stroke::Backspace => self.lock.key(Key::Backspace, now),
                    Stroke::Clear => self.lock.key(Key::Clear, now),
                    Stroke::Enter | Stroke::Caps => self.lock.key(Key::Enter, now),
                };
                asked.map_or_else(Task::none, |password| self.check(password))
            }
            Message::Verdict(verdict) => {
                let right = self.lock.verdict(verdict, now);
                // What the caption says, never what was typed.
                let caption = self.lock.view(now).warn;
                tracing::info!("lock: {verdict:?}, caption {caption:?}");
                if right { self.hand_over(now) } else { Task::none() }
            }
            Message::Caps(on) => {
                if let Some(on) = on {
                    self.lock.set_caps(on);
                }
                Task::none()
            }
            Message::Mode => {
                core::press_mode(&mut self.config.colors);
                self.save()
            }
            Message::Saved => {
                let again = std::mem::take(&mut self.saving).1;
                if again { self.save() } else { Task::none() }
            }
            Message::Frame | Message::Redraw => Task::none(),
            // The toolkit's own: they never reach here.
            _ => Task::none(),
        };
        Task::batch([task, self.after(now)])
    }

    fn shell(&mut self, event: ShellEvent, now: Duration) -> Task<Message> {
        match event {
            ShellEvent::OutputAdded(info) | ShellEvent::OutputUpdated(info) => {
                let name = info.name.clone().unwrap_or_else(|| format!("output-{}", info.id));
                let new = self.outputs.insert(info.id, name.clone()).is_none();
                tracing::info!("lock: output {name}");
                // The exit is under way: an output that comes now gets its part of it.
                match new && (self.preview || self.exit != Exit::No) {
                    true => self.overlay(info.id, name, self.preview),
                    false => Task::none(),
                }
            }
            ShellEvent::OutputRemoved(info) => {
                // Its surface is closed by the compositor; nothing else goes.
                if let Some(name) = self.outputs.remove(&info.id) {
                    tracing::info!("lock: output {name} removed");
                }
                Task::none()
            }
            ShellEvent::NewShell(info) if info.shell == ShellType::SessionLock => {
                self.surfaces.entry(info.window).or_insert(Surface { output: None, exit: false, opened: None });
                // A surface that comes while all stands still is drawn too.
                self.shown = None;
                Task::none()
            }
            ShellEvent::WindowOutputChanged { window, output } => {
                if let Some(surface) = self.surfaces.get_mut(&window) {
                    surface.output = output.and_then(|o| o.name.clone());
                    tracing::info!("lock: a surface on {:?}", surface.output);
                    self.shown = None;
                }
                Task::none()
            }
            ShellEvent::Locked => {
                tracing::info!("lock: the compositor says locked, {} ms after the start", now.as_millis());
                self.lock.locked();
                blocking(hypr::caps_lock).map(Message::Caps)
            }
            ShellEvent::LockDenied => refuse("the compositor refused: another locker holds the session, or it has no session lock"),
            // After this process's own unlock nothing more comes. Before it,
            // the compositor has taken the lock away.
            ShellEvent::LockedFinished if !matches!(self.exit, Exit::Playing | Exit::Gone) => refuse("the compositor ended the lock"),
            _ => Task::none(),
        }
    }

    fn widths(&self) -> std::sync::MutexGuard<'_, BTreeMap<window::Id, usize>> {
        self.widths.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The hand moved the knob: `to` says where, from the place the track
    /// is at and its length.
    fn seek(&mut self, to: impl Fn(Duration, Duration) -> Duration, now: Duration) -> Task<Message> {
        let Some((player, _)) = &self.media else { return Task::none() };
        let (Some(at), Some(length)) = (player.position(Instant::now()), player.length.filter(|l| !l.is_zero())) else { return Task::none() };
        if !player.can(Do::Seek(Duration::ZERO)) {
            return Task::none();
        }
        let to = to(at, length).min(length);
        self.seeking.hand = Some((to.as_secs_f32() / length.as_secs_f32(), now + HAND));
        if std::mem::replace(&mut self.seeking.busy, true) {
            self.seeking.next = Some(to);
            return Task::none();
        }
        tell(player.clone(), Do::Seek(to)).map(|()| Message::Told)
    }

    /// The player's plate, as of now.
    fn player(&self, now: Duration) -> Option<look::Player> {
        let (m, picture) = self.media.as_ref()?;
        let view = PlayerView::of(m, Instant::now(), true, None);
        let hand = self.seeking.hand.filter(|(_, until)| now < *until).map(|(part, _)| part);
        let moves = self.config.swirl.mode != SwirlMode::Still && self.config.motion.decor_ms > 0;
        // The paint that stands in for a cover is as far as the track is.
        let phase = m.position(Instant::now()).filter(|_| moves).map_or(0.0, |at| (at.as_secs_f64() * PAINT_SPEED).rem_euclid(PAINT_PERIOD) as f32);
        Some(look::Player { at: hand.or(view.part), view, cover: picture.clone(), phase })
    }

    /// The cover to cut round, once its file is there and is a picture. Twice
    /// as large as it is shown at a scale of 1: one for every monitor.
    fn wanted_disc(&self) -> Option<Disc> {
        let (m, picture) = self.media.as_ref()?;
        let file = picture.as_ref().and(m.cover.as_ref()).and_then(|cover| match cover {
            Cover::File(path) => Some(path.clone()),
            Cover::Remote(url) => Some(media::cover::kept(url, &media::cover::folder()?)),
        });
        Some(Disc { file, title: m.title.clone(), size: (2.0 * CASE * COVER) as u32 })
    }

    fn check(&self, password: Password) -> Task<Message> {
        let auth = self.auth.clone();
        // A check that cannot be carried out is a failure, never a success.
        Task::future(async move { tokio::task::spawn_blocking(move || auth.check(password)).await.unwrap_or(Verdict::Failed) }).map(Message::Verdict)
    }

    fn save(&mut self) -> Task<Message> {
        if self.saving.0 {
            self.saving.1 = true;
            return Task::none();
        }
        self.saving.0 = true;
        let (path, look) = (self.config_path.clone(), Look::of(&self.config));
        blocking(move || {
            if let Err(e) = config::write_look(&path, &look) {
                tracing::error!("lock: the look is not kept: {e}");
            }
        })
        .map(|()| Message::Saved)
    }

    /// The right password came: the exit's surfaces first, the unlock after.
    fn hand_over(&mut self, now: Duration) -> Task<Message> {
        if self.preview {
            self.exit = Exit::Playing;
            self.lock.leave(now);
            return Task::none();
        }
        self.exit = Exit::Opening { until: now + HAND_OVER };
        let outputs: Vec<_> = self.outputs.iter().map(|(id, name)| (*id, name.clone())).collect();
        Task::batch(outputs.into_iter().map(|(id, name)| self.overlay(id, name, false)))
    }

    /// A layer surface over the whole of an output. The exit's takes no
    /// input; the preview's stands in for a lock surface and takes the keys.
    fn overlay(&mut self, global: u32, name: String, keys: bool) -> Task<Message> {
        let id = window::Id::unique();
        self.surfaces.insert(id, Surface { output: Some(name), exit: !keys, opened: None });
        Task::done(Message::NewLayerShell {
            settings: NewLayerShellSettings {
                size: LayerSize::FILL,
                layer: Layer::Overlay,
                anchor: Anchor::all(),
                exclusive_zone: Some(-1),
                margin: None,
                keyboard_interactivity: if keys { KeyboardInteractivity::Exclusive } else { KeyboardInteractivity::None },
                output_option: OutputOption::GlobalName(global),
                events_transparent: !keys,
                namespace: Some(NAMESPACE.to_string()),
                ..Default::default()
            },
            id,
        })
    }

    /// What follows from the time and the state, after every message.
    fn after(&mut self, now: Duration) -> Task<Message> {
        let mut tasks = Vec::new();
        if let Exit::Opening { until } = self.exit {
            let exits = || self.surfaces.values().filter(|s| s.exit);
            let ready = exits().count() > 0 && exits().all(|s| s.opened.is_some_and(|at| now >= at + FIRST_FRAME));
            // Only here is the session unlocked, and only after `Verdict::Right`.
            if (ready || now >= until) && self.lock.unlocked() {
                tracing::info!("lock: unlocking");
                self.exit = Exit::Playing;
                self.lock.leave(now);
                tasks.push(Task::done(Message::UnLock));
            }
        }
        // The one place the process ends by itself: unlocked, and the exit
        // has played. `iced::exit` would unlock a session that is locked.
        if self.exit == Exit::Playing && self.lock.unlocked() && self.lock.gone(now) {
            tracing::info!("lock: gone");
            self.exit = Exit::Gone;
            return iced::exit();
        }
        if self.exit == Exit::Gone {
            return Task::none();
        }
        if now >= self.minute {
            self.minute = now + ClockTime::now().until_next_minute() + TICK_MARGIN;
            // Asked, not tracked, and with the minute's own wake.
            tasks.push(blocking(|| hypr::monitors().unwrap_or_default()).map(Message::Monitors));
        }
        let status = self.media.as_ref().map(|(m, _)| m.status);
        self.cd.settle(status, self.config.swirl.mode, &self.config.motion, now);
        if let Some((disc, wait)) = self.cd.want(self.wanted_disc()) {
            tasks.push(cd::make(disc, wait).map(|(disc, made)| Message::Disc(disc, made)));
        }
        self.moving = self.lock.running(now) || self.cd.running(now) || self.exit != Exit::No;
        let second = self.media.as_ref().filter(|_| !self.asleep).and_then(|(m, _)| m.next_second(Instant::now())).map(|left| now + left);
        let hand = self.seeking.hand.map(|(_, until)| until).filter(|until| *until > now);
        let clock = std::time::SystemTime::now();
        let battery = self.handover.filter(|_| !self.asleep);
        let number = battery.and_then(|b| b.next(clock)).map(|left| now + left);
        let joking = !self.asleep && !self.gaming && self.exit == Exit::No;
        if joking {
            self.jokes.step(now, chrono::Local::now());
        }
        let joke = joking.then(|| self.jokes.next());
        self.wake = [self.lock.wake(now), Some(self.minute), second, hand, number, joke].into_iter().flatten().min();
        let widths: Vec<usize> = self.widths().values().copied().collect();
        self.vitals.want(widths);
        let view = self.lock.view(now);
        if !matches!(view.sheet, core::Sheet::Dots { .. }) || view.leaving {
            // The stills have done their part: they are freed here.
            self.stills.values_mut().for_each(|still| *still = None);
        }
        // The time in which they stood still does not count.
        let gap = now.saturating_sub(std::mem::replace(&mut self.dotted, now)).as_secs_f64().min(0.25);
        let go = self.config.dots_live() && !self.gaming && !self.asleep;
        for name in self.surfaces.values().filter_map(|s| s.output.as_ref()) {
            let field = self.fields.entry(name.clone()).or_insert_with(|| Field::new(&look::FIELD, living::seed()));
            field.step(if go { gap } else { 0.0 });
        }
        if go && status == Some(Playback::Playing) {
            self.cd.step(gap, hyprshell_core::sound::levels(), now);
        }
        let local = chrono::Local::now();
        let shown = Shown {
            view,
            palette: Palette::of(&self.config.colors),
            swirl: self.config.swirl.mode,
            date: local.format("%A %-d %B").to_string().to_lowercase(),
            time: local.format("%H:%M").to_string(),
            uptime: core::uptime(uptime()),
            mode: core::mode_label(self.config.colors.mode),
            vitals: self.vitals.clone(),
            player: self.player(now),
            cd: self.cd.view(now),
            battery: battery.and_then(|b| b.says(clock)),
            jokes: self.jokes.last(JOKES),
            dots: self.fields.iter().map(|(name, field)| (name.clone(), field.drawn())).collect(),
        };
        if self.shown.as_ref() != Some(&shown) {
            self.shown = Some(shown);
            tasks.push(Task::done(Message::Redraw));
        }
        Task::batch(tasks)
    }

    fn view(&self, id: window::Id) -> Element<'_, Message> {
        let (Some(surface), Some(shown)) = (self.surfaces.get(&id), &self.shown) else {
            return iced::widget::Space::new().into();
        };
        // A lock surface whose session is being unlocked is on its way out.
        if !surface.exit && !self.preview && matches!(self.exit, Exit::Playing | Exit::Gone) {
            return iced::widget::Space::new().into();
        }
        let here = surface.output.as_deref();
        let still = here.and_then(|name| self.stills.get(name));
        // Until it is known which output this is, nothing of the ground shows.
        let dots = here.is_none() || still.is_some();
        let field = core::has_field(self.main.as_deref(), self.outputs.values().map(String::as_str), here);
        iced::widget::responsive(move |size| {
            let cols = place::place(size.width, size.height, shown.vitals.readings().len(), shown.player.is_some(), field).cols;
            self.widths().insert(id, cols);
            look::view(
                look::Scene {
                    v: &shown.view,
                    palette: &shown.palette,
                    swirl: shown.swirl,
                    date: &shown.date,
                    time: &shown.time,
                    uptime: &shown.uptime,
                    mode: shown.mode,
                    still: still.and_then(Option::as_ref),
                    dots,
                    field,
                    vitals: &shown.vitals,
                    player: shown.player.as_ref(),
                    cd: shown.cd.as_ref(),
                    discs: &self.discs,
                    battery: shown.battery.as_deref(),
                    jokes: &shown.jokes,
                    living: here.and_then(|name| shown.dots.get(name)),
                },
                size,
            )
        })
        .into()
    }

    fn subscription(&self) -> Subscription<Message> {
        let painted = self.config.swirl.mode != SwirlMode::Still && self.config.motion.decor_ms > 0 && !self.surfaces.is_empty() && !self.asleep;
        // Somebody can see the lock: its readings are taken and their hearts beat.
        let watched = !self.surfaces.is_empty() && self.exit == Exit::No && !self.asleep;
        let beats = watched && self.config.motion.decor_ms > 0 && !self.vitals.readings().is_empty();
        Subscription::batch([
            if watched && !self.config.lock.info.is_empty() { Subscription::run_with(self.config.lock.info.clone(), vitals) } else { Subscription::none() },
            if beats { iced::time::every(Duration::from_millis(STEP_MS)).map(|_| Message::Beat) } else { Subscription::none() },
            if self.exit == Exit::No && self.config.lock.media { Subscription::run(playing) } else { Subscription::none() },
            if self.exit == Exit::No { Subscription::run(countdown) } else { Subscription::none() },
            if self.exit == Exit::No { Subscription::run(gaming) } else { Subscription::none() },
            match self.record.clone().filter(|_| self.lock.waits()) {
                Some(record) => Subscription::run_with(record, cleared),
                None => Subscription::none(),
            },
            match &self.media {
                Some((Media { cover: Some(Cover::Remote(url)), .. }, None)) if self.exit == Exit::No => Subscription::run_with(url.clone(), awaited),
                _ => Subscription::none(),
            },
            self.shell_events.listen().map(Message::Shell),
            window::open_events().map(Message::Opened),
            window::close_events().map(Message::Closed),
            iced::event::listen_with(pressed),
            if self.asleep { iced::event::listen_with(stir) } else { Subscription::none() },
            match self.moving {
                true => iced::time::every(MOTION_FRAME).map(|_| Message::Frame),
                false => Subscription::none(),
            },
            match painted {
                // Half the detail, half the frames: as the shell's own surfaces.
                true => {
                    let fps = if self.config.swirl.mode == SwirlMode::Screen { (self.config.swirl.fps / 2).max(1) } else { self.config.swirl.fps };
                    iced::time::every(Duration::from_secs_f64(1.0 / f64::from(fps))).map(|_| Message::Frame)
                }
                false => Subscription::none(),
            },
            match painted && self.exit == Exit::No && !self.gaming && self.media.as_ref().is_some_and(|(m, _)| m.status == Playback::Playing) {
                true => cd::sound(self.config.swirl.fps),
                false => Subscription::none(),
            },
            match self.wake {
                Some(at) => Subscription::run_with((self.epoch, at), |&(epoch, at)| {
                    iced::stream::channel(1, async move |mut out: iced::futures::channel::mpsc::Sender<Message>| {
                        tokio::time::sleep_until((epoch + at).into()).await;
                        let _ = iced::futures::SinkExt::send(&mut out, Message::Frame).await;
                    })
                }),
                None => Subscription::none(),
            },
        ])
    }
}

fn pressed(event: iced::Event, _status: iced::event::Status, _id: window::Id) -> Option<Message> {
    stroke(event).map(Message::Stroke)
}

/// A key press as a field for a password takes it. Runs before any widget:
/// no widget of iced ever holds a letter.
pub fn stroke(event: iced::Event) -> Option<Stroke> {
    use iced::keyboard::{Event as K, Key as Pressed, key::Named};
    Some(match event {
        iced::Event::Keyboard(K::KeyPressed { key, text, modifiers, .. }) => match key.as_ref() {
            Pressed::Named(Named::Enter) => Stroke::Enter,
            Pressed::Named(Named::Backspace) => Stroke::Backspace,
            Pressed::Named(Named::Escape) => Stroke::Clear,
            Pressed::Named(Named::CapsLock) => Stroke::Caps,
            Pressed::Character("u") if modifiers.control() => Stroke::Clear,
            _ if modifiers.control() || modifiers.alt() || modifiers.logo() => return None,
            _ => Stroke::Text(Secret(text?.to_string())),
        },
        iced::Event::Keyboard(K::KeyReleased { key: Pressed::Named(Named::CapsLock), .. }) => Stroke::Caps,
        _ => return None,
    })
}

/// The readings, once a second, off the loop: files and NVML block.
fn vitals(info: &Vec<Info>) -> impl iced::futures::Stream<Item = Message> + use<> {
    let info = info.clone();
    iced::stream::channel(1, async move |mut out: iced::futures::channel::mpsc::Sender<Message>| {
        let Ok(mut sampler) = tokio::task::spawn_blocking(|| (system::Sampler::new(), Fans::default())).await else { return };
        // A load needs two samples: the second one comes early.
        let mut wait = Duration::from_millis(200);
        // The processes are read only for the line below a temperature.
        let mut busy = true;
        loop {
            let sample = tokio::task::spawn_blocking(move || {
                let (sample, speeds) = (sampler.0.vitals(busy), sampler.1.read());
                (sampler, sample, speeds)
            });
            let Ok((back, (machine, busiest), speeds)) = sample.await else { return };
            sampler = back;
            busy = shown_on(&machine, &info).contains(&Info::Temp);
            if iced::futures::SinkExt::send(&mut out, Message::Vitals(readings(&machine, &info, busiest), speeds)).await.is_err() {
                return;
            }
            tokio::time::sleep(std::mem::replace(&mut wait, Duration::from_secs(1))).await;
        }
    })
}

/// What plays, from MPRIS: a thread that sleeps on the session bus. It ends
/// when this stream does, which holds what hangs it up.
// shortcut: a session bus that cannot be reached, or that closes, means no
// player's plate until the next lock; connect again when that is seen.
fn playing() -> impl iced::futures::Stream<Item = Message> {
    enum Item {
        Stop(hyprshell_core::sysbus::Stop),
        Is(media::Playing),
    }
    iced::stream::channel(4, async move |mut out: iced::futures::channel::mpsc::Sender<Message>| {
        let (mut tx, mut rx) = iced::futures::channel::mpsc::channel(4);
        let reader = std::thread::Builder::new().name("mpris".into()).spawn(move || {
            let mut send = move |item| iced::futures::executor::block_on(iced::futures::SinkExt::send(&mut tx, item)).is_ok();
            let reader = match MediaReader::connect() {
                Ok(reader) => reader.preferring(media::remembered().as_deref()),
                Err(e) => return tracing::warn!("lock: no players: {e}"),
            };
            if !send(Item::Stop(reader.stop())) {
                return;
            }
            for playing in reader.flatten() {
                if !send(Item::Is(playing)) {
                    return;
                }
            }
        });
        if reader.is_err() {
            return;
        }
        let mut stop = None;
        while let Some(item) = iced::futures::StreamExt::next(&mut rx).await {
            match item {
                Item::Stop(hang_up) => stop = Some(hang_up),
                Item::Is(playing) => {
                    if iced::futures::SinkExt::send(&mut out, Message::Media(playing)).await.is_err() {
                        break;
                    }
                }
            }
        }
        drop(stop);
    })
}

/// The countdown of a battery that is nearly empty, which the shell keeps in a
/// file for as long as it runs.
fn countdown() -> impl iced::futures::Stream<Item = Message> {
    iced::stream::channel(1, async move |mut out: iced::futures::channel::mpsc::Sender<Message>| {
        let found = tokio::task::spawn_blocking(|| hyprshell_core::battery::find().and(Handover::path())).await;
        let Ok(Some(path)) = found else { return };
        let (tx, mut rx) = iced::futures::channel::mpsc::channel(1);
        let _watcher = match crate::subscriptions::watch_file(&path, None, tx) {
            Ok(watcher) => watcher,
            Err(e) => return tracing::warn!("lock: the battery's countdown will not show: {e}"),
        };
        loop {
            let file = path.clone();
            let now = tokio::task::spawn_blocking(move || Handover::read(&file)).await.ok().flatten();
            if iced::futures::SinkExt::send(&mut out, Message::Battery(now)).await.is_err() || iced::futures::StreamExt::next(&mut rx).await.is_none() {
                return;
            }
        }
    })
}

/// Whether game mode is on, which the shell marks with a file.
fn gaming() -> impl iced::futures::Stream<Item = Message> {
    iced::stream::channel(1, async move |mut out: iced::futures::channel::mpsc::Sender<Message>| {
        let Some(path) = game_mode::mark() else { return };
        let (tx, mut rx) = iced::futures::channel::mpsc::channel(1);
        let _watcher = match crate::subscriptions::watch_file(&path, None, tx) {
            Ok(watcher) => watcher,
            Err(e) => return tracing::warn!("lock: a change of game mode will not be seen: {e}"),
        };
        loop {
            if iced::futures::SinkExt::send(&mut out, Message::Gaming(path.exists())).await.is_err() || iced::futures::StreamExt::next(&mut rx).await.is_none() {
                return;
            }
        }
    })
}

/// Looks at the record of failures whenever it changes, until it blocks the
/// account no more: somebody has cleared it from elsewhere.
fn cleared(record: &Record) -> impl iced::futures::Stream<Item = Message> + use<> {
    let record = record.clone();
    iced::stream::channel(1, async move |mut out: iced::futures::channel::mpsc::Sender<Message>| {
        let (tx, mut rx) = iced::futures::channel::mpsc::channel(1);
        let _watcher = match crate::subscriptions::watch_file(&record.file, None, tx) {
            Ok(watcher) => watcher,
            Err(e) => return tracing::warn!("lock: the countdown runs to its end: {e}"),
        };
        loop {
            let look = record.clone();
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            if tokio::task::spawn_blocking(move || !look.blocks(now)).await.unwrap_or(false) {
                let _ = iced::futures::SinkExt::send(&mut out, Message::Cleared).await;
                return;
            }
            if iced::futures::StreamExt::next(&mut rx).await.is_none() {
                return;
            }
        }
    })
}

/// The picture of a cover on the web, once the shell has fetched it: it begins
/// when the track does. The lock itself asks nothing of the web.
fn awaited(url: &String) -> impl iced::futures::Stream<Item = Message> + use<> {
    let url = url.clone();
    iced::stream::channel(1, async move |mut out: iced::futures::channel::mpsc::Sender<Message>| {
        let Some(dir) = media::cover::folder() else { return };
        let path = media::cover::kept(&url, &dir);
        let (tx, mut rx) = iced::futures::channel::mpsc::channel(1);
        let watcher = std::fs::create_dir_all(&dir).map_err(|e| e.to_string());
        let _watcher = match watcher.and_then(|()| crate::subscriptions::watch_file(&path, None, tx).map_err(|e| e.to_string())) {
            Ok(watcher) => watcher,
            Err(e) => return tracing::warn!("lock: no cover: {e}"),
        };
        loop {
            let file = path.clone();
            let picture = tokio::task::spawn_blocking(move || crate::music::picture(&file)).await.ok().flatten();
            if picture.is_some() {
                let _ = iced::futures::SinkExt::send(&mut out, Message::Cover(Cover::Remote(url), picture)).await;
                return;
            }
            if iced::futures::StreamExt::next(&mut rx).await.is_none() {
                return;
            }
        }
    })
}

/// One order to the player, off the loop. In a dry run a player on the
/// user's own bus is told nothing.
fn tell(player: Media, what: Do) -> Task<()> {
    blocking(move || {
        if let Err(e) = media::order::tell(&player, what) {
            tracing::warn!("lock: the player was not told: {e}");
        }
    })
}

/// The pointer moved. Listened to only while the monitors are off.
fn stir(event: iced::Event, _status: iced::event::Status, _id: window::Id) -> Option<Message> {
    matches!(event, iced::Event::Mouse(_)).then_some(Message::Stir)
}

fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Task<T> {
    Task::future(tokio::task::spawn_blocking(work)).then(|done| done.map_or_else(|_| Task::none(), Task::done))
}

/// Seconds since the machine started.
fn uptime() -> u64 {
    let text = std::fs::read_to_string("/proc/uptime").unwrap_or_default();
    text.split('.').next().and_then(|s| s.parse().ok()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::keyboard::{Event as K, Key as Pressed, Location, Modifiers, key};

    fn press(key: Pressed, text: Option<&str>, modifiers: Modifiers) -> Option<Message> {
        let physical_key = key::Physical::Unidentified(key::NativeCode::Unidentified);
        let event = K::KeyPressed { modified_key: key.clone(), key, physical_key, location: Location::Standard, modifiers, text: text.map(Into::into), repeat: false };
        pressed(iced::Event::Keyboard(event), iced::event::Status::Ignored, window::Id::unique())
    }

    fn letter(c: &str) -> Pressed {
        Pressed::Character(c.into())
    }

    #[test]
    fn keys_are_told_apart_and_a_chord_types_nothing() {
        let none = Modifiers::empty();
        let named = |name| press(Pressed::Named(name), None, none);
        assert!(matches!(named(key::Named::Enter), Some(Message::Stroke(Stroke::Enter))));
        assert!(matches!(named(key::Named::Backspace), Some(Message::Stroke(Stroke::Backspace))));
        assert!(matches!(named(key::Named::Escape), Some(Message::Stroke(Stroke::Clear))));
        assert!(matches!(named(key::Named::CapsLock), Some(Message::Stroke(Stroke::Caps))));
        assert!(matches!(named(key::Named::Shift), None), "a key without a text types nothing");
        assert!(matches!(press(letter("u"), Some("\u{15}"), Modifiers::CTRL), Some(Message::Stroke(Stroke::Clear))));
        for chord in [Modifiers::CTRL, Modifiers::ALT, Modifiers::LOGO] {
            assert!(press(letter("v"), Some("v"), chord).is_none());
        }
        let Some(Message::Stroke(Stroke::Text(text))) = press(letter("é"), Some("é"), Modifiers::SHIFT) else { panic!("a letter") };
        assert_eq!(text.0, "é");
        let Some(Message::Stroke(Stroke::Text(space))) = press(Pressed::Named(key::Named::Space), Some(" "), none) else { panic!("a space") };
        assert_eq!(space.0, " ");
    }

    #[test]
    fn a_message_is_never_printed_with_what_was_typed() {
        let typed = press(letter("q"), Some("hunter2"), Modifiers::empty()).unwrap();
        assert_eq!(format!("{typed:?}"), "lock::Message");
    }

    #[test]
    fn a_normal_build_has_no_stand_in() {
        // The feature is off unless somebody spells its whole name out.
        assert_eq!(STAND_IN, cfg!(feature = "lock-stand-in-that-protects-nothing"));
        #[cfg(not(feature = "lock-stand-in-that-protects-nothing"))]
        assert!(!guard());
    }
}

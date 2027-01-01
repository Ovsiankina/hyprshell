//! hyprshell: layer-shell surfaces per monitor, one per role.
//!
//! Data flow: events -> `State` -> `ViewModel` (plain data) -> per-surface
//! diff -> only surfaces whose view changed are redrawn.

mod cd;
mod agenda;
mod answer;
mod ask;
mod ask_lists;
mod buttons;
mod color;
mod corner;
mod edge;
mod control;
mod face;
mod feed;
mod freeze;
mod lettering;
mod levels;
mod link;
mod little;
mod living;
mod lock;
mod mark;
mod options;
mod passage;
mod plate;
mod quads;
mod permission;
mod quit;
mod music;
mod readout;
mod wall;
mod weather;
mod wall_menu;
mod tray;
mod bar;
mod clocks;
mod game;
mod grain;
mod graph;
mod hit;
mod icons;
mod osk;
mod run;
mod sheet;
mod slats;
mod shapes;
mod side;
mod snip;
mod star;
mod subscriptions;
mod swirl;
mod system;
mod toasts;

use hyprshell_core::cd::Disc;
use hyprshell_core::apps;
use hyprshell_core::clock::ClockTime;
use hyprshell_core::color_menu::Hand;
use hyprshell_core::wheel::Arrow;
use hyprshell_core::ask::{Chat, Hand as AskHand, List as AskList, PICTURE_SIDE, Picture};
use hyprshell_core::apply::Told;
use hyprshell_core::config::{self, Boxes, Colors, Config, Does, Look, Screens};
use hyprshell_core::programs::{self, Apps};
use hyprshell_core::game_mode::{self, Turn};
use hyprshell_core::battery::{self, Handover};
use hyprshell_core::loudness;
use hyprshell_core::edges::{self, CornerAt};
use hyprshell_core::flash;
use hyprshell_core::osd::{Need, Part, Press, Step, Value, What};
use hyprshell_core::control::{Audio, Awake, Drain, Light, Night, Power, Write, Writer, awake, bus_allowed, dry_run, night, runner, session_allowed};
use hyprshell_core::agenda::{self as paper, Agenda, Tab};
use hyprshell_core::controls::{Field, Order, Tile};
use hyprshell_core::jotter;
use hyprshell_core::logind::Logind;
use hyprshell_core::ctl::Command;
use hyprshell_core::game::{Around, Ask, Extent, Game, Kept, Spot};
use hyprshell_core::apps::Slash;
use hyprshell_core::health;
use hyprshell_core::hypr::{self, WindowOrder};
use hyprshell_core::song::Heard;
use hyprshell_core::run::{Action, Do, TERMINAL};
use hyprshell_core::media;
use hyprshell_core::notify::{self, Note, Signal, history};
use hyprshell_core::session;
use hyprshell_core::osk::{Board, Door, Hand as OskHand};
use hyprshell_core::polkit;
use hyprshell_core::tray::{self as tray_core, Hand as TrayHand};
use hyprshell_core::snip::{self as shots, Act, How, Job, Kind, Screen, SnipError, Video};
use hyprshell_core::state::{Keys, State};
use hyprshell_core::view::{CornerView, ViewModel};
use hyprshell_core::inks::Inks;
use hyprshell_core::wall::{self as wall_core, Show, Want};
use hyprshell_core::wall_menu::{self as wall_small, Button as WallButton, Hand as WallHand};
use hyprshell_core::Side;
use hyprshell_core::FocusedWindow;
use hyprshell_core::clocks::{Clock, Do as Timed, Over};
use hyprshell_core::readout::{Cell, Hand as ReadoutHand, Touch};
use hyprshell_core::vitals::trace;
use hyprshell_core::weather::{self as outside, Report};
use iced::{Color, Element, Subscription, Task, window};
use iced_exwlshell::redraw::Scope;
use iced_exwlshell::reexport::{
    Anchor, KeyboardInteractivity, Layer, LayerSize, Margin, NewLayerShellSettings, OutputOption,
};
use iced_exwlshell::settings::{ExWlSettings, LayerShellSettings, StartMode};
use iced_exwlshell::to_layer_message;
use iced_wayland_subscriber::shell::{ShellEvent, ShellReceiver};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

const NAMESPACE: &str = "hyprshell";

fn main() -> iced_exwlshell::Result {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("hyprshell=info,hyprshell_core=info"));
    tracing_subscriber::registry().with(filter).with(tracing_subscriber::fmt::layer()).with(feed::Said).init();
    hyprshell_core::restart::adopt();
    // A picture of a screen has many megabytes. By itself glibc begins to keep
    // such blocks once it has seen one go, 64 MB for each thread that decodes.
    // SAFETY: a number in the allocator, set before any other thread runs.
    unsafe { libc::mallopt(libc::M_MMAP_THRESHOLD, 1 << 20) };

    // A build with the stand-in for PAM starts only on its bench.
    if lock::guard() {
        tracing::warn!("TEST BUILD: its lock takes a fixed word in place of the password and protects nothing");
    }
    // `hyprshell lock` is the lock screen: this executable, another process.
    match std::env::args().nth(1).as_deref() {
        Some("lock") => return lock::run(false),
        Some("lock-preview") => return lock::run(true),
        Some(other) => {
            eprintln!("hyprshell: unknown argument {other:?}; `hyprshell` is the shell, `hyprshell lock` the lock screen");
            std::process::exit(2);
        }
        None => {}
    }

    // The clipboard is on: run's field takes a paste and gives a sum's
    // value. It costs one worker thread that sleeps on the display.
    let (shell_broadcast, shell_events) = iced_exwlshell::shell::channel();
    let config_path = Config::default_path();

    iced_exwlshell::daemon(
        move || App::boot(config_path.clone(), shell_events.clone()),
        NAMESPACE,
        App::update,
        App::view,
    )
    .style(App::style)
    .subscription(App::subscription)
    .redraw_scope(App::redraw_scope)
    .wl_settings(ExWlSettings {
        layer_settings: LayerShellSettings {
            // No surface at boot; one is opened per output as outputs appear.
            start_mode: StartMode::Background,
            ..Default::default()
        },
        shell_broadcast,
        ..Default::default()
    })
    .font(include_bytes!("../assets/fonts/SlateGrid-Regular.ttf").as_slice())
    .font(include_bytes!("../assets/fonts/SlateDots-Regular.ttf").as_slice())
    .font(include_bytes!("../assets/fonts/GemunuLibre-Regular.ttf").as_slice())
    .font(include_bytes!("../assets/fonts/GemunuLibre-SemiBold.ttf").as_slice())
    .run()
}

#[to_layer_message(multi)]
#[derive(Debug, Clone)]
pub enum Message {
    Shell(ShellEvent),
    WindowClosed(window::Id),
    /// `hyprshellctl healthcheck` waits for this line.
    Health(std::sync::mpsc::Sender<String>),
    ConfigChanged,
    Hypr(hypr::Event),
    HyprDisconnected,
    /// Another wallpaper lies over the one on these outputs.
    WallsCovered(Vec<String>),
    /// The window that has the focus, and the monitors.
    StarAt(Option<hypr::Client>, Vec<hypr::Monitor>),
    /// What happened, for the wallpaper.
    Feed(Vec<hyprshell_core::feed::Line>),
    /// The history of the card `log` has new lines.
    Logged,
    /// A fresh `j/monitors` and `j/workspaces`: the bar's dots and the
    /// fullscreen flags.
    HyprState(Option<(Vec<hypr::Monitor>, Vec<hypr::Workspace>, Vec<hypr::Client>)>),
    /// The windows of this workspace, for the shade.
    Looked(String, Result<flash::Picture, String>),
    /// Asked once at start: how to write a dispatch, and what has the focus.
    HyprStart(hypr::ConfigProvider, Option<hypr::Client>, bool),
    /// The last [`App::set_effects`] is done.
    EffectsSet,
    /// What a [`Turn`] was asked for led to: the profile before and after.
    Turned(Turn, Result<(String, Power), String>),
    Games(Option<i32>),
    PowerRead(Option<Power>),
    /// `hyprshellctl profile`, done.
    Profile(Result<Power, String>),
    /// The notes, when the control menu opened.
    Jotter(Option<String>),
    Vitals(Vec<hyprshell_core::vitals::Reading>),
    Fans(hyprshell_core::vitals::fans::Speeds),
    /// The pointer on a cell with a readout, on this monitor's bar.
    Cell(String, Cell, Touch),
    /// The pointer on the readout.
    Readout(ReadoutHand),
    /// The weather, for the place that was asked about.
    Weather(config::Weather, Option<Report>),
    /// The right button on the weather.
    WeatherAgain,
    /// The wheel over the workspaces, in notches upwards.
    WheelWorkspaces(f32),
    /// One column of every heartbeat.
    Trace,
    Media(media::Playing),
    /// Tell the player with this key, or the one the bar shows.
    MediaDo(Option<String>, media::Do),
    /// The file of a cover on the web, `None` when it did not come.
    Cover(String, Option<PathBuf>),
    /// The small cover in the bar.
    Art(media::ArtOf, Result<iced::widget::image::Handle, String>),
    /// A cover was cut round for the player in the wallpaper, or why not.
    Disc(Disc, cd::Made),
    /// The pointer is over the player on this output, or no more.
    Peek(String, bool),
    /// From the tray's host; `None` when it has ended.
    Tray(Option<tray_core::Update>),
    /// A hand on the tray of this monitor, or on what hangs over it.
    TrayHand(String, TrayHand),
    Updates(hyprshell_core::updates::Updates),
    /// A click on a numbered dot of the bar.
    Workspace(u32),
    Ctl(Command),
    Tick,
    /// One frame of the paint, from its own timer.
    Paint,
    /// One frame of something moving, while anything moves.
    Motion,
    /// The monitors and the windows, asked for when run is to open.
    /// With the one place to look in, when it opens on one.
    RunAt(Option<char>, Option<(Vec<hypr::Monitor>, Vec<hypr::Client>, Vec<apps::slash::Script>)>),
    RunInput(String),
    /// The wallpaper's picture, or why there is none.
    WallPicture(Want, Result<(wall::Cuts, Inks), String>),
    /// The wallpaper menu: the monitor to open it on, a hand on it, the
    /// pictures in its folder, and a small one.
    WallsAt(Option<String>),
    Walls(WallHand),
    WallFiles(Result<Vec<PathBuf>, &'static str>),
    WallSmall(PathBuf, Result<(wall_small::Small, iced::widget::image::Handle), String>),
    /// Another picture out of the folder, for one screen or for all.
    WallRandom(Option<String>, PathBuf),
    /// It is time for another one, and there it is.
    WallChange,
    WallChanged(Option<String>, PathBuf),
    /// Why this file, or none in this folder, is the wallpaper.
    NoPicture(PathBuf, String),
    /// The command of `[colors] apply` has run.
    Applied,
    /// The programs of `[apps]` have the colors.
    Dressed,
    /// A window as it is now, by its id.
    RunPicture(String, iced::widget::image::Handle),
    /// The clipboard history, read when run is to list it.
    RunClips(apps::Clips),
    /// What qalc makes of a line in run.
    RunMath(String, Option<String>),
    /// A color was picked from the screen.
    Accent(hyprshell_core::Rgba),
    /// What came of listening for a song, for the note with this id.
    SongOver(u32, Heard),
    /// Shift and delete.
    Delete(window::Id),
    /// A key or the pointer on run.
    RunDo(Do),
    /// The installed apps and their icons, at start and when they change.
    Apps(Vec<hyprshell_core::apps::App>, std::collections::HashMap<String, PathBuf>),
    /// The focused monitor, asked for when a side panel is to open.
    SideAt(Side, Option<String>),
    SideClose(Side),
    /// A hand on the ask panel.
    Ask(ask::Touch),
    /// `copied` was said for long enough.
    AskCopied,
    /// A piece of an answer, its end, or why there is none.
    AskReply(hyprshell_core::ask::Reply),
    /// A picked part of this monitor, for the ask panel.
    AskAbout(String, Picture),
    /// The conversation of before the restart.
    ChatRead(hyprshell_core::ask::Chat),
    ChatKept,
    /// Page up and page down in the thread.
    Page(window::Id, i32),
    /// Start the conversation over.
    Fresh(window::Id),
    /// A click that no widget of this surface took.
    Pressed(window::Id),
    /// One that a button or the field took.
    Took(window::Id),
    /// A key went down or up on a surface, or the keyboard came or left.
    Key(window::Id, Pressed),
    /// The focused monitor when the quit menu is to open, what the machine
    /// can do, and what runs.
    QuitAt(Option<String>, Option<(Vec<session::Action>, Vec<String>)>, session::Running),
    /// What runs has changed while the quit menu is open.
    QuitFound(session::Running),
    /// Who blocks the shutdown.
    QuitHeld(Vec<String>),
    /// An arrow on a surface that holds the keyboard: down for 1, up for -1.
    Arrow(window::Id, isize),
    /// Tab, left or right on a surface that holds the keyboard: 1 or -1.
    Across(window::Id, isize),
    /// Tab, or shift and tab.
    Tab(window::Id, isize),
    /// Enter on a surface that holds the keyboard.
    Enter(window::Id),
    /// The pointer is over an entry of the quit menu, at this place on it.
    QuitPointer(usize, (i32, i32)),
    /// A click on an entry of the quit menu.
    QuitPick(usize),
    /// The focused monitor, asked for when the system overlay is to open.
    GameAt(Option<String>),
    /// The pointer on the system overlay.
    GamePointer(sheet::Pointer<Spot>),
    /// A key on a surface that may be the system overlay.
    GameKey(window::Id, hyprshell_core::game::Key),
    /// Typing in the filter of the process list.
    GameFilter(String),
    /// A button may stop asking whether the hand is sure.
    GameSure,
    /// What became of a signal or a nice value.
    Ordered(hyprshell_core::system::Order, Result<(), String>),
    /// The file of the system overlay is written.
    GameKept,
    /// The machine, for the system panel.
    Machine(std::sync::Arc<hyprshell_core::system::Sample>),
    /// The sound server's state, for the mixer.
    Audio(Option<Audio>),
    /// Take a picture or a video of an area or a screen. Snip answers it.
    Capture(Kind, Extent),
    /// The shell is the polkit agent of the session, or `None`: no more.
    PolkitDoor(Option<polkit::Door>),
    /// From polkit or from the helper that asks PAM, and for a new request the
    /// monitor in use.
    Polkit(polkit::Event, Option<String>),
    /// A hand on the card that asks for a password.
    #[allow(dead_code)] // No widget sends it: the card waits for its design.
    PolkitHand(polkit::Hand),
    /// The shell got the name: notifications come to it from here on.
    NotesServer(Arc<notify::Server>),
    /// A notification, and the monitor that has the focus.
    NoteArrived(Note, Option<String>),
    /// Those of before the restart, cut to the width of a card.
    NotesRead(Vec<Note>),
    /// The list was at this change a second ago.
    NotesKeep(u64),
    NotesKept,
    /// Its sender took it back.
    NoteWithdrawn(u32),
    NoteClick(u32, toasts::Click),
    /// How far down the pointer is on the cards, `None` when it left them.
    NotePointer(Option<f32>),
    /// The screens as they were when snip was asked for.
    SnipAt(Option<Arc<Captured>>),
    /// The content found in one of them.
    SnipContent(Arc<freeze::Frozen>, String, Vec<Vec<shots::Rect>>),
    SnipInput(window::Id, snip::Input),
    SnipDraw(shots::Hand),
    /// A page that scrolls is so tall by now, and has come to its end.
    SnipGrew(shots::Halt, u32),
    SnipScrolled(shots::Halt),
    /// To stay on this output, where it was.
    Pinned(String, shots::Rect, iced::widget::image::Handle),
    PinGrab(u32),
    PinMoved(window::Id, (i32, i32)),
    PinLetGo,
    PinClose(u32),
    /// The recorder runs.
    SnipStarted(Video),
    /// It has ended, by itself or because it was told to.
    SnipOver(Video, Option<String>),
    SnipStop,
    /// A note of the shell's own, the monitor it belongs to, and what its
    /// button does.
    Tell(Note, String, Option<Own>),
    /// A volume or light key, for this monitor.
    Press(Press, Option<String>),
    /// What the first of them waited for.
    SoundRead(Option<Audio>),
    GammaRead(Option<Light>, Option<Night>),
    /// The wheel over the left or the right of this monitor, upwards.
    Wheel(String, bool, f32),
    /// A click on the updates: everything, or only pacman's.
    Upgrade(bool),
    BarPointer(String, edges::Place, bool),
    /// The pointer came into this corner of the desktop, or left it.
    Corner(CornerAt, String, bool),
    CornerPress,
    Level(levels::Touch),
    /// Whether caps lock is on.
    Caps(Option<bool>),
    /// What logind can do here.
    Can(Vec<session::Action>),
    /// The countdown is over: what to do, and the battery at that moment.
    BatteryOver(session::Action, Option<hyprshell_core::vitals::sysfs::Battery>),
    /// The file of the machine's battery, if it has one.
    BatteryFound(Option<PathBuf>, Drain),
    Battery(Option<hyprshell_core::vitals::sysfs::Battery>),
    /// The level of a second of what plays.
    Heard(Option<f32>),
    /// So many dB(A) at the ear, and the levels of the output meanwhile.
    Measured(u8, Result<Vec<f32>, String>),
    /// What came of it, as a title and a text.
    Measure(String, String),
    Layout(Option<hyprshell_core::layout::Layout>),
    /// The keys of the on-screen keyboard and the way to the window, for the
    /// monitor that has the focus.
    OskAt(Option<String>, Result<(Board, Door), String>),
    /// The keyboard has another layout, while the on-screen one is open.
    OskKeys(Result<(Board, Door), String>),
    /// A finger gave a text field the focus. `None`: nobody listens any more.
    OskTouched(Option<()>),
    OskPointer(sheet::Pointer<osk::Spot>),
    Osk(OskHand),
    /// A hand on the control menu.
    Touch(control::Touch),
    /// The outputs that can be dimmed.
    Lights(Vec<Light>),
    /// One of them read again.
    LightRead(Option<Light>),
    NightRead(Option<Night>),
    Net(hyprshell_core::net::Net),
    Bluetooth(hyprshell_core::bluetooth::Bluetooth),
    AwakeHeld(Option<Arc<Awake>>),
    /// An attempt to connect this row of a little menu has ended.
    Joined(String, bool),
    /// A clock of the agenda: its face changes, or a round is over.
    Beat,
    /// The pointer on its cell in this monitor's bar, or on the clock over it.
    TimerTouch(String, Touch),
    Clock(hyprshell_core::clocks::Hand),
    /// The agenda's file is written.
    AgendaKept,
    /// The config file has this look now, or could not be written.
    /// The look that was written, and whether it is in the file now.
    Saved(Look, bool),
    /// The time the view-model asked to be woken at.
    Wake,
    /// Esc on a surface that holds the keyboard.
    Escape(window::Id),
    /// A surface got its first configure and has a widget tree.
    Opened(window::Id),
    /// Emitted by `reconcile` for every surface whose view changed; the only
    /// message the redraw scope maps to a window.
    Redraw(window::Id),
}

/// What a button on one of the shell's own notes opens.
#[derive(Clone, Debug)]
pub enum Own {
    Edit(PathBuf),
    Folder(PathBuf),
    /// The page of a song, for its title, and a search for its video.
    Song { page: Option<String>, video: String },
    /// A warning of the battery.
    Battery,
    /// Begin the next round.
    Round,
}

/// The list of notifications is written this long after it changed, with all
/// that changed meanwhile.
const KEEP_NOTES: Duration = Duration::from_secs(1);

/// How long the programs get to end before the session does.
const END_PROGRAMS: Duration = Duration::from_secs(5);
/// How long the session may take to be locked before the machine sleeps.
const LOCKED_WITHIN: Duration = Duration::from_secs(6);

/// Three frames: what left the screen is off the next picture of it.
const LEFT: Duration = Duration::from_millis(50);

/// Every output, captured before snip is mapped.
#[derive(Debug)]
pub struct Captured {
    kind: Kind,
    /// Take the whole screen at once, nothing is picked.
    whole: bool,
    screens: Vec<Screen>,
    frames: BTreeMap<String, Arc<freeze::Frozen>>,
    pointer: (i32, i32),
}

/// What a surface shows. One surface per output per role.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Role {
    /// The shade over the windows. The first of them, because it lies under
    /// all others: see [`Message::Opened`].
    Shade,
    Side(Side),
    Run,
    /// The wallpaper menu.
    Walls,
    /// The strip that brings a hidden bar back. It is there before the bar,
    /// which comes up over it.
    Edge,
    Bar,
    /// Everything beside a menu of the tray, a pinned readout, ask, the control
    /// menu or the quit menu: a click there closes it.
    Away,
    /// What hangs over the tray. With the keyboard, or only a name.
    Tray(bool),
    /// Above one cell of the bar. Another cell is another surface.
    Readout(Cell),
    /// The agenda's clock, above its cell in the bar.
    Clock,
    Wall,
    Quit,
    Game,
    /// Another surface while the control menu is there: the last one mapped
    /// lies on top, and a battery that is nearly empty is said over it.
    Toasts(bool),
    /// The frozen screen, while something is picked.
    Snip,
    /// What stays of it: the flash, or the border of a recording. A surface
    /// of its own, because the window below only gets the keyboard back when
    /// the one that had it is gone.
    Snipped,
    /// Pictures that float over the windows.
    Pins,
    /// The bulge of the bar.
    Level,
    /// The mark on the window that just got the focus.
    Star,
    /// A corner that opens a panel.
    Corner(CornerAt),
    /// The permission card. The last of them that takes the
    /// keyboard: see [`App::regrab`].
    Auth,
    /// The on-screen keyboard, over the whole output.
    Osk,
}

/// Output name and role.
type Key = (String, Role);

fn layer(role: Role) -> Layer {
    match role {
        // Not on `background`: Quickshell's wallpaper is on `bottom`, and
        // would lie over it. See `Event::LayerOpened`.
        Role::Wall => Layer::Bottom,
        Role::Shade | Role::Edge | Role::Bar | Role::Pins => Layer::Top,
        // What hangs over the bar lies where the control menu may be, and over it.
        Role::Away | Role::Clock | Role::Tray(_) | Role::Readout(_) | Role::Side(_) | Role::Run | Role::Walls | Role::Quit | Role::Game | Role::Toasts(_) | Role::Snip | Role::Snipped | Role::Level | Role::Star | Role::Corner(_) | Role::Auth | Role::Osk => Layer::Overlay,
    }
}

/// Where a surface sits on its output. A change is a new layout request.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Place {
    size: LayerSize,
    anchor: Anchor,
    margin: Margin,
    /// 0 sits inside other surfaces' exclusive zones (bars), never over them;
    /// -1 lies under and over everything.
    zone: i32,
}

/// Every surface a view-model asks for.
fn places(vm: &ViewModel) -> BTreeMap<Key, Place> {
    // A bar that hides by itself has no exclusive zone to stop at.
    let lift = Margin { bottom: if vm.over { bar::HEIGHT as i32 } else { 0 }, ..Margin::default() };
    let sides = vm.sides.keys().map(|(name, side)| {
        let edge = match side {
            Side::Left => Anchor::Left,
            Side::Right => Anchor::Right,
        };
        // The bar's room stays free whether the bar is there or not. Out of
        // reach of its exclusive zone, or the panel would jump with it.
        let margin = Margin { bottom: bar::HEIGHT as i32, ..Margin::default() };
        let place = Place { size: LayerSize::fill_height(side::WIDTH), anchor: Anchor::Top | Anchor::Bottom | edge, margin, zone: -1 };
        ((name.clone(), Role::Side(*side)), place)
    });
    let shades = vm.shades.keys().map(|name| {
        let place = Place { size: LayerSize::FILL, anchor: Anchor::all(), margin: Margin::default(), zone: -1 };
        ((name.clone(), Role::Shade), place)
    });
    let run = vm.run.iter().map(|r| {
        let place = Place { size: LayerSize::px(run::SIZE.0, run::SIZE.1), anchor: Anchor::Top, margin: Margin::default(), zone: 0 };
        ((r.output.clone(), Role::Run), place)
    });
    let wall_menu = vm.wall_menu.iter().map(|m| {
        let place = Place { size: LayerSize::px(m.width as u32, wall_menu::HEIGHT as u32), anchor: Anchor::Top, margin: Margin::default(), zone: 0 };
        ((m.output.clone(), Role::Walls), place)
    });
    let bars = vm.bars.keys().map(|name| {
        let place = Place {
            size: LayerSize::fill_width(bar::HEIGHT),
            anchor: Anchor::Bottom | Anchor::Left | Anchor::Right,
            margin: Margin::default(),
            // Out of reach of another program's zone, which would lift it.
            zone: if vm.over { -1 } else { bar::HEIGHT as i32 },
        };
        ((name.clone(), Role::Bar), place)
    });
    let readout = vm.readout.iter().filter_map(|r| {
        // Above the bar without a margin: see the side panels.
        let ((width, height), left) = readout::place(r, vm.bars.get(&r.output)?.output.0);
        let place = Place { size: LayerSize::px(width, height), anchor: Anchor::Bottom | Anchor::Left, margin: Margin { left, ..lift }, zone: 0 };
        Some(((r.output.clone(), Role::Readout(r.cell)), place))
    });
    let clock = vm.clock_pop.iter().filter_map(|c| {
        let bar = vm.bars.get(&c.output).filter(|b| b.timer.is_some())?;
        let right = bar.output.0 as f32 - clocks::POP_WIDTH;
        let left = (bar::timer_middle(bar) - clocks::POP_WIDTH / 2.0).min(right).max(0.0).round() as i32;
        let place = Place {
            size: LayerSize::px(clocks::POP_WIDTH as u32, clocks::pop_height(c)),
            anchor: Anchor::Bottom | Anchor::Left,
            margin: Margin { left, ..lift },
            zone: 0,
        };
        Some(((c.output.clone(), Role::Clock), place))
    });
    let tray = vm.tray_pop.iter().filter_map(|t| {
        let ((width, height), left) = tray::place(t, vm.bars.get(&t.output)?);
        let place = Place { size: LayerSize::px(width, height), anchor: Anchor::Bottom | Anchor::Left, margin: Margin { left, ..lift }, zone: 0 };
        Some(((t.output.clone(), Role::Tray(t.pinned())), place))
    });
    let away = vm.away.iter().map(|name| {
        // Down to the strip that brings a hidden bar back.
        let bottom = if vm.over && !vm.bars.contains_key(name) { edge::STRIP as i32 } else { lift.bottom };
        ((name.clone(), Role::Away), Place { size: LayerSize::FILL, anchor: Anchor::all(), margin: Margin { bottom, ..lift }, zone: 0 })
    });
    let walls = vm.walls.keys().map(|name| {
        let place = Place { size: LayerSize::FILL, anchor: Anchor::all(), margin: Margin::default(), zone: -1 };
        ((name.clone(), Role::Wall), place)
    });
    let quit = vm.quit.iter().map(|q| {
        let (w, h) = quit::size(q.entries.len());
        let margin = Margin { top: quit::top(q.size.1, h), ..Margin::default() };
        ((q.output.clone(), Role::Quit), Place { size: LayerSize::px(w, h), anchor: Anchor::Top, margin, zone: 0 })
    });
    let game = vm.game.iter().map(|g| {
        let place = Place { size: LayerSize::FILL, anchor: Anchor::all(), margin: Margin::default(), zone: -1 };
        ((g.output.clone(), Role::Game), place)
    });
    let toasts = vm.toasts.iter().map(|t| {
        // As high as the screen: nothing says how many urgent ones there are.
        let place = Place { size: LayerSize::fill_height(toasts::WIDTH as u32), anchor: Anchor::Top | Anchor::Bottom | Anchor::Right, margin: Margin::default(), zone: 0 };
        ((t.output.clone(), Role::Toasts(vm.sides.contains_key(&(t.output.clone(), Side::Right)))), place)
    });
    let snips = vm.snips.iter().map(|(name, v)| {
        let role = if matches!(v.sight, shots::Sight::Pick { .. } | shots::Sight::Draw { .. }) { Role::Snip } else { Role::Snipped };
        ((name.clone(), role), Place { size: LayerSize::FILL, anchor: Anchor::all(), margin: Margin::default(), zone: -1 })
    });
    let pins = vm.pins.keys().map(|name| {
        ((name.clone(), Role::Pins), Place { size: LayerSize::FILL, anchor: Anchor::all(), margin: Margin::default(), zone: -1 })
    });
    let edges = vm.edges.iter().map(|name| {
        let place = Place {
            size: LayerSize::fill_width(edge::STRIP),
            anchor: Anchor::Bottom | Anchor::Left | Anchor::Right,
            margin: Margin::default(),
            zone: -1,
        };
        ((name.clone(), Role::Edge), place)
    });
    let corners = vm.corners.iter().map(|(name, at)| {
        let anchor = if at.bottom { Anchor::Bottom } else { Anchor::Top } | if at.side == Side::Left { Anchor::Left } else { Anchor::Right };
        let place = Place { size: LayerSize::px(corner::SIZE.0, corner::SIZE.1), anchor, margin: Margin::default(), zone: -1 };
        ((name.clone(), Role::Corner(*at)), place)
    });
    let level = vm.osd.iter().map(|l| {
        let place = Place { size: LayerSize::px(levels::SIZE.0, levels::SIZE.1), anchor: Anchor::Bottom, margin: Margin::default(), zone: -1 };
        ((l.output.clone(), Role::Level), place)
    });
    let star = vm.star.iter().map(|s| {
        let margin = Margin { left: s.at.0, top: s.at.1, ..Margin::default() };
        let size = LayerSize::px(hyprshell_core::star::SIZE, hyprshell_core::star::SIZE);
        ((s.output.clone(), Role::Star), Place { size, anchor: Anchor::Top | Anchor::Left, margin, zone: -1 })
    });
    let auth = vm.auth.iter().map(|a| {
        ((a.output.clone(), Role::Auth), Place { size: LayerSize::FILL, anchor: Anchor::all(), margin: Margin::default(), zone: -1 })
    });
    let osk = vm.osk.iter().map(|k| {
        ((k.output.clone(), Role::Osk), Place { size: LayerSize::FILL, anchor: Anchor::all(), margin: Margin::default(), zone: -1 })
    });
    shades.chain(edges).chain(corners).chain(level).chain(star).chain(sides).chain(run).chain(wall_menu).chain(bars).chain(readout).chain(clock).chain(tray).chain(away).chain(walls).chain(quit).chain(game).chain(toasts).chain(snips).chain(pins).chain(auth).chain(osk).collect()
}

fn same_view(a: &ViewModel, b: &ViewModel, (name, role): &Key) -> bool {
    match role {
        Role::Shade => a.shades.get(name) == b.shades.get(name),
        Role::Side(side) => a.sides.get(&(name.clone(), *side)) == b.sides.get(&(name.clone(), *side)),
        Role::Run => a.run == b.run,
        Role::Walls => a.wall_menu == b.wall_menu,
        Role::Bar => a.bars.get(name) == b.bars.get(name),
        Role::Readout(_) => a.readout == b.readout,
        Role::Clock => a.clock_pop == b.clock_pop,
        Role::Wall => a.walls.get(name) == b.walls.get(name),
        Role::Quit => a.quit == b.quit,
        Role::Auth => a.auth == b.auth,
        Role::Osk => a.osk == b.osk,
        Role::Game => a.game == b.game,
        Role::Toasts(_) => a.toasts == b.toasts,
        // The place in the pattern follows the bar's cells.
        Role::Tray(_) => a.tray_pop == b.tray_pop,
        Role::Away => hole(a, name) == hole(b, name),
        Role::Edge => true,
        Role::Level => a.osd == b.osd,
        Role::Star => a.star == b.star,
        Role::Corner(at) => in_corner(a, name, *at) == in_corner(b, name, *at),
        Role::Snip | Role::Snipped => a.snips.get(name) == b.snips.get(name),
        Role::Pins => a.pins.get(name) == b.pins.get(name),
    }
}

fn in_corner<'a>(vm: &'a ViewModel, name: &str, at: CornerAt) -> Option<&'a CornerView> {
    vm.corner.as_ref().filter(|c| c.output == name && c.at == at)
}

/// Where the pinned readout of this monitor is: see [`edge::away`].
fn hole(vm: &ViewModel, name: &str) -> Option<(f32, f32, f32)> {
    let r = vm.readout.as_ref().filter(|r| r.output == name)?;
    let ((width, height), left) = readout::place(r, vm.bars.get(name)?.output.0);
    Some((left as f32, width as f32, height as f32))
}

/// How a surface that takes input wants the keyboard. A leaving one lets go
/// of it, and of the pointer.
fn holds(vm: &ViewModel, (name, role): &Key) -> Option<KeyboardInteractivity> {
    // A card that asks for a password shares the keyboard with nothing.
    let asks = vm.auth.as_ref().is_some_and(|a| a.open);
    let open = match role {
        Role::Auth => asks,
        Role::Side(_) | Role::Run | Role::Walls | Role::Quit | Role::Game | Role::Tray(_) | Role::Readout(_) if asks => false,
        Role::Side(side) => {
            let v = vm.sides.get(&(name.clone(), *side))?;
            if v.open && v.typing {
                return Some(KeyboardInteractivity::Exclusive);
            }
            v.open
        }
        Role::Run => vm.run.as_ref()?.open,
        Role::Walls => vm.wall_menu.as_ref()?.open,
        Role::Quit => vm.quit.as_ref()?.open,
        Role::Game => vm.game.as_ref()?.open,
        Role::Tray(pinned) => *pinned,
        Role::Readout(_) => vm.readout.as_ref()?.pinned,
        _ => return None,
    };
    Some(if open { keyboard(*role) } else { KeyboardInteractivity::None })
}

struct App {
    state: State,
    vm: ViewModel,
    config_path: PathBuf,
    shell_events: ShellReceiver,
    /// Connected outputs: wl_registry global name -> output name.
    outputs: BTreeMap<u32, String>,
    /// Mapped surfaces by output name and role.
    windows: BTreeMap<Key, window::Id>,
    names: BTreeMap<window::Id, Key>,
    /// While the shell owns the notifications.
    notes_server: Option<Arc<notify::Server>>,
    /// Counts the times it was asked for.
    notes_attempt: u32,
    /// The list of before the restart is in the state, or on its way there.
    /// Until then the file is not written over.
    notes_read: bool,
    notes_asked: bool,
    /// The list the file has, by [`notify::Notes::changes`], and whether it
    /// is about to be written.
    notes_kept: u64,
    notes_keeping: bool,
    /// What runs for the ask panel, by its exchange.
    answers: Vec<(usize, hyprshell_core::ask::Stop)>,
    /// The same three for the conversation, by [`hyprshell_core::ask::Ask::changes`].
    chat_read: bool,
    chat_kept: u64,
    chat_keeping: bool,
    /// The way to the tray's host, while it runs.
    tray: Option<tray_core::Orders>,
    /// The polkit agent, while the shell is one.
    polkit: Option<polkit::Door>,
    /// Counts the tries to become it.
    polkit_attempt: u32,
    /// The way of the on-screen keyboard to the window, while it is open.
    osk: Option<Door>,
    touchscreens: Vec<PathBuf>,
    /// The pictures under snip, while something is picked.
    frozen: BTreeMap<String, Arc<freeze::Frozen>>,
    /// The pinned pictures, by their number.
    pinned: BTreeMap<u32, iced::widget::image::Handle>,
    /// The windows in run's row, while run is there.
    pictures: run::Pictures,
    /// The wallpaper's, for as long as the state holds them.
    wall_pictures: wall::Pictures,
    /// The cover in the wallpaper's player.
    discs: Vec<cd::Cut>,
    /// The small ones of the wallpaper menu.
    small: wall_menu::Small,
    /// The small cover in the bar.
    art: Option<iced::widget::image::Handle>,
    /// When the wallpaper last changed by itself, as the file has it.
    change_kept: Option<String>,
    /// What the other programs were told last, and whether they are being told.
    told: Told,
    telling: bool,
    /// What the file says since it was last written.
    news: Told,
    /// The colors for the programs of `[apps]` that are still to be written,
    /// and whether some are being written.
    wear: Option<(Apps, Colors)>,
    dressing: bool,
    /// The shell's own notes that have a button.
    own_notes: BTreeMap<u32, Own>,
    /// What the system overlay wants captured, once it is off the screen.
    asked: Option<(Kind, Extent)>,
    /// Surfaces on their way out that had the keyboard or the pointer.
    letting_go: std::collections::BTreeSet<window::Id>,
    /// The machine does not go idle while this is there.
    awake: Option<Arc<Awake>>,
    /// The look the config file gets, while it is being written.
    saving: Option<Look>,
    /// What was done to its presets and is not written yet.
    preset_edits: Vec<config::PresetEdit>,
    /// Where paint time starts.
    epoch: Instant,
    /// Writes what the sliders say, one value at a time. Two threads, only
    /// while a menu with sliders is shown.
    writer: Option<Writer>,
    /// The file of the machine's battery.
    battery: Option<PathBuf>,
    /// The countdown the lock screen was told.
    handover: Option<Handover>,
    /// Whether it was told of game mode. Not yet at the start: a shell that
    /// died leaves its mark.
    game_told: Option<bool>,
    down: Down,
    selected: subscriptions::Selected,
    /// What the file of the system overlay holds, and whether it is being written.
    kept: Kept,
    keeping: bool,
    /// The same for the agenda.
    agenda: Agenda,
    jotter: String,
    agenda_keeping: bool,
    /// What Hyprland was told to be last, and whether it is being told.
    effects_off: bool,
    effects_telling: bool,
    /// While a little menu scans. Dropping it ends the scan.
    scan: Option<std::sync::mpsc::Sender<()>>,
    /// While the shell listens for a song: the note that says so, and what
    /// ends it when it is dropped.
    song: Option<(u32, std::sync::mpsc::Sender<()>)>,
}

impl App {
    fn boot(config_path: PathBuf, shell_events: ShellReceiver) -> (Self, Task<Message>) {
        let loaded = subscriptions::load(&config_path);
        let problem = loaded.as_ref().err().cloned();
        if let Some(e) = &problem {
            tracing::error!("{e}");
        }
        let mut state = State::new(loaded.unwrap_or_default(), ClockTime::now(), hyprshell_core::clock::today());
        state.config_error = problem;
        grain::set_pace(state.config.motion.pace().controls);
        let kept = Kept::load(&hyprshell_core::game::path());
        state.kept = kept.clone();
        state.load_agenda(Agenda::load(&hyprshell_core::agenda::path()));
        let agenda = state.agenda.clone();
        if let Some(kept) = lights_file().and_then(|path| std::fs::read_to_string(path).ok()) {
            state.restore_lights(&kept);
        }
        // The hour of the last answer goes on over a restart.
        state.set_clock(std::time::SystemTime::now());
        if let Some(report) = outside::path().and_then(|path| outside::load(&path, &state.config.weather)) {
            state.weather_was(report);
        }
        let mark = change_file().and_then(|path| std::fs::read_to_string(path).ok());
        state.restore_change(mark.clone(), std::env::var("HYPRLAND_INSTANCE_SIGNATURE").unwrap_or_default());
        let vm = state.view_model();
        let epoch = state.epoch;
        let told = Told::of(&Look::of(&state.config));
        let app = Self {
            state,
            vm,
            config_path,
            shell_events,
            outputs: BTreeMap::new(),
            windows: BTreeMap::new(),
            names: BTreeMap::new(),
            notes_server: None,
            notes_attempt: 0,
            notes_read: false,
            notes_asked: false,
            notes_kept: 0,
            notes_keeping: false,
            answers: Vec::new(),
            chat_read: false,
            chat_kept: 0,
            chat_keeping: false,
            tray: None,
            polkit: None,
            polkit_attempt: 0,
            osk: None,
            touchscreens: hyprshell_core::osk::touch::devices(),
            frozen: BTreeMap::new(),
            pinned: BTreeMap::new(),
            pictures: run::Pictures::new(),
            wall_pictures: wall::Pictures::new(),
            discs: Vec::new(),
            small: wall_menu::Small::new(),
            art: None,
            change_kept: mark,
            news: told.clone(),
            told,
            telling: false,
            wear: None,
            dressing: false,
            own_notes: BTreeMap::new(),
            asked: None,
            letting_go: Default::default(),
            awake: None,
            saving: None,
            preset_edits: Vec::new(),
            epoch,
            writer: None,
            battery: None,
            handover: None,
            game_told: None,
            down: Down::default(),
            selected: subscriptions::Selected::default(),
            kept,
            keeping: false,
            agenda,
            jotter: String::new(),
            agenda_keeping: false,
            effects_off: false,
            effects_telling: false,
            scan: None,
            song: None,
        };
        let mut app = app;
        let awake = match awake::last().unwrap_or(app.state.config.control.awake) {
            true => app.obey(Order::HoldAwake),
            false => Task::none(),
        };
        let battery = blocking(|| {
            let file = battery::find();
            // Only a battery has a drain.
            let drain = file.as_ref().and_then(|_| Drain::path()).map(|path| Drain::load(&path)).unwrap_or_default();
            (file, drain)
        })
        .map(|(file, drain)| Message::BatteryFound(file, drain));
        // Known before the menu opens: without it there is no button.
        let power = blocking(Power::read).map(Message::PowerRead);
        let dress = app.dress_apps(app.state.config.apps.clone(), app.state.config.colors.clone());
        (app, Task::batch([hypr_start(), awake, power, battery, dress]))
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        self.state.advance(self.epoch.elapsed());
        // Looked at with every message, not only when the minute's timer says
        // so: after a resume another one may be first.
        if self.state.set_clock(std::time::SystemTime::now()) && !matches!(message, Message::Tick) {
            return Task::batch([self.reconcile(), self.update(message)]);
        }
        // So is the end of a round.
        if let Some(Over { mut note, sound }) = self.state.clock_over() {
            toasts::cut(&mut note);
            if let Some(Err(e)) = sound.map(|argv| apps::spawn(&argv)) {
                tracing::warn!("timer: {e}");
            }
            self.own_notes.insert(note.id, Own::Round);
            return Task::batch([say(note), self.keep_agenda(), self.update(message)]);
        }
        if let Some((side, output)) = self.state.corner_fired() {
            let open = self.update(Message::SideAt(side, Some(output)));
            return Task::batch([open, self.update(message)]);
        }
        if let Some(action) = self.state.count_down() {
            return Task::batch([self.battery_over(action), self.update(message)]);
        }
        // Looked at with every message too: a bar may have come in sight.
        if let Some(asked) = self.state.weather_due() {
            let ask = blocking(move || {
                let answer = outside::ask(&hyprshell_core::control::runner(), &asked, outside::path().as_deref());
                (asked, answer)
            });
            return Task::batch([ask.map(|(asked, answer)| Message::Weather(asked, answer)), self.update(message)]);
        }
        match message {
            // An update is a new mode or scale: the size may have changed.
            Message::Shell(ShellEvent::OutputAdded(info) | ShellEvent::OutputUpdated(info)) => {
                let name = info.name.clone().unwrap_or_else(|| format!("output-{}", info.id));
                tracing::info!(
                    "output: {name} (global {}) logical {:?} scale {}",
                    info.id,
                    info.logical_size,
                    info.scale_factor
                );
                let size = match info.logical_size {
                    Some((w, h)) if w > 0 && h > 0 => (w as u32, h as u32),
                    // Only the scale of the paint depends on it.
                    _ => {
                        tracing::warn!("{name} has no logical size yet; assuming 1920 x 1080");
                        (1920, 1080)
                    }
                };
                self.outputs.insert(info.id, name.clone());
                self.state.monitor_added(&name, size);
                Task::batch([self.reconcile(), query_hypr()])
            }
            Message::Shell(ShellEvent::OutputRemoved(info)) => {
                if let Some(name) = self.outputs.remove(&info.id) {
                    tracing::info!("output removed: {name} (global {})", info.id);
                    // A re-enabled monitor keeps its name under a new global;
                    // only forget the monitor when no global carries it.
                    if !self.outputs.values().any(|n| *n == name) {
                        self.state.monitor_removed(&name);
                    }
                }
                self.reconcile()
            }
            Message::Shell(_) => Task::none(),
            Message::WindowClosed(id) => {
                // The compositor closes a layer surface when its output goes
                // away. Forget the output too, so the next tick does not
                // reopen a surface on a dead global; OutputAdded brings it back.
                if let Some((name, _)) = self.names.remove(&id) {
                    tracing::info!("surface for {name} closed by the compositor");
                    // The other roles on that output are being closed too.
                    self.windows.retain(|(n, _), _| *n != name);
                    self.names.retain(|_, (n, _)| *n != name);
                    self.outputs.retain(|_, n| *n != name);
                    self.state.monitor_removed(&name);
                    self.vm = self.state.view_model();
                }
                match self.letting_go.remove(&id) && self.letting_go.is_empty() {
                    true => self.regrab(),
                    false => Task::none(),
                }
            }
            Message::ConfigChanged => {
                let mut result = self.read_config();
                // The file may still have the look before the last click.
                if let (Ok(config), Some(look)) = (&mut result, &self.saving) {
                    look.clone().put(config);
                }
                match &result {
                    Ok(_) => tracing::info!("config reloaded from {}", self.config_path.display()),
                    Err(e) => tracing::error!("{e}"),
                }
                // The file's colors, not those of a dot in the hand.
                let wear = result.as_ref().ok().map(|config| (config.apps.clone(), config.colors.clone()));
                let set = self.set_config(result);
                Task::batch([set, wear.map_or_else(Task::none, |(apps, colors)| self.dress_apps(apps, colors))])
            }
            Message::Hypr(event) => match event {
                hypr::Event::Workspace { .. } => {
                    // Changing workspace sends a surge through the bar's paint.
                    self.state.surge();
                    let star = if self.state.star_slides() { ask_star() } else { Task::none() };
                    Task::batch([self.reconcile(), query_hypr(), star])
                }
                hypr::Event::Fullscreen(_) => query_hypr(),
                hypr::Event::ActiveLayout => Task::batch([ask_layout(), self.follow_layout()]),
                hypr::Event::FocusedMonitor { name, .. } => {
                    self.state.monitor_focused(&name);
                    Task::none()
                }
                // What was set at run time went with it.
                hypr::Event::ConfigReloaded => {
                    self.effects_off = false;
                    Task::batch([self.set_effects(), ask_layout(), self.follow_layout()])
                }
                hypr::Event::ActiveWindow { class, title } => {
                    let look = self.state.focus(&class, &title);
                    Task::batch([self.reconcile(), if look { query_hypr() } else { Task::none() }])
                }
                hypr::Event::ActiveWindowAddress(window) if self.state.star_focus(window.clone()) => ask_star(),
                // It may be another shell's wallpaper, mapped after this one.
                hypr::Event::LayerOpened(_) if !self.vm.walls.is_empty() => blocking(|| {
                    let layers = hypr::layers().map_err(|e| tracing::warn!("layers: {e}")).unwrap_or_default();
                    wall_core::covered(&layers, std::process::id().into())
                })
                .map(Message::WallsCovered),
                event if event.changes_workspaces() => query_hypr(),
                _ => Task::none(),
            },
            Message::Feed(lines) => {
                // Where the wallpaper's feed stands still they are for the log.
                if self.vm.feed {
                    self.state.feed.push(lines);
                }
                self.update(Message::Logged)
            }
            Message::Logged => {
                self.state.with_game(|g, _| g.log.refresh());
                self.reconcile()
            }
            Message::StarAt(window, monitors) => {
                self.state.star_at(window.as_ref(), &monitors);
                self.reconcile()
            }
            Message::WallsCovered(outputs) => {
                let walls = outputs.into_iter().filter_map(|name| self.windows.get(&(name, Role::Wall)).copied());
                Task::batch(walls.flat_map(|id| [Layer::Background, Layer::Bottom].map(|layer| Task::done(Message::LayerChange { id, layer }))))
            }
            Message::HyprDisconnected => {
                tracing::error!("hyprland event socket closed; fullscreen and reload events are gone");
                Task::none()
            }
            Message::HyprState(Some((monitors, workspaces, clients))) => {
                self.state.set_hypr(monitors, workspaces, &clients);
                self.reconcile()
            }
            Message::HyprState(None) => Task::none(),
            Message::Looked(space, seen) => {
                match &seen {
                    Ok(_) => tracing::debug!("looked at workspace {space}"),
                    Err(e) => tracing::info!("no look at workspace {space}: {e}"),
                }
                self.state.looked(&space, seen.as_ref().ok());
                self.reconcile()
            }
            Message::HyprStart(provider, window, effects_off) => {
                self.state.provider = provider;
                // Hyprland's word at start. After the shell was hidden its own:
                // a reload meanwhile went unheard.
                self.effects_off = effects_off;
                if effects_off {
                    self.state.adopt_game_mode();
                }
                let orders = self.state.follow_game_mode();
                let again = Task::batch([self.obey_all(orders), self.set_effects()]);
                if let Some(window) = window {
                    self.state.focused = FocusedWindow::new(&window.class, &window.title);
                }
                Task::batch([self.reconcile(), again, ask_layout()])
            }
            Message::Layout(layout) => {
                self.state.layout_came(layout);
                self.reconcile()
            }
            Message::Ctl(Command::Press(press)) => focused_monitor(move |name| Message::Press(press, name)),
            Message::Press(press, Some(output)) => self.press(press, &output),
            Message::Press(_, None) => Task::none(),
            Message::SoundRead(audio) => {
                let orders = self.state.sound_read(audio);
                self.obey_all(orders)
            }
            Message::GammaRead(panel, night) => {
                let orders = self.state.light_read(panel, night);
                self.obey_all(orders)
            }
            Message::Wheel(output, left, up) => match self.state.wheel(left, up) {
                Some((press, times)) => Task::batch((0..times).map(|_| self.press(press, &output)).collect::<Vec<_>>()),
                None => Task::none(),
            },
            // On the monitor that has the focus, as a click on a dot does.
            Message::WheelWorkspaces(up) => match self.state.notches(Part::Centre, up) {
                0 => Task::none(),
                // Down is the next one, as a page turns.
                n => dispatch(hyprshell_core::workspaces::step(-n, self.state.provider), Duration::ZERO),
            },
            Message::WeatherAgain => {
                self.state.weather_again();
                let note = own_note("weather", "asking again".into(), &self.state.config.weather.place, None);
                Task::batch([say(Note { id: u32::MAX - 6, transient: true, ..note }), self.reconcile()])
            }
            Message::Upgrade(everything) => {
                if let Err(e) = apps::spawn(&hyprshell_core::updates::upgrade(everything)) {
                    tracing::warn!("upgrade: {e}");
                }
                Task::none()
            }
            Message::BarPointer(output, place, inside) => {
                self.state.bar_pointer(&output, place, inside);
                self.reconcile()
            }
            Message::Corner(at, output, inside) => {
                self.state.corner_pointer(at, &output, inside);
                self.reconcile()
            }
            Message::CornerPress => {
                self.state.corner_press();
                self.reconcile()
            }
            Message::Level(touch) => {
                let orders = match touch {
                    levels::Touch::Pointer(inside) => {
                        self.state.level_pointer(inside);
                        Vec::new()
                    }
                    levels::Touch::Slide(to) => self.state.level_slide(to),
                    levels::Touch::Step(by) => self.state.level_step(by),
                };
                Task::batch([self.obey_all(orders), self.reconcile()])
            }
            Message::Ctl(Command::Caps) => blocking(hypr::caps_lock).map(Message::Caps),
            Message::Caps(on) => {
                match on {
                    Some(on) => self.state.say_here(What::CapsLock, Value::On(on)),
                    None => tracing::warn!("caps lock: hyprland does not say"),
                }
                self.reconcile()
            }
            Message::Can(can) => {
                tracing::debug!("logind can {can:?}");
                self.state.can = can;
                self.reconcile()
            }
            Message::BatteryOver(action, battery) => match battery {
                // The machine may have slept over the end of it.
                Some(battery) if !self.state.nearly_empty(&battery) => self.battery_read(&battery),
                _ => {
                    tracing::warn!("battery: nearly empty, {}", action.name());
                    Task::batch([self.reconcile(), self.session(action, true)])
                }
            },
            Message::BatteryFound(file, drain) => {
                self.state.controls.drain = drain;
                if let Some(file) = &file {
                    tracing::info!("battery: {}", file.display());
                }
                // Asked before it is needed, and only where it can be.
                let can = file.is_some().then(|| {
                    worker(|| match Logind::connect() {
                        Ok(logind) => Some(Message::Can(logind.can())),
                        Err(e) => {
                            tracing::warn!("logind: {e}");
                            None
                        }
                    })
                });
                self.battery = file;
                can.unwrap_or_else(Task::none)
            }
            Message::Battery(None) => Task::none(),
            Message::Battery(Some(battery)) => self.battery_read(&battery),
            Message::Heard(level) => match level.and_then(|level| self.state.ears_heard(level)) {
                Some(mut note) => {
                    tracing::info!("loudness: {}, {}", note.title, note.body);
                    if let Err(e) = apps::spawn(&battery::play("dialog-warning")) {
                        tracing::warn!("loudness: {e}");
                    }
                    toasts::cut(&mut note);
                    say(note)
                }
                None => Task::none(),
            },
            Message::Ctl(Command::Loudness(db)) => blocking(loudness::measure).map(move |heard| Message::Measured(db, heard)),
            Message::Measured(db, heard) => {
                let found = heard.and_then(|heard| self.state.measured(db, &heard).map_err(String::from));
                let path = self.config_path.clone();
                worker(move || {
                    let kept = found.and_then(|(output, full)| config::write_measured(&path, &output, full).map(|()| output).map_err(|e| e.to_string()));
                    let (title, body) = match kept {
                        Ok(output) => (format!("{db} dB it is"), format!("{output} is watched from now on")),
                        Err(e) => ("not measured".into(), e),
                    };
                    Some(Message::Measure(title, body))
                })
            }
            Message::Measure(title, body) => say(Note { id: loudness::NOTE, transient: true, ..own_note("loudness", title, &body, None) }),
            Message::EffectsSet => {
                self.effects_telling = false;
                // It may have been changed again meanwhile.
                self.set_effects()
            }
            Message::Games(None) => Task::none(),
            Message::Games(Some(count)) => {
                self.state.games(count);
                self.obey(Order::GameMode)
            }
            Message::Turned(turn, Ok((before, power))) => {
                self.state.power_came(Some(power));
                let order = match turn {
                    Turn::Take(holder) => self.state.profile_taken(holder, before),
                    _ => Order::Nothing,
                };
                self.obey(order)
            }
            Message::Turned(turn, Err(e)) => {
                tracing::warn!("power profile, {turn:?}: {e}");
                Task::none()
            }
            Message::PowerRead(power) => {
                self.state.power_came(power);
                self.reconcile()
            }
            Message::Profile(said) => {
                match said {
                    // Also when it was that one already: it was asked for.
                    Ok(power) => {
                        let word = Power::word(&power.profile);
                        self.state.power_came(Some(power));
                        self.state.say_here(What::Power, Value::Words(word));
                        self.reconcile()
                    }
                    // The next one takes its place, as the pomodoro's do.
                    Err(e) => say(Note { id: u32::MAX - 3, ..own_note("power", e, "", None) }),
                }
            }
            Message::Jotter(text) => {
                // Not over what was typed and is not in the file yet.
                if let Some(text) = text.filter(|_| !self.agenda_keeping && self.jotter == self.state.jotter) {
                    self.jotter = text.clone();
                    self.state.jotter = text;
                }
                self.reconcile()
            }
            Message::Ctl(Command::Profile(name)) => {
                self.state.game_mode.let_go(Does::Performance);
                blocking(move || Power::turn(name)).map(Message::Profile)
            }
            Message::Ctl(command @ (Command::GameMode | Command::Flashbang)) => {
                let order = self.state.press_tile(if command == Command::GameMode { Tile::GameMode } else { Tile::Flashbang });
                self.obey(order)
            }
            Message::Ctl(Command::Timer(clock, what)) => {
                let order = self.state.clock(clock, what);
                self.obey(order)
            }
            Message::Vitals(readings) => {
                self.state.set_vitals(readings);
                self.reconcile()
            }
            Message::Fans(speeds) => {
                self.state.fans = Arc::new(hyprshell_core::vitals::fans::named(speeds, &self.state.config.fans));
                self.reconcile()
            }
            Message::Cell(output, cell, touch) => {
                let x = self.vm.bars.get(&output).map_or(0.0, |bar| bar::readout_left(bar, cell));
                self.state.touch_cell(&output, cell, touch, x);
                self.reconcile()
            }
            Message::Readout(hand) => {
                let told = self.state.readout_hand(hand).map(|(player, what)| {
                    let told = self.tell_player(Some(&player), what);
                    match what {
                        // The next place of a hand that slides waits for it.
                        media::Do::Seek(_) => told.map(|()| Message::Readout(ReadoutHand::Told)),
                        _ => told.discard(),
                    }
                });
                Task::batch([self.reconcile(), told.unwrap_or_else(Task::none)])
            }
            Message::TimerTouch(output, touch) => {
                self.state.touch_timer(&output, touch);
                self.reconcile()
            }
            Message::Clock(hand) => {
                let order = self.state.clock_hand(hand);
                self.obey(order)
            }
            Message::Weather(asked, answer) => {
                self.state.weather_came(&asked, answer);
                self.reconcile()
            }
            Message::Trace => {
                self.state.trace_step();
                self.reconcile()
            }
            Message::Media(media) => {
                // The lock shows the same one, and has only this to know it by.
                if let Some(player) = media.current().filter(|now| self.state.media.current().is_none_or(|was| was.key != now.key)) {
                    media::remember(&player.key);
                }
                self.state.set_media(media);
                self.reconcile()
            }
            Message::Ctl(Command::Media(what)) => self.update(Message::MediaDo(None, what)),
            Message::MediaDo(key, what) => self.tell_player(key.as_deref(), what).discard(),
            Message::Cover(url, file) => {
                self.state.covers.insert(url, file);
                self.reconcile()
            }
            Message::Art(of, made) => {
                if let Err(e) = &made {
                    tracing::warn!("no small cover: {}: {e}", of.0.display());
                }
                let made = made.ok();
                if self.state.art_came(of, made.is_some()) {
                    self.art = made;
                }
                self.reconcile()
            }
            Message::Peek(output, on) => {
                self.state.peek_cd(output, on);
                self.reconcile()
            }
            Message::Disc(disc, made) => {
                if let Err(e) = &made {
                    tracing::warn!("no disc: {:?}: {e}", disc.file);
                }
                if self.state.disc_came(disc.clone(), matches!(made, Ok(Some(_)))) {
                    cd::keep(&mut self.discs, disc, made, &self.state.cd);
                }
                self.reconcile()
            }
            Message::Tray(update) => {
                match update {
                    Some(tray_core::Update::Ready(orders)) => self.tray = Some(orders),
                    Some(tray_core::Update::Now(tray)) => {
                        tracing::debug!("tray: {} items, menu {}", tray.items.len(), tray.menu.is_some());
                        self.state.set_tray(tray);
                    }
                    None => {
                        self.tray = None;
                        self.state.set_tray(tray_core::Tray::default());
                    }
                }
                self.reconcile()
            }
            Message::TrayHand(output, hand) => {
                let pins = self.state.config.bar.tray.clone();
                let order = self.state.tray_hand(&output, hand);
                if let (Some(orders), Some(order)) = (&self.tray, order) {
                    orders.send(order);
                }
                let keep = if pins == self.state.config.bar.tray { Task::none() } else { self.keep_look() };
                Task::batch([self.reconcile(), keep])
            }
            Message::Updates(updates) => {
                self.state.updates = updates;
                self.reconcile()
            }
            Message::Workspace(number) => {
                self.state.close_pops(|_| true);
                dispatch(hyprshell_core::workspaces::dispatch(number, self.state.provider), Duration::ZERO)
            }
            Message::Ctl(Command::Reload) => {
                tracing::info!("hyprshellctl reload");
                let result = self.read_config();
                if let Err(e) = &result {
                    tracing::error!("{e}");
                }
                self.state.read_all_again();
                if self.notes_server.is_none() {
                    self.notes_attempt += 1;
                }
                if self.polkit.is_none() {
                    self.polkit_attempt += 1;
                }
                self.set_config(result)
            }
            Message::Ctl(Command::Restart) => self.restart(),
            Message::Ctl(Command::Toggle) => {
                self.state.toggle();
                tracing::info!("hyprshellctl toggle -> visible={}", self.state.visible);
                if !self.state.visible {
                    return self.reconcile();
                }
                // Hyprland's events did not come while hidden.
                Task::batch([self.reconcile(), hypr_start()])
            }
            Message::Ctl(Command::Peek(down)) => {
                self.state.peek(down);
                self.reconcile()
            }
            Message::Ctl(Command::Run) => {
                if self.state.run_open() {
                    self.state.close_run();
                    self.reconcile()
                } else {
                    run_at(None)
                }
            }
            Message::Ctl(command @ (Command::Clipboard | Command::Emoji)) => {
                let place = if command == Command::Clipboard { apps::CLIPS } else { apps::EMOJI };
                if !self.state.run_open() {
                    return run_at(Some(place));
                }
                self.state.turn_run(place);
                let then = if self.state.run_open() { self.focus_run() } else { Task::none() };
                Task::batch([self.reconcile(), then, self.read_clips()])
            }
            Message::RunAt(place, Some((monitors, clients, scripts))) => {
                self.state.scripts = scripts;
                match place {
                    Some(place) => self.state.open_run_in(place, &monitors, &clients),
                    None => self.state.open_run(&monitors, &clients),
                }
                // One that turns around on its way out is not opened again. A
                // new one waits for `Opened`: selecting twice would let the
                // second key replace the first.
                let there = self.windows.keys().any(|(_, role)| *role == Role::Run);
                Task::batch([self.reconcile(), if there { self.focus_run() } else { Task::none() }, self.read_clips()])
            }
            Message::RunAt(_, None) | Message::SideAt(_, None) | Message::QuitAt(None, ..) | Message::GameAt(None) => Task::none(),
            Message::RunPicture(id, picture) => {
                self.state.run_picture(&id);
                self.pictures.insert(id, picture);
                self.reconcile()
            }
            Message::RunInput(text) => {
                self.state.run_input(&text);
                Task::batch([self.reconcile(), self.read_clips(), self.ask_qalc()])
            }
            Message::RunMath(question, answer) => {
                let action = self.state.run_math(&question, answer);
                let done = self.run_done(action);
                Task::batch([self.reconcile(), done])
            }
            Message::Accent(color) => {
                self.state.recolor(|c| c.accent = Some(color));
                Task::batch([self.reconcile(), self.keep_look()])
            }
            Message::Ctl(Command::Song) => self.song(),
            Message::Ctl(Command::Lock) => {
                // Its own process: it outlives the shell. Not in a dry run.
                let lock = std::env::current_exe().map(|exe| vec![exe.to_string_lossy().into_owned(), "lock".to_string()]);
                match lock.map_err(|e| e.to_string()).and_then(|argv| apps::spawn(&argv).map_err(|e| e.to_string())) {
                    Ok(()) => Task::none(),
                    Err(e) => {
                        tracing::error!("lock: {e}");
                        Task::none()
                    }
                }
            }
            Message::SongOver(id, heard) => self.song_over(id, heard),
            Message::RunClips(clips) => {
                self.state.run_clips(clips);
                self.reconcile()
            }
            Message::RunDo(what) => {
                let action = self.state.run_act(what);
                tracing::debug!("run: {what:?} -> {action:?}");
                let done = self.run_done(action);
                Task::batch([self.reconcile(), done, self.ask_qalc()])
            }
            Message::Apps(apps, icons) => {
                tracing::info!("{} apps, {} with an icon", apps.len(), icons.len());
                self.state.apps = apps;
                self.state.icons = icons;
                Task::none()
            }
            Message::Ctl(Command::Quit) => {
                if self.state.quit_open() {
                    self.state.close_quit();
                    self.reconcile()
                } else {
                    // Asked before it opens: a list that changes under the
                    // hand would be picked from wrongly.
                    worker(|| {
                        let start = Instant::now();
                        let output = hypr::ask_focused_monitor();
                        let asked = Logind::ask();
                        let found = session::running();
                        tracing::debug!("quit menu: asked for {:?}", start.elapsed());
                        Some(Message::QuitAt(output, asked, found))
                    })
                }
            }
            Message::QuitAt(Some(name), asked, found) => {
                let held = match asked {
                    Some((can, held)) => {
                        self.state.can = can;
                        held
                    }
                    None => Vec::new(),
                };
                self.state.open_quit(&name);
                self.state.quit_found(found);
                self.state.quit_held(held);
                self.reconcile()
            }
            Message::QuitFound(found) => {
                self.state.quit_found(found);
                self.reconcile()
            }
            Message::QuitHeld(held) => {
                self.state.quit_held(held);
                self.reconcile()
            }
            Message::Ctl(Command::Session(action)) => {
                tracing::info!("hyprshellctl session: {}", action.name());
                self.session(action, false)
            }
            Message::Key(id, Pressed(event)) => {
                let event = self.down.mark(event);
                if let Some((_, Role::Auth)) = self.names.get(&id) {
                    return auth_key(event).map_or_else(Task::none, |hand| self.update(Message::PolkitHand(hand)));
                }
                if let (Some((_, Role::Side(Side::Right))), Some(key)) = (self.names.get(&id), agenda_key(&event)) {
                    let order = self.state.agenda_key(key);
                    return self.obey(order);
                }
                if let Some(key) = digit(&event).filter(|_| self.in_ask_list(id) && !self.types_command()) {
                    return self.update(ask_hand(AskHand::Digit(key)));
                }
                let mark = match copies(&event).filter(|_| self.in_ask(id)) {
                    Some(true) => passage::marked().then(|text| if text.is_empty() { Task::none() } else { iced::clipboard::write(text) }),
                    Some(false) => self.unmark(id),
                    None => Task::none(),
                };
                let message = match self.names.get(&id) {
                    Some((_, Role::Game)) => game_key(event, id),
                    Some((_, Role::Snip)) if self.state.snip.as_ref().is_some_and(|s| s.is_drawing()) => {
                        let typing = self.state.snip.as_mut().and_then(|s| s.drawing()).is_some_and(|(_, _, d)| d.typing());
                        snip::draw_key(&event, typing).map(Message::SnipDraw)
                    }
                    Some((_, Role::Snip)) => snip::input(&event).map(|input| Message::SnipInput(id, input)),
                    Some((_, Role::Quit)) => quit_key(event, id),
                    Some((_, Role::Walls)) => {
                        let empty = self.state.wall_menu.as_ref().is_some_and(|m| m.text.is_empty());
                        wall_key(&event, empty).map(Message::Walls).or_else(|| menu_key(event, id))
                    }
                    Some(_) => menu_key(event, id),
                    None => None,
                };
                Task::batch([mark, message.map_or_else(Task::none, |message| self.update(message))])
            }
            Message::Arrow(id, by) if self.in_colors(id) => {
                self.update(Message::Touch(control::Touch::Colors(Hand::Key(if by > 0 { Arrow::Down } else { Arrow::Up }))))
            }
            Message::Across(id, by) if self.in_colors(id) => {
                self.update(Message::Touch(control::Touch::Colors(Hand::Key(if by > 0 { Arrow::Right } else { Arrow::Left }))))
            }
            Message::Arrow(id, by) if matches!(self.names.get(&id), Some((_, Role::Side(Side::Right)))) => {
                self.update(Message::Across(id, -by))
            }
            Message::Arrow(id, by) if self.in_ask_list(id) => self.update(ask_hand(AskHand::Move(by))),
            Message::Arrow(id, by) => {
                match (self.names.get(&id), self.state.open_quit_mut()) {
                    (Some((_, Role::Run)), _) => return self.update(Message::RunDo(Do::Step(by))),
                    (Some((_, Role::Quit)), Some(quit)) => quit.step(by),
                    (Some((_, Role::Side(Side::Left))), _) => {
                        return scroll_ask(id, by as f32 * ask::SCROLL);
                    }
                    _ => {}
                }
                self.reconcile()
            }
            // It moves no slider.
            Message::Tab(id, by) => match self.names.get(&id) {
                Some((_, Role::Run)) => self.update(Message::RunDo(Do::Across(by))),
                Some((_, Role::Side(Side::Left))) if self.state.ask.menu.is_some() && !self.types_command() => self.update(ask_hand(AskHand::Move(by))),
                Some((_, Role::Side(Side::Left))) => self.update(ask_hand(AskHand::Complete)),
                _ => Task::none(),
            },
            Message::Across(id, by) => match self.names.get(&id) {
                Some((_, Role::Run)) => self.update(Message::RunDo(Do::Across(by))),
                Some((_, Role::Side(Side::Right))) => match self.state.controls.focus {
                    Some(slider) => {
                        let order = self.state.step_slider(slider, by as f32);
                        self.obey(order)
                    }
                    None => Task::none(),
                },
                _ => Task::none(),
            },
            Message::QuitPointer(entry, at) => {
                if let Some(quit) = self.state.open_quit_mut() {
                    quit.pointer(entry, at);
                }
                self.reconcile()
            }
            Message::Enter(id) => match self.names.get(&id) {
                Some((_, Role::Run)) => self.update(Message::RunDo(Do::Enter)),
                Some((_, Role::Quit)) => self.quit_pick(),
                Some((_, Role::Side(Side::Left))) => {
                    let hand = if self.state.ask.menu.is_some() { AskHand::Enter } else { AskHand::Send };
                    self.update(ask_hand(hand))
                }
                _ => Task::none(),
            },
            Message::Delete(id) => match self.names.get(&id) {
                Some((_, Role::Run)) => self.update(Message::RunDo(Do::Delete)),
                _ => Task::none(),
            },
            Message::QuitPick(entry) => {
                if let Some(quit) = self.state.open_quit_mut() {
                    quit.select(entry);
                }
                self.quit_pick()
            }
            Message::Ctl(Command::Game) => {
                if self.state.game_open() {
                    self.state.close_game();
                    self.reconcile()
                } else {
                    focused_monitor(Message::GameAt)
                }
            }
            Message::GameAt(Some(name)) => {
                let binds = hyprshell_core::config::home(&self.state.config.game.binds);
                // Without the file the card says that it has no keys.
                self.state.keys = Arc::new(hyprshell_core::keys::tagged(&std::fs::read_to_string(binds).unwrap_or_default()));
                self.state.open_game(&name);
                self.reconcile()
            }
            Message::GamePointer(what) => {
                use sheet::Pointer::*;
                self.game(|g, a| match what {
                    Press(spot, on, at) => g.press(spot, on, at, a),
                    Drag(at) => g.drag(at, a),
                    Release => {
                        g.release();
                        None
                    }
                    Wheel(spot, up) => g.scroll(spot, up, a),
                    Over(spot) => {
                        g.over = spot;
                        None
                    }
                })
            }
            Message::GameKey(id, key) => match self.names.get(&id) {
                Some((_, Role::Game)) => self.game(|g, a| g.key(key, a)),
                _ => Task::none(),
            },
            Message::GameFilter(text) => self.game(|g, a| {
                g.filter(text, a.now);
                None
            }),
            Message::GameSure => self.game(|g, a| {
                g.panel.refresh(a.now);
                None
            }),
            Message::Ordered(order, result) => self.game(|g, a| {
                g.panel.done(order, result);
                g.panel.refresh(a.now);
                None
            }),
            Message::GameKept => {
                self.keeping = false;
                self.keep()
            }
            Message::Machine(sample) => {
                self.state.set_sample(&sample);
                self.game(|g, a| {
                    g.panel.apply(std::sync::Arc::unwrap_or_clone(sample), a.now);
                    None
                })
            }
            Message::Capture(kind, extent) => {
                if self.state.snip.as_ref().is_some_and(|s| s.is_recording()) {
                    return self.update(Message::SnipStop);
                }
                self.asked = Some((kind, extent));
                self.reconcile()
            }
            Message::Ctl(Command::Keyboard) => {
                if self.state.osk_open() {
                    return self.update(Message::Osk(OskHand::Close));
                }
                let provider = self.state.provider;
                blocking(move || Message::OskAt(hypr::ask_focused_monitor(), open_osk(provider)))
            }
            Message::OskTouched(Some(())) if !self.state.osk_open() => self.update(Message::Ctl(Command::Keyboard)),
            Message::OskTouched(_) => Task::none(),
            Message::OskPointer(what) => match what {
                sheet::Pointer::Press(osk::Spot::Key(key), ..) => self.update(Message::Osk(OskHand::Down(key))),
                sheet::Pointer::Press(osk::Spot::Frame, _, (x, y)) => self.update(Message::Osk(OskHand::Grab(x, y))),
                sheet::Pointer::Drag((x, y)) => self.update(Message::Osk(OskHand::Drag(x, y))),
                sheet::Pointer::Release => self.update(Message::Osk(OskHand::Up)),
                sheet::Pointer::Over(Some(osk::Spot::Key(key))) => self.update(Message::Osk(OskHand::Over(Some(key)))),
                sheet::Pointer::Over(_) => self.update(Message::Osk(OskHand::Over(None))),
                sheet::Pointer::Wheel(..) => Task::none(),
            },
            Message::OskKeys(opened) => match self.state.osk.as_ref().filter(|k| k.open).map(|k| k.output.clone()) {
                Some(output) => self.update(Message::OskAt(Some(output), opened)),
                None => Task::none(),
            },
            Message::OskAt(output, opened) => {
                match (output, opened) {
                    (Some(output), Ok((board, door))) => {
                        self.state.open_osk(&output, board);
                        self.osk = Some(door);
                    }
                    (_, Err(e)) => tracing::warn!("on-screen keyboard: {e}"),
                    (None, _) => {}
                }
                self.reconcile()
            }
            Message::Osk(hand) => {
                let strokes = self.state.osk_hand(hand);
                // The compositor may have ended it.
                if !self.osk.as_ref().is_some_and(|door| door.send(strokes)) {
                    self.state.osk_hand(OskHand::Close);
                }
                self.reconcile()
            }
            // The button of the control menu: what `hyprshellctl` says is read in
            // a terminal, and the panel would lie over it.
            Message::Ctl(command @ Command::Healthcheck(_)) => {
                self.state.close_side(Side::Right);
                let start = move || {
                    let e = apps::run_in_terminal(&format!("hyprshellctl {}", command.as_str()), TERMINAL).err()?;
                    tracing::warn!("healthcheck: {e}");
                    let note = Note { id: u32::MAX - 8, ..own_note("hyprshell", "no healthcheck".into(), &e.to_string(), None) };
                    Some(Message::Tell(note, hypr::ask_focused_monitor()?, None))
                };
                Task::batch([self.reconcile(), worker(start)])
            }
            // `hyprshellctl` answers these by itself.
            Message::Ctl(Command::Keys | Command::Tray) => Task::none(),
            Message::Health(answer) => {
                let _ = answer.send(self.health());
                Task::none()
            }
            Message::Ctl(Command::Wallpaper) => {
                if self.state.wall_menu_open() {
                    self.state.close_wall_menu();
                    self.reconcile()
                } else {
                    focused_monitor(Message::WallsAt)
                }
            }
            Message::WallsAt(name) => {
                if let Some(name) = name {
                    self.state.open_wall_menu(&name);
                }
                self.reconcile()
            }
            Message::Walls(hand) => {
                // The pointer takes the keyboard from the field.
                let pressed = matches!(hand, WallHand::Press | WallHand::Button(_));
                let random = match self.state.walls_do(hand) {
                    true => self.random_wall(self.state.wall_target(), self.state.wall_menu.as_ref().map(|m| m.output.clone())),
                    false => Task::none(),
                };
                let focus = if pressed && self.state.wall_menu_open() { focus_walls() } else { Task::none() };
                Task::batch([self.reconcile(), random, focus])
            }
            Message::WallFiles(files) => {
                self.state.walls_found(files);
                self.reconcile()
            }
            Message::WallSmall(path, made) => {
                let small = made.map(|(small, picture)| {
                    self.small.insert(path.clone(), picture);
                    small
                });
                if let Err(e) = &small {
                    tracing::warn!("wallpaper: {}: {e}", path.display());
                }
                self.state.small_came(path, small);
                self.reconcile()
            }
            Message::Ctl(Command::WallpaperRandom) => self.random_wall(None, None),
            Message::WallRandom(target, path) => {
                let Some(show) = path.to_str().map(|path| Show::File(path.into())) else { return Task::none() };
                self.state.random_came(show, target.as_deref());
                self.reconcile()
            }
            Message::WallChange => {
                let folder = self.state.config.wallpaper.folder();
                let due = self.state.change_due().into_iter().map(|(output, current)| {
                    let folder = folder.clone();
                    worker(move || match hyprshell_core::pictures::random(&folder, &current) {
                        Ok(path) => Some(Message::WallChanged(output, path)),
                        Err(e) => {
                            tracing::error!("wallpaper: {}: {e}", folder.display());
                            None
                        }
                    })
                });
                let due = Task::batch(due.collect::<Vec<_>>());
                Task::batch([self.reconcile(), due])
            }
            Message::WallChanged(output, path) => {
                // Not over what was chosen meanwhile.
                let now = output.as_deref().map_or(&self.state.config.wallpaper.show, |o| self.state.wall(o)).clone();
                if let (Some(path), Show::File(_)) = (path.to_str(), now) {
                    self.state.change_wall(Show::File(path.into()), output.as_deref());
                }
                self.reconcile()
            }
            // Relative to what, or no text: the config could not hold it.
            Message::Ctl(Command::WallpaperPicture(path)) => match path.to_str().filter(|_| path.is_absolute()) {
                Some(name) => {
                    self.state.read_again(path.clone());
                    self.state.choose(Show::File(name.into()), None);
                    Task::batch([self.reconcile(), self.keep_look()])
                }
                None => {
                    tracing::error!("not a picture the config can name: {}", path.display());
                    Task::none()
                }
            },
            Message::NoPicture(path, why) => {
                tracing::error!("wallpaper: {}: {why}", path.display());
                let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy();
                // The next one takes its place.
                say(Note { id: u32::MAX - 6, ..own_note("wallpaper", "no picture".into(), &format!("{name}: {why}"), None) })
            }
            Message::WallPicture(want, made) => {
                // Another one was chosen meanwhile.
                if !self.vm.pictures.contains(&want) {
                    return Task::none();
                }
                match made {
                    Ok((cuts, inks)) => {
                        self.wall_pictures.insert(want.pic.clone(), cuts);
                        self.state.picture_ready(want, inks);
                        // One that only came in another size is no other view.
                        let walls = self.windows.iter().filter(|((_, role), _)| *role == Role::Wall);
                        let walls = Task::batch(walls.map(|(_, id)| Task::done(Message::Redraw(*id))).collect::<Vec<_>>());
                        Task::batch([self.reconcile(), walls])
                    }
                    Err(e) => {
                        self.state.picture_unreadable(want.pic.clone());
                        Task::batch([self.reconcile(), Task::done(Message::NoPicture(want.pic.path, e))])
                    }
                }
            }
            Message::Ctl(command @ (Command::Ask | Command::Control)) => {
                let side = if command == Command::Ask { Side::Left } else { Side::Right };
                if self.state.side_open(side) {
                    self.state.close_side(side);
                    self.reconcile()
                } else {
                    focused_monitor(move |name| Message::SideAt(side, name))
                }
            }
            Message::SideAt(side, Some(name)) => {
                self.state.open_side(side, &name);
                // A new surface waits for `Opened`, as run does.
                let there = self.windows.contains_key(&(name.clone(), Role::Side(side)));
                let then = match side {
                    Side::Left if there => focus_ask(),
                    Side::Right if self.state.side_open(side) => self.read_machine(&name),
                    _ => Task::none(),
                };
                Task::batch([self.reconcile(), then])
            }
            Message::Ask(ask::Touch::Link(url)) => {
                if let Err(e) = apps::spawn(&["xdg-open".into(), url]) {
                    tracing::warn!("a link of an answer: {e}");
                }
                focus_ask()
            }
            Message::Ask(ask::Touch::Picture(id, line)) => {
                let picture = self.state.ask.picture(id, line);
                let open = worker(move || {
                    if let Err(e) = picture?.open() {
                        tracing::warn!("a picture of an answer: {e}");
                    }
                    None
                });
                Task::batch([open, focus_ask()])
            }
            Message::Ask(ask::Touch::Copy(id, block)) => {
                let Some(text) = self.state.ask.text(id, block) else { return Task::none() };
                let _ = self.state.ask_hand(AskHand::Copied(Some((id, block))));
                let said = Task::perform(tokio::time::sleep(COPIED), |()| Message::AskCopied);
                Task::batch([self.reconcile(), iced::clipboard::write(text), focus_ask(), said])
            }
            Message::AskCopied => {
                let _ = self.state.ask_hand(AskHand::Copied(None));
                self.reconcile()
            }
            Message::Ask(ask::Touch::Hand(hand)) => {
                // What stands in the thread, or comes to stand at its end.
                let down = matches!(hand, AskHand::Pick(_) | AskHand::Send | AskHand::Again | AskHand::Chat(_) | AskHand::Enter | AskHand::Run(..));
                let types = matches!(hand, AskHand::Type(_) | AskHand::Find(_));
                let before = self.state.ask.field.clone();
                let job = self.state.ask_hand(hand);
                let answer = self.answer(job);
                // A command that was written out goes on at its end.
                let cursor = match types || self.state.ask.field == before {
                    true => Task::none(),
                    false => iced::widget::operation::move_cursor_to_end(ask::FIELD),
                };
                let end = match down {
                    true => iced::widget::operation::snap_to(ask::THREAD, iced::widget::operation::RelativeOffset::END),
                    false => Task::none(),
                };
                let focus = if types { Task::none() } else { self.focus_asked() };
                Task::batch([self.reconcile(), focus, cursor, end, answer])
            }
            Message::AskAbout(output, picture) => {
                self.state.open_side(Side::Left, &output);
                // Nothing leaves the machine that is not seen to.
                match self.state.side_open(Side::Left) {
                    true => self.update(ask_hand(AskHand::Picture(picture))),
                    false => Task::none(),
                }
            }
            Message::AskReply(reply) => {
                let job = self.state.ask_reply(reply);
                let answer = self.answer(job);
                Task::batch([self.reconcile(), answer])
            }
            Message::ChatRead(chat) => {
                self.state.ask_restore(chat);
                self.chat_read = true;
                self.reconcile()
            }
            Message::ChatKept => {
                self.chat_keeping = false;
                self.reconcile()
            }
            Message::Page(id, by) if matches!(self.names.get(&id), Some((_, Role::Side(Side::Left)))) => scroll_ask(id, by as f32 * ask::PAGE),
            Message::Fresh(id) if matches!(self.names.get(&id), Some((_, Role::Side(Side::Left)))) => {
                self.update(ask_hand(AskHand::New))
            }
            // A click beside the field takes its focus; it is for typing.
            Message::Pressed(id) => match self.names.get(&id) {
                Some((_, Role::Side(Side::Left))) if self.state.ask.menu.is_some() => self.update(ask_hand(AskHand::Close)),
                Some((_, Role::Side(Side::Left))) => focus_ask(),
                _ => Task::none(),
            },
            Message::Took(id) => self.unmark(id),
            Message::SideClose(side) => {
                self.state.close_side(side);
                self.reconcile()
            }
            Message::PolkitDoor(door) => {
                if door.is_none() {
                    self.state.polkit_lost();
                }
                self.polkit = door;
                self.reconcile()
            }
            Message::Polkit(event, focused) => {
                let orders = self.state.polkit_take(event, focused.as_deref());
                self.polkit_obey(orders)
            }
            Message::PolkitHand(hand) => {
                let orders = self.state.polkit_hand(hand);
                self.polkit_obey(orders)
            }
            Message::NotesServer(server) => {
                self.notes_server = Some(server);
                Task::none()
            }
            Message::NoteArrived(note, focused) => {
                let signals = self.state.note_arrived(note, focused);
                self.tell(&signals)
            }
            Message::NotesRead(notes) => {
                self.state.notes.restore(notes);
                self.notes_read = true;
                self.reconcile()
            }
            // A second after the last change, not the first.
            Message::NotesKeep(at) if at != self.state.notes.changes() => keep_notes_soon(self.state.notes.changes()),
            Message::NotesKeep(_) => {
                let Some(path) = history::path() else { return Task::none() };
                self.notes_kept = self.state.notes.changes();
                let notes = self.state.notes.history().to_vec();
                blocking(move || keep_notes(&path, &notes)).map(|()| Message::NotesKept)
            }
            Message::NotesKept => {
                self.notes_keeping = false;
                self.reconcile()
            }
            Message::NoteWithdrawn(id) => {
                let signals = self.state.notes.withdraw(id, self.state.now);
                self.tell(&signals)
            }
            Message::NoteClick(id, click) => {
                let (now, notes) = (self.state.now, &mut self.state.notes);
                let signals = match click {
                    toasts::Click::Dismiss => notes.dismiss(id, now),
                    toasts::Click::Open => notes.act(id, notify::DEFAULT_ACTION, now),
                    toasts::Click::Action(nth) => match notes.history().iter().find(|n| n.id == id).and_then(|n| n.buttons().nth(nth)).map(|a| a.key.clone()) {
                        Some(key) => notes.act(id, &key, now),
                        None => Vec::new(),
                    },
                };
                self.tell(&signals)
            }
            Message::NotePointer(y) => {
                self.state.notes.point(y, self.state.now);
                self.reconcile()
            }
            Message::Ctl(Command::Snip) => self.snip(Kind::Picture),
            Message::Ctl(Command::SnipEdit) => self.snip(Kind::Editor),
            Message::Ctl(Command::SnipAsk) => self.snip(Kind::Ask),
            Message::Ctl(Command::SnipSearch) => self.snip(Kind::Search),
            Message::Ctl(Command::SnipDraw) => self.snip(Kind::Draw),
            Message::Ctl(Command::SnipPin) => self.snip(Kind::Pin),
            Message::Ctl(Command::SnipScroll) => self.snip(Kind::Scroll),
            Message::Ctl(Command::RecordGif) => self.snip(Kind::Gif),
            Message::Ctl(Command::Record) => self.snip(Kind::Video),
            Message::Ctl(Command::RecordSound) => self.snip(Kind::Sound),
            Message::Ctl(Command::Ocr) => self.snip(Kind::Text),
            Message::Ctl(Command::OcrTranslate) => self.snip(Kind::Translation),
            Message::SnipAt(captured) => {
                self.state.capturing = false;
                let Some(c) = captured.filter(|_| self.state.snip.is_none()) else { return self.reconcile() };
                self.state.open_snip(c.kind, c.screens.clone(), c.pointer);
                self.frozen = c.frames.clone();
                if c.whole {
                    return self.snip_do(|s, now| s.key(shots::Key::Space, now));
                }
                let opened = self.reconcile();
                let content = self.state.config.snip.boxes.contains(&Boxes::Content);
                let looks = c.screens.iter().filter(|_| content).filter_map(|screen| {
                    let (screen, frozen) = (screen.clone(), self.frozen.get(&screen.name)?.clone());
                    Some(worker(move || {
                        let found = screen.content(&frozen.frame);
                        Some(Message::SnipContent(frozen, screen.name, found))
                    }))
                });
                Task::batch(std::iter::once(opened).chain(looks).collect::<Vec<_>>())
            }
            Message::SnipContent(of, name, found) => {
                // Not for one that was opened since.
                if !self.frozen.get(&name).is_some_and(|now| Arc::ptr_eq(now, &of)) {
                    return Task::none();
                }
                tracing::debug!("snip: {} content boxes on {name}", found.iter().flatten().count());
                self.snip_do(|s, _| {
                    s.add_content(&name, found);
                    Act::None
                })
            }
            Message::SnipInput(id, input) => {
                let Some((name, Role::Snip)) = self.names.get(&id).cloned() else { return Task::none() };
                if let Some((on, at, drawing)) = self.state.snip.as_mut().and_then(|s| s.drawing()) {
                    let hand = match input {
                        _ if on != name => return Task::none(),
                        snip::Input::Moved(at) => shots::Hand::Moved(at),
                        snip::Input::Press { left: true } => shots::Hand::Press(at),
                        snip::Input::Release => shots::Hand::Release,
                        snip::Input::Scroll { bigger: true } => shots::Hand::Width(drawing.width + 1),
                        snip::Input::Scroll { bigger: false } => shots::Hand::Width(drawing.width.saturating_sub(1)),
                        snip::Input::Press { .. } | snip::Input::Key(_) => return Task::none(),
                    };
                    return self.snip_draw(hand);
                }
                self.snip_do(|s, now| match input {
                    snip::Input::Moved(at) => {
                        s.moved(&name, at);
                        Act::None
                    }
                    snip::Input::Press { left } => {
                        s.press(s.at(), if left { How::Copy } else { How::Edit });
                        Act::None
                    }
                    snip::Input::Release => s.release(s.at()),
                    snip::Input::Scroll { bigger } => {
                        s.scroll(bigger);
                        Act::None
                    }
                    snip::Input::Key(key) => s.key(key, now),
                })
            }
            Message::SnipDraw(hand) => self.snip_draw(hand),
            Message::SnipGrew(halt, tall) => {
                if let Some(snip) = &mut self.state.snip {
                    snip.grew(&halt, tall);
                }
                self.reconcile()
            }
            Message::SnipScrolled(halt) => {
                self.state.snip_scrolled(&halt);
                self.reconcile()
            }
            Message::Pinned(output, rect, picture) => {
                let id = self.state.pin(&output, rect);
                self.pinned.insert(id, picture);
                self.reconcile()
            }
            Message::PinGrab(id) => {
                self.state.pins.grab(id);
                self.reconcile()
            }
            Message::PinMoved(id, at) => {
                let Some((name, Role::Pins)) = self.names.get(&id) else { return Task::none() };
                self.state.pin_moved(name, at);
                if self.state.pins.held() { self.reconcile() } else { Task::none() }
            }
            Message::PinLetGo => {
                self.state.pins.let_go();
                Task::none()
            }
            Message::PinClose(id) => {
                self.state.pins.close(id);
                self.reconcile()
            }
            Message::SnipStarted(video) => {
                tracing::info!("recording {}", video.path.display());
                match self.state.snip_started(video) {
                    Some(unwanted) => stop(unwanted, self.state.now),
                    None => self.reconcile(),
                }
            }
            Message::SnipStop => {
                let told = self.state.snip_stop().map(|video| stop(video, self.state.now));
                Task::batch([self.reconcile(), told.unwrap_or_else(Task::none)])
            }
            Message::SnipOver(video, failed) => {
                self.state.snip_over(&video);
                let note = match failed {
                    None => own_note("recorder", format!("{} recorded", video.time(self.state.now)), &self.state.config.snip.videos, Some("open folder")),
                    Some(e) => own_note("recorder", "no video".into(), &e, None),
                };
                let own = video.path.parent().map(|dir| Own::Folder(dir.to_path_buf()));
                self.update(Message::Tell(note, video.output, own))
            }
            Message::Tell(note, output, own) => {
                tracing::info!("{}: {}, {}", note.app, note.title, note.body);
                if let Some(own) = own.filter(|_| note.buttons().next().is_some()) {
                    self.own_notes.insert(note.id, own);
                }
                let signals = self.state.note_arrived(note, Some(output));
                self.tell(&signals)
            }
            Message::Touch(touch) => {
                use control::Touch;
                let order = match touch {
                    Touch::Slide(..) | Touch::Step(..) | Touch::Press(_) | Touch::Rest if std::mem::take(&mut self.state.typing) => {
                        // The field had the keyboard: the arrows were its.
                        return self.update(Message::Touch(touch));
                    }
                    Touch::Slide(slider, to) => self.state.slide(slider, to),
                    Touch::Step(slider, by) => self.state.step_slider(slider, by),
                    Touch::Press(tile) => {
                        self.state.controls.focus = None;
                        self.state.press_tile(tile)
                    }
                    Touch::Menu(tile) => Order::Menu(tile),
                    Touch::Rest => Order::Nothing,
                    Touch::Colors(hand) => {
                        let back = hand == Hand::Back;
                        let order = self.state.colors(hand);
                        // Nothing told the control menu what changed meanwhile.
                        let output = self.state.sides.get(&Side::Right).filter(|_| back).map(|p| p.output.clone());
                        let read = output.map_or_else(Task::none, |output| self.read_machine(&output));
                        return Task::batch([self.obey(order), read]);
                    }
                    Touch::Little(hand) => self.state.little(hand),
                    Touch::Agenda(hand) => {
                        self.state.controls.focus = None;
                        self.state.agenda(hand)
                    }
                    Touch::Note(id, click) => return self.update(Message::NoteClick(id, click)),
                    Touch::Fold(app) => {
                        self.state.notes.fold(&app);
                        Order::Nothing
                    }
                    Touch::DismissApp(app) => {
                        let signals = self.state.notes.dismiss_app(&app, self.state.now);
                        return self.tell(&signals);
                    }
                    Touch::Clear => {
                        let signals = self.state.notes.clear(self.state.now);
                        return self.tell(&signals);
                    }
                };
                self.obey(order)
            }
            Message::Lights(lights) => {
                tracing::info!("can be dimmed: {:?}", lights.iter().map(|l| &l.output).collect::<Vec<_>>());
                self.state.controls.set_lights(lights, self.state.now);
                self.reconcile()
            }
            Message::LightRead(light) => {
                if let Some(light) = light {
                    self.state.controls.set_light(light, self.state.now);
                }
                self.reconcile()
            }
            Message::NightRead(night) => {
                self.state.controls.set_night(night, self.state.now);
                self.reconcile()
            }
            Message::Audio(audio) => {
                self.state.audio_came(audio);
                self.reconcile()
            }
            Message::Net(net) => {
                let order = self.state.controls.set_net(net, self.state.now);
                self.obey(order)
            }
            Message::Bluetooth(bluetooth) => {
                let order = self.state.controls.set_bluetooth(bluetooth, self.state.now);
                self.obey(order)
            }
            Message::Joined(id, well) => {
                self.state.controls.joined(&id, well);
                self.reconcile()
            }
            Message::AgendaKept => {
                self.agenda_keeping = false;
                self.keep_agenda()
            }
            Message::AwakeHeld(lock) => {
                self.state.controls.awake = lock.is_some();
                self.awake = lock;
                self.reconcile()
            }
            Message::Saved(look, kept) => match self.saving.take() {
                // It was changed again while the file was written.
                Some(newer) if newer != look || !self.preset_edits.is_empty() => self.save(newer),
                // What is not in the file is nobody else's either.
                _ if !kept => Task::none(),
                _ => {
                    self.news = Told::of(&look);
                    Task::batch([self.dress_apps(look.apps, look.colors), self.tell_others()])
                }
            },
            Message::Dressed => {
                self.dressing = false;
                self.dress_next()
            }
            Message::Applied => {
                self.telling = false;
                self.tell_others()
            }
            Message::Escape(id) if self.in_ask(id) && self.state.ask.menu.is_some() => self.update(ask_hand(AskHand::Close)),
            Message::Escape(id) => {
                match self.names.get(&id) {
                    Some((_, Role::Run)) => self.state.close_run(),
                    Some((_, Role::Walls)) => self.state.close_wall_menu(),
                    Some((_, Role::Side(Side::Right))) if self.state.back() => {}
                    Some((_, Role::Side(side))) => self.state.close_side(*side),
                    Some((_, Role::Quit)) => self.state.close_quit(),
                    Some((output, Role::Tray(_))) => {
                        let hand = Message::TrayHand(output.clone(), TrayHand::Back);
                        return self.update(hand);
                    }
                    Some((_, Role::Readout(_))) => self.state.close_pops(|_| true),
                    _ => {}
                }
                self.reconcile()
            }
            // Focus the field before the first key can arrive, with the last
            // search selected so that typing replaces it.
            // The fonts come with the first surface, and the notes of before
            // are measured with them.
            Message::Opened(_) if !std::mem::replace(&mut self.notes_asked, true) => {
                let read = blocking(|| {
                    let mut notes = history::path().map(|path| history::load(&path)).unwrap_or_default();
                    notes.iter_mut().for_each(toasts::cut);
                    notes
                });
                let chat = blocking(|| Chat::path().map(|path| Chat::load(&path)).unwrap_or_default());
                Task::batch([read.map(Message::NotesRead), chat.map(Message::ChatRead), self.config_note(), self.update(message)])
            }
            Message::Opened(id) => {
                let Some((output, role)) = self.names.get(&id) else { return Task::none() };
                match role {
                    Role::Shade => self.raise(output, |role| matches!(role, Role::Edge | Role::Bar), Layer::Top),
                    // They are as bright as a window.
                    Role::Pins => {
                        let shade = self.raise(output, |role| *role == Role::Shade, Layer::Top);
                        shade.chain(self.raise(output, |role| matches!(role, Role::Edge | Role::Bar), Layer::Top))
                    }
                    Role::Run => Task::batch([self.focus_run(), self.raise_osk(output)]),
                    Role::Walls => Task::batch([focus_walls(), self.raise_osk(output)]),
                    Role::Side(Side::Left) => Task::batch([focus_ask(), self.raise_osk(output)]),
                    Role::Side(_) | Role::Quit | Role::Game | Role::Auth => self.raise_osk(output),
                    // What hangs over the bar stays over the keys.
                    Role::Away => {
                        let hangs = |role: &Role| matches!(role, Role::Tray(_) | Role::Readout(_));
                        // What was there before and still takes the pointer.
                        let stays = |role: &Role| matches!(role, Role::Side(_) | Role::Quit | Role::Toasts(_) | Role::Snipped | Role::Corner(_));
                        self.raise(output, stays, Layer::Overlay).chain(self.raise_osk(output)).chain(self.raise(output, hangs, Layer::Overlay))
                    }
                    _ => Task::none(),
                }
            }
            Message::Paint => {
                self.state.paint_tick(self.epoch.elapsed());
                self.reconcile()
            }
            Message::Tick | Message::Motion | Message::Wake | Message::Beat => self.reconcile(),
            Message::Redraw(_) => Task::none(),
            // Injected by `to_layer_message`; the runtime consumes them.
            _ => Task::none(),
        }
    }

    /// Put surfaces of an output over all others of their layer. The one mapped
    /// last lies on top, and one that changes its layer counts as mapped anew.
    fn raise(&self, output: &str, which: impl Fn(&Role) -> bool, layer: Layer) -> Task<Message> {
        let other = if layer == Layer::Top { Layer::Overlay } else { Layer::Top };
        let ids = self.windows.iter().filter(|((name, role), _)| name == output && which(role)).map(|(_, id)| *id);
        Task::batch(ids.flat_map(|id| [other, layer].map(|layer| Task::done(Message::LayerChange { id, layer }))))
    }

    /// The on-screen keyboard's keys are for what has just come.
    fn raise_osk(&self, output: &str) -> Task<Message> {
        self.raise(output, |role| *role == Role::Osk, Layer::Overlay)
    }

    /// The clipboard history, when run lists it and has not got it.
    fn read_clips(&mut self) -> Task<Message> {
        match self.state.run.as_mut().is_some_and(|r| r.wants_clips()) {
            true => blocking(|| apps::clip::list(shots::runner())).map(Message::RunClips),
            false => Task::none(),
        }
    }

    /// Put the keyboard in run's field. The last search is selected, so that
    /// typing replaces it; what is typed after `:` or `;` goes on.
    fn focus_run(&self) -> Task<Message> {
        use iced::widget::operation::{focus, move_cursor_to_end, select_all};
        let looks = self.state.run.as_ref().is_some_and(|r| r.looks_in(apps::CLIPS) || r.looks_in(apps::EMOJI));
        focus(run::ID).chain(if looks { move_cursor_to_end(run::ID) } else { select_all(run::ID) })
    }

    /// Do what run asked for, or keep its field as it was.
    fn run_done(&mut self, action: Option<Action>) -> Task<Message> {
        match action {
            Some(Action::Clip(id)) => {
                let output = self.state.run.as_ref().map(|r| r.output.clone()).unwrap_or_default();
                worker(move || {
                    let e = apps::clip::copy(shots::runner(), id).err()?;
                    Some(Message::Tell(own_note("clipboard", "not copied".into(), &e.to_string(), None), output, None))
                })
            }
            // One that stays after all is listed again.
            Some(Action::Forget(id)) => worker(move || {
                let e = apps::clip::delete(shots::runner(), id).err()?;
                tracing::warn!("cannot delete entry {id} of the clipboard history: {e}");
                Some(Message::RunClips(apps::clip::list(shots::runner())))
            }),
            Some(Action::Window(address, order)) => {
                // As for a workspace: see `act`.
                let after = if order == WindowOrder::Focus { LET_GO } else { Duration::ZERO };
                dispatch(order.dispatch(&address, self.state.provider), after)
            }
            Some(Action::Slash(slash)) => self.slash(slash),
            Some(Action::Retype) => iced::widget::operation::move_cursor_to_end(run::ID),
            Some(action) => act(action),
            // Left and right moved the ring, and the field's caret
            // with it: the last search stays selected.
            None if self.state.run.as_ref().is_some_and(|r| !r.listing && !r.text.is_empty()) => {
                iced::widget::operation::select_all(run::ID)
            }
            None => Task::none(),
        }
    }

    /// What qalc makes of the line in run, when it is one for it.
    fn ask_qalc(&mut self) -> Task<Message> {
        let Some(question) = self.state.run.as_mut().and_then(|r| r.wants_math()) else { return Task::none() };
        blocking(move || {
            let answer = apps::sum::qalc(&*runner(), &question);
            (question, answer)
        })
        .map(|(question, answer)| Message::RunMath(question, answer))
    }

    /// Do what a line that starts with `/` said. Run is closing.
    fn slash(&mut self, slash: Slash) -> Task<Message> {
        let output = self.state.run.as_ref().map(|r| r.output.clone()).unwrap_or_default();
        let failed = move |app: &'static str, title: &str, e: String| Some(Message::Tell(own_note(app, title.into(), &e, None), output, None));
        match slash {
            Slash::Accent(Some(color)) => self.update(Message::Accent(color)),
            Slash::Accent(None) => {
                // It freezes the screen: run is off it by then.
                let left = self.state.run.as_ref().map_or(Duration::ZERO, |r| r.gone_in(self.state.now)) + LEFT;
                worker(move || {
                    std::thread::sleep(left);
                    match shots::runner().read(&["hyprpicker".into(), "--no-fancy".into()]) {
                        // Nothing is said when it was left with esc.
                        Ok(said) => hyprshell_core::Rgba::parse_hex(&String::from_utf8_lossy(&said)).ok().map(Message::Accent),
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => failed("colors", "nothing picked", "hyprpicker is not installed".into()),
                        Err(_) => None,
                    }
                })
            }
            Slash::Mode(mode) => {
                self.state.recolor(|c| c.mode = mode);
                self.keep_look()
            }
            Slash::Paste { count, images } => worker(move || {
                // The window has the keyboard by then.
                std::thread::sleep(LET_GO);
                failed("clipboard", "not pasted", apps::clip::paste(shots::runner(), count, images).err()?)
            }),
            Slash::Todo(text) => {
                self.state.agenda.add(&text);
                self.keep_agenda()
            }
            Slash::Wallpaper => focused_monitor(Message::WallsAt),
            Slash::WipeClipboard => worker(move || failed("clipboard", "not wiped", apps::clip::wipe(shots::runner()).err()?.to_string())),
            Slash::Script { path, args } => {
                let argv: Vec<_> = std::iter::once(path.to_string_lossy().into_owned()).chain(args).collect();
                worker(move || failed("run", "not started", apps::spawn(&argv).err()?.to_string()))
            }
        }
    }

    /// Listen for a song, or stop.
    fn song(&mut self) -> Task<Message> {
        if let Some((id, _)) = self.song.take() {
            self.state.song = false;
            let signals = self.state.notes.withdraw(id, self.state.now);
            return self.tell(&signals);
        }
        let note = Note { transient: true, ..own_note("song", "listening".into(), "again to stop", None) };
        let (id, config) = (note.id, self.state.config.song.clone());
        let (go_on, stop) = std::sync::mpsc::channel();
        self.song = Some((id, go_on));
        self.state.song = true;
        let listen = blocking(move || {
            hyprshell_core::song::listen(shots::runner(), &config, &shots::private_dir(), &stop)
        });
        let said = focused_monitor(move |name| Message::NoteArrived(note.clone(), name));
        Task::batch([self.reconcile(), said, listen.map(move |heard| Message::SongOver(id, heard))])
    }

    fn song_over(&mut self, id: u32, heard: Heard) -> Task<Message> {
        // Stopped meanwhile, whatever it heard.
        if self.song.take_if(|(now, _)| *now == id).is_none() {
            return Task::none();
        }
        self.state.song = false;
        let mut note = match heard {
            Heard::Track(track) => {
                let mut note = own_note("song", track.title.clone(), &track.artist, Some("youtube"));
                if track.page.is_some() {
                    note.actions.push(notify::Action { key: notify::DEFAULT_ACTION.into(), label: "shazam".into() });
                }
                self.own_notes.insert(id, Own::Song { video: track.video(), page: track.page });
                note
            }
            Heard::Unknown => own_note("song", "not recognised".into(), "nobody knows this one", None),
            Heard::Failed(e) => own_note("song", "not recognised".into(), &e, None),
            Heard::Stopped => return self.reconcile(),
        };
        // In the place of the one that said it listens.
        note.id = id;
        focused_monitor(move |name| Message::NoteArrived(note.clone(), name))
    }

    /// Enter or a click in the quit menu: it closes, and the session does
    /// what the selected entry says.
    fn quit_pick(&mut self) -> Task<Message> {
        if let Some(action) = self.state.quit_pick() {
            tracing::info!("quit menu: {}", action.name());
            return Task::batch([self.reconcile(), self.session(action, false)]);
        }
        self.reconcile()
    }

    /// Hyprland's config anew and a new shell in the place of this one, unless
    /// something would be lost.
    fn restart(&mut self) -> Task<Message> {
        let note = |title: &str, why: &str| Note { id: u32::MAX - 8, ..own_note("hyprshell", title.into(), why, None) };
        if let Some(why) = self.state.restart_waits_for() {
            tracing::info!("not restarted: {why}");
            return say(note("not restarted", why));
        }
        tracing::info!("restarting");
        let keep = self.keep_all();
        worker(move || {
            keep();
            if dry_run() {
                tracing::warn!("dry run, Hyprland is not told to reload");
            } else if let Err(e) = hypr::request("reload") {
                tracing::warn!("hyprland: {e}");
            }
            let e = hyprshell_core::restart::anew();
            // It had put this back to what a new program expects.
            // SAFETY: what Rust itself does before `main`.
            unsafe { libc::signal(libc::SIGPIPE, libc::SIG_IGN) };
            tracing::error!("not restarted: {e}");
            Some(Message::Tell(note("not restarted", &e.to_string()), hypr::ask_focused_monitor()?, None))
        })
    }

    /// What is not in a file yet goes there. Blocking, for another thread.
    fn keep_all(&self) -> impl FnOnce() + Send + 'static {
        let notes = self.notes_read.then(|| self.state.notes.history().to_vec());
        let chat = self.chat_read.then(|| self.state.ask.chat());
        let asks = self.state.config.ask.clone();
        move || {
            if let Some(chat) = chat {
                keep_chat(&chat, &asks);
            }
            if let (Some(notes), Some(path)) = (notes, history::path()) {
                keep_notes(&path, &notes);
            }
        }
    }

    /// Do it to the session. When that ends it, what is not in a file yet
    /// goes there first, then the programs end, then the session. A machine
    /// that cannot be locked does not go to sleep, unless it `must`.
    fn session(&self, action: session::Action, must: bool) -> Task<Message> {
        let provider = self.state.provider;
        let keep = self.keep_all();
        let run = move || {
            let failed = |title: &str, e: String| {
                tracing::error!("{}: {title}: {e}", action.name());
                let note = Note { id: u32::MAX - 4, ..own_note("session", title.into(), &e, None) };
                Some(Message::Tell(note, hypr::ask_focused_monitor()?, None))
            };
            if action.locks_first() {
                let locked = || hypr::request("locked").is_ok_and(|reply| reply.trim() == "true");
                // Nothing locks in a dry run.
                let at_most = if dry_run() { Duration::ZERO } else { LOCKED_WITHIN };
                let open = match session::lock_first(locked, at_most, apps::spawn) {
                    Ok(true) => None,
                    Ok(false) => Some("the lock screen did not come".to_string()),
                    Err(e) => Some(e.to_string()),
                };
                match open {
                    Some(e) if !must && !dry_run() => return failed("still awake", e),
                    Some(e) => tracing::warn!("{}: {e}", action.name()),
                    None => {}
                }
            }
            if action.ends() {
                keep();
                let windows = hypr::clients().map_err(|e| tracing::warn!("windows: {e}")).unwrap_or_default();
                let proc = std::path::Path::new("/proc");
                let pids = session::programs(windows.iter().map(|w| w.pid), proc);
                // Nobody was told anything in a dry run.
                let at_most = if dry_run() { Duration::ZERO } else { END_PROGRAMS };
                match session::end(&pids, proc, at_most, apps::spawn) {
                    Ok(true) => {}
                    Ok(false) => tracing::warn!("{}: a program did not end by itself", action.name()),
                    Err(e) => tracing::warn!("{}: {e}", action.name()),
                }
            }
            action.run(provider, apps::spawn).err().and_then(|e| failed("not done", e.to_string()))
        };
        worker(run)
    }

    /// One of the commands of snip: open it, turn it into this kind, close it,
    /// or end a recording.
    fn snip(&mut self, kind: Kind) -> Task<Message> {
        let refused = |app, title: &'static str, body| focused_monitor(move |name| Message::NoteArrived(own_note(app, title.into(), body, None), name));
        if kind == Kind::Search && self.state.config.snip.search_host.is_empty() {
            return refused("image search", "not set up", "name a host in the config: [snip] search_host");
        }
        match &self.state.snip {
            None => self.capture(kind, false, Duration::ZERO),
            Some(s) if s.scrolling().is_some() && matches!(kind, Kind::Scroll | Kind::Picture) => self.update(Message::SnipStop),
            Some(s) if s.scrolling().is_some() => refused("snip", "not now", "a page is on its way into a picture"),
            Some(s) if s.is_recording() && (kind.is_video() || kind == Kind::Picture) => self.update(Message::SnipStop),
            // The others have nothing to do with the video, and must not end it.
            Some(s) if s.is_recording() => refused("snip", "not now", "a video is being recorded"),
            // During the flash of the last picture there is nothing to turn,
            // and nothing happens.
            Some(_) => self.snip_do(|s, now| s.again(kind, now)),
        }
    }

    /// Capture every output, before anything of snip is mapped.
    fn capture(&mut self, kind: Kind, whole: bool, after: Duration) -> Task<Message> {
        // The shade is no part of the screen: it goes first.
        let shaded = self.vm.shades.values().any(|alpha| *alpha > 0.0);
        self.state.capturing = true;
        let after = if shaded { after.max(LEFT) } else { after };
        let own: BTreeMap<_, _> = self.outputs.values().map(|name| (name.clone(), snip::panels(&self.vm, name))).collect();
        let boxes = self.state.config.snip.boxes.clone();
        let picture = worker(move || {
            std::thread::sleep(after);
            let captured = capture(kind, whole, &own, &boxes);
            Some(Message::SnipAt(captured.map_err(|e| tracing::error!("snip: {e}")).ok().map(Arc::new)))
        });
        Task::batch([Task::done(Message::Wake), picture])
    }

    /// Input for the selection, and what comes of it.
    fn snip_do(&mut self, input: impl FnOnce(&mut shots::Selection, Duration) -> Act) -> Task<Message> {
        let job = self.state.snip_do(input);
        self.snip_job(job)
    }

    /// The same for a picture that is drawn on.
    fn snip_draw(&mut self, hand: shots::Hand) -> Task<Message> {
        let job = self.state.snip_draw(hand);
        if let Some((output, _, drawing)) = self.state.snip.as_mut().and_then(|s| s.drawing())
            && let Some(frozen) = self.frozen.get(output)
            && let Some(part) = drawing.take_stale()
        {
            frozen.draw(part, drawing.shapes(), drawing.typing());
        }
        self.snip_job(job)
    }

    fn snip_job(&mut self, job: Option<Job>) -> Task<Message> {
        let done = match job {
            Some(Job::Shot { screen, rect, how, shapes }) => match self.frozen.get(&screen.name).cloned() {
                Some(frozen) => {
                    let config = self.state.config.clone();
                    worker(move || {
                        let area = shots::cut(rect, screen.size, (frozen.frame.width, frozen.frame.height));
                        let picture = shots::painted(&frozen.frame, &shapes, area);
                        Some(match how {
                            How::Copy | How::Edit | How::OtherEditor | How::Save => shoot(&screen, &picture, how, &config.snip),
                            How::Pin => {
                                let handle = iced::widget::image::Handle::from_rgba(picture.width, picture.height, picture.rgba());
                                Message::Pinned(screen.name.clone(), rect, handle)
                            }
                            // Those are no jobs: see `Snip::follow`.
                            How::Draw | How::Scroll => return None,
                            How::Ask => Message::AskAbout(screen.name.clone(), Picture(Arc::new(picture.at_most(PICTURE_SIDE)))),
                            How::Text | How::Translate | How::Search => read(&screen, &picture, how, &config),
                        })
                    })
                }
                None => Task::none(),
            },
            Some(Job::Scroll { screen, rect, halt }) => scroll(screen, rect, halt, self.state.config.snip.clone()),
            Some(Job::Record { screen, rect, kind }) => {
                let config = &self.state.config.snip;
                let kind = if kind == Kind::Video && config.sound { Kind::Sound } else { kind };
                record(screen, rect, kind, &config.videos, self.epoch)
            }
            None => Task::none(),
        };
        Task::batch([self.reconcile(), done])
    }

    /// What nothing reports by itself, read when the control menu opens.
    fn read_machine(&self, output: &str) -> Task<Message> {
        let all = self.state.config.light.screens == Screens::All;
        let lights = self.state.controls.lights.iter().flatten().filter(|l| all || l.output == output).cloned();
        let lights: Vec<_> = lights.map(|light| blocking(move || light.read(&*runner())).map(Message::LightRead)).collect();
        // It also starts hyprsunset when nobody has.
        let night = blocking(|| night::start(&*runner())).map(Message::NightRead);
        // Only for what has a place to show it.
        let notes = Tab::ALL.contains(&Tab::Notes).then(|| blocking(|| jotter::load(&jotter::path())).map(Message::Jotter));
        Task::batch(lights.into_iter().chain([night]).chain(notes))
    }

    /// How the shell is, as one line. It changes nothing.
    fn health(&self) -> String {
        let name = |role: &Role| if let Role::Corner(_) = role { "corner".into() } else { format!("{role:?}").to_lowercase() };
        let surface = |(output, role): &Key| health::Surface { output: output.clone(), role: name(role), level: layer(*role) as u8 };
        health::Shell {
            version: env!("CARGO_PKG_VERSION").into(),
            pid: std::process::id(),
            up_ms: self.epoch.elapsed().as_millis() as u64,
            path: std::env::var("PATH").unwrap_or_default(),
            visible: self.state.visible,
            config_used: self.state.config_error.is_none(),
            outputs: self.outputs.values().cloned().collect(),
            surfaces: places(&self.vm).keys().map(surface).collect(),
            notifications: self.notes_server.is_some(),
            polkit: self.polkit.is_some(),
        }
        .line()
    }

    fn read_config(&self) -> Result<Config, String> {
        Config::again(&self.config_path, &self.state.config).map_err(|e| e.to_string())
    }

    fn set_config(&mut self, result: Result<Config, String>) -> Task<Message> {
        let before = self.state.config.control.awake;
        self.state.set_config(result);
        grain::set_pace(self.state.config.motion.pace().controls);
        let c = &self.state.controls;
        // Only a change in the file moves the button.
        let order = match self.state.config.control.awake {
            on if on == before || on == c.awake => Order::Nothing,
            _ => self.state.press_tile(Tile::Awake),
        };
        let problem = self.config_note();
        Task::batch([self.obey(order), self.obey(Order::GameMode), problem])
    }

    /// A config that cannot be used is a card until it can: the shell goes on
    /// with the last good one, which looks as if saving did nothing.
    fn config_note(&mut self) -> Task<Message> {
        const NOTE: u32 = u32::MAX - 7;
        match &self.state.config_error {
            Some(e) => {
                // A card has room for the problem or for the path.
                let e = e.strip_prefix(&format!("{}: ", self.config_path.display())).unwrap_or(e);
                say(Note { id: NOTE, transient: true, ..own_note("config", "not used".into(), e, None) })
            }
            None => {
                let signals = self.state.notes.withdraw(NOTE, self.state.now);
                self.tell(&signals)
            }
        }
    }

    /// Tell Hyprland to be as game mode wants it: one telling at a time, and
    /// the last state always. It is told in a dry run too, like the dispatches of
    /// the workspaces: it is the bench's own Hyprland.
    fn set_effects(&mut self) -> Task<Message> {
        let (off, provider) = (self.state.game_mode.effects_off(), self.state.provider);
        if self.effects_telling || self.effects_off == off {
            return Task::none();
        }
        self.effects_telling = true;
        self.effects_off = off;
        tracing::info!("hyprland's effects: {}", if off { "off" } else { "as in its config" });
        blocking(move || {
            if let Err(e) = hypr::set_effects_off(off, provider) {
                tracing::error!("{e}");
            }
        })
        .map(|()| Message::EffectsSet)
    }

    /// A volume or light key, or a notch of the wheel.
    fn press(&mut self, press: Press, output: &str) -> Task<Message> {
        let step = self.state.press(press, output);
        tracing::debug!("{press:?} on {output}: {step:?}");
        match step {
            Step::Do(orders) => Task::batch([self.obey_all(orders), self.reconcile()]),
            Step::Wait => Task::none(),
            Step::Read(Need::Sound) => {
                let read = || Audio::read(&*runner()).map_err(|e| tracing::warn!("sound: {e}")).ok();
                blocking(read).map(Message::SoundRead)
            }
            Step::Read(Need::Light(panel)) => {
                let read = move || (panel.and_then(|l| l.read(&*runner())), Night::read(&*runner()));
                blocking(read).map(|(panel, night)| Message::GammaRead(panel, night))
            }
        }
    }

    fn obey_all(&mut self, orders: Vec<Order>) -> Task<Message> {
        Task::batch(orders.into_iter().map(|order| self.obey(order)).collect::<Vec<_>>())
    }

    /// The time is over, or nobody wants to wait. The battery is read once
    /// more: the charger may have come while the machine slept.
    fn battery_over(&mut self, action: session::Action) -> Task<Message> {
        let file = self.battery.clone();
        let look = blocking(move || file.and_then(|file| hyprshell_core::vitals::sysfs::read_battery(&file)));
        Task::batch([self.reconcile(), look.map(move |battery| Message::BatteryOver(action, battery))])
    }

    /// Say what there is to say about it.
    fn battery_read(&mut self, battery: &hyprshell_core::vitals::sysfs::Battery) -> Task<Message> {
        let orders = self.state.set_battery(battery.clone());
        if let (Some(text), Some(path)) = (self.state.controls.drain.news(), Drain::path()) {
            keep_text(path, text);
        }
        let power = self.obey_all(orders);
        let said = self.state.battery_said(battery);
        if let Some(Err(e)) = said.sound.map(|argv| apps::spawn(&argv)) {
            tracing::warn!("battery: {e}");
        }
        let gone = match said.withdraw {
            true => {
                let signals = self.state.notes.withdraw(battery::NOTE, self.state.now);
                self.tell(&signals)
            }
            false => Task::none(),
        };
        // On its card at once: a countdown without one is `not yet`.
        let note = said.note.map_or_else(Task::none, |mut note| {
            tracing::info!("battery: {}, {}", note.title, note.body);
            toasts::cut(&mut note);
            self.own_notes.insert(note.id, Own::Battery);
            let output = self.state.focused_output();
            let signals = self.state.note_arrived(note, Some(output));
            self.tell(&signals)
        });
        Task::batch([power, gone, note, self.reconcile()])
    }

    fn write(&mut self, write: Write) {
        self.writer.get_or_insert_with(|| Writer::new(runner())).set(write);
    }

    /// Do to the machine what a hand on the control menu asked for.
    fn obey(&mut self, order: Order) -> Task<Message> {
        if order != Order::Nothing {
            tracing::debug!("control menu: {order:?}");
        }
        if let Order::Type(_) = order {
            self.state.take_keyboard(Keys::Control);
        }
        if let Order::Profile(turn) = &order {
            self.state.profile_turns(turn);
        }
        let failed = |what: Result<(), String>| {
            if let Err(e) = what {
                tracing::warn!("{e}");
            }
        };
        let task = match order {
            Order::Nothing => Task::none(),
            Order::Write(write) => {
                self.write(write);
                Task::none()
            }
            Order::Mute(node, muted) => {
                blocking(move || failed(node.mute(&*runner(), muted).map_err(|e| e.to_string()))).discard()
            }
            Order::Bus(calls) if !bus_allowed() => {
                tracing::warn!("dry run, not called: {calls:?}");
                Task::none()
            }
            Order::Bus(calls) => {
                let run = move || {
                    let done = hyprshell_core::sysbus::SystemBus::connect().and_then(|bus| bus.run(&calls));
                    failed(done.map_err(|e| format!("{calls:?}: {e}")));
                };
                blocking(run).discard()
            }
            Order::Join { id, calls } if !bus_allowed() => {
                tracing::warn!("dry run, not called: {calls:?}");
                Task::done(Message::Joined(id, false))
            }
            Order::Join { id, calls } => {
                let run = move || {
                    let done = hyprshell_core::sysbus::SystemBus::connect().and_then(|bus| bus.run(&calls));
                    done.map_err(|e| tracing::warn!("{calls:?}: {e}")).is_ok()
                };
                blocking(run).map(move |well| Message::Joined(id.clone(), well))
            }
            Order::Scan { start, .. } if !bus_allowed() => {
                tracing::warn!("dry run, not called: {start:?}");
                Task::none()
            }
            Order::Scan { start, stop } => {
                let (tx, over) = std::sync::mpsc::channel::<()>();
                self.scan = Some(tx);
                let run = move || {
                    let scan = || {
                        let bus = hyprshell_core::sysbus::SystemBus::connect()?;
                        bus.run(&start)?;
                        // It is over when the sender is gone: see `reconcile`.
                        let _ = over.recv();
                        bus.run(&stop)
                    };
                    failed(scan().map_err(|e| format!("{start:?}: {e}")));
                };
                blocking(run).discard()
            }
            Order::Choose(node) => blocking(move || failed(node.choose(&*runner()).map_err(|e| e.to_string()))).discard(),
            // The field is there once the view is new.
            Order::Type(field) => {
                let id = match field {
                    Field::Password => little::FIELD,
                    Field::Task => agenda::FIELD,
                    Field::Hex => color::FIELD,
                    Field::Preset => little::NAME_FIELD,
                };
                let all = match field {
                    Field::Hex | Field::Preset => iced::widget::operation::select_all(id),
                    _ => Task::none(),
                };
                let kept = self.keep_agenda();
                return Task::batch([kept, self.reconcile().chain(iced::widget::operation::focus(id)).chain(all)]);
            }
            Order::Keep => self.keep_agenda(),
            Order::Copy(text) => iced::clipboard::write(text),
            Order::Profile(turn) if !bus_allowed() => {
                tracing::warn!("dry run, the power profile stays: {turn:?}");
                Task::none()
            }
            Order::Profile(turn) => blocking(move || {
                let done = Power::turned(&turn);
                (turn, done)
            })
            .map(|(turn, done)| Message::Turned(turn, done)),
            Order::GameMode => {
                let orders = self.state.follow_game_mode();
                self.obey_all(orders)
            }
            Order::Effects => self.set_effects(),
            Order::Do(command) => self.update(Message::Ctl(command)),
            Order::Start(argv) => {
                failed(apps::spawn(&argv).map_err(|e| e.to_string()));
                Task::none()
            }
            Order::StartNight => blocking(|| night::start(&*runner())).map(Message::NightRead),
            Order::HoldAwake if !bus_allowed() => {
                tracing::warn!("dry run, the machine is not kept awake");
                self.state.controls.awake = true;
                blocking(|| awake::remember(true)).discard()
            }
            Order::HoldAwake => {
                let hold = || {
                    awake::remember(true);
                    Awake::hold().map(Arc::new).inspect_err(|e| tracing::warn!("cannot keep awake: {e}")).ok()
                };
                blocking(hold).map(Message::AwakeHeld)
            }
            Order::LetSleep => {
                self.awake = None;
                blocking(|| awake::remember(false)).discard()
            }
            Order::Save => {
                let orders = self.state.follow_game_mode();
                // Another rhythm changes a round that stands.
                Task::batch([self.keep_look(), self.keep_agenda(), self.obey_all(orders)])
            }
            Order::Preset(edit) => {
                self.preset_edits.push(edit);
                self.keep_look()
            }
            Order::Menu(tile) => {
                let order = self.state.open_little(tile);
                return self.obey(order);
            }
        };
        Task::batch([self.reconcile(), task])
    }

    /// Do what the ask panel wants on a thread of its own, which ends with it,
    /// and stop what nobody waits for any more. The panel may close meanwhile:
    /// this task belongs to the shell.
    fn answer(&mut self, job: Option<hyprshell_core::ask::Job>) -> Task<Message> {
        use iced::futures::{SinkExt, channel::mpsc, executor::block_on};
        self.answers.retain(|(id, stop)| {
            let waits = self.state.ask.pending(*id);
            if !waits {
                stop.now();
            }
            waits
        });
        let Some(job) = job else { return Task::none() };
        let stop = hyprshell_core::ask::Stop::default();
        self.answers.push((job.id(), stop.clone()));
        let (mut tx, rx) = mpsc::channel(16);
        let (config, path) = (self.state.config.clone(), self.config_path.clone());
        std::thread::spawn(move || {
            hyprshell_core::ask::work(job, &config, &path, &stop, move |reply| {
                let _ = block_on(tx.send(reply));
            });
        });
        Task::run(rx, Message::AskReply)
    }

    fn in_ask(&self, id: window::Id) -> bool {
        matches!(self.names.get(&id), Some((_, Role::Side(Side::Left))))
    }

    /// The keys belong to the list of models or of tools.
    fn in_ask_list(&self, id: window::Id) -> bool {
        self.in_ask(id) && self.state.ask.menu.as_ref().is_some_and(|m| m.list != AskList::Chats)
    }

    /// The list over the ask panel is that of a `/`: the field types on.
    fn types_command(&self) -> bool {
        self.state.ask.menu.as_ref().is_some_and(|m| m.list == AskList::Commands)
    }

    /// Nothing of the thread is marked any more.
    fn unmark(&self, id: window::Id) -> Task<Message> {
        match self.in_ask(id) {
            true => Task::batch([passage::unmark(), Task::done(Message::Redraw(id))]),
            false => Task::none(),
        }
    }

    /// Give the keyboard to what is typed in now; a list of models or tools
    /// has no field, and takes it from the one below.
    fn focus_asked(&self) -> Task<Message> {
        iced::widget::operation::focus(match self.state.ask.menu.as_ref().map(|m| m.list) {
            None | Some(AskList::Commands) => ask::FIELD,
            Some(AskList::Chats) => ask_lists::FIND,
            Some(_) => "nothing",
        })
    }

    fn in_colors(&self, id: window::Id) -> bool {
        matches!(self.names.get(&id), Some((_, Role::Side(Side::Right)))) && self.state.color_open()
    }

    /// Another picture of the folder than the one that is there, for one screen
    /// or for all.
    fn random_wall(&self, target: Option<String>, seen: Option<String>) -> Task<Message> {
        let wall = &self.state.config.wallpaper;
        let current = seen.as_deref().map_or(&wall.show, |output| self.state.wall(output)).path().unwrap_or_default();
        let folder = wall.folder();
        worker(move || match hyprshell_core::pictures::random(&folder, &current) {
            Ok(picture) => Some(Message::WallRandom(target, picture)),
            Err(e) => Some(Message::NoPicture(folder, e)),
        })
    }

    fn keep_look(&mut self) -> Task<Message> {
        let look = Look::of(&self.state.config);
        match self.saving.replace(look.clone()) {
            // The write that is under way sees that this is newer.
            Some(_) => Task::none(),
            None => self.save(look),
        }
    }

    fn save(&mut self, look: Look) -> Task<Message> {
        self.saving = Some(look.clone());
        let path = self.config_path.clone();
        let edits = std::mem::take(&mut self.preset_edits);
        let write = move || {
            // Before the look, which adds every preset the file does not have.
            for edit in edits {
                if let Err(e) = edit.write(&path) {
                    tracing::error!("the preset in the file stays as it is: {e}");
                }
            }
            let kept = config::write_look(&path, &look).map_err(|e| tracing::error!("the look is not kept: {e}")).is_ok();
            (look, kept)
        };
        blocking(write).map(|(look, kept)| Message::Saved(look, kept))
    }

    /// The programs of `[apps]` get these colors: one writing at a time, and
    /// the last colors always. Files that are right already are left alone. Not
    /// while the config is rejected: what runs then is not what the user wrote.
    fn dress_apps(&mut self, apps: Apps, colors: Colors) -> Task<Message> {
        if self.state.config_error.is_some() {
            return Task::none();
        }
        self.wear = Some((apps, colors));
        self.dress_next()
    }

    fn dress_next(&mut self) -> Task<Message> {
        let Some((apps, colors)) = self.wear.take_if(|_| !self.dressing) else { return Task::none() };
        self.dressing = true;
        blocking(move || match programs::Home::find() {
            Some(home) => {
                for problem in programs::follow(&home, &apps, &colors, &*runner()) {
                    tracing::error!("colors: {problem}");
                }
            }
            None => tracing::info!("dry run: no colors for other programs"),
        })
        .map(|()| Message::Dressed)
    }

    /// Hand what the file says now to the command of the config, if it is
    /// news to it: one at a time, and the last state always.
    fn tell_others(&mut self) -> Task<Message> {
        if self.telling {
            return Task::none();
        }
        let told = self.news.clone();
        let changed = told.changed(&std::mem::replace(&mut self.told, told.clone()));
        let line = self.state.config.colors.apply.clone();
        let Some(changed) = changed.filter(|_| !line.is_empty()) else { return Task::none() };
        self.telling = true;
        blocking(move || {
            tracing::info!("colors: the other programs get the new {changed}");
            if let Err(e) = told.tell(&line, changed) {
                tracing::error!("colors.apply: {e}");
            }
        })
        .map(|()| Message::Applied)
    }

    /// Something happens to the system overlay, and the shell does what follows.
    fn game(&mut self, f: impl FnOnce(&mut Game, &mut Around) -> Option<Ask>) -> Task<Message> {
        let ask = self.state.with_game(f).flatten();
        let table = self.state.game.as_ref().map(|g| &g.panel.system.table);
        let pid = table.and_then(|t| t.selected()).map_or(0, |p| p.pid);
        self.selected.0.store(pid, std::sync::atomic::Ordering::Relaxed);
        // A button that asks stops asking by itself.
        let sure = table.and_then(|t| t.sure_until()).filter(|until| *until > self.state.now).map(|until| until - self.state.now);
        let sure = match sure {
            Some(left) => Task::perform(tokio::time::sleep(left), |()| Message::GameSure),
            None => Task::none(),
        };
        let videos = self.state.config.snip.videos.clone();
        let then = match ask {
            None => Task::none(),
            Some(Ask::Filter) => iced::widget::operation::focus(game::FILTER),
            Some(Ask::Volume(node, volume)) => {
                self.write(Write::Volume(node, volume));
                Task::none()
            }
            Some(Ask::Choose(node)) => blocking(move || {
                if let Err(e) = node.choose(&*runner()) {
                    tracing::error!("sound: {e}");
                }
            })
            .discard(),
            Some(Ask::Capture(kind, extent)) => Task::done(Message::Capture(kind, extent)),
            Some(Ask::Recordings) => blocking(move || {
                let home = std::env::home_dir().unwrap_or_default();
                let folder = shots::folder(&videos, &home);
                if let Err(e) = runner().start(&["xdg-open", &folder.to_string_lossy()]) {
                    tracing::error!("recordings: {e}");
                }
            })
            .discard(),
            Some(Ask::Order(order)) => {
                tracing::info!("process {}: {:?}", order.pid, order.act);
                blocking(move || order_carried_out(order)).map(move |result| Message::Ordered(order, result))
            }
        };
        // The view is new before the filter is given the keyboard.
        Task::batch([self.reconcile(), self.keep(), sure]).chain(then)
    }

    /// Write what the system overlay remembers, when it changed and nothing is
    /// held: one write at a time, and the last state always.
    fn keep(&mut self) -> Task<Message> {
        let held = self.state.game.as_ref().is_some_and(Game::holds);
        if self.keeping || held || self.kept == self.state.kept {
            return Task::none();
        }
        self.keeping = true;
        self.kept = self.state.kept.clone();
        let kept = self.kept.clone();
        blocking(move || {
            let path = hyprshell_core::game::path();
            if let Err(e) = kept.save(&path) {
                tracing::error!("{}: {e}", path.display());
            }
        })
        .map(|()| Message::GameKept)
    }

    /// Write the agenda when it changed: one write at a time, and the last
    /// state always.
    fn keep_agenda(&mut self) -> Task<Message> {
        if self.agenda_keeping || (self.agenda == self.state.agenda && self.jotter == self.state.jotter) {
            return Task::none();
        }
        self.agenda_keeping = true;
        self.agenda = self.state.agenda.clone();
        let agenda = self.agenda.clone();
        let text = (self.jotter != self.state.jotter).then(|| self.state.jotter.clone());
        self.jotter = self.state.jotter.clone();
        blocking(move || {
            if let Some(text) = text {
                let path = jotter::path();
                if let Err(e) = jotter::save(&path, &text) {
                    tracing::error!("{}: {e}", path.display());
                }
            }
            let path = hyprshell_core::agenda::path();
            if let Err(e) = agenda.save(&path) {
                tracing::error!("{}: {e}", path.display());
            }
        })
        .map(|()| Message::AgendaKept)
    }

    /// Tell the senders what became of their notifications.
    fn tell(&mut self, signals: &[Signal]) -> Task<Message> {
        let mut tasks = Vec::new();
        // The shell's own are nobody else's business.
        for signal in signals {
            match signal {
                Signal::Action { id, key } => match self.own_notes.remove(id) {
                    Some(Own::Edit(path)) => {
                        if let Err(e) = shots::edit(shots::runner(), &path, &self.state.config.snip.editor) {
                            tracing::error!("snip: {e}");
                        }
                    }
                    Some(Own::Folder(dir)) => {
                        if let Err(e) = apps::spawn(&["xdg-open".into(), dir.display().to_string()]) {
                            tracing::error!("snip: {e}");
                        }
                    }
                    Some(Own::Song { page, video }) => {
                        let url = if key == notify::DEFAULT_ACTION { page.unwrap_or(video) } else { video };
                        if let Err(e) = apps::spawn(&["xdg-open".into(), url]) {
                            tracing::error!("song: {e}");
                        }
                    }
                    Some(Own::Round) => {
                        self.state.clock(Some(Clock::Pomodoro), Timed::Start);
                        tasks.push(self.keep_agenda());
                    }
                    Some(Own::Battery) if key == battery::SAVE => {
                        tasks.push(self.obey(battery::saver()));
                    }
                    Some(Own::Battery) if key == battery::NOW => {
                        if let Some(action) = self.state.down_now() {
                            tasks.push(self.battery_over(action));
                        }
                    }
                    // `not yet`: its card is gone, and the countdown with it.
                    Some(Own::Battery) | None => {}
                },
                Signal::Closed { id, .. } => {
                    self.own_notes.remove(id);
                }
            }
        }
        if !signals.is_empty() {
            tracing::debug!("notifications: {signals:?}");
        }
        if let Some(server) = &self.notes_server {
            server.emit(signals);
        }
        tasks.push(self.reconcile());
        Task::batch(tasks)
    }

    /// An order for the player with this bus name, or for the one the bar shows.
    fn tell_player(&self, key: Option<&str>, what: media::Do) -> Task<()> {
        let known = self.state.media.find(key).cloned();
        // Hidden, the shell does not follow the players: look again.
        let live = self.state.visible;
        blocking(move || {
            let player = if live { Ok(known) } else { media::order::find(known.as_ref().map(|m| m.key.as_str())) };
            match player {
                Ok(Some(player)) => {
                    tracing::info!("media: {what:?} for {}", player.player);
                    if let Err(e) = media::order::tell(&player, what) {
                        tracing::warn!("media: {}: {e}", player.player);
                    }
                }
                Ok(None) => tracing::info!("media: no player for {what:?}"),
                Err(e) => tracing::warn!("media: {e}"),
            }
        })
    }

    /// Hyprland gives the keyboard to the window below when a surface that had
    /// it goes, or only had the pointer on it, also when another menu still
    /// wants it. That one asks again.
    fn regrab(&self) -> Task<Message> {
        let wants = |key: &Key| holds(&self.vm, key) == Some(KeyboardInteractivity::Exclusive);
        let Some((_, &id)) = self.windows.iter().rev().find(|(key, _)| wants(key)) else { return Task::none() };
        [KeyboardInteractivity::None, KeyboardInteractivity::Exclusive]
            .map(|keyboard_interactivity| Task::done(Message::KeyboardInteractivityChange { id, keyboard_interactivity }))
            .into_iter()
            .fold(Task::none(), Task::chain)
    }

    /// Hyprland says that some keyboard has another layout, also when the
    /// on-screen one itself appeared: only other keys are news.
    fn follow_layout(&self) -> Task<Message> {
        let Some(shown) = self.state.osk.as_ref().filter(|k| k.open).map(|k| k.rules().clone()) else { return Task::none() };
        worker(move || {
            let rules = hypr::keyboard().ok().flatten().filter(|rules| *rules != shown)?;
            Some(Message::OskKeys(keys_of(&rules)))
        })
    }

    /// The helper and polkit hear what the state decided.
    fn polkit_obey(&mut self, orders: Vec<polkit::Order>) -> Task<Message> {
        if let Some(door) = &self.polkit {
            door.obey(orders);
        }
        self.reconcile()
    }

    /// Re-derive the view-model and turn the difference into surface actions:
    /// open, close, re-layout, or redraw exactly the surfaces that changed.
    fn reconcile(&mut self) -> Task<Message> {
        // Their pictures are freed with them.
        if self.state.snip.as_ref().is_none_or(|s| !s.is_picking()) {
            self.frozen.clear();
        }
        self.pinned.retain(|id, _| self.state.pins.has(*id));
        self.state.settle_bars();
        self.state.settle_shades();
        self.state.settle_corners();
        if self.state.stray_menu() && let Some(orders) = &self.tray {
            orders.send(tray_core::Order::Close);
        }
        let art = self.state.next_art();
        let mut new = self.state.view_model();
        // What was down goes up with it.
        if !self.state.osk_open() {
            self.osk = None;
        }
        if new.run.is_none() {
            self.pictures.clear();
        }
        self.wall_pictures.retain(|pic, _| self.state.picture_held(pic));
        self.small.retain(|path, _| self.state.small_kept(path));
        if new.game == self.vm.game {
            new.game = self.vm.game.clone();
        }
        let wanted = places(&new);
        let before = places(&self.vm);
        let mut tasks = Vec::new();
        if self.state.look_news() {
            tasks.push(self.keep_look());
        }
        if let Some(of) = art {
            tasks.push(blocking(move || (small_cover(&of.0), of)).map(|(made, of)| Message::Art(of, made)));
        }
        while let Some(path) = self.state.next_small() {
            tasks.push(blocking(move || (small_picture(&path), path)).map(|(made, path)| Message::WallSmall(path, made)));
        }
        if let Some((disc, wait)) = self.state.next_disc() {
            tasks.push(cd::make(disc, wait).map(|(disc, made)| Message::Disc(disc, made)));
        }
        if let Some(space) = self.state.next_look() {
            // Windows that make room say nothing when they are there.
            tasks.push(query_hypr());
            tasks.push(blocking(move || (flash::eye::look(&space), space)).map(|(seen, space)| Message::Looked(space, seen)));
        }
        if let Some(text) = self.state.light_news() && let Some(path) = lights_file() {
            keep_text(path, text);
        }
        let mark = self.state.change_mark().map(String::from);
        if mark.is_some() && mark != self.change_kept && let (Some(path), Some(text)) = (change_file(), mark.clone()) {
            self.change_kept = mark;
            keep_text(path, text);
        }

        for (key, id) in self.windows.clone() {
            if !wanted.contains_key(&key) {
                tracing::debug!("closing {key:?}");
                self.windows.remove(&key);
                self.names.remove(&id);
                tasks.push(window::close(id));
                if matches!(key.1, Role::Snip | Role::Snipped | Role::Pins | Role::Toasts(_)) || holds(&self.vm, &key).is_some() {
                    self.letting_go.insert(id);
                }
            }
        }

        for (key, place) in &wanted {
            match self.windows.get(key) {
                None => {
                    let Some(global) = self.outputs.iter().find(|(_, n)| **n == key.0).map(|(g, _)| *g) else {
                        continue;
                    };
                    let id = window::Id::unique();
                    tracing::debug!("opening {key:?} as {id}");
                    // The star comes with every focus, which Hyprland says.
                    if key.1 != Role::Star {
                        hyprshell_core::feed::say("hyprshell", &format!("open {:?} {}", key.1, key.0).to_lowercase());
                    }
                    self.windows.insert(key.clone(), id);
                    self.names.insert(id, key.clone());
                    tasks.push(Task::done(Message::NewLayerShell {
                        settings: NewLayerShellSettings {
                            size: place.size,
                            layer: layer(key.1),
                            anchor: place.anchor,
                            exclusive_zone: Some(place.zone),
                            margin: Some(place.margin),
                            keyboard_interactivity: holds(&new, key).unwrap_or(keyboard(key.1)),
                            output_option: OutputOption::GlobalName(global),
                            // Empty input region: the pointer never enters,
                            // so mouse motion never wakes the loop. The bar
                            // and run take it where they hold a `Hit`.
                            events_transparent: !matches!(key.1, Role::Side(_) | Role::Quit | Role::Auth),
                            namespace: Some(NAMESPACE.to_string()),
                            ..Default::default()
                        },
                        id,
                    }));
                }
                Some(&id) => {
                    let moved = before.get(key) != Some(place);
                    if !moved && same_view(&self.vm, &new, key) {
                        continue;
                    }
                    // A leaving panel lets go of the keyboard and the pointer
                    // at once; one that turns around takes them back.
                    if let (Some(was), Some(is)) = (holds(&self.vm, key), holds(&new, key))
                        && was != is
                    {
                        // Hyprland gives the focus away when a layer lets go of
                        // it, so that comes before another one takes it.
                        let at = if is == KeyboardInteractivity::None { 0 } else { tasks.len() };
                        tasks.insert(at, Task::done(Message::KeyboardInteractivityChange { id, keyboard_interactivity: is }));
                        let gone = KeyboardInteractivity::None;
                        let (was, is) = (was != gone, is != gone);
                        // Run and the system overlay tell their own region; see
                        // `run::view` and `game::view`.
                        if was != is && matches!(key.1, Role::Side(_) | Role::Quit | Role::Auth) {
                            let callback = iced_exwlshell::actions::RegionActionCB::new(move |region: &mut iced_exwlshell::actions::InputRegion| {
                                if is {
                                    let _ = region.add(0, 0, i32::MAX, i32::MAX);
                                }
                            });
                            tasks.push(Task::done(Message::SetInputRegion { id, callback }));
                        }
                    }
                    if moved {
                        tasks.push(Task::done(Message::LayoutChange { id, anchor: place.anchor, size: place.size }));
                        tasks.push(Task::done(Message::MarginChange { id, margin: place.margin }));
                        tasks.push(Task::done(Message::ExclusiveZoneChange { id, zone_size: place.zone }));
                    }
                    tasks.push(Task::done(Message::Redraw(id)));
                }
            }
        }

        // The volumes are set by then: dropping it waits for the last one.
        if !new.audio && !new.control && !self.state.writes() && let Some(writer) = self.writer.take() {
            tasks.push(blocking(move || drop(writer)).discard());
        }
        if !new.scanning {
            self.scan = None;
        }
        let handover = self.state.counts_until();
        if self.handover != handover
            && let Some(path) = Handover::path()
        {
            self.handover = handover;
            tasks.push(
                blocking(move || {
                    if let Err(e) = Handover::keep(handover, &path) {
                        tracing::warn!("{}: {e}", path.display());
                    }
                })
                .discard(),
            );
        }
        let game = self.state.game_mode.on;
        if self.game_told != Some(game)
            && let Some(path) = game_mode::mark()
        {
            self.game_told = Some(game);
            tasks.push(
                blocking(move || {
                    if let Err(e) = game_mode::set_mark(game, &path) {
                        tracing::warn!("{}: {e}", path.display());
                    }
                })
                .discard(),
            );
        }
        // Not while nothing changes, and a burst is one write.
        if self.notes_read && !self.notes_keeping && self.notes_kept != self.state.notes.changes() && history::path().is_some() {
            self.notes_keeping = true;
            tasks.push(keep_notes_soon(self.state.notes.changes()));
        }
        if self.chat_read && !self.chat_keeping && self.chat_kept != self.state.ask.changes() {
            self.chat_keeping = true;
            self.chat_kept = self.state.ask.changes();
            let chat = self.state.ask.chat();
            let asks = self.state.config.ask.clone();
            tasks.push(blocking(move || keep_chat(&chat, &asks)).map(|()| Message::ChatKept));
        }
        // It went while a key or a button was still down.
        if self.vm.colors && !new.colors && self.state.colors_changed() {
            tasks.push(self.keep_look());
        }
        self.vm = new;
        match &self.vm.game {
            // It was opened again before it had left.
            Some(g) if g.open => self.asked = None,
            Some(g) if g.frame.is_some() => {}
            _ => {
                if let Some((kind, extent)) = self.asked.take() {
                    tasks.push(self.capture(kind, extent == Extent::Screen, LEFT));
                }
            }
        }
        Task::batch(tasks)
    }

    fn view(&self, id: window::Id) -> Element<'_, Message> {
        let view = self.names.get(&id).and_then(|(name, role)| match role {
            Role::Shade => self.vm.shades.get(name).map(|alpha| shade(*alpha)),
            Role::Side(side) => self.vm.sides.get(&(name.clone(), *side)).map(|v| side::view(v, Message::SideClose(*side), Message::Ctl, Message::Ask, Message::Touch)),
            Role::Run => self.vm.run.as_ref().map(|v| run::view(v, &self.pictures, Message::RunInput, Message::RunDo)),
            Role::Walls => self.vm.wall_menu.as_ref().map(|m| wall_menu::view(m, &self.small, Message::Walls)),
            Role::Bar => self.vm.bars.get(name).map(|bar| {
                let on_cell = |cell, touch| Message::Cell(name.clone(), cell, touch);
                let on_media = |what| Message::MediaDo(None, what);
                let on_timer = |touch| Message::TimerTouch(name.clone(), touch);
                let on_wheel = {
                    let name = name.clone();
                    move |part, up| match part {
                        Part::Centre => Message::WheelWorkspaces(up),
                        side => Message::Wheel(name.clone(), side == Part::Left, up),
                    }
                };
                let on_tray = {
                    let name = name.clone();
                    move |hand| Message::TrayHand(name.clone(), hand)
                };
                let on_pointer = self.vm.over.then_some(|inside| Message::BarPointer(name.clone(), edges::Place::Bar, inside));
                bar::view(bar, self.art.as_ref(), Message::Workspace, on_cell, on_media, on_timer, Message::Ctl(Command::Timer(None, Timed::Toggle)), Message::SnipStop, Message::Ctl(Command::Control), Message::Upgrade, on_wheel, Message::WeatherAgain, on_tray, on_pointer)
            }),
            Role::Edge => {
                let at = |inside| Message::BarPointer(name.clone(), edges::Place::Edge, inside);
                Some(edge::view(at(true), at(false)))
            }
            Role::Level => self.vm.osd.as_ref().map(|l| levels::view(l, Message::Level)),
            Role::Corner(at) => {
                let on_pointer = |inside| Message::Corner(*at, name.clone(), inside);
                let (name, left) = (name.clone(), at.side == Side::Left);
                let shown = in_corner(&self.vm, &name, *at);
                let wheel = self.state.config.corners.scroll.then_some({
                    let name = name.clone();
                    move |up| Message::Wheel(name.clone(), left, up)
                });
                Some(corner::view(*at, shown, on_pointer, Message::CornerPress, wheel))
            }
            Role::Readout(_) => {
                let v = self.vm.readout.as_ref();
                v.zip(self.vm.bars.get(name)).map(|(v, bar)| readout::view(v, bar.output, Message::Readout))
            }
            Role::Clock => self.vm.clock_pop.as_ref().map(|c| clocks::pop(c, Message::Clock, |touch| Message::TimerTouch(name.clone(), touch))),
            Role::Away => Some(edge::away(Message::TrayHand(name.clone(), TrayHand::Close), hole(&self.vm, name))),
            Role::Tray(_) => self.vm.tray_pop.as_ref().zip(self.vm.bars.get(name)).map(|(t, bar)| {
                let output = name.as_str();
                tray::view(t, bar, move |hand| Message::TrayHand(output.to_string(), hand))
            }),
            Role::Wall => self.vm.walls.get(name).map(|w| wall::view(w, &self.wall_pictures, &self.discs, |on| Message::Peek(name.clone(), on))),
            Role::Quit => self.vm.quit.as_ref().map(|q| quit::view(q, Message::QuitPointer, Message::QuitPick)),
            Role::Star => self.vm.star.as_ref().map(star::view),
            Role::Auth => self.vm.auth.as_ref().map(|a| permission::view(a, Message::PolkitHand)),
            Role::Osk => self.vm.osk.as_ref().map(|k| osk::view(k, Message::OskPointer)),
            Role::Snip | Role::Snipped => self.vm.snips.get(name).map(|v| snip::view(v, self.frozen.get(name), Message::SnipStop, Message::SnipDraw)),
            Role::Pins => self.vm.pins.get(name).map(|v| snip::pins(v, &self.pinned, Message::PinGrab, Message::PinClose)),
            Role::Game => self.vm.game.as_ref().map(|g| game::view(g, Message::GamePointer, Message::GameFilter)),
            Role::Toasts(_) => self.vm.toasts.as_ref().map(|t| toasts::view(t, Message::NoteClick, Message::NotePointer)),
        });
        view.unwrap_or_else(|| iced::widget::space::horizontal().into())
    }

    fn style(&self, theme: &iced::Theme) -> iced::theme::Style {
        iced::theme::Style {
            background_color: Color::TRANSPARENT,
            text_color: theme.palette().text,
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            self.shell_events.listen().map(Message::Shell),
            window::close_events().map(Message::WindowClosed),
            window::open_events().map(Message::Opened),
            // `keyboard::listen` only reports keys no widget took, and a text
            // input takes Esc. Always on, to know which keys are down; a key
            // only comes while one of the surfaces has the keyboard.
            iced::event::listen_with(|event, _, id| {
                use iced::{Event, keyboard::Event as K, window::Event as W};
                matches!(event, Event::Keyboard(K::KeyPressed { .. } | K::KeyReleased { .. }) | Event::Window(W::Focused | W::Unfocused))
                    .then_some(Message::Key(id, Pressed(event)))
            }),
            match self.state.side_open(Side::Left) {
                true => iced::event::listen_with(|event, status, id| match (event, status) {
                    (iced::Event::Mouse(iced::mouse::Event::ButtonPressed(_)), iced::event::Status::Ignored) => Some(Message::Pressed(id)),
                    (iced::Event::Mouse(iced::mouse::Event::ButtonPressed(_)), _) => Some(Message::Took(id)),
                    _ => None,
                }),
                false => Subscription::none(),
            },
            match self.vm.colors {
                true => iced::event::listen_with(|event, _, _| {
                    use iced::{Event, keyboard::Event::KeyReleased, mouse::Event::ButtonReleased};
                    matches!(event, Event::Mouse(ButtonReleased(_)) | Event::Keyboard(KeyReleased { .. }))
                        .then(|| Message::Touch(control::Touch::Colors(Hand::LetGo)))
                }),
                false => Subscription::none(),
            },
            match self.state.snip.as_ref().is_some_and(|s| s.is_picking()) {
                true => iced::event::listen_with(|event, status, id| match event {
                    // On a button of the plate with the tools.
                    iced::Event::Mouse(iced::mouse::Event::ButtonPressed(_) | iced::mouse::Event::WheelScrolled { .. }) if status == iced::event::Status::Captured => None,
                    iced::Event::Mouse(_) => Some(Message::SnipInput(id, snip::input(&event)?)),
                    _ => None,
                }),
                false => Subscription::none(),
            },
            // Only over a pin, or with one in the hand.
            match self.vm.pins.is_empty() {
                false => iced::event::listen_with(|event, _, id| match snip::input(&event)? {
                    snip::Input::Moved(at) => Some(Message::PinMoved(id, at)),
                    snip::Input::Release => Some(Message::PinLetGo),
                    _ => None,
                }),
                true => Subscription::none(),
            },
            match self.vm.feed || self.vm.log {
                true => subscriptions::feed(self.vm.feed),
                false => Subscription::none(),
            },
            self.vm.sound.map_or_else(Subscription::none, cd::sound),
            match self.vm.log {
                true => subscriptions::log(),
                false => Subscription::none(),
            },
            match self.vm.machine {
                true => subscriptions::machine(self.selected.clone()),
                false => Subscription::none(),
            },
            match self.vm.hears {
                true => subscriptions::audio(self.vm.audio || self.vm.control),
                false => Subscription::none(),
            },
            match self.vm.listens {
                true => subscriptions::loudness(),
                false => Subscription::none(),
            },
            subscriptions::pictures(self.vm.run.as_ref().map(run::wants).unwrap_or_default()),
            Subscription::batch(self.vm.pictures.iter().cloned().map(subscriptions::wallpaper)),
            self.vm.wall_folder.clone().map_or_else(Subscription::none, subscriptions::wall_folder),
            self.vm.wall_change.map_or_else(Subscription::none, subscriptions::wall_change),
            subscriptions::apps(),
            subscriptions::config_file(self.config_path.clone()),
            subscriptions::ctl_server(),
            match self.vm.tick {
                true => subscriptions::ticks(),
                false => Subscription::none(),
            },
            match &self.vm.sample {
                Some(shown) => subscriptions::vitals(shown.clone()),
                None => Subscription::none(),
            },
            match self.vm.fans {
                true => subscriptions::fans(),
                false => Subscription::none(),
            },
            match self.vm.trace {
                true => iced::time::every(Duration::from_millis(trace::STEP_MS)).map(|_| Message::Trace),
                false => Subscription::none(),
            },
            subscriptions::notifications(self.notes_attempt),
            match &self.battery {
                Some(file) => subscriptions::battery(file.clone()),
                None => Subscription::none(),
            },
            // Not even asked for on the user's own bus by a test bench.
            match self.vm.tray && session_allowed() {
                true => subscriptions::tray(),
                false => Subscription::none(),
            },
            subscriptions::polkit(self.polkit_attempt),
            match self.state.visible && self.state.config.keyboard.touch && !self.touchscreens.is_empty() {
                true => subscriptions::touches(self.touchscreens.clone()),
                false => Subscription::none(),
            },
            Subscription::batch(self.vm.cover.iter().cloned().map(subscriptions::cover)),
            match self.vm.power {
                true => subscriptions::power(),
                false => Subscription::none(),
            },
            match self.vm.games {
                true => subscriptions::games(),
                false => Subscription::none(),
            },
            subscriptions::lights(self.outputs.values().cloned().collect()),
            // One reader each, for the bar and the control menu.
            match self.vm.links {
                true => Subscription::batch([subscriptions::net(), subscriptions::bluetooth()]),
                false => Subscription::none(),
            },
            match self.vm.beat {
                Some(at) => subscriptions::beat(at),
                None => Subscription::none(),
            },
            match self.vm.quit.as_ref().is_some_and(|q| q.open) {
                true => Subscription::batch([subscriptions::blockers(), subscriptions::package_lock()]),
                false => Subscription::none(),
            },
            match self.vm.wake {
                Some(at) => subscriptions::wake(self.epoch, at),
                None => Subscription::none(),
            },
            // Nothing shows any of it while the shell is hidden.
            match self.state.visible {
                true => Subscription::batch([
                    subscriptions::hyprland_events(),
                    subscriptions::media(),
                    subscriptions::updates(self.state.config.bar.updates_minutes),
                ]),
                false => Subscription::none(),
            },
            match self.vm.motion {
                true => iced::time::every(MOTION_FRAME).map(|_| Message::Motion),
                false => Subscription::none(),
            },
            // The paint has its own timer and stops when nothing is painted.
            match self.vm.paint {
                Some(fps) => iced::time::every(Duration::from_secs_f64(1.0 / f64::from(fps))).map(|_| Message::Paint),
                None => Subscription::none(),
            },
        ])
    }

    /// Only `Redraw(id)` paints, and only that surface. Everything else is
    /// bookkeeping: it may *produce* a `Redraw` but never paints by itself.
    fn redraw_scope(message: &Message) -> Scope {
        match message {
            Message::Redraw(id) => Scope::Window(*id),
            _ => Scope::None,
        }
    }
}

/// While something moves, one frame this often.
// shortcut: a fixed 120 per second, not the output's refresh rate; the
// compositor's frame callback still limits what is presented.
const MOTION_FRAME: Duration = Duration::from_micros(8333);

/// Black as in the design, by day and by night: it takes light away, it has no
/// color of its own. Without a [`hit::Hit`] every click goes through it.
fn shade<'a>(alpha: f32) -> Element<'a, Message> {
    let black = iced::Color { a: alpha, ..iced::Color::BLACK };
    iced::widget::container(iced::widget::Space::new()).width(iced::Fill).height(iced::Fill).style(move |_| black.into()).into()
}

/// How long a button says `copied`.
const COPIED: Duration = Duration::from_millis(1200);

/// Hyprland's events say that something changed, not what it is now: ask.
fn keyboard(role: Role) -> KeyboardInteractivity {
    match role {
        // Run and ask are for typing. Control takes keys only once it is clicked.
        Role::Run | Role::Walls | Role::Side(Side::Left) | Role::Quit | Role::Game | Role::Snip | Role::Tray(true) | Role::Readout(_) | Role::Auth => KeyboardInteractivity::Exclusive,
        Role::Side(Side::Right) => KeyboardInteractivity::OnDemand,
        _ => KeyboardInteractivity::None,
    }
}

/// A key or a change of focus. Not printed: it may be a letter of a password.
#[derive(Clone)]
pub struct Pressed(iced::Event);

impl std::fmt::Debug for Pressed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Pressed")
    }
}

/// The keys of the permission card. A held key goes on typing, but only a new
/// press sends or cancels.
fn auth_key(event: iced::Event) -> Option<polkit::Hand> {
    use iced::keyboard::{Event::KeyPressed, Key, key::Named};
    if let iced::Event::Keyboard(KeyPressed { key: Key::Named(named @ (Named::Escape | Named::Enter | Named::Tab)), repeat, .. }) = &event {
        return (!repeat).then_some(match named {
            Named::Escape => polkit::Hand::Cancel,
            Named::Enter => polkit::Hand::Submit,
            _ => polkit::Hand::Next,
        });
    }
    match lock::stroke(event)? {
        lock::Stroke::Text(text) => Some(polkit::Hand::Text(text)),
        lock::Stroke::Backspace => Some(polkit::Hand::Backspace),
        lock::Stroke::Clear => Some(polkit::Hand::Clear),
        lock::Stroke::Enter | lock::Stroke::Caps => None,
    }
}

/// The keys that are down on the surface that has the keyboard. exwlshellev
/// 0.21 sends the presses a held key repeats as if they were new ones.
#[derive(Default)]
struct Down(std::collections::BTreeSet<iced::keyboard::key::Physical>);

impl Down {
    /// The same event, and a press of a key that was not let go is a repeat.
    fn mark(&mut self, mut event: iced::Event) -> iced::Event {
        use iced::{Event, keyboard::Event as K};
        match &mut event {
            Event::Keyboard(K::KeyPressed { physical_key, repeat, .. }) => *repeat |= !self.0.insert(*physical_key),
            Event::Keyboard(K::KeyReleased { physical_key, .. }) => drop(self.0.remove(physical_key)),
            // Its keys are let go somewhere else.
            Event::Window(_) => self.0.clear(),
            _ => {}
        }
        event
    }
}

/// Keys of run, the quit menu and the side panels. Held down, a key may go on
/// moving, but only a new press acts or closes; the same in `game_key` and
/// `snip::input`.
fn menu_key(event: iced::Event, id: window::Id) -> Option<Message> {
    use iced::keyboard::{Event::KeyPressed, Key, key::Named};
    let iced::Event::Keyboard(KeyPressed { key, modifiers, repeat, .. }) = event else { return None };
    match key.as_ref() {
        Key::Named(Named::Escape | Named::Enter | Named::Delete) if repeat => None,
        Key::Named(Named::Delete) if modifiers.shift() => Some(Message::Delete(id)),
        Key::Named(Named::Escape) => Some(Message::Escape(id)),
        Key::Named(Named::Enter) => Some(Message::Enter(id)),
        Key::Named(Named::ArrowDown) => Some(Message::Arrow(id, 1)),
        Key::Named(Named::ArrowUp) => Some(Message::Arrow(id, -1)),
        Key::Named(Named::ArrowRight) => Some(Message::Across(id, 1)),
        Key::Named(Named::ArrowLeft) => Some(Message::Across(id, -1)),
        Key::Named(Named::PageDown) => Some(Message::Page(id, 1)),
        Key::Named(Named::PageUp) => Some(Message::Page(id, -1)),
        Key::Character("o" | "O") if modifiers.control() && modifiers.shift() && !repeat => Some(Message::Fresh(id)),
        Key::Named(Named::Tab) => Some(Message::Tab(id, if modifiers.shift() { -1 } else { 1 })),
        Key::Character("j") if modifiers.control() => Some(Message::Arrow(id, 1)),
        Key::Character("k") if modifiers.control() => Some(Message::Arrow(id, -1)),
        _ => None,
    }
}

/// Keys of the wallpaper menu that no other has. Held down, a key flies
/// through the folder, and uses nothing.
fn wall_key(event: &iced::Event, empty: bool) -> Option<WallHand> {
    use iced::keyboard::{Event::KeyPressed, Key, key::Named};
    let iced::Event::Keyboard(KeyPressed { key, modifiers, repeat, .. }) = event else { return None };
    match key.as_ref() {
        Key::Named(Named::ArrowRight | Named::ArrowDown) => Some(WallHand::Step(1)),
        Key::Named(Named::ArrowLeft | Named::ArrowUp) => Some(WallHand::Step(-1)),
        Key::Named(Named::Tab) => Some(WallHand::Step(if modifiers.shift() { -1 } else { 1 })),
        Key::Named(Named::Home) if empty => Some(WallHand::Home),
        Key::Named(Named::End) if empty => Some(WallHand::End),
        Key::Named(Named::Enter) if !repeat => Some(if modifiers.shift() { WallHand::Keep } else { WallHand::Use }),
        Key::Character("l") if modifiers.control() => Some(WallHand::Step(1)),
        Key::Character("h") if modifiers.control() => Some(WallHand::Step(-1)),
        Key::Character("r") if modifiers.control() && !repeat => Some(WallHand::Button(WallButton::Random)),
        _ => None,
    }
}

/// The quit menu has no field, so `j` and `k` need no ctrl there.
fn quit_key(event: iced::Event, id: window::Id) -> Option<Message> {
    use iced::keyboard::{Event::KeyPressed, Key};
    match &event {
        iced::Event::Keyboard(KeyPressed { key: Key::Character(c), modifiers, .. }) if modifiers.is_empty() && c == "j" => Some(Message::Arrow(id, 1)),
        iced::Event::Keyboard(KeyPressed { key: Key::Character(c), modifiers, .. }) if modifiers.is_empty() && c == "k" => Some(Message::Arrow(id, -1)),
        _ => menu_key(event, id),
    }
}

/// Keys of the agenda: Quickshell's.
fn agenda_key(event: &iced::Event) -> Option<paper::Key> {
    use iced::keyboard::{Event::KeyPressed, Key, key::Named};
    let iced::Event::Keyboard(KeyPressed { key, modifiers, repeat, .. }) = event else { return None };
    let turn = |by| Some(if modifiers.control() { paper::Key::Tab(by) } else { paper::Key::Page(by) });
    match key.as_ref() {
        Key::Named(Named::PageDown) => turn(1),
        Key::Named(Named::PageUp) => turn(-1),
        _ if *repeat || modifiers.control() || modifiers.alt() || modifiers.logo() => None,
        Key::Named(Named::Space) | Key::Character("s") => Some(paper::Key::Run),
        Key::Character("n") => Some(paper::Key::New),
        Key::Character("r") => Some(paper::Key::Reset),
        Key::Character("l") => Some(paper::Key::Lap),
        _ => None,
    }
}

/// A note of the shell's own, on the monitor that has the focus.
fn say(note: Note) -> Task<Message> {
    focused_monitor(move |name| Message::NoteArrived(note.clone(), name))
}

fn keep_notes_soon(at: u64) -> Task<Message> {
    Task::perform(tokio::time::sleep(KEEP_NOTES), move |()| Message::NotesKeep(at))
}

/// It says nothing when it is done: nobody waits.
fn keep_text(path: PathBuf, text: String) {
    std::thread::spawn(move || {
        let done = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&path, text));
        if let Err(e) = done {
            tracing::warn!("{}: {e}", path.display());
        }
    });
}

/// Blocking.
fn keep_notes(path: &std::path::Path, notes: &[Note]) {
    if let Err(e) = history::save(path, notes) {
        tracing::error!("{}: {e}", path.display());
    }
}

/// What goes on after a restart, and its file among the chats. Blocking.
fn keep_chat(chat: &Chat, settings: &hyprshell_core::ask::Settings) {
    let after = Chat::path().map_or(Ok(()), |path| chat.save(&path));
    if let Err(e) = after.and(chat.keep(settings)) {
        tracing::error!("the conversation is not kept: {e}");
    }
}

/// Keys of the system overlay. The filter takes the letters itself; the menu
/// knows when it has the keyboard.
fn game_key(event: iced::Event, id: window::Id) -> Option<Message> {
    use hyprshell_core::game::Key as Game;
    use iced::keyboard::{Event::KeyPressed, Key, key::Named};
    let iced::Event::Keyboard(KeyPressed { modified_key, modifiers, repeat, .. }) = event else { return None };
    let key = match modified_key.as_ref() {
        Key::Named(Named::Escape) => Game::Escape,
        Key::Named(Named::Enter) => Game::Enter,
        Key::Named(Named::Tab) => Game::Tab(if modifiers.shift() { -1 } else { 1 }),
        Key::Named(Named::ArrowUp) => Game::Up,
        Key::Named(Named::ArrowDown) => Game::Down,
        Key::Named(Named::ArrowLeft) => Game::Left,
        Key::Named(Named::ArrowRight) => Game::Right,
        Key::Character(c) if !modifiers.control() && !modifiers.alt() && !modifiers.logo() => Game::Char(c.chars().next()?),
        _ => return None,
    };
    let moves = matches!(key, Game::Up | Game::Down | Game::Left | Game::Right | Game::Tab(_) | Game::Char('h' | 'j' | 'k' | 'l'));
    (moves || !repeat).then_some(Message::GameKey(id, key))
}

/// On a bench only a `sleep` can be hit: the one its tester started.
fn order_carried_out(order: hyprshell_core::system::Order) -> Result<(), String> {
    let name = std::fs::read_to_string(format!("/proc/{}/comm", order.pid)).unwrap_or_default();
    if dry_run() && name.trim() != "sleep" {
        return Err("dry run, nothing was sent".into());
    }
    order.carry_out().map_err(|e| match e.kind() {
        std::io::ErrorKind::PermissionDenied => "not allowed".into(),
        std::io::ErrorKind::NotFound => "it is gone".into(),
        _ => e.to_string().to_lowercase(),
    })
}

fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Task<T> {
    Task::future(tokio::task::spawn_blocking(work)).then(|done| match done {
        Ok(value) => Task::done(value),
        Err(e) => {
            tracing::error!("{e}");
            Task::none()
        }
    })
}

/// Blocking work off the loop, and what comes of it.
fn worker(work: impl FnOnce() -> Option<Message> + Send + 'static) -> Task<Message> {
    Task::future(async { tokio::task::spawn_blocking(work).await.ok().flatten() }).and_then(Task::done)
}

/// The windows and panels of every output, and its picture. Blocking.
fn capture(kind: Kind, whole: bool, own: &BTreeMap<String, Vec<(String, shots::Rect)>>, boxes: &[Boxes]) -> Result<Captured, String> {
    let ask = |e: hypr::HyprError| e.to_string();
    let monitors: Vec<_> = hypr::monitors().map_err(ask)?.into_iter().filter(|m| own.contains_key(&m.name)).collect();
    let clients = if boxes.contains(&Boxes::Windows) { hypr::clients().map_err(ask)? } else { Vec::new() };
    let layers = if boxes.contains(&Boxes::Panels) { hypr::layers().map_err(ask)? } else { Vec::new() };
    let pointer = shots::pointer().unwrap_or_default();
    // Side by side: they should show the same moment.
    let frames = std::thread::scope(|s| {
        let all: Vec<_> = monitors.iter().map(|m| s.spawn(|| shots::capture(shots::runner(), &m.name).map(freeze::Frozen::new))).collect();
        all.into_iter().map(|t| t.join().map_err(|_| "a capture panicked".to_string())?.map_err(|e| e.to_string())).collect::<Result<Vec<_>, _>>()
    })?;
    let panels = |m: &hypr::Monitor| if boxes.contains(&Boxes::Panels) { own[&m.name].as_slice() } else { &[] };
    Ok(Captured {
        kind,
        whole,
        screens: monitors.iter().map(|m| Screen::new(m, &clients, &layers, std::process::id().into(), panels(m))).collect(),
        frames: monitors.iter().map(|m| m.name.clone()).zip(frames.into_iter().map(Arc::new)).collect(),
        pointer,
    })
}

fn home() -> PathBuf {
    std::env::home_dir().unwrap_or_default()
}

/// Save the picture, and copy it or open it. Blocking.
fn shoot(screen: &Screen, picture: &shots::Frame, how: How, config: &config::Snip) -> Message {
    let time = chrono::Local::now().naive_local();
    let editor = if how == How::OtherEditor { &config.other_editor } else { &config.editor };
    let (note, own) = match shots::save_shot(shots::runner(), picture, how, &shots::folder(&config.pictures, &home()), editor, time) {
        Ok(shot) => {
            let edit = (how == How::Copy).then_some("edit");
            (own_note("snip", shot.title, &config.pictures, edit), Some(Own::Edit(shot.path)))
        }
        Err(e) => (own_note("snip", if matches!(e, SnipError::Saved { .. }) { "only saved" } else { "not saved" }.into(), &e.to_string(), None), None),
    };
    Message::Tell(note, screen.name.clone(), own)
}

/// Read the text in the picture, or search for the picture. Blocking.
fn read(screen: &Screen, picture: &shots::Frame, how: How, config: &Config) -> Message {
    let (runner, dir) = (shots::runner(), shots::private_dir());
    let note = match how {
        How::Translate => match shots::translate(runner, picture, &config.ocr, &dir) {
            Ok(done) => {
                let mut note = own_note("translate", "translation copied".into(), &done.to, None);
                note.timeout = Some(done.reading_time());
                note
            }
            Err(e) => own_note("translate", "not translated".into(), &e, None),
        },
        How::Search => match shots::search(runner, picture, &config.snip, &dir) {
            Ok(page) => match apps::spawn(&["xdg-open".into(), page]) {
                Ok(()) => own_note("image search", "picture uploaded".into(), "the browser has the answer", None),
                Err(e) => own_note("image search", "no browser".into(), &e.to_string(), None),
            },
            Err(e) => own_note("image search", "not searched".into(), &e, None),
        },
        _ => match shots::copy_text(runner, picture, &config.ocr, &dir) {
            Ok(text) => own_note("ocr", "text copied".into(), &text, None),
            Err(e) => own_note("ocr", "nothing copied".into(), &e, None),
        },
    };
    // Past the log: what was read is nobody's business.
    Message::NoteArrived(note, Some(screen.name.clone()))
}

/// Run the recorder on a thread of its own: it ends with that thread.
fn record(screen: Screen, rect: shots::Rect, kind: Kind, videos: &str, epoch: Instant) -> Task<Message> {
    let dir = shots::folder(videos, &home());
    thread("recorder", move |say| {
        let time = chrono::Local::now().naive_local();
        match Video::start(shots::runner(), &screen, rect, kind, &dir, time, epoch.elapsed()) {
            Ok(video) => {
                say(Message::SnipStarted(video.clone()));
                let failed = video.wait().and_then(|()| video.finish(shots::runner())).err().map(|e| e.to_string());
                say(Message::SnipOver(video, failed));
            }
            Err(e) => {
                say(Message::SnipStop);
                say(Message::Tell(own_note("recorder", "no video".into(), &e.to_string(), None), screen.name, None));
            }
        }
    })
}

/// Take all that scrolls by in the box, then save and copy it.
fn scroll(screen: Screen, rect: shots::Rect, halt: shots::Halt, config: config::Snip) -> Task<Message> {
    thread("scroll", move |say| {
        let taken = shots::scroll(shots::runner(), &screen, rect, &halt, |tall| say(Message::SnipGrew(halt.clone(), tall)));
        say(Message::SnipScrolled(halt.clone()));
        say(match taken {
            Ok((picture, end)) => match (shoot(&screen, &picture, How::Copy, &config), end.why()) {
                (Message::Tell(mut note, output, own), Some(why)) => {
                    note.body = why.into();
                    toasts::cut(&mut note);
                    Message::Tell(note, output, own)
                }
                (told, _) => told,
            },
            Err(e) => Message::Tell(own_note("snip", "not taken".into(), &e.to_string(), None), screen.name, None),
        });
    })
}

/// Work with more than one thing to say, on a thread of its own.
fn thread(name: &'static str, run: impl FnOnce(&mut dyn FnMut(Message)) + Send + 'static) -> Task<Message> {
    Task::stream(iced::stream::channel(2, async move |mut out| {
        use iced::futures::{SinkExt, StreamExt, channel::mpsc, executor::block_on};
        let (mut tx, mut rx) = mpsc::channel(2);
        let started = std::thread::Builder::new().name(name.into()).spawn(move || {
            run(&mut |message| {
                let _ = block_on(tx.send(message));
            });
        });
        if let Err(e) = started {
            tracing::error!("{name}: {e}");
        }
        while let Some(message) = rx.next().await {
            if out.send(message).await.is_err() {
                return;
            }
        }
    }))
}

/// Ask a recorder to finish its file. `Message::SnipOver` follows.
fn stop(video: Video, now: Duration) -> Task<Message> {
    worker(move || {
        if let Err(e) = video.stop(now) {
            tracing::error!("cannot stop the recorder: {e}");
        }
        None
    })
}

/// A note of the shell's own, cut to the width of a card.
fn own_note(app: &str, title: String, body: &str, button: Option<&str>) -> Note {
    let mut note = Note {
        id: notify::next_id(),
        app: app.into(),
        time: chrono::Local::now(),
        title,
        // A card has lines of its own.
        body: body.split_whitespace().collect::<Vec<_>>().join(" "),
        urgent: false,
        actions: button.map(|label| notify::Action { key: "own".into(), label: label.into() }).into_iter().collect(),
        resident: false,
        transient: false,
        timeout: None,
        icon: None,
        alarm: None,
        card: notify::CardText::default(),
    };
    toasts::cut(&mut note);
    note
}

/// The monitors, and the windows for the previews as they are right now.
fn run_at(place: Option<char>) -> Task<Message> {
    Task::perform(
        async {
            tokio::task::spawn_blocking(|| Ok::<_, hypr::HyprError>((hypr::monitors()?, hypr::clients()?, apps::slash::scripts(&apps::slash::folder()))))
                .await
                .ok()
                .and_then(|r| r.map_err(|e| tracing::warn!("run: {e}")).ok())
        },
        move |seen| Message::RunAt(place, seen),
    )
}

/// How light the windows of each program were.
fn lights_file() -> Option<PathBuf> {
    Some(config::state_dir()?.join("flash.json"))
}

/// When the wallpaper last changed by itself.
fn change_file() -> Option<PathBuf> {
    Some(config::state_dir()?.join("wallpaper"))
}

/// Blocking.
fn small_picture(path: &std::path::Path) -> Result<(wall_small::Small, iced::widget::image::Handle), String> {
    let (picture, size) = hyprshell_core::pictures::small(path, wall_small::SLAT, config::cache_dir().as_deref())?;
    let inks = hyprshell_core::inks::of(&picture);
    Ok((wall_small::Small { size, inks }, iced::widget::image::Handle::from_rgba(picture.width(), picture.height(), picture.into_raw())))
}

fn small_cover(path: &std::path::Path) -> Result<iced::widget::image::Handle, String> {
    let art = hyprshell_core::pictures::art(path)?;
    Ok(iced::widget::image::Handle::from_rgba(art.width(), art.height(), art.into_raw()))
}

fn focus_walls() -> Task<Message> {
    iced::widget::operation::focus(wall_menu::ID)
}

fn ask_hand(hand: AskHand) -> Message {
    Message::Ask(ask::Touch::Hand(hand))
}

/// A digit that was pressed alone.
fn digit(event: &iced::Event) -> Option<usize> {
    use iced::keyboard::{Event::KeyPressed, Key};
    let iced::Event::Keyboard(KeyPressed { key: Key::Character(c), modifiers, repeat: false, .. }) = event else { return None };
    c.parse().ok().filter(|_| modifiers.is_empty())
}

/// Whether a key copies what is marked in the thread, or is for the field,
/// which has a mark of its own: then the thread's goes. `None`: neither.
fn copies(event: &iced::Event) -> Option<bool> {
    use iced::keyboard::{Event::KeyPressed, Key, key::Named};
    let iced::Event::Keyboard(KeyPressed { key, modifiers, .. }) = event else { return None };
    match key.as_ref() {
        Key::Character("c") if modifiers.command() => Some(true),
        Key::Named(Named::Control | Named::Shift | Named::Alt | Named::AltGraph | Named::Super | Named::CapsLock) => None,
        // They scroll the thread.
        Key::Named(Named::ArrowUp | Named::ArrowDown | Named::PageUp | Named::PageDown) => None,
        _ => Some(false),
    }
}

fn focus_ask() -> Task<Message> {
    iced::widget::operation::focus(ask::FIELD)
}

/// Down the thread by this much.
fn scroll_ask(id: window::Id, by: f32) -> Task<Message> {
    let by = iced::widget::operation::AbsoluteOffset { x: 0.0, y: by };
    // The widgets are not drawn again by themselves.
    Task::batch([iced::widget::operation::scroll_by(ask::THREAD, by), Task::done(Message::Redraw(id))])
}

/// What the log calls the thing run starts. Not what was typed: a command can
/// hold a password. At debug level `RunDo` logs it whole.
fn started(action: &Action) -> String {
    match action {
        Action::Launch(app) => app.id.clone(),
        Action::Command(_) => "a command".into(),
        _ => "the browser".into(),
    }
}

/// Letting go of the keyboard makes Hyprland focus the last window, on
/// whatever workspace that is. Sent before that, a switch is undone.
// shortcut: a fixed wait, not an answer from the compositor, which sends
// none; raise it if a loaded machine jumps back.
const LET_GO: Duration = Duration::from_millis(30);

/// Ask Hyprland to do something, after a while.
fn dispatch(what: String, after: Duration) -> Task<Message> {
    Task::future(async move {
        tokio::time::sleep(after).await;
        let sent = tokio::task::spawn_blocking(move || (hypr::request(&what), what)).await;
        match sent {
            Ok((Ok(said), _)) if said.trim() == "ok" => {}
            Ok((said, what)) => tracing::warn!("{what}: {said:?}"),
            Err(e) => tracing::warn!("{e}"),
        }
    })
    .discard()
}

/// Do what run asked for as it closed. Whatever starts, starts detached.
fn act(action: Action) -> Task<Message> {
    let what = started(&action);
    let start = |start: Box<dyn FnOnce() -> Result<(), apps::LaunchError> + Send>| {
        Task::future(async move {
            match tokio::task::spawn_blocking(start).await {
                Ok(Ok(())) => tracing::info!("run: started {what}"),
                Ok(Err(e)) => tracing::warn!("run: {what}: {e}"),
                Err(e) => tracing::warn!("run: {what}: {e}"),
            }
        })
        .discard()
    };
    match action {
        Action::Launch(app) => start(Box::new(move || apps::launch(&app, TERMINAL))),
        Action::Command(line) => start(Box::new(move || apps::run_command(&line, TERMINAL))),
        Action::Open(url) => start(Box::new(move || apps::spawn(&["xdg-open".into(), url]))),
        Action::Copy(value) => iced::clipboard::write(value),
        Action::Workspace(number) => Task::perform(tokio::time::sleep(LET_GO), move |()| Message::Workspace(number)),
        // The shell does these itself: `App::run_done`.
        Action::Clip(_) | Action::Forget(_) | Action::Window(..) | Action::Slash(_) | Action::Retype => Task::none(),
    }
}

/// Blocks. The keys are those of the main keyboard as it is now.
fn open_osk(provider: hypr::ConfigProvider) -> Result<(Board, Door), String> {
    if let Err(e) = hypr::set_osk_repeat(provider) {
        tracing::warn!("on-screen keyboard: {e}");
    }
    keys_of(&hypr::keyboard().map_err(|e| e.to_string())?.ok_or("Hyprland has no keyboard")?)
}

fn keys_of(rules: &hyprshell_core::layout::Rules) -> Result<(Board, Door), String> {
    let board = Board::of(rules)?;
    let door = Door::open(board.keymap.clone())?;
    Ok((board, door))
}

fn ask_layout() -> Task<Message> {
    blocking(|| hypr::layout().map_err(|e| tracing::warn!("layout: {e}")).ok().flatten()).map(Message::Layout)
}

/// Where the window that has the focus is.
fn ask_star() -> Task<Message> {
    blocking(|| {
        let asked = hypr::active_window().and_then(|window| Ok((window, hypr::monitors()?)));
        asked.map_err(|e| tracing::warn!("focused window query: {e}")).unwrap_or_default()
    })
    .map(|(window, monitors)| Message::StarAt(window, monitors))
}

fn query_hypr() -> Task<Message> {
    Task::perform(
        async {
            tokio::task::spawn_blocking(|| Ok::<_, hypr::HyprError>((hypr::monitors()?, hypr::workspaces()?, hypr::clients()?)))
                .await
                .ok()
                .and_then(|r| r.map_err(|e| tracing::warn!("hyprland query: {e}")).ok())
        },
        Message::HyprState,
    )
}

fn hypr_start() -> Task<Message> {
    Task::perform(
        async {
            tokio::task::spawn_blocking(|| (hypr::config_provider(), hypr::active_window().ok().flatten(), hypr::effects_off().unwrap_or(false)))
                .await
                .unwrap_or_default()
        },
        |(provider, window, effects_off)| Message::HyprStart(provider, window, effects_off),
    )
}

fn focused_monitor(then: impl Fn(Option<String>) -> Message + Send + 'static) -> Task<Message> {
    Task::perform(
        async {
            tokio::task::spawn_blocking(hypr::ask_focused_monitor).await.ok().flatten()
        },
        then,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::keyboard::{Event::KeyPressed, Key, Location, Modifiers, key};

    fn key(key: Key, repeat: bool) -> iced::Event {
        let physical_key = key::Physical::Unidentified(key::NativeCode::Unidentified);
        iced::Event::Keyboard(KeyPressed {
            modified_key: key.clone(),
            key,
            physical_key,
            location: Location::Standard,
            modifiers: Modifiers::empty(),
            text: None,
            repeat,
        })
    }

    fn named(name: key::Named) -> Key {
        Key::Named(name)
    }

    #[test]
    fn a_letter_for_the_permission_card_is_in_no_printout() {
        use iced::{Event, keyboard};
        let typed = |letter: &str| match key(Key::Character(letter.into()), false) {
            Event::Keyboard(KeyPressed { key, modified_key, physical_key, location, modifiers, repeat, .. }) => {
                Event::Keyboard(KeyPressed { key, modified_key, physical_key, location, modifiers, repeat, text: Some(letter.into()) })
            }
            other => other,
        };
        let hand = auth_key(typed("ß")).unwrap();
        assert!(matches!(&hand, polkit::Hand::Text(text) if text.0 == "ß"));
        let printed = format!("{:?} {:?}", Message::Key(window::Id::unique(), Pressed(typed("ß"))), Message::PolkitHand(hand));
        assert!(!printed.contains('ß'), "{printed}");
        // Held down, enter and esc act once; ctrl u is no letter.
        let named = |name, repeat| auth_key(key(Key::Named(name), repeat));
        assert_eq!(named(keyboard::key::Named::Escape, false), Some(polkit::Hand::Cancel));
        assert_eq!(named(keyboard::key::Named::Enter, false), Some(polkit::Hand::Submit));
        assert_eq!(named(keyboard::key::Named::Tab, false), Some(polkit::Hand::Next));
        assert_eq!((named(keyboard::key::Named::Escape, true), named(keyboard::key::Named::Enter, true)), (None, None));
        assert_eq!(named(keyboard::key::Named::Backspace, true), Some(polkit::Hand::Backspace));
    }

    #[test]
    fn a_held_key_moves_but_never_acts() {
        use key::Named::*;
        let id = window::Id::unique();
        let game = |k: Key, repeat| game_key(key(k, repeat), id).is_some();
        let menu = |k: Key, repeat| menu_key(key(k, repeat), id).is_some();
        let snip = |k: Key, repeat| snip::input(&key(k, repeat)).is_some();
        let letter = |c: &str| Key::Character(c.into());

        for k in ["t", "K", "f", "e", "c", "r"].map(letter).into_iter().chain([named(Enter), named(Escape)]) {
            assert!(game(k.clone(), false) && !game(k.clone(), true), "game {k:?}");
        }
        for k in [Enter, Escape].map(named) {
            assert!(menu(k.clone(), false) && !menu(k.clone(), true), "menu {k:?}");
        }
        for k in [Enter, Escape, Space, Tab].map(named).into_iter().chain([letter("e")]) {
            assert!(snip(k.clone(), false) && !snip(k.clone(), true), "snip {k:?}");
        }
        for k in [ArrowUp, ArrowDown, ArrowLeft, ArrowRight].map(named) {
            assert!(game(k.clone(), true) && menu(k.clone(), true) && snip(k.clone(), true), "{k:?}");
        }
        for (k, by) in [("j", 1), ("k", -1)] {
            assert!(matches!(quit_key(key(letter(k), true), id), Some(Message::Arrow(_, to)) if to == by), "quit {k}");
            assert!(!menu(letter(k), false), "a letter that run types");
        }
        assert!(quit_key(key(named(Enter), true), id).is_none());
        for k in ["h", "j", "k", "l"].map(letter) {
            assert!(game(k.clone(), true) && snip(k.clone(), true), "{k:?}");
        }
    }

    #[test]
    fn a_held_key_flies_through_the_wallpapers_and_uses_none() {
        use key::Named::*;
        let hand = |key: Key, modifiers, repeat, empty| {
            let iced::Event::Keyboard(KeyPressed { physical_key, location, .. }) = super::tests::key(key.clone(), false) else { panic!() };
            let event = KeyPressed { modified_key: key.clone(), key, physical_key, location, modifiers, text: None, repeat };
            wall_key(&iced::Event::Keyboard(event), empty)
        };
        let (none, ctrl, shift) = (Modifiers::empty(), Modifiers::CTRL, Modifiers::SHIFT);
        let letter = |c: &str| Key::Character(c.into());
        assert_eq!(hand(Key::Named(ArrowRight), none, true, true), Some(WallHand::Step(1)));
        assert_eq!(hand(letter("h"), ctrl, true, true), Some(WallHand::Step(-1)));
        assert_eq!(hand(letter("h"), none, false, true), None, "a letter to look for");
        assert_eq!(hand(Key::Named(Enter), none, true, true), None);
        assert_eq!(hand(Key::Named(Enter), none, false, true), Some(WallHand::Use));
        assert_eq!(hand(Key::Named(Enter), shift, false, true), Some(WallHand::Keep));
        assert_eq!(hand(letter("r"), ctrl, true, true), None);
        assert_eq!(hand(letter("r"), ctrl, false, true), Some(WallHand::Button(WallButton::Random)));
        // With text in the field they move its caret.
        assert_eq!((hand(Key::Named(Home), none, false, false), hand(Key::Named(Home), none, false, true)), (None, Some(WallHand::Home)));
    }

    #[test]
    fn a_press_without_a_release_before_it_is_a_repeat() {
        use iced::{Event, keyboard::Event::KeyReleased, window::Event::Unfocused};
        let code = |n| key::Physical::Unidentified(key::NativeCode::Xkb(n));
        let press = |n| {
            let Event::Keyboard(KeyPressed { key, modified_key, location, modifiers, text, .. }) = key(Key::Character("t".into()), false) else { panic!() };
            Event::Keyboard(KeyPressed { key, modified_key, location, modifiers, text, physical_key: code(n), repeat: false })
        };
        let release = |n| {
            let (key, modified_key) = (Key::Unidentified, Key::Unidentified);
            Event::Keyboard(KeyReleased { key, modified_key, physical_key: code(n), location: Location::Standard, modifiers: Modifiers::empty() })
        };
        let mut down = Down::default();
        let mut repeats = |event| matches!(down.mark(event), Event::Keyboard(KeyPressed { repeat: true, .. }));
        assert_eq!([press(1), press(1), press(1)].map(&mut repeats), [false, true, true]);
        // Another key, shift for one, does not make the held one new.
        assert_eq!([press(2), press(1), release(2), press(1)].map(&mut repeats), [false, true, false, true]);
        assert_eq!([release(1), press(1)].map(&mut repeats), [false, false]);
        // Its release went to another window.
        assert_eq!([Event::Window(Unfocused), press(1)].map(&mut repeats), [false, false]);
    }

    #[test]
    fn the_log_does_not_say_what_was_typed() {
        assert_eq!(started(&Action::Command("curl -u me:secret host".into())), "a command");
        assert_eq!(started(&Action::Open("https://duckduckgo.com/?q=secret".into())), "the browser");
    }
}

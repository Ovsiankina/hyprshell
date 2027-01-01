//! The view-model: plain data derived from `State`, compared with `PartialEq`
//! before anything touches the GPU.

use crate::Rgba;
use crate::cd::CdView;
use crate::apps::Row;
use crate::ask::{self, Did, MenuView};
use crate::feed;
use crate::sound::SILENT;
use crate::living::Drawn;
use crate::mark::{Mark, MarkView};
use crate::media::{self, MusicView};
use crate::run::{Held, Mini};
use crate::side::{Frame, Panel, Side};
use crate::color_menu::{ColorMenu, ColorView};
use crate::config::{Opens, Starts, SwirlMode};
use crate::agenda::Page;
use crate::clocks::{ClockView, TimerCell};
use crate::controls::{Line, Slider, Tile, TileView};
use crate::little::LittleView;
use crate::game::{Extent, LogView, Shape, Spot, SystemView, Tool};
use crate::edges::{Corner, CornerAt};
use crate::notify::{Alarm, CardParts, DEFAULT_ACTION, Note};
use crate::osk::OskView;
use crate::polkit::AuthView;
use crate::osd::{Osd, Value, What};
use crate::quit::Parts;
use crate::readout::{Cell, Fact, Readout, Shows};
use crate::snip::{Rect, Sight};
use crate::state::State;
use crate::theme::Palette;
use std::sync::Arc;
use crate::tray::{self, ink::Mask};
use crate::updates::Updates;
use crate::vitals::fans::Speeds;
use crate::vitals::trace::Trace;
use crate::vitals::{Level, Reading, Vital};
use crate::weather;
use crate::wall::{self, Arrival, Base, Coming};
use crate::wall_menu::WallMenuView;
use crate::window::FocusedWindow;
use crate::workspaces::{self, WorkspaceDot};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

#[derive(Clone, PartialEq, Debug)]
pub struct ViewModel {
    /// Something shows the time: a tick on every minute.
    pub tick: bool,
    /// The side panels, by monitor name and side, until they have left.
    pub sides: BTreeMap<(String, Side), SideView>,
    /// Frames per second of the paint timer. `None` means no timer at all.
    pub paint: Option<u32>,
    /// The screen on the player's arm can be seen and the music plays: listen to
    /// the output, so many times a second.
    pub sound: Option<u32>,
    /// Run, on one monitor, until it has left.
    pub run: Option<RunView>,
    /// The bar, by monitor name. Empty while hidden.
    pub bars: BTreeMap<String, BarView>,
    /// How opaque the shade over the windows is, by monitor name. There as long
    /// as it works, also at 0, so that a bright window finds it in place.
    pub shades: BTreeMap<String, f32>,
    /// The wallpaper, by monitor name. Empty while hidden.
    pub walls: BTreeMap<String, WallView>,
    /// One of them has the feed in sight: listen to what happens.
    pub feed: bool,
    /// The card `log` of the system overlay is on screen: it follows the journal.
    pub log: bool,
    /// The pictures they show, each to be decoded once.
    pub pictures: Vec<wall::Want>,
    /// When another picture is to come.
    pub wall_change: Option<SystemTime>,
    /// The wallpaper menu, on one monitor, until it has left, and the folder
    /// it lists.
    pub wall_menu: Option<WallMenuView>,
    pub wall_folder: Option<PathBuf>,
    /// The quit menu, on one monitor, until it has left.
    pub quit: Option<QuitView>,
    /// The system overlay, on one monitor, until it has left and nothing is pinned.
    /// Shared, and the same one while nothing in it changes: see the shell's
    /// `sheet.rs`.
    pub game: Option<Arc<GameView>>,
    /// The readout above a cell of the bar, on one monitor.
    pub readout: Option<ReadoutView>,
    /// The agenda's clock over a bar, on one monitor.
    pub clock_pop: Option<ClockPopView>,
    /// The system card or a readout is on screen: sample the machine.
    pub machine: bool,
    /// The mixer is on screen: the apps' volumes count too.
    pub audio: bool,
    /// A volume that anyone changes is said: listen to the sound server.
    pub hears: bool,
    /// How loud the output is has to be watched.
    pub listens: bool,
    /// The notifications on screen, on one monitor, until the last has left.
    pub toasts: Option<ToastsView>,
    /// Snip and record, by monitor name.
    pub snips: BTreeMap<String, SnipView>,
    /// Pinned pictures, by monitor name.
    pub pins: BTreeMap<String, PinsView>,
    /// When the notifications, snip, a mark or the dots of a scan next change by
    /// themselves, in shell time. `None` while nothing is counting and every mark stands.
    pub wake: Option<Duration>,
    /// The control menu is open: its backends report what changes.
    pub control: bool,
    /// A bar or the control menu shows what is connected: listen to
    /// NetworkManager and BlueZ.
    pub links: bool,
    /// Follow the power profile.
    pub power: bool,
    /// Follow how many games run.
    pub games: bool,
    /// The color menu is open instead: say when a button or a key goes up.
    pub colors: bool,
    /// A little menu looks for networks or devices.
    pub scanning: bool,
    /// When a clock of the agenda next needs the shell: a number in sight
    /// changes, or a round is over. `None` while neither can happen.
    pub beat: Option<SystemTime>,
    /// Something is moving: frames are wanted until it stands.
    pub motion: bool,
    /// The vitals to sample once per second. `None` while no bar can be seen.
    pub sample: Option<Vec<Vital>>,
    /// The card `vitals` is in sight: read the fans once per second.
    pub fans: bool,
    /// A heartbeat is being written: one column every `trace::STEP_MS`.
    pub trace: bool,
    /// The monitors whose bottom edge brings the bar back, and those whose
    /// corners open the panels.
    pub edges: BTreeSet<String>,
    pub corners: Vec<(String, CornerAt)>,
    /// The corner the pointer is held in, while its paint shows.
    pub corner: Option<CornerView>,
    /// The bars lie over the windows and keep no room for themselves.
    pub over: bool,
    /// What the bar bulges to say.
    pub osd: Option<LevelView>,
    /// The star on the window that just got the focus.
    pub star: Option<crate::star::StarView>,
    /// Something shows the tray's icons: host them. See [`hosts_tray`].
    pub tray: bool,
    /// The name, the list or the menu over its cells, on one monitor.
    pub tray_pop: Option<TrayPopView>,
    /// The monitors where a click anywhere else closes that, a readout, ask,
    /// the control menu or the quit menu.
    pub away: BTreeSet<String>,
    /// The address of a cover to fetch, for the open readout or the lock.
    pub cover: Option<String>,
    /// The permission card, on one monitor, until it has left.
    pub auth: Option<AuthView>,
    /// The on-screen keyboard, on one monitor, until it has left.
    pub osk: Option<Arc<OskView>>,
    /// An answer came while the ask panel was closed. Nothing on the bar
    /// shows it yet.
    pub answered: bool,
}

/// Whether the shell is a host for the icons of other programs: while it has
/// bars, also while they hide by themselves, because a program whose icon
/// comes and goes may close for good.
fn hosts_tray(state: &State) -> bool {
    state.visible
}

/// One vital with its heartbeat: a cell of the bar, or a row in the system overlay.
#[derive(Clone, PartialEq, Debug)]
pub struct VitalView {
    pub vital: Vital,
    pub name: &'static str,
    /// `36%`, `58°`, or nothing while the value is unknown.
    pub text: String,
    pub level: Level,
    /// So bad that its cell is red.
    pub alarms: bool,
    pub charging: bool,
    /// What fills its cell in the bar while it breathes. Only the battery does.
    pub breath: Option<Rgba>,
    pub trace: Trace,
}

impl VitalView {
    /// All of them, with the heartbeats of the cells or the large ones.
    fn all(state: &State, large: bool) -> Vec<Self> {
        let view = |(r, traces): (&Reading, &[Trace; 2])| VitalView {
            vital: r.vital,
            name: r.vital.name(),
            text: r.text(),
            level: r.level,
            alarms: r.alarms(),
            charging: r.charging,
            breath: None,
            trace: traces[usize::from(large)].clone(),
        };
        state.vitals.iter().zip(&state.traces).map(view).collect()
    }
}

/// The agenda's clock above its cell in a bar.
#[derive(Clone, PartialEq, Debug)]
pub struct ClockPopView {
    pub output: String,
    pub palette: Palette,
    pub clock: ClockView,
}

/// The readout above a cell of the bar.
#[derive(Clone, PartialEq, Debug)]
pub struct ReadoutView {
    pub output: String,
    pub palette: Palette,
    pub cell: Cell,
    /// Where it begins, from the left edge of the output.
    pub x: f32,
    /// It has the keyboard, and a click elsewhere closes it.
    pub pinned: bool,
    pub shows: Shown,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Shown {
    Vital(PulseView),
    Music(MusicView),
    /// What the config calls the place, and the answer for it.
    Weather(String, Arc<weather::Report>),
}

#[derive(Clone, PartialEq, Debug)]
pub struct PulseView {
    pub name: &'static str,
    /// Which part of the machine it is: `all 24 threads`.
    pub place: String,
    pub level: Level,
    pub trace: Trace,
    pub facts: Vec<Fact>,
}

impl State {
    fn readout_view(&self, palette: &Palette) -> Option<ReadoutView> {
        let r = self.readout.as_ref()?;
        let shows = match &r.shows {
            Shows::Vital(pulse) => {
                let i = self.vitals.iter().position(|r| r.vital == pulse.vital)?;
                let (level, trace) = (self.vitals[i].level, self.traces.get(i)?[1].clone());
                Shown::Vital(PulseView { name: pulse.vital.name(), place: pulse.place(), level, trace, facts: pulse.facts() })
            }
            Shows::Music(_) => Shown::Music(self.music_view()?),
            Shows::Weather => Shown::Weather(self.config.weather.place.clone(), self.weather.clone()?),
        };
        Some(ReadoutView { output: r.output.clone(), palette: palette.clone(), cell: r.cell(), x: r.x, pinned: r.pinned, shows })
    }
}

/// The tray's cell: the programs with a place in the bar, then the arrow.
#[derive(Clone, PartialEq, Debug)]
pub struct TrayView {
    pub cells: Vec<TrayCell>,
    /// The list is open.
    pub all: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct TrayCell {
    /// [`crate::tray::Item::key`].
    pub key: String,
    pub ink: Option<Mask>,
    pub letter: char,
    /// It asks for attention.
    pub wants: bool,
}

/// What hangs over the tray's cells.
#[derive(Clone, PartialEq, Debug)]
pub struct TrayPopView {
    pub output: String,
    pub palette: Palette,
    pub swirl: SwirlMode,
    /// Paint time times speed. The strip adds its own seed.
    pub phase: f32,
    /// Logical size of the output.
    pub size: (u32, u32),
    /// The cell it hangs over. `None`: the whole tray.
    pub cell: Option<usize>,
    pub sheet: TraySheet,
}

impl TrayPopView {
    /// It has the keyboard, and a click elsewhere closes it.
    pub fn pinned(&self) -> bool {
        !matches!(self.sheet, TraySheet::Name { .. })
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum TraySheet {
    Name { name: String, says: String },
    All(Vec<TrayRow>),
    Menu {
        name: String,
        says: String,
        /// Its place among the programs: each has another cut.
        turn: usize,
        /// The row the shown submenu lies under.
        back: Option<String>,
        rows: Vec<tray::Row>,
    },
}

#[derive(Clone, PartialEq, Debug)]
pub struct TrayRow {
    pub key: String,
    pub name: String,
    pub says: String,
    pub ink: Option<Mask>,
    pub letter: char,
    /// It has a place in the bar.
    pub pinned: bool,
}

/// The bottom bar of one monitor.
#[derive(Clone, PartialEq, Debug)]
pub struct BarView {
    pub palette: Palette,
    /// `None` leaves plain sheet between the cells.
    pub swirl: Option<SwirlMode>,
    /// Paint time times speed plus what the surges added. It stands still
    /// while a fullscreen window covers the monitor. Each window adds its seed.
    pub phase: f32,
    /// Logical size of the output.
    pub output: (u32, u32),
    /// The focused window, the same on every monitor.
    pub window: FocusedWindow,
    /// The title of what is playing, and whether it does or is paused.
    pub media: Option<String>,
    pub playing: bool,
    /// Whose small cover stands before it.
    pub art: Option<media::ArtOf>,
    /// The cell with the open readout.
    pub open: Option<Cell>,
    /// Empty before the first sample and on a covered monitor.
    pub vitals: Vec<VitalView>,
    /// Empty until Hyprland has answered.
    pub workspaces: Vec<WorkspaceDot>,
    /// `None` until one of the two counts is known.
    pub updates: Option<Updates>,
    /// How many notifications are on the list, and whether one is urgent.
    /// `None` for an empty list.
    pub notes: Option<(usize, bool)>,
    /// Only the urgent ones pop up.
    pub quiet: bool,
    /// `None` without a program in the tray.
    pub tray: Option<TrayView>,
    /// How long a recording has been running.
    pub recording: Option<String>,
    /// A clock of the agenda is under way.
    pub timer: Option<TimerCell>,
    /// `11:39`.
    pub time: String,
    /// `mon 28 dec`.
    pub date: String,
    /// The sky and `5 °C`. `None` without a place in the config or an answer.
    pub weather: Option<(weather::Icon, String)>,
    /// Connected through something.
    pub internet: bool,
    /// On or off, `None` without an adapter.
    pub bluetooth: Option<bool>,
    /// The cells. They are there from the first frame and gone at once.
    pub cells: bool,
    /// How far below its place the sheet is, as a part of the bar's height.
    pub rise: f32,
    /// How far the windows are shut, from 1 to 0. They open from the middle
    /// of their bottom edge.
    pub wide: f32,
    /// How far below their place the windows are, as a part of the bar's height.
    pub drop: f32,
}

/// The wallpaper of one monitor.
#[derive(Clone, PartialEq, Debug)]
pub struct WallView {
    pub palette: Palette,
    pub swirl: SwirlMode,
    /// What covers the output, and the pictures that are coming over it.
    pub base: Base,
    pub coming: Vec<Coming>,
    /// Paint time times speed. It stands still while a fullscreen window
    /// covers the monitor.
    pub phase: f32,
    /// Logical size of the output, and its pixels once they are known.
    pub output: (u32, u32),
    pub pixels: Option<(u32, u32)>,
    /// `monday` and `28 december`, the two lines of the date. Empty where
    /// there is none, as the time.
    pub day: String,
    pub date: String,
    /// `11:39`, for the ghost clock.
    pub time: String,
    /// The number of the workspace, a ghost as the clock. Empty where there is
    /// no clock, and for a workspace with a name instead.
    pub workspace: String,
    pub arrival: Arrival<f32>,
    /// The dot field of this wallpaper.
    pub dots: Arc<Drawn>,
    /// The player that parts the paint; the wallpapers without a window have none.
    pub cd: Option<CdView>,
    /// What happened last, the newest at the end. Empty where there is no
    /// room for it.
    pub feed: Vec<feed::Line>,
}

/// The quit menu: each part where it is right now, 1 away and 0 home.
#[derive(Clone, PartialEq, Debug)]
pub struct QuitView {
    pub output: String,
    pub palette: Palette,
    pub swirl: SwirlMode,
    /// Paint time times speed. The window adds its own seed.
    pub phase: f32,
    /// Logical size of the output.
    pub size: (u32, u32),
    pub parts: Parts<f32>,
    pub entries: Vec<crate::session::Action>,
    /// How far each entry still is above its place.
    pub rows: Vec<f32>,
    pub selected: usize,
    /// False once it was told to close: it is still on screen, leaving, and
    /// must hold neither the keyboard nor the pointer.
    pub open: bool,
    /// The program that would stop halfway if the session ended now.
    pub busy: Option<String>,
    /// The selected entry asks `sure?`.
    pub sure: bool,
}

/// The pinned pictures of one monitor, the lowest first.
#[derive(Clone, PartialEq, Debug)]
pub struct PinsView {
    pub palette: Palette,
    /// Logical size of the output.
    pub size: (u32, u32),
    pub pins: Vec<(u32, Rect)>,
}

/// Snip or record on one monitor.
#[derive(Clone, PartialEq, Debug)]
pub struct SnipView {
    pub palette: Palette,
    pub swirl: SwirlMode,
    /// Paint time times speed, 0 while nothing here is painted.
    pub phase: f32,
    /// Logical size of the output.
    pub size: (u32, u32),
    pub sight: Sight,
}

/// The system overlay: each part where it is right now, 1 away and 0 home.
#[derive(Clone, PartialEq, Debug)]
pub struct GameView {
    pub output: String,
    pub palette: Palette,
    pub swirl: SwirlMode,
    /// Paint time times speed. It stands still while the menu is closed.
    pub phase: f32,
    /// Logical size of the output.
    pub size: (u32, u32),
    /// False while it leaves, and while only pinned tools are left: then it
    /// has no keyboard, and the pointer only on the cards.
    pub open: bool,
    /// The scrim, the strip and the tabs. `None`: only what is pinned.
    pub frame: Option<GameFrame>,
    /// From the lowest to the one on top, and where each is.
    pub cards: Vec<((f32, f32), CardView)>,
    /// The crosshair in the middle of the screen.
    pub aim: Option<(Shape, f32)>,
    /// The control the arrows act on.
    pub focus: Option<Spot>,
    /// What the pointer is over.
    pub over: Option<Spot>,
    /// The pointer holds a card or a slider.
    pub held: bool,
    /// The filter has the keyboard.
    pub typing: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct GameFrame {
    pub scrim: f32,
    pub wide: f32,
    pub shut: f32,
    /// How far the row of tabs is above the edge of the screen.
    pub out: f32,
    /// The tools and whether each is on, and how far its tab is above its
    /// place.
    pub tabs: Vec<(Tool, bool, f32)>,
    pub title: f32,
    pub time: String,
}

/// One card, wherever it is.
#[derive(Clone, PartialEq, Debug)]
pub struct CardView {
    pub tool: Tool,
    pub pinned: bool,
    pub roll: f32,
    pub swirl: f32,
    pub title: f32,
    pub fade: f32,
    pub parts: Vec<f32>,
    pub body: Body,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Body {
    Crosshair { shape: Shape, size: f32 },
    Recorder(RecorderView),
    /// Per app its name, its volume and whether it is muted.
    Mixer { inputs: bool, device: String, apps: Vec<(String, f32, bool)> },
    /// The switches tree, per core and reverse: 0 apart, 1 joined.
    System(Arc<SystemView>, [f32; 3]),
    /// Each key and what it does.
    Keys(Arc<Vec<(String, String)>>),
    Log(Arc<LogView>),
    /// And each fan with its speed.
    Vitals(Vec<VitalView>, Arc<Speeds>),
}

/// The recorder: what is running, and for how long.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct RecorderView {
    pub running: Option<(Extent, String)>,
    /// Where the videos go.
    pub folder: String,
}

/// The notifications on screen, top to bottom.
#[derive(Clone, PartialEq, Debug)]
pub struct ToastsView {
    pub output: String,
    pub palette: Palette,
    pub swirl: SwirlMode,
    /// Paint time times speed. Each card adds its own seed.
    pub phase: f32,
    /// Logical size of the output.
    pub size: (u32, u32),
    pub cards: Vec<ToastView>,
}

/// One card, each part where it is right now. The texts fit.
#[derive(Clone, PartialEq, Debug)]
pub struct ToastView {
    pub id: u32,
    /// Its own among the cards on screen, for as long as it is there.
    pub slot: usize,
    pub nth: u32,
    pub y: f32,
    pub height: f32,
    pub app: String,
    /// `now`, then the time it came, and the day once that is over.
    pub when: String,
    pub title: String,
    pub body: Vec<String>,
    /// The labels of its buttons, as [`Note::buttons`] counts them.
    pub actions: Vec<String>,
    pub urgent: bool,
    /// How the battery warns, and the heartbeat of the one that counts.
    pub alarm: Option<Alarm>,
    pub trace: Option<Trace>,
    /// How many notes of its program are in it.
    pub count: usize,
    /// How many dots of its time are left. `None` for one that stays.
    pub dots: Option<u32>,
    pub parts: CardParts,
    /// How far a hand has pulled it to the right.
    pub pulled: f32,
    /// False once it is leaving: it takes no more input.
    pub open: bool,
}

/// The level over the middle of the bar.
#[derive(Clone, PartialEq, Debug)]
pub struct LevelView {
    pub output: String,
    pub palette: Palette,
    pub what: What,
    pub value: Value,
    /// 1 behind the bar, 0 there.
    pub away: f32,
    /// False once it sinks: it takes no more input.
    pub open: bool,
    /// How far above the edge of the screen the bar's own edge is: it is cut
    /// there. 0 without a bar.
    pub base: f32,
}

impl LevelView {
    fn of(state: &State, osd: &Osd, palette: &Palette) -> Option<Self> {
        let monitor = state.monitors.get(&osd.output).filter(|_| state.visible)?;
        // It would take the touches of the keys that lie there.
        if state.osk.as_ref().is_some_and(|k| k.open && k.output == osd.output && k.over_level(monitor.size, state.now)) {
            return None;
        }
        Some(Self {
            output: osd.output.clone(),
            palette: palette.clone(),
            what: osd.what,
            value: osd.value.clone(),
            away: osd.away(state.now),
            open: osd.open(),
            base: state.bar_edge(&osd.output),
        })
    }
}

/// The paint that wells out of a corner while the pointer is held there.
#[derive(Clone, PartialEq, Debug)]
pub struct CornerView {
    pub output: String,
    pub at: CornerAt,
    pub palette: Palette,
    pub swirl: SwirlMode,
    pub phase: f32,
    /// Logical size of the output.
    pub size: (u32, u32),
    /// 0 to 1.
    pub fill: f32,
    /// The name stands beside it.
    pub held: bool,
    /// What it opens.
    pub name: &'static str,
}

/// Run: the search bar and what hangs under it, each part where it is right
/// now, 1 away and 0 home.
#[derive(Clone, PartialEq, Debug)]
pub struct RunView {
    pub output: String,
    pub palette: Palette,
    pub swirl: SwirlMode,
    /// As in `SideView`.
    pub phase: f32,
    /// Logical size of the output.
    pub size: (u32, u32),
    /// False once it was told to close: it is still on screen, leaving, and
    /// must hold neither the keyboard nor the pointer.
    pub open: bool,
    pub text: String,
    /// How far above the screen the search bar is, in its own heights.
    pub top: f32,
    /// How far its swirl windows are shut.
    pub shutter: f32,
    /// How far the field still has to drop, and how faint it is.
    pub field: f32,
    /// The workspaces, until they have folded away under the matches.
    pub previews: Option<PreviewsView>,
    pub matches: Option<MatchesView>,
    /// The shell listens for a song, for a button that waits for its design:
    /// a press on it is `Command::Song`.
    pub song: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct PreviewsView {
    /// How far above its place the row is, in its own heights.
    pub away: f32,
    /// Where the ring is, in cells, and how faint.
    pub ring: f32,
    pub ring_faint: f32,
    /// The window that is being dragged, and the cell it is over. Nothing
    /// draws it yet: it waits for its design.
    pub held: Option<Held>,
    pub cells: Vec<CellView>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct CellView {
    pub number: u32,
    /// The workspace the monitor is on.
    pub current: bool,
    /// How far it still has to drop.
    pub drop: f32,
    /// How much of its number is still hidden. Only an empty cell shows it.
    pub wipe: f32,
    pub windows: Vec<MiniView>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct MiniView {
    pub mini: Mini,
    /// Which picture of it to show, 0 for none yet. The shell has the pixels.
    pub picture: u32,
    /// How far it still is from its place, toward `mini.enters()`.
    pub slide: f32,
    /// How much its letter still lacks of its full size.
    pub pop: f32,
}

#[derive(Clone, PartialEq, Debug)]
pub struct MatchesView {
    /// How far above its place the list is, in its own heights.
    pub away: f32,
    /// Among `rows`, which are the ones in sight.
    pub selected: usize,
    pub rows: Vec<MatchView>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct MatchView {
    pub row: Row,
    /// The file of the app's icon, when its theme has one.
    pub icon: Option<PathBuf>,
    /// How far it still has to drop.
    pub drop: f32,
}

/// A side panel: its frame and what hangs off it, each part where it is
/// right now, 1 away and 0 home.
#[derive(Clone, PartialEq, Debug)]
pub struct SideView {
    pub side: Side,
    pub title: &'static str,
    pub palette: Palette,
    pub swirl: SwirlMode,
    /// Paint time times speed, wrapped on a whole period of the pattern.
    /// Each window adds its own seed.
    pub phase: f32,
    /// Logical size of the output.
    pub output: (u32, u32),
    pub frame: Frame<f32>,
    pub plates: Vec<PlateView>,
    /// What stands in the ask panel; `None` on the right.
    pub ask: Option<AskView>,
    /// The mark in the panel, torn or whole. It does not move with it.
    pub mark: Option<MarkView>,
    /// What the control menu shows; `None` for ask, and once it has gone for
    /// the color menu.
    pub control: Option<ControlView>,
    /// How far it has gone, 0 to 1.
    pub fade: f32,
    pub color: Option<ColorView>,
    /// See [`Panel::paint_at`].
    pub paint: (bool, Option<(f32, f32)>),
    /// False once it was told to close: it is still on screen, leaving, and
    /// must hold neither the keyboard nor the pointer.
    pub open: bool,
    /// A field on it has the keyboard, and nothing else gets it.
    pub typing: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct AskView {
    pub field: String,
    /// The word beside the field: `send` when there is something to send,
    /// `stop` while an answer comes.
    pub send: Option<&'static str>,
    /// What the conversation is called, between `chats` and `new`.
    pub title: Option<String>,
    /// Empty: the caption, the questions and the antenna show.
    pub thread: Vec<ExchangeView>,
    /// The model that answers, and how long it thinks.
    pub model: (String, &'static str),
    /// `4 tools`.
    pub tools: String,
    /// The list that lies over the panel, and how far it is away: 0 there.
    pub menu: Option<(MenuView, f32)>,
    /// What says `copied`.
    pub copied: Option<(usize, Option<usize>)>,
    /// The commands that fit what is typed, with what each does. Nothing
    /// draws them: the design has no place for them.
    pub commands: Vec<(&'static str, &'static str)>,
}

/// A question and its answer, as the thread draws them.
#[derive(Clone, PartialEq, Debug)]
pub struct ExchangeView {
    pub id: usize,
    pub question: String,
    /// What was done for the answer, above it.
    pub did: Vec<Did>,
    /// Nothing of the answer is there yet.
    pub loading: bool,
    /// The same `Arc` for as long as the answer does not change.
    pub blocks: Arc<Vec<ask::md::Block>>,
    /// Why the answer ended early, in one line.
    pub error: Option<String>,
    /// What waits for a yes or a no, under what there is of the answer.
    pub permits: Vec<PermitView>,
    /// `copy` and `again` stand under it: the last answer, once it has ended
    /// and wants nothing more.
    pub last: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PermitView {
    /// For [`ask::Hand::Permit`].
    pub number: usize,
    /// `wants to run`.
    pub caption: &'static str,
    /// What would be done, in full.
    pub shown: String,
    /// The word that says yes.
    pub yes: &'static str,
    /// `always` is there to be said.
    pub always: bool,
}

impl AskView {
    fn of(state: &State) -> Self {
        let (a, settings) = (&state.ask, &state.config.ask);
        let last = a.thread().last().map(|e| e.id);
        let permit = |p: &ask::Proposal| PermitView { number: p.number, caption: p.what.caption(), shown: p.what.shown(), yes: p.what.yes(), always: p.what.may_always() };
        let over = state.ask_over.as_ref();
        let menu = a.menu_view(settings).or_else(|| over?.leaving(state.now).cloned());
        let exchange = |e: &ask::Exchange| {
            let permits: Vec<PermitView> = a.proposals().iter().filter(|p| p.exchange == e.id).map(permit).collect();
            let ended = e.status != ask::Status::Pending;
            ExchangeView {
                id: e.id,
                question: e.question.clone(),
                did: e.did.clone(),
                loading: e.loading() && permits.is_empty(),
                blocks: e.blocks().clone(),
                error: match &e.status {
                    ask::Status::Failed(error) => Some(error.to_string()),
                    _ => None,
                },
                permits,
                last: ended && last == Some(e.id) && !e.answer.is_empty() && !a.proposals().iter().any(|p| p.exchange == e.id && p.asked),
            }
        };
        Self {
            field: a.field.clone(),
            send: if a.stops() { Some("stop") } else { a.can_send().then_some("send") },
            title: a.title(),
            thread: a.thread().iter().map(exchange).collect(),
            model: a.model_label(settings),
            tools: a.tools_label(settings),
            menu: menu.map(|view| (view, over.map_or(0.0, |o| o.away.value(state.now)))),
            copied: a.copied,
            commands: a.commands(),
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct ControlView {
    /// Volume, light and gamma.
    pub sliders: Vec<(Slider, Line)>,
    /// The slider the arrow keys move.
    pub focus: Option<Slider>,
    /// The six rows of buttons.
    pub tiles: Vec<Vec<TileView>>,
    /// How many notifications there are, and the apps they came from.
    pub count: usize,
    pub notes: Vec<GroupView>,
    /// The page of the agenda.
    pub page: Page,
    /// The little menu over all of it, until it has left.
    pub little: Option<LittleView>,
}

/// A notification on the list of the control menu. The title and the text
/// wrap; the name of the app and the action are cut to fit.
#[derive(Clone, PartialEq, Debug)]
pub struct NoteView {
    pub id: u32,
    pub app: String,
    /// `now`, then the time it came.
    pub when: String,
    pub title: String,
    pub body: String,
    pub action: Option<String>,
    pub urgent: bool,
    /// The last warning of the battery.
    pub counts: bool,
    /// A click on the title does something.
    pub opens: bool,
    /// How far a hand has pulled it to the right.
    pub pulled: f32,
}

/// The notifications of one app, one card of the list.
#[derive(Clone, PartialEq, Debug)]
pub struct GroupView {
    /// What [`crate::notify::Notes::fold`] and `dismiss_app` want.
    pub key: String,
    /// The name, cut to fit.
    pub app: String,
    pub urgent: bool,
    pub open: bool,
    /// Newest first, never empty.
    pub notes: Vec<NoteView>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct PlateView {
    /// How far the plate still is under the frame.
    pub slide: f32,
    /// How far each control still is above its place.
    pub rows: Vec<f32>,
}

impl PlateView {
    pub fn all(page: &crate::side::Page, now: Duration) -> Vec<Self> {
        let plates = page.plates.iter().zip(&page.rows);
        plates.map(|(plate, rows)| Self { slide: plate.value(now), rows: rows.iter().map(|r| r.value(now)).collect() }).collect()
    }
}

/// Phase per second of paint time.
pub const PAINT_SPEED: f64 = 0.32;
/// The pattern repeats exactly after this much phase: both of its time terms
/// (0.131 and 0.113 of twice the phase) have made whole turns. Wrapping here
/// keeps the phase small enough for an `f32` however long the shell runs.
pub const PAINT_PERIOD: f64 = 1000.0 * std::f64::consts::PI;

impl ViewModel {
    pub fn derive(state: &State) -> Self {
        let palette = Palette::of(&state.config.colors);
        let now = state.now;
        let phase = ((state.paint.as_secs_f64() * PAINT_SPEED) % PAINT_PERIOD) as f32;
        let mut sides = BTreeMap::new();
        for (side, panel) in state.sides.iter().filter(|(_, p)| !p.gone(now)) {
            let Some(monitor) = state.monitors.get(&panel.output) else { continue };
            let fade = panel.page.fade.value(now);
            let menu = &state.controls.menu;
            sides.insert(
                (panel.output.clone(), *side),
                SideView {
                    side: *side,
                    title: if panel.color_shown() { "color menu" } else { side.title() },
                    palette: palette.clone(),
                    swirl: state.swirl_mode(),
                    phase,
                    output: monitor.size,
                    open: panel.open,
                    typing: *side == Side::Right
                        && (state.typing || menu.as_ref().is_some_and(|m| m.typing()) || panel.color_shown() && state.color.as_ref().is_some_and(ColorMenu::typing)),
                    ask: (*side == Side::Left).then(|| AskView::of(state)),
                    mark: panel.page.mark.as_ref().and_then(Mark::view),
                    control: (*side == Side::Right && fade < 1.0).then(|| control(state, &panel.output)),
                    fade,
                    color: state.color_view(panel),
                    paint: panel.paint_at(now),
                    frame: panel.frame_at(now),
                    plates: PlateView::all(&panel.page, now),
                },
            );
        }
        let recording = state.snip.as_ref().and_then(|s| s.video()).map(|v| v.time(now));
        let mut bars = BTreeMap::new();
        // A hidden bar stays mapped for the 60 ms it takes to leave.
        if state.monitors.keys().any(|name| state.bar_on(name).is_some()) {
            let surged = ((state.paint.as_secs_f64() * PAINT_SPEED + state.surge_phase) % PAINT_PERIOD) as f32;
            let mut dots = workspaces::dots(&state.workspaces, &state.hypr_monitors, state.config.bar.workspaces);
            // The system overlay may have some where the bar has none.
            let mut vitals = if state.config.bar.vitals.is_empty() { Vec::new() } else { VitalView::all(state, false) };
            if let Some(battery) = vitals.iter_mut().find(|v| v.vital == Vital::Bat) {
                battery.breath = state.breath.fill(&palette);
            }
            let notes = Some((state.notes.history().len(), state.notes.any_urgent())).filter(|(n, _)| *n > 0);
            let updates = Some(state.updates).filter(|u| u.pacman.is_some() || u.aur.is_some());
            let bluetooth = state.controls.bluetooth.as_ref().and_then(|b| Some(b.adapter.as_ref()?.powered));
            let internet = state.controls.net.as_ref().is_some_and(|n| n.online);
            for (name, monitor) in &state.monitors {
                let Some((cells, bar)) = state.bar_on(name) else { continue };
                let vitals = vitals.clone();
                bars.insert(
                    name.clone(),
                    BarView {
                        palette: palette.clone(),
                        swirl: state.config.bar.swirl.then_some(state.swirl_mode()),
                        phase: if monitor.fullscreen { 0.0 } else { surged },
                        output: monitor.size,
                        window: state.focused.clone(),
                        media: state.playing().and_then(|m| m.title.clone()),
                        art: state.art.shown.clone(),
                        open: state.readout.as_ref().filter(|r| r.output == *name).map(Readout::cell),
                        // Nobody sees a covered bar: its heartbeats stand still.
                        vitals: if monitor.fullscreen { Vec::new() } else { vitals },
                        workspaces: dots.remove(name).unwrap_or_default(),
                        updates,
                        playing: state.media.current().is_some_and(|m| m.status == media::Playback::Playing),
                        quiet: state.notes.quiet(),
                        tray: state.tray_view(name),
                        notes,
                        recording: recording.clone(),
                        timer: state.timer_cell(name).filter(|_| !monitor.fullscreen),
                        time: format!("{:02}:{:02}", state.time.hour, state.time.minute),
                        date: state.date.format("%a %-d %b").to_string().to_lowercase(),
                        weather: state.weather.as_ref().map(|r| (r.icon, format!("{} °C", r.degrees))),
                        internet,
                        bluetooth,
                        cells,
                        rise: bar.rise.value(state.now),
                        wide: bar.wide.value(state.now),
                        drop: bar.drop.value(state.now),
                    },
                );
            }
        }
        let shades = state.shades.alphas(now).filter(|(name, alpha)| state.visible && (state.shaded() || *alpha > 0.0) && state.monitors.contains_key(*name));
        let shades = shades.map(|(name, alpha)| (name.clone(), alpha)).collect();
        let time = format!("{:02}:{:02}", state.time.hour, state.time.minute);
        let mut walls = BTreeMap::new();
        let cd = state.cd_view();
        let (mut wall_paints, mut wall_ticks, mut feeds, mut sounds) = (false, false, false, false);
        for (name, scene) in state.scenes.iter().filter(|_| state.visible) {
            let Some(monitor) = state.monitors.get(name) else { continue };
            let (base, coming) = scene.at(now, state.config.motion.pace());
            // Nothing of this is on a picture: its view does not change with it.
            let word = |text: String| if base.has_date() { text.to_lowercase() } else { String::new() };
            // Without decoration in motion the paint of the sheets stands still.
            let paints = base.paints() && (base.sheets().is_none() || state.config.motion.decor_ms > 0);
            wall_paints |= (paints || base.has_date() && state.dots_move()) && !monitor.fullscreen;
            wall_ticks |= base.has_date();
            let feed = feed::area(&base, monitor.size).filter(|_| !monitor.fullscreen);
            // In game mode it stands still, as the dots do.
            feeds |= feed.is_some() && !state.game_mode.on;
            let peek = if state.peeked.as_ref() == Some(name) { cd.as_ref().map_or(0.0, |cd| cd.peek) } else { 0.0 };
            // Neither the disc nor the screen moves where nobody sees it.
            let still = monitor.fullscreen || !state.dots_move();
            let cd = cd.clone().filter(|_| base.paints() && base.has_date()).map(|cd| CdView {
                turn: if monitor.fullscreen { 0.0 } else { cd.turn },
                levels: if still { SILENT } else { cd.levels },
                glitch: cd.glitch.filter(|_| !still),
                peek,
                ..cd
            });
            sounds |= cd.is_some() && !still && state.cd_plays();
            walls.insert(
                name.clone(),
                WallView {
                    palette: palette.clone(),
                    swirl: state.swirl_mode(),
                    // Nobody sees a covered wallpaper: its paint stands still.
                    phase: if monitor.fullscreen || !paints { 0.0 } else { phase },
                    output: monitor.size,
                    pixels: state.pixels(name),
                    day: word(state.date.format("%A").to_string()),
                    date: word(state.date.format("%-d %B").to_string()),
                    time: word(time.clone()),
                    workspace: word(state.hypr_monitors.iter().find(|m| m.name == *name && m.active_workspace.id > 0).map_or_else(String::new, |m| m.active_workspace.id.to_string())),
                    arrival: scene.arrival(now),
                    dots: state.dots(name, &base),
                    cd,
                    feed: feed.map_or_else(Vec::new, |(_, rows)| state.feed.last(rows)),
                    base,
                    coming,
                },
            );
        }
        let wall_menu = state.wall_menu_view(&palette, phase);
        let quit = state.quit.as_ref().filter(|q| !q.gone(now)).and_then(|q| {
            Some(QuitView {
                output: q.output.clone(),
                palette: palette.clone(),
                swirl: state.swirl_mode(),
                phase,
                size: state.monitors.get(&q.output)?.size,
                parts: q.parts_at(now),
                entries: q.entries.clone(),
                rows: q.rows.iter().map(|r| r.value(now)).collect(),
                selected: q.selected,
                open: q.open,
                busy: q.busy(state.recording()).map(String::from),
                sure: q.sure(state.recording()),
            })
        });
        let game = state.game.as_ref().filter(|_| state.visible).and_then(|g| game_view(state, g, &palette, &time)).map(Arc::new);
        let pace = state.config.motion.pace();
        let toasts = state.notes_monitor().filter(|_| state.visible && !state.notes.popups().is_empty()).map(|(output, monitor)| ToastsView {
            output: output.clone(),
            palette: palette.clone(),
            swirl: state.swirl_mode(),
            phase,
            size: monitor.size,
            cards: state
                .notes
                .places(now)
                .map(|(popup, y)| {
                    let note = &popup.note;
                    // shortcut: the minute is noticed when something else
                    // changes the view, at the latest on the next tick.
                    let fresh = now.saturating_sub(popup.said) < Duration::from_secs(60);
                    ToastView {
                        id: note.id,
                        slot: popup.slot,
                        nth: popup.nth,
                        y,
                        height: note.card_height(),
                        app: note.card.app.clone(),
                        when: if fresh { "now".into() } else { note.time.format("%H:%M").to_string() },
                        title: note.card.title.clone(),
                        body: note.card.body.clone(),
                        actions: note.card.actions.clone(),
                        urgent: note.urgent,
                        alarm: note.alarm,
                        trace: state.watch.count.as_ref().filter(|_| note.counts()).map(|c| c.trace.clone()),
                        count: popup.count(),
                        dots: popup.dots(now),
                        parts: popup.parts(now, pace),
                        pulled: state.notes.pulled(note.id, now),
                        open: popup.leaving.is_none(),
                    }
                })
                .collect(),
        });
        let fps = state.config.swirl.fps;
        let run = state.run.as_ref().filter(|r| !r.gone(now)).and_then(|r| {
            let monitor = state.monitors.get(&r.output)?;
            let previews = r.previews(now).then(|| PreviewsView {
                away: r.row_away(now),
                ring: r.ring.value(now),
                ring_faint: r.ring_faint(now),
                held: r.held,
                cells: r
                    .cells
                    .iter()
                    .enumerate()
                    .map(|(i, cell)| CellView {
                        number: cell.number,
                        current: cell.number == r.active,
                        drop: r.cell_drop(i, now),
                        wipe: r.wipe(i, now),
                        windows: cell
                            .windows
                            .iter()
                            .enumerate()
                            .map(|(j, mini)| MiniView {
                                mini: mini.clone(),
                                picture: r.pictures.get(&mini.id).copied().unwrap_or(0),
                                slide: r.mini_slide(i, j, now),
                                pop: r.tile_pop(i, j, now),
                            })
                            .collect(),
                    })
                    .collect(),
            });
            let matches = r.listing.then(|| MatchesView {
                away: r.body.value(now),
                selected: r.selected - r.top_row,
                rows: r
                    .page()
                    .iter()
                    .enumerate()
                    .map(|(i, row)| MatchView {
                        row: row.clone(),
                        icon: match row {
                            Row::App(found) => found.app.icon.as_ref().and_then(|name| state.icons.get(name)).cloned(),
                            _ => None,
                        },
                        drop: r.row_drop(i, now),
                    })
                    .collect(),
            });
            Some(RunView {
                output: r.output.clone(),
                palette: palette.clone(),
                swirl: state.swirl_mode(),
                phase,
                size: monitor.size,
                open: r.open,
                text: r.text.clone(),
                top: r.top.value(now),
                shutter: r.swirl.value(now),
                field: r.field.value(now),
                previews,
                matches,
                song: state.song,
            })
        });
        let mut snips = BTreeMap::new();
        for (name, monitor) in &state.monitors {
            let Some(sight) = state.snip.as_ref().and_then(|s| s.sight(name, now)) else { continue };
            let painted = match &sight {
                Sight::Pick { look, .. } => look.own.is_some(),
                Sight::Flash { .. } => false,
                Sight::Record { .. } | Sight::Draw { .. } => true,
            };
            snips.insert(
                name.clone(),
                SnipView {
                    palette: palette.clone(),
                    swirl: state.swirl_mode(),
                    phase: if painted { phase } else { 0.0 },
                    size: monitor.size,
                    sight,
                },
            );
        }
        let pins = state.monitors.iter().filter(|_| state.visible).filter_map(|(name, m)| {
            let pins: Vec<_> = state.pins.on(name).map(|p| (p.id, p.rect)).collect();
            let view = PinsView { palette: palette.clone(), size: m.size, pins };
            (!view.pins.is_empty()).then(|| (name.clone(), view))
        });
        let pins = pins.collect();
        // It hangs over a bar, so there is one.
        let tray_pop = state.tray_sheet().filter(|(output, ..)| bars.contains_key(*output)).and_then(|(output, cell, sheet)| {
            let size = state.monitors.get(output)?.size;
            Some(TrayPopView { output: output.into(), palette: palette.clone(), swirl: state.swirl_mode(), phase, size, cell, sheet })
        });
        let readout = state.readout_view(&palette);
        let menu = tray_pop.as_ref().is_some_and(TrayPopView::pinned);
        let held = menu || readout.as_ref().is_some_and(|r| r.pinned) || sides.values().any(|v| v.open) || quit.as_ref().is_some_and(|q| q.open);
        let away = state.monitors.keys().filter(|_| held).cloned().collect();
        let corner = state.corner.as_ref().and_then(|c| {
            Some(CornerView {
                output: c.output.clone(),
                at: c.at,
                palette: palette.clone(),
                swirl: state.swirl_mode(),
                phase,
                size: state.monitors.get(&c.output)?.size,
                fill: c.fill(now),
                held: c.held(),
                name: if c.opens == Opens::Ask { "ask" } else { "control" },
            })
        });
        let osd = state.osd.as_ref().and_then(|osd| LevelView::of(state, osd, &palette));
        let star = state.star_view(palette.accent_fill);
        // Also while the shell is hidden: the program that asked waits.
        let auth = state.auth.as_ref().filter(|c| !c.gone(now));
        let auth_wakes = auth.and_then(|c| c.wake(now));
        let auth = auth.and_then(|c| Some(c.view(palette.clone(), state.swirl_mode(), phase, state.monitors.get(&c.output)?.size, now)));
        let osk = state.osk.as_ref().filter(|k| !k.gone(now));
        let osk = osk.and_then(|k| Some(Arc::new(k.view(palette.clone(), state.swirl_mode(), phase, state.monitors.get(&k.output)?.size, state.bar_edge(&k.output), now))));
        let wake = [state.notes.next_deadline(now), auth_wakes, state.snip.as_ref().and_then(|s| s.deadline(now))].into_iter().flatten().min();
        let painted = !sides.is_empty()
            || game.as_ref().is_some_and(|g| g.frame.is_some())
            || run.is_some()
            || wall_menu.is_some()
            || toasts.is_some()
            || corner.is_some()
            || quit.is_some()
            || auth.is_some()
            || osk.is_some()
            || menu
            || readout.as_ref().is_some_and(|r| matches!(&r.shows, Shown::Music(m) if m.moves))
            || state.snip.as_ref().is_some_and(|s| s.painted())
            || wall_paints
            || bars.values().any(|b| b.swirl.is_some()) && state.monitors.values().any(|m| !m.fullscreen);
        let paint = match state.swirl_mode() {
            _ if !painted => None,
            SwirlMode::Panel => Some(fps),
            SwirlMode::Screen => Some((fps / 2).max(1)),
            SwirlMode::Still => None,
        };

        let sound = paint.filter(|_| sounds);
        let tick = !bars.is_empty() || wall_ticks;
        let motion = state.monitors.keys().any(|name| state.bar_on(name).is_some_and(|(_, bar)| bar.running(now)))
            || state.sides.values().any(|p| p.running(now))
            || state.visible && state.shades.running(now)
            || state.controls.menu.as_ref().is_some_and(|m| m.running(now))
            || state.scenes.values().any(|scene| scene.running(now))
            || state.cd.running(now) && !walls.is_empty()
            || state.wall_menu.as_ref().is_some_and(|m| m.running(now))
            || state.ask_over.as_ref().is_some_and(|o| o.running(now))
            || state.quit.as_ref().is_some_and(|q| q.running(now))
            || state.auth.as_ref().is_some_and(|c| c.running(now))
            || state.osk.as_ref().is_some_and(|k| k.running(now))
            || state.game.as_ref().is_some_and(|g| g.running(now))
            || state.run.as_ref().is_some_and(|r| r.running(now))
            || state.snip.as_ref().is_some_and(|s| s.moving(now))
            || toasts.is_some() && state.notes.popups().iter().any(|p| p.moving(now, pace))
            || state.notes.returning(now)
            || state.osd.as_ref().is_some_and(|o| o.running(now))
            || star.is_some()
            || state.corner.as_ref().is_some_and(|c| c.running(now));
        let sample = state.sampled();
        let beats = toasts.as_ref().is_some_and(|t| t.cards.iter().any(|c| c.trace.is_some()));
        let trace = beats || sample.is_some() && state.vitals.iter().any(|r| r.value.is_some());
        let marks = state.sides.values().flat_map(Panel::marks).filter_map(Mark::next_deadline);
        let wake = wake.into_iter().chain(marks).chain(state.shades.wake()).min();
        let clock_pop = state.clock_pop.as_ref().map(|p| ClockPopView { output: p.output.clone(), palette: palette.clone(), clock: state.clock_view() });
        let wake = wake.into_iter().chain(state.clock_leaves()).min();
        let (machine, audio) = (state.game_shows(Tool::System) || readout.as_ref().is_some_and(|r| matches!(r.shows, Shown::Vital(_))), state.game_shows(Tool::Mixer));
        let wake = wake.into_iter().chain(state.weather_at()).min();
        let links = state.visible && !bars.is_empty();
        let games = state.visible && state.config.game.mode.starts == Starts::WithAGame;
        let colors = state.color_open();
        let control = state.side_open(Side::Right) && !colors;
        // The drain of a battery belongs to the profile that is on.
        let power = control || state.controls.battery.is_some();
        let menu = state.controls.menu.as_ref();
        let wake = wake.into_iter().chain(menu.and_then(|m| m.next_change(now))).min();
        let scanning = menu.is_some_and(|m| m.scanning(now));
        let tray = hosts_tray(state);
        let cover = state.cover_wanted();
        let wake = wake.into_iter().chain(state.media_next()).chain(state.readout.as_ref().and_then(Readout::leaves)).min();
        let wake = wake.into_iter().chain(state.peek_next()).min();
        // Once more when the threads that wrote a value can go.
        let writes = state.writes().then_some(state.press_until);
        let wake = wake.into_iter().chain(state.osd.as_ref().and_then(Osd::sinks))
            .chain(state.star_comes())
            .chain(state.corner.as_ref().and_then(Corner::fires))
            .chain(state.watch.count.as_ref().map(|c| now + c.next(state.unix)))
            .chain(writes).min();
        let edges = state.edges().cloned().collect();
        let corners = state.corners().map(|(name, at)| (name.clone(), at)).collect();
        Self { shades, feed: feeds, log: state.game_shows(Tool::Log), hears: state.visible, listens: state.listens(), osd, star, edges, corners, corner, over: state.bar_hides(), tick, sides, paint, sound, run, bars, walls, pictures: state.pictures_wanted(), wall_change: state.change_at(), wall_folder: state.wall_menu_open().then(|| state.config.wallpaper.folder()), wall_menu, quit, game, readout, clock_pop, machine, audio, toasts, snips, pins, wake, control, links, power, games, colors, scanning, beat: state.beat(), motion, sample, fans: state.game_shows(Tool::Vitals), trace, tray, tray_pop, away, cover, auth, osk, answered: state.answered }
    }
}

fn note_view(state: &State, n: &Note) -> NoteView {
    let came = n.time.format("%H:%M").to_string();
    let minute = format!("{:02}:{:02}", state.time.hour, state.time.minute);
    let day = n.time.date_naive();
    let when = match (state.date - day).num_days() {
        0 if came == minute => "now".into(),
        1 => format!("yesterday {came}"),
        2.. => format!("{} {came}", day.format("%-d %b").to_string().to_lowercase()),
        _ => came,
    };
    NoteView {
        id: n.id,
        app: n.card.app.clone(),
        when,
        title: n.title.clone(),
        body: n.body.clone(),
        action: n.card.actions.first().cloned(),
        urgent: n.urgent,
        counts: n.counts(),
        opens: n.actions.iter().any(|a| a.key == DEFAULT_ACTION),
        pulled: state.notes.pulled(n.id, state.now),
    }
}

/// The list of the control menu.
fn note_groups(state: &State) -> Vec<GroupView> {
    let groups = state.notes.groups();
    let view = |g: crate::notify::Group| GroupView {
        key: g.app.into(),
        app: g.notes[0].card.app.clone(),
        urgent: g.notes.iter().any(|n| n.urgent),
        open: g.open,
        notes: g.notes.iter().map(|n| note_view(state, n)).collect(),
    };
    groups.into_iter().map(view).collect()
}

fn control(state: &State, output: &str) -> ControlView {
    let c = &state.controls;
    ControlView {
        sliders: Slider::ALL.map(|s| (s, state.slider_line(s, output))).to_vec(),
        focus: c.focus,
        tiles: Tile::ROWS.iter().map(|row| row.iter().filter(|t| state.has_tile(**t)).map(|t| state.tile(*t)).collect()).collect(),
        count: state.notes.history().len(),
        notes: note_groups(state),
        page: state.page(),
        little: c.little_view(output, state.now, &state.config).filter(|_| !state.little_of_colors()),
    }
}

fn recorder_view(state: &State) -> RecorderView {
    let running = state.snip.as_ref().and_then(|s| s.video()).map(|v| {
        let whole = state.monitors.get(&v.output).is_some_and(|m| (v.rect.w, v.rect.h) == (m.size.0 as i32, m.size.1 as i32));
        (if whole { Extent::Screen } else { Extent::Area }, v.time(state.now))
    });
    RecorderView { running, folder: state.config.snip.videos.to_lowercase() }
}

fn game_view(state: &State, g: &crate::game::Game, palette: &Palette, time: &str) -> Option<GameView> {
    let (now, kept, tools) = (state.now, &state.kept, &state.config.game.tools);
    if g.gone(tools, kept, now) {
        return None;
    }
    let body = |tool| match tool {
        Tool::Crosshair => Body::Crosshair { shape: kept.shape, size: kept.size },
        Tool::Recorder => Body::Recorder(recorder_view(state)),
        Tool::Mixer => {
            let used = state.audio.as_ref().and_then(|a| if g.inputs { a.input() } else { a.output() });
            let apps = g.apps(state.audio.as_ref()).iter();
            Body::Mixer {
                inputs: g.inputs,
                device: used.map_or_else(|| "none".into(), |c| c.label.clone()),
                apps: apps.map(|c| (c.label.clone(), g.volume(c, now), c.muted)).collect(),
            }
        }
        Tool::System => Body::System(g.panel.view.clone(), g.panel.joins.map(|j| j.value(now))),
        Tool::Keys => Body::Keys(state.keys.clone()),
        Tool::Log => Body::Log(g.log.view.clone()),
        Tool::Vitals => Body::Vitals(VitalView::all(state, true), state.fans.clone()),
    };
    let cards = g.cards.iter().filter(|c| !c.gone(now)).map(|c| {
        let view = CardView {
            tool: c.tool,
            pinned: c.pinned,
            roll: c.roll.value(now),
            swirl: c.swirl.value(now),
            title: c.title.value(now),
            fade: c.fade.value(now),
            parts: c.parts.iter().map(|p| p.value(now)).collect(),
            body: body(c.tool),
        };
        (g.place(c.tool, kept), view)
    });
    Some(GameView {
        output: g.output.clone(),
        palette: palette.clone(),
        swirl: state.swirl_mode(),
        phase: ((g.paint(state.paint).as_secs_f64() * PAINT_SPEED) % PAINT_PERIOD) as f32,
        size: state.monitors.get(&g.output)?.size,
        open: g.open,
        frame: g.framed(now).then(|| GameFrame {
            scrim: g.scrim.value(now),
            wide: g.wide.value(now),
            shut: g.shut.value(now),
            out: g.out.value(now),
            tabs: tools.iter().zip(&g.tabs).map(|(t, drop)| (*t, kept.is_on(*t), drop.value(now))).collect(),
            title: g.tabs.last().map_or(0.0, |t| t.value(now)),
            time: time.to_string(),
        }),
        cards: cards.collect(),
        aim: g.aims(tools, kept).then_some((kept.shape, kept.size)),
        focus: g.focus,
        over: g.over,
        held: g.holds(),
        typing: g.panel.typing,
    })
}

#[cfg(test)]
mod tests {
    use crate::mark::Which;
    use super::*;
    use crate::config::Mode;
    use crate::theme;
    use crate::vitals::Reading;
    use crate::config::Config;
    use crate::clock::ClockTime;
    use crate::color::Rgba;
    use std::time::Duration;

    fn state() -> State {
        let date = chrono::NaiveDate::from_ymd_opt(2026, 12, 28).unwrap();
        let mut s = State::new(Config::with_bar(), ClockTime::hms(10, 9, 30), date);
        s.monitor_added("DP-2", (2560, 1440));
        s.monitor_added("DP-3", (3440, 1440));
        s
    }

    #[test]
    fn a_covered_monitor_stays_as_it_is_while_the_other_is_painted() {
        let mut s = state();
        s.set_fullscreen_monitors(&["DP-2".to_string()]);
        let before = s.view_model();
        s.paint_tick(Duration::from_secs(3));
        let after = s.view_model();
        assert_eq!((&before.bars["DP-2"], &before.walls["DP-2"]), (&after.bars["DP-2"], &after.walls["DP-2"]));
        assert_ne!(before.bars["DP-3"], after.bars["DP-3"]);
        assert_ne!(before.walls["DP-3"], after.walls["DP-3"]);
    }

    #[test]
    fn a_tick_within_the_minute_changes_nothing() {
        let mut s = state();
        let a = s.view_model();
        assert!(a.tick);
        s.tick(ClockTime::hms(10, 9, 45));
        assert_eq!(a, s.view_model());
        s.tick(ClockTime::hms(10, 10, 0));
        assert_ne!(a, s.view_model());
    }

    #[test]
    fn hidden_means_no_surfaces_and_no_timer() {
        let mut s = state();
        s.toggle();
        s.now = Duration::from_secs(1);
        let vm = s.view_model();
        assert!(vm.bars.is_empty() && vm.walls.is_empty());
        assert!(!vm.tick);
        s.toggle();
        let vm = s.view_model();
        assert_eq!((vm.bars.len(), vm.walls.len(), vm.tick), (2, 2, true));
    }

    #[test]
    fn every_monitor_gets_a_sheet_in_the_palette_of_the_mode() {
        let mut s = state();
        let vm = s.view_model();
        assert_eq!(vm.bars.keys().collect::<Vec<_>>(), vec!["DP-2", "DP-3"]);
        assert_eq!(vm.bars["DP-2"].palette, theme::DAY);
        assert_eq!(vm.bars["DP-3"].output, (3440, 1440));
        s.config.colors.mode = Mode::Night;
        assert_eq!(s.view_model().bars["DP-2"].palette, theme::NIGHT);
        s.toggle();
        let hidden = s.view_model();
        assert!(hidden.sides.is_empty());
        assert_eq!(hidden.paint, None, "nothing to paint, no timer");
    }

    #[test]
    fn paint_timer_follows_the_swirl_mode() {
        let mut s = state();
        assert_eq!(s.view_model().paint, Some(24));
        s.config.swirl.mode = SwirlMode::Screen;
        assert_eq!(s.view_model().paint, Some(12), "screen mode paints at half the rate");
        s.config.swirl.fps = 1;
        assert_eq!(s.view_model().paint, Some(1));
        s.config.swirl.mode = SwirlMode::Still;
        assert_eq!(s.view_model().paint, None, "still means one frame, then nothing");
    }

    #[test]
    fn paint_time_moves_the_phase_and_wraps_on_a_whole_period() {
        let mut s = state();
        let phase = |s: &State| s.view_model().bars["DP-2"].phase;
        let start = phase(&s);
        s.paint = Duration::from_secs(1);
        assert!((phase(&s) - start - 0.32).abs() < 1e-5);
        // One whole period of the pattern later, the picture is the same.
        s.paint = Duration::from_secs_f64(1.0 + PAINT_PERIOD / PAINT_SPEED);
        assert!((phase(&s) - start - 0.32).abs() < 1e-3);
        // Both time terms of swirl.wgsl (0.131 and 0.113 of twice the phase) are whole turns.
        for k in [0.131, 0.113] {
            let turns = k * 2.0 * PAINT_PERIOD / std::f64::consts::TAU;
            assert!((turns - turns.round()).abs() < 1e-9, "{turns}");
        }
    }

    #[test]
    fn a_closed_game_menu_with_nothing_pinned_costs_nothing() {
        let mut s = state();
        s.now = Duration::from_secs(9);
        s.config.bar.swirl = false;
        s.set_fullscreen_monitors(&["DP-2".to_string(), "DP-3".to_string()]);
        let before = s.view_model();
        assert_eq!(before.paint, None);
        s.open_game("DP-3");
        let vm = s.view_model();
        let game = vm.game.as_ref().unwrap();
        assert_eq!((game.output.as_str(), game.size, game.cards.len(), game.aim), ("DP-3", (3440, 1440), 4, Some((Shape::Cross, 0.4))));
        assert!(vm.motion && vm.machine && vm.audio && vm.paint.is_some(), "a covered monitor still shows it");
        s.now += Duration::from_secs(5);
        assert!(!s.view_model().motion);
        s.close_game();
        assert!(!s.view_model().machine && !s.view_model().audio, "nothing is read for cards that leave");
        s.now += Duration::from_secs(5);
        assert_eq!(s.view_model(), before);
    }

    #[test]
    fn the_mixer_says_who_is_muted() {
        use crate::control::{Audio, Channel, Node};
        let mut s = state();
        s.open_game("DP-2");
        if !s.game_shows(Tool::Mixer) {
            s.with_game(|g, a| g.press(Spot::Tab(Tool::Mixer), (0.0, 0.0), (0.0, 0.0), a));
        }
        let mut audio = Audio::default();
        let app = |id, label: &str, muted| Channel { node: Node::Playing(vec![id]), label: label.into(), volume: 0.5, muted };
        audio.playing.extend([app(1, "mpv", false), app(2, "game", true)]);
        s.audio = Some(audio);
        let game = s.view_model().game.unwrap();
        let apps = game.cards.iter().find_map(|(_, c)| match &c.body {
            Body::Mixer { apps, .. } => Some(apps.clone()),
            _ => None,
        });
        assert_eq!(apps, Some(vec![("mpv".to_string(), 0.5, false), ("game".to_string(), 0.5, true)]));
    }

    #[test]
    fn a_pinned_tool_stays_with_no_timer_but_its_own() {
        let mut s = state();
        s.set_fullscreen_monitors(&["DP-2".to_string(), "DP-3".to_string()]);
        s.open_game("DP-3");
        s.with_game(|g, a| g.press(Spot::Pin(Tool::Mixer), (0.0, 0.0), (0.0, 0.0), a));
        s.close_game();
        s.now += Duration::from_secs(5);
        let vm = s.view_model();
        let game = vm.game.as_ref().unwrap();
        assert!(!game.open && game.frame.is_none() && game.aim.is_none());
        assert_eq!(game.cards.iter().map(|(_, c)| c.tool).collect::<Vec<_>>(), [Tool::Mixer]);
        assert!(vm.audio && !vm.machine && !vm.motion && vm.paint.is_none());
        // Opened on the other monitor, it takes the pinned card along.
        s.open_game("DP-2");
        let game = s.view_model().game.unwrap();
        assert!(game.output == "DP-2" && game.cards.iter().any(|(_, c)| c.pinned && c.tool == Tool::Mixer));
        s.monitor_removed("DP-2");
        assert_eq!(s.view_model().game, None);
        s.open_game("DP-3");
        s.toggle();
        assert_eq!(s.view_model().game, None);
    }

    #[test]
    fn removed_monitor_disappears() {
        let mut s = state();
        s.monitor_removed("DP-3");
        let vm = s.view_model();
        assert_eq!(vm.bars.keys().collect::<Vec<_>>(), vec!["DP-2"]);
        assert_eq!(vm.walls.keys().collect::<Vec<_>>(), vec!["DP-2"]);
    }

    fn focus_on(name: &str, workspace: i64) -> Vec<crate::hypr::Monitor> {
        vec![crate::hypr::Monitor {
            name: name.into(),
            focused: true,
            width: 3440,
            height: 1440,
            scale: 1.0,
            active_workspace: crate::hypr::WorkspaceRef { id: workspace, ..Default::default() },
            ..Default::default()
        }]
    }

    #[test]
    fn the_wallpaper_has_the_number_of_its_own_monitors_workspace() {
        let mut s = state();
        let number = |s: &State, name: &str| s.view_model().walls[name].workspace.clone();
        assert_eq!(number(&s, "DP-3"), "", "Hyprland has not said it yet");
        s.set_hypr(focus_on("DP-3", 12), vec![], &[]);
        assert_eq!((number(&s, "DP-3"), number(&s, "DP-2")), ("12".into(), "".into()));
        s.set_hypr(focus_on("DP-3", -1337), vec![], &[]);
        assert_eq!(number(&s, "DP-3"), "", "a workspace with a name");
    }

    fn app(name: &str, icon: &str) -> crate::apps::App {
        crate::apps::App { id: format!("{name}.desktop"), name: name.into(), exec: name.into(), icon: Some(icon.into()), ..Default::default() }
    }

    #[test]
    fn run_opens_on_the_focused_monitor_with_five_previews() {
        let mut s = state();
        assert_eq!(s.view_model().run, None);
        let kitty = crate::hypr::Client {
            class: "kitty".into(),
            workspace: crate::hypr::WorkspaceRef { id: 2, ..Default::default() },
            size: (1720, 1440),
            stable_id: "18000002".into(),
            ..Default::default()
        };
        s.open_run(&focus_on("DP-3", 2), &[kitty]);
        let run = s.view_model().run.expect("run is open");
        assert_eq!((run.output.as_str(), run.size, run.open), ("DP-3", (3440, 1440), true));
        assert_eq!(run.palette, theme::DAY);
        assert_eq!(run.matches, None);
        let previews = run.previews.expect("the workspaces show");
        assert_eq!(previews.cells.iter().map(|c| (c.number, c.current, c.windows.len())).collect::<Vec<_>>(), [
            (1, false, 0),
            (2, true, 1),
            (3, false, 0),
            (4, false, 0),
            (5, false, 0)
        ]);
        assert_eq!(previews.ring, 1.0);
        assert_eq!(previews.cells[1].windows[0].mini.w, 0.5);
        // Every part starts away.
        assert_eq!((run.top, run.shutter, run.field, previews.away), (1.0, 1.0, 1.0, 1.0));
    }

    #[test]
    fn a_new_picture_of_a_window_is_a_new_view_of_run() {
        let mut s = state();
        // Late, from a run that is gone.
        s.run_picture("18000002");
        let kitty = crate::hypr::Client {
            workspace: crate::hypr::WorkspaceRef { id: 2, ..Default::default() },
            size: (1720, 1440),
            stable_id: "18000002".into(),
            ..Default::default()
        };
        s.open_run(&focus_on("DP-3", 2), &[kitty]);
        let picture = |s: &State| s.view_model().run.unwrap().previews.unwrap().cells[1].windows[0].picture;
        assert_eq!(picture(&s), 0);
        s.run_picture("18000002");
        assert_eq!(picture(&s), 1);
        s.run_picture("18000002");
        s.run_picture("another");
        assert_eq!(picture(&s), 2);
    }

    #[test]
    fn run_asks_for_frames_and_paint_only_while_it_needs_them() {
        let mut s = state();
        s.config.bar.swirl = false;
        // Covered, so that no wallpaper paints.
        s.set_fullscreen_monitors(&["DP-2".into(), "DP-3".into()]);
        s.now = Duration::from_secs(10);
        assert_eq!((s.view_model().motion, s.view_model().paint), (false, None));
        s.open_run(&focus_on("DP-3", 1), &[]);
        assert_eq!((s.view_model().motion, s.view_model().paint), (true, Some(24)));
        s.now = Duration::from_secs(12);
        assert_eq!((s.view_model().motion, s.view_model().paint), (false, Some(24)), "it stands, its swirl still paints");
        s.close_run();
        assert!(s.view_model().motion);
        assert_eq!(s.view_model().run.map(|r| r.open), Some(false), "it is on screen while it leaves");
        s.now = Duration::from_secs(13);
        let vm = s.view_model();
        assert_eq!((vm.run, vm.motion, vm.paint), (None, false, None));
    }

    #[test]
    fn typing_puts_the_matches_in_place_of_the_previews() {
        let mut s = state();
        s.apps = vec![app("kitty", "kitty"), app("zen browser", "zen")];
        s.icons.insert("kitty".into(), "/usr/share/icons/kitty.svg".into());
        s.open_run(&focus_on("DP-2", 1), &[]);
        s.now = Duration::from_secs(2);
        s.run_input("kit");
        let run = s.view_model().run.unwrap();
        assert_eq!(run.text, "kit");
        assert!(run.previews.is_some(), "the previews are still folding away");
        let matches = run.matches.expect("the matches show");
        assert_eq!(matches.rows.len(), 3);
        assert_eq!(matches.rows[0].icon.as_deref(), Some(std::path::Path::new("/usr/share/icons/kitty.svg")));
        assert_eq!((matches.rows[1].icon.clone(), matches.selected), (None, 0));
        s.now = Duration::from_secs(3);
        assert_eq!(s.view_model().run.unwrap().previews, None);
        s.run_act(crate::run::Do::Step(1));
        assert_eq!(s.view_model().run.unwrap().matches.unwrap().selected, 1);
    }

    #[test]
    fn an_action_closes_run_and_the_search_is_there_next_time() {
        let mut s = state();
        s.apps = vec![app("kitty", "kitty")];
        s.open_run(&focus_on("DP-2", 1), &[]);
        s.run_input(" kit ");
        assert_eq!(s.run_act(crate::run::Do::Enter), Some(crate::run::Action::Launch(s.apps[0].clone())));
        assert!(!s.run_open());
        s.now = Duration::from_secs(5);
        assert_eq!(s.view_model().run, None);
        s.open_run(&focus_on("DP-2", 1), &[]);
        let run = s.view_model().run.unwrap();
        assert_eq!((run.text.as_str(), run.matches), ("kit", None), "the last search, not listed yet");
        // Reopened while it leaves, it turns around with what it holds.
        s.run_input("k");
        s.now = Duration::from_secs(6);
        s.close_run();
        s.open_run(&focus_on("DP-2", 1), &[]);
        let run = s.view_model().run.unwrap();
        assert_eq!((run.text.as_str(), run.open, run.top), ("k", true, 0.0));
    }

    #[test]
    fn a_key_of_its_own_opens_turns_and_closes_the_emoji() {
        use crate::apps::{CLIPS, EMOJI};
        let mut s = state();
        s.run_last = "kit".into();
        s.open_run_in(EMOJI, &focus_on("DP-2", 1), &[]);
        let run = s.view_model().run.unwrap();
        assert_eq!((run.text.as_str(), run.previews), (":", None));
        assert_eq!(run.matches.unwrap().rows.len(), crate::run::PAGE, "not all of them");
        s.run_input("::home");
        assert_eq!(s.view_model().run.unwrap().matches.unwrap().rows.len(), crate::run::PAGE, "nor of the glyphs");
        s.run_input(":fire");
        s.turn_run(CLIPS);
        assert!(s.run_open() && s.run.as_mut().unwrap().wants_clips());
        let clip = |id| crate::apps::Clip { id, text: "fire".into(), image: false, hidden: false };
        s.run_clips(Ok(vec![clip(2), clip(1)]));
        assert_eq!(s.run_act(crate::run::Do::Delete), Some(crate::run::Action::Forget(2)));
        assert!(s.run_open(), "deleting goes on");
        s.turn_run(CLIPS);
        assert!(!s.run_open());
        assert_eq!(s.run_last, "kit", "neither is the last search");
    }

    #[test]
    fn run_goes_with_its_monitor_and_with_hiding() {
        let mut s = state();
        s.open_run(&focus_on("HDMI-9", 1), &[]);
        assert_eq!(s.run, None, "an unknown monitor gets no run");
        s.open_run(&[], &[]);
        assert_eq!(s.run, None, "nor does no focused monitor");
        s.open_run(&focus_on("DP-3", 1), &[]);
        s.monitor_removed("DP-3");
        assert_eq!(s.run, None);
        s.monitor_added("DP-3", (3440, 1440));
        s.open_run(&focus_on("DP-3", 1), &[]);
        s.toggle();
        assert_eq!(s.view_model().run, None);
        s.toggle();
        assert_eq!(s.view_model().run, None, "it does not come back by itself");
        s.toggle();
        s.open_run(&focus_on("DP-3", 1), &[]);
        assert_eq!(s.run, None, "nothing opens while the shell is hidden");
    }

    #[test]
    fn every_monitor_gets_a_bar_with_the_time_and_the_date() {
        let mut s = state();
        let vm = s.view_model();
        assert_eq!(vm.bars.keys().collect::<Vec<_>>(), vec!["DP-2", "DP-3"]);
        let bar = &vm.bars["DP-3"];
        assert_eq!((bar.time.as_str(), bar.date.as_str()), ("10:09", "mon 28 dec"));
        assert_eq!(bar.palette, theme::DAY);
        assert_eq!(bar.swirl, Some(SwirlMode::Panel));
        assert_eq!(bar.output, (3440, 1440));

        s.config.bar.swirl = false;
        assert_eq!(s.view_model().bars["DP-3"].swirl, None, "plain sheet between the cells");
        s.tick(ClockTime::hms(9, 5, 0));
        assert_eq!(s.view_model().bars["DP-3"].time, "09:05");
        s.toggle();
        assert!(s.view_model().bars.is_empty());
    }

    #[test]
    fn the_bar_does_not_change_within_a_minute() {
        let mut s = state();
        s.config.swirl.mode = SwirlMode::Still;
        let before = s.view_model().bars;
        s.tick(ClockTime::hms(10, 9, 59));
        assert_eq!(before, s.view_model().bars);
        s.tick(ClockTime::hms(10, 10, 0));
        assert_ne!(before, s.view_model().bars);
        assert!(s.view_model().tick, "the bar needs the minute");
    }

    #[test]
    fn a_click_beside_ask_control_or_quit_closes_it() {
        for open in [|s: &mut State| s.open_side(Side::Left, "DP-3"), |s: &mut State| s.open_side(Side::Right, "DP-3"), |s: &mut State| s.open_quit("DP-3")] {
            let mut s = state();
            assert!(s.view_model().away.is_empty());
            open(&mut s);
            assert_eq!(s.view_model().away.len(), 2, "on every monitor");
            s.tray_hand("DP-2", crate::tray::Hand::Close);
            let vm = s.view_model();
            assert!(vm.away.is_empty() && vm.sides.values().all(|v| !v.open) && vm.quit.is_none_or(|q| !q.open));
        }
    }

    #[test]
    fn a_side_panel_opens_on_one_monitor_and_stays_until_it_has_left() {
        let mut s = state();
        let key = ("DP-3".to_string(), Side::Right);
        s.open_side(Side::Right, "DP-3");
        let vm = s.view_model();
        assert_eq!(vm.sides.keys().collect::<Vec<_>>(), vec![&key]);
        assert_eq!(vm.sides[&key].frame.ground, 1.0, "it starts away");
        assert_eq!(vm.sides[&key].plates.len(), 6);
        assert!(vm.motion && vm.paint.is_some());

        s.now = Duration::from_secs(2);
        let open = s.view_model();
        assert_eq!(open.sides[&key].frame.ground, 0.0);
        assert!(!open.motion, "a panel that stands asks for no frames");

        s.close_side(Side::Right);
        s.now += Duration::from_millis(499);
        assert!(s.view_model().sides.contains_key(&key) && s.view_model().motion);
        s.now += Duration::from_millis(1);
        let gone = s.view_model();
        assert!(gone.sides.is_empty() && !gone.motion);

        // Opened again after it left, it starts from away, not from where it went.
        s.open_side(Side::Right, "DP-3");
        assert_eq!(s.view_model().sides[&key].frame.ground, 1.0);
    }

    #[test]
    fn a_leaving_panel_says_so() {
        let mut s = state();
        let key = ("DP-3".to_string(), Side::Left);
        s.open_side(Side::Left, "DP-3");
        assert!(s.view_model().sides[&key].open);
        s.close_side(Side::Left);
        assert!(!s.view_model().sides[&key].open, "it must let go of the keyboard and the pointer at once");
    }

    #[test]
    fn taking_the_vitals_out_of_the_config_takes_them_off_the_bar() {
        let mut s = state();
        s.set_vitals(vec![Reading::new(Vital::Cpu, Some(50.0), false)]);
        assert!(s.view_model().trace);
        let mut config = s.config.clone();
        config.bar.vitals.clear();
        s.set_config(Ok(config));
        let vm = s.view_model();
        assert!(vm.bars["DP-2"].vitals.is_empty() && !vm.trace && vm.sample.is_none());
    }

    #[test]
    fn a_new_sampler_does_not_blank_the_cpu_number() {
        let mut s = state();
        s.set_vitals(vec![Reading::new(Vital::Cpu, Some(50.0), false)]);
        // The first reading of a sampler has no cpu value: it needs two.
        s.set_vitals(vec![Reading::new(Vital::Cpu, None, false)]);
        assert_eq!(s.vitals[0].value, Some(50.0));
        s.set_vitals(vec![Reading::new(Vital::Cpu, Some(7.0), false)]);
        assert_eq!(s.vitals[0].value, Some(7.0));
    }

    #[test]
    fn the_first_bar_follows_the_configured_pace() {
        let mut config = Config::with_bar();
        config.motion.decor_ms = 0;
        let date = chrono::NaiveDate::from_ymd_opt(2026, 12, 28).unwrap();
        let mut s = State::new(config, ClockTime::hms(10, 9, 30), date);
        s.monitor_added("DP-2", (2560, 1440));
        let vm = s.view_model();
        assert!(!vm.motion && vm.bars["DP-2"].rise == 0.0 && vm.bars["DP-2"].wide == 0.0);
    }

    #[test]
    fn the_antenna_arrives_and_leaves_with_the_first_message() {
        let mut s = state();
        let key = ("DP-2".to_string(), Side::Left);
        s.advance(Duration::from_millis(1000));
        s.open_side(Side::Left, "DP-2");
        assert_eq!(s.view_model().wake, Some(Duration::from_millis(1200)));
        assert_eq!(s.view_model().sides[&key].mark, None, "not before its first frame");
        s.advance(Duration::from_millis(1200));
        assert_eq!(s.view_model().sides[&key].mark.as_ref().unwrap().beats.len(), 2);
        s.advance(Duration::from_secs(4));
        let vm = s.view_model();
        assert_eq!(vm.sides[&key].mark.as_ref().unwrap().beats, []);
        assert_eq!((vm.wake, vm.motion), (None, false), "it stands and costs nothing");

        assert!(s.ask(Some("why?")).is_some());
        assert!(!s.view_model().sides[&key].mark.as_ref().unwrap().beats.is_empty());
        s.advance(Duration::from_secs(5));
        assert_eq!(s.view_model().sides[&key].mark, None);
        s.close_side(Side::Left);
        s.open_side(Side::Left, "DP-2");
        s.advance(Duration::from_secs(8));
        assert_eq!(s.view_model().sides[&key].mark, None, "the thread is not empty");
    }

    #[test]
    fn the_emblem_arrives_with_every_opening_of_the_control_menu() {
        let mut s = state();
        let key = ("DP-2".to_string(), Side::Right);
        for start in [1, 11] {
            s.advance(Duration::from_secs(start));
            s.open_side(Side::Right, "DP-2");
            assert_eq!(s.view_model().sides[&key].mark, None);
            s.advance(Duration::from_secs(start + 5));
            let mark = s.view_model().sides[&key].mark.clone().unwrap();
            assert_eq!((mark.which, mark.beats), (Which::Emblem, vec![]));
            s.close_side(Side::Right);
            assert_eq!(s.view_model().sides[&key].mark.as_ref().unwrap().beats.len(), 2, "it breaks up where it stands");
        }
    }

    #[test]
    fn an_answer_goes_on_while_the_panel_is_closed() {
        use crate::ask::{Event, Job, Reply, Status};
        let mut s = state();
        let key = ("DP-2".to_string(), Side::Left);
        s.open_side(Side::Left, "DP-2");
        s.ask.field = "why".into();
        assert_eq!(s.view_model().sides[&key].ask.as_ref().unwrap().send, Some("send"));
        let Some(Job::Assistant(request)) = s.ask(None) else { panic!() };
        let ask = s.view_model().sides[&key].ask.clone().unwrap();
        assert!(ask.send == Some("stop") && ask.field.is_empty() && ask.thread[0].loading && !ask.thread[0].last);
        assert_eq!((ask.title.as_deref(), ask.model.0.as_str(), ask.tools.as_str(), &ask.menu), (Some("why"), "ollama", "4 tools", &None));
        s.close_side(Side::Left);
        s.advance(Duration::from_secs(4));
        assert!(s.view_model().sides.is_empty());
        assert!(!s.view_model().answered);
        assert!(s.ask_reply(Reply { id: request.id, event: Event::Piece("because".into()) }).is_none());
        assert!(s.ask_reply(Reply { id: request.id, event: Event::Done }).is_none());
        assert!(s.view_model().answered, "nobody has seen it");
        s.open_side(Side::Left, "DP-2");
        assert!(!s.view_model().answered);
        let e = &s.view_model().sides[&key].ask.clone().unwrap().thread[0];
        assert_eq!((s.ask.thread()[0].answer.as_str(), &s.ask.thread()[0].status), ("because", &Status::Done));
        assert!(e.last && e.error.is_none() && e.blocks.len() == 1 && e.permits.is_empty());
        // The view keeps the answer's own blocks: an answer that stands is not compared letter by letter.
        assert!(Arc::ptr_eq(&e.blocks, &s.view_model().sides[&key].ask.as_ref().unwrap().thread[0].blocks));
        assert!(s.ask(Some("/approve")).is_none());
        let thread = s.view_model().sides[&key].ask.clone().unwrap().thread;
        assert!(!thread[0].last && thread[1].last);
        s.open_side(Side::Right, "DP-2");
        assert_eq!(s.view_model().sides[&("DP-2".to_string(), Side::Right)].ask, None);
    }

    #[test]
    fn a_list_over_ask_slides_in_and_turns_around_and_goes_with_the_panel() {
        use crate::ask::{Hand, List};
        let mut s = state();
        let key = ("DP-2".to_string(), Side::Left);
        let ms = Duration::from_millis;
        s.open_side(Side::Left, "DP-2");
        s.advance(Duration::from_secs(9));
        let at = |s: &State| s.view_model().sides[&key].ask.as_ref().unwrap().menu.as_ref().map(|(view, away)| (matches!(view, MenuView::Chats { .. }), *away));
        let now = s.now;
        assert!(!s.view_model().motion);
        let _ = s.ask_hand(Hand::Open(List::Chats));
        assert_eq!(at(&s), Some((true, 1.0)));
        assert!(s.view_model().motion);
        s.advance(now + ms(40));
        let halfway = at(&s).unwrap().1;
        assert!(halfway > 0.0 && halfway < 1.0);
        // It leaves from where it is, and comes back from there too.
        let _ = s.ask_hand(Hand::Close);
        assert_eq!(at(&s), Some((true, halfway)));
        s.advance(now + ms(80));
        let leaving = at(&s).unwrap().1;
        assert!(leaving > halfway);
        let _ = s.ask_hand(Hand::Open(List::Chats));
        assert_eq!(at(&s), Some((true, leaving)));
        s.advance(now + ms(400));
        assert_eq!(at(&s), Some((true, 0.0)));
        assert!(!s.view_model().motion);
        // Another list has its own way in.
        let _ = s.ask_hand(Hand::Open(List::Tools));
        assert_eq!(at(&s), Some((false, 1.0)));
        s.advance(now + ms(800));
        s.close_side(Side::Left);
        assert_eq!(at(&s), Some((false, 0.0)));
        s.advance(now + ms(1000));
        assert_eq!(at(&s), None);
        assert!(s.ask.menu.is_none());
    }

    #[test]
    fn what_waits_for_a_yes_does_not_say_loading() {
        use crate::ask::{Event, Job, Reply};
        let mut s = state();
        s.open_side(Side::Left, "DP-2");
        let Some(Job::Assistant(request)) = s.ask(Some("clean up")) else { panic!() };
        let call = serde_json::json!({ "function": { "name": "run_command", "arguments": { "arguments": ["ls", "-l"] } } });
        for event in [Event::Piece("shall i?".into()), Event::Calls(vec![call]), Event::Done] {
            assert!(s.ask_reply(Reply { id: request.id, event }).is_none());
        }
        let ask = s.view_model().sides[&("DP-2".to_string(), Side::Left)].ask.clone().unwrap();
        assert_eq!((ask.thread[0].loading, ask.thread[0].permits.len(), ask.send), (false, 1, None));
        assert!(!ask.thread[0].last, "it is not over");
        assert_eq!((ask.thread[0].permits[0].shown.as_str(), ask.thread[0].permits[0].always), ("ls -l", true));
    }

    #[test]
    fn a_yes_counts_only_for_a_permit_that_stood_there_long_enough_to_be_read() {
        use crate::ask::{Event, Hand, Job, Reply, Verdict};
        let ms = Duration::from_millis;
        let mut s = state();
        s.open_side(Side::Left, "DP-2");
        let Some(Job::Assistant(request)) = s.ask(Some("clean up")) else { panic!() };
        let call = |argv: &[&str]| serde_json::json!({ "function": { "name": "run_command", "arguments": { "arguments": argv } } });
        for event in [Event::Calls(vec![call(&["ls", "-l"]), call(&["rm", "-rf", "/home/x/notes"])]), Event::Done] {
            assert!(s.ask_reply(Reply { id: request.id, event }).is_none());
        }
        let numbers: Vec<_> = s.ask.proposals().iter().map(|p| p.number).collect();
        let yes = |s: &mut State, n: usize| s.ask_hand(Hand::Permit(numbers[n], Verdict::Yes)).is_some();
        let from = s.now;
        // It came under a pointer that was about to press something else.
        s.advance(from + ms(200));
        assert!(!yes(&mut s, 0));
        s.advance(from + ms(2000));
        assert!(yes(&mut s, 0));
        // The second click of a double click: the other permit is there now.
        s.advance(from + ms(2120));
        assert!(!yes(&mut s, 1) && s.ask.proposals().len() == 1);
        // Typed ahead, it is no yes either.
        assert!(s.ask(Some("/approve")).is_none());
        assert_eq!(s.ask.thread().last().unwrap().answer, "that has only just come. read it first.");
        s.advance(from + ms(4000));
        assert!(yes(&mut s, 1));
    }

    #[test]
    fn a_side_panel_needs_a_known_monitor_and_a_visible_shell() {
        let mut s = state();
        s.open_side(Side::Left, "HDMI-9");
        assert!(s.view_model().sides.is_empty());
        s.open_side(Side::Left, "DP-2");
        s.toggle();
        assert!(s.view_model().sides.is_empty(), "hidden means unmapped");
        s.open_side(Side::Left, "DP-2");
        assert!(s.view_model().sides.is_empty());
    }

    #[test]
    fn a_surge_speeds_the_paint_up_and_dies_away() {
        let mut s = state();
        let bar = |s: &State| s.view_model().bars["DP-2"].phase;
        s.paint_tick(Duration::from_millis(100));
        let calm = bar(&s);
        assert!((calm - 0.032).abs() < 1e-5, "{calm}");
        s.surge();
        s.paint_tick(Duration::from_millis(200));
        let surged = bar(&s) - calm;
        assert!(surged > 0.032 * 10.0, "fifteen times the speed at first: {surged}");
        // A side panel is not part of the surge.
        s.open_side(Side::Right, "DP-2");
        assert!((s.view_model().sides[&("DP-2".to_string(), Side::Right)].phase - 0.064).abs() < 1e-5);
        for ms in (300..6000).step_by(100) {
            s.paint_tick(Duration::from_millis(ms));
        }
        let before = bar(&s);
        s.paint_tick(Duration::from_millis(6000));
        assert!((bar(&s) - before - 0.032).abs() < 1e-3, "settled after a few seconds");
    }

    #[test]
    fn a_covered_bar_is_not_painted() {
        let mut s = state();
        s.set_fullscreen_monitors(&["DP-2".to_string()]);
        let before = s.view_model();
        s.paint_tick(Duration::from_secs(1));
        let after = s.view_model();
        assert_eq!(before.bars["DP-2"], after.bars["DP-2"]);
        assert_ne!(before.bars["DP-3"], after.bars["DP-3"]);
    }

    fn ms(v: u64) -> Duration {
        Duration::from_millis(v)
    }

    #[test]
    fn the_bar_opens_with_its_cells_in_the_first_frame() {
        let mut s = state();
        let first = s.view_model();
        let bar = &first.bars["DP-2"];
        assert!(bar.cells, "cells do not wait for the sheet");
        assert_eq!((bar.rise, bar.wide, bar.drop), (1.0, 1.0, 0.0), "sheet below the edge, windows shut");
        assert!(first.motion);

        s.now = ms(200);
        let bar = &s.view_model().bars["DP-2"];
        assert!(bar.rise > 0.0 && bar.rise < 1.0);
        assert_eq!(bar.wide, 1.0, "the windows wait 260 ms");

        s.now = ms(420);
        let bar = &s.view_model().bars["DP-2"];
        assert_eq!(bar.rise, 0.0);
        assert!(bar.wide > 0.0 && bar.wide < 1.0);

        s.now = ms(1160);
        let done = s.view_model();
        assert_eq!((done.bars["DP-2"].rise, done.bars["DP-2"].wide), (0.0, 0.0));
        assert!(!done.motion, "no timer once everything stands");
    }

    #[test]
    fn hiding_takes_60_ms_and_then_the_bar_is_unmapped() {
        let mut s = state();
        s.now = ms(5000);
        s.toggle();
        let leaving = s.view_model();
        assert!(!leaving.bars["DP-2"].cells, "cells are gone at once");
        assert!(leaving.sides.is_empty(), "everything else is unmapped at once");
        assert!(leaving.motion);
        s.now = ms(5030);
        let bar = &s.view_model().bars["DP-2"];
        assert!((bar.rise - 0.5).abs() < 1e-3 && (bar.drop - 0.5).abs() < 1e-3);
        s.now = ms(5060);
        let gone = s.view_model();
        assert!(gone.bars.is_empty());
        assert!(!gone.motion);
        assert!(!gone.tick);
    }

    #[test]
    fn a_bar_that_leaves_before_its_windows_are_open_opens_them_no_further() {
        let mut s = state();
        s.now = ms(5000);
        s.toggle();
        s.now = ms(9000);
        s.toggle();
        s.now = ms(9400);
        let open = s.view_model().bars["DP-2"].wide;
        assert!(open > 0.0 && open < 1.0, "{open}");
        s.toggle();
        s.now = ms(9455);
        assert_eq!(s.view_model().bars["DP-2"].wide, open);
        // Back again before it was gone, they go on from there.
        s.toggle();
        assert_eq!(s.view_model().bars["DP-2"].wide, open);
        s.now = ms(9455 + 1160);
        assert_eq!(s.view_model().bars["DP-2"].wide, 0.0);
    }

    #[test]
    fn showing_the_bar_again_halfway_never_jumps() {
        let mut s = state();
        s.now = ms(5000);
        s.toggle();
        s.now = ms(5030);
        let before = s.view_model().bars["DP-2"].clone();
        s.toggle();
        let after = s.view_model().bars["DP-2"].clone();
        assert_eq!((before.rise, before.drop, before.wide), (after.rise, after.drop, after.wide));
        assert!(after.cells);
        s.now = ms(5030 + 420);
        let bar = &s.view_model().bars["DP-2"];
        assert_eq!((bar.rise, bar.drop, bar.wide), (0.0, 0.0, 0.0), "the windows were open and stay open");

        // From fully hidden the windows open again from shut.
        s.toggle();
        s.now = ms(9000);
        s.toggle();
        assert_eq!(s.view_model().bars["DP-2"].wide, 1.0);
    }

    fn hypr_state(s: &mut State) {
        let monitors: Vec<crate::hypr::Monitor> = serde_json::from_str(
            r#"[{"id":0,"name":"DP-2","focused":true,"activeWorkspace":{"id":1,"name":"1"}},
                {"id":1,"name":"DP-3","focused":false,"activeWorkspace":{"id":2,"name":"2"}}]"#,
        )
        .unwrap();
        let workspaces: Vec<crate::hypr::Workspace> = serde_json::from_str(
            r#"[{"id":1,"name":"1","monitor":"DP-2","windows":2,"hasfullscreen":false},
                {"id":2,"name":"2","monitor":"DP-3","windows":1,"hasfullscreen":true},
                {"id":4,"name":"4","monitor":"DP-2","windows":1,"hasfullscreen":false}]"#,
        )
        .unwrap();
        let client = crate::hypr::Client { workspace: crate::hypr::WorkspaceRef { id: 2, name: "2".into() }, fullscreen: 2, ..Default::default() };
        s.set_hypr(monitors, workspaces, &[client]);
    }

    #[test]
    fn a_counter_in_a_title_asks_nothing_of_hyprland() {
        let mut s = state();
        assert!(!s.focus("zen", "a page"), "by day");
        s.config.colors.mode = Mode::Night;
        assert!(s.focus("zen", "another page"));
        assert!(!s.focus("zen", "(1) another page 12%"));
        assert!(s.focus("zen", "(1) another page 12%"), "another window with the same title");
        assert!(s.focus("kitty", "another page"));
        assert_eq!(s.focused.app, "kitty");
    }

    #[test]
    fn the_shade_is_there_by_night_or_always_and_out_of_a_picture() {
        let mut s = state();
        s.restore_lights(r#"{"white": 1.0}"#);
        hypr_state(&mut s);
        assert!(s.view_model().shades.is_empty(), "by day");
        s.config.flash.always = true;
        s.settle_shades();
        assert_eq!(s.view_model().shades.len(), 2, "in place before anything is bright");
        s.config.flash.always = false;
        s.config.colors.mode = Mode::Night;
        let white = crate::hypr::Client { class: "white".into(), workspace: crate::hypr::WorkspaceRef { id: 1, name: "1".into() }, size: (9999, 9999), ..Default::default() };
        let mut monitors = s.hypr_monitors.clone();
        for m in &mut monitors {
            (m.width, m.height, m.scale) = (2560, 1440, 1.0);
        }
        s.advance(ms(1000));
        s.set_hypr(monitors, s.workspaces.clone(), &[white]);
        let vm = s.view_model();
        assert!(vm.shades["DP-2"] > 0.5 && vm.motion, "{:?}", vm.shades);
        assert_eq!((vm.shades["DP-3"], vm.wake), (0.0, Some(ms(1600))));
        s.capturing = true;
        s.settle_shades();
        let vm = s.view_model();
        assert_eq!((vm.shades["DP-2"], s.shades.running(s.now), vm.wake), (0.0, false, None));
        s.capturing = false;
        // Off: it lifts, and then the surfaces go.
        s.settle_shades();
        s.config.flash.on = false;
        s.settle_shades();
        assert_eq!(s.view_model().shades.keys().collect::<Vec<_>>(), ["DP-2"]);
        s.advance(ms(1700));
        assert!(s.view_model().shades.is_empty());
        s.config.flash.on = true;
        s.settle_shades();
        s.toggle();
        assert!(s.view_model().shades.is_empty());
    }

    #[test]
    fn the_bar_shows_what_hyprland_reports() {
        use crate::workspaces::WorkspaceState::{Active, Empty, Occupied};
        let mut s = state();
        let bar = s.view_model().bars["DP-2"].clone();
        assert_eq!(bar.window, crate::FocusedWindow::desktop());
        assert!(bar.workspaces.is_empty(), "no dots before hyprland answered");

        hypr_state(&mut s);
        s.focused = crate::FocusedWindow::new("kitty", "~/code");
        let vm = s.view_model();
        let states = |name: &str| vm.bars[name].workspaces.iter().map(|d| d.state).collect::<Vec<_>>();
        assert_eq!(states("DP-2"), vec![Active, Occupied, Empty, Occupied, Empty, Empty, Empty, Empty, Empty]);
        assert_eq!(states("DP-3")[1], Active);
        assert!(vm.bars["DP-2"].workspaces[0].joins_next);
        assert_eq!(vm.bars["DP-3"].window.app, "kitty", "the focused window is on every bar");
        assert!(s.monitors["DP-3"].fullscreen && !s.monitors["DP-2"].fullscreen, "the same reply feeds the fullscreen flags");

        s.config.bar.workspaces = 3;
        assert_eq!(s.view_model().bars["DP-2"].workspaces.len(), 3);
    }

    #[test]
    fn media_and_updates_have_a_cell_only_when_there_is_something_to_say() {
        use crate::media::{Changes, Playback, Players, Track};
        let mut s = state();
        let bar = s.view_model().bars["DP-2"].clone();
        assert_eq!((bar.media, bar.updates), (None, None));

        let mut players = Players::default();
        let mpv = "org.mpris.MediaPlayer2.mpv";
        players.apply(mpv, Changes { status: Some(Playback::Playing), ..Changes::default() });
        s.set_media(players.playing());
        assert_eq!(s.view_model().bars["DP-2"].media, None, "a player without a title has nothing to show");
        let track = Track { title: Some("a song".into()), artist: Some("someone".into()), ..Track::default() };
        players.apply(mpv, Changes { status: Some(Playback::Paused), track: Some(track), ..Changes::default() });
        s.set_media(players.playing());
        assert_eq!(s.view_model().bars["DP-2"].media.as_deref(), Some("a song"));

        s.updates = crate::updates::Updates { pacman: Some(12), aur: None };
        assert_eq!(s.view_model().bars["DP-2"].updates, Some(s.updates), "one known count is enough, the other stays unknown");
    }

    #[test]
    fn a_paused_song_and_a_quiet_bell_say_so() {
        let mut s = state();
        use crate::media::{Changes, Playback, Players, Track};
        let mut players = Players::default();
        for (status, playing) in [(Playback::Playing, true), (Playback::Paused, false)] {
            let track = Track { title: Some("mist".into()), ..Track::default() };
            players.apply("org.mpris.MediaPlayer2.mpv", Changes { status: Some(status), track: Some(track), ..Changes::default() });
            s.set_media(players.playing());
            assert_eq!(s.view_model().bars["DP-2"].playing, playing);
        }
        assert!(!s.view_model().bars["DP-2"].quiet);
        s.notes.set_quiet(true);
        assert!(s.view_model().bars["DP-2"].quiet);
    }

    #[test]
    fn only_the_battery_breathes_and_only_while_it_charges_or_is_low() {
        use crate::vitals::{Reading, Vital};
        let breathes = |percent, charging, low: u32| {
            let mut s = state();
            s.config.battery.low = low;
            s.set_vitals(vec![Reading::new(Vital::Cpu, Some(97.0), false), Reading::new(Vital::Bat, Some(percent), charging)]);
            (0..15).for_each(|_| s.trace_step());
            let cells = s.view_model().bars["DP-2"].vitals.clone();
            assert_eq!(cells[0].breath, None, "a busy cpu does not");
            cells[1].breath.map(|c| if c.g > c.r { "green" } else { "red" })
        };
        assert_eq!([breathes(64.0, false, 20), breathes(21.0, false, 20), breathes(15.0, false, 0)], [None; 3]);
        assert_eq!([breathes(64.0, true, 20), breathes(10.0, true, 20)], [Some("green"); 2]);
        assert_eq!([breathes(20.0, false, 20), breathes(6.0, false, 20)], [Some("red"); 2]);
    }

    #[test]
    fn vitals_have_a_cell_each_and_a_trace_that_moves() {
        use crate::vitals::{Level, Reading, Vital};
        let mut s = state();
        let vm = s.view_model();
        assert!(vm.bars["DP-2"].vitals.is_empty(), "nothing before the first sample, never a made-up number");
        assert_eq!(vm.sample, Some(vec![Vital::Cpu, Vital::Gpu, Vital::Bat]));
        assert!(!vm.trace, "no trace timer without a trace");

        s.set_vitals(vec![Reading::new(Vital::Cpu, Some(92.0), false), Reading::new(Vital::Gpu, None, false)]);
        let vm = s.view_model();
        let cells = &vm.bars["DP-2"].vitals;
        assert_eq!((cells[0].name, cells[0].text.as_str(), cells[0].level), ("cpu", "92%", Level::Critical));
        assert_eq!((cells[1].name, cells[1].text.as_str()), ("gpu", ""));
        assert!(vm.trace);

        let before = s.view_model().bars["DP-2"].clone();
        s.trace_step();
        let after = s.view_model().bars["DP-2"].clone();
        assert_ne!(before.vitals[0].trace, after.vitals[0].trace, "the pen moved");
        assert_eq!(before.vitals[1].trace, after.vitals[1].trace, "no value, no heartbeat");

        // A new sample keeps the trace; another set of cells starts new ones.
        s.set_vitals(vec![Reading::new(Vital::Cpu, Some(10.0), false), Reading::new(Vital::Gpu, None, false)]);
        assert_eq!(s.view_model().bars["DP-2"].vitals[0].trace, after.vitals[0].trace);
        s.set_vitals(vec![Reading::new(Vital::Temp, Some(50.0), false)]);
        assert_eq!(s.view_model().bars["DP-2"].vitals.len(), 1);
    }

    fn with_vitals() -> State {
        use crate::vitals::Reading;
        let mut s = state();
        s.set_vitals(vec![Reading::new(Vital::Cpu, Some(50.0), false), Reading::new(Vital::Gpu, Some(30.0), false)]);
        s
    }

    /// The monitor and the cell of the open readout.
    fn readout(s: &State) -> Option<(String, Vital)> {
        let r = s.view_model().readout?;
        let Cell::Vital(vital) = r.cell else { panic!("{:?}", r.cell) };
        Some((r.output, vital))
    }

    fn pulse(s: &State) -> PulseView {
        match s.view_model().readout.unwrap().shows {
            Shown::Vital(pulse) => pulse,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_pointer_opens_a_readout_and_takes_it_away() {
        use crate::readout::Touch::*;
        let mut s = with_vitals();
        let vm = s.view_model();
        assert!(vm.readout.is_none() && !vm.machine, "nothing is read while none is open");
        s.touch_cell("DP-3", Cell::Vital(Vital::Gpu), Enter, 0.0);
        let vm = s.view_model();
        assert_eq!((readout(&s), pulse(&s).name), (Some(("DP-3".into(), Vital::Gpu)), "gpu"));
        assert!(vm.machine && pulse(&s).facts.iter().all(|(_, value)| value.is_empty()));
        assert_eq!((vm.bars["DP-3"].open, vm.bars["DP-2"].open), (Some(Cell::Vital(Vital::Gpu)), None));
        s.touch_cell("DP-3", Cell::Vital(Vital::Gpu), Leave, 0.0);
        let vm = s.view_model();
        assert!(vm.readout.is_none() && !vm.machine);
    }

    #[test]
    fn a_click_pins_a_readout_and_another_one_takes_it_away() {
        use crate::readout::Touch::*;
        let mut s = with_vitals();
        s.touch_cell("DP-2", Cell::Vital(Vital::Cpu), Enter, 0.0);
        s.touch_cell("DP-2", Cell::Vital(Vital::Cpu), Press, 0.0);
        s.touch_cell("DP-2", Cell::Vital(Vital::Cpu), Leave, 0.0);
        assert_eq!(readout(&s), Some(("DP-2".into(), Vital::Cpu)), "it stays");
        s.touch_cell("DP-2", Cell::Vital(Vital::Cpu), Enter, 0.0);
        assert_eq!(readout(&s), Some(("DP-2".into(), Vital::Cpu)));
        s.touch_cell("DP-2", Cell::Vital(Vital::Cpu), Press, 0.0);
        assert_eq!(readout(&s), None, "under the pointer too");
        s.touch_cell("DP-2", Cell::Vital(Vital::Cpu), Press, 0.0);
        s.touch_cell("DP-3", Cell::Vital(Vital::Gpu), Enter, 0.0);
        assert_eq!(readout(&s), Some(("DP-3".into(), Vital::Gpu)), "one at a time");
        // The cell it came from is left after the new one was entered.
        s.touch_cell("DP-2", Cell::Vital(Vital::Cpu), Leave, 0.0);
        assert_eq!(readout(&s), Some(("DP-3".into(), Vital::Gpu)));
        s.touch_cell("DP-3", Cell::Vital(Vital::Gpu), Leave, 0.0);
        assert_eq!(readout(&s), None, "the pin went with the first");
    }

    #[test]
    fn a_readout_shows_the_last_sample_and_its_own_heartbeat() {
        use crate::readout::Touch::*;
        let mut s = with_vitals();
        s.set_sample(&Arc::new(crate::system::Sample::default()));
        s.touch_cell("DP-2", Cell::Vital(Vital::Cpu), Press, 0.0);
        let before = pulse(&s);
        assert_eq!(before.facts.len(), 6, "names first; nobody kept the sample of before");
        s.trace_step();
        let after = pulse(&s);
        assert_ne!(before.trace, after.trace);
        let mut sample = crate::system::Sample::default();
        sample.machine.cpu.temperature = Some(58.0);
        s.set_sample(&Arc::new(sample));
        assert_eq!(pulse(&s).facts, [("temperature", "58 °C".to_string())]);
        // From one cell straight to the next, the numbers are there at once.
        s.touch_cell("DP-2", Cell::Vital(Vital::Gpu), Enter, 0.0);
        assert_eq!(pulse(&s).facts, []);
    }

    #[test]
    fn a_readout_goes_with_its_bar() {
        use crate::readout::Touch::*;
        let open = || {
            let mut s = with_vitals();
            s.touch_cell("DP-2", Cell::Vital(Vital::Cpu), Press, 0.0);
            s
        };
        let mut s = open();
        s.set_fullscreen_monitors(&["DP-3".to_string()]);
        assert!(readout(&s).is_some());
        s.set_fullscreen_monitors(&["DP-2".to_string()]);
        s.set_fullscreen_monitors(&[]);
        assert_eq!(readout(&s), None, "covered");
        let mut s = open();
        s.toggle();
        assert_eq!(readout(&s), None, "hidden");
        s.touch_cell("DP-2", Cell::Vital(Vital::Cpu), Enter, 0.0);
        assert_eq!(readout(&s), None, "a leaving bar opens none");
        let mut s = open();
        s.monitor_removed("DP-2");
        assert_eq!(readout(&s), None);
        let mut s = open();
        s.open_side(Side::Right, "DP-2");
        assert_eq!(readout(&s), None, "a click on the bell is a click elsewhere");
        let mut s = open();
        s.set_config(Config::parse("[bar]\nvitals = []\n").map_err(|_| String::new()));
        let vm = s.view_model();
        assert!(vm.readout.is_none() && !vm.machine);
    }

    #[test]
    fn the_status_cell_says_what_is_connected() {
        let mut s = state();
        let status = |s: &State| {
            let bar = &s.view_model().bars["DP-2"];
            (bar.internet, bar.bluetooth)
        };
        assert_eq!(status(&s), (false, None), "before anybody answered");
        s.controls.net = Some(crate::net::Net { online: true, ..Default::default() });
        s.controls.bluetooth = Some(Default::default());
        assert_eq!(status(&s), (true, None), "no adapter, no icon");
        s.controls.bluetooth = Some(crate::bluetooth::Bluetooth::with_adapter(false));
        assert_eq!(status(&s).1, Some(false));
        s.controls.bluetooth = Some(crate::bluetooth::Bluetooth::with_adapter(true));
        assert_eq!(status(&s).1, Some(true));
    }

    #[test]
    fn the_buses_are_listened_to_while_a_bar_is_there() {
        let mut s = state();
        assert!(s.view_model().links);
        s.toggle();
        assert!(!s.view_model().links);
        let mut s = state();
        s.monitor_removed("DP-2");
        s.monitor_removed("DP-3");
        assert!(!s.view_model().links);
    }

    fn weather(at: &str) -> Result<Config, String> {
        Ok(Config::parse(&format!("[bar]\nautohide = false\n[weather]\nat = {at}")).unwrap())
    }

    const BERN: &str = "[1.0, 2.0]";

    /// The cell's text.
    fn outside(s: &State) -> Option<String> {
        s.view_model().bars["DP-2"].weather.clone().map(|(_, text)| text)
    }

    #[test]
    fn nobody_is_asked_for_the_weather_of_nowhere() {
        let mut s = state();
        s.set_config(weather("[0.0, 0.0]"));
        assert_eq!((s.view_model().wake, s.weather_due(), outside(&s)), (None, None, None));
    }

    #[test]
    fn the_weather_is_asked_for_every_hour_and_the_last_answer_stays() {
        use crate::weather::{EVERY, tests::report};
        let mut s = state();
        s.set_config(weather(BERN));
        s.now = ms(500);
        s.set_clock(std::time::UNIX_EPOCH + Duration::from_secs(1_798_490_000));
        assert!(s.view_model().wake.is_some_and(|at| at <= s.now), "at once");
        let asked = s.weather_due().unwrap();
        assert_eq!(asked.at, [1.0, 2.0]);
        assert_eq!((s.weather_due(), s.view_model().wake), (None, Some(ms(500) + EVERY)));
        s.weather_came(&asked, Some(report()));
        assert_eq!(s.view_model().bars["DP-2"].weather, Some((crate::weather::Icon::Cloud, "0 °C".into())));
        s.now = ms(499) + EVERY;
        assert_eq!(s.weather_due(), None);
        s.now = ms(500) + EVERY;
        assert!(s.weather_due().is_some());
        s.weather_came(&asked, None);
        assert_eq!(outside(&s).as_deref(), Some("0 °C"), "its time says how old it is");
        assert_eq!((s.weather_due(), s.view_model().wake), (None, Some(ms(500) + EVERY * 2)), "no hurry after a failure");
        s.set_clock(std::time::UNIX_EPOCH + Duration::from_secs(1_798_490_000 + 24 * 3600));
        s.weather_came(&asked, None);
        assert_eq!(outside(&s), None, "yesterday's time would be read as today's");
    }

    #[test]
    fn a_restart_asks_no_sooner() {
        use crate::weather::{EVERY, tests::report};
        let started = |after: u64| {
            let mut s = state();
            s.set_config(weather(BERN));
            s.set_clock(std::time::UNIX_EPOCH + Duration::from_secs(1_798_490_000 + after));
            s.weather_was(report());
            (outside(&s), s.view_model().wake)
        };
        assert_eq!(started(600), (Some("0 °C".into()), Some(EVERY - Duration::from_secs(600))));
        assert_eq!(started(7200), (Some("0 °C".into()), Some(Duration::ZERO)), "old, and asked for again");
        assert_eq!(started(24 * 3600), (None, Some(Duration::ZERO)));
    }

    #[test]
    fn after_a_night_asleep_the_weather_is_asked_for_at_once() {
        let mut s = state();
        let evening = std::time::UNIX_EPOCH + Duration::from_secs(1_798_490_000);
        s.set_clock(evening);
        s.set_config(weather(BERN));
        assert!(s.weather_due().is_some());
        // The clock of the timers stands still in a suspend, the wall clock does not.
        s.advance(ms(2000));
        s.set_clock(evening + Duration::from_secs(9 * 3600));
        assert!(s.weather_due().is_some());
        assert_eq!(s.weather_due(), None, "once");
    }

    #[test]
    fn nobody_is_asked_for_the_weather_while_no_bar_can_be_seen() {
        let mut s = state();
        s.set_config(weather(BERN));
        s.set_fullscreen_monitors(&["DP-2".to_string(), "DP-3".to_string()]);
        assert_eq!((s.view_model().wake, s.weather_due()), (None, None));
        s.set_fullscreen_monitors(&[]);
        s.toggle();
        assert_eq!((s.view_model().wake, s.weather_due()), (None, None));
        s.toggle();
        assert!(s.weather_due().is_some());
        // Hidden and shown again: still the same hour.
        s.toggle();
        s.toggle();
        assert_eq!(s.weather_due(), None);
    }

    #[test]
    fn another_place_is_another_question() {
        use crate::weather::tests::report;
        let mut s = state();
        s.set_config(weather(BERN));
        s.set_clock(std::time::UNIX_EPOCH + Duration::from_secs(1_798_490_000));
        let bern = s.weather_due().unwrap();
        s.weather_came(&bern, Some(report()));
        s.set_config(Ok(Config::parse("[bar]\nautohide = false\n[weather]\nplace = \"bern\"\nat = [1.0, 2.0]").unwrap()));
        assert!(s.weather_due().is_none() && outside(&s).is_some(), "another name asks nothing");
        s.touch_cell("DP-2", Cell::Weather, crate::readout::Touch::Press, 0.0);
        assert!(matches!(s.view_model().readout.unwrap().shows, Shown::Weather(name, _) if name == "bern"));
        s.set_config(weather("[3.0, 4.0]"));
        assert!(outside(&s).is_none() && s.view_model().readout.is_none());
        assert_eq!(s.weather_due().unwrap().at, [3.0, 4.0]);
        s.weather_came(&bern, Some(report()));
        assert_eq!(outside(&s), None, "too late");
    }

    #[test]
    fn a_covered_or_hidden_bar_samples_and_traces_nothing() {
        use crate::vitals::{Reading, Vital};
        let mut s = state();
        s.set_vitals(vec![Reading::new(Vital::Cpu, Some(50.0), false)]);
        s.set_fullscreen_monitors(&["DP-2".to_string()]);
        let vm = s.view_model();
        assert!(vm.bars["DP-2"].vitals.is_empty() && !vm.bars["DP-3"].vitals.is_empty());
        assert!(vm.trace && vm.sample.is_some());
        s.set_fullscreen_monitors(&["DP-2".to_string(), "DP-3".to_string()]);
        let vm = s.view_model();
        assert!(!vm.trace && vm.sample.is_none(), "nobody can see a bar");
        s.set_fullscreen_monitors(&[]);
        s.toggle();
        s.now = Duration::from_secs(1);
        let vm = s.view_model();
        assert!(!vm.trace && vm.sample.is_none());
    }

    #[test]
    fn every_monitor_gets_a_wallpaper_that_changes_once_per_minute() {
        let mut s = state();
        s.config.swirl.mode = SwirlMode::Still;
        s.now = Duration::from_secs(5);
        let a = s.view_model();
        let wall = &a.walls["DP-3"];
        assert_eq!((wall.day.as_str(), wall.date.as_str(), wall.time.as_str()), ("monday", "28 december", "10:09"));
        assert_eq!((&wall.base, wall.output), (&Base::Slate, (3440, 1440)));
        assert_eq!(wall.arrival.bottom, 0.0, "it has arrived");
        assert!(!a.motion);
        s.tick(ClockTime::hms(10, 9, 31));
        assert_eq!(a.walls, s.view_model().walls);
        s.tick(ClockTime::hms(10, 10, 0));
        assert_eq!(s.view_model().walls["DP-3"].time, "10:10");

        s.toggle();
        let hidden = s.view_model();
        assert!(hidden.walls.is_empty());
        s.now = Duration::from_secs(6);
        assert!(!s.view_model().tick);
    }

    #[test]
    fn the_wallpapers_paint_stops_under_a_fullscreen_window_and_in_still_mode() {
        let mut s = state();
        s.set_fullscreen_monitors(&["DP-2".to_string()]);
        s.paint_tick(Duration::from_secs(3));
        let a = s.view_model();
        assert_eq!(a.paint, Some(24));
        s.paint_tick(Duration::from_secs(4));
        let b = s.view_model();
        assert_eq!(a.walls["DP-2"], b.walls["DP-2"], "a covered wallpaper is not redrawn");
        assert_ne!(a.walls["DP-3"], b.walls["DP-3"]);

        s.set_fullscreen_monitors(&["DP-2".to_string(), "DP-3".to_string()]);
        assert_eq!(s.view_model().paint, None, "nobody can see any paint");
        s.set_fullscreen_monitors(&[]);
        s.config.swirl.mode = SwirlMode::Still;
        assert_eq!(s.view_model().paint, None, "still costs nothing");
    }

    #[test]
    fn the_feed_is_heard_only_while_a_wallpaper_shows_it() {
        let mut s = state();
        s.feed.push(vec![feed::Line { at: chrono::DateTime::default(), time: "23:06:32".into(), text: "hyprshellctl ask".into() }]);
        let vm = s.view_model();
        assert!(vm.feed && vm.walls.values().all(|w| w.feed.len() == 1));
        s.set_fullscreen_monitors(&["DP-2".to_string()]);
        let vm = s.view_model();
        assert!(vm.feed && vm.walls["DP-2"].feed.is_empty(), "a covered wallpaper is not redrawn for it");
        s.set_fullscreen_monitors(&["DP-2".to_string(), "DP-3".to_string()]);
        assert!(!s.view_model().feed);
        s.set_fullscreen_monitors(&[]);
        s.game_mode.on = true;
        let vm = s.view_model();
        assert!(!vm.feed && vm.walls["DP-2"].feed.len() == 1, "it stands still");
        s.game_mode.on = false;
        s.toggle();
        assert!(!s.view_model().feed);
    }

    #[test]
    fn a_pinned_card_of_vitals_beats_over_a_covered_bar_and_without_one() {
        let press = |s: &mut State, spot| s.with_game(|g, a| g.press(spot, (0.0, 0.0), (0.0, 0.0), a));
        let card = |s: &State| {
            let (_, card) = s.view_model().game?.cards.iter().find(|(_, c)| c.tool == Tool::Vitals)?.clone();
            let Body::Vitals(all, _) = card.body else { panic!("{:?}", card.body) };
            Some(all)
        };
        let mut s = with_vitals();
        s.open_game("DP-2");
        assert_eq!(card(&s), None, "off until its tab is pressed");
        press(&mut s, Spot::Tab(Tool::Vitals));
        press(&mut s, Spot::Pin(Tool::Vitals));
        s.close_game();
        s.now += Duration::from_secs(5);
        s.set_fullscreen_monitors(&["DP-2".to_string(), "DP-3".to_string()]);
        let vm = s.view_model();
        assert!(vm.sample.is_some() && vm.trace && vm.bars.values().all(|b| b.vitals.is_empty()), "a game covers the bars");
        let before = card(&s).unwrap();
        s.trace_step();
        assert_ne!(before[0].trace, card(&s).unwrap()[0].trace);

        s.set_fullscreen_monitors(&[]);
        let mut config = Config::with_bar();
        config.bar.vitals.clear();
        s.set_config(Ok(config));
        assert_eq!(s.view_model().sample, Some(vec![Vital::Cpu, Vital::Gpu, Vital::Bat]));
        s.set_vitals(vec![Reading::new(Vital::Cpu, Some(97.0), false)]);
        assert!(card(&s).unwrap()[0].alarms && s.view_model().bars["DP-2"].vitals.is_empty());
        press(&mut s, Spot::Close(Tool::Vitals));
        s.now += Duration::from_secs(5);
        let vm = s.view_model();
        assert!(vm.sample.is_none() && !vm.trace);
    }

    #[test]
    fn the_fans_are_read_only_while_the_card_of_the_vitals_is_in_sight() {
        let press = |s: &mut State, spot| s.with_game(|g, a| g.press(spot, (0.0, 0.0), (0.0, 0.0), a));
        let mut s = with_vitals();
        assert!(s.view_model().sample.is_some() && !s.view_model().fans, "the bar has no fans");
        s.open_game("DP-2");
        assert!(!s.view_model().fans, "off until its tab is pressed");
        press(&mut s, Spot::Tab(Tool::Vitals));
        let before = s.view_model();
        assert!(before.fans);
        s.fans = Arc::default();
        assert_eq!(s.view_model(), before, "the same speeds draw nothing");
        s.fans = Arc::new(vec![("gpu fan".into(), "0%".into())]);
        assert_ne!(s.view_model(), before);
        press(&mut s, Spot::Pin(Tool::Vitals));
        s.close_game();
        s.now += Duration::from_secs(5);
        assert!(s.view_model().fans, "pinned");
        press(&mut s, Spot::Close(Tool::Vitals));
        s.now += Duration::from_secs(5);
        assert!(!s.view_model().fans);
    }

    #[test]
    fn the_log_goes_on_in_game_mode_while_its_card_is_in_sight() {
        let mut s = state();
        s.game_mode.on = true;
        s.open_game("DP-2");
        assert!(!s.view_model().log, "off until its tab is pressed");
        let press = |s: &mut State, spot| s.with_game(|g, a| g.press(spot, (0.0, 0.0), (0.0, 0.0), a));
        press(&mut s, Spot::Tab(Tool::Log));
        press(&mut s, Spot::Pin(Tool::Log));
        s.close_game();
        s.now += Duration::from_secs(5);
        let vm = s.view_model();
        assert!(vm.log && !vm.feed && !vm.motion, "pinned");
        press(&mut s, Spot::Close(Tool::Log));
        assert!(!s.view_model().log);
    }

    #[test]
    fn the_dots_stop_where_they_are_in_game_mode_and_go_on_from_there() {
        let mut s = state();
        s.config.game.mode.does.clear();
        let mut at = 0;
        let mut run = |s: &mut State, seconds: u64| {
            (0..seconds * 10).for_each(|_| {
                at += 100;
                s.paint_tick(Duration::from_millis(at));
            });
            s.view_model()
        };
        let design = s.view_model().walls["DP-2"].dots.clone();
        let moved = run(&mut s, 20);
        assert_ne!(moved.walls["DP-2"].dots, design);
        assert_ne!(moved.walls["DP-2"].dots, moved.walls["DP-3"].dots, "two monitors do not move in step");
        s.game_mode.on = true;
        let held = run(&mut s, 20);
        assert_eq!(held.walls["DP-2"].dots, moved.walls["DP-2"].dots, "though the paint moves");
        assert_ne!(held.walls["DP-2"].phase, moved.walls["DP-2"].phase);
        s.game_mode.on = false;
        s.set_fullscreen_monitors(&["DP-2".to_string()]);
        let covered = run(&mut s, 20);
        assert_eq!(covered.walls["DP-2"], WallView { phase: 0.0, ..held.walls["DP-2"].clone() });
        assert_ne!(covered.walls["DP-3"].dots, held.walls["DP-3"].dots);
        s.config.swirl.mode = SwirlMode::Still;
        assert_eq!(s.view_model().walls["DP-3"].dots, design);
    }

    #[test]
    fn the_other_wallpaper_arrives_from_the_start() {
        let mut s = state();
        s.now = Duration::from_secs(5);
        s.choose(wall::Show::Swirl, None);
        let vm = s.view_model();
        assert_eq!((&vm.walls["DP-2"].base, vm.walls["DP-2"].arrival.full), (&Base::Swirl, 1.0));
        assert!(vm.motion);
        s.now = Duration::from_secs(7);
        let vm = s.view_model();
        assert_eq!(vm.walls["DP-2"].arrival.full, 0.0);
        assert!(!vm.motion);
        s.choose(wall::Show::Slate, None);
        assert_eq!(s.view_model().walls["DP-2"].base, Base::Slate);
    }

    fn snipping(kind: crate::snip::Kind) -> State {
        use crate::snip::{Rect, Screen, Target};
        let mut s = state();
        s.advance(Duration::from_secs(10));
        let screen = |name: &str, x, w: u32| Screen {
            name: name.into(),
            origin: (x, 0),
            size: (w as i32, 1440),
            pixels: (w, 1440),
            targets: vec![Target { name: "kitty".into(), rect: Rect { x: 0, y: 0, w: 500, h: 500 }, kids: Vec::new(), offered: true }],
        };
        s.open_snip(kind, vec![screen("DP-2", 0, 2560), screen("DP-3", 2560, 3440)], (100, 100));
        s
    }

    #[test]
    fn snip_covers_every_monitor_and_leaves_at_once() {
        use crate::snip::{Act, Key, Kind, Sight};
        let mut s = snipping(Kind::Picture);
        let vm = s.view_model();
        assert_eq!(vm.snips.len(), 2);
        assert_eq!(vm.wake, Some(Duration::from_millis(11_400)));
        let lit = |name: &str| match &vm.snips[name].sight {
            Sight::Pick { look, size, .. } => (look.lit.is_some(), size.clone()),
            other => panic!("{other:?}"),
        };
        assert_eq!(lit("DP-2"), (true, "500 × 500".into()));
        assert_eq!(lit("DP-3"), (false, String::new()));
        // Drawing a box moves nothing on the other monitor.
        s.snip_do(|sel, _| {
            sel.press((100, 100), crate::snip::How::Copy);
            sel.moved("DP-2", (300, 200));
            Act::None
        });
        assert_eq!(vm.snips["DP-3"], s.view_model().snips["DP-3"]);
        assert_eq!(s.snip_do(|sel, now| sel.key(Key::Escape, now)), None);
        assert!(s.view_model().snips.is_empty());
        assert_eq!(s.view_model().wake, None);
    }

    #[test]
    fn a_picture_leaves_a_flash_on_its_own_monitor_only() {
        use crate::snip::{Job, Key, Kind};
        let mut s = snipping(Kind::Picture);
        let job = s.snip_do(|sel, now| sel.key(Key::Enter, now));
        assert!(matches!(job, Some(Job::Shot { .. })));
        let vm = s.view_model();
        assert!(vm.motion && vm.snips.contains_key("DP-2") && vm.snips.len() == 1);
        s.advance(Duration::from_millis(10_200));
        assert!(s.view_model().snips.is_empty());
    }

    #[test]
    fn a_recording_that_was_stopped_before_it_ran_is_over() {
        use crate::snip::{Key, Kind};
        let mut s = snipping(Kind::Video);
        assert!(s.snip_do(|sel, now| sel.key(Key::Enter, now)).is_some());
        assert_eq!(s.view_model().snips.len(), 1);
        // A hidden shell still records.
        s.toggle();
        assert_eq!(s.view_model().snips.len(), 1);
        assert_eq!(s.snip_stop(), None, "no recorder to tell yet");
        assert!(s.snip.is_none());
    }

    #[test]
    fn the_quit_menu_opens_on_one_monitor_and_enter_picks_what_is_selected() {
        use crate::session::Action;
        let mut s = state();
        s.config.swirl.mode = SwirlMode::Still;
        s.now = Duration::from_secs(5);
        s.open_quit("HDMI-9");
        assert!(s.view_model().quit.is_none(), "an unknown monitor gets none");
        assert_eq!(s.quit_pick(), None);

        s.open_quit("DP-3");
        let vm = s.view_model();
        let quit = vm.quit.as_ref().unwrap();
        assert_eq!((quit.output.as_str(), quit.size, quit.selected, quit.open), ("DP-3", (3440, 1440), 0, true));
        assert_eq!((quit.rows.clone(), quit.entries.clone()), (vec![1.0; 8], Action::ALL.to_vec()));
        assert!(vm.motion);

        s.open_quit_mut().unwrap().step(1);
        s.open_quit_mut().unwrap().step(1);
        assert_eq!(s.view_model().quit.unwrap().selected, 2);
        assert_eq!(s.quit_pick(), Some(Action::Hibernate));
        assert!(!s.quit_open());
        assert_eq!(s.quit_pick(), None, "a leaving menu takes no input");
        assert!(!s.view_model().quit.unwrap().open);
        s.now = Duration::from_millis(5500);
        let vm = s.view_model();
        assert!(vm.quit.is_none() && !vm.motion);
    }

    #[test]
    fn the_quit_menu_has_what_the_machine_can_do_and_asks_once_more() {
        use crate::session::{Action, Running};
        let mut s = state();
        s.can = vec![Action::Lock, Action::ShutDown];
        s.quit_found(Running { package: Some("yay".into()), download: None });
        assert!(s.quit.is_none(), "it was closed meanwhile");
        s.open_quit("DP-3");
        let seen = |s: &State| s.view_model().quit.map(|q| (q.entries.len(), q.busy, q.sure)).unwrap();
        assert_eq!(seen(&s), (2, None, false));
        s.quit_found(Running { package: Some("yay".into()), download: None });
        assert_eq!(seen(&s), (2, Some("yay".into()), false));
        s.open_quit_mut().unwrap().step(1);
        assert_eq!(s.quit_pick(), None);
        assert!(s.quit_open());
        assert_eq!(seen(&s), (2, Some("yay".into()), true));
        // It ended by itself: the word comes back, and one enter does it.
        s.quit_found(Running::default());
        assert_eq!(seen(&s), (2, None, false));
        s.quit_held(vec!["backup".into()]);
        assert_eq!(seen(&s).1, Some("backup".into()));
        s.quit_held(vec![]);
        assert_eq!(s.quit_pick(), Some(Action::ShutDown));
    }

    #[test]
    fn a_note_of_another_day_says_so() {
        use chrono::TimeZone;
        let mut s = state();
        let on = |day| chrono::Local.with_ymd_and_hms(2026, 12, day, 22, 10, 0).unwrap();
        let when = |day| note_view(&s, &Note { time: on(day), ..note(1) }).when;
        assert_eq!([28, 27, 3].map(when), ["22:10", "yesterday 22:10", "3 dec 22:10"]);
        let _ = s.set_clock(on(28).into());
        assert_eq!(note_view(&s, &Note { time: on(28), ..note(1) }).when, "now");
    }

    #[test]
    fn the_list_can_be_shown_by_app() {
        let mut s = state();
        let _ = s.note_arrived(Note { urgent: true, ..note(1) }, None);
        let _ = s.note_arrived(Note { app: "Mail".into(), card: crate::notify::CardText { app: "mail".into(), ..Default::default() }, ..note(2) }, None);
        let _ = s.note_arrived(note(3), None);
        s.notes.fold("kitty");
        s.notes.grab(3, 0.0, s.now);
        s.notes.pull(12.0);
        let groups = note_groups(&s);
        let seen: Vec<_> = groups.iter().map(|g| (g.key.as_str(), g.urgent, g.open, g.notes.len())).collect();
        assert_eq!(seen, [("kitty", true, true, 2), ("Mail", false, false, 1)]);
        assert_eq!((groups[1].app.as_str(), groups[0].notes[0].pulled, groups[0].notes[1].pulled), ("mail", 12.0, 0.0));
    }

    #[test]
    fn the_quit_menu_turns_around_and_goes_with_its_monitor() {
        let mut s = state();
        s.open_quit("DP-3");
        s.open_quit_mut().unwrap().step(1);
        s.close_quit();
        s.now = Duration::from_millis(50);
        s.open_quit("DP-3");
        assert!(s.quit_open());
        assert_eq!(s.view_model().quit.unwrap().selected, 1, "the same menu came back");
        assert_eq!(s.view_model().paint, Some(24), "its swirl is painted");

        s.monitor_removed("DP-3");
        assert!(s.view_model().quit.is_none());
        s.open_quit("DP-2");
        s.toggle();
        assert!(s.quit.is_none());
        s.open_quit("DP-2");
        assert!(s.quit.is_none(), "a hidden shell opens nothing");
    }

    fn note(id: u32) -> crate::notify::Note {
        crate::notify::Note {
            id,
            app: "kitty".into(),
            time: chrono::DateTime::UNIX_EPOCH.into(),
            title: "build finished".into(),
            body: "0 errors".into(),
            urgent: false,
            actions: vec![],
            resident: false,
            transient: false,
            timeout: None,
            icon: None,
            alarm: None,
            card: crate::notify::CardText::default(),
        }
    }

    fn urgent(id: u32) -> crate::notify::Note {
        crate::notify::Note { urgent: true, ..note(id) }
    }

    fn cards(s: &State) -> Vec<u32> {
        s.view_model().toasts.map_or(vec![], |t| t.cards.iter().filter(|c| c.open).map(|c| c.id).collect())
    }

    #[test]
    fn cards_hang_on_the_monitor_that_had_the_focus_when_the_first_came() {
        let mut s = state();
        s.config.swirl.mode = SwirlMode::Still;
        assert_eq!((s.view_model().toasts, s.view_model().wake), (None, None));
        s.advance(ms(5000));
        let _ = s.note_arrived(note(1), Some("DP-3".into()));
        let _ = s.note_arrived(urgent(2), Some("DP-2".into()));
        let vm = s.view_model();
        let toasts = vm.toasts.unwrap();
        assert_eq!((toasts.output.as_str(), toasts.size), ("DP-3", (3440, 1440)));
        assert_eq!((toasts.cards[0].dots, toasts.cards[1].dots), (Some(42), None));
        assert_eq!((toasts.cards[0].when.as_str(), toasts.cards[1].y), ("now", 102.0));
        assert!(vm.motion);
        assert_eq!(vm.wake, Some(ms(5000) + Duration::from_nanos(142_857_143)));

        // It stands: no frames, and one wake per dot.
        s.advance(ms(5900));
        assert!(!s.view_model().motion);
        // Gone, and the next one goes where the focus is then.
        s.notes.clear(ms(6000));
        s.advance(ms(6380));
        assert_eq!((s.view_model().toasts, s.view_model().wake), (None, None));
        let _ = s.note_arrived(note(3), Some("DP-2".into()));
        assert_eq!(s.view_model().toasts.unwrap().output, "DP-2");
    }

    #[test]
    fn a_card_paints_even_when_nothing_else_does() {
        let mut s = state();
        s.set_fullscreen_monitors(&["DP-2".into(), "DP-3".into()]);
        assert_eq!(s.view_model().paint, None);
        let _ = s.note_arrived(note(1), None);
        assert_eq!(s.view_model().paint, Some(24));
    }

    #[test]
    fn a_card_that_stays_says_when_it_came() {
        let mut s = state();
        let _ = s.note_arrived(urgent(1), None);
        s.advance(ms(60_000));
        let when = s.view_model().toasts.unwrap().cards[0].when.clone();
        assert_eq!(when, note(1).time.format("%H:%M").to_string());
    }

    #[test]
    fn nothing_pops_up_while_the_control_menu_is_open() {
        let mut s = state();
        let _ = s.note_arrived(note(1), None);
        s.open_side(Side::Left, "DP-2");
        assert_eq!(cards(&s), [1], "ask is not the control menu");
        s.open_side(Side::Right, "DP-2");
        let _ = s.note_arrived(urgent(2), None);
        assert!(cards(&s).is_empty());
        s.advance(ms(1000));
        assert_eq!(s.view_model().toasts, None);
        s.close_side(Side::Right);
        let _ = s.note_arrived(note(3), None);
        assert_eq!(cards(&s), [3]);
        assert_eq!(s.notes.history().len(), 3);
        // The menu also goes with its monitor.
        s.open_side(Side::Right, "DP-2");
        s.monitor_removed("DP-2");
        let _ = s.note_arrived(note(4), None);
        assert_eq!(cards(&s), [4]);
    }

    #[test]
    fn quiet_lets_urgent_ones_through_and_the_list_has_all() {
        let mut s = state();
        s.notes.set_quiet(true);
        let _ = s.note_arrived(note(1), None);
        let _ = s.note_arrived(urgent(2), None);
        assert_eq!(cards(&s), [2]);
        assert_eq!(s.notes.history().len(), 2);
    }

    #[test]
    fn cards_outlive_their_monitor_and_stay_away_while_the_shell_is_hidden() {
        let mut s = state();
        let _ = s.note_arrived(urgent(1), Some("DP-2".into()));
        s.monitor_removed("DP-2");
        assert_eq!(s.view_model().toasts.unwrap().output, "DP-3");
        s.toggle();
        let _ = s.note_arrived(urgent(2), None);
        assert_eq!(s.view_model().toasts, None);
        s.toggle();
        s.advance(ms(1000));
        assert!(cards(&s).is_empty());
        let _ = s.note_arrived(urgent(3), None);
        assert_eq!((cards(&s), s.notes.history().len()), (vec![3], 3));
    }

    #[test]
    fn the_control_menu_lists_every_note_and_says_when_it_came() {
        use chrono::TimeZone;
        let mut s = state();
        let at = |h, m| chrono::Local.with_ymd_and_hms(2026, 12, 28, h, m, 5).unwrap();
        let open = crate::notify::Action { key: "default".into(), label: String::new() };
        let _ = s.note_arrived(crate::notify::Note { time: at(8, 41), ..note(1) }, None);
        let _ = s.note_arrived(crate::notify::Note { time: at(10, 9), actions: vec![open], ..urgent(2) }, None);
        assert!(!s.view_model().control);
        s.open_side(Side::Right, "DP-2");
        let vm = s.view_model();
        assert!(vm.control);
        let v = &vm.sides[&("DP-2".to_string(), Side::Right)];
        let notes = &v.control.as_ref().unwrap().notes;
        let list: Vec<_> = notes.iter().flat_map(|g| &g.notes).map(|n| (n.id, n.when.as_str(), n.urgent, n.opens)).collect();
        assert_eq!(list, [(2, "now", true, true), (1, "08:41", false, false)]);
        assert_eq!(v.plates.iter().map(|p| p.rows.len()).collect::<Vec<_>>(), [3, 15, 1, 1, 0, 11]);

        s.open_side(Side::Left, "DP-2");
        assert_eq!(s.view_model().sides[&("DP-2".to_string(), Side::Left)].control, None);
        s.close_side(Side::Right);
        assert!(!s.view_model().control, "a menu that is leaving needs no readers");
    }

    #[test]
    fn the_users_own_colors_are_everywhere() {
        let mut s = state();
        let red = Rgba::from_rgba8(200, 0, 0, 255);
        s.config.colors.accent = Some(red);
        assert_eq!(s.view_model().bars["DP-2"].palette.accent_fill, red);
    }

    #[test]
    fn the_config_decides_how_many_cards_and_how_long() {
        let mut s = state();
        let mut config = Config::with_bar();
        config.notifications = crate::config::Notifications { life_ms: 1000, max: 1, ..Default::default() };
        s.set_config(Ok(config));
        let _ = s.note_arrived(note(1), None);
        let _ = s.note_arrived(Note { app: "mail".into(), ..note(2) }, None);
        assert_eq!(cards(&s), [1]);
        s.advance(ms(1000));
        assert!(cards(&s).is_empty());
        s.advance(ms(1380));
        assert_eq!(cards(&s), [2]);
    }

    #[test]
    fn the_bell_counts_the_list() {
        let mut s = state();
        let count = |s: &State| s.view_model().bars["DP-2"].notes;
        assert_eq!(count(&s), None);
        let _ = s.note_arrived(note(1), None);
        assert_eq!(count(&s), Some((1, false)));
        let _ = s.note_arrived(urgent(2), None);
        assert_eq!(count(&s), Some((2, true)));
    }

    // ── the rules that cross surfaces ──

    /// Which of the menus that type are open, in the order of `Keys`.
    fn typing(s: &State) -> [bool; 4] {
        [s.run_open(), s.side_open(Side::Left), s.quit_open(), s.game_open()]
    }

    #[test]
    fn whoever_takes_the_keyboard_closes_the_others() {
        let open: [fn(&mut State); 4] = [
            |s| s.open_run(&focus_on("DP-2", 1), &[]),
            |s| s.open_side(Side::Left, "DP-3"),
            |s| s.open_quit("DP-2"),
            |s| s.open_game("DP-2"),
        ];
        for first in 0..4 {
            for second in (0..4).filter(|i| *i != first) {
                let mut s = state();
                s.open_side(Side::Right, "DP-2");
                open[first](&mut s);
                open[second](&mut s);
                assert_eq!(typing(&s), std::array::from_fn(|i| i == second), "{first} then {second}");
                assert!(s.side_open(Side::Right), "the control menu only listens: it stays");
            }
        }
        // Until one of its fields is typed in.
        let mut s = state();
        s.open_side(Side::Left, "DP-2");
        s.take_keyboard(crate::state::Keys::Control);
        assert_eq!(typing(&s), [false; 4]);
        // One that does not open closes nothing.
        s.open_side(Side::Left, "DP-2");
        s.open_quit("HDMI-9");
        assert_eq!(typing(&s), [false, true, false, false]);
    }

    #[test]
    fn what_takes_the_keyboard_ends_the_typing_in_the_control_menu() {
        use crate::{agenda, color_menu, controls::Tile};
        let open: [fn(&mut State); 4] = [
            |s| s.open_run(&focus_on("DP-2", 1), &[]),
            |s| s.open_side(Side::Left, "DP-2"),
            |s| s.open_quit("DP-2"),
            |s| s.open_game("DP-2"),
        ];
        let types: [fn(&mut State); 2] = [
            |s| {
                s.agenda(agenda::Hand::Turn(agenda::Tab::ToDo));
                s.agenda(agenda::Hand::Type);
            },
            |s| {
                s.press_tile(Tile::Colors);
                s.colors(color_menu::Hand::Type);
                s.colors(color_menu::Hand::Typed("#fa0".into()));
            },
        ];
        for (i, open) in open.iter().enumerate() {
            for (field, typed) in types.iter().enumerate() {
                let mut s = state();
                s.open_side(Side::Right, "DP-2");
                typed(&mut s);
                let of = |s: &State| s.view_model().sides[&("DP-2".to_string(), Side::Right)].typing;
                assert!(of(&s));
                open(&mut s);
                assert!(!of(&s) && s.side_open(Side::Right), "menu {i} over field {field}");
                assert_eq!(s.config.colors, Config::with_bar().colors, "a half-typed color is no color");
            }
        }
    }

    #[test]
    fn snip_lies_over_what_is_open_and_yields_to_what_opens() {
        let mut s = snipping(crate::snip::Kind::Picture);
        let snip = s.snip.take();
        s.open_run(&focus_on("DP-2", 1), &[]);
        s.snip = snip.clone();
        s.open_side(Side::Right, "DP-2");
        assert_eq!((s.snip.is_none(), s.run_open()), (true, true));
        s.snip = snip;
        s.open_quit("DP-2");
        assert_eq!((s.snip.is_none(), s.run_open()), (true, false));
    }

    #[test]
    fn a_hidden_shell_has_nothing_on_screen_and_nothing_that_wakes_it() {
        let mut s = state();
        s.vitals = vec![Reading { vital: Vital::Cpu, value: Some(3.0), level: Level::Normal, charging: false }];
        let _ = s.note_arrived(note(1), None);
        s.open_side(Side::Right, "DP-2");
        s.open_side(Side::Left, "DP-2");
        s.open_game("DP-2");
        s.toggle();
        s.advance(ms(1000));
        let vm = s.view_model();
        assert!(vm.bars.is_empty() && vm.walls.is_empty() && vm.sides.is_empty() && vm.snips.is_empty());
        assert_eq!((vm.run, vm.quit, vm.game, vm.toasts), (None, None, None, None));
        assert_eq!((vm.paint, vm.wake, vm.sample, vm.beat), (None, None, None, None));
        assert_eq!([vm.tick, vm.motion, vm.trace, vm.machine, vm.audio, vm.control, vm.colors, vm.scanning], [false; 8]);
    }

    #[test]
    fn after_a_night_asleep_the_first_message_brings_the_time() {
        use chrono::TimeZone;
        let at = |day, h, m, s| std::time::SystemTime::from(chrono::Local.with_ymd_and_hms(2026, 12, day, h, m, s).unwrap());
        let mut s = state();
        s.set_clock(at(28, 23, 10, 5));
        assert!(!s.set_clock(at(28, 23, 10, 59)), "the same minute");
        assert!(s.set_clock(at(29, 7, 30, 20)));
        let vm = s.view_model();
        let (bar, wall) = (&vm.bars["DP-2"], &vm.walls["DP-2"]);
        assert_eq!((bar.time.as_str(), bar.date.as_str()), ("07:30", "tue 29 dec"));
        assert_eq!((wall.time.as_str(), wall.day.as_str()), ("07:30", "tuesday"));
        // A clock that is put back counts too.
        assert!(s.set_clock(at(28, 23, 10, 5)));
    }

    #[test]
    fn pins_are_seen_until_the_shell_hides_and_leave_a_lost_monitor() {
        let mut s = state();
        s.pin("DP-3", Rect { x: 3000, y: 100, w: 400, h: 300 });
        assert_eq!(s.view_model().pins["DP-3"].pins.len(), 1);
        assert_eq!(s.restart_waits_for(), Some("a pinned picture is saved nowhere"));
        s.visible = false;
        assert!(s.view_model().pins.is_empty());
        s.visible = true;
        s.monitor_removed("DP-3");
        let pins = &s.view_model().pins;
        assert_eq!((pins.len(), pins["DP-2"].pins[0].1), (1, Rect { x: 2512, y: 100, w: 400, h: 300 }));
    }
}

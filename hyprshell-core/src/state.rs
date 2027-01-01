//! Everything the shell knows, in one plain struct. Events mutate it; the
//! view-model is derived from it. No I/O here.

use crate::cd::Cd;
use crate::agenda::{Agenda, Month};
use crate::apps::{self, App};
use crate::ask::{self, Ask, Reply};
use crate::feed::Feed;
use crate::living::Field;
use crate::sheets::Sheets;
use crate::layout::Layout;
use crate::mark::{Mark, Which};
use crate::run::{self, Run};
use crate::color_menu::ColorMenu;
use crate::side::{COLOR_ROWS, Panel, Side};
use crate::clock::ClockTime;
use crate::config::{self, Config, Does, Mode};
use crate::control::Audio;
use crate::controls::{Controls, Known};
use crate::edges::{Peek, Place};
use crate::flash::{self, Picture, Shades};
use crate::game::{Around, Game, Kept, Tool};
use crate::hypr;
use crate::media::{self, Playing};
use crate::osk::Osk;
use crate::polkit::{self, Polkit};
use crate::tray::{Pop, Tray};
use crate::notify::{Limits, Note, Notes, Signal};
use crate::motion::{LINEAR, Pace, SLOW, Tween};
use crate::osd::{Osd, Part, Press};
use crate::quit::Quit;
use crate::clocks::ClockPop;
use crate::readout::Readout;
use crate::session::{Action, Running};
use crate::color::Rgba;
use crate::snip::{Act, Halt, Hand as Drawn, Job, Kind, OWN, Pins, Rect, Screen, Selection, Snip, Video, inks};
use crate::updates::Updates;
use crate::vitals::fans::Speeds;
use crate::vitals::breath::{Breath, Tone};
use crate::vitals::trace::{self, Trace};
use crate::vitals::{DEFAULT_SHOWN, Gauge, Reading, Vital};
use crate::weather;
use crate::window::FocusedWindow;
use crate::view::{PAINT_PERIOD, PAINT_SPEED, ViewModel};
use crate::wall::{Own, Pic, Ready, Scene};
use crate::wall_menu::WallMenu;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

#[derive(Clone, PartialEq, Debug)]
pub struct State {
    pub config: Config,
    /// The last config load error, shown in logs; the last good config stays
    /// in `config` so a typo never blanks the screen.
    pub config_error: Option<String>,
    /// `hyprshellctl toggle` flips this.
    pub visible: bool,
    /// Wall-clock time as of the last tick, truncated to the second.
    pub time: ClockTime,
    /// Time since the shell started, as of the last message. Motion is
    /// measured against it.
    pub now: Duration,
    /// The wall clock, as of the last message. Only the agenda's timer needs
    /// it: a countdown goes on while the machine sleeps.
    pub unix: SystemTime,
    /// The minute of `time` and `date`, in unix time.
    minute: u64,
    pub bar: BarMotion,
    pub(crate) shades: Shades,
    /// The screens are about to be captured: nothing of the shade may be in it.
    pub capturing: bool,
    /// Each bar by itself, while they hide by themselves.
    pub(crate) peeks: BTreeMap<String, Peek>,
    /// Where the pointer is, on the bars and on the edges below them.
    pub(crate) bar_under: BTreeSet<(String, Place)>,
    /// Today, as of the last tick.
    pub date: chrono::NaiveDate,
    /// How many times faster than usual the bar's paint runs right now. A
    /// change of workspace sets it and it dies away.
    pub surge: f32,
    /// Phase the surges have added to the bar's paint so far.
    pub surge_phase: f64,
    /// Time since the shell started, as of the last paint tick. It stands
    /// still while nothing is painted and catches up on the next tick.
    pub paint: Duration,
    /// Connected outputs by Wayland output name (matches Hyprland's monitor
    /// name). Fed by the compositor, not by Hyprland events.
    pub monitors: BTreeMap<String, MonitorState>,
    /// Run, while it is open or still leaving.
    pub run: Option<Run>,
    /// The last search typed into run: the field holds it next time.
    pub run_last: String,
    /// The installed apps, as of the last scan of the desktop files.
    pub apps: Vec<App>,
    /// The user's own `/` actions, as of the last time run opened.
    pub scripts: Vec<apps::slash::Script>,
    /// The shell listens to find out what song is playing.
    pub song: bool,
    /// The icon file of each `App::icon` the icon theme knows.
    pub icons: HashMap<String, PathBuf>,
    /// The side panels that are open or still leaving.
    pub sides: BTreeMap<Side, Panel>,
    /// The conversation. It goes on while the panel is closed.
    pub ask: Ask,
    /// The way of the list that lies over it.
    pub ask_over: Option<ask::Over>,
    /// The quit menu, while it is open or still leaving.
    pub quit: Option<Quit>,
    /// What the quit menu offers: all of it until logind has answered.
    pub can: Vec<Action>,
    /// Snip or record, from the first frame to the last.
    pub snip: Option<Snip>,
    /// How many tips snip has shown: each time has another one.
    pub snip_tips: usize,
    /// The color last picked on the wheel of a drawing, for the next one.
    snip_own: Option<Rgba>,
    /// Pictures that float over the windows.
    pub pins: Pins,
    /// The system overlay, while it is open, leaving, or has something pinned.
    pub game: Option<Game>,
    /// What the system overlay remembers. Loaded and saved by the shell.
    pub kept: Kept,
    /// The keys of the shell, for the system overlay's card.
    pub keys: Arc<Vec<(String, String)>>,
    /// The fans, as of the last time the card of the vitals was in sight.
    pub fans: Arc<Speeds>,
    /// The sound server's state. Known only while something shows it.
    pub audio: Option<Audio>,
    /// The notifications: the cards on screen and the list of all of them.
    pub notes: Notes,
    /// The monitor the cards on screen hang on.
    pub notes_output: Option<String>,
    /// What the control menu shows of the machine.
    pub controls: Controls,
    pub game_mode: crate::game_mode::GameMode,
    /// What the bar bulges to say, while it does. See [`crate::osd`].
    pub osd: Option<Osd>,
    /// See [`crate::star`].
    pub(crate) star: crate::star::Star,
    /// The presses that wait for what they change to be read.
    pub(crate) presses: Vec<(Press, String)>,
    pub(crate) press_until: Duration,
    /// Over which half the wheel turned last, and what it has turned towards
    /// the next notch.
    pub(crate) wheeled: (Part, f32),
    /// The corner the pointer is held in.
    pub(crate) corner: Option<crate::edges::Corner>,
    /// Since when each corner would open its panel.
    pub(crate) corners_free: BTreeMap<(String, crate::edges::CornerAt), Duration>,
    /// What the battery said last, and the countdown when it is empty.
    pub(crate) watch: crate::battery::Watch,
    pub(crate) ears: crate::loudness::Ears,
    /// The profile the shell turned to by itself: that is not said.
    pub(crate) profile_hushed: Option<String>,
    /// Super is down: when that shows the bars.
    pub(crate) peek_at: Option<Duration>,
    /// An answer came while the ask panel was closed, and it was not opened
    /// since.
    pub(crate) answered: bool,
    /// The color menu as it was last opened.
    pub color: Option<ColorMenu>,
    /// To do and timer. Loaded and saved by the shell.
    pub agenda: Agenda,
    pub month: Month,
    /// What the wheel has turned towards the next month.
    pub(crate) month_scroll: f32,
    /// The text of [`crate::jotter`], as last read or written.
    pub jotter: String,
    /// What is typed in the field for a new task, and whether that has the
    /// keyboard.
    pub draft: String,
    pub typing: bool,
    /// The wallpaper of every output. See [`crate::wall`].
    pub(crate) scenes: BTreeMap<String, Scene>,
    /// The dot fields that have moved, by output and by wallpaper: `None` is
    /// the one beside the column.
    pub(crate) fields: BTreeMap<(String, Option<Sheets>), Field>,
    /// The player in the wallpaper.
    pub cd: Cd,
    /// The monitor on which the pointer was over the player last.
    pub(crate) peeked: Option<String>,
    /// The last lines of the wallpaper's feed.
    pub feed: Feed,
    /// The pictures the shell has decoded, and those it could not.
    pub(crate) ready: BTreeMap<Pic, Ready>,
    pub(crate) unread: BTreeSet<Pic>,
    /// How often each file was to be read again.
    pub(crate) rounds: BTreeMap<PathBuf, u32>,
    /// The user's own swirl and accent, while a picture's are in the config.
    pub(crate) own_inks: Option<Own>,
    pub(crate) look_news: bool,
    /// The hour, day or session the picture last changed in, and this session.
    pub(crate) change_mark: Option<String>,
    pub(crate) session: String,
    /// The wallpaper menu, until it has left, and the pictures it last found.
    pub wall_menu: Option<WallMenu>,
    pub(crate) wall_files: Option<Result<Vec<PathBuf>, &'static str>>,
    /// The last `j/monitors` and `j/workspaces` replies. Empty until
    /// Hyprland has answered.
    pub hypr_monitors: Vec<hypr::Monitor>,
    pub workspaces: Vec<hypr::Workspace>,
    pub focused: FocusedWindow,
    /// How this Hyprland wants a dispatch written.
    pub provider: hypr::ConfigProvider,
    /// What is playing, as MPRIS reports it.
    pub media: Playing,
    /// The file of every cover on the web that was fetched, by address;
    /// `None` for one that did not come.
    pub covers: BTreeMap<String, Option<PathBuf>>,
    /// The small cover in the bar.
    pub art: media::Art,
    /// Where `now` counts from: a player's position is kept in this clock.
    pub epoch: Instant,
    /// The icons of other programs and the open menu of one. Empty while
    /// no host runs: see [`crate::tray`].
    pub tray: Tray,
    /// What hangs over the tray's cells: see [`crate::tray::pop`].
    pub tray_pop: Option<Pop>,
    /// The monitor and the program a hand asked for its menu.
    pub(crate) tray_asked: Option<(String, String)>,
    /// The requests polkit waits for an answer to: see [`crate::polkit`].
    /// Only [`State::polkit_take`] and [`State::polkit_hand`] change it.
    pub(crate) polkit: Polkit,
    /// The card that asks for the password, while it is open or leaving.
    pub(crate) auth: Option<polkit::Card>,
    /// Until then what is typed was begun for a request that is gone.
    pub(crate) auth_deaf: Duration,
    /// The on-screen keyboard, until it has left: see [`crate::osk`].
    pub osk: Option<Osk>,
    /// The readout above a cell of the bar, while one is open.
    pub readout: Option<Readout>,
    /// The agenda's clock over the bar, while it is open.
    pub clock_pop: Option<ClockPop>,
    /// A press has folded the agenda, or opened it.
    pub agenda_folds: Option<bool>,
    /// The last answer about the weather. `None` without a place or one that
    /// is not too old.
    pub weather: Option<Arc<weather::Report>>,
    /// The layout of the keyboard. Only asked for when something shows it.
    pub layout: Option<Layout>,
    /// When to ask for it again, in shell time.
    pub(crate) weather_next: Duration,
    /// The same on the wall clock, which goes on while the machine sleeps.
    pub(crate) weather_hour: SystemTime,
    /// Pending updates, as of the last count. Unknown before the first one.
    pub updates: Updates,
    /// The last sample of the vitals, one per cell. Empty before the first.
    pub vitals: Vec<Reading>,
    /// The heartbeat of each vital, in the same order: as its cell shows it,
    /// and as the readout and the system overlay do.
    pub traces: Vec<[Trace; 2]>,
    /// Of the battery's cell.
    pub breath: Breath,
}

/// The moving parts of the bar: the sheet and the two windows. The cells
/// never move.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct BarMotion {
    /// The sheet's distance below its place, 1 to 0.
    pub rise: Tween,
    /// How far the windows are shut, 1 to 0.
    pub wide: Tween,
    /// The windows' distance below their place, 0 to 1, when the bar leaves.
    pub drop: Tween,
}

impl BarMotion {
    pub(crate) const AWAY: Self = Self { rise: Tween::still(1.0), wide: Tween::still(1.0), drop: Tween::still(0.0) };

    pub(crate) fn opening(now: Duration, pace: Pace) -> Self {
        let mut bar = Self::AWAY;
        bar.come(now, pace);
        bar
    }

    /// The sheet rises in 0.4 s, then the windows open outward over 0.9 s.
    pub(crate) fn come(&mut self, now: Duration, pace: Pace) {
        // Shown again before it was gone, the windows stay as they are.
        if !self.rise.running(now) {
            self.wide = Tween::still(1.0);
        }
        self.rise.retarget(0.0, now, 0, pace.decor(420), SLOW);
        self.wide.retarget(0.0, now, pace.decor(260), pace.decor(900), SLOW);
        self.drop.retarget(0.0, now, 0, 60, LINEAR);
    }

    /// The fastest motion in the shell.
    pub(crate) fn leave(&mut self, now: Duration) {
        // It goes as it is: half open windows do not go on opening.
        self.wide = Tween::still(self.wide.value(now));
        self.rise.retarget(1.0, now, 0, 60, LINEAR);
        self.drop.retarget(1.0, now, 0, 60, LINEAR);
    }

    pub fn running(&self, now: Duration) -> bool {
        self.rise.running(now) || self.wide.running(now) || self.drop.running(now)
    }
}

/// What types: it has the keyboard for itself while it is open. The control
/// menu only while one of its fields is typed in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Keys {
    Run,
    Walls,
    Ask,
    Quit,
    Game,
    Control,
    /// What was pinned above the bar: a readout, the tray's list, or the menu
    /// of one of its programs.
    Pop,
    /// The permission card. Nothing takes the keyboard from it.
    Auth,
}

/// A mark comes once its panel stands.
const MARK_WAIT_MS: u64 = 200;

/// The prototype's `surge(14)`: fifteen times the speed at first.
const SURGE: f32 = 14.0;
/// Per second; the surge is down to a quarter after half a second.
const SURGE_DECAY: f64 = 2.6;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct MonitorState {
    /// Logical size of the output.
    pub size: (u32, u32),
    /// The monitor's active workspace holds a fullscreen window: nobody sees
    /// the bar and the wallpaper.
    pub fullscreen: bool,
}

impl State {
    pub fn new(config: Config, time: ClockTime, date: chrono::NaiveDate) -> Self {
        let pace = config.motion.pace();
        let bar = if config.bar.autohide { BarMotion::AWAY } else { BarMotion::opening(Duration::ZERO, pace) };
        let mut notes = Notes::default();
        notes.limits = Limits::of(&config);
        let own_inks = Self::own_inks_at_start(&config);
        Self {
            config,
            config_error: None,
            visible: true,
            time,
            now: Duration::ZERO,
            unix: SystemTime::UNIX_EPOCH,
            minute: 0,
            shades: Shades::default(),
            capturing: false,
            bar,
            peeks: BTreeMap::new(),
            bar_under: BTreeSet::new(),
            date,
            surge: 0.0,
            surge_phase: 0.0,
            paint: Duration::ZERO,
            monitors: BTreeMap::new(),
            run: None,
            run_last: String::new(),
            apps: Vec::new(),
            scripts: Vec::new(),
            song: false,
            icons: HashMap::new(),
            sides: BTreeMap::new(),
            ask: Ask::default(),
            ask_over: None,
            quit: None,
            can: Action::ALL.to_vec(),
            snip: None,
            snip_tips: 0,
            snip_own: None,
            pins: Pins::default(),
            game: None,
            kept: Kept::default(),
            keys: Arc::default(),
            fans: Arc::default(),
            audio: None,
            notes,
            notes_output: None,
            controls: Controls::default(),
            game_mode: Default::default(),
            osd: None,
            star: Default::default(),
            presses: Vec::new(),
            press_until: Duration::ZERO,
            corner: None,
            profile_hushed: None,
            corners_free: BTreeMap::new(),
            watch: Default::default(),
            ears: Default::default(),
            wheeled: (Part::Centre, 0.0),
            peek_at: None,
            answered: false,
            color: None,
            agenda: Agenda::default(),
            month: Month::default(),
            month_scroll: 0.0,
            jotter: String::new(),
            draft: String::new(),
            typing: false,
            scenes: BTreeMap::new(),
            fields: BTreeMap::new(),
            cd: Cd::default(),
            peeked: None,
            feed: Feed::default(),
            ready: BTreeMap::new(),
            unread: BTreeSet::new(),
            rounds: BTreeMap::new(),
            own_inks,
            look_news: false,
            change_mark: None,
            session: String::new(),
            wall_menu: None,
            wall_files: None,
            hypr_monitors: Vec::new(),
            workspaces: Vec::new(),
            focused: FocusedWindow::desktop(),
            provider: hypr::ConfigProvider::default(),
            media: Playing::default(),
            covers: BTreeMap::new(),
            art: media::Art::default(),
            epoch: Instant::now(),
            tray: Tray::default(),
            tray_pop: None,
            tray_asked: None,
            polkit: Polkit::default(),
            auth: None,
            auth_deaf: Duration::ZERO,
            osk: None,
            readout: None,
            clock_pop: None,
            agenda_folds: None,
            weather: None,
            layout: None,
            weather_next: Duration::ZERO,
            weather_hour: SystemTime::UNIX_EPOCH,
            updates: Updates::default(),
            vitals: Vec::new(),
            traces: Vec::new(),
            breath: Breath::default(),
        }
    }

    /// It is `now`: what has run out by itself is over.
    pub fn advance(&mut self, now: Duration) {
        self.now = now;
        self.notes.advance(now);
        self.controls.menu.take_if(|m| m.gone(now));
        self.settle_clock();
        self.controls.catch_up();
        self.settle_level();
        self.settle_readout();
        for mark in self.sides.values_mut().flat_map(Panel::marks_mut) {
            mark.advance(now);
        }
        let pace = self.config.motion.pace();
        if let Some(snip) = &mut self.snip {
            snip.settle(now, pace);
        }
        self.snip.take_if(|s| s.gone(now));
        self.wall_menu.take_if(|m| m.gone(now));
        self.hang();
        self.auth.take_if(|c| c.gone(now));
        self.osk.take_if(|k| k.gone(now));
        if let Some(card) = &mut self.auth {
            card.advance(now);
        }
    }

    /// Whether something that takes the keyboard may open on this monitor.
    /// Not over a card that asks for a password.
    pub(crate) fn may_open(&self, output: &str) -> bool {
        self.visible && self.monitors.contains_key(output) && !self.auth_open()
    }

    /// The one rule for the keyboard: whoever takes it closes the others that
    /// had it. Snip is the exception on its way in, because it takes pictures
    /// of them: it lies over what is open and gives the keyboard back.
    pub fn take_keyboard(&mut self, who: Keys) {
        self.snip.take_if(|s| s.is_picking());
        if who != Keys::Run {
            self.close_run();
        }
        if who != Keys::Walls {
            self.close_wall_menu();
        }
        if who != Keys::Ask {
            self.close_side(Side::Left);
        }
        if who != Keys::Quit {
            self.close_quit();
        }
        if who != Keys::Game {
            self.close_game();
        }
        if who != Keys::Pop {
            self.tray_pop.take_if(|p| p.pinned());
            self.readout.take_if(|r| r.pinned);
        }
        // The control menu stays, but nobody types in it: as after esc, what
        // was not entered is not taken.
        if who != Keys::Control {
            self.typing = false;
            if let Some(menu) = &mut self.controls.menu {
                menu.end_typing();
            }
            if let Some(color) = &mut self.color {
                color.end_typing();
            }
        }
    }

    /// The screens were captured: show them, and pick from them. Not over
    /// one that is there already.
    pub fn open_snip(&mut self, kind: Kind, screens: Vec<Screen>, pointer: (i32, i32)) {
        if screens.is_empty() || self.snip.is_some() || self.auth_open() {
            return;
        }
        let tip = Duration::from_millis(self.config.snip.tip_ms.into());
        let selection = Selection::new(kind, screens, pointer, tip, self.snip_tips, self.now);
        self.snip_tips = selection.tips();
        self.snip = Some(Snip::picking(selection, self.now));
    }

    /// Input for the selection. What comes back is to be done.
    pub fn snip_do(&mut self, input: impl FnOnce(&mut Selection, Duration) -> Act) -> Option<Job> {
        let (now, pace) = (self.now, self.config.motion.pace());
        let snip = self.snip.as_mut()?;
        let act = input(snip.selection()?, now);
        if act == Act::Close {
            self.snip = None;
            return None;
        }
        snip.follow(act, inks(&crate::theme::Palette::of(&self.config.colors), self.snip_own), now, pace)
    }

    /// A hand or a key on a picture that is drawn on.
    pub fn snip_draw(&mut self, hand: Drawn) -> Option<Job> {
        let (now, pace) = (self.now, self.config.motion.pace());
        let mixes = matches!(hand, Drawn::Mix(..) | Drawn::Light(_) | Drawn::LightStep(_));
        let job = self.snip.as_mut()?.draw(hand, now, pace).unwrap_or_else(|()| {
            self.snip = None;
            None
        });
        if mixes && let Some((_, _, drawing)) = self.snip.as_mut().and_then(|s| s.drawing()) {
            self.snip_own = Some(drawing.inks[OWN]);
        }
        job
    }

    /// The page that scrolls came to its end, or was told to.
    pub fn snip_scrolled(&mut self, of: &Halt) {
        self.snip.take_if(|s| s.scrolling() == Some(of));
    }

    /// Pin what was cut out of a monitor.
    pub fn pin(&mut self, output: &str, rect: Rect) -> u32 {
        self.pins.add(output, rect)
    }

    pub fn pin_moved(&mut self, output: &str, at: (i32, i32)) {
        if let Some(m) = self.monitors.get(output) {
            self.pins.moved(at, (m.size.0 as i32, m.size.1 as i32));
        }
    }

    /// The recorder runs. It comes back when nobody wants it any more.
    pub fn snip_started(&mut self, video: Video) -> Option<Video> {
        match &mut self.snip {
            Some(snip) => snip.started(video),
            None => Some(video),
        }
    }

    /// End a recording, or one that is about to start. The recorder comes
    /// back, to be told.
    /// A page that scrolls is told here.
    pub fn snip_stop(&mut self) -> Option<Video> {
        if let Some(halt) = self.snip.as_ref().and_then(|s| s.scrolling()) {
            halt.now();
            self.snip = None;
        }
        self.snip.take_if(|s| s.is_recording())?.video().cloned()
    }

    /// The recorder is gone, whoever ended it.
    pub fn snip_over(&mut self, video: &Video) {
        self.snip.take_if(|s| s.video() == Some(video));
    }

    /// A notification, and the monitor that has the focus. All cards hang on
    /// one monitor: the one that had it when the first of them came.
    #[must_use = "the senders must be told"]
    pub fn note_arrived(&mut self, note: Note, focused: Option<String>) -> Vec<Signal> {
        if self.notes.popups().is_empty() {
            self.notes_output = focused;
        }
        self.notes.arrive(note, self.now)
    }

    /// The monitor the cards hang on; any other when that one is gone.
    pub fn notes_monitor(&self) -> Option<(&String, &MonitorState)> {
        let named = self.notes_output.as_ref().and_then(|name| self.monitors.get_key_value(name));
        named.or_else(|| self.monitors.first_key_value())
    }

    /// Nothing pops up over the control menu, which lists them all, nor
    /// while the shell is hidden.
    fn hush_notes(&mut self) {
        let hush = !self.visible || self.side_open(Side::Right);
        self.notes.set_menu_open(hush, self.now);
        // Nor does a little menu or a field outlive it.
        if !self.sides.contains_key(&Side::Right) {
            self.controls.menu = None;
            self.typing = false;
        }
    }

    /// Also called when a known monitor changes its mode or scale.
    pub fn monitor_added(&mut self, name: &str, size: (u32, u32)) {
        self.monitors.entry(name.to_string()).or_default().size = size;
        self.hang();
        // A request may have come while there was no monitor.
        self.show_auth(None);
        self.with_game(|_, _| ());
    }

    pub fn monitor_removed(&mut self, name: &str) {
        self.monitors.remove(name);
        self.fields.retain(|(n, _), _| n != name);
        self.shades.forget(name);
        self.bar_under.retain(|(n, _)| n != name);
        self.close_pops(|output| output == name);
        if self.run.as_ref().is_some_and(|r| r.output == name) {
            self.run = None;
        }
        self.sides.retain(|_, panel| panel.output != name);
        self.wall_menu.take_if(|m| m.output == name);
        self.hang();
        self.quit.take_if(|q| q.output == name);
        self.osk.take_if(|k| k.output == name);
        // The frames no longer fit the outputs. A recorder ends by itself.
        self.snip.take_if(|s| !s.is_recording() && s.holds(name));
        self.game.take_if(|g| g.output == name);
        if let Some((to, m)) = self.monitors.iter().next() {
            self.pins.rehome(name, to, (m.size.0 as i32, m.size.1 as i32));
        }
        // The program still waits: the card moves to another monitor.
        if self.auth.take_if(|c| c.output == name).is_some() {
            self.show_auth(None);
        }
        self.hush_notes();
    }

    /// Everything that happens to the system overlay goes through here: it needs
    /// a look at most of the state. `None` without a menu.
    pub fn with_game<T>(&mut self, f: impl FnOnce(&mut Game, &mut Around) -> T) -> Option<T> {
        let game = self.game.as_mut()?;
        let mut around = Around {
            tools: &self.config.game.tools,
            kept: &mut self.kept,
            audio: self.audio.as_ref(),
            now: self.now,
            paint: self.paint,
            pace: self.config.motion.pace(),
        };
        if let Some(monitor) = self.monitors.get(&game.output) {
            game.changed(monitor.size, &mut around);
        }
        let out = f(game, &mut around);
        self.game.take_if(|g| g.gone(&self.config.game.tools, &self.kept, self.now));
        Some(out)
    }

    /// Open the system overlay on a monitor. What is pinned on another one comes
    /// along. An unknown monitor gets none.
    pub fn open_game(&mut self, output: &str) {
        let Some(monitor) = self.monitors.get(output).copied().filter(|_| self.may_open(output)) else { return };
        self.take_keyboard(Keys::Game);
        self.game = Some(match self.game.take() {
            Some(game) if game.output == output => game,
            Some(game) => game.moved_to(output, monitor.size),
            None => Game::new(output, monitor.size),
        });
        self.with_game(|g, a| g.open(a));
    }

    pub fn close_game(&mut self) {
        self.with_game(|g, a| g.close(a));
    }

    pub fn game_open(&self) -> bool {
        self.game.as_ref().is_some_and(|g| g.open)
    }

    /// A tool's card is on screen, in the menu or pinned.
    pub fn game_shows(&self, tool: Tool) -> bool {
        self.visible && self.game.as_ref().is_some_and(|g| g.shows(tool))
    }

    /// Open the quit menu on a monitor, or turn a leaving one around. An
    /// unknown monitor gets none.
    pub fn open_quit(&mut self, output: &str) {
        if !self.may_open(output) {
            return;
        }
        self.take_keyboard(Keys::Quit);
        let pace = self.config.motion.pace();
        match &mut self.quit {
            Some(quit) if quit.output == output && !quit.gone(self.now) => quit.open(self.now, pace),
            _ => self.quit = Some(Quit::opening(output, &self.can, self.now, pace)),
        }
    }

    pub fn close_quit(&mut self) {
        let (now, pace) = (self.now, self.config.motion.pace());
        if let Some(quit) = self.open_quit_mut() {
            quit.close(now, pace);
        }
    }

    /// What runs, as the shell found it.
    pub fn quit_found(&mut self, found: Running) {
        if let Some(quit) = self.open_quit_mut() {
            quit.found = found;
        }
    }

    /// Who holds a lock against the shutdown, as logind says.
    pub fn quit_held(&mut self, held: Vec<String>) {
        if let Some(quit) = self.open_quit_mut() {
            quit.held = held;
        }
    }

    pub fn quit_open(&self) -> bool {
        self.quit.as_ref().is_some_and(|q| q.open)
    }

    /// The menu while it takes input. One that is leaving takes none.
    pub fn open_quit_mut(&mut self) -> Option<&mut Quit> {
        self.quit.as_mut().filter(|q| q.open)
    }

    pub fn recording(&self) -> bool {
        self.snip.as_ref().is_some_and(|s| s.is_recording())
    }

    /// Enter, or a click: the selected action, and the menu closes. Running
    /// it is the caller's business. `None` also while it asks once more.
    pub fn quit_pick(&mut self) -> Option<Action> {
        let recording = self.recording();
        let action = self.open_quit_mut()?.pick(recording)?;
        self.close_quit();
        Some(action)
    }

    /// Open a side panel on a monitor, or turn a leaving one around. An
    /// unknown monitor gets none.
    pub fn open_side(&mut self, side: Side, output: &str) {
        if !self.may_open(output) {
            return;
        }
        self.close_pops(|_| true);
        match side {
            Side::Left => {
                self.take_keyboard(Keys::Ask);
                self.answered = false;
                // Nobody read what came while it was closed.
                self.ask.moved = self.now;
            }
            // It takes no keys before it is clicked, but snip is in its way,
            // and the wallpaper menu reaches under it.
            Side::Right => {
                self.snip.take_if(|s| s.is_picking());
                self.close_wall_menu();
            }
        }
        let pace = self.config.motion.pace();
        let rows = side.rows(self.notes.cards());
        match self.sides.get_mut(&side) {
            Some(panel) if panel.output == output && !panel.gone(self.now) => panel.open(self.now, pace),
            _ => {
                self.sides.insert(side, Panel::opening(output, &rows, self.now, pace));
                if side == Side::Right {
                    self.month.today();
                }
            }
        }
        match side {
            Side::Left => self.mark_ask(),
            Side::Right => self.mark_control(),
        }
        self.hush_notes();
    }

    /// The mark of the page that shows on the right.
    fn mark_control(&mut self) {
        let pace = self.config.motion.pace();
        if let Some(panel) = self.sides.get_mut(&Side::Right) {
            let which = if panel.color_shown() { Which::Brain } else { Which::Emblem };
            panel.shown().mark.get_or_insert_with(|| Mark::new(which)).arrive(self.now, MARK_WAIT_MS, pace);
        }
    }

    /// From the control menu to the color menu in the same frame, or back.
    pub fn swap_colors(&mut self) {
        let pace = self.config.motion.pace();
        let notes = self.notes.cards();
        let Some(panel) = self.sides.get_mut(&Side::Right).filter(|p| p.open) else { return };
        if panel.color_shown() {
            panel.swap(&Side::Right.rows(notes), self.now, pace);
        } else {
            panel.swap(&COLOR_ROWS, self.now, pace);
            self.color = Some(ColorMenu::new(&self.config.colors));
            self.controls.focus = None;
            self.controls.unsaved = None;
            self.typing = false;
        }
        self.mark_control();
    }

    /// The color menu takes input.
    pub fn color_open(&self) -> bool {
        self.sides.get(&Side::Right).is_some_and(|p| p.open && p.color_shown())
    }

    /// The antenna stands in the thread until there is a message.
    fn mark_ask(&mut self) {
        let pace = self.config.motion.pace();
        let Some(panel) = self.sides.get_mut(&Side::Left).filter(|p| p.open) else { return };
        if self.ask.thread().is_empty() {
            panel.page.mark.get_or_insert_with(|| Mark::new(Which::Antenna)).arrive(self.now, MARK_WAIT_MS, pace);
        } else if let Some(mark) = &mut panel.page.mark {
            mark.leave(self.now, pace);
        }
    }

    /// Ask a question, or what stands in the field. What comes back is to be
    /// run; its replies go to `ask_reply`.
    #[must_use = "nothing answers unless it runs"]
    pub fn ask(&mut self, question: Option<&str>) -> Option<ask::Job> {
        self.ask_hand(match question {
            Some(question) => ask::Hand::Put(question.into()),
            None => ask::Hand::Send,
        })
    }

    /// A press or a key on the ask panel. As [`State::ask`].
    #[must_use = "nothing answers unless it runs"]
    pub fn ask_hand(&mut self, hand: ask::Hand) -> Option<ask::Job> {
        let notes: Vec<(&str, &str, bool)> = self.notes.history().iter().map(|n| (n.card.app.as_str(), n.title.as_str(), n.urgent)).collect();
        let before = self.ask.menu_view(&self.config.ask);
        self.ask.now = self.now;
        let job = self.ask.hand(hand, &notes, &self.config);
        self.turn_list(before);
        self.mark_ask();
        job
    }

    /// The list over the ask panel comes or goes. `before`: what was there.
    fn turn_list(&mut self, before: Option<ask::MenuView>) {
        let (now, pace) = (self.now, self.config.motion.pace());
        let chats = |view: &ask::MenuView| matches!(view, ask::MenuView::Chats { .. });
        let open = self.ask.menu.as_ref().map(|m| m.list == ask::List::Chats);
        match (before, open) {
            (Some(view), None) => self.ask_over.iter_mut().for_each(|over| over.turn_out(view.clone(), now, pace)),
            (before, Some(open)) if before.as_ref().map(chats) != Some(open) => {
                self.ask_over = Some(ask::Over::turn_in(self.ask_over.take(), open, now, pace));
            }
            _ => {}
        }
    }

    /// What it returns is the next thing to do for the same answer.
    #[must_use = "the answer stops here unless it is done"]
    pub fn ask_reply(&mut self, reply: Reply) -> Option<ask::Job> {
        // The next question must not wait for the config file's watcher.
        if let ask::Event::Kept(settings) = &reply.event {
            self.config.ask = settings.clone();
        }
        let loaded = matches!(reply.event, ask::Event::Loaded(_));
        let (id, waited) = (reply.id, self.ask.pending(reply.id));
        self.ask.now = self.now;
        let job = self.ask.apply(reply, &self.config);
        self.answered |= waited && !self.ask.pending(id) && !self.side_open(Side::Left);
        if loaded {
            self.mark_ask();
        }
        job
    }

    /// The conversation of before the restart.
    pub fn ask_restore(&mut self, chat: ask::Chat) {
        self.ask.restore(chat);
        self.mark_ask();
    }

    pub fn close_side(&mut self, side: Side) {
        let pace = self.config.motion.pace();
        if let Some(panel) = self.sides.get_mut(&side).filter(|p| p.open) {
            panel.close(self.now, pace);
            if side == Side::Left {
                let before = self.ask.menu_view(&self.config.ask);
                self.ask.menu = None;
                self.turn_list(before);
            }
            if side == Side::Right {
                self.controls.focus = None;
                self.typing = false;
                if let Some(menu) = &mut self.controls.menu {
                    menu.close(self.now, pace);
                }
            }
        }
        self.hush_notes();
    }

    /// A click beside everything that is open: see `ViewModel::away`.
    pub fn click_away(&mut self) {
        self.tray_asked = None;
        self.close_pops(|_| true);
        self.close_side(Side::Left);
        self.close_side(Side::Right);
        self.close_quit();
    }

    pub fn side_open(&self, side: Side) -> bool {
        self.sides.get(&side).is_some_and(|p| p.open)
    }

    /// Open run on the focused monitor, or turn a leaving one around. The
    /// previews show the windows `j/clients` just reported.
    pub fn open_run(&mut self, monitors: &[hypr::Monitor], clients: &[hypr::Client]) {
        let Some(focused) = monitors.iter().find(|m| m.focused).filter(|m| self.may_open(&m.name)) else {
            return;
        };
        self.take_keyboard(Keys::Run);
        match &mut self.run {
            Some(run) if run.output == focused.name && !run.gone(self.now) => run.open(self.now),
            _ => {
                let mut run = Run::opening(
                    &focused.name,
                    &self.run_last,
                    u32::try_from(focused.active_workspace.id).unwrap_or(0),
                    self.config.bar.workspaces,
                    |first| run::cells(first, monitors, clients),
                    self.now,
                    self.config.motion.pace(),
                );
                run.scripts = self.scripts.clone();
                run.engine = run::search(&self.config.run.excluded_sites);
                self.run = Some(run);
            }
        }
    }

    /// The same, on one place to look in: `apps::CLIPS` or `apps::EMOJI`.
    pub fn open_run_in(&mut self, place: char, monitors: &[hypr::Monitor], clients: &[hypr::Client]) {
        self.open_run(monitors, clients);
        if let Some(run) = self.run.as_mut().filter(|r| r.open) {
            run.begin(place, &self.apps, self.now);
        }
    }

    /// The place's own key while run is open: look there, or close when it
    /// already does.
    pub fn turn_run(&mut self, place: char) {
        match self.run.as_mut().filter(|r| r.open) {
            Some(run) if !run.looks_in(place) => run.look_in(place, &self.apps, self.now),
            _ => self.close_run(),
        }
    }

    pub fn run_clips(&mut self, clips: apps::Clips) {
        if let Some(run) = &mut self.run {
            run.clips_came(clips, &self.apps, self.now);
        }
    }

    pub fn close_run(&mut self) {
        if let Some(run) = self.run.as_mut().filter(|r| r.open) {
            run.close(self.now);
        }
    }

    pub fn run_open(&self) -> bool {
        self.run.as_ref().is_some_and(|r| r.open)
    }

    /// The shell has a new picture of a window.
    pub fn run_picture(&mut self, id: &str) {
        if let Some(run) = &mut self.run {
            *run.pictures.entry(id.to_string()).or_default() += 1;
        }
    }

    pub fn run_input(&mut self, text: &str) {
        if let Some(run) = self.run.as_mut().filter(|r| r.open) {
            run.input(text, &self.apps, self.now);
            // Emoji and the clipboard have keys of their own, and enter on a
            // last search must not copy something, nor do an action again.
            let action = matches!(run.rows.first(), Some(apps::Row::Action(_)));
            if !text.trim().is_empty() && !action && !run.looks_in(apps::CLIPS) && !run.looks_in(apps::EMOJI) {
                self.run_last = text.trim().to_string();
            }
        }
    }

    /// A key or the pointer on run. What comes back is to be done; run is
    /// already closing, unless there is more to do in it.
    pub fn run_act(&mut self, what: run::Do) -> Option<run::Action> {
        let action = self.run.as_mut().filter(|r| r.open)?.act(what, &self.apps, self.now);
        self.run_after(action)
    }

    /// What qalc said. What comes back is to be done, as from `run_act`.
    pub fn run_math(&mut self, question: &str, answer: Option<String>) -> Option<run::Action> {
        let action = self.run.as_mut()?.math_came(question, answer);
        self.run_after(action)
    }

    fn run_after(&mut self, action: Option<run::Action>) -> Option<run::Action> {
        if action.as_ref().is_some_and(|a| !a.stays()) {
            self.close_run();
        }
        action
    }

    /// Change the colors by something else than the color menu. The file has
    /// to follow.
    pub fn recolor(&mut self, change: impl FnOnce(&mut config::Colors)) {
        change(&mut self.config.colors);
        self.sync_colors();
    }

    /// Replace the fullscreen flags from a fresh Hyprland query.
    pub fn set_fullscreen_monitors(&mut self, fullscreen: &[String]) {
        for (name, m) in &mut self.monitors {
            m.fullscreen = fullscreen.iter().any(|f| f == name);
        }
        self.close_pops(|output| fullscreen.iter().any(|name| name == output));
    }

    /// Fresh Hyprland replies: the workspaces of the bar and the fullscreen
    /// flags come from the same ones.
    pub fn set_hypr(&mut self, monitors: Vec<hypr::Monitor>, workspaces: Vec<hypr::Workspace>, clients: &[hypr::Client]) {
        let covered = hypr::fullscreen_monitors(&monitors, &workspaces, clients);
        self.set_fullscreen_monitors(&covered);
        self.shades.see(&monitors, clients, &covered, self.shade_ask(), self.now);
        if let Some(run) = self.run.as_mut().filter(|r| r.open) {
            run.refresh(run::cells(run.first, &monitors, clients));
        }
        self.hypr_monitors = monitors;
        self.workspaces = workspaces;
    }

    /// The shade works in night mode, and by day when the config says so.
    pub fn shaded(&self) -> bool {
        let flash = &self.config.flash;
        self.visible && flash.on && (flash.always || self.config.colors.mode == Mode::Night)
    }

    /// Another window has the focus, or this one another title. Whether the
    /// shade wants to see the windows again: not for a counter in the title.
    pub fn focus(&mut self, class: &str, title: &str) -> bool {
        let was = std::mem::replace(&mut self.focused, FocusedWindow::new(class, title));
        let same = |a: &str, b: &str| flash::letters(a) == flash::letters(b);
        let counted = was != self.focused && was.app == self.focused.app && same(&was.rest, &self.focused.rest);
        self.shaded() && !counted
    }

    fn shade_ask(&self) -> flash::Ask {
        flash::Ask {
            strength: if self.shaded() { self.config.flash.strength } else { 0.0 },
            held: self.capturing || self.snip.is_some(),
            pace: self.config.motion.pace(),
        }
    }

    pub fn settle_shades(&mut self) {
        self.shades.settle(self.shade_ask(), self.now);
    }

    /// The workspace whose windows are to be looked at now. The answer goes to
    /// [`looked`](Self::looked).
    pub fn next_look(&mut self) -> Option<String> {
        self.shades.next_look(self.now)
    }

    pub fn looked(&mut self, space: &str, picture: Option<&Picture>) {
        self.shades.looked(space, picture, self.shade_ask(), self.now);
    }

    /// How light the windows of each program were, for the next start.
    pub fn restore_lights(&mut self, kept: &str) {
        self.shades.restore(kept);
    }

    pub fn light_news(&mut self) -> Option<String> {
        self.shades.news()
    }

    /// A new sample. The traces go on as long as the cells stay the same.
    pub fn set_vitals(&mut self, readings: Vec<Reading>) {
        let same = self.vitals.len() == readings.len() && self.vitals.iter().zip(&readings).all(|(a, b)| a.vital == b.vital);
        if !same {
            self.traces = (0..readings.len() as u32).map(|i| [trace::CELL, trace::READOUT].map(|grid| Trace::new(grid).from_beat(1000 * i))).collect();
        }
        // A new sampler has no cpu value in its first reading (it needs
        // two samples): keep the number on screen for that second.
        let old = std::mem::take(&mut self.vitals);
        self.vitals = readings
            .into_iter()
            .enumerate()
            .map(|(i, new)| match old.get(i) {
                Some(was) if same && new.vital == Vital::Cpu && new.value.is_none() => was.clone(),
                _ => new,
            })
            .collect();
    }

    /// The vitals to sample: those of the bar, for the system overlay too. A bar
    /// without any leaves it the default ones.
    pub fn sampled(&self) -> Option<Vec<Vital>> {
        let (bar, menu) = (&self.config.bar.vitals, self.game_shows(Tool::Vitals));
        match bar.is_empty() {
            true => menu.then(|| DEFAULT_SHOWN.to_vec()),
            false => (menu || self.bar_seen()).then(|| bar.clone()),
        }
    }

    /// Somebody can see a bar.
    pub fn bar_seen(&self) -> bool {
        self.visible && self.monitors.iter().any(|(name, m)| !m.fullscreen && self.bar_on(name).is_some())
    }

    /// One column of every heartbeat that has a value.
    pub fn trace_step(&mut self) {
        let low = self.config.battery.low as f32;
        let wants = self.vitals.iter().find(|r| r.vital == Vital::Bat).and_then(|bat| match bat.value {
            Some(_) if bat.charging => Some(Tone::Charges),
            Some(percent) if low > 0.0 && percent <= low => Some(Tone::Low),
            _ => None,
        });
        self.breath.step(wants);
        if let (Some(count), Some(battery)) = (&mut self.watch.count, &self.controls.battery) {
            count.trace.step(Gauge::Battery, battery.percent);
        }
        for (reading, traces) in self.vitals.iter().zip(&mut self.traces) {
            if let Some(value) = reading.value {
                traces.iter_mut().for_each(|t| t.step(reading.vital.gauge(), value));
            }
        }
    }

    pub fn set_config(&mut self, result: Result<Config, String>) {
        match result {
            Ok(config) => {
                // No sampler runs for an empty list, so nothing would ever
                // replace the last readings.
                if config.bar.vitals.is_empty() {
                    self.vitals.clear();
                    self.traces.clear();
                }
                self.notes.limits = Limits::of(&config);
                if !config.weather.asks_the_same(&self.config.weather) {
                    self.weather = None;
                    self.weather_again();
                }
                let changes = config.wallpaper.change != self.config.wallpaper.change;
                let follows = config.colors.from_picture && !self.config.colors.from_picture;
                for (part, new) in [(Does::Paint, config.swirl.mode != self.config.swirl.mode), (Does::Bar, config.bar.autohide != self.config.bar.autohide)] {
                    if new {
                        self.game_mode.let_go(part);
                    }
                }
                let rhythm = self.config.timer.rhythm;
                self.config = config;
                self.config_error = None;
                match rhythm == self.config.timer.rhythm {
                    true => self.agenda.pomodoro.tune(rhythm),
                    false => self.agenda.pomodoro.fit(self.config.timer.rhythm),
                }
                self.sync_colors();
                if changes {
                    self.set_change(self.config.wallpaper.change);
                }
                if follows {
                    self.colors_from_picture(true, None);
                }
                self.hang();
                self.with_game(|_, _| ());
                self.settle_readout();
            }
            Err(e) => self.config_error = Some(e),
        }
    }

    /// The wall clock. `true` when it is in another minute than the last time,
    /// after which the machine may have slept for a night.
    pub fn set_clock(&mut self, now: SystemTime) -> bool {
        self.unix = now;
        self.ask.wall = now.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
        let minute = now.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs() / 60;
        if std::mem::replace(&mut self.minute, minute) == minute {
            return false;
        }
        let local = chrono::DateTime::<chrono::Local>::from(now);
        self.tick(local.time().into());
        self.date = local.date_naive();
        true
    }

    pub(crate) fn tick(&mut self, now: ClockTime) {
        self.time = ClockTime { nanos: 0, ..now };
    }

    /// One frame of the paint, `elapsed` after the shell started.
    pub fn paint_tick(&mut self, elapsed: Duration) {
        // A long gap means the timer was off, not that a frame took that long.
        let gap = elapsed.saturating_sub(self.paint).as_secs_f64();
        // The slowest usual paint is a dozen frames a second.
        self.step_fields(gap.min(0.25));
        self.step_cd(gap.min(0.25));
        let dt = gap.min(0.1);
        self.surge_phase = (self.surge_phase + dt * PAINT_SPEED * f64::from(self.surge)) % PAINT_PERIOD;
        self.surge *= (-dt * SURGE_DECAY).exp() as f32;
        if self.surge < 0.01 {
            self.surge = 0.0;
        }
        self.paint = elapsed;
    }

    /// Send a surge through the bar's paint.
    pub fn surge(&mut self) {
        self.surge = SURGE;
    }

    pub fn toggle(&mut self) {
        self.visible = !self.visible;
        let (now, pace) = (self.now, self.config.motion.pace());
        if self.visible {
            self.bar.come(now, pace);
        } else {
            self.bar.leave(now);
            // Their surfaces go without a word about the pointer.
            self.bar_under.clear();
            // Nothing listens any more: what changes meanwhile is not said.
            (self.osd, self.layout, self.controls.audio) = (None, None, Known::Waiting);
        }
        // Whatever held the keyboard lets go and does not come back by itself.
        self.osk = None;
        self.run = None;
        self.wall_menu = None;
        self.hang();
        self.close_pops(|_| true);
        self.sides.clear();
        self.quit = None;
        self.snip.take_if(|s| s.is_picking());
        self.game = None;
        self.hush_notes();
    }

    pub fn view_model(&self) -> ViewModel {
        ViewModel::derive(self)
    }
}

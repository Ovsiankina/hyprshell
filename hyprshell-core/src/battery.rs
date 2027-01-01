//! The battery's warnings and its way out: low says what is left and offers
//! the saver, nearly empty counts down and hibernates before the machine dies
//! (`docs/design/specs/battery.md`). A card when it is charged and a sound with
//! each of them are Quickshell's.
//!
//! Nothing here runs on a machine without a battery ([`find`]). On one with
//! a battery UPower says when something changed, and then the kernel's own
//! file is read.

use crate::agenda::own_note;
use crate::control::Power;
use crate::control::power::SAVER;
use crate::controls::Order;
use crate::game_mode::Turn;
use crate::notify::{Action, Alarm, Note};
use crate::osd::{Value, What};
use crate::session;
use crate::state::State;
use crate::sysbus::{self, Stop};
use crate::vitals::Gauge;
use crate::vitals::sysfs::{self, Battery};
use crate::vitals::trace::{Grid, Trace};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use zbus::Address;
use zbus::blocking::MessageIterator;

/// A new card takes the place of the last one.
pub const NOTE: u32 = u32::MAX - 5;
/// Here it counts once more, and `not yet` is not heard again.
const LAST: u32 = 2;
const LAST_WAIT: Duration = Duration::from_secs(20);
/// A warning is forgotten this far above its limit: a reading that wobbles
/// does not warn twice.
const FORGET: f32 = 2.0;
/// The heartbeat on the last card.
pub const TRACE: Grid = Grid { cols: 40, rows: 6, pitch: 6, speed: 1 };

/// The buttons of the cards.
pub const NOW: &str = "now";
const NOT_YET: &str = "not yet";
pub const SAVE: &str = "power saver";

/// What [`SAVE`] asks for.
pub fn saver() -> Order {
    Order::Profile(Turn::To(SAVER.into()))
}

/// When to say something, in percent; 0 is never.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Warn {
    pub low: u32,
    /// The countdown.
    pub empty: u32,
    /// How long it takes, in seconds.
    pub wait_s: u32,
    /// Charged enough.
    pub full: u32,
    /// With each of them, and at the plug.
    pub sound: bool,
    /// The saver profile takes over by itself; 0 leaves the profile alone.
    pub saver_below: u32,
}

impl Default for Warn {
    fn default() -> Self {
        Self { low: 20, empty: 5, wait_s: 60, full: 85, sound: true, saver_below: 20 }
    }
}

/// What a new reading leads to.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Said {
    /// Its card goes up at once: whoever counts down must have one.
    pub note: Option<Note>,
    /// The last card has no point any more.
    pub withdraw: bool,
    pub sound: Option<Vec<String>>,
}

/// What was said already, and the countdown.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Watch {
    /// `None` before the first reading.
    plugged: Option<bool>,
    low: bool,
    empty: bool,
    last: bool,
    full: bool,
    pub(crate) count: Option<Count>,
}

/// The machine goes down then. The moment, not a number that counts: it holds
/// over a suspend.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Count {
    pub until: SystemTime,
    /// Nobody can put this one off.
    firm: bool,
    pub trace: Trace,
}

impl Count {
    fn left(&self, now: SystemTime) -> Duration {
        self.until.duration_since(now).unwrap_or_default()
    }

    /// How long until its number is another one.
    pub fn next(&self, now: SystemTime) -> Duration {
        match self.left(now).subsec_nanos() {
            0 => Duration::from_secs(1),
            part => Duration::from_nanos(part.into()),
        }
    }
}

/// `hibernates in 60 s`, for the card and for the lock screen.
pub fn says(action: session::Action, left: Duration) -> String {
    let what = if action == session::Action::Hibernate { "hibernates" } else { "sleeps" };
    format!("{what} in {} s", left.as_nanos().div_ceil(1_000_000_000))
}

impl State {
    /// What a new reading says. Each warning comes once.
    pub fn battery_said(&mut self, battery: &Battery) -> Said {
        let empties = battery.status.as_deref() == Some("discharging");
        let (warn, now, percent) = (self.config.battery, self.unix, battery.percent);
        let reached = |limit: u32| empties && limit > 0 && percent <= limit as f32;
        let w = &mut self.watch;
        let turned = w.plugged.replace(!empties).is_some_and(|plugged| plugged == empties);
        for (said, limit) in [(&mut w.low, warn.low), (&mut w.empty, warn.empty), (&mut w.last, LAST)] {
            *said &= percent < limit as f32 + FORGET;
        }
        let recovered = w.count.is_some() && !w.empty;
        if recovered {
            w.count = None;
        }
        if !empties {
            // It would die the next time it is unplugged.
            (w.empty, w.last, w.count) = (false, false, None);
        }
        let full = battery.charging && warn.full > 0 && percent >= warn.full as f32;
        let charged = full && !std::mem::replace(&mut w.full, full);
        let last = warn.empty > 0 && reached(LAST) && !w.last;
        let empty = reached(warn.empty) && !w.empty;
        let low = reached(warn.low) && !w.low;
        let card = |body: String, urgent| Note { urgent, transient: true, ..own_note("battery", NOTE, format!("{percent:.0}% left"), body, now) };
        let button = |label: &str| Action { key: label.into(), label: label.into() };
        let (note, sound) = if last || empty {
            (w.low, w.empty, w.last) = (true, true, last);
            let wait = if last { LAST_WAIT } else { Duration::from_secs(warn.wait_s.into()) };
            w.count = Some(Count { until: now + wait, firm: last, trace: Trace::primed(TRACE, Gauge::Battery, percent) });
            let actions = if last { vec![button(NOW)] } else { vec![button(NOW), button(NOT_YET)] };
            let alarm = Some(if last { Alarm::Firm } else { Alarm::Counts });
            (Some(Note { alarm, actions, ..card(says(self.way_out(), wait), true) }), Some("suspend-error"))
        } else if low {
            w.low = true;
            let actions = if self.saver_helps() { vec![button(SAVE)] } else { Vec::new() };
            (Some(Note { alarm: Some(Alarm::Low), actions, ..card(self.lasts(battery), true) }), Some("dialog-warning"))
        } else if charged {
            (Some(Note { title: "battery charged".into(), ..card("unplug the charger".into(), false) }), Some("complete"))
        } else {
            (None, turned.then_some(if empties { "power-unplug" } else { "power-plug" }))
        };
        if turned {
            let value = if empties { Value::On(false) } else { Value::Words(format!("{percent:.0}%")) };
            self.say_here(What::Charging, value);
        }
        Said { withdraw: note.is_none() && (turned || recovered), note, sound: sound.filter(|_| warn.sound).map(play) }
    }

    /// What a countdown is for still holds. Asked at its end: the machine may
    /// have slept over it and been charged.
    pub fn nearly_empty(&self, battery: &Battery) -> bool {
        battery.status.as_deref() == Some("discharging") && battery.percent < self.config.battery.empty as f32 + FORGET
    }

    /// The saver can be turned on and is not on or about to be.
    fn saver_helps(&self) -> bool {
        self.controls.power.here().is_some_and(|p| p.profile != SAVER && p.profiles().iter().any(|p| p == SAVER)) && !self.game_mode.saves()
    }

    /// `about 38 min. saver would make it 40 min more.`, as far as it is known.
    fn lasts(&self, battery: &Battery) -> String {
        let profile = self.controls.power.here().map_or("", |p: &Power| p.profile.as_str());
        let drain = &self.controls.drain;
        let Some(left) = drain.minutes(profile, true, Some(battery)) else { return "plug in the charger".into() };
        let text = |minutes: u64| crate::system::text::duration(minutes * 60);
        let more = drain.minutes(SAVER, false, Some(battery)).filter(|_| self.saver_helps()).and_then(|saver| saver.checked_sub(left)).filter(|more| *more > 0);
        format!("about {}.{}", text(left), more.map(|more| format!(" saver would make it {} more.", text(more))).unwrap_or_default())
    }

    /// What this machine can do before it is empty.
    pub fn way_out(&self) -> session::Action {
        if self.can.contains(&session::Action::Hibernate) { session::Action::Hibernate } else { session::Action::Sleep }
    }

    /// The end of the countdown, once; until then its card says the time left.
    /// Looked at with every message. A card that was closed is `not yet`.
    pub fn count_down(&mut self) -> Option<session::Action> {
        let count = self.watch.count.as_ref()?;
        if !count.firm && !self.notes.history().iter().any(|n| n.id == NOTE) {
            self.watch.count = None;
            return None;
        }
        let left = count.left(self.unix);
        if left.is_zero() {
            return self.down_now();
        }
        let body = says(self.way_out(), left);
        self.notes.reword(NOTE, body);
        None
    }

    /// `now`, or the time is over. It counts again when the machine comes back
    /// and is still not plugged in.
    pub fn down_now(&mut self) -> Option<session::Action> {
        self.watch.count.take()?;
        (self.watch.empty, self.watch.last) = (false, false);
        self.notes.withdraw(NOTE, self.now);
        Some(self.way_out())
    }

    /// What the lock screen has to know: until when, and what then.
    pub fn counts_until(&self) -> Option<Handover> {
        self.watch.count.as_ref().map(|c| Handover { until: c.until, hibernates: self.way_out() == session::Action::Hibernate })
    }
}

/// The countdown in a file beside Hyprland's sockets: the lock screen is
/// another process, and says it too.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Handover {
    pub until: SystemTime,
    hibernates: bool,
}

impl Handover {
    pub const FILE: &'static str = ".hyprshell.battery";

    /// `None` without a session of Hyprland.
    pub fn path() -> Option<PathBuf> {
        Some(crate::hypr::instance_dir().ok()?.join(Self::FILE))
    }

    fn text(&self) -> String {
        let at = self.until.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
        format!("{} {}\n", at.as_millis(), if self.hibernates { "hibernates" } else { "sleeps" })
    }

    fn of(text: &str) -> Option<Self> {
        let (at, what) = text.trim().split_once(' ')?;
        Some(Self { until: SystemTime::UNIX_EPOCH + Duration::from_millis(at.parse().ok()?), hibernates: what == "hibernates" })
    }

    /// Blocking.
    pub fn keep(this: Option<Self>, path: &Path) -> std::io::Result<()> {
        match this {
            Some(this) => std::fs::write(path, this.text()),
            None => std::fs::remove_file(path).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) }),
        }
    }

    /// Blocking.
    pub fn read(path: &Path) -> Option<Self> {
        Self::of(&std::fs::read_to_string(path).ok()?)
    }

    /// `None` once it is over: a shell that died leaves its file.
    pub fn says(&self, now: SystemTime) -> Option<String> {
        let left = self.until.duration_since(now).ok().filter(|left| !left.is_zero())?;
        Some(says(if self.hibernates { session::Action::Hibernate } else { session::Action::Sleep }, left))
    }

    /// How long until it says something else.
    pub fn next(&self, now: SystemTime) -> Option<Duration> {
        let left = self.until.duration_since(now).ok().filter(|left| !left.is_zero())?;
        Some(Duration::from_nanos(left.subsec_nanos().into())).filter(|part| !part.is_zero()).or(Some(Duration::from_secs(1)))
    }
}

/// As Quickshell plays it.
pub fn play(name: &str) -> Vec<String> {
    ["ffplay", "-nodisp", "-autoexit"].map(String::from).into_iter().chain([format!("/usr/share/sounds/freedesktop/stereo/{name}.oga")]).collect()
}

/// The machine's battery. A dry run looks into its folder of stand-ins first,
/// for `power_supply/BAT0/uevent`.
pub fn find() -> Option<PathBuf> {
    let fakes = std::env::var_os("HYPRSHELL_FAKES").filter(|_| crate::control::dry_run());
    let fake = fakes.map(|dir| PathBuf::from(dir).join("power_supply")).filter(|dir| dir.is_dir());
    sysfs::find_battery(&fake.unwrap_or_else(|| Path::new("/").join(sysfs::POWER_SUPPLY)))
}

/// The battery now, and again whenever UPower says that it changed. Blocks
/// between two of them.
pub struct BatteryReader {
    file: PathBuf,
    changes: MessageIterator,
    stop: Option<Stop>,
    first: bool,
}

/// Of all batteries together, so it changes when the first one does.
const CHANGED: &str = "type='signal',path='/org/freedesktop/UPower/devices/DisplayDevice',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged'";

impl BatteryReader {
    pub fn connect(file: PathBuf) -> zbus::Result<Self> {
        let (builder, socket) = sysbus::builder(Address::system()?)?;
        let conn = builder.method_timeout(Duration::from_secs(5)).build()?;
        let stop = sysbus::hang_up(&conn, &socket);
        let changes = MessageIterator::for_match_rule(CHANGED, &conn, Some(16))?;
        // It is started by whoever asks it something.
        let up = conn.call_method(Some("org.freedesktop.UPower"), "/org/freedesktop/UPower", Some("org.freedesktop.UPower"), "GetDisplayDevice", &());
        if let Err(e) = up {
            tracing::warn!("battery: no UPower, so nobody warns when it is low: {e}");
        }
        Ok(Self { file, changes, stop: Some(stop), first: true })
    }

    /// Ends the reader, from any thread.
    pub fn stop(&mut self) -> Option<Stop> {
        self.stop.take()
    }
}

impl Iterator for BatteryReader {
    type Item = zbus::Result<Battery>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if !std::mem::take(&mut self.first) && let Err(e) = self.changes.next()? {
                return Some(Err(e));
            }
            // Taken out while it changes: the next change may read again.
            if let Some(battery) = sysfs::read_battery(&self.file) {
                return Some(Ok(battery));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `uevent` file as the kernel writes it, read back.
    fn battery(dir: &Path, percent: u32, status: &str) -> Battery {
        let supply = dir.join("BAT0");
        std::fs::create_dir_all(&supply).unwrap();
        let text = format!("DEVTYPE=power_supply\nPOWER_SUPPLY_NAME=BAT0\nPOWER_SUPPLY_TYPE=Battery\nPOWER_SUPPLY_STATUS={status}\nPOWER_SUPPLY_CAPACITY={percent}\n");
        std::fs::write(supply.join("uevent"), text).unwrap();
        sysfs::read_battery(&sysfs::find_battery(dir).unwrap()).unwrap()
    }

    /// A state that has just read this. Hibernating is possible, the profile
    /// daemon is not there.
    struct Desk {
        dir: PathBuf,
        s: State,
    }

    impl Desk {
        fn new(name: &str, battery: &str) -> Self {
            let config = crate::config::Config::parse(&format!("[battery]\n{battery}")).unwrap();
            let mut s = State::new(config, Default::default(), Default::default());
            s.monitor_added("DP-2", (2560, 1440));
            s.hypr_monitors = vec![crate::hypr::Monitor { name: "DP-2".into(), focused: true, ..Default::default() }];
            Self { dir: std::env::temp_dir().join(format!("hyprshell-battery-{name}-{}", std::process::id())), s }
        }

        /// Title, sound, whether the last card goes. The card goes up.
        fn read(&mut self, percent: u32, status: &str) -> (String, String, bool) {
            let said = self.s.battery_said(&battery(&self.dir, percent, status));
            let file = said.sound.map(|argv| argv[3].rsplit('/').next().unwrap().replace(".oga", ""));
            if said.withdraw {
                self.s.notes.withdraw(NOTE, self.s.now);
            }
            let title = said.note.as_ref().map(|n| n.title.clone());
            if let Some(note) = said.note {
                let _ = self.s.note_arrived(note, None);
            }
            (title.unwrap_or_default(), file.unwrap_or_default(), said.withdraw)
        }

        /// What a second of the shell comes to.
        fn wait(&mut self, seconds: u64) -> Option<session::Action> {
            (0..seconds).find_map(|_| {
                self.s.advance(self.s.now + Duration::from_secs(1));
                self.s.unix += Duration::from_secs(1);
                self.s.count_down()
            })
        }

        fn note(&self) -> Option<&Note> {
            self.s.notes.popups().iter().find(|p| p.note.id == NOTE && p.leaving.is_none()).map(|p| &p.note)
        }

        fn keys(&self) -> Vec<&str> {
            self.note().unwrap().actions.iter().map(|a| a.key.as_str()).collect()
        }
    }

    impl Drop for Desk {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn said(title: &str, sound: &str) -> (String, String, bool) {
        (title.into(), sound.into(), false)
    }

    const DOWN: &str = "Discharging";

    #[test]
    fn each_warning_comes_once_on_the_way_down() {
        let mut d = Desk::new("down", "");
        assert_eq!(d.read(21, DOWN), said("", ""));
        assert_eq!(d.read(20, DOWN), said("20% left", "dialog-warning"));
        // A reading that wobbles.
        assert_eq!([d.read(21, DOWN), d.read(20, DOWN)], [said("", ""), said("", "")]);
        assert_eq!(d.note().map(|n| (n.alarm, n.urgent)), Some((Some(Alarm::Low), true)));
        assert_eq!(d.read(5, DOWN), said("5% left", "suspend-error"));
        assert_eq!(d.read(4, DOWN), said("", ""));
        assert_eq!(d.keys(), [NOW, NOT_YET]);
        // Two points above its limit it is forgotten.
        assert_eq!([d.read(22, DOWN), d.read(20, DOWN)], [(String::new(), String::new(), true), said("20% left", "dialog-warning")]);
    }

    #[test]
    fn nearly_empty_counts_down_and_then_the_machine_goes_down_once() {
        let mut d = Desk::new("count", "");
        d.read(5, DOWN);
        assert_eq!(d.note().unwrap().body, "hibernates in 60 s");
        assert_eq!(d.wait(1), None);
        assert_eq!(d.note().unwrap().body, "hibernates in 59 s");
        let changes = d.s.notes.changes();
        assert_eq!(d.s.view_model().wake, Some(d.s.now + Duration::from_secs(1)));
        assert_eq!(d.wait(58), None);
        assert_eq!(d.s.notes.changes(), changes, "a second is nothing to write down");
        assert_eq!(d.wait(1), Some(session::Action::Hibernate));
        assert_eq!(d.note(), None);
        assert_eq!(d.wait(100), None);
        d.s.advance(d.s.now + Duration::from_secs(1));
        assert_eq!(d.s.view_model().wake, None);
        // It came back, and nobody plugged it in.
        assert_eq!(d.read(5, DOWN), said("5% left", "suspend-error"));
    }

    #[test]
    fn a_machine_without_the_swap_for_it_sleeps() {
        let mut d = Desk::new("sleep", "wait_s = 10");
        d.s.can = vec![session::Action::Sleep];
        d.read(5, DOWN);
        assert_eq!(d.note().unwrap().body, "sleeps in 10 s");
        assert_eq!(d.wait(10), Some(session::Action::Sleep));
    }

    #[test]
    fn not_yet_is_heard_once() {
        let mut d = Desk::new("notyet", "");
        d.read(5, DOWN);
        // The cross means the same.
        d.s.notes.dismiss(NOTE, d.s.now);
        assert_eq!(d.wait(200), None);
        assert_eq!([d.read(4, DOWN), d.read(3, DOWN)], [said("", ""), said("", "")]);
        assert_eq!(d.read(2, DOWN), said("2% left", "suspend-error"));
        assert_eq!((d.keys(), d.note().unwrap().body.as_str()), (vec![NOW], "hibernates in 20 s"));
        d.s.notes.dismiss(NOTE, d.s.now);
        d.s.notes.clear(d.s.now);
        assert!(d.note().is_some(), "this one stays");
        assert_eq!(d.wait(20), Some(session::Action::Hibernate));
    }

    #[test]
    fn now_does_not_wait() {
        let mut d = Desk::new("now", "");
        d.read(5, DOWN);
        d.s.notes.act(NOTE, NOW, d.s.now);
        assert_eq!(d.s.down_now(), Some(session::Action::Hibernate));
        assert_eq!(d.s.down_now(), None);
    }

    #[test]
    fn a_charge_that_is_back_stops_it_without_the_plug() {
        // One wrong reading, and a machine that was charged while it slept.
        for (wrong, right) in [(0, 64), (5, 100), (2, 7)] {
            let mut d = Desk::new("back", "");
            d.read(64, DOWN);
            d.read(wrong, DOWN);
            assert!(d.note().is_some());
            assert!(d.read(right, DOWN).2, "{wrong} {right}");
            assert_eq!(d.note(), None, "{wrong} {right}");
            assert_eq!(d.wait(100), None, "{wrong} {right}");
        }
        // A reading that wobbles does not.
        let mut d = Desk::new("back", "");
        assert_eq!([(6, DOWN), (7, DOWN), (100, DOWN), (5, "Charging")].map(|(percent, status)| d.s.nearly_empty(&battery(&d.dir, percent, status))), [true, false, false, false]);
        d.read(5, DOWN);
        assert!(!d.read(6, DOWN).2);
        assert_eq!(d.wait(60), Some(session::Action::Hibernate));
    }

    #[test]
    fn the_charger_stops_it_and_the_bar_says_so() {
        let mut d = Desk::new("plug", "");
        d.read(5, DOWN);
        assert_eq!(d.read(5, "Charging"), (String::new(), "power-plug".into(), true));
        assert_eq!(d.note(), None);
        assert_eq!(d.wait(100), None);
        assert_eq!(d.s.osd, None);
        d.read(81, "Charging");
        assert_eq!(d.read(81, DOWN), (String::new(), "power-unplug".into(), true));
        assert_eq!(d.s.osd.as_ref().map(|o| (o.what, o.value.clone())), Some((What::Charging, Value::On(false))));
        d.read(81, "Charging");
        assert_eq!(d.s.osd.as_ref().map(|o| o.value.clone()), Some(Value::Words("81%".into())));
        assert_eq!([d.read(85, "Charging"), d.read(86, "Not charging")], [said("battery charged", "complete"), said("", "")]);
    }

    #[test]
    fn zero_is_never_and_without_sound_it_is_quiet() {
        let mut d = Desk::new("off", "low = 0\nempty = 0\nfull = 0\nsound = false");
        for (percent, status) in [(90, DOWN), (1, DOWN), (99, "Charging")] {
            let (title, sound, _) = d.read(percent, status);
            assert_eq!((title.as_str(), sound.as_str()), ("", ""));
        }
        assert_eq!(d.s.watch.count, None);
    }

    #[test]
    fn the_time_is_what_the_machine_used_and_the_saver_only_where_it_is_known() {
        use crate::control::power::tests::power;
        use crate::controls::Known;
        let low = Battery { percent: 19.0, charging: false, name: None, status: Some("discharging".into()), watts: Some(20.0), hours: Some(0.5), health: None };
        let said = |s: &mut State| {
            s.watch = Watch::default();
            let note = s.battery_said(&low).note.unwrap();
            (note.body, note.actions.into_iter().map(|a| a.key).collect::<Vec<_>>())
        };
        let mut s = State::new(crate::config::Config::parse("[battery]\nsaver_below = 0").unwrap(), Default::default(), Default::default());
        assert_eq!(said(&mut s), ("about 30 min.".into(), vec![]));
        s.controls.power = Known::Here(power("balanced"));
        assert_eq!(said(&mut s), ("about 30 min.".into(), vec![SAVE.to_string()]));
        s.controls.drain.learn(SAVER, 10.0);
        assert_eq!(said(&mut s), ("about 30 min. saver would make it 30 min more.".into(), vec![SAVE.to_string()]));
        s.controls.power = Known::Here(power(SAVER));
        assert_eq!(said(&mut s), ("about 1 h 0 min.".into(), vec![]));
        s.watch = Watch::default();
        assert_eq!(s.battery_said(&Battery { watts: None, hours: None, ..low }).note.unwrap().body, "plug in the charger");
    }

    #[test]
    fn the_lock_reads_what_the_shell_wrote() {
        let mut d = Desk::new("handover", "");
        d.s.unix = SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        assert_eq!(d.s.counts_until(), None);
        d.read(5, DOWN);
        let (path, now) = (d.dir.join(Handover::FILE), d.s.unix);
        Handover::keep(d.s.counts_until(), &path).unwrap();
        let read = Handover::read(&path).unwrap();
        assert_eq!(read.says(now + Duration::from_millis(500)).unwrap(), "hibernates in 60 s");
        assert_eq!(read.next(now + Duration::from_millis(600)), Some(Duration::from_millis(400)));
        assert_eq!((read.says(now + Duration::from_secs(60)), read.next(now + Duration::from_secs(61))), (None, None));
        Handover::keep(None, &path).unwrap();
        Handover::keep(None, &path).unwrap();
        assert_eq!(Handover::read(&path), None);
    }
}

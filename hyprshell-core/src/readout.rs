//! The readout above a cell of the bar. The pointer over the cell opens it,
//! a click pins it, and there is only ever one. What the music shows is in
//! [`crate::media::view`], the weather in [`crate::weather`].
//!
//! A vital has a larger heartbeat and what the machine says about it. The
//! numbers are the system panel's: the shell samples the machine once a
//! second while such a readout is open, and never otherwise.

use crate::media::{Deck, Do};
use crate::state::{Keys, State};
use crate::system::{Process, Sample, text};
use crate::vitals::sysfs::Battery;
use crate::vitals::trace::{READOUT, Trace};
use crate::vitals::{Reading, Vital};
use std::sync::Arc;
use std::time::Duration;

const GB: f64 = 1_073_741_824.0;
/// A thread is busy from this load on, in percent.
const BUSY: f32 = 50.0;
/// The name of a process is cut to this, so that its load fits beside it.
const NAME: usize = 16;

/// A cell of the bar that a readout rises above.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Cell {
    Vital(Vital),
    Music,
    Weather,
}

/// How long the pointer may be on neither the cell nor its readout, on the
/// way from one to the other. The vitals have nothing to press.
const CROSS: Duration = Duration::from_millis(180);

/// The one readout that is open.
#[derive(Clone, PartialEq, Debug)]
pub struct Readout {
    /// The monitor of the bar that was pointed at.
    pub output: String,
    /// Where it begins, from the left edge of the output. It stays there when
    /// the cells below it move, or a button would leave the pointer.
    pub x: f32,
    /// It stays when the pointer leaves.
    pub pinned: bool,
    pub shows: Shows,
    on_cell: bool,
    on_sheet: bool,
    /// When the pointer left both.
    left: Option<Duration>,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Shows {
    Vital(Pulse),
    Music(Deck),
    Weather,
}

/// What the readout above a vital shows.
#[derive(Clone, PartialEq, Debug)]
pub struct Pulse {
    pub vital: Vital,
    pub trace: Trace,
    /// `None` until the first one came.
    pub sample: Option<Arc<Sample>>,
}

/// What the pointer does with a cell.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Touch {
    Enter,
    Leave,
    Press,
}

/// What it does with the readout itself.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hand {
    Over(bool),
    /// A button of the music readout.
    Do(Do),
    /// Show another player.
    Another,
    /// The line of the position: to this part of the track, or notches further.
    Slide(f32),
    Step(f32),
    /// The player has carried out the last order of these two.
    Told,
}

/// A name and its value.
pub type Fact = (&'static str, String);

impl Readout {
    pub fn cell(&self) -> Cell {
        match &self.shows {
            Shows::Vital(pulse) => Cell::Vital(pulse.vital),
            Shows::Music(_) => Cell::Music,
            Shows::Weather => Cell::Weather,
        }
    }

    /// When it goes by itself, if nothing changes.
    pub fn leaves(&self) -> Option<Duration> {
        let left = self.left.filter(|_| !self.pinned)?;
        match &self.shows {
            Shows::Vital(_) => Some(left),
            // A hand that slides may leave it with the button down.
            Shows::Music(deck) => Some(deck.held().unwrap_or_default().max(left + CROSS)),
            Shows::Weather => Some(left + CROSS),
        }
    }

    fn pointed(&mut self, now: Duration) {
        self.left = (!self.on_cell && !self.on_sheet).then_some(self.left.unwrap_or(now));
    }
}

impl State {
    /// What a readout above this cell would show, if there is anything.
    fn shows(&self, cell: Cell) -> Option<Shows> {
        match cell {
            Cell::Vital(vital) => self.vitals.iter().find(|r| r.vital == vital).map(|r| Shows::Vital(Pulse::new(r))),
            Cell::Music => self.playing().map(|_| Shows::Music(Deck::default())),
            Cell::Weather => self.weather.as_ref().map(|_| Shows::Weather),
        }
    }

    /// The pointer on a cell of the bar, whose readout begins at `x`. One is
    /// open at a time.
    pub fn touch_cell(&mut self, output: &str, cell: Cell, touch: Touch, x: f32) {
        let now = self.now;
        let same = |r: &Readout| r.output == output && r.cell() == cell;
        if let Some(open) = self.readout.as_mut().filter(|r| same(r)) {
            open.on_cell = touch != Touch::Leave;
            open.pointed(now);
            match touch {
                Touch::Press if open.pinned => self.readout = None,
                Touch::Press => {
                    open.pinned = true;
                    self.take_keyboard(Keys::Pop);
                }
                Touch::Enter => {}
                Touch::Leave => self.settle_readout(),
            }
            return;
        }
        if touch == Touch::Leave || !self.visible {
            return;
        }
        let Some(mut shows) = self.shows(cell) else { return };
        // From one vital straight to the next, the numbers are there at once.
        if let (Shows::Vital(new), Some(Shows::Vital(old))) = (&mut shows, self.readout.take().map(|r| r.shows)) {
            new.sample = old.sample;
        }
        self.tray_pop = None;
        let pinned = touch == Touch::Press;
        if pinned {
            self.take_keyboard(Keys::Pop);
        }
        self.readout = Some(Readout { output: output.into(), x, pinned, shows, on_cell: true, on_sheet: false, left: None });
    }

    /// The pointer on the open readout. What it answers is for that player.
    pub fn readout_hand(&mut self, hand: Hand) -> Option<(String, Do)> {
        let now = self.now;
        match hand {
            Hand::Over(over) => {
                if let Some(open) = &mut self.readout {
                    open.on_sheet = over;
                    open.pointed(now);
                }
                self.settle_readout();
                None
            }
            hand => self.deck_hand(hand),
        }
    }

    /// It goes when its time is over, and with what it is about.
    pub(crate) fn settle_readout(&mut self) {
        let now = self.now;
        let empty = self.readout.as_ref().is_some_and(|r| self.shows(r.cell()).is_none());
        self.readout.take_if(|r| empty || r.leaves().is_some_and(|at| now >= at));
    }

    /// The machine as the system panel reads it, for the open readout.
    pub fn set_sample(&mut self, sample: &Arc<Sample>) {
        if let Some(Shows::Vital(pulse)) = self.readout.as_mut().map(|r| &mut r.shows) {
            pulse.sample = Some(sample.clone());
        }
    }
}

impl Pulse {
    fn new(reading: &Reading) -> Self {
        let trace = match reading.value {
            Some(value) => Trace::primed(READOUT, reading.vital.gauge(), value),
            None => Trace::new(READOUT.cols, READOUT.rows),
        };
        Self { vital: reading.vital, trace, sample: None }
    }

    /// Beside the title: which part of the machine this is.
    pub fn place(&self) -> String {
        let machine = self.sample.as_deref().map(|s| &s.machine);
        let place = match self.vital {
            Vital::Temp => return "cpu package".into(),
            Vital::Cpu => machine.map(|m| m.cpu.threads.len()).filter(|n| *n > 0).map(|n| format!("all {n} threads")),
            Vital::Gpu => machine.and_then(|m| Some(m.gpu.as_ref()?.name.clone())),
            Vital::Bat => machine.and_then(|m| m.battery.as_ref()).map(|b| [b.name.as_deref(), b.status.as_deref()].into_iter().flatten().collect::<Vec<_>>().join(", ")),
        };
        place.unwrap_or_default()
    }

    /// One line per thing the machine can tell. The names are there before
    /// the first sample, so that the readout does not grow under the eye.
    pub fn facts(&self) -> Vec<Fact> {
        let Some(sample) = self.sample.as_deref() else {
            let names: &[_] = match self.vital {
                Vital::Cpu => &["temperature", "threads busy", "clock", "busiest", "memory", "swap"],
                Vital::Gpu => &["temperature", "vram", "power"],
                Vital::Temp => &["cpu", "gpu"],
                Vital::Bat => &["time left", "draw", "health"],
            };
            return names.iter().map(|name| (*name, String::new())).collect();
        };
        let m = &sample.machine;
        let degrees = |v: Option<f32>| v.map(|v| format!("{v:.0} °C"));
        let of = |used: u64, all: u64| format!("{:.1} of {:.0} GB", used as f64 / GB, all as f64 / GB);
        let gpu = m.gpu.as_ref();
        let gpu_degrees = degrees(gpu.and_then(|g| g.temperature).map(|t| t as f32));
        let battery = m.battery.as_ref();
        let facts = match self.vital {
            Vital::Cpu => vec![
                ("temperature", degrees(m.cpu.temperature)),
                ("threads busy", busy(sample)),
                ("clock", m.cpu.mhz.map(|mhz| format!("{:.1} GHz", mhz / 1000.0))),
                ("busiest", busiest(&sample.processes)),
                ("memory", m.memory.map(|m| of(m.used(), m.total))),
                ("swap", m.memory.and_then(|m| m.swap).map(|s| of(s.used, s.total))),
            ],
            Vital::Gpu => vec![
                ("temperature", gpu_degrees),
                ("vram", gpu.and_then(|g| g.vram).map(|(used, all)| of(used, all))),
                ("power", gpu.and_then(|g| g.watts).map(|w| format!("{w:.0} W"))),
            ],
            Vital::Temp => vec![("cpu", degrees(m.cpu.temperature)), ("gpu", gpu_degrees)],
            Vital::Bat => vec![
                (if battery.is_some_and(|b| b.charging) { "full in" } else { "time left" }, battery.and_then(Battery::seconds).map(text::duration)),
                ("draw", battery.and_then(|b| b.watts).map(|w| format!("{w:.0} W"))),
                ("health", battery.and_then(|b| b.health).map(|h| format!("{h:.0}%"))),
            ],
        };
        facts.into_iter().filter_map(|(name, value)| Some((name, value?))).collect()
    }
}

/// Empty while there is only one sample: a load needs two.
fn busy(sample: &Sample) -> Option<String> {
    let threads = &sample.machine.cpu.threads;
    if threads.is_empty() {
        return None;
    }
    let loads: Vec<f32> = threads.iter().filter_map(|t| t.load).collect();
    let busy = loads.iter().filter(|load| **load >= BUSY).count();
    Some(if loads.is_empty() { String::new() } else { format!("{busy} of {}", threads.len()) })
}

/// The process that takes the most of the whole cpu. Empty as above.
fn busiest(processes: &[Process]) -> Option<String> {
    let load = |p: &Process| p.cpu.unwrap_or(-1.0);
    let top = processes.iter().max_by(|a, b| load(a).total_cmp(&load(b)))?;
    let name: String = top.name.chars().take(NAME).collect();
    Some(top.cpu.map_or(String::new(), |cpu| format!("{}, {cpu:.0}%", name.to_lowercase())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::media::view::tests::{playing, song};
    use crate::system::{Card, Cpu, Machine, Memory, State as Runs, Swap, Thread};
    use crate::tray::Hand as TrayHand;

    fn open(vital: Vital, sample: Option<Sample>) -> Pulse {
        Pulse { sample: sample.map(Arc::new), ..Pulse::new(&Reading::new(vital, Some(40.0), false)) }
    }

    const CPU: Cell = Cell::Vital(Vital::Cpu);

    /// A bar with a vital, a player and the weather.
    fn bar() -> State {
        let mut s = State::new(Config::default(), Default::default(), Default::default());
        s.monitor_added("H1", (1920, 1080));
        s.set_vitals(vec![Reading::new(Vital::Cpu, Some(40.0), false)]);
        s.set_media(playing(vec![song("a", "a song")]));
        s.weather = Some(Arc::new(crate::weather::tests::report()));
        s
    }

    fn shown(s: &State) -> Option<Cell> {
        s.view_model().readout.map(|r| r.cell)
    }

    fn at(s: &mut State, ms: u64) {
        s.advance(Duration::from_millis(ms));
    }

    #[test]
    fn a_readout_with_something_to_press_waits_for_the_pointer_to_cross() {
        use Touch::*;
        for cell in [Cell::Music, Cell::Weather] {
            let mut s = bar();
            s.touch_cell("H1", cell, Enter, 420.0);
            at(&mut s, 100);
            s.touch_cell("H1", cell, Leave, 420.0);
            assert_eq!(s.view_model().wake, Some(Duration::from_millis(280)));
            at(&mut s, 279);
            assert_eq!(shown(&s), Some(cell));
            s.readout_hand(Hand::Over(true));
            at(&mut s, 5000);
            assert_eq!((shown(&s), s.view_model().wake), (Some(cell), None), "there");
            // Back to the cell; its surface may speak before the other's does.
            s.touch_cell("H1", cell, Enter, 420.0);
            s.readout_hand(Hand::Over(false));
            at(&mut s, 6000);
            assert_eq!(shown(&s), Some(cell));
            s.touch_cell("H1", cell, Leave, 420.0);
            at(&mut s, 6180);
            assert_eq!(shown(&s), None);
        }
        let mut s = bar();
        s.touch_cell("H1", CPU, Enter, 0.0);
        s.touch_cell("H1", CPU, Leave, 0.0);
        assert_eq!(shown(&s), None, "nothing to press, nothing to wait for");
    }

    #[test]
    fn another_cell_swaps_and_the_first_one_leaving_late_changes_nothing() {
        use Touch::*;
        let mut s = bar();
        s.touch_cell("H1", Cell::Music, Enter, 420.0);
        s.touch_cell("H1", CPU, Enter, 540.0);
        s.touch_cell("H1", Cell::Music, Leave, 420.0);
        at(&mut s, 1000);
        assert_eq!(shown(&s), Some(CPU));
        s.tray_hand("H1", TrayHand::Enter("x".into()));
        assert_eq!(shown(&s), None, "a name of the tray is one too");
    }

    #[test]
    fn a_pinned_one_has_the_keyboard_and_a_click_elsewhere_closes_it() {
        use Touch::*;
        for cell in [CPU, Cell::Music, Cell::Weather] {
            let pinned = |s: &State| s.view_model().readout.is_some_and(|r| r.pinned);
            let mut s = bar();
            s.touch_cell("H1", cell, Enter, 420.0);
            assert!(!pinned(&s) && s.view_model().away.is_empty());
            s.touch_cell("H1", cell, Press, 420.0);
            s.touch_cell("H1", cell, Leave, 420.0);
            at(&mut s, 5000);
            assert!(pinned(&s) && s.view_model().away.contains("H1"));
            s.tray_hand("H1", TrayHand::Close);
            assert_eq!((shown(&s), s.view_model().away.len()), (None, 0));
            s.touch_cell("H1", cell, Press, 420.0);
            s.open_run(&[crate::hypr::Monitor { name: "H1".into(), focused: true, ..Default::default() }], &[]);
            assert_eq!(shown(&s), None, "whoever takes the keyboard");
            s.touch_cell("H1", cell, Press, 420.0);
            assert!(!s.run.as_ref().unwrap().open);
        }
    }

    #[test]
    fn it_stays_where_it_opened() {
        let mut s = bar();
        s.touch_cell("H1", Cell::Music, Touch::Enter, 420.0);
        s.touch_cell("H1", Cell::Music, Touch::Press, 300.0);
        assert_eq!(s.view_model().readout.unwrap().x, 420.0);
    }

    #[test]
    fn a_hand_that_slides_may_leave_it() {
        let mut s = bar();
        s.touch_cell("H1", Cell::Music, Touch::Enter, 0.0);
        s.touch_cell("H1", Cell::Music, Touch::Leave, 0.0);
        s.readout_hand(Hand::Over(true));
        s.readout_hand(Hand::Slide(0.5));
        s.readout_hand(Hand::Over(false));
        at(&mut s, 900);
        s.readout_hand(Hand::Slide(0.6));
        at(&mut s, 1899);
        assert!(shown(&s).is_some());
        at(&mut s, 1900);
        assert!(shown(&s).is_none());
    }

    fn facts(vital: Vital, sample: Sample) -> Vec<(&'static str, String)> {
        open(vital, Some(sample)).facts()
    }

    fn process(name: &str, cpu: Option<f32>) -> Process {
        Process {
            pid: 1,
            start: 0,
            name: name.into(),
            command: "".into(),
            user: "".into(),
            threads: 1,
            memory: 0,
            cpu,
            parent: 0,
            nice: 0,
            state: Runs::Sleeping,
            age: 0,
        }
    }

    fn full() -> Sample {
        let thread = |id, load| Thread { id, load: Some(load), temperature: None };
        let gb = GB as u64;
        Sample {
            machine: Machine {
                cpu: Cpu {
                    temperature: Some(58.4),
                    mhz: Some(3312.0),
                    threads: vec![thread(0, 49.9), thread(1, 50.0), thread(2, 100.0)],
                    ..Cpu::default()
                },
                memory: Some(Memory { total: 32 * gb, available: 20 * gb, cached: 0, free: 0, swap: Some(Swap { total: 8 * gb, used: gb / 5 }) }),
                gpu: Some(Card {
                    name: "RTX 5070".into(),
                    load: None,
                    temperature: Some(52),
                    watts: Some(44.6),
                    vram: Some((gb * 34 / 10, 12 * gb)),
                    core_mhz: None,
                    memory_mhz: None,
                    fan: None,
                    encoder: None,
                    decoder: None,
                    pcie_in: None,
                    pcie_out: None,
                }),
                ..Machine::default()
            },
            processes: vec![process("kitty", Some(1.0)), process("Zen", Some(14.2))],
        }
    }

    fn pairs(facts: &[Fact]) -> Vec<(&str, &str)> {
        facts.iter().map(|(name, value)| (*name, value.as_str())).collect()
    }

    #[test]
    fn the_cpu_says_what_the_design_shows() {
        assert_eq!(
            pairs(&facts(Vital::Cpu, full())),
            [
                ("temperature", "58 °C"),
                ("threads busy", "2 of 3"),
                ("clock", "3.3 GHz"),
                ("busiest", "zen, 14%"),
                ("memory", "12.0 of 32 GB"),
                ("swap", "0.2 of 8 GB"),
            ]
        );
        assert_eq!(open(Vital::Cpu, Some(full())).place(), "all 3 threads");
    }

    #[test]
    fn the_gpu_and_the_temperatures() {
        assert_eq!(pairs(&facts(Vital::Gpu, full())), [("temperature", "52 °C"), ("vram", "3.4 of 12 GB"), ("power", "45 W")]);
        assert_eq!(open(Vital::Gpu, Some(full())).place(), "RTX 5070");
        assert_eq!(pairs(&facts(Vital::Temp, full())), [("cpu", "58 °C"), ("gpu", "52 °C")]);
        assert_eq!(open(Vital::Temp, None).place(), "cpu package");
    }

    #[test]
    fn a_battery_leaves_or_fills() {
        let battery = Battery {
            percent: 36.0,
            charging: false,
            name: Some("bat0".into()),
            status: Some("discharging".into()),
            watts: Some(18.0),
            health: Some(91.2),
            hours: Some(1.25),
        };
        let with = |b: Battery| Sample { machine: Machine { battery: Some(b), ..Machine::default() }, processes: Vec::new() };
        let r = open(Vital::Bat, Some(with(battery.clone())));
        assert_eq!(pairs(&r.facts()), [("time left", "1 h 15 min"), ("draw", "18 W"), ("health", "91%")]);
        assert_eq!(r.place(), "bat0, discharging");
        assert_eq!(pairs(&facts(Vital::Bat, with(Battery { charging: true, ..battery })))[0], ("full in", "1 h 15 min"));
    }

    #[test]
    fn what_the_machine_cannot_tell_has_no_line() {
        for vital in [Vital::Cpu, Vital::Gpu, Vital::Temp, Vital::Bat] {
            assert_eq!(facts(vital, Sample::default()), [], "{vital:?}");
        }
        assert_eq!(open(Vital::Gpu, Some(Sample::default())).place(), "");
        let mut no_swap = full();
        no_swap.machine.memory.as_mut().unwrap().swap = None;
        assert_eq!(facts(Vital::Cpu, no_swap).len(), 5);
    }

    #[test]
    fn the_lines_stand_before_their_values_come() {
        let r = open(Vital::Cpu, None);
        assert_eq!(r.facts().len(), 6);
        assert!(r.facts().iter().all(|(_, value)| value.is_empty()));
        // Loads need a second sample.
        let mut first = full();
        first.machine.cpu.threads.iter_mut().for_each(|t| t.load = None);
        first.processes.iter_mut().for_each(|p| p.cpu = None);
        let f = facts(Vital::Cpu, first);
        assert_eq!((f[1].1.as_str(), f[3].1.as_str(), f.len()), ("", "", 6));
    }

    #[test]
    fn a_heartbeat_starts_written_and_only_with_a_value() {
        let lit = |r: &Pulse| (0..READOUT.cols).any(|c| (0..READOUT.rows).any(|row| r.trace.dot(c, row).lit));
        assert!(lit(&open(Vital::Cpu, None)));
        assert!(!lit(&Pulse::new(&Reading::new(Vital::Gpu, None, false))));
    }
}

//! The readings beside the clock: cpu, gpu, memory, battery, each with a
//! heartbeat (`LOCKINFO` and `sensors()` in `docs/design/lock/source/lock.js`).
//! What the machine cannot say leaves its cell out, or its part of the line.

use crate::system::{Machine, text};
use crate::vitals::fans::Speeds;
use crate::vitals::trace::{Grid, Trace};
use crate::vitals::{Gauge, Level, alarms, level};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The dots of a heartbeat are as fine as those of the bar.
pub fn grid(cols: usize) -> Grid {
    Grid { cols, rows: 21, pitch: 2, speed: 3 }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Reading {
    pub name: &'static str,
    pub gauge: Gauge,
    /// 0 to 100: what the heartbeat follows.
    pub percent: f32,
    /// `27%`, `11.9 GB`. Empty before the first measure.
    pub value: String,
    /// `55 °C, 3.1 GHz`. Empty when the machine says none of it.
    pub line: String,
    pub level: Level,
    /// The whole cell says so, not only the heartbeat.
    pub alarms: bool,
}

fn reading(name: &'static str, gauge: Gauge, percent: Option<f32>, value: String, line: Vec<String>) -> Reading {
    let level = percent.map_or(Level::Normal, |v| level(gauge, v.round()));
    let alarms = percent.is_some_and(|v| alarms(gauge, v));
    Reading { name, gauge, percent: percent.unwrap_or(0.0), value, line: line.join(", "), level, alarms }
}

fn percent(value: Option<f32>) -> String {
    value.map_or(String::new(), |v| format!("{}%", v.round() as i32))
}

/// `[lock] info`: which cells there are, in this order.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Info {
    Cpu,
    Gpu,
    Mem,
    Bat,
    Temp,
}

impl Info {
    pub const DEFAULT: [Info; 4] = [Info::Cpu, Info::Gpu, Info::Mem, Info::Bat];

    pub fn name(self) -> &'static str {
        match self {
            Info::Cpu => "cpu",
            Info::Gpu => "gpu",
            Info::Mem => "mem",
            Info::Bat => "bat",
            Info::Temp => "temp",
        }
    }
}

/// The cells `shown` names, in its order. On a machine without a battery
/// `bat` is `temp`, as in the bar, and none is there twice. `busiest` is the
/// one fact below the temperature.
pub fn readings(m: &Machine, shown: &[Info], busiest: Option<(String, f32)>) -> Vec<Reading> {
    let mut all: Vec<Reading> = Vec::new();
    for info in shown_on(m, shown) {
        all.extend(cell(m, info, busiest.as_ref()));
    }
    all
}

/// The same, before anything is read off: whether `temp` is among them says
/// whether the processes have to be read.
pub fn shown_on(m: &Machine, shown: &[Info]) -> Vec<Info> {
    let mut all = Vec::with_capacity(shown.len());
    for info in shown {
        let info = if *info == Info::Bat && m.battery.is_none() { Info::Temp } else { *info };
        if !all.contains(&info) {
            all.push(info);
        }
    }
    all
}

fn cell(m: &Machine, info: Info, busiest: Option<&(String, f32)>) -> Option<Reading> {
    let degrees = |t: f32| format!("{} °C", t.round() as i32);
    let cpu = &m.cpu;
    let (gauge, value, says, line) = match info {
        Info::Cpu => {
            let line = [cpu.temperature.map(degrees), cpu.mhz.map(|mhz| format!("{:.1} GHz", mhz / 1000.0))];
            (Gauge::Load, cpu.load, percent(cpu.load), line.into_iter().flatten().collect())
        }
        Info::Gpu => {
            let card = m.gpu.as_ref().filter(|card| card.load.is_some())?;
            let line = [card.temperature.map(|t| degrees(t as f32)), card.watts.map(|w| format!("{} W", w.round() as i32))];
            (Gauge::Load, card.load, percent(card.load), line.into_iter().flatten().collect())
        }
        Info::Mem => {
            let memory = m.memory.filter(|memory| memory.total > 0)?;
            let part = memory.used() as f32 / memory.total as f32 * 100.0;
            (Gauge::Load, Some(part), text::memory(memory.used() as f64), vec![format!("of {}", text::storage(memory.total as f64))])
        }
        Info::Bat => {
            let battery = m.battery.as_ref()?;
            let line = match battery.hours {
                Some(hours) if !battery.charging => Some(format!("{} left", text::duration((hours * 3600.0) as u64))),
                _ => battery.status.clone(),
            };
            (Gauge::Battery, Some(battery.percent), percent(Some(battery.percent)), line.into_iter().collect())
        }
        // Its load is its degrees, as in the bar.
        Info::Temp => {
            let t = cpu.temperature?;
            (Gauge::Load, Some(t), degrees(t), busiest.map(|(name, load)| format!("{name} uses {load:.0}%")).into_iter().collect())
        }
    };
    Some(reading(info.name(), gauge, value, says, line))
}

/// The readings and their heartbeats, one set for every width a surface asks for.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Vitals {
    readings: Vec<Reading>,
    /// By the number of columns.
    traces: BTreeMap<usize, Vec<Trace>>,
    /// The lines below them.
    pub fans: Speeds,
}

impl Vitals {
    pub fn readings(&self) -> &[Reading] {
        &self.readings
    }

    /// What was measured now. Another list of cells starts its beats anew.
    pub fn set(&mut self, readings: Vec<Reading>) {
        if !self.readings.iter().map(|r| r.name).eq(readings.iter().map(|r| r.name)) {
            self.traces.clear();
        }
        self.readings = readings;
    }

    /// The widths the surfaces show: a heartbeat for each, and for no other.
    pub fn want(&mut self, widths: impl IntoIterator<Item = usize>) {
        let widths: Vec<usize> = widths.into_iter().collect();
        self.traces.retain(|cols, _| widths.contains(cols));
        for cols in widths {
            let primed = |(i, r): (u32, &Reading)| Trace::primed(grid(cols), r.gauge, r.percent).from_beat(1000 * i);
            self.traces.entry(cols).or_insert_with(|| (0..).zip(&self.readings).map(primed).collect());
        }
    }

    /// Every pen moves on.
    pub fn step(&mut self) {
        for traces in self.traces.values_mut() {
            for (trace, r) in traces.iter_mut().zip(&self.readings) {
                trace.step(r.gauge, r.percent);
            }
        }
    }

    /// The heartbeat of cell `i`, so many columns wide.
    pub fn trace(&self, cols: usize, i: usize) -> Option<&Trace> {
        self.traces.get(&cols)?.get(i)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::{Card, Cpu, Memory};
    use crate::vitals::sysfs::Battery;

    const GB: u64 = 1 << 30;

    fn machine() -> Machine {
        Machine {
            cpu: Cpu { load: Some(27.4), temperature: Some(55.2), mhz: Some(3100.0), ..Cpu::default() },
            gpu: Some(Card { load: Some(26.0), temperature: Some(50), watts: Some(41.3), ..Card::default() }),
            memory: Some(Memory { total: 32 * GB, available: 32 * GB - 119 * GB / 10, cached: 0, free: 0, swap: None }),
            battery: Some(Battery { percent: 36.0, charging: false, name: None, status: Some("discharging".into()), watts: None, hours: Some(1.25), health: None }),
            ..Machine::default()
        }
    }

    fn told(r: &Reading) -> (&str, &str, &str) {
        (r.name, r.value.as_str(), r.line.as_str())
    }

    #[test]
    fn the_four_cells_say_what_the_design_says() {
        let all = readings(&machine(), &Info::DEFAULT, None);
        let told: Vec<_> = all.iter().map(told).collect();
        assert_eq!(told, [("cpu", "27%", "55 °C, 3.1 GHz"), ("gpu", "26%", "50 °C, 41 W"), ("mem", "11.9 GB", "of 32 GB"), ("bat", "36%", "1 h 15 min left")]);
        assert!((all[2].percent - 37.2).abs() < 0.1);
        assert_eq!((all[0].gauge, all[3].gauge), (Gauge::Load, Gauge::Battery));
    }

    #[test]
    fn what_the_machine_cannot_say_is_left_out() {
        let mut m = machine();
        m.battery = None;
        m.gpu.as_mut().unwrap().watts = None;
        m.cpu.temperature = None;
        let told: Vec<_> = readings(&m, &Info::DEFAULT, None).iter().map(|r| (r.name, r.line.clone())).collect();
        // Nothing measures a temperature either, so nothing takes the battery's place.
        assert_eq!(told, [("cpu", "3.1 GHz".to_string()), ("gpu", "50 °C".into()), ("mem", "of 32 GB".into())]);
        // No card, no memory, and a cpu before its second sample.
        let bare = Machine::default();
        let all = readings(&bare, &Info::DEFAULT, None);
        assert_eq!(all.iter().map(told_).collect::<Vec<_>>(), [("cpu", "", "")]);
        fn told_(r: &Reading) -> (&str, &str, &str) {
            (r.name, r.value.as_str(), r.line.as_str())
        }
        let mut m = machine();
        m.battery.as_mut().unwrap().charging = true;
        assert_eq!(readings(&m, &Info::DEFAULT, None)[3].line, "discharging", "a battery that charges says its state, not what is left");
    }

    #[test]
    fn without_a_battery_temp_takes_its_place() {
        let mut m = machine();
        m.battery = None;
        let busiest = Some(("zen".to_string(), 14.3));
        let all = readings(&m, &Info::DEFAULT, busiest.clone());
        assert_eq!(all.iter().map(|r| r.name).collect::<Vec<_>>(), ["cpu", "gpu", "mem", "temp"]);
        assert_eq!((told(&all[3]), all[3].percent, all[3].gauge), (("temp", "55 °C", "zen uses 14%"), 55.2, Gauge::Load));
        // Before the second sample nobody knows who is busy.
        assert_eq!(readings(&m, &Info::DEFAULT, None)[3].line, "");
        // It is not there twice, and it can be named beside a battery.
        let both = [Info::Temp, Info::Bat, Info::Cpu];
        assert_eq!(readings(&m, &both, None).iter().map(|r| r.name).collect::<Vec<_>>(), ["temp", "cpu"]);
        assert_eq!(readings(&machine(), &both, None).iter().map(|r| r.name).collect::<Vec<_>>(), ["temp", "bat", "cpu"]);
        assert!(readings(&machine(), &[], None).is_empty());
    }

    #[test]
    fn a_cell_under_load_changes_its_level() {
        let mut m = machine();
        m.cpu.load = Some(89.6);
        m.battery.as_mut().unwrap().percent = 30.0;
        let all = readings(&m, &Info::DEFAULT, None);
        assert_eq!((all[0].level, all[1].level, all[3].level), (Level::Critical, Level::Normal, Level::Heavy));
        assert!(all.iter().all(|r| !r.alarms));
        m.cpu.load = Some(95.0);
        m.battery.as_mut().unwrap().percent = 5.0;
        let all = readings(&m, &Info::DEFAULT, None);
        assert_eq!(all.iter().map(|r| r.alarms).collect::<Vec<_>>(), [true, false, false, true]);
    }

    #[test]
    fn a_heartbeat_runs_for_each_width_that_is_shown_and_no_other() {
        let mut v = Vitals::default();
        v.set(readings(&machine(), &Info::DEFAULT, None));
        assert!(v.trace(35, 0).is_none());
        v.want([35, 48]);
        let pen = v.trace(35, 3).unwrap().pen();
        assert_eq!((v.trace(35, 0).unwrap().cols(), v.trace(48, 0).unwrap().cols(), v.trace(35, 0).unwrap().rows()), (35, 48, 21));
        v.want([35]);
        v.step();
        assert!(v.trace(48, 0).is_none());
        assert_eq!(v.trace(35, 3).unwrap().pen(), (pen + 3) % 35);
        // The same cells with other values: the pens go on.
        v.set(readings(&machine(), &Info::DEFAULT, None));
        assert!(v.trace(35, 0).is_some());
        let mut m = machine();
        m.battery = None;
        v.set(readings(&m, &Info::DEFAULT, None));
        assert!(v.trace(35, 0).is_none(), "three cells are other cells");
    }
}

//! The readings beside the clock: cpu, gpu, memory, battery, each with a
//! heartbeat (`LOCKINFO` and `sensors()` in `docs/design/lock/source/lock.js`).
//! What the machine cannot say leaves its cell out, or its part of the line.

use crate::system::{Machine, text};
use crate::vitals::trace::{Grid, Trace};
use crate::vitals::{Gauge, Level, level};
use std::collections::BTreeMap;

/// A heartbeat is seven dots high.
const ROWS: usize = 7;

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
}

fn reading(name: &'static str, gauge: Gauge, percent: Option<f32>, value: String, line: Vec<String>) -> Reading {
    let level = percent.map_or(Level::Normal, |v| level(gauge, v.round()));
    Reading { name, gauge, percent: percent.unwrap_or(0.0), value, line: line.join(", "), level }
}

fn percent(value: Option<f32>) -> String {
    value.map_or(String::new(), |v| format!("{}%", v.round() as i32))
}

/// The cells, in the design's order.
pub fn readings(m: &Machine) -> Vec<Reading> {
    let mut all = Vec::new();
    let degrees = |t: f32| format!("{} °C", t.round() as i32);
    let cpu = &m.cpu;
    let line = [cpu.temperature.map(degrees), cpu.mhz.map(|mhz| format!("{:.1} GHz", mhz / 1000.0))];
    all.push(reading("cpu", Gauge::Load, cpu.load, percent(cpu.load), line.into_iter().flatten().collect()));
    if let Some(card) = m.gpu.as_ref().filter(|card| card.load.is_some()) {
        let line = [card.temperature.map(|t| degrees(t as f32)), card.watts.map(|w| format!("{} W", w.round() as i32))];
        all.push(reading("gpu", Gauge::Load, card.load, percent(card.load), line.into_iter().flatten().collect()));
    }
    if let Some(memory) = m.memory.filter(|memory| memory.total > 0) {
        let part = memory.used() as f32 / memory.total as f32 * 100.0;
        let line = format!("of {}", text::memory(memory.total as f64));
        all.push(reading("mem", Gauge::Load, Some(part), text::memory(memory.used() as f64), vec![line]));
    }
    if let Some(battery) = &m.battery {
        let line = match battery.hours {
            Some(hours) if !battery.charging => Some(format!("{} left", text::duration((hours * 3600.0) as u64))),
            _ => battery.status.clone(),
        };
        all.push(reading("bat", Gauge::Battery, Some(battery.percent), percent(Some(battery.percent)), line.into_iter().collect()));
    }
    all
}

/// The readings and their heartbeats, one set for every width a surface asks for.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Vitals {
    readings: Vec<Reading>,
    /// By the number of columns.
    traces: BTreeMap<usize, Vec<Trace>>,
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
            let primed = |r: &Reading| Trace::primed(Grid { cols, rows: ROWS, pitch: 6 }, r.gauge, r.percent);
            self.traces.entry(cols).or_insert_with(|| self.readings.iter().map(primed).collect());
        }
    }

    /// Every pen moves one column.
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
        let all = readings(&machine());
        let told: Vec<_> = all.iter().map(told).collect();
        assert_eq!(told, [("cpu", "27%", "55 °C, 3.1 GHz"), ("gpu", "26%", "50 °C, 41 W"), ("mem", "11.9 GB", "of 32.0 GB"), ("bat", "36%", "1 h 15 min left")]);
        assert!((all[2].percent - 37.2).abs() < 0.1);
        assert_eq!((all[0].gauge, all[3].gauge), (Gauge::Load, Gauge::Battery));
    }

    #[test]
    fn what_the_machine_cannot_say_is_left_out() {
        let mut m = machine();
        m.battery = None;
        m.gpu.as_mut().unwrap().watts = None;
        m.cpu.temperature = None;
        let told: Vec<_> = readings(&m).iter().map(|r| (r.name, r.line.clone())).collect();
        assert_eq!(told, [("cpu", "3.1 GHz".to_string()), ("gpu", "50 °C".into()), ("mem", "of 32.0 GB".into())]);
        // No card, no memory, and a cpu before its second sample.
        let bare = Machine::default();
        let all = readings(&bare);
        assert_eq!(all.iter().map(told_).collect::<Vec<_>>(), [("cpu", "", "")]);
        fn told_(r: &Reading) -> (&str, &str, &str) {
            (r.name, r.value.as_str(), r.line.as_str())
        }
        let mut m = machine();
        m.battery.as_mut().unwrap().charging = true;
        assert_eq!(readings(&m)[3].line, "discharging", "a battery that charges says its state, not what is left");
    }

    #[test]
    fn a_cell_under_load_changes_its_level() {
        let mut m = machine();
        m.cpu.load = Some(89.6);
        m.battery.as_mut().unwrap().percent = 30.0;
        let all = readings(&m);
        assert_eq!((all[0].level, all[1].level, all[3].level), (Level::Critical, Level::Normal, Level::Heavy));
    }

    #[test]
    fn a_heartbeat_runs_for_each_width_that_is_shown_and_no_other() {
        let mut v = Vitals::default();
        v.set(readings(&machine()));
        assert!(v.trace(35, 0).is_none());
        v.want([35, 48]);
        let pen = v.trace(35, 3).unwrap().pen();
        assert_eq!((v.trace(35, 0).unwrap().cols(), v.trace(48, 0).unwrap().cols(), v.trace(35, 0).unwrap().rows()), (35, 48, 7));
        v.want([35]);
        v.step();
        assert!(v.trace(48, 0).is_none());
        assert_eq!(v.trace(35, 3).unwrap().pen(), (pen + 1) % 35);
        // The same cells with other values: the pens go on.
        v.set(readings(&machine()));
        assert!(v.trace(35, 0).is_some());
        let mut m = machine();
        m.battery = None;
        v.set(readings(&m));
        assert!(v.trace(35, 0).is_none(), "three cells are other cells");
    }
}

//! The vitals of the bar: cpu, gpu, temp and bat. Parsers and levels are pure;
//! `Sampler` is the thin IO over them. Nothing here keeps time: the shell
//! calls `Sampler::sample` once per second while the bar is mapped.
//!
//! Numbers follow `docs/design/specs/vitals.md`; where the spec is silent,
//! `docs/design/reference/src/2-dots-vitals.js` and `5-panels-run-bar.js`.

pub mod breath;
pub mod cpu;
pub(crate) mod drm;
pub mod fans;
pub(crate) mod gpu;
pub mod sysfs;
pub mod trace;

use cpu::CpuTimes;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// One cell of the row. The config spells them in lowercase.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Vital {
    Cpu,
    Gpu,
    Temp,
    Bat,
}

/// `[bar] vitals` when the config does not say.
pub const DEFAULT_SHOWN: [Vital; 3] = [Vital::Cpu, Vital::Gpu, Vital::Bat];

/// What a value means: for a load high is bad, for a battery low is bad.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Gauge {
    Load,
    Battery,
}

/// Green, yellow or red. The view picks the inks.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Level {
    Normal,
    Heavy,
    Critical,
}

impl Vital {
    /// The name written in the cell.
    pub fn name(self) -> &'static str {
        match self {
            Vital::Cpu => "cpu",
            Vital::Gpu => "gpu",
            Vital::Temp => "temp",
            Vital::Bat => "bat",
        }
    }

    /// Temp is a load, as in the prototype (`VDEF.temp.m`).
    pub fn gauge(self) -> Gauge {
        match self {
            Vital::Bat => Gauge::Battery,
            _ => Gauge::Load,
        }
    }
}

/// From this much stress on a value is heavy. As `levelOf` in
/// 2-dots-vitals.js: a load of exactly 70 is, a battery of exactly 30 is.
pub const HEAVY: f32 = 70.0;
/// From here on the cell itself is red.
const ALARM: f32 = 95.0;

/// From this much stress on it is critical.
pub fn critical(gauge: Gauge) -> f32 {
    match gauge {
        Gauge::Load => 90.0,
        Gauge::Battery => 85.0,
    }
}

/// How bad a value is, 0 to 100: a load as it is, of a battery what is missing.
pub fn stress(gauge: Gauge, value: f32) -> f32 {
    // Not `clamp`: `max` drops a NaN, `clamp` would pass it on.
    #[allow(clippy::manual_clamp)]
    let value = value.max(0.0).min(100.0);
    match gauge {
        Gauge::Load => value,
        Gauge::Battery => 100.0 - value,
    }
}

/// The level of a value in percent (degrees Celsius for temp).
pub fn level(gauge: Gauge, value: f32) -> Level {
    match stress(gauge, value) {
        v if v >= critical(gauge) => Level::Critical,
        v if v >= HEAVY => Level::Heavy,
        _ => Level::Normal,
    }
}

/// So far gone that the cell itself changes, not only its heartbeat.
pub fn alarms(gauge: Gauge, value: f32) -> bool {
    stress(gauge, value.round()) >= ALARM
}

/// The cells to show, in order. On a machine without a battery temp takes the
/// place of bat.
pub fn shown(configured: &[Vital], has_battery: bool) -> Vec<Vital> {
    let mut out = Vec::with_capacity(configured.len());
    for &v in configured {
        let v = if v == Vital::Bat && !has_battery { Vital::Temp } else { v };
        if !out.contains(&v) {
            out.push(v);
        }
    }
    out
}

/// One cell at one moment.
#[derive(Clone, PartialEq, Debug)]
pub struct Reading {
    pub vital: Vital,
    /// Percent for cpu, gpu and bat, degrees Celsius for temp. `None` when the
    /// machine has no source for it, or for cpu before its second sample.
    pub value: Option<f32>,
    /// `Normal` while there is no value.
    pub level: Level,
    /// Only a battery can charge.
    pub charging: bool,
}

impl Reading {
    pub fn new(vital: Vital, value: Option<f32>, charging: bool) -> Reading {
        // Rounded first, so a cell that reads `90%` is red. The prototype
        // compares the unrounded value and can show `90%` in the heavy inks.
        let level = value.map_or(Level::Normal, |v| level(vital.gauge(), v.round()));
        Reading { vital, value, level, charging }
    }

    /// So bad that the cell is red and not only its heartbeat: 95 and
    /// more, for a battery 5 and less that does not charge.
    pub fn alarms(&self) -> bool {
        !self.charging && self.value.is_some_and(|v| alarms(self.vital.gauge(), v))
    }

    /// The number in the cell: `34%`, `58°`. Empty without a value.
    pub fn text(&self) -> String {
        let unit = if self.vital == Vital::Temp { "°" } else { "%" };
        // As an integer: a float just under zero would print `-0`.
        self.value.map_or(String::new(), |v| format!("{}{unit}", v.round() as i32))
    }
}

/// Reads the shown vitals, once per call. It keeps the cpu counters of the
/// previous call, the two sysfs files it found when it was made, and NVML
/// once gpu was read. Make a new one when `[bar] vitals` changes.
#[derive(Debug)]
pub struct Sampler {
    shown: Vec<Vital>,
    stat: PathBuf,
    cpu: Option<CpuTimes>,
    temp: Option<PathBuf>,
    battery: Option<PathBuf>,
    gpu: gpu::Gpu,
}

impl Sampler {
    /// Looks once for a battery and, if temp is shown, for the cpu's sensor.
    /// Nothing else is read until `sample`.
    pub fn new(configured: &[Vital]) -> Sampler {
        Sampler::at(configured, Path::new("/"), crate::battery::find())
    }

    /// `root` stands for `/`, so tests can hand it a directory of their own.
    fn at(configured: &[Vital], root: &Path, battery: Option<PathBuf>) -> Sampler {
        let shown = shown(configured, battery.is_some());
        let temp = if shown.contains(&Vital::Temp) { sysfs::find_cpu_temp(&root.join(sysfs::HWMON)) } else { None };
        Sampler { shown, stat: root.join("proc/stat"), cpu: None, temp, battery, gpu: gpu::Gpu::default() }
    }

    /// The cells, in order: the configured ones, with temp for bat on a
    /// machine without a battery.
    pub fn shown(&self) -> &[Vital] {
        &self.shown
    }

    /// One reading per shown cell, in the same order. Blocking: a few small
    /// files, and the first gpu reading loads NVML. Cpu load is since the
    /// previous call, so the first call has none.
    pub fn sample(&mut self) -> Vec<Reading> {
        let mut readings = Vec::with_capacity(self.shown.len());
        for &vital in &self.shown {
            let (value, charging) = match vital {
                Vital::Cpu => {
                    let now = fs::read_to_string(&self.stat).ok().and_then(|stat| CpuTimes::parse(&stat));
                    let load = now.zip(self.cpu).and_then(|(now, earlier)| now.load_since(&earlier));
                    self.cpu = now;
                    (load, false)
                }
                Vital::Gpu => (self.gpu.load(), false),
                Vital::Temp => (self.temp.as_deref().and_then(sysfs::read_temp), false),
                Vital::Bat => {
                    let battery = self.battery.as_deref().and_then(sysfs::read_battery);
                    (battery.as_ref().map(|b| b.percent), battery.is_some_and(|b| b.charging))
                }
            };
            readings.push(Reading::new(vital, value, charging));
        }
        readings
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Vital::*;

    /// A directory that stands for `/`, removed when dropped.
    struct Root(PathBuf);

    impl Root {
        fn battery(&self) -> Option<PathBuf> {
            sysfs::find_battery(&self.0.join(sysfs::POWER_SUPPLY))
        }

        fn new(test: &str) -> Root {
            let dir = std::env::temp_dir().join(format!("hyprshell-vitals-{}-{test}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            Root(dir)
        }

        fn write(&self, file: &str, content: &str) {
            let path = self.0.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }
    }

    impl Drop for Root {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    // The two reads of this machine from `cpu.rs`: 13 busy ticks of 2380.
    const STAT_A: &str = "cpu  1285037 143883 400478 57804410 35592 142030 19283 0 0 0\n";
    const STAT_B: &str = "cpu  1285045 143883 400480 57806777 35592 142033 19283 0 0 0\n";

    #[test]
    fn cpu_has_no_load_on_the_first_sample_and_one_on_the_second() {
        let root = Root::new("cpu");
        root.write("proc/stat", STAT_A);
        let mut sampler = Sampler::at(&[Cpu], &root.0, root.battery());
        assert_eq!(sampler.sample(), [Reading::new(Cpu, None, false)]);
        root.write("proc/stat", STAT_B);
        let second = sampler.sample();
        assert_eq!(second[0].text(), "1%");
        assert!((second[0].value.unwrap() - 0.546).abs() < 0.001);
        // No time passed since: no load, not a stale one.
        assert_eq!(sampler.sample(), [Reading::new(Cpu, None, false)]);
    }

    #[test]
    fn a_laptop_shows_its_battery_and_whether_it_charges() {
        let root = Root::new("laptop");
        root.write("sys/class/power_supply/AC/uevent", "POWER_SUPPLY_NAME=AC\nPOWER_SUPPLY_TYPE=Mains\n");
        let bat = "sys/class/power_supply/BAT0/uevent";
        root.write(bat, "POWER_SUPPLY_TYPE=Battery\nPOWER_SUPPLY_STATUS=Discharging\nPOWER_SUPPLY_CAPACITY=12\n");
        let mut sampler = Sampler::at(&[Bat], &root.0, root.battery());
        assert_eq!(sampler.shown(), [Bat]);
        assert_eq!(
            sampler.sample(),
            [Reading { vital: Bat, value: Some(12.0), level: Level::Critical, charging: false }]
        );
        root.write(bat, "POWER_SUPPLY_TYPE=Battery\nPOWER_SUPPLY_STATUS=Charging\nPOWER_SUPPLY_CAPACITY=13\n");
        assert_eq!(
            sampler.sample(),
            [Reading { vital: Bat, value: Some(13.0), level: Level::Critical, charging: true }]
        );
    }

    #[test]
    fn a_desktop_shows_the_cpu_temperature_instead() {
        let root = Root::new("desktop");
        // The layout of this machine, cut to two chips.
        root.write("sys/class/hwmon/hwmon0/name", "nvme\n");
        root.write("sys/class/hwmon/hwmon0/temp1_input", "37850\n");
        root.write("sys/class/hwmon/hwmon0/temp1_label", "Composite\n");
        root.write("sys/class/hwmon/hwmon2/name", "k10temp\n");
        root.write("sys/class/hwmon/hwmon2/temp1_input", "42125\n");
        root.write("sys/class/hwmon/hwmon2/temp1_label", "Tctl\n");
        root.write("sys/class/hwmon/hwmon2/temp3_input", "29750\n");
        root.write("sys/class/hwmon/hwmon2/temp3_label", "Tccd1\n");
        let mut sampler = Sampler::at(&[Bat], &root.0, root.battery());
        assert_eq!(sampler.shown(), [Temp]);
        assert_eq!(sampler.sample(), [Reading::new(Temp, Some(42.125), false)]);
    }

    #[test]
    fn a_machine_with_nothing_gives_empty_cells() {
        let root = Root::new("bare");
        let mut sampler = Sampler::at(&[Cpu, Temp, Bat], &root.0, root.battery());
        assert_eq!(sampler.shown(), [Cpu, Temp]);
        assert_eq!(sampler.sample(), [Reading::new(Cpu, None, false), Reading::new(Temp, None, false)]);
    }

    #[test]
    fn a_sensor_that_goes_away_reads_as_none() {
        let root = Root::new("gone");
        root.write("sys/class/hwmon/hwmon0/name", "k10temp\n");
        root.write("sys/class/hwmon/hwmon0/temp1_input", "42125\n");
        root.write("sys/class/hwmon/hwmon0/temp1_label", "Tctl\n");
        let mut sampler = Sampler::at(&[Temp], &root.0, root.battery());
        fs::remove_dir_all(root.0.join("sys")).unwrap();
        assert_eq!(sampler.sample(), [Reading::new(Temp, None, false)]);
    }

    #[test]
    fn the_sampler_can_move_to_another_thread() {
        fn assert_send<T: Send>() {}
        assert_send::<Sampler>();
    }

    /// Everything the sampler reads, on the real machine. Alone in its
    /// process, because it looks at which libraries the process has loaded.
    #[test]
    #[ignore = "reads this machine: cargo test -p hyprshell-core -- --ignored --nocapture live_machine"]
    fn live_machine() {
        let nvml_loaded = || fs::read_to_string("/proc/self/maps").unwrap().contains("libnvidia-ml");
        let second = std::time::Duration::from_secs(1);

        let mut sampler = Sampler::new(&[Cpu, Temp, Bat]);
        println!("without gpu, shown: {:?}", sampler.shown());
        println!("first:  {:?}", sampler.sample());
        std::thread::sleep(second);
        println!("second: {:?}", sampler.sample());
        assert!(!nvml_loaded(), "nvml is loaded although gpu is not shown");

        let mut sampler = Sampler::new(&DEFAULT_SHOWN);
        println!("default, shown: {:?}", sampler.shown());
        println!("threads before nvml: {}", fs::read_dir("/proc/self/task").unwrap().count());
        assert!(!nvml_loaded(), "nvml is loaded before the first sample");
        let start = std::time::Instant::now();
        let first = sampler.sample();
        println!("first, {:?}: {first:?}", start.elapsed());
        std::thread::sleep(second);
        let start = std::time::Instant::now();
        let readings = sampler.sample();
        println!("second, {:?}: {readings:?}", start.elapsed());
        let cells: Vec<String> = readings.iter().map(|r| format!("{} {}", r.vital.name(), r.text())).collect();
        println!("cells: {cells:?}");
        println!("nvml loaded: {}", nvml_loaded());
        println!("threads in this process: {}", fs::read_dir("/proc/self/task").unwrap().count());
    }

    #[test]
    fn load_is_heavy_from_70_and_critical_from_90() {
        assert_eq!(level(Gauge::Load, 0.0), Level::Normal);
        assert_eq!(level(Gauge::Load, 69.0), Level::Normal);
        assert_eq!(level(Gauge::Load, 70.0), Level::Heavy);
        assert_eq!(level(Gauge::Load, 89.0), Level::Heavy);
        assert_eq!(level(Gauge::Load, 90.0), Level::Critical);
        assert_eq!(level(Gauge::Load, 100.0), Level::Critical);
    }

    #[test]
    fn battery_is_heavy_from_30_down_and_critical_from_15_down() {
        assert_eq!(level(Gauge::Battery, 100.0), Level::Normal);
        assert_eq!(level(Gauge::Battery, 31.0), Level::Normal);
        assert_eq!(level(Gauge::Battery, 30.0), Level::Heavy);
        assert_eq!(level(Gauge::Battery, 16.0), Level::Heavy);
        assert_eq!(level(Gauge::Battery, 15.0), Level::Critical);
        assert_eq!(level(Gauge::Battery, 0.0), Level::Critical);
    }

    #[test]
    fn the_level_is_decided_by_the_number_the_cell_shows() {
        // 89.6 reads `90%`, so it is red.
        let r = Reading::new(Cpu, Some(89.6), false);
        assert_eq!((r.text().as_str(), r.level), ("90%", Level::Critical));
        let r = Reading::new(Cpu, Some(89.4), false);
        assert_eq!((r.text().as_str(), r.level), ("89%", Level::Heavy));
        let r = Reading::new(Bat, Some(30.4), false);
        assert_eq!((r.text().as_str(), r.level), ("30%", Level::Heavy));
    }

    #[test]
    fn temp_reads_in_degrees_and_is_a_load() {
        let r = Reading::new(Temp, Some(42.125), false);
        assert_eq!((r.text().as_str(), r.level), ("42°", Level::Normal));
        assert_eq!(Reading::new(Temp, Some(91.0), false).level, Level::Critical);
        // Just under zero is `0°`, not `-0°`.
        assert_eq!(Reading::new(Temp, Some(-0.4), false).text(), "0°");
        assert_eq!(Temp.gauge(), Gauge::Load);
        assert_eq!(Bat.gauge(), Gauge::Battery);
    }

    #[test]
    fn a_missing_value_is_empty_and_normal() {
        let r = Reading::new(Gpu, None, false);
        assert_eq!((r.text().as_str(), r.level, r.value), ("", Level::Normal, None));
        // A battery at 0 % is critical; a missing battery is not.
        assert_eq!(Reading::new(Bat, None, false).level, Level::Normal);
    }

    #[test]
    fn names_are_what_the_config_spells() {
        for v in [Cpu, Gpu, Temp, Bat] {
            let parsed: Vital = serde_json::from_str(&format!("\"{}\"", v.name())).unwrap();
            assert_eq!(parsed, v);
        }
        assert_eq!(Bat.name(), "bat");
    }

    #[test]
    fn without_a_battery_temp_takes_the_place_of_bat() {
        assert_eq!(shown(&DEFAULT_SHOWN, true), [Cpu, Gpu, Bat]);
        assert_eq!(shown(&DEFAULT_SHOWN, false), [Cpu, Gpu, Temp]);
        assert_eq!(shown(&[Bat, Cpu], false), [Temp, Cpu]);
        // Never the same cell twice.
        assert_eq!(shown(&[Temp, Cpu, Bat], false), [Temp, Cpu]);
        assert_eq!(shown(&[Cpu, Temp, Bat], true), [Cpu, Temp, Bat]);
        assert_eq!(shown(&[], false), []);
    }

    #[test]
    fn only_the_last_five_percent_fill_the_cell() {
        let alarms = |vital, value| Reading::new(vital, value, false).alarms();
        assert!(!Reading::new(Vital::Bat, Some(3.0), true).alarms(), "the charger is there");
        assert!(!alarms(Cpu, Some(94.4)) && alarms(Cpu, Some(94.5)) && alarms(Temp, Some(101.0)));
        assert!(!alarms(Bat, Some(6.0)) && alarms(Bat, Some(5.0)) && !alarms(Bat, None));
    }
}

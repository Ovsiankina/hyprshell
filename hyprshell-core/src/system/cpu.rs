//! The cpu: load and temperature of every thread, clock, watts and load
//! average.

use crate::vitals::cpu::CpuTimes;
use crate::vitals::sysfs::{self, Sensor};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, PartialEq, Debug)]
pub struct Thread {
    pub id: usize,
    /// Percent. `None` on the first sample.
    pub load: Option<f32>,
    /// Degrees Celsius of the sensor nearest to it: its core on Intel, its
    /// die on AMD. `None` when there is no such sensor.
    pub temperature: Option<f32>,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Cpu {
    /// Percent of the whole machine. `None` on the first sample.
    pub load: Option<f32>,
    pub threads: Vec<Thread>,
    /// The mean of all threads.
    pub mhz: Option<f32>,
    /// Of the package, in degrees Celsius.
    pub temperature: Option<f32>,
    /// Of the package. `None` where only root may read it, which is the
    /// kernel's default.
    pub watts: Option<f32>,
    /// Over 1, 5 and 15 minutes.
    pub load_average: Option<[f32; 3]>,
}

/// Where a thread is on the chip.
#[derive(Clone, Copy, Debug)]
struct Place {
    core: Option<u32>,
    /// The third-level cache it uses.
    cache: Option<u32>,
}

/// Which sensor is nearest to each thread.
// shortcut: one socket. Two packages both have a `Core 0`; compare the
// package too when someone has such a machine.
fn thread_sensors(sensors: &[Sensor], places: &[Place]) -> Vec<Option<usize>> {
    let labelled = |label: &str| sensors.iter().position(|s| s.chip == "coretemp" && s.label == label);
    let number = |i: &usize| sensors[*i].label.strip_prefix("Tccd").and_then(|n| n.parse::<u32>().ok());
    let mut dies: Vec<usize> = (0..sensors.len()).filter(|i| number(i).is_some()).collect();
    dies.sort_by_key(number);
    let mut caches: Vec<u32> = places.iter().filter_map(|p| p.cache).collect();
    caches.sort_unstable();
    caches.dedup();
    // The kernel does not say which die a sensor is on. Both count upwards,
    // so they pair up when every die has the same number of caches.
    let per_die = if dies.is_empty() || !caches.len().is_multiple_of(dies.len()) { 0 } else { caches.len() / dies.len() };
    let place = |p: &Place| {
        let core = p.core.and_then(|core| labelled(&format!("Core {core}")));
        core.or_else(|| {
            let cache = caches.binary_search(&p.cache?).ok()?;
            dies.get(cache.checked_div(per_die)?).copied()
        })
    };
    places.iter().map(place).collect()
}

/// Microjoules since `before`. The counter starts again at `max`.
fn energy_since(now: u64, before: u64, max: u64) -> u64 {
    now.checked_sub(before).unwrap_or_else(|| (max + now).saturating_sub(before))
}

fn parse_load_average(text: &str) -> Option<[f32; 3]> {
    let mut fields = text.split_whitespace().map_while(|f| f.parse().ok());
    Some([fields.next()?, fields.next()?, fields.next()?])
}

fn read_number<T: std::str::FromStr>(path: impl AsRef<Path>) -> Option<T> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}

/// One package of `/sys/class/powercap`.
#[derive(Debug)]
struct Zone {
    energy: PathBuf,
    max: u64,
    before: u64,
}

fn find_zones(powercap: &Path) -> Vec<Zone> {
    let zone = |dir: PathBuf| {
        if !fs::read_to_string(dir.join("name")).ok()?.starts_with("package") {
            return None;
        }
        let energy = dir.join("energy_uj");
        Some(Zone { before: read_number(&energy)?, max: read_number(dir.join("max_energy_range_uj"))?, energy })
    };
    fs::read_dir(powercap).into_iter().flatten().flatten().filter_map(|e| zone(e.path())).collect()
}

/// Knows where everything is and what it was at the last sample.
#[derive(Debug)]
pub(super) struct Source {
    stat: PathBuf,
    load_average: PathBuf,
    clocks: Vec<PathBuf>,
    package: Option<PathBuf>,
    /// The sensors near a thread, each read once per sample.
    sensors: Vec<PathBuf>,
    /// For each thread its place in `sensors`.
    near: Vec<(usize, usize)>,
    zones: Vec<Zone>,
    before: Vec<(usize, CpuTimes)>,
    before_all: Option<CpuTimes>,
}

impl Source {
    pub fn new(root: &Path) -> Source {
        let mut cpus: Vec<(usize, PathBuf)> = fs::read_dir(root.join("sys/devices/system/cpu"))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| Some((e.file_name().to_str()?.strip_prefix("cpu")?.parse().ok()?, e.path())))
            .collect();
        cpus.sort();
        let places: Vec<Place> = cpus
            .iter()
            .map(|(_, dir)| Place {
                core: read_number(dir.join("topology/core_id")),
                cache: read_number(dir.join("cache/index3/id")),
            })
            .collect();
        let hwmon = root.join(sysfs::HWMON);
        let found = sysfs::sensors(&hwmon, "temp");
        let near = thread_sensors(&found, &places);
        Source {
            stat: root.join("proc/stat"),
            load_average: root.join("proc/loadavg"),
            clocks: cpus.iter().map(|(_, dir)| dir.join("cpufreq/scaling_cur_freq")).filter(|p| p.exists()).collect(),
            package: sysfs::find_cpu_temp(&hwmon),
            near: cpus.iter().zip(near).filter_map(|((id, _), sensor)| Some((*id, sensor?))).collect(),
            sensors: found.into_iter().map(|s| s.input).collect(),
            zones: find_zones(&root.join("sys/class/powercap")),
            before: Vec::new(),
            before_all: None,
        }
    }

    /// The cpu, and the clock ticks all its threads had together since the
    /// last sample. `elapsed` is the seconds since then.
    pub fn sample(&mut self, elapsed: Option<f64>) -> (Cpu, Option<u64>) {
        let stat = fs::read_to_string(&self.stat).unwrap_or_default();
        let all = CpuTimes::parse(&stat);
        let both = all.zip(self.before_all);
        let threads = CpuTimes::parse_threads(&stat);
        // Many threads share one sensor.
        let mut read: Vec<Option<Option<f32>>> = vec![None; self.sensors.len()];
        let mut temperature = |id: usize| {
            let sensor = self.near.iter().find(|(thread, _)| *thread == id)?.1;
            *read[sensor].get_or_insert_with(|| sysfs::read_temp(&self.sensors[sensor]))
        };
        let khz: Vec<f32> = self.clocks.iter().filter_map(read_number).collect();
        let cpu = Cpu {
            load: both.and_then(|(now, before)| now.load_since(&before)),
            threads: threads
                .iter()
                .map(|(id, now)| Thread {
                    id: *id,
                    load: self.before.iter().find(|(b, _)| b == id).and_then(|(_, before)| now.load_since(before)),
                    temperature: temperature(*id),
                })
                .collect(),
            mhz: (!khz.is_empty()).then(|| khz.iter().sum::<f32>() / khz.len() as f32 / 1000.0),
            temperature: self.package.as_deref().and_then(sysfs::read_temp),
            watts: watts(&mut self.zones, elapsed),
            load_average: fs::read_to_string(&self.load_average).ok().and_then(|text| parse_load_average(&text)),
        };
        (self.before, self.before_all) = (threads, all);
        (cpu, both.and_then(|(now, before)| now.total.checked_sub(before.total)))
    }
}

fn watts(zones: &mut [Zone], elapsed: Option<f64>) -> Option<f32> {
    let mut spent = 0;
    for zone in zones.iter_mut() {
        let now = read_number(&zone.energy)?;
        spent += energy_since(now, zone.before, zone.max);
        zone.before = now;
    }
    let elapsed = elapsed.filter(|s| *s > 0.0 && !zones.is_empty())?;
    Some((spent as f64 / 1e6 / elapsed) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sensors(labels: &[(&str, &str)]) -> Vec<Sensor> {
        labels.iter().map(|(c, l)| Sensor { chip: c.to_string(), label: l.to_string(), input: PathBuf::new() }).collect()
    }

    #[test]
    fn a_thread_of_a_ryzen_has_the_temperature_of_its_die() {
        let s = sensors(&[("nvme", "Composite"), ("k10temp", "Tctl"), ("k10temp", "Tccd1"), ("k10temp", "Tccd2")]);
        let at = |core, cache| Place { core: Some(core), cache: Some(cache) };
        assert_eq!(thread_sensors(&s, &[at(0, 0), at(8, 1), at(0, 0)]), [Some(2), Some(3), Some(2)]);
        // Zen 2: two caches on each die.
        assert_eq!(thread_sensors(&s, &[at(0, 0), at(4, 1), at(8, 2), at(12, 3)]), [Some(2), Some(2), Some(3), Some(3)]);
    }

    #[test]
    fn a_thread_of_an_intel_has_the_temperature_of_its_core() {
        let s = sensors(&[("coretemp", "Package id 0"), ("coretemp", "Core 0"), ("coretemp", "Core 4")]);
        let at = |core| Place { core: Some(core), cache: Some(0) };
        assert_eq!(thread_sensors(&s, &[at(0), at(4), at(0), at(9)]), [Some(1), Some(2), Some(1), None]);
    }

    #[test]
    fn a_thread_without_a_sensor_has_no_temperature() {
        let at = Place { core: Some(0), cache: Some(0) };
        assert_eq!(thread_sensors(&sensors(&[("k10temp", "Tctl")]), &[at]), [None]);
        let two = sensors(&[("k10temp", "Tccd1"), ("k10temp", "Tccd2")]);
        assert_eq!(thread_sensors(&two, &[at]), [None], "one cache, two dies: which one is not known");
        assert_eq!(thread_sensors(&two, &[Place { core: None, cache: None }]), [None]);
    }

    #[test]
    fn energy_wraps() {
        assert_eq!(energy_since(150, 100, 1000), 50);
        assert_eq!(energy_since(20, 990, 1000), 30);
    }

    #[test]
    fn load_average() {
        assert_eq!(parse_load_average("1.41 0.82 0.60 2/2402 190660\n"), Some([1.41, 0.82, 0.60]));
        assert_eq!(parse_load_average("1.41"), None);
    }
}

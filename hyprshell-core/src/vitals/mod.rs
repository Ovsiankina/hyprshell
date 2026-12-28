//! The vitals of the bar: cpu, gpu, temp and bat. Parsers and levels are pure;
//! `Sampler` is the thin IO over them. Nothing here keeps time: the shell
//! calls `Sampler::sample` once per second while the bar is mapped.
//!
//! Numbers follow `docs/design/specs/vitals.md`; where the spec is silent,
//! `docs/design/reference/src/2-dots-vitals.js` and `5-panels-run-bar.js`.

pub mod cpu;
pub mod sysfs;
pub mod trace;

use serde::Deserialize;

/// One cell of the row. The config spells them in lowercase.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Deserialize)]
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

/// Changes the whole cell. The view picks the inks.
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

/// The level of a value in percent (degrees Celsius for temp).
pub fn level(gauge: Gauge, value: f32) -> Level {
    // The edges are `levelOf` in 2-dots-vitals.js: a load of exactly 70 is
    // heavy, a battery of exactly 30 is heavy.
    match gauge {
        Gauge::Load if value >= 90.0 => Level::Critical,
        Gauge::Load if value >= 70.0 => Level::Heavy,
        Gauge::Battery if value <= 15.0 => Level::Critical,
        Gauge::Battery if value <= 30.0 => Level::Heavy,
        _ => Level::Normal,
    }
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

    /// The number in the cell: `34%`, `58°`. Empty without a value.
    pub fn text(&self) -> String {
        let unit = if self.vital == Vital::Temp { "°" } else { "%" };
        self.value.map_or(String::new(), |v| format!("{}{unit}", v.round()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Vital::*;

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
}

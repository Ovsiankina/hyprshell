//! Temp and bat from sysfs: `/sys/class/hwmon` and `/sys/class/power_supply`.
//! The parsers and the choice of sensor are pure; the two `find_` functions
//! walk the directories once, and the sampler then reads one file per second.

use std::fs;
use std::path::{Path, PathBuf};

/// Under `/`.
pub const HWMON: &str = "sys/class/hwmon";
pub const POWER_SUPPLY: &str = "sys/class/power_supply";

/// The machine's own battery.
#[derive(Clone, PartialEq, Debug)]
pub struct Battery {
    pub percent: f32,
    pub charging: bool,
    /// `bat0`. What its driver does not say is `None`, here and below.
    pub name: Option<String>,
    /// `discharging`.
    pub status: Option<String>,
    /// What goes out, or in.
    pub watts: Option<f32>,
    /// Until it is empty, or full, at this rate. `None` when neither is near.
    pub hours: Option<f64>,
    /// What it holds of what it was made for, in percent.
    pub health: Option<f32>,
}

impl Battery {
    /// The same time in seconds.
    pub fn seconds(&self) -> Option<u64> {
        self.hours.map(|hours| (hours * 3600.0).round() as u64)
    }
}

/// Parse a supply's `uevent` file. `None` for anything that is not the
/// machine's battery: mains, usb, or the battery of a mouse or a headset
/// (`POWER_SUPPLY_SCOPE=Device`).
// shortcut: needs POWER_SUPPLY_CAPACITY; a driver that reports only
// ENERGY_NOW and ENERGY_FULL gives None. Add the division when one shows up.
pub fn parse_battery(uevent: &str) -> Option<Battery> {
    let get = |key: &str| uevent.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('='));
    if get("POWER_SUPPLY_TYPE") != Some("Battery") || get("POWER_SUPPLY_SCOPE") == Some("Device") {
        return None;
    }
    let percent: u8 = get("POWER_SUPPLY_CAPACITY")?.trim().parse().ok().filter(|p| *p <= 100)?;
    let status = get("POWER_SUPPLY_STATUS");
    let number = |key: &str| get(&format!("POWER_SUPPLY_{key}"))?.trim().parse::<f64>().ok();
    // Millionths: watts and watt hours, or amperes and ampere hours. Some
    // drivers give the current a sign.
    let (unit, rate) = if number("ENERGY_FULL").is_some() { ("ENERGY", number("POWER_NOW")) } else { ("CHARGE", number("CURRENT_NOW")) };
    let rate = rate.map(f64::abs);
    let (now, full) = (number(&format!("{unit}_NOW")), number(&format!("{unit}_FULL")));
    let left = match status {
        Some("Discharging") => now,
        Some("Charging") => full.zip(now).map(|(full, now)| (full - now).max(0.0)),
        _ => None,
    };
    let watts = number("POWER_NOW").or_else(|| Some(number("CURRENT_NOW")? * number("VOLTAGE_NOW")? / 1e6));
    let made_for = number(&format!("{unit}_FULL_DESIGN")).filter(|made_for| *made_for > 0.0);
    Some(Battery {
        percent: percent.into(),
        charging: status == Some("Charging"),
        name: get("POWER_SUPPLY_NAME").map(str::to_lowercase),
        status: status.map(str::to_lowercase),
        watts: watts.map(|w| (w.abs() / 1e6) as f32),
        hours: left.zip(rate.filter(|rate| *rate > 0.0)).map(|(left, rate)| left / rate),
        health: full.zip(made_for).map(|(full, made_for)| (100.0 * full / made_for) as f32),
    })
}

/// Chip and label pairs that are the cpu's own temperature, best first.
// shortcut: only k10temp was seen on a machine (Ryzen 9 9900X). The other
// names are from the kernel's drivers; extend the list when a cpu shows none.
const CPU_SENSORS: [(&str, &str); 5] = [
    ("k10temp", "Tdie"),
    ("k10temp", "Tctl"),
    ("zenpower", "Tdie"),
    ("coretemp", "Package id 0"),
    ("cpu_thermal", ""),
];

/// Which of the `(chip, label)` sensors is the cpu. `None` when none is: a
/// disk or a coolant is never passed off as the cpu.
pub fn cpu_sensor<C: AsRef<str>, L: AsRef<str>>(sensors: &[(C, L)]) -> Option<usize> {
    CPU_SENSORS
        .iter()
        .find_map(|want| sensors.iter().position(|(chip, label)| (chip.as_ref(), label.as_ref()) == *want))
}

/// A `temp*_input` file: millidegrees Celsius.
pub fn parse_millidegrees(input: &str) -> Option<f32> {
    Some(input.trim().parse::<i32>().ok()? as f32 / 1000.0)
}

fn sorted_dir(dir: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    paths.sort();
    paths
}

/// The `uevent` file of the machine's battery, if it has one.
// shortcut: the first battery only. A laptop with two reads as its first.
pub fn find_battery(power_supply: &Path) -> Option<PathBuf> {
    sorted_dir(power_supply).into_iter().map(|supply| supply.join("uevent")).find(|p| read_battery(p).is_some())
}

pub fn read_battery(uevent: &Path) -> Option<Battery> {
    parse_battery(&fs::read_to_string(uevent).ok()?)
}

/// One temperature or fan of `/sys/class/hwmon`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Sensor {
    pub chip: String,
    /// Empty for the many that have none.
    pub label: String,
    /// Its `temp*_input` or `fan*_input` file.
    pub input: PathBuf,
}

/// Every sensor of a kind hwmon has: `temp` or `fan`.
pub fn sensors(hwmon: &Path, kind: &str) -> Vec<Sensor> {
    let mut sensors = Vec::new();
    for chip_dir in sorted_dir(hwmon) {
        let Ok(chip) = fs::read_to_string(chip_dir.join("name")) else { continue };
        for input in sorted_dir(&chip_dir) {
            let Some(stem) = input.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix("_input")) else {
                continue;
            };
            if !stem.starts_with(kind) {
                continue;
            }
            let label = fs::read_to_string(chip_dir.join(format!("{stem}_label"))).unwrap_or_default();
            sensors.push(Sensor { chip: chip.trim().to_string(), label: label.trim().to_string(), input });
        }
    }
    sensors
}

/// The `temp*_input` file of the cpu, if hwmon has one.
pub fn find_cpu_temp(hwmon: &Path) -> Option<PathBuf> {
    let mut sensors = sensors(hwmon, "temp");
    let names: Vec<_> = sensors.iter().map(|s| (&s.chip, &s.label)).collect();
    cpu_sensor(&names).map(|i| sensors.swap_remove(i).input)
}

pub fn read_temp(input: &Path) -> Option<f32> {
    parse_millidegrees(&fs::read_to_string(input).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Not from this machine, which has no battery: the keys are those of
    // `power_supply_uevent` in the kernel (drivers/power/supply/power_supply_sysfs.c).
    const BAT0: &str = "POWER_SUPPLY_NAME=BAT0\nPOWER_SUPPLY_TYPE=Battery\nPOWER_SUPPLY_STATUS=Discharging\n\
                        POWER_SUPPLY_PRESENT=1\nPOWER_SUPPLY_TECHNOLOGY=Li-ion\nPOWER_SUPPLY_ENERGY_FULL=51000000\n\
                        POWER_SUPPLY_ENERGY_NOW=18360000\nPOWER_SUPPLY_CAPACITY=36\n";

    #[test]
    fn a_battery_gives_its_charge() {
        let b = parse_battery(BAT0).unwrap();
        assert_eq!((b.percent, b.charging), (36.0, false));
        assert_eq!((b.name.as_deref(), b.status.as_deref()), (Some("bat0"), Some("discharging")));
    }

    #[test]
    fn a_battery_says_how_long_how_much_and_how_worn() {
        let more = BAT0.to_string() + "POWER_SUPPLY_POWER_NOW=14688000\nPOWER_SUPPLY_ENERGY_FULL_DESIGN=60000000\n";
        let b = parse_battery(&more).unwrap();
        assert_eq!((b.watts, b.health, b.hours, b.seconds()), (Some(14.688), Some(85.0), Some(1.25), Some(4500)));
        let b = parse_battery(&more.replace("Discharging", "Charging")).unwrap();
        // What is missing, at the same rate.
        assert!((b.hours.unwrap() - 2.222).abs() < 0.001);
        // Neither empties nor fills.
        assert_eq!(parse_battery(&more.replace("Discharging", "Full")).unwrap().hours, None);
        let idle = parse_battery(&more.replace("14688000", "0")).unwrap();
        assert_eq!((idle.watts, idle.hours), (Some(0.0), None));
    }

    #[test]
    fn a_battery_that_counts_in_charge_says_the_same() {
        // Some drivers give the current a sign.
        let charge = "POWER_SUPPLY_TYPE=Battery\nPOWER_SUPPLY_STATUS=Discharging\nPOWER_SUPPLY_CAPACITY=50\n\
                      POWER_SUPPLY_CHARGE_NOW=2000000\nPOWER_SUPPLY_CHARGE_FULL=4000000\nPOWER_SUPPLY_CHARGE_FULL_DESIGN=5000000\n\
                      POWER_SUPPLY_CURRENT_NOW=-1000000\nPOWER_SUPPLY_VOLTAGE_NOW=12000000\n";
        let b = parse_battery(charge).unwrap();
        assert_eq!((b.watts, b.health, b.hours), (Some(12.0), Some(80.0), Some(2.0)));
        assert_eq!(b.name, None);
    }

    #[test]
    fn a_battery_that_says_little_leaves_the_rest_out() {
        let b = parse_battery("POWER_SUPPLY_TYPE=Battery\nPOWER_SUPPLY_CAPACITY=50\n").unwrap();
        assert_eq!((b.status, b.watts, b.health, b.hours), (None, None, None, None));
    }

    #[test]
    fn only_the_status_charging_charges() {
        let with = |status: &str| parse_battery(&BAT0.replace("Discharging", status)).unwrap().charging;
        assert!(with("Charging"));
        assert!(!with("Full"));
        assert!(!with("Not charging"));
        assert!(!with("Unknown"));
    }

    #[test]
    fn mains_is_not_a_battery() {
        assert_eq!(parse_battery("POWER_SUPPLY_NAME=AC\nPOWER_SUPPLY_TYPE=Mains\nPOWER_SUPPLY_ONLINE=1\n"), None);
    }

    #[test]
    fn a_mouse_battery_is_not_the_machines() {
        let mouse = "POWER_SUPPLY_NAME=hidpp_battery_0\nPOWER_SUPPLY_TYPE=Battery\nPOWER_SUPPLY_SCOPE=Device\n\
                     POWER_SUPPLY_STATUS=Discharging\nPOWER_SUPPLY_CAPACITY=80\n";
        assert_eq!(parse_battery(mouse), None);
    }

    #[test]
    fn a_battery_without_a_usable_charge_is_none() {
        assert_eq!(parse_battery("POWER_SUPPLY_TYPE=Battery\nPOWER_SUPPLY_STATUS=Full\n"), None);
        assert_eq!(parse_battery("POWER_SUPPLY_TYPE=Battery\nPOWER_SUPPLY_CAPACITY=many\n"), None);
        assert_eq!(parse_battery("POWER_SUPPLY_TYPE=Battery\nPOWER_SUPPLY_CAPACITY=140\n"), None);
        assert_eq!(parse_battery(""), None);
    }

    // Every temperature sensor of this machine, in hwmon order (2026-12-28).
    const THIS_MACHINE: [(&str, &str); 12] = [
        ("nvme", "Composite"),
        ("nvme", "Sensor 1"),
        ("nvme", "Sensor 2"),
        ("amdgpu", "edge"),
        ("k10temp", "Tctl"),
        ("k10temp", "Tccd1"),
        ("k10temp", "Tccd2"),
        ("spd5118", ""),
        ("spd5118", ""),
        ("prom21_xhci", ""),
        ("kraken2023", "Coolant temp"),
        ("mt7921_phy0", ""),
    ];

    #[test]
    fn this_machines_cpu_is_k10temp_tctl() {
        assert_eq!(cpu_sensor(&THIS_MACHINE), Some(4));
    }

    #[test]
    fn the_die_is_preferred_to_the_control_value() {
        // Older Ryzens offset Tctl for the fan curve; Tdie is the real one.
        assert_eq!(cpu_sensor(&[("k10temp", "Tctl"), ("k10temp", "Tdie")]), Some(1));
    }

    #[test]
    fn an_intel_package_is_found() {
        assert_eq!(cpu_sensor(&[("acpitz", ""), ("coretemp", "Core 0"), ("coretemp", "Package id 0")]), Some(2));
    }

    #[test]
    fn no_cpu_sensor_means_none() {
        assert_eq!(cpu_sensor(&[("nvme", "Composite"), ("spd5118", ""), ("kraken2023", "Coolant temp")]), None);
        assert_eq!(cpu_sensor::<&str, &str>(&[]), None);
    }

    #[test]
    fn millidegrees_become_degrees() {
        // `temp1_input` of k10temp on this machine.
        assert_eq!(parse_millidegrees("42125\n"), Some(42.125));
        assert_eq!(parse_millidegrees("-5000\n"), Some(-5.0));
        assert_eq!(parse_millidegrees(""), None);
        assert_eq!(parse_millidegrees("hot\n"), None);
    }
}

//! Temp and bat from sysfs: `/sys/class/hwmon` and `/sys/class/power_supply`.
//! The parsers and the choice of sensor are pure; the two `find_` functions
//! walk the directories once, and the sampler then reads one file per second.

use std::fs;
use std::path::{Path, PathBuf};

/// Under `/`.
pub const HWMON: &str = "sys/class/hwmon";
pub const POWER_SUPPLY: &str = "sys/class/power_supply";

/// The machine's own battery.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Battery {
    pub percent: f32,
    pub charging: bool,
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
    Some(Battery { percent: percent.into(), charging: get("POWER_SUPPLY_STATUS") == Some("Charging") })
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

/// One temperature of `/sys/class/hwmon`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Sensor {
    pub chip: String,
    /// Empty for the many that have none.
    pub label: String,
    /// Its `temp*_input` file.
    pub input: PathBuf,
}

/// Every temperature hwmon has.
pub fn sensors(hwmon: &Path) -> Vec<Sensor> {
    let mut sensors = Vec::new();
    for chip_dir in sorted_dir(hwmon) {
        let Ok(chip) = fs::read_to_string(chip_dir.join("name")) else { continue };
        for input in sorted_dir(&chip_dir) {
            let Some(stem) = input.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix("_input")) else {
                continue;
            };
            if !stem.starts_with("temp") {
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
    let mut sensors = sensors(hwmon);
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
        assert_eq!(parse_battery(BAT0), Some(Battery { percent: 36.0, charging: false }));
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

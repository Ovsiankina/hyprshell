//! The fans of the machine, for the card `vitals`: rpm from hwmon, percent
//! from NVML. The bar has none, so its sampler does not read them.

use super::gpu::Gpu;
use super::sysfs::{self, Sensor};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// Each fan and how fast it turns: `kraken pump`, `1545 rpm`.
pub type Speeds = Vec<(String, String)>;

/// The fans hwmon had when this was made.
#[derive(Debug)]
pub struct Fans {
    found: Vec<Sensor>,
    gpu: Gpu,
}

impl Default for Fans {
    /// Looks once for them. Blocking, as `read` is.
    fn default() -> Fans {
        Fans { found: fans(&Path::new("/").join(sysfs::HWMON)), gpu: Gpu::default() }
    }
}

/// Without the headers of the board that nothing is plugged into: they have no
/// name and read 0. A fan that stops later stays, with its 0.
fn fans(dir: &Path) -> Vec<Sensor> {
    let mut found = sysfs::sensors(dir, "fan");
    found.retain(|fan| !fan.label.is_empty() || rpm(fan) != Some(0));
    found
}

fn rpm(fan: &Sensor) -> Option<u32> {
    fs::read_to_string(&fan.input).ok()?.trim().parse().ok()
}

impl Fans {
    /// One that stands still is there, one that cannot be read is not.
    pub fn read(&self) -> Speeds {
        let speed = |fan: &Sensor| Some((name(fan), format!("{} rpm", rpm(fan)?)));
        let gpu = self.gpu.fan().map(|percent| ("gpu fan".to_string(), format!("{percent}%")));
        self.found.iter().filter_map(speed).chain(gpu).collect()
    }
}

/// With the names the config gives them; the others keep their own.
pub fn named(mut speeds: Speeds, names: &BTreeMap<String, String>) -> Speeds {
    for (name, _) in &mut speeds {
        if let Some(given) = names.get(name) {
            name.clone_from(given);
        }
    }
    speeds
}

/// `kraken2023` and `Pump speed` are `kraken pump`: a bare `fan` could be any.
/// The chip of a board (Nuvoton, ITE) is `board`.
fn name(fan: &Sensor) -> String {
    let chip = fan.chip.trim_end_matches(|c: char| c.is_ascii_digit()).replace('_', " ");
    let chip = if matches!(chip.as_str(), "nct" | "it") { "board".to_string() } else { chip };
    let label = fan.label.to_lowercase();
    match label.strip_suffix(" speed").unwrap_or(&label) {
        "" => {
            let file = fan.input.file_name().unwrap_or_default().to_string_lossy();
            format!("{chip} fan {}", file.trim_start_matches("fan").trim_end_matches("_input"))
        }
        label => format!("{chip} {label}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fan_the_config_names_has_that_name() {
        let config = crate::config::Config::parse("[fans]\n\"board fan 1\" = \"f140 1\"\n\"board fan 9\" = \"none\"").unwrap();
        let speeds = ["board fan 1", "board fan 3"].map(|name| (name.to_string(), "600 rpm".to_string())).to_vec();
        let names: Vec<_> = named(speeds, &config.fans).into_iter().map(|(name, _)| name).collect();
        assert_eq!(names, ["f140 1", "board fan 3"]);
    }

    #[test]
    fn a_fan_has_a_name_and_its_speed_and_one_that_cannot_be_read_is_left_out() {
        let dir = std::env::temp_dir().join(format!("hyprshell-fans-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let write = |file: &str, content: &str| {
            let path = dir.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        };
        write("hwmon0/name", "nct6799\n");
        write("hwmon0/fan1_input", "0\n");
        write("hwmon0/fan2_input", "721\n");
        // A driver whose device is gone answers with an error.
        fs::create_dir_all(dir.join("hwmon0/fan3_input")).unwrap();
        write("hwmon0/fan4_input", "n/a\n");
        // As on this machine.
        write("hwmon7/name", "kraken2023\n");
        write("hwmon7/fan1_input", "1545\n");
        write("hwmon7/fan1_label", "Pump speed\n");
        write("hwmon7/fan2_input", "570\n");
        write("hwmon7/fan2_label", "Fan speed\n");
        write("hwmon7/temp1_input", "31000\n");
        let mut fans = Fans { found: fans(&dir), gpu: Gpu::Missing };
        let read = |fans: &Fans| fans.read().into_iter().map(|(name, speed)| format!("{name} {speed}")).collect::<Vec<_>>();
        assert_eq!(read(&fans), ["board fan 2 721 rpm", "kraken pump 1545 rpm", "kraken fan 570 rpm"]);
        write("hwmon0/fan2_input", "0\n");
        write("hwmon7/fan1_input", "1600\n");
        assert_eq!(read(&fans)[..2], ["board fan 2 0 rpm", "kraken pump 1600 rpm"], "read anew each time, and one that stops stays");
        fans.found.clear();
        assert!(read(&fans).is_empty());
        fs::remove_dir_all(&dir).unwrap();
    }
}

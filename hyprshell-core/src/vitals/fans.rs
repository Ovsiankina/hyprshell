//! The fans of the machine, for the card `vitals`: rpm from hwmon, percent
//! from NVML. The bar has none, so its sampler does not read them.

use super::gpu::Gpu;
use super::sysfs::{self, Sensor};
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
        Fans { found: sysfs::sensors(&Path::new("/").join(sysfs::HWMON), "fan"), gpu: Gpu::default() }
    }
}

impl Fans {
    /// One that stands still is there, one that cannot be read is not.
    pub fn read(&self) -> Speeds {
        let speed = |fan: &Sensor| Some((name(fan), format!("{} rpm", fs::read_to_string(&fan.input).ok()?.trim().parse::<u32>().ok()?)));
        let gpu = self.gpu.fan().map(|percent| ("gpu fan".to_string(), format!("{percent}%")));
        self.found.iter().filter_map(speed).chain(gpu).collect()
    }
}

/// `kraken2023` and `Pump speed` are `kraken pump`: a bare `fan` could be any.
fn name(fan: &Sensor) -> String {
    let chip = fan.chip.trim_end_matches(|c: char| c.is_ascii_digit()).replace('_', " ");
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
    fn a_fan_has_a_name_and_its_speed_and_one_that_cannot_be_read_is_left_out() {
        let dir = std::env::temp_dir().join(format!("hyprshell-fans-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let write = |file: &str, content: &str| {
            let path = dir.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        };
        write("hwmon0/name", "nct6799\n");
        write("hwmon0/fan2_input", "0\n");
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
        let mut fans = Fans { found: sysfs::sensors(&dir, "fan"), gpu: Gpu::Missing };
        let read = |fans: &Fans| fans.read().into_iter().map(|(name, speed)| format!("{name} {speed}")).collect::<Vec<_>>();
        assert_eq!(read(&fans), ["nct fan 2 0 rpm", "kraken pump 1545 rpm", "kraken fan 570 rpm"]);
        write("hwmon7/fan1_input", "1600\n");
        assert_eq!(read(&fans)[1], "kraken pump 1600 rpm", "read anew each time");
        fans.found.clear();
        assert!(read(&fans).is_empty());
        fs::remove_dir_all(&dir).unwrap();
    }
}

//! The gpu of a machine without NVIDIA's library, from the kernel. An AMD card
//! says how busy it is in one file of sysfs. An Intel one does not: its load is
//! what every program had it do, which the kernel counts beside each file a
//! program has open (`/proc/<pid>/fdinfo`, as `nvtop` reads it).

use super::gpu::Card;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

const CARDS: &str = "sys/class/drm";
const NAMES: &str = "usr/share/hwdata/pci.ids";

/// Nanoseconds of work so far, by client and kind of engine.
type Work = HashMap<(u64, String), u64>;

#[derive(Debug)]
pub(crate) struct Drm {
    root: PathBuf,
    /// `/sys/class/drm/card1`.
    card: PathBuf,
    /// `0000:00:02.0`: which card a program's file is about.
    slot: String,
    /// It has no file that says how busy it is.
    counts: bool,
    name: OnceLock<String>,
    earlier: Mutex<Option<(Instant, Work)>>,
}

impl Drm {
    /// The first card that can say its load, one with a file for it before one
    /// without. `root` stands for `/`.
    // shortcut: of Intel only the i915 driver. The newer xe counts cycles and
    // not time (`drm-cycles-rcs`): add it when a machine here uses it.
    pub fn find(root: &Path) -> Option<Drm> {
        let mut cards: Vec<PathBuf> = fs::read_dir(root.join(CARDS)).ok()?.flatten().map(|e| e.path()).collect();
        cards.retain(|card| card.file_name().and_then(|n| n.to_str()?.strip_prefix("card")).is_some_and(|n| n.parse::<u8>().is_ok()));
        cards.sort();
        let link = |card: &Path, to: &str| Some(fs::canonicalize(card.join(to)).ok()?.file_name()?.to_string_lossy().into_owned());
        let busy = cards.iter().find(|card| card.join("device/gpu_busy_percent").exists());
        let card = busy.or_else(|| cards.iter().find(|card| link(card, "device/driver").as_deref() == Some("i915")))?;
        Some(Drm {
            root: root.to_path_buf(),
            slot: link(card, "device")?,
            counts: busy.is_none(),
            card: card.clone(),
            name: OnceLock::new(),
            earlier: Mutex::new(None),
        })
    }

    /// Percent. Where it is counted it is since the last call, so the first has none.
    pub fn load(&self) -> Option<f32> {
        if !self.counts {
            return self.number("device/gpu_busy_percent").map(|busy| busy.min(100.0) as f32);
        }
        let (at, work) = (Instant::now(), self.work());
        let mut earlier = self.earlier.lock().unwrap_or_else(|e| e.into_inner());
        let load = earlier.as_ref().and_then(|(then, before)| load(before, &work, (at - *then).as_nanos()));
        *earlier = Some((at, work));
        load
    }

    /// An Intel gpu is part of the cpu: no temperature, no watts and no memory of its own.
    pub fn card(&self) -> Card {
        let millionth = |file: &str| self.sensor(file).map(|v| v / 1e6);
        let clock = || self.number("gt/gt0/rps_act_freq_mhz").or_else(|| self.number("gt_act_freq_mhz"));
        Card {
            name: self.name.get_or_init(|| self.look_up().unwrap_or_default()).clone(),
            load: self.load(),
            temperature: self.sensor("temp1_input").map(|t| (t / 1000.0).round() as u32),
            watts: millionth("power1_average").or_else(|| millionth("power1_input")).map(|w| w as f32),
            vram: self.number("device/mem_info_vram_used").zip(self.number("device/mem_info_vram_total")).map(|(used, all)| (used as u64, all as u64)),
            core_mhz: millionth("freq1_input").or_else(clock).map(|mhz| mhz as u32),
            ..Card::default()
        }
    }

    fn number(&self, file: &str) -> Option<f64> {
        number(&self.card.join(file))
    }

    fn sensor(&self, file: &str) -> Option<f64> {
        fs::read_dir(self.card.join("device/hwmon")).ok()?.flatten().find_map(|sensor| number(&sensor.path().join(file)))
    }

    /// What every program had the card do so far. The kernel shows only your own
    /// programs, and Hyprland is one of them.
    fn work(&self) -> Work {
        let mut all = Work::new();
        for process in fs::read_dir(self.root.join("proc")).into_iter().flatten().flatten() {
            let Ok(files) = fs::read_dir(process.path().join("fd")) else { continue };
            for file in files.flatten() {
                if fs::read_link(file.path()).is_ok_and(|to| to.starts_with("/dev/dri")) {
                    let info = process.path().join("fdinfo").join(file.file_name());
                    // One client can be open in two programs: it is the same work.
                    all.extend(fs::read_to_string(info).ok().and_then(|text| parse(&text, &self.slot)).into_iter().flatten());
                }
            }
        }
        all
    }

    /// `Iris Xe Graphics`, from `Raptor Lake-P [Iris Xe Graphics]`.
    fn look_up(&self) -> Option<String> {
        let id = |file: &str| Some(fs::read_to_string(self.card.join("device").join(file)).ok()?.trim().strip_prefix("0x")?.to_string());
        let (vendor, device) = (id("vendor")?, id("device")?);
        // Not all of its names are utf-8.
        let names = String::from_utf8_lossy(&fs::read(self.root.join(NAMES)).ok()?).into_owned();
        let mut devices = names.lines().skip_while(|l| !l.starts_with(&vendor)).skip(1).take_while(|l| l.starts_with(['\t', '#']));
        let name = devices.find_map(|l| l.strip_prefix('\t')?.strip_prefix(device.as_str()))?.trim();
        Some(name.split_once('[').and_then(|(_, name)| name.strip_suffix(']')).unwrap_or(name).to_string())
    }
}

fn number(file: &Path) -> Option<f64> {
    fs::read_to_string(file).ok()?.trim().parse().ok()
}

/// One `fdinfo`: the client's work on each kind of engine. `None` for another card.
fn parse(text: &str, slot: &str) -> Option<Vec<((u64, String), u64)>> {
    let get = |key: &str| text.lines().find_map(|l| Some(l.strip_prefix(key)?.strip_prefix(':')?.trim()));
    if get("drm-pdev") != Some(slot) {
        return None;
    }
    let client = get("drm-client-id")?.parse().ok()?;
    let engines = text.lines().filter_map(|line| {
        let (engine, work) = line.strip_prefix("drm-engine-")?.split_once(':')?;
        // `drm-engine-capacity-video: 2` has no unit, and is a number of engines.
        Some(((client, engine.to_string()), work.trim().strip_suffix(" ns")?.parse().ok()?))
    });
    Some(engines.collect())
}

/// Percent of the busiest kind of engine. A client that was not there before is
/// counted from the next time on: what it did may be hours old.
fn load(before: &Work, now: &Work, nanoseconds: u128) -> Option<f32> {
    if nanoseconds == 0 {
        return None;
    }
    let mut engines: HashMap<&str, u64> = HashMap::new();
    for (client, work) in now {
        if let Some(earlier) = before.get(client) {
            *engines.entry(&client.1).or_default() += work.saturating_sub(*earlier);
        }
    }
    let busiest = engines.into_values().max().unwrap_or(0);
    Some((busiest as f64 / nanoseconds as f64 * 100.0).min(100.0) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    /// A directory that stands for `/`, removed when dropped.
    struct Root(PathBuf);

    impl Root {
        fn new(test: &str) -> Root {
            let dir = std::env::temp_dir().join(format!("hyprshell-drm-{}-{test}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Root(dir)
        }

        fn write(&self, file: &str, text: &str) {
            let file = self.0.join(file);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }

        fn link(&self, to: &str, file: &str) {
            let file = self.0.join(file);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            symlink(to, file).unwrap();
        }

        /// A card as sysfs has it: links to the device and to its driver.
        fn card(&self, n: u8, slot: &str, driver: &str) {
            self.write(&format!("sys/drivers/{driver}/bind"), "");
            self.link(&format!("../../drivers/{driver}"), &format!("sys/devices/{slot}/driver"));
            self.link(&format!("../../../devices/{slot}"), &format!("sys/class/drm/card{n}/device"));
            self.write(&format!("sys/class/drm/card{n}-eDP-1/status"), "connected");
        }

        /// A program that has the card open.
        fn client(&self, pid: u32, fd: u32, info: &str) {
            let _ = fs::remove_file(self.0.join(format!("proc/{pid}/fd/{fd}")));
            self.link("/dev/dri/renderD128", &format!("proc/{pid}/fd/{fd}"));
            self.write(&format!("proc/{pid}/fdinfo/{fd}"), info);
        }
    }

    impl Drop for Root {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const INTEL: &str = "0000:00:02.0";

    /// As the kernel's documentation and i915 write it.
    fn info(client: u64, render: u64, video: u64) -> String {
        format!(
            "pos:\t0\nflags:\t02100002\ndrm-driver:\ti915\ndrm-client-id:\t{client}\ndrm-pdev:\t{INTEL}\ndrm-total-system0:\t120 MiB\n\
             drm-engine-render:\t{render} ns\ndrm-engine-copy:\t0 ns\ndrm-engine-video:\t{video} ns\ndrm-engine-capacity-video:\t2\n"
        )
    }

    #[test]
    fn an_intel_gpu_is_as_busy_as_its_busiest_engine() {
        let before = parse(&info(1, 1_000, 0), INTEL).unwrap().into_iter().chain(parse(&info(2, 500, 0), INTEL).unwrap()).collect();
        let now = parse(&info(1, 1_200, 100), INTEL).unwrap().into_iter().chain(parse(&info(2, 550, 0), INTEL).unwrap()).collect();
        assert_eq!(load(&before, &now, 1_000), Some(25.0), "render of both programs, not video on top");
        assert_eq!(load(&before, &now, 100), Some(100.0));
        assert_eq!(load(&before, &before, 1_000), Some(0.0));
        assert_eq!(load(&before, &now, 0), None);
        assert_eq!(load(&Work::new(), &now, 1_000), Some(0.0), "the work of a program that is new may be old");
        assert_eq!(load(&now, &before, 1_000), Some(0.0), "a counter that went back");
        assert_eq!(parse(&info(1, 1, 1), "0000:01:00.0"), None, "another card");
        assert_eq!(parse("pos:\t0\n", INTEL), None);
    }

    #[test]
    fn an_intel_laptop() {
        let root = Root::new("intel");
        root.card(1, INTEL, "i915");
        root.write(&format!("sys/devices/{INTEL}/vendor"), "0x8086\n");
        root.write(&format!("sys/devices/{INTEL}/device"), "0xa7a0\n");
        root.write("sys/class/drm/card1/gt/gt0/rps_act_freq_mhz", "1300\n");
        root.write(NAMES, "# ids\n1002  AMD\n\ta7a0  Wrong\n8086  Intel Corporation\n\ta780  Other [Other]\n\t\t8086 a7a0  Sub\n\ta7a0  Raptor Lake-P [Iris Xe Graphics]\n9999  Next\n");
        root.client(10, 5, &info(1, 0, 0));
        root.client(10, 6, &info(1, 0, 0)); // the same client twice
        root.link("/dev/null", "proc/10/fd/7");
        root.write("proc/meminfo", "");
        let drm = Drm::find(&root.0).unwrap();
        assert_eq!(drm.load(), None, "a load needs two samples");
        std::thread::sleep(std::time::Duration::from_millis(20));
        let minute = 60_000_000_000;
        root.client(10, 5, &info(1, minute, 0));
        root.client(10, 6, &info(1, minute, 0));
        let card = drm.card();
        assert_eq!((card.name.as_str(), card.load, card.core_mhz), ("Iris Xe Graphics", Some(100.0), Some(1300)));
        assert_eq!((card.temperature, card.watts, card.vram), (None, None, None));
    }

    #[test]
    fn an_amd_card_says_it_itself_and_goes_before_an_intel_one() {
        let root = Root::new("amd");
        root.card(0, INTEL, "i915");
        root.card(1, "0000:03:00.0", "amdgpu");
        for (file, text) in [
            ("gpu_busy_percent", "37\n"),
            ("mem_info_vram_used", "1000\n"),
            ("mem_info_vram_total", "4000\n"),
            ("hwmon/hwmon3/temp1_input", "61500\n"),
            ("hwmon/hwmon3/power1_average", "45200000\n"),
            ("hwmon/hwmon3/freq1_input", "2400000000\n"),
        ] {
            root.write(&format!("sys/devices/0000:03:00.0/{file}"), text);
        }
        let card = Drm::find(&root.0).unwrap().card();
        assert_eq!((card.load, card.temperature, card.watts), (Some(37.0), Some(62), Some(45.2)));
        assert_eq!((card.vram, card.core_mhz, card.name.as_str()), (Some((1000, 4000)), Some(2400), ""));
    }

    #[test]
    fn a_machine_without_a_card_it_knows() {
        let root = Root::new("none");
        assert!(Drm::find(&root.0).is_none());
        root.card(0, "0000:01:00.0", "nouveau");
        assert!(Drm::find(&root.0).is_none());
    }

    /// `cargo test -p hyprshell-core drm -- --ignored --nocapture`
    #[test]
    #[ignore = "reads the real machine"]
    fn live_card() {
        let drm = Drm::find(Path::new("/")).expect("a card");
        println!("{:?}", drm.card());
        std::thread::sleep(std::time::Duration::from_secs(1));
        let start = Instant::now();
        println!("{:?}", drm.card());
        println!("card in {:?}", start.elapsed());
        let start = Instant::now();
        let work = drm.work();
        println!("{} counters of all programs in {:?}: {work:?}", work.len(), start.elapsed());
    }
}

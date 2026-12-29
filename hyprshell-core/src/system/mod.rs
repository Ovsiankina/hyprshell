//! Everything the system panel shows (`docs/design/specs/system.md`): cpu, gpu,
//! memory, disks, network and processes.
//!
//! # How the shell wires it
//!
//! Three things: [`Sampler`] reads the machine (blocking), [`Sample`] is what
//! crosses into the loop, [`System`] is the state the view draws.
//!
//! - **Opening the panel:** make a `System` (`default()`) and a [`Sampler`]
//!   (`new()` on the blocking pool: it looks for sensors). Dropping both is
//!   closing it; nothing here has a thread or a timer.
//! - **Each tick:** on the blocking pool, `sampler.sample(selected)`, where
//!   `selected` is `system.table.selected().map(|p| p.pid)`, and send the
//!   sampler back with the `Sample`, as `subscriptions::vitals` does. The
//!   selection changes between ticks, so start each sample from `update` with
//!   a task, not from a stream that cannot see it. Then `system.apply(sample)`
//!   and one timer of a second until the next. A sample sleeps about 40 ms in
//!   NVML. Loads and rates need two samples: take the second one early, after
//!   200 ms or so, and the panel is full almost at once.
//! - **Not on screen** (closed, or the monitor is covered): take no samples.
//! - **Graphs:** `system.cpu.columns()` and the others, one value per column,
//!   `None` where nothing was measured; [`lit`] says how many dots of a column
//!   or a meter are on. Red is `vitals::level(Gauge::Load, percent)`.
//! - **Keys**, with the list focused: j k `table.step(1)`, `step(-1)`; h l
//!   `shift_column(-1)`, `shift_column(1)`; g G `first()`, `last()`; e
//!   `toggle_tree()`; c `toggle_per_core()`; r `toggle_reverse()`; t and K
//!   `press(End::Terminate, now)` and `press(End::Kill, now)`. A click on a
//!   header is `click_column`, on a row `select(pid)`, typing in the filter
//!   `set_filter`, enter there `first()`.
//! - **`press` answers `Some(order)` on the second press only.** Run
//!   `order.carry_out()` on the blocking pool and show its error; the row goes
//!   away with the next sample. After a press, redraw at `sure_until()`, so
//!   the button stops saying `sure?`. `signal()` and `renice()` give their
//!   order at once. `now` is the shell's clock, the one its tweens use.
//! - **Text:** [`text`] writes amounts as the design does.

mod cpu;
mod disks;
mod memory;
mod net;
mod order;
pub(crate) mod process;
mod table;
pub mod text;

pub use crate::vitals::gpu::Card;
pub use cpu::{Cpu, Thread};
pub use disks::{Disk, Traffic};
pub use memory::{Memory, Swap};
pub use net::Net;
pub use order::{Act, NICE_OPTIONS, Order, Signal};
pub(crate) use process::parse_stat;
pub use process::{Process, State};
pub use table::{Column, End, SURE, Table};

use crate::vitals::gpu::Gpu;
use crate::vitals::sysfs::{self, Battery};
use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// What one process reads from and writes to storage, in bytes per second.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ProcessTraffic {
    pub pid: i32,
    pub reads: f64,
    pub writes: f64,
}

/// The machine at one moment. What it has no source for is absent.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Machine {
    pub cpu: Cpu,
    /// Seconds since boot.
    pub uptime: Option<u64>,
    pub battery: Option<Battery>,
    pub gpu: Option<Card>,
    pub memory: Option<Memory>,
    pub disks: Vec<Disk>,
    pub net: Option<Net>,
    /// Of the process that was selected when the sample was taken. The kernel
    /// tells it only for the user's own. Read it with [`System::traffic`].
    pub traffic: Option<ProcessTraffic>,
}

/// One tick.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Sample {
    pub machine: Machine,
    pub processes: Vec<Process>,
}

/// The name of a process is cut to this, so that its load fits beside it.
const NAME: usize = 16;

/// The process that takes the most of the whole cpu, by its name in lowercase
/// and percent. `None` while there is only one sample: a load needs two.
pub fn busiest(processes: &[Process]) -> Option<(String, f32)> {
    let (top, load) = processes.iter().filter_map(|p| Some((p, p.cpu?))).max_by(|a, b| a.1.total_cmp(&b.1))?;
    Some((top.name.chars().take(NAME).collect::<String>().to_lowercase(), load))
}

/// Reads the machine. Keeps the counters of the last sample.
#[derive(Debug)]
pub struct Sampler {
    root: PathBuf,
    at: Option<Instant>,
    cpu: cpu::Source,
    battery: Option<PathBuf>,
    gpu: Gpu,
    disks: disks::Source,
    net: net::Source,
    processes: process::Scanner,
    /// Pid, bytes read, bytes written.
    traffic: Option<(i32, (u64, u64))>,
}

impl Default for Sampler {
    fn default() -> Self {
        Self::new()
    }
}

impl Sampler {
    /// Looks once for the sensors, the battery and the users. Blocking.
    pub fn new() -> Sampler {
        Sampler::at(Path::new("/"), Gpu::default())
    }

    /// `root` stands for `/`, so tests can hand it a directory of their own.
    fn at(root: &Path, gpu: Gpu) -> Sampler {
        Sampler {
            root: root.to_path_buf(),
            at: None,
            cpu: cpu::Source::new(root),
            battery: sysfs::find_battery(&root.join(sysfs::POWER_SUPPLY)),
            gpu,
            disks: disks::Source::new(root),
            net: net::Source::new(root),
            processes: process::Scanner::new(root),
            traffic: None,
        }
    }

    /// Only what the lock shows: cpu, gpu, memory, battery, and the busiest
    /// process if `busy` asks for it: that reads every one of them. No disk
    /// and no network. Blocking; loads are since the last call.
    pub fn vitals(&mut self, busy: bool) -> (Machine, Option<(String, f32)>) {
        let now = Instant::now();
        let elapsed = self.at.replace(now).map(|at| (now - at).as_secs_f64());
        let memory = fs::read_to_string(self.root.join("proc/meminfo")).ok().and_then(|text| memory::parse_meminfo(&text));
        let (cpu, ticks) = self.cpu.sample(elapsed);
        let busiest = busy.then(|| busiest(&self.processes.scan(ticks, None))).flatten();
        let battery = self.battery.as_deref().and_then(sysfs::read_battery);
        (Machine { cpu, battery, memory, gpu: self.gpu.card(), ..Machine::default() }, busiest)
    }

    /// Everything, once. Blocking. Loads and rates are since the last call,
    /// whenever that was, so the first call has none.
    pub fn sample(&mut self, selected: Option<i32>) -> Sample {
        let now = Instant::now();
        let elapsed = self.at.replace(now).map(|at| (now - at).as_secs_f64());
        let read = |file: &str| fs::read_to_string(self.root.join(file)).ok();
        let uptime: Option<f64> = read("proc/uptime").and_then(|t| t.split_whitespace().next()?.parse().ok());
        let memory = read("proc/meminfo").and_then(|text| memory::parse_meminfo(&text));

        let (cpu, ticks) = self.cpu.sample(elapsed);
        let processes = self.processes.scan(ticks, uptime);
        let io = selected.and_then(|pid| Some((pid, self.processes.io(pid)?)));
        let before = std::mem::replace(&mut self.traffic, io);
        let traffic = match (io, before, elapsed) {
            (Some((pid, now)), Some((same, before)), Some(elapsed)) if pid == same && elapsed > 0.0 => {
                let rate = |now: u64, before: u64| now.saturating_sub(before) as f64 / elapsed;
                Some(ProcessTraffic { pid, reads: rate(now.0, before.0), writes: rate(now.1, before.1) })
            }
            _ => None,
        };
        Sample {
            machine: Machine {
                cpu,
                uptime: uptime.map(|seconds| seconds as u64),
                battery: self.battery.as_deref().and_then(sysfs::read_battery),
                memory,
                disks: self.disks.sample(elapsed),
                net: self.net.sample(elapsed),
                traffic,
                // Last: it sleeps, and the counters above should be of one moment.
                gpu: self.gpu.card(),
            },
            processes,
        }
    }
}

/// A graph's last minute or so: one value from 0 to 1 per column.
#[derive(Clone, PartialEq, Debug)]
pub struct History {
    width: usize,
    values: VecDeque<Option<f32>>,
}

impl History {
    pub fn new(width: usize) -> History {
        History { width, values: VecDeque::with_capacity(width + 1) }
    }

    fn push(&mut self, value: Option<f32>) {
        self.values.push_back(value.map(|v| v.clamp(0.0, 1.0)));
        if self.values.len() > self.width {
            self.values.pop_front();
        }
    }

    /// From left to right, the newest last. `None` where nothing was measured.
    pub fn columns(&self) -> impl ExactSizeIterator<Item = Option<f32>> {
        let missing = self.width - self.values.len();
        (0..self.width).map(move |i| self.values.get(i.checked_sub(missing)?).copied().flatten())
    }
}

/// How many of `dots` are on for a value from 0 to 1: `lit()` in the reference.
pub fn lit(value: f32, dots: usize) -> usize {
    if value > 0.005 { ((value * dots as f32).round() as usize).clamp(1, dots) } else { 0 }
}

/// The speeds, in MB/s, that fill the two network graphs. They grow with the
/// square root, so a little traffic shows too.
const DOWN_FULL: f64 = 50.0;
const UP_FULL: f64 = 12.0;

/// The panel's state.
#[derive(Clone, PartialEq, Debug)]
pub struct System {
    pub machine: Machine,
    pub cpu: History,
    pub gpu: History,
    /// Of the used part.
    pub memory: History,
    pub down: History,
    pub up: History,
    pub table: Table,
    top: Option<(f64, f64)>,
}

impl Default for System {
    /// The widths are the graphs of `systemPanel()`.
    fn default() -> Self {
        System {
            machine: Machine::default(),
            cpu: History::new(76),
            gpu: History::new(76),
            memory: History::new(34),
            down: History::new(48),
            up: History::new(48),
            table: Table::default(),
            top: None,
        }
    }
}

impl System {
    pub fn apply(&mut self, sample: Sample) {
        let Sample { machine, processes } = sample;
        self.cpu.push(machine.cpu.load.map(|load| load / 100.0));
        self.gpu.push(machine.gpu.as_ref().and_then(|gpu| gpu.load).map(|load| load / 100.0));
        self.memory.push(machine.memory.map(|m| m.used() as f32 / m.total.max(1) as f32));
        let speed = machine.net.as_ref().and_then(|net| net.speed);
        let height = |bytes: f64, full: f64| (bytes / 1_048_576.0 / full).sqrt() as f32;
        self.down.push(speed.map(|(down, _)| height(down, DOWN_FULL)));
        self.up.push(speed.map(|(_, up)| height(up, UP_FULL)));

        let interface = |m: &Machine| m.net.as_ref().map(|net| net.interface.clone());
        if interface(&machine) != interface(&self.machine) {
            self.top = None;
        }
        if let Some((down, up)) = speed {
            let top = self.top.unwrap_or_default();
            self.top = Some((top.0.max(down), top.1.max(up)));
        }
        self.table.replace(processes, machine.cpu.threads.len());
        self.machine = machine;
    }

    /// The highest speeds down and up since the panel opened, in bytes per
    /// second.
    pub fn top_speed(&self) -> Option<(f64, f64)> {
        self.top
    }

    /// Reads and writes of the selected process. `None` until the second
    /// sample after it was selected, and for a process of someone else.
    pub fn traffic(&self) -> Option<ProcessTraffic> {
        self.machine.traffic.filter(|t| self.table.selected().is_some_and(|p| p.pid == t.pid))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn a_history_is_as_wide_as_its_graph_and_new_on_the_right() {
        let mut h = History::new(3);
        assert_eq!(h.columns().collect::<Vec<_>>(), [None, None, None]);
        h.push(Some(0.5));
        assert_eq!(h.columns().collect::<Vec<_>>(), [None, None, Some(0.5)]);
        for v in [Some(2.0), None, Some(-1.0)] {
            h.push(v);
        }
        assert_eq!(h.columns().collect::<Vec<_>>(), [Some(1.0), None, Some(0.0)]);
    }

    #[test]
    fn a_small_value_still_lights_one_dot() {
        assert_eq!([0.0, 0.004, 0.02, 0.5, 1.0, 3.0].map(|v| lit(v, 10)), [0, 0, 1, 5, 10, 10]);
    }

    fn net(interface: &str, speed: Option<(f64, f64)>) -> Net {
        Net { interface: interface.into(), address: None, speed, down_total: 0, up_total: 0 }
    }

    fn sample(net: Option<Net>) -> Sample {
        Sample { machine: Machine { net, ..Machine::default() }, processes: Vec::new() }
    }

    #[test]
    fn a_sample_moves_every_graph_one_column() {
        let mut system = System::default();
        let mut s = sample(Some(net("a", Some((12.5 * 1048576.0, 3.0 * 1048576.0)))));
        s.machine.cpu.load = Some(40.0);
        s.machine.memory =
            Some(Memory { total: 100, available: 75, cached: 0, free: 0, swap: None });
        system.apply(s);
        let last = |h: &History| h.columns().last().unwrap();
        assert_eq!(last(&system.cpu), Some(0.4));
        assert_eq!(last(&system.gpu), None);
        assert_eq!(last(&system.memory), Some(0.25));
        // The root of 12.5 of 50 MB/s, and of 3 of 12.
        assert_eq!((last(&system.down), last(&system.up)), (Some(0.5), Some(0.5)));
        assert_eq!((system.cpu.columns().len(), system.memory.columns().len(), system.up.columns().len()), (76, 34, 48));
    }

    #[test]
    fn the_top_speed_is_kept_per_interface() {
        let mut system = System::default();
        assert_eq!(system.top_speed(), None);
        for speed in [None, Some((5.0, 1.0)), Some((2.0, 3.0))] {
            system.apply(sample(Some(net("a", speed))));
        }
        assert_eq!(system.top_speed(), Some((5.0, 3.0)));
        system.apply(sample(Some(net("b", Some((1.0, 1.0))))));
        assert_eq!(system.top_speed(), Some((1.0, 1.0)));
        system.apply(sample(None));
        assert_eq!(system.top_speed(), None);
    }

    /// A directory that stands for `/`, removed when dropped.
    struct Root(std::path::PathBuf);

    impl Root {
        fn new(test: &str) -> Root {
            let dir = std::env::temp_dir().join(format!("hyprshell-system-{}-{test}", std::process::id()));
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

    fn stat(pid: i32, comm: &str, ticks: u64) -> String {
        format!("{pid} ({comm}) S 1 1 1 0 -1 0 0 0 0 0 {ticks} 0 0 0 20 0 2 0 500 0 3{}\n", " 0".repeat(28))
    }

    #[test]
    fn a_machine_with_nothing_gives_absent_values() {
        let root = Root::new("bare");
        let mut sampler = Sampler::at(&root.0, Gpu::Missing);
        for _ in 0..2 {
            assert_eq!(sampler.sample(Some(1)), Sample::default());
        }
    }

    #[test]
    fn two_samples_of_a_small_machine() {
        let root = Root::new("small");
        root.write("etc/passwd", "root:x:0:0::/:/bin/sh\n");
        root.write("proc/uptime", "65.0 9.0\n");
        root.write("proc/stat", "cpu  100 0 0 100 0 0 0 0\ncpu0 100 0 0 0 0 0 0 0\ncpu1 0 0 0 100 0 0 0 0\nintr 1\n");
        root.write("proc/7/stat", &stat(7, "old", 10));
        root.write("proc/7/cmdline", "/bin/old\0-v\0");
        root.write("proc/7/io", "read_bytes: 0\nwrite_bytes: 0\n");
        root.write("proc/self/mounts", "/dev/fake1 / ext4 rw 0 0\n");
        root.write("proc/diskstats", "8 1 fake1 0 0 0 0 0 0 0 0 0 0 0\n");
        root.write("sys/class/powercap/intel-rapl:0/name", "package-0\n");
        root.write("sys/class/powercap/intel-rapl:0/energy_uj", "1000000\n");
        root.write("sys/class/powercap/intel-rapl:0/max_energy_range_uj", "9000000\n");
        root.write("sys/devices/system/cpu/cpu1/topology/core_id", "4\n");
        root.write("sys/devices/system/cpu/cpu1/cpufreq/scaling_cur_freq", "3000000\n");
        root.write("sys/class/hwmon/hwmon0/name", "coretemp\n");
        root.write("sys/class/hwmon/hwmon0/temp5_label", "Core 4\n");
        root.write("sys/class/hwmon/hwmon0/temp5_input", "51000\n");
        let mut sampler = Sampler::at(&root.0, Gpu::Missing);
        let first = sampler.sample(Some(7));
        assert_eq!(first.machine.uptime, Some(65));
        assert_eq!((first.machine.cpu.load, first.machine.cpu.watts, first.machine.cpu.mhz), (None, None, Some(3000.0)));
        assert_eq!((first.machine.traffic, first.machine.disks[0].traffic), (None, None));
        let old = &first.processes[0];
        assert_eq!((&*old.name, &*old.command, old.cpu, old.age, old.threads), ("old", "-v", None, 60, 2));

        std::thread::sleep(std::time::Duration::from_millis(20));
        root.write("proc/stat", "cpu  150 0 0 150 0 0 0 0\ncpu0 125 0 0 25 0 0 0 0\ncpu1 25 0 0 125 0 0 0 0\nintr 1\n");
        root.write("proc/7/stat", &stat(7, "old", 30));
        root.write("proc/7/io", "read_bytes: 4096\nwrite_bytes: 0\n");
        root.write("proc/diskstats", "8 1 fake1 0 0 8 0 0 0 0 0 0 0 0\n");
        root.write("sys/class/powercap/intel-rapl:0/energy_uj", "2000000\n");
        let second = sampler.sample(Some(7)).machine;
        assert_eq!(second.cpu.load, Some(50.0));
        assert_eq!(second.cpu.threads.iter().map(|t| (t.id, t.load, t.temperature)).collect::<Vec<_>>(), [
            (0, Some(50.0), None),
            (1, Some(50.0), Some(51.0))
        ]);
        assert!(second.cpu.watts.unwrap() > 0.0);
        assert!(second.disks[0].traffic.unwrap().reads > 0.0);
        let traffic = second.traffic.unwrap();
        assert!(traffic.pid == 7 && traffic.reads > 0.0 && traffic.writes == 0.0);

        // Another process selected: its rate needs two samples of its own.
        root.write("proc/8/stat", &stat(8, "new", 30));
        root.write("proc/8/io", "read_bytes: 4096\nwrite_bytes: 0\n");
        root.write("proc/stat", "cpu  200 0 0 150 0 0 0 0\n");
        let third = sampler.sample(Some(8));
        assert_eq!(third.machine.traffic, None);
        let cpu = |pid| third.processes.iter().find(|p| p.pid == pid).unwrap().cpu;
        assert_eq!((cpu(7), cpu(8)), (Some(0.0), Some(60.0)));
    }

    #[test]
    fn the_traffic_of_a_process_shows_only_while_it_is_selected() {
        let mut system = System::default();
        let traffic = ProcessTraffic { pid: 7, reads: 1.0, writes: 2.0 };
        let mut s = sample(None);
        s.machine.traffic = Some(traffic);
        system.apply(s);
        assert_eq!(system.traffic(), None);
    }

    #[test]
    fn the_sampler_can_move_to_another_thread() {
        fn assert_send<T: Send>() {}
        assert_send::<Sampler>();
        assert_send::<Sample>();
    }
}

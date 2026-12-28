//! The system card while it is on screen: the machine's state, what the list
//! is scrolled to, and the view of it all as text and dots.

use crate::motion::{EASE, Pace, Tween};
use crate::system::{Act, Column, Disk, End, History, NICE_OPTIONS, Order, Process, Sample, Signal, System, lit, text};
use std::sync::Arc;
use std::time::Duration;

/// How many rows of the list are in sight.
pub const ROWS: usize = 13;
/// Two dots of a switch join in this time.
const JOIN_MS: u64 = 250;

#[derive(Clone, PartialEq, Debug)]
pub struct Panel {
    pub system: System,
    /// The first row in sight.
    scroll: usize,
    /// Which of `Signal::OPTIONS` the send button sends.
    signal: usize,
    /// The filter has the keyboard.
    pub typing: bool,
    /// What went wrong with the last order, until another process is chosen.
    trouble: Option<(i32, String)>,
    /// The switches tree, per core and reverse: 0 apart, 1 joined.
    pub joins: [Tween; 3],
    samples: u32,
    /// Made again after every change, not for every frame.
    pub view: Arc<SystemView>,
}

/// One column of a graph, or a meter: how many dots are lit, and whether they
/// are red.
pub type Dots = (u8, bool);

#[derive(Clone, PartialEq, Debug, Default)]
pub struct ThreadView {
    pub id: String,
    /// Of ten dots.
    pub meter: Dots,
    pub load: String,
    pub temperature: String,
}

/// A name, a value and a meter of thirty dots.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct BarRow {
    pub name: String,
    pub value: String,
    pub meter: Dots,
    /// A second line under the meter.
    pub line: String,
}

#[derive(Clone, PartialEq, Debug)]
pub struct RowView {
    pub pid: i32,
    pub depth: usize,
    pub name: Arc<str>,
    pub command: Arc<str>,
    pub threads: String,
    pub user: Arc<str>,
    pub memory: String,
    /// Of five dots.
    pub meter: u8,
    pub cpu: String,
    pub selected: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct DetailView {
    pub name: Arc<str>,
    pub line: String,
    pub nice: String,
    pub signal: &'static str,
    pub sure: Option<End>,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct SystemView {
    pub cpu: Vec<Dots>,
    /// `3.3 GHz, 59 °C, 61 W`.
    pub cpu_sub: String,
    /// `load`, `1.35 1.01 0.82`, `up`, ...
    pub cpu_facts: Vec<(&'static str, String)>,
    pub cpu_load: String,
    pub threads: Vec<ThreadView>,
    pub gpu: Vec<Dots>,
    pub gpu_sub: String,
    pub gpu_load: String,
    pub gpu_facts: Vec<(&'static str, String)>,
    pub memory: Vec<Dots>,
    pub memory_total: String,
    pub memory_rows: Vec<BarRow>,
    pub disks: Vec<BarRow>,
    pub down: Vec<Dots>,
    pub up: Vec<Dots>,
    pub net_sub: String,
    pub net_facts: Vec<(&'static str, String)>,
    /// `20 of 20`.
    pub count: String,
    /// Tree, per core, reverse.
    pub switches: [bool; 3],
    pub filter: String,
    pub sort: Column,
    pub rows: Vec<RowView>,
    /// Where the list is, from 0 to 1, and how much of it is in sight.
    pub thumb: Option<(f32, f32)>,
    pub detail: Option<DetailView>,
}

/// Dots per column of each graph: `graph()` calls of `systemPanel()`.
pub const CPU_DOTS: usize = 14;
pub const GPU_DOTS: usize = 9;
pub const MEMORY_DOTS: usize = 6;
pub const DOWN_DOTS: usize = 7;
pub const UP_DOTS: usize = 5;

/// Red from 90%.
fn column(value: f32, dots: usize) -> Dots {
    (lit(value, dots) as u8, value >= 0.9)
}

fn graph(history: &History, dots: usize, can_be_red: bool) -> Vec<Dots> {
    history.columns().map(|v| column(v.unwrap_or(0.0), dots)).map(|(n, red)| (n, red && can_be_red)).collect()
}

fn percent(v: Option<f32>) -> String {
    v.map_or(String::new(), |v| format!("{v:.0}%"))
}

/// `3.3 GHz, 59 °C`, without what the machine does not tell.
fn listed(parts: impl IntoIterator<Item = Option<String>>) -> String {
    parts.into_iter().flatten().collect::<Vec<_>>().join(", ")
}

impl Default for Panel {
    fn default() -> Self {
        let system = System::default();
        Panel {
            joins: [Tween::still(0.0); 3],
            view: Arc::default(),
            system,
            scroll: 0,
            signal: 0,
            typing: false,
            trouble: None,
            samples: 0,
        }
    }
}

impl Panel {
    /// A panel that opens again: the list is arranged as it was, the graphs
    /// start empty, because nobody looked meanwhile.
    pub fn again(old: Panel) -> Panel {
        let mut panel = Panel { joins: old.joins, signal: old.signal, ..Panel::default() };
        panel.system.table = old.system.table;
        panel.refresh(Duration::ZERO);
        panel
    }

    pub fn apply(&mut self, sample: Sample, now: Duration) {
        self.system.apply(sample);
        self.samples += 1;
        // Loads need two samples; then the busiest one is the first choice.
        if self.samples == 2 && self.system.table.selected().is_none() {
            self.system.table.suggest();
        }
        self.clamp();
        self.refresh(now);
    }

    fn clamp(&mut self) {
        self.scroll = self.scroll.min(self.system.table.rows().len().saturating_sub(ROWS));
    }

    pub fn scroll(&mut self, rows: isize) {
        self.scroll = self.scroll.saturating_add_signed(rows);
        self.clamp();
    }

    /// Bring the selected row into sight.
    fn follow(&mut self) {
        if let Some(row) = self.system.table.selected_row() {
            self.scroll = self.scroll.clamp((row + 1).saturating_sub(ROWS), row);
        }
        self.clamp();
    }

    /// Selects with `how` and follows the selection.
    pub fn select(&mut self, how: impl FnOnce(&mut crate::system::Table)) {
        how(&mut self.system.table);
        self.trouble = None;
        self.follow();
    }

    /// One of the three switches: tree, per core, reverse.
    pub fn switch(&mut self, which: usize, now: Duration, pace: Pace) {
        let table = &mut self.system.table;
        match which {
            0 => table.toggle_tree(),
            1 => table.toggle_per_core(),
            _ => table.toggle_reverse(),
        }
        self.join(now, pace);
    }

    /// A header does what it does to `reverse` too.
    pub fn click_column(&mut self, column: Column, now: Duration, pace: Pace) {
        self.system.table.click_column(column);
        self.join(now, pace);
    }

    fn join(&mut self, now: Duration, pace: Pace) {
        let t = &self.system.table;
        for (join, on) in self.joins.iter_mut().zip([t.tree(), t.per_core(), t.reverse()]) {
            let to = if on { 1.0 } else { 0.0 };
            join.retarget(to, now, 0, pace.decor(JOIN_MS), EASE);
        }
        self.clamp();
    }

    /// The next nice value: the option after the one the process has.
    pub fn renice(&self) -> Option<Order> {
        let nice = self.system.table.selected()?.nice;
        let at = NICE_OPTIONS.iter().position(|n| *n == nice).map_or(0, |i| (i + 1) % NICE_OPTIONS.len());
        self.system.table.renice(NICE_OPTIONS[at])
    }

    pub fn next_signal(&mut self) {
        self.signal = (self.signal + 1) % Signal::OPTIONS.len();
    }

    pub fn send(&self) -> Option<Order> {
        self.system.table.signal(Signal::OPTIONS[self.signal])
    }

    /// What became of an order. A nice value that was set shows at once.
    pub fn done(&mut self, order: Order, result: Result<(), String>) {
        let what = match order.act {
            Act::Signal(signal) => signal.name().to_string(),
            Act::Nice(nice) => format!("nice {nice}"),
        };
        self.trouble = result.err().map(|why| (order.pid, format!("{what}: {why}")));
    }

    pub fn refresh(&mut self, now: Duration) {
        self.view = Arc::new(self.derive(now));
    }

    fn derive(&self, now: Duration) -> SystemView {
        let s = &self.system;
        let m = &s.machine;
        let load = m.cpu.load_average.map(|l| ("load", l.map(|v| format!("{v:.2}")).join(" ")));
        let up = m.uptime.map(|u| ("up", text::duration(u)));
        let battery = m.battery.as_ref().map(|b| ("bat", format!("{:.0}%", b.percent)));
        let gpu = m.gpu.as_ref();
        let known = |name, value: Option<String>| value.map(|v| (name, v));
        let mhz = |v: u32| format!("{v} MHz");
        let per_cent = |v: u32| format!("{v}%");
        let gb = |bytes: u64| format!("{:.1} GB", bytes as f64 / 1_073_741_824.0);
        let flow = |v: u64| format!("{:.0} MB/s", v as f64 / 1_048_576.0);
        let gpu_facts = gpu.map_or(Vec::new(), |g| {
            [
                known("vram", g.vram.map(|(used, all)| format!("{:.1} of {:.0} GB", used as f64 / 1_073_741_824.0, all as f64 / 1_073_741_824.0))),
                known("core", g.core_mhz.map(mhz)),
                known("memory", g.memory_mhz.map(mhz)),
                known("fan", g.fan.map(per_cent)),
                known("encoder", g.encoder.map(per_cent)),
                known("decoder", g.decoder.map(per_cent)),
                known("pcie in", g.pcie_in.map(flow)),
                known("pcie out", g.pcie_out.map(flow)),
            ]
            .into_iter()
            .flatten()
            .collect()
        });
        let memory_rows = m.memory.map_or(Vec::new(), |mem| {
            let part = |bytes: u64, of: u64| bytes as f32 / of.max(1) as f32;
            // A lot of free memory is good news: only what is used turns red.
            let row = |name: &str, bytes: u64, red: bool| {
                let (n, hot) = column(part(bytes, mem.total), 30);
                BarRow { name: name.into(), value: gb(bytes), meter: (n, hot && red), line: String::new() }
            };
            let swap = mem.swap.map_or_else(
                || BarRow { name: "swap".into(), value: "none".into(), ..BarRow::default() },
                |s| BarRow {
                    name: "swap".into(),
                    value: format!("{:.1} of {:.0} GB", s.used as f64 / 1_073_741_824.0, s.total as f64 / 1_073_741_824.0),
                    meter: column(part(s.used, s.total), 30),
                    line: String::new(),
                },
            );
            vec![
                row("used", mem.used(), true),
                row("available", mem.available, false),
                row("cached", mem.cached, false),
                row("free", mem.free, false),
                swap,
            ]
        });
        let net = m.net.as_ref();
        let net_facts = net.map_or(Vec::new(), |n| {
            let rate = |v: Option<f64>| v.map_or(String::new(), text::rate);
            let top = s.top_speed();
            vec![
                ("down", rate(n.speed.map(|v| v.0))),
                ("top", rate(top.map(|v| v.0))),
                ("total", text::memory(n.down_total as f64)),
                ("up", rate(n.speed.map(|v| v.1))),
                ("top", rate(top.map(|v| v.1))),
                ("total", text::memory(n.up_total as f64)),
            ]
        });
        let table = &s.table;
        let total = table.rows().len();
        let selected = table.selected().map(|p| (p.pid, p.start));
        SystemView {
            cpu: graph(&s.cpu, CPU_DOTS, true),
            cpu_sub: listed([
                m.cpu.mhz.map(|v| format!("{:.1} GHz", v / 1000.0)),
                m.cpu.temperature.map(|v| format!("{v:.0} °C")),
                m.cpu.watts.map(|v| format!("{v:.0} W")),
            ]),
            cpu_facts: [load, up, battery].into_iter().flatten().collect(),
            cpu_load: percent(m.cpu.load),
            threads: m
                .cpu
                .threads
                .iter()
                .map(|t| ThreadView {
                    id: t.id.to_string(),
                    meter: column(t.load.unwrap_or(0.0) / 100.0, 10),
                    load: percent(t.load),
                    temperature: t.temperature.map_or(String::new(), |v| format!("{v:.0}°")),
                })
                .collect(),
            gpu: graph(&s.gpu, GPU_DOTS, true),
            gpu_sub: gpu.map_or_else(
                || "none that can be read".into(),
                |g| listed([Some(g.name.clone()), g.temperature.map(|v| format!("{v} °C")), g.watts.map(|v| format!("{v:.0} W"))]),
            ),
            gpu_load: percent(gpu.and_then(|g| g.load)),
            gpu_facts,
            memory: graph(&s.memory, MEMORY_DOTS, false),
            memory_total: m.memory.map_or(String::new(), |mem| gb(mem.total)),
            memory_rows,
            disks: m.disks.iter().map(disk).collect(),
            down: graph(&s.down, DOWN_DOTS, false),
            up: graph(&s.up, UP_DOTS, false),
            net_sub: net.map_or_else(|| "not connected".into(), |n| listed([Some(n.interface.clone()), n.address.map(|a| a.to_string())])),
            net_facts,
            count: format!("{total} of {}", table.total()),
            switches: [table.tree(), table.per_core(), table.reverse()],
            filter: table.filter().to_string(),
            sort: table.sort(),
            rows: table
                .rows()
                .skip(self.scroll)
                .take(ROWS)
                .map(|(p, depth)| RowView {
                    pid: p.pid,
                    depth,
                    name: p.name.clone(),
                    command: p.command.clone(),
                    threads: p.threads.to_string(),
                    user: p.user.clone(),
                    memory: text::memory(p.memory as f64),
                    // Twelve percent of the machine fills it, as in the reference.
                    meter: lit(p.cpu.unwrap_or(0.0) / 12.0, 5) as u8,
                    cpu: table.cpu(p).map_or(String::new(), |v| format!("{v:.1}")),
                    selected: Some((p.pid, p.start)) == selected,
                })
                .collect(),
            thumb: (total > ROWS).then(|| (self.scroll as f32 / total as f32, ROWS as f32 / total as f32)),
            detail: table.selected().map(|p| DetailView {
                name: p.name.clone(),
                line: self.detail(p),
                nice: p.nice.to_string(),
                signal: Signal::OPTIONS[self.signal].name(),
                sure: table.sure(now),
            }),
        }
    }

    /// `running for 54 min, parent cargo, reads 1.2 MB/s, writes 0`.
    fn detail(&self, p: &Process) -> String {
        if let Some((_, trouble)) = self.trouble.as_ref().filter(|(pid, _)| *pid == p.pid) {
            return trouble.clone();
        }
        let traffic = self.system.traffic();
        listed([
            Some(format!("{} for {}", p.state.name(), text::duration(p.age))),
            Some(format!("parent {}", self.system.table.parent().map_or("none", |p| &p.name))),
            traffic.map(|t| format!("reads {}", text::rate(t.reads))),
            traffic.map(|t| format!("writes {}", text::rate(t.writes))),
        ])
    }
}

fn disk(d: &Disk) -> BarRow {
    let traffic = d.traffic.map_or(String::new(), |t| {
        let mb = |v: f64| v / 1_048_576.0;
        format!(", reads {:.1}, writes {:.1} MB/s, busy {:.0}%", mb(t.reads), mb(t.writes), t.busy)
    });
    BarRow {
        name: d.path.clone(),
        value: format!("{} free", text::storage(d.free as f64)),
        meter: column(d.used as f32 / d.total.max(1) as f32, 30),
        line: format!("{} of {}{traffic}", text::storage(d.used as f64), text::storage(d.total as f64)),
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::system::{Cpu, Machine, Memory, State, Thread, Traffic};

    const GB: u64 = 1 << 30;

    pub fn process(pid: i32, cpu: f32) -> Process {
        Process {
            pid,
            start: pid as u64,
            name: format!("p{pid}").into(),
            command: "".into(),
            user: "ann".into(),
            threads: 2,
            memory: 300 << 20,
            cpu: Some(cpu),
            parent: 1,
            nice: 0,
            state: State::Running,
            age: 3240,
        }
    }

    pub fn sample(n: i32) -> Sample {
        Sample {
            machine: Machine {
                cpu: Cpu {
                    load: Some(95.0),
                    threads: vec![Thread { id: 0, load: Some(40.0), temperature: Some(51.2) }],
                    mhz: Some(3312.0),
                    temperature: Some(59.4),
                    watts: None,
                    load_average: Some([1.35, 1.0, 0.82]),
                },
                uptime: Some(273840),
                memory: Some(Memory { total: 100 * GB, available: 95 * GB, cached: 10 * GB, free: 85 * GB, swap: None }),
                disks: vec![Disk { path: "/".into(), total: 931 * GB, used: 885 * GB, free: 46 * GB, traffic: Some(Traffic { reads: 0.0, writes: 2097152.0, busy: 3.4 }) }],
                ..Machine::default()
            },
            processes: (1..=n).map(|pid| process(pid, pid as f32 / 10.0)).collect(),
        }
    }

    fn panel(n: i32) -> Panel {
        let mut p = Panel::default();
        p.apply(sample(n), Duration::ZERO);
        p.apply(sample(n), Duration::ZERO);
        p
    }

    #[test]
    fn everything_is_written_as_the_design_writes_it() {
        let v = panel(20).view;
        assert_eq!(v.cpu_sub, "3.3 GHz, 59 °C", "watts are absent, not zero");
        assert_eq!(v.cpu_facts, [("load", "1.35 1.00 0.82".to_string()), ("up", "3 d 4 h".to_string())]);
        assert_eq!((v.cpu.len(), v.cpu[75], v.cpu[0]), (76, (13, true), (0, false)));
        assert_eq!(v.threads[0], ThreadView { id: "0".into(), meter: (4, false), load: "40%".into(), temperature: "51°".into() });
        assert_eq!(v.memory_rows[1].meter, (29, false), "free memory is never red");
        assert_eq!((v.memory_rows[4].value.as_str(), v.memory_rows[4].meter), ("none", (0, false)));
        assert_eq!(v.disks[0].meter, (29, true));
        assert_eq!(v.disks[0].line, "885 GB of 931 GB, reads 0.0, writes 2.0 MB/s, busy 3%");
        assert_eq!(v.count, "20 of 20");
        assert_eq!(v.rows.len(), ROWS);
        assert_eq!((v.rows[0].pid, v.rows[0].selected, v.rows[0].memory.as_str()), (20, true, "300 MB"));
        assert_eq!(v.detail.as_ref().unwrap().line, "running for 54 min, parent p1");
    }

    #[test]
    fn the_list_follows_the_selection_and_the_wheel_leaves_it() {
        let mut p = panel(20);
        p.select(|t| t.last());
        p.refresh(Duration::ZERO);
        assert_eq!((p.view.rows[0].pid, p.view.rows[12].pid, p.view.rows[12].selected), (13, 1, true));
        assert_eq!(p.view.thumb, Some((0.35, 0.65)));
        p.scroll(-100);
        p.refresh(Duration::ZERO);
        assert_eq!(p.view.rows[0].pid, 20);
        assert!(p.view.detail.is_some(), "what is out of sight stays selected");
        p.select(|t| t.step(-1));
        p.refresh(Duration::ZERO);
        assert!(p.view.rows.iter().any(|r| r.selected));
        // Fewer processes than before: the list does not hang in the air.
        p.scroll(100);
        p.apply(sample(3), Duration::ZERO);
        assert_eq!((p.view.rows.len(), p.view.thumb), (3, None));
    }

    #[test]
    fn nice_goes_round_and_an_order_that_failed_says_why() {
        let mut p = panel(3);
        p.select(|t| t.first());
        let order = p.renice().unwrap();
        assert_eq!((order.pid, order.act), (3, Act::Nice(5)));
        p.done(order, Err("permission denied".into()));
        p.refresh(Duration::ZERO);
        assert_eq!(p.view.detail.as_ref().unwrap().line, "nice 5: permission denied");
        p.select(|t| t.step(1));
        p.refresh(Duration::ZERO);
        assert!(p.view.detail.as_ref().unwrap().line.starts_with("running"));
        p.next_signal();
        assert_eq!(p.send().unwrap().act, Act::Signal(Signal::Int));
    }

    #[test]
    fn a_panel_that_opens_again_keeps_the_arrangement_only() {
        let mut p = panel(20);
        p.click_column(Column::Pid, Duration::ZERO, Pace::DESIGN);
        let p = Panel::again(p);
        assert_eq!((p.view.sort, p.view.rows[0].pid), (Column::Pid, 1));
        assert_eq!(p.view.cpu[75], (0, false));
    }

    #[test]
    fn the_first_choice_of_the_panel_gets_no_orders() {
        let mut p = panel(3);
        assert!(p.view.rows[0].selected);
        assert_eq!((p.send(), p.renice()), (None, None));
        p.select(|t| t.first());
        assert_eq!(p.send().unwrap().pid, 3);
    }
}

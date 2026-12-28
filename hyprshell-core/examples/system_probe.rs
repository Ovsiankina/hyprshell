//! Prints what the system panel would show of this machine, then what the
//! sampling cost: `cargo run --release -p hyprshell-core --example system_probe [samples]`.
//! Reads only.

use hyprshell_core::system::{Sampler, System, text};
use std::time::{Duration, Instant};

/// User and system time of this process, all threads, in milliseconds.
fn cpu_ms() -> u64 {
    let time = std::fs::read_to_string("/proc/self/schedstat").expect("schedstat");
    let main: u64 = time.split(' ').next().unwrap().parse().unwrap();
    let others: u64 = std::fs::read_dir("/proc/self/task")
        .unwrap()
        .flatten()
        .filter(|t| t.file_name().to_str() != Some(&std::process::id().to_string()))
        .filter_map(|t| std::fs::read_to_string(t.path().join("schedstat")).ok()?.split(' ').next()?.parse::<u64>().ok())
        .sum();
    (main + others) / 1_000_000
}

fn main() {
    let samples: u32 = std::env::args().nth(1).map_or(30, |n| n.parse().expect("a number of samples"));
    let mut sampler = Sampler::new();
    let mut system = System::default();
    system.apply(sampler.sample(None));
    system.table.select(std::process::id() as i32);

    let (cpu, start) = (cpu_ms(), Instant::now());
    let mut slowest = Duration::ZERO;
    for _ in 0..samples {
        std::thread::sleep(Duration::from_secs(1));
        let began = Instant::now();
        let selected = system.table.selected().map(|p| p.pid);
        system.apply(sampler.sample(selected));
        slowest = slowest.max(began.elapsed());
    }
    let (spent, wall) = (cpu_ms() - cpu, start.elapsed());

    let m = &system.machine;
    println!("cpu      load {:?} mhz {:?} temp {:?} watts {:?}", m.cpu.load, m.cpu.mhz, m.cpu.temperature, m.cpu.watts);
    println!("         average {:?} up {:?} battery {:?}", m.cpu.load_average, m.uptime.map(text::duration), m.battery);
    for t in &m.cpu.threads {
        println!("  {:>3} {:?} {:?}", t.id, t.load, t.temperature);
    }
    println!("gpu      {:?}", m.gpu);
    if let Some(mem) = m.memory {
        let show = |bytes: u64| text::memory(bytes as f64);
        println!("memory   {} used {} available {} cached {} free {} swap {:?}", show(mem.total), show(mem.used()), show(mem.available), show(mem.cached), show(mem.free), mem.swap);
    }
    for d in &m.disks {
        println!("disk     {} {} of {}, {} free, {:?}", d.path, text::storage(d.used as f64), text::storage(d.total as f64), text::storage(d.free as f64), d.traffic);
    }
    println!("net      {:?} top {:?}", m.net, system.top_speed());
    println!("process  {} of {}", system.table.rows().len(), system.table.total());
    for (p, _) in system.table.rows().take(12) {
        println!("  {:>7} {:<16} {:>4} {:<8} {:>8} {:?} {}", p.pid, p.name, p.threads, p.user, text::memory(p.memory as f64), system.table.cpu(p), p.command.chars().take(50).collect::<String>());
    }
    println!("selected {:?}\n         parent {:?} traffic {:?}", system.table.selected(), system.table.parent().map(|p| &p.name), system.traffic());
    println!(
        "cost     {spent} ms cpu in {:.1} s: {:.2}% of one core, {:.1} ms per sample, slowest took {slowest:?}",
        wall.as_secs_f64(),
        spent as f64 / wall.as_millis() as f64 * 100.0,
        spent as f64 / f64::from(samples)
    );
}

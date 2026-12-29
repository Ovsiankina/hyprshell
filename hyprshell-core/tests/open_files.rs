//! A bar that hides drops its sampler, and one that shows makes another.

use hyprshell_core::vitals::{Sampler, Vital};

fn open_files() -> Vec<String> {
    let links = std::fs::read_dir("/proc/self/fd").unwrap().flatten().filter_map(|e| std::fs::read_link(e.path()).ok());
    let mut names: Vec<String> = links.map(|t| t.to_string_lossy().chars().filter(|c| !c.is_ascii_digit()).collect()).collect();
    names.sort();
    names
}

/// On a machine without NVIDIA's library there is nothing it could leave.
#[test]
fn a_sampler_that_is_gone_leaves_no_file_open() {
    let round = || {
        std::thread::spawn(|| {
            Sampler::new(&[Vital::Cpu, Vital::Gpu]).sample();
        })
        .join()
        .unwrap()
    };
    round();
    let before = open_files();
    (0..30).for_each(|_| round());
    assert_eq!(open_files(), before);
}

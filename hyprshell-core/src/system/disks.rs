//! Disks per mount: space from `statvfs`, traffic from `/proc/diskstats`.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, PartialEq, Debug)]
pub struct Disk {
    /// Where it is mounted.
    pub path: String,
    /// In bytes.
    pub total: u64,
    pub used: u64,
    /// What a user can still write; less than `total - used` where the file
    /// system keeps a reserve for root.
    pub free: u64,
    /// `None` on the first sample, or when the kernel does not count it.
    pub traffic: Option<Traffic>,
}

/// Since the last sample.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Traffic {
    /// Bytes per second.
    pub reads: f64,
    pub writes: f64,
    /// Percent of the time in which the device had work.
    pub busy: f32,
}

#[derive(PartialEq, Debug)]
struct Mount {
    source: String,
    path: String,
}

/// The mounts of `/proc/self/mounts` that are on a device, each device once,
/// at the place where it was mounted first.
// shortcut: devices only. A network share or zfs is not listed: `statvfs`
// can hang on the first, and the second has no line in diskstats.
fn parse_mounts(text: &str) -> Vec<Mount> {
    let mut mounts: Vec<Mount> = Vec::new();
    for line in text.lines() {
        let mut fields = line.split(' ');
        let (Some(source), Some(path)) = (fields.next(), fields.next()) else { continue };
        // Loops are images: snaps and iso files, always full.
        let disk = source.starts_with("/dev/") && !source.starts_with("/dev/loop");
        if disk && !mounts.iter().any(|m| m.source == source) {
            // The four characters the kernel escapes; the backslash last.
            let path = path.replace("\\040", " ").replace("\\011", "\t").replace("\\012", "\n").replace("\\134", "\\");
            mounts.push(Mount { source: source.to_string(), path });
        }
    }
    mounts
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Counters {
    read: u64,
    written: u64,
    busy_ms: u64,
}

/// The line of one device. `Documentation/admin-guide/iostats.rst` has the
/// fields; a sector is 512 bytes there, whatever the disk says.
fn counters(diskstats: &str, device: &str) -> Option<Counters> {
    diskstats.lines().find_map(|line| {
        let mut fields = line.split_ascii_whitespace().skip(2);
        if fields.next()? != device {
            return None;
        }
        let f: Vec<u64> = fields.map_while(|f| f.parse().ok()).collect();
        Some(Counters { read: f.get(2)? * 512, written: f.get(6)? * 512, busy_ms: *f.get(9)? })
    })
}

impl Counters {
    fn since(&self, before: &Counters, elapsed: f64) -> Option<Traffic> {
        if elapsed <= 0.0 {
            return None;
        }
        Some(Traffic {
            reads: self.read.checked_sub(before.read)? as f64 / elapsed,
            writes: self.written.checked_sub(before.written)? as f64 / elapsed,
            busy: (self.busy_ms.checked_sub(before.busy_ms)? as f64 / elapsed / 10.0).min(100.0) as f32,
        })
    }
}

#[derive(Debug)]
pub(super) struct Source {
    root: PathBuf,
    /// By device.
    before: HashMap<String, Counters>,
}

impl Source {
    pub fn new(root: &Path) -> Source {
        Source { root: root.to_path_buf(), before: HashMap::new() }
    }

    pub fn sample(&mut self, elapsed: Option<f64>) -> Vec<Disk> {
        let read = |file: &str| fs::read_to_string(self.root.join(file)).unwrap_or_default();
        let stats = read("proc/diskstats");
        let mut disks = Vec::new();
        let mut now = HashMap::new();
        for mount in parse_mounts(&read("proc/self/mounts")) {
            let Ok(space) = rustix::fs::statvfs(self.root.join(mount.path.trim_start_matches('/'))) else { continue };
            // `/dev/mapper/home` is a link to `/dev/dm-0`, the name in diskstats.
            let device = fs::canonicalize(&mount.source).unwrap_or(PathBuf::from(&mount.source));
            let device = device.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let counted = counters(&stats, &device);
            let traffic = counted
                .zip(self.before.get(&device))
                .zip(elapsed)
                .and_then(|((now, before), elapsed)| now.since(before, elapsed));
            if let Some(counted) = counted {
                now.insert(device, counted);
            }
            disks.push(Disk {
                path: mount.path,
                total: space.f_blocks * space.f_frsize,
                used: space.f_blocks.saturating_sub(space.f_bfree) * space.f_frsize,
                free: space.f_bavail * space.f_frsize,
                traffic,
            });
        }
        self.before = now;
        disks
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_disk_is_listed_once_and_only_when_it_is_one() {
        let mounts = parse_mounts(
            "/dev/nvme0n1p5 / xfs rw 0 0\ndevtmpfs /dev devtmpfs rw 0 0\nportal /run/user/1000/doc fuse.portal rw 0 0\n\
             /dev/sda1 /mnt/my\\040data ntfs3 rw 0 0\n/dev/nvme0n1p5 /home xfs rw 0 0\n\
             /dev/loop0 /snap/x squashfs ro 0 0\nbroken\n",
        );
        assert_eq!(
            mounts,
            [
                Mount { source: "/dev/nvme0n1p5".into(), path: "/".into() },
                Mount { source: "/dev/sda1".into(), path: "/mnt/my data".into() }
            ]
        );
    }

    const STATS: &str = "   8       1 sda1 48841 0 740576 466587 0 0 0 0 0 91368 466587 0 0 0 0 0 0\n \
                         259       5 nvme0n1p5 388854 3063 1000 118526 507098 48425 2000 2924474 0 5000 3043001 0 0 0 0 0 0\n";

    #[test]
    fn counters_of_one_device() {
        assert_eq!(counters(STATS, "nvme0n1p5"), Some(Counters { read: 512_000, written: 1_024_000, busy_ms: 5000 }));
        assert_eq!(counters(STATS, "nvme0n1"), None);
    }

    #[test]
    fn rates_are_per_second() {
        let a = Counters { read: 0, written: 100, busy_ms: 1000 };
        let b = Counters { read: 4000, written: 300, busy_ms: 2000 };
        assert_eq!(b.since(&a, 2.0), Some(Traffic { reads: 2000.0, writes: 100.0, busy: 50.0 }));
        // A little over the second is still a full second.
        assert_eq!(b.since(&a, 0.99).unwrap().busy, 100.0);
        assert_eq!(a.since(&b, 1.0), None);
        assert_eq!(b.since(&a, 0.0), None);
    }
}

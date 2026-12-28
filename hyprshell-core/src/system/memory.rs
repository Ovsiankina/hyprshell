//! Memory from `/proc/meminfo`, in bytes.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Swap {
    pub total: u64,
    pub used: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Memory {
    pub total: u64,
    /// What programs can still get: free memory and most of the cache.
    pub available: u64,
    /// Files, buffers and what the kernel gives back when asked, as `free` counts it.
    pub cached: u64,
    pub free: u64,
    /// `None` on a machine without swap.
    pub swap: Option<Swap>,
}

impl Memory {
    pub fn used(&self) -> u64 {
        self.total.saturating_sub(self.available)
    }
}

pub(super) fn parse_meminfo(text: &str) -> Option<Memory> {
    let get = |key: &str| {
        let value = text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(':'))?;
        Some(value.split_whitespace().next()?.parse::<u64>().ok()? * 1024)
    };
    Some(Memory {
        total: get("MemTotal")?,
        available: get("MemAvailable")?,
        cached: ["Buffers", "Cached", "SReclaimable"].iter().filter_map(|key| get(key)).sum(),
        free: get("MemFree")?,
        swap: get("SwapTotal")
            .filter(|total| *total > 0)
            .and_then(|total| Some(Swap { total, used: total.saturating_sub(get("SwapFree")?) })),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_the_panel_shows() {
        let text = "MemTotal: 1000 kB\nMemFree: 200 kB\nMemAvailable: 600 kB\nBuffers: 30 kB\nCached: 300 kB\n\
                    SwapCached: 7 kB\nSReclaimable: 70 kB\nSwapTotal: 100 kB\nSwapFree: 75 kB\n";
        let m = parse_meminfo(text).unwrap();
        let kb = |n: u64| n * 1024;
        assert_eq!((m.total, m.available, m.free, m.cached), (kb(1000), kb(600), kb(200), kb(400)));
        assert_eq!(m.used(), kb(400));
        assert_eq!(m.swap, Some(Swap { total: kb(100), used: kb(25) }));
    }

    #[test]
    fn a_machine_without_swap_has_none() {
        let m = parse_meminfo("MemTotal: 9 kB\nMemFree: 1 kB\nMemAvailable: 2 kB\nSwapTotal: 0 kB\nSwapFree: 0 kB\n");
        assert_eq!(m.unwrap().swap, None);
        assert_eq!(parse_meminfo("MemTotal: 9 kB\n"), None);
    }
}

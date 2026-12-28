//! Cpu load from `/proc/stat`: the difference of two samples of the first
//! line. Fields are in `man 5 proc_stat`.

/// The counters of the `cpu` line that the load needs, in clock ticks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CpuTimes {
    /// Everything but idle and iowait.
    pub busy: u64,
    pub total: u64,
}

impl CpuTimes {
    /// Parse the whole of `/proc/stat`. `None` when it has no `cpu` line with
    /// at least user, nice, system and idle.
    pub fn parse(stat: &str) -> Option<CpuTimes> {
        CpuTimes::parse_fields(stat.lines().find_map(|l| l.strip_prefix("cpu "))?)
    }

    /// The `cpu0`, `cpu1`, ... lines: one per thread that is online.
    pub fn parse_threads(stat: &str) -> Vec<(usize, CpuTimes)> {
        let thread = |line: &str| {
            let (id, fields) = line.strip_prefix("cpu")?.split_once(' ')?;
            Some((id.parse().ok()?, CpuTimes::parse_fields(fields)?))
        };
        // They are at the top; the interrupts below are most of the file.
        stat.lines().take_while(|l| l.starts_with("cpu")).filter_map(thread).collect()
    }

    fn parse_fields(line: &str) -> Option<CpuTimes> {
        let fields: Vec<u64> = line.split_whitespace().map(|f| f.parse().ok()).collect::<Option<_>>()?;
        if fields.len() < 4 {
            return None;
        }
        // user nice system idle iowait irq softirq steal. Guest and guest_nice
        // follow, and the kernel has already added them to user and nice.
        let total: u64 = fields.iter().take(8).sum();
        let idle = fields[3] + fields.get(4).copied().unwrap_or(0);
        Some(CpuTimes { busy: total - idle, total })
    }

    /// Load in percent since `earlier`. `None` when no time has passed or the
    /// counters went backwards.
    pub fn load_since(&self, earlier: &CpuTimes) -> Option<f32> {
        let total = self.total.checked_sub(earlier.total).filter(|t| *t > 0)?;
        let busy = self.busy.checked_sub(earlier.busy)?;
        Some((100.0 * busy as f64 / total as f64).min(100.0) as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Two reads of this machine one second apart (24 threads, 2026-12-28).
    const A: &str = "cpu  1285037 143883 400478 57804410 35592 142030 19283 0 0 0\n\
                     cpu0 89443 12848 29898 2318837 2241 2875 5392 0 0 0\n\
                     intr 1 2 3\nctxt 5\n";
    const B: &str = "cpu  1285045 143883 400480 57806777 35592 142033 19283 0 0 0\n";

    #[test]
    fn parses_a_line_per_thread() {
        let threads = CpuTimes::parse_threads(A);
        assert_eq!(threads.len(), 1);
        assert_eq!(threads[0].0, 0);
        assert_eq!(threads[0].1.total, 89443 + 12848 + 29898 + 2318837 + 2241 + 2875 + 5392);
        assert_eq!(CpuTimes::parse_threads(""), []);
    }

    #[test]
    fn parses_the_aggregate_line() {
        let a = CpuTimes::parse(A).unwrap();
        // user + nice + system + irq + softirq + steal
        assert_eq!(a.busy, 1285037 + 143883 + 400478 + 142030 + 19283);
        assert_eq!(a.total, a.busy + 57804410 + 35592);
    }

    #[test]
    fn load_is_the_busy_share_of_the_difference() {
        let (a, b) = (CpuTimes::parse(A).unwrap(), CpuTimes::parse(B).unwrap());
        // 13 busy ticks of 2380.
        let load = b.load_since(&a).unwrap();
        assert!((load - 100.0 * 13.0 / 2380.0).abs() < 1e-4, "{load}");
    }

    #[test]
    fn guest_time_is_not_counted_twice() {
        // The kernel already includes guest in user and guest_nice in nice.
        let t = CpuTimes::parse("cpu 100 10 0 890 0 0 0 0 60 5\n").unwrap();
        assert_eq!((t.busy, t.total), (110, 1000));
    }

    #[test]
    fn an_old_kernel_with_four_fields_still_parses() {
        let t = CpuTimes::parse("cpu 1 2 3 4\n").unwrap();
        assert_eq!((t.busy, t.total), (6, 10));
    }

    #[test]
    fn no_load_without_a_usable_line() {
        assert_eq!(CpuTimes::parse(""), None);
        assert_eq!(CpuTimes::parse("cpu0 1 2 3 4\n"), None);
        assert_eq!(CpuTimes::parse("cpu 1 2 3\n"), None);
        assert_eq!(CpuTimes::parse("cpu 1 x 3 4\n"), None);
    }

    #[test]
    fn no_load_when_no_time_passed_or_time_ran_backwards() {
        let a = CpuTimes { busy: 10, total: 100 };
        assert_eq!(a.load_since(&a), None);
        assert_eq!(a.load_since(&CpuTimes { busy: 20, total: 200 }), None);
        assert_eq!(CpuTimes { busy: 5, total: 200 }.load_since(&a), None);
    }

    #[test]
    fn a_fully_busy_second_is_100() {
        let a = CpuTimes { busy: 10, total: 100 };
        assert_eq!(CpuTimes { busy: 110, total: 200 }.load_since(&a), Some(100.0));
    }
}

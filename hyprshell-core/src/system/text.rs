//! Amounts as the panel writes them: `mb`, `gb`, `rate` and `dur` of
//! `docs/design/reference/src/6-system-game.js`. A unit is 1024 of the one below.

const KB: f64 = 1024.0;
const MB: f64 = KB * 1024.0;
const GB: f64 = MB * 1024.0;

/// Memory, and the network's totals: `286 MB`, `11.8 GB`.
pub fn memory(bytes: f64) -> String {
    let mb = bytes / MB;
    if mb >= 999.5 { format!("{:.1} GB", bytes / GB) } else { format!("{mb:.0} MB") }
}

/// Space on a disk: `0.3 GB`, `412 GB`, `1.5 TB`.
pub fn storage(bytes: f64) -> String {
    let gb = bytes / GB;
    if gb >= 999.5 {
        format!("{:.1} TB", gb / 1024.0)
    } else if gb < 9.95 {
        format!("{gb:.1} GB")
    } else {
        format!("{gb:.0} GB")
    }
}

/// Bytes per second: `0`, `655 KB/s`, `48.2 MB/s`.
pub fn rate(bytes: f64) -> String {
    let mb = bytes / MB;
    if mb >= 1.0 {
        format!("{mb:.1} MB/s")
    } else if mb < 0.001 {
        "0".to_string()
    } else {
        format!("{:.0} KB/s", bytes / KB)
    }
}

/// Seconds: `54 min`, `2 h 1 min`, `3 d 4 h`.
pub fn duration(seconds: u64) -> String {
    let (days, hours, minutes) = (seconds / 86400, seconds % 86400 / 3600, seconds % 3600 / 60);
    match (days, hours) {
        (0, 0) => format!("{minutes} min"),
        (0, _) => format!("{hours} h {minutes} min"),
        _ => format!("{days} d {hours} h"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MB: f64 = 1048576.0;

    #[test]
    fn memory_in_mb_then_gb() {
        assert_eq!(memory(286.4 * MB), "286 MB");
        assert_eq!(memory(999.4 * MB), "999 MB");
        assert_eq!(memory(999.6 * MB), "1.0 GB", "never 1000 MB");
        assert_eq!(memory(11.8 * 1024.0 * MB), "11.8 GB");
    }

    #[test]
    fn storage_in_gb_then_tb() {
        let gb = 1024.0 * MB;
        assert_eq!(storage(0.3 * gb), "0.3 GB");
        assert_eq!(storage(412.4 * gb), "412 GB");
        assert_eq!(storage(1571.0 * gb), "1.5 TB");
    }

    #[test]
    fn rates() {
        assert_eq!(rate(0.0), "0");
        assert_eq!(rate(700.0), "0");
        assert_eq!(rate(2000.0), "2 KB/s");
        assert_eq!(rate(0.64 * MB), "655 KB/s");
        assert_eq!(rate(48.2 * MB), "48.2 MB/s");
    }

    #[test]
    fn durations_have_two_units() {
        assert_eq!(duration(59), "0 min");
        assert_eq!(duration(54 * 60), "54 min");
        assert_eq!(duration(3600 * 2 + 60), "2 h 1 min");
        assert_eq!(duration(273840), "3 d 4 h");
    }
}

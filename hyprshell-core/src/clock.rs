//! Wall-clock time, and the sleep until the next minute.
//! Pure functions over a `ClockTime` so tests never touch the real clock.

use chrono::Timelike;
use std::time::Duration;

const NANOS_PER_SEC: u64 = 1_000_000_000;

/// Local wall-clock time of day.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ClockTime {
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    pub nanos: u32,
}

impl ClockTime {
    pub fn now() -> Self {
        Self::from(chrono::Local::now().time())
    }

    pub const fn hms(hour: u32, minute: u32, second: u32) -> Self {
        Self { hour, minute, second, nanos: 0 }
    }

    /// Nanoseconds elapsed since midnight.
    fn since_midnight(self) -> u64 {
        u64::from(self.hour) * 3600 * NANOS_PER_SEC
            + u64::from(self.minute) * 60 * NANOS_PER_SEC
            + u64::from(self.second) * NANOS_PER_SEC
            + u64::from(self.nanos)
    }

    /// Time until the next whole minute (never zero).
    pub fn until_next_minute(self) -> Duration {
        let minute = 60 * NANOS_PER_SEC;
        let into = self.since_midnight() % minute;
        Duration::from_nanos(minute - into)
    }
}

impl From<chrono::NaiveTime> for ClockTime {
    fn from(t: chrono::NaiveTime) -> Self {
        Self {
            hour: t.hour(),
            minute: t.minute(),
            // chrono folds leap seconds into nanosecond >= 1e9; clamp them away.
            second: t.second().min(59),
            nanos: t.nanosecond().min(NANOS_PER_SEC as u32 - 1),
        }
    }
}

/// What Quickshell showed over the clock. Nothing draws it yet.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ClockCard {
    /// `monday 28 december 2026`.
    pub date: String,
    /// `up 6 h 20 min`, empty in the first minute.
    pub uptime: String,
    /// The first five tasks that are not done, and how many more there are.
    pub tasks: Vec<String>,
    pub more: usize,
}

impl ClockCard {
    /// `uptime` in seconds, the first number of `/proc/uptime`.
    pub fn of(date: chrono::NaiveDate, uptime: u64, tasks: &[crate::agenda::Task]) -> Self {
        let open: Vec<&str> = tasks.iter().filter(|t| !t.done).map(|t| t.text.as_str()).collect();
        Self {
            date: date.format("%A %-d %B %Y").to_string().to_lowercase(),
            uptime: crate::lock::uptime(uptime),
            tasks: open.iter().take(5).map(|t| t.to_string()).collect(),
            more: open.len().saturating_sub(5),
        }
    }
}

/// Today's date in local time.
pub fn today() -> chrono::NaiveDate {
    chrono::Local::now().date_naive()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn until_the_next_minute() {
        let t = ClockTime { hour: 1, minute: 2, second: 3, nanos: 250_000_000 };
        assert_eq!(t.until_next_minute(), Duration::from_millis(56_750));
        let exact = ClockTime::hms(1, 2, 0);
        assert_eq!(exact.until_next_minute(), Duration::from_secs(60));
    }

    #[test]
    fn the_card_has_five_tasks_that_are_not_done() {
        let task = |i: usize| crate::agenda::Task { text: format!("t{i}"), done: i == 0 };
        let tasks: Vec<_> = (0..8).map(task).collect();
        let c = ClockCard::of(chrono::NaiveDate::from_ymd_opt(2026, 12, 28).unwrap(), 6 * 3600 + 20 * 60, &tasks);
        assert_eq!((c.date.as_str(), c.uptime.as_str()), ("monday 28 december 2026", "up 6 h 20 min"));
        assert_eq!((c.tasks.join(" "), c.more), ("t1 t2 t3 t4 t5".into(), 2));
    }
}

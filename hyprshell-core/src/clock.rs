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
}

//! The stopwatch, with laps. Running, it is only the moment it started, so it
//! goes on over a restart and needs nothing while nobody looks. It lives in
//! `agenda.toml`.

use crate::agenda::unix_ms;
use serde::{Deserialize, Serialize};
use std::time::SystemTime;

#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Stopwatch {
    /// What ran before it was last started.
    before_ms: u64,
    /// When that was, in unix time, while it runs.
    since_ms: Option<u64>,
    /// The whole time at each lap, oldest first.
    laps: Vec<u64>,
}

/// `03:12.4`. Minutes go on past 60.
pub fn face(ms: u64) -> String {
    let s = ms / 1000;
    format!("{:02}:{:02}.{}", s / 60, s % 60, ms / 100 % 10)
}

impl Stopwatch {
    pub fn running(&self) -> bool {
        self.since_ms.is_some()
    }

    /// Not at zero.
    pub fn live(&self) -> bool {
        self.running() || self.before_ms > 0
    }

    pub fn ms(&self, now: SystemTime) -> u64 {
        self.before_ms + self.since_ms.map_or(0, |since| unix_ms(now).saturating_sub(since))
    }

    pub(crate) fn start(&mut self, now: SystemTime) {
        self.since_ms.get_or_insert(unix_ms(now));
    }

    pub(crate) fn stop(&mut self, now: SystemTime) {
        self.before_ms = self.ms(now);
        self.since_ms = None;
    }

    /// No lap while it stands.
    pub(crate) fn lap(&mut self, now: SystemTime) {
        if self.running() {
            self.laps.push(self.ms(now));
        }
    }

    /// The number of each lap, from 1, and how long it took; newest first.
    pub fn laps(&self) -> impl Iterator<Item = (usize, String)> {
        self.laps.iter().enumerate().rev().map(|(i, at)| {
            let last = if i > 0 { self.laps[i - 1] } else { 0 };
            // The clock may have been set back between the two.
            (i + 1, face(at.saturating_sub(last)))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agenda::tests::{MIN, at};

    #[test]
    fn it_runs_stops_and_goes_on() {
        let mut w = Stopwatch::default();
        assert!(!w.live());
        w.start(at(0));
        assert_eq!(face(w.ms(at(MIN + 2_345))), "01:02.3");
        w.start(at(MIN));
        w.stop(at(MIN + 2_345));
        assert_eq!(face(w.ms(at(90 * MIN))), "01:02.3", "starting twice is starting once");
        assert!(w.live() && !w.running());
        w.start(at(90 * MIN));
        assert_eq!(face(w.ms(at(165 * MIN))), "76:02.3");
    }

    #[test]
    fn a_lap_is_the_time_since_the_last_one() {
        let mut w = Stopwatch::default();
        w.lap(at(0));
        assert_eq!(w.laps().count(), 0, "it does not run");
        w.start(at(0));
        w.lap(at(31_000));
        w.lap(at(72_500));
        assert_eq!(w.laps().collect::<Vec<_>>(), [(2, "00:41.5".into()), (1, "00:31.0".into())]);
    }

    #[test]
    fn a_clock_set_back_takes_nothing_away() {
        let mut w = Stopwatch::default();
        w.start(at(MIN));
        w.stop(at(0));
        assert_eq!(w.ms(at(0)), 0);
    }
}

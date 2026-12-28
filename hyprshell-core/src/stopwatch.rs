//! The stopwatch, with laps. Running, it is only the moment it started, so it
//! goes on over a restart and needs nothing while nobody looks. It lives in
//! `agenda.toml`.

use crate::agenda::{Go, own_note, unix_ms};
use crate::notify::Note;
use crate::state::State;
use serde::{Deserialize, Serialize};
use std::time::SystemTime;

const NOTE: u32 = u32::MAX - 2;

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

#[derive(Clone, PartialEq, Debug)]
pub struct StopwatchView {
    /// `03:12`, and `45` hundredths. Minutes go on past 60.
    pub face: (String, String),
    pub running: bool,
    /// Newest first.
    pub laps: Vec<LapView>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct LapView {
    /// From 1.
    pub number: usize,
    /// The whole time, `03:12.45`, and since the lap before, `+01:02.30`.
    pub at: String,
    pub split: String,
}

fn face(ms: u64) -> (String, String) {
    let s = ms / 1000;
    (format!("{:02}:{:02}", s / 60, s % 60), format!("{:02}", ms / 10 % 100))
}

fn exact(ms: u64) -> String {
    let (face, hundredths) = face(ms);
    format!("{face}.{hundredths}")
}

impl Stopwatch {
    pub fn running(&self) -> bool {
        self.since_ms.is_some()
    }

    fn ms(&self, now: SystemTime) -> u64 {
        self.before_ms + self.since_ms.map_or(0, |since| unix_ms(now).saturating_sub(since))
    }

    fn start(&mut self, now: SystemTime) {
        self.since_ms.get_or_insert(unix_ms(now));
    }

    fn stop(&mut self, now: SystemTime) {
        self.before_ms = self.ms(now);
        self.since_ms = None;
    }

    /// `false`, and no lap, while it stands.
    fn lap(&mut self, now: SystemTime) -> bool {
        if self.running() {
            self.laps.push(self.ms(now));
        }
        self.running()
    }

    fn laps(&self) -> impl Iterator<Item = LapView> {
        self.laps.iter().enumerate().rev().map(|(i, at)| {
            let last = if i > 0 { self.laps[i - 1] } else { 0 };
            // The clock may have been set back between the two.
            LapView { number: i + 1, at: exact(*at), split: format!("+{}", exact(at.saturating_sub(last))) }
        })
    }

    pub fn view(&self, now: SystemTime) -> StopwatchView {
        StopwatchView { face: face(self.ms(now)), running: self.running(), laps: self.laps().collect() }
    }
}

impl State {
    /// From a command or a hand; the note says what came of it to somebody
    /// who does not see the face.
    pub fn stopwatch(&mut self, go: Go) -> Note {
        let (now, w) = (self.unix, &mut self.agenda.stopwatch);
        match go {
            Go::Start => w.start(now),
            Go::Stop => w.stop(now),
            Go::Reset => *w = Stopwatch::default(),
        }
        let time = exact(w.ms(now));
        let (title, body) = match go {
            Go::Start => ("it runs".into(), if w.ms(now) == 0 { String::new() } else { format!("from {time}") }),
            Go::Stop => (time, w.laps().map(|l| format!("{}. {}", l.number, l.split)).collect::<Vec<_>>().join(", ")),
            Go::Reset => ("back to zero".into(), String::new()),
        };
        own_note("stopwatch", NOTE, title, body, now)
    }

    pub fn lap(&mut self) -> Note {
        let (now, w) = (self.unix, &mut self.agenda.stopwatch);
        let (title, body) = match (w.lap(now), w.laps().next()) {
            (true, Some(lap)) => (format!("lap {}: {}", lap.number, lap.at), lap.split),
            _ => ("it does not run".into(), String::new()),
        };
        own_note("stopwatch", NOTE, title, body, now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agenda::tests::{MIN, at, state};

    #[test]
    fn it_runs_stops_goes_on_and_starts_over() {
        let mut s = state();
        let said = |n: Note| (n.title, n.body);
        assert_eq!(said(s.stopwatch(Go::Start)), ("it runs".into(), String::new()));
        s.unix = at(MIN + 2_345);
        assert_eq!(s.agenda.stopwatch.view(s.unix).face, ("01:02".into(), "34".into()));
        s.stopwatch(Go::Start);
        assert_eq!(said(s.stopwatch(Go::Stop)).0, "01:02.34", "starting twice is starting once");
        s.unix = at(90 * MIN);
        assert_eq!(said(s.stopwatch(Go::Start)).1, "from 01:02.34");
        s.unix = at(165 * MIN);
        let v = s.agenda.stopwatch.view(s.unix);
        assert_eq!((v.face.0.as_str(), v.running), ("76:02", true));
        s.stopwatch(Go::Reset);
        assert_eq!(s.agenda.stopwatch, Stopwatch::default());
    }

    #[test]
    fn laps_say_the_whole_time_and_the_split() {
        let mut s = state();
        assert_eq!(s.lap().title, "it does not run");
        assert!(s.agenda.stopwatch.laps.is_empty());
        s.stopwatch(Go::Start);
        s.unix = at(31_000);
        s.lap();
        s.unix = at(72_500);
        let note = s.lap();
        assert_eq!((note.title.as_str(), note.body.as_str()), ("lap 2: 01:12.50", "+00:41.50"));
        let laps = s.agenda.stopwatch.view(s.unix).laps;
        assert_eq!((laps[0].number, laps[1].split.as_str()), (2, "+00:31.00"));
        assert_eq!(s.stopwatch(Go::Stop).body, "2. +00:41.50, 1. +00:31.00");
    }

    #[test]
    fn a_clock_set_back_takes_nothing_away() {
        let mut s = state();
        s.unix = at(MIN);
        s.stopwatch(Go::Start);
        s.unix = at(0);
        assert_eq!(s.stopwatch(Go::Stop).title, "00:00.00");
    }
}

//! The pomodoro: four rounds of focus and break, the last break a long one. A
//! round that is over waits: nothing starts by itself. A running one is a
//! [`Timer`], so it goes on over a restart. It lives in `agenda.toml`.

use crate::agenda::Timer;
use crate::config::Rhythm;
use serde::{Deserialize, Serialize};
use std::time::SystemTime;

/// How often there is a focus before the long break.
pub const ROUNDS: u32 = 4;

#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Pomodoro {
    /// Even is a focus, odd the break after it, the last one the long break.
    step: u32,
    pub timer: Timer,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Focus,
    Break,
    LongBreak,
}

impl Phase {
    fn of(step: u32) -> Self {
        match step {
            _ if step.is_multiple_of(2) => Phase::Focus,
            _ if step + 1 == 2 * ROUNDS => Phase::LongBreak,
            _ => Phase::Break,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Phase::Focus => "focus",
            Phase::Break => "break",
            Phase::LongBreak => "long break",
        }
    }

    pub const fn over(self) -> &'static str {
        match self {
            Phase::Focus => "focus is over",
            Phase::Break => "break is over",
            Phase::LongBreak => "long break is over",
        }
    }

    /// The button that begins it.
    pub const fn start(self) -> &'static str {
        match self {
            Phase::Focus => "start focus",
            Phase::Break | Phase::LongBreak => "start break",
        }
    }

    pub const fn minutes(self, rhythm: Rhythm) -> u32 {
        let [focus, short, long] = rhythm.minutes();
        match self {
            Phase::Focus => focus,
            Phase::Break => short,
            Phase::LongBreak => long,
        }
    }
}

impl Pomodoro {
    pub fn phase(&self) -> Phase {
        Phase::of(self.step)
    }

    pub fn next(&self) -> Phase {
        Phase::of((self.step + 1) % (2 * ROUNDS))
    }

    /// The round it is in, from 0.
    pub fn round(&self) -> u32 {
        self.step / 2
    }

    /// Its end came, and nobody has begun the next one.
    pub fn over(&self) -> bool {
        self.timer.over()
    }

    /// Not at the very start.
    pub fn live(&self) -> bool {
        self.step > 0 || !self.timer.fresh()
    }

    fn turn(&mut self, step: u32, rhythm: Rhythm) {
        self.step = step % (2 * ROUNDS);
        self.timer.set(self.phase().minutes(rhythm));
    }

    /// Or go on; after the end of a round it is the next one that starts.
    pub(crate) fn start(&mut self, now: SystemTime, rhythm: Rhythm) {
        if self.over() {
            self.turn(self.step + 1, rhythm);
        }
        self.timer.start(now);
    }

    /// The next round, running if this one ran.
    pub(crate) fn skip(&mut self, now: SystemTime, rhythm: Rhythm) {
        let ran = self.timer.running();
        self.turn(self.step + 1, rhythm);
        if ran {
            self.timer.start(now);
        }
    }

    pub(crate) fn reset(&mut self, rhythm: Rhythm) {
        self.turn(0, rhythm);
    }

    /// Another rhythm: a round that stands gets its new length, one that runs
    /// keeps the old one.
    pub(crate) fn fit(&mut self, rhythm: Rhythm) {
        if !self.timer.running() && !self.over() {
            self.turn(self.step, rhythm);
        }
    }

    /// What the file had: the rhythm may have changed since.
    pub(crate) fn put_right(&mut self) {
        self.step %= 2 * ROUNDS;
        self.timer.put_right();
    }

    /// One that has not begun is as long as the config says.
    pub(crate) fn tune(&mut self, rhythm: Rhythm) {
        if self.timer.fresh() {
            self.turn(self.step, rhythm);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agenda::tests::{MIN, at};

    fn said(p: &Pomodoro, ms: u64) -> (String, Phase, u32) {
        (p.timer.face(at(ms)), p.phase(), p.round() + 1)
    }

    #[test]
    fn a_round_that_is_over_waits_and_the_last_break_is_long() {
        let (r, mut p, mut now) = (Rhythm::default(), Pomodoro::default(), 0);
        let mut rounds = Vec::new();
        for _ in 0..9 {
            p.start(at(now), r);
            let minutes = u64::from(p.timer.minutes());
            rounds.push((p.phase().name(), minutes, p.round() + 1));
            now += minutes * MIN;
            assert_eq!(p.timer.ring(at(now)), Some(at(now)));
            now += 7 * MIN;
            assert!(p.over() && !p.timer.running(), "nothing starts by itself");
            assert_eq!(p.timer.face(at(now)), "00:00");
        }
        let (f, b) = ("focus", "break");
        assert_eq!(rounds, [(f, 25, 1), (b, 5, 1), (f, 25, 2), (b, 5, 2), (f, 25, 3), (b, 5, 3), (f, 25, 4), ("long break", 15, 4), (f, 25, 1)]);
    }

    #[test]
    fn it_pauses_skips_and_starts_over() {
        let (r, mut p) = (Rhythm::default(), Pomodoro::default());
        assert!(!p.live());
        p.start(at(0), r);
        p.timer.pause(at(MIN));
        assert!(p.live());
        p.skip(at(MIN), r);
        assert_eq!((said(&p, 9 * MIN), p.timer.running()), (("05:00".into(), Phase::Break, 1), false), "it stood, so the next one stands");
        p.start(at(10 * MIN), r);
        p.skip(at(11 * MIN), r);
        assert_eq!((said(&p, 12 * MIN), p.timer.running()), (("24:00".into(), Phase::Focus, 2), true));
        p.reset(r);
        assert_eq!((said(&p, 12 * MIN), p.live()), (("25:00".into(), Phase::Focus, 1), false));
    }

    #[test]
    fn another_rhythm_is_for_a_round_that_stands() {
        let mut p = Pomodoro::default();
        p.start(at(0), Rhythm::Usual);
        p.fit(Rhythm::Long);
        assert_eq!(p.timer.face(at(5 * MIN)), "20:00", "it runs");
        p.timer.pause(at(5 * MIN));
        p.tune(Rhythm::Long);
        assert_eq!(p.timer.face(at(5 * MIN)), "20:00", "nor does a reload take away what is done");
        p.fit(Rhythm::Long);
        assert_eq!(p.timer.face(at(5 * MIN)), "50:00");
        p.start(at(5 * MIN), Rhythm::Long);
        p.timer.ring(at(60 * MIN));
        p.fit(Rhythm::Short);
        assert!(p.over(), "what is over stays over");
        p.start(at(60 * MIN), Rhythm::Short);
        assert_eq!(said(&p, 60 * MIN), ("03:00".into(), Phase::Break, 1));
    }
}

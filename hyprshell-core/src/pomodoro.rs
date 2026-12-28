//! The pomodoro: focus, break, and after some rounds a long break, one after
//! the other until it is stopped. Each part is a [`Timer`], so it goes on over
//! a restart and needs one sleep until its end. It lives in `agenda.toml`.

use crate::agenda::{Go, Timer, own_note};
use crate::config;
use crate::notify::Note;
use crate::state::State;
use serde::{Deserialize, Serialize};
use std::time::SystemTime;

/// What Quickshell plays at the end of a part, and how.
const SOUND: [&str; 4] = ["ffplay", "-nodisp", "-autoexit", "/usr/share/sounds/freedesktop/stereo/alarm-clock-elapsed.oga"];
/// A new note takes the place of the last one; the timer has `u32::MAX`.
const NOTE: u32 = u32::MAX - 1;

#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Pomodoro {
    on_break: bool,
    /// The rounds of focus and break that are over, since the last long break.
    round: u32,
    pub(crate) timer: Timer,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Focus,
    Break,
    LongBreak,
}

impl Phase {
    pub const fn name(self) -> &'static str {
        match self {
            Phase::Focus => "focus",
            Phase::Break => "break",
            Phase::LongBreak => "long break",
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct PomodoroView {
    /// `24:59`; `180:00` at the longest.
    pub face: String,
    pub phase: Phase,
    /// What is left of this part, 1 to 0.
    pub left: f32,
    /// The round it is in, from 1, and how many there are before the long
    /// break.
    pub round: (u32, u32),
    pub running: bool,
    /// Nothing of this part has run yet: `start`, not `go on`.
    pub fresh: bool,
}

impl Pomodoro {
    fn phase(&self, c: &config::Pomodoro) -> Phase {
        match self.on_break {
            false => Phase::Focus,
            true if self.round + 1 >= c.cycles => Phase::LongBreak,
            true => Phase::Break,
        }
    }

    /// A part that has not begun has the length the config says now.
    pub(crate) fn tune(&mut self, c: &config::Pomodoro) {
        if self.timer.fresh() {
            self.fill(c);
        }
    }

    fn fill(&mut self, c: &config::Pomodoro) {
        self.timer.set(match self.phase(c) {
            Phase::Focus => c.focus_minutes,
            Phase::Break => c.break_minutes,
            Phase::LongBreak => c.long_break_minutes,
        });
    }

    fn reset(&mut self, c: &config::Pomodoro) {
        *self = Self::default();
        self.fill(c);
    }

    /// `true` once, when a part is over; the next one runs from now.
    fn ring(&mut self, now: SystemTime, c: &config::Pomodoro) -> bool {
        let over = self.timer.ring(now);
        if over {
            if self.on_break {
                self.round = (self.round + 1) % c.cycles.max(1);
            }
            self.on_break = !self.on_break;
            self.fill(c);
            self.timer.start(now);
        }
        over
    }

    pub fn view(&self, now: SystemTime, c: &config::Pomodoro) -> PomodoroView {
        PomodoroView {
            face: self.timer.face(now),
            phase: self.phase(c),
            left: self.timer.left(now).as_secs_f32() / (self.timer.minutes() * 60) as f32,
            round: (self.round.min(c.cycles.saturating_sub(1)) + 1, c.cycles),
            running: self.timer.running(),
            fresh: self.timer.fresh(),
        }
    }

    fn title(&self, c: &config::Pomodoro) -> String {
        let minutes = self.timer.minutes();
        format!("{}: {minutes} minute{}", self.phase(c).name(), if minutes == 1 { "" } else { "s" })
    }
}

impl State {
    /// From a command or a hand; the note says what came of it to somebody
    /// who does not see the face.
    pub fn pomodoro(&mut self, go: Go) -> Note {
        let (now, c) = (self.unix, &self.config.pomodoro);
        let p = &mut self.agenda.pomodoro;
        match go {
            Go::Start => {
                p.tune(c);
                p.timer.start(now);
            }
            Go::Stop => p.timer.pause(now),
            Go::Reset => p.reset(c),
        }
        let left = format!("{} left", p.timer.face(now));
        let (title, body) = match go {
            Go::Start => (p.title(c), left),
            Go::Stop => (format!("{} stopped", p.phase(c).name()), left),
            Go::Reset => ("back to the start".into(), String::new()),
        };
        own_note("pomodoro", NOTE, title, body, now)
    }

    /// A part has just ended: what to say, and what to play.
    pub fn pomodoro_over(&mut self) -> Option<(Note, Option<Vec<String>>)> {
        let c = &self.config.pomodoro;
        let p = &mut self.agenda.pomodoro;
        p.ring(self.unix, c).then(|| {
            let sound = c.sound.then(|| SOUND.map(String::from).to_vec());
            (own_note("pomodoro", NOTE, p.title(c), String::new(), self.unix), sound)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agenda::tests::{MIN, at, state};

    fn view(s: &State) -> (String, Phase, u32, bool) {
        let v = s.agenda.pomodoro.view(s.unix, &s.config.pomodoro);
        (v.face, v.phase, v.round.0, v.running)
    }

    #[test]
    fn it_goes_round_and_the_last_break_is_long() {
        let mut s = state();
        assert_eq!(s.pomodoro(Go::Start).title, "focus: 25 minutes");
        let mut now = 0;
        let mut said = Vec::new();
        for minutes in [25, 5, 25, 5, 25, 5, 25, 15, 25] {
            s.unix = at(now + minutes * MIN - 1);
            assert_eq!(s.pomodoro_over(), None);
            now += minutes * MIN;
            s.unix = at(now);
            said.push(s.pomodoro_over().expect("a part is over").0.title);
            assert_eq!(s.pomodoro_over(), None, "it says so once");
        }
        let (focus, short) = ("focus: 25 minutes", "break: 5 minutes");
        assert_eq!(said, [short, focus, short, focus, short, focus, "long break: 15 minutes", focus, short]);
        assert_eq!(view(&s), ("05:00".into(), Phase::Break, 1, true), "the rounds start over");
    }

    #[test]
    fn it_stops_goes_on_and_starts_over() {
        let mut s = state();
        s.pomodoro(Go::Start);
        s.unix = at(25 * MIN);
        s.pomodoro_over();
        s.unix = at(27 * MIN);
        let note = s.pomodoro(Go::Stop);
        assert_eq!((note.title.as_str(), note.body.as_str(), note.urgent), ("break stopped", "03:00 left", false));
        s.unix = at(90 * MIN);
        assert_eq!((view(&s), s.pomodoro_over()), (("03:00".into(), Phase::Break, 1, false), None));
        assert_eq!(s.pomodoro(Go::Start).body, "03:00 left");
        s.pomodoro(Go::Reset);
        assert_eq!(view(&s), ("25:00".into(), Phase::Focus, 1, false));
    }

    #[test]
    fn only_a_part_that_has_not_begun_follows_the_config() {
        let mut s = state();
        let mut c = s.config.clone();
        c.pomodoro.focus_minutes = 50;
        s.set_config(Ok(c.clone()));
        assert_eq!(view(&s).0, "50:00");
        s.load_agenda(crate::agenda::Agenda::default());
        assert_eq!(view(&s).0, "50:00");
        s.pomodoro(Go::Start);
        s.unix = at(10 * MIN);
        c.pomodoro.focus_minutes = 20;
        c.pomodoro.break_minutes = 7;
        s.set_config(Ok(c));
        assert_eq!(view(&s).0, "40:00");
        s.unix = at(50 * MIN);
        assert_eq!(s.pomodoro_over().unwrap().0.title, "break: 7 minutes");
    }

    #[test]
    fn closed_it_is_one_sleep_until_the_end_and_nothing_when_it_stands() {
        let mut s = state();
        s.close_side(crate::Side::Right);
        assert_eq!(s.view_model().pomodoro, None);
        s.pomodoro(Go::Start);
        assert!(matches!(s.view_model().pomodoro, Some((_, false))));
        s.pomodoro(Go::Stop);
        assert_eq!(s.view_model().pomodoro, None);
    }

    #[test]
    fn the_sound_is_off_unless_asked_for() {
        let mut s = state();
        s.pomodoro(Go::Start);
        s.unix = at(25 * MIN);
        assert_eq!(s.pomodoro_over().unwrap().1, None);
        s.config.pomodoro.sound = true;
        s.unix = at(30 * MIN);
        assert_eq!(s.pomodoro_over().unwrap().1.unwrap()[0], "ffplay");
    }
}

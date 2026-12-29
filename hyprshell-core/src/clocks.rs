//! The timer of the agenda: the [`crate::pomodoro`] and the
//! [`crate::stopwatch`], which run beside each other. The control menu and the
//! bar show the same [`ClockView`], and both have the same [`Hand`].
//!
//! Nothing ticks. [`State::beat`] is the one moment to wake up for: the end of
//! a round, or the next change of a number that somebody can see.

use crate::agenda::{own_note, unix_ms};
use crate::controls::Order;
use crate::notify::{Action, Note};
use crate::readout::Touch;
use crate::side::Side;
use crate::state::State;
use crate::stopwatch;
use serde::{Deserialize, Serialize};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// What Quickshell plays at the end of a round, and how.
const SOUND: [&str; 4] = ["ffplay", "-nodisp", "-autoexit", "/usr/share/sounds/freedesktop/stereo/alarm-clock-elapsed.oga"];
/// The server counts up from 1, and a second end takes the place of the first.
const NOTE: u32 = u32::MAX;
/// The way from the cell in the bar to what hangs over it has a gap.
const HOLD: Duration = Duration::from_millis(180);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Clock {
    #[default]
    Pomodoro,
    Stopwatch,
}

impl Clock {
    pub const ALL: [Clock; 2] = [Clock::Pomodoro, Clock::Stopwatch];

    pub const fn name(self) -> &'static str {
        match self {
            Clock::Pomodoro => "pomodoro",
            Clock::Stopwatch => "stopwatch",
        }
    }
}

/// What is asked of a clock.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Do {
    /// Or go on. After the end of a round, the next one.
    Start,
    /// Where it is.
    Stop,
    /// Whichever of the two it does not do.
    Toggle,
    /// Back to the start, and stand.
    Reset,
    /// To the next round. Not for the stopwatch.
    Skip,
    /// Not for the pomodoro.
    Lap,
}

/// What a hand did on the clocks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hand {
    Show(Clock),
    /// To the clock on show.
    Do(Do),
    /// The next of the three.
    Rhythm,
}

/// The clock on show: a face in a ring, and what stands beside it.
#[derive(Clone, PartialEq, Debug)]
pub struct ClockView {
    pub clock: Clock,
    /// `24:59`, `03:12.4`.
    pub face: String,
    /// Under the face. The stopwatch says nothing.
    pub says: &'static str,
    /// How much of the round is done, or of the running minute; 0 to 1.
    pub done: f32,
    pub running: bool,
    pub over: bool,
    /// The word of the first button.
    pub go: &'static str,
    pub beside: Beside,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Beside {
    /// The round it is in, from 0 of [`crate::pomodoro::ROUNDS`], and whether its focus is done.
    Rounds { now: u32, rest: bool },
    /// Newest first: the number, from 1, and how long it took.
    Laps(Vec<(usize, String)>),
}

/// The cell in the bar, there while a clock is not at its start.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TimerCell {
    pub text: String,
    pub running: bool,
    pub over: bool,
    /// The clock hangs over it.
    pub open: bool,
}

/// The clock over the bar. The pointer over the cell opens it, a click pins it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ClockPop {
    pub output: String,
    pinned: bool,
    /// The pointer has left: when it goes.
    leaves: Option<Duration>,
}

/// A round has ended.
#[derive(Clone, PartialEq, Debug)]
pub struct Over {
    pub note: Note,
    /// The program to start for a sound.
    pub sound: Option<Vec<String>>,
}

/// `24:59`, from an hour on `1:24:59`.
fn short(s: u64) -> String {
    match s / 3600 {
        0 => format!("{:02}:{:02}", s / 60, s % 60),
        h => format!("{h}:{:02}:{:02}", s / 60 % 60, s % 60),
    }
}

impl State {
    /// The clock in the bar: the one used last, or the other one while only
    /// that is under way.
    fn live_clock(&self) -> Option<Clock> {
        let agenda = &self.agenda;
        let live = |clock: &Clock| match clock {
            Clock::Pomodoro => agenda.pomodoro.live(),
            Clock::Stopwatch => agenda.stopwatch.live(),
        };
        std::iter::once(agenda.clock).chain(Clock::ALL).find(live)
    }

    fn runs(&self, clock: Clock) -> bool {
        match clock {
            Clock::Pomodoro => self.agenda.pomodoro.timer.running(),
            Clock::Stopwatch => self.agenda.stopwatch.running(),
        }
    }

    /// From a hand on the control menu or over the bar.
    pub fn clock_hand(&mut self, hand: Hand) -> Order {
        match hand {
            Hand::Show(clock) => self.agenda.clock = clock,
            Hand::Do(what) => return self.clock(Some(self.agenda.clock), what),
            Hand::Rhythm => {
                let rhythm = &mut self.config.timer.rhythm;
                *rhythm = rhythm.next();
                self.agenda.pomodoro.fit(*rhythm);
                return Order::Save;
            }
        }
        Order::Keep
    }

    /// To one clock, or to the one in the bar.
    pub fn clock(&mut self, clock: Option<Clock>, what: Do) -> Order {
        let clock = clock.or(self.live_clock()).unwrap_or(self.agenda.clock);
        let (now, rhythm, runs) = (self.unix, self.config.timer.rhythm, self.runs(clock));
        self.agenda.clock = clock;
        let (pomodoro, stopwatch) = (&mut self.agenda.pomodoro, &mut self.agenda.stopwatch);
        match (clock, what) {
            (Clock::Pomodoro, Do::Toggle | Do::Stop) if runs => pomodoro.timer.pause(now),
            (Clock::Pomodoro, Do::Toggle | Do::Start) => pomodoro.start(now, rhythm),
            (Clock::Pomodoro, Do::Skip) => pomodoro.skip(now, rhythm),
            (Clock::Pomodoro, Do::Reset) => pomodoro.reset(rhythm),
            (Clock::Stopwatch, Do::Toggle | Do::Stop) if runs => stopwatch.stop(now),
            (Clock::Stopwatch, Do::Toggle | Do::Start) => stopwatch.start(now),
            (Clock::Stopwatch, Do::Lap) => stopwatch.lap(now),
            (Clock::Stopwatch, Do::Reset) => *stopwatch = Default::default(),
            _ => {}
        }
        // Somebody has seen that the round is over.
        if !self.agenda.pomodoro.over() {
            self.notes.withdraw(NOTE, self.now);
        }
        if self.live_clock().is_none() {
            self.clock_pop = None;
        }
        Order::Keep
    }

    /// A round has just ended, or did while nobody ran the shell. It waits, and
    /// so does the note: it says what is next, and its button begins it.
    pub fn clock_over(&mut self) -> Option<Over> {
        let ended = self.agenda.pomodoro.timer.ring(self.unix)?;
        let (pomodoro, timer) = (&self.agenda.pomodoro, &self.config.timer);
        let next = pomodoro.next();
        let body = format!("{}, {} min", next.name(), next.minutes(timer.rhythm));
        let note = Note {
            urgent: true,
            actions: vec![Action { key: "start".into(), label: next.start().into() }],
            ..own_note("timer", NOTE, pomodoro.phase().over().into(), body, ended)
        };
        Some(Over { note, sound: timer.sound.then(|| SOUND.map(String::from).to_vec()) })
    }

    pub(crate) fn clock_view(&self) -> ClockView {
        let (now, clock) = (self.unix, self.agenda.clock);
        let (pomodoro, stopwatch) = (&self.agenda.pomodoro, &self.agenda.stopwatch);
        let running = self.runs(clock);
        let go = if running { "pause" } else { "start" };
        // What moves goes by the number on show: nothing is drawn in between.
        match clock {
            Clock::Pomodoro => {
                let (over, phase, timer) = (pomodoro.over(), pomodoro.phase(), &pomodoro.timer);
                let all = u64::from(60 * timer.minutes());
                ClockView {
                    clock,
                    face: timer.face(now),
                    says: if over { phase.over() } else { phase.name() },
                    done: (all - timer.seconds(now)) as f32 / all as f32,
                    running,
                    over,
                    go: if over { pomodoro.next().start() } else { go },
                    beside: Beside::Rounds { now: pomodoro.round(), rest: over || phase != crate::pomodoro::Phase::Focus },
                }
            }
            Clock::Stopwatch => {
                let ms = stopwatch.ms(now);
                ClockView {
                    clock,
                    face: stopwatch::face(ms),
                    says: "",
                    done: (ms / 100 % 600) as f32 / 600.0,
                    running,
                    over: false,
                    go,
                    beside: Beside::Laps(stopwatch.laps().collect()),
                }
            }
        }
    }

    pub(crate) fn timer_cell(&self, output: &str) -> Option<TimerCell> {
        let clock = self.live_clock()?;
        let seconds = match clock {
            Clock::Pomodoro => self.agenda.pomodoro.timer.seconds(self.unix),
            Clock::Stopwatch => self.agenda.stopwatch.ms(self.unix) / 1000,
        };
        Some(TimerCell {
            text: short(seconds),
            running: self.runs(clock),
            over: clock == Clock::Pomodoro && self.agenda.pomodoro.over(),
            open: self.clock_pop.as_ref().is_some_and(|p| p.output == output),
        })
    }

    /// The pointer on the cell of a bar, or on the clock over it, which has no
    /// press of its own.
    pub fn touch_timer(&mut self, output: &str, touch: Touch) {
        let Some(clock) = self.live_clock().filter(|_| self.visible) else { return };
        let open = self.clock_pop.as_ref().filter(|p| p.output == output);
        let pinned = open.is_some_and(|p| p.pinned);
        let there = open.is_some();
        match touch {
            Touch::Leave => {
                if let Some(pop) = self.clock_pop.as_mut().filter(|p| !p.pinned) {
                    pop.leaves = Some(self.now + HOLD);
                }
                return;
            }
            Touch::Press if pinned => return self.clock_pop = None,
            _ => {}
        }
        if !there {
            self.close_pops(|_| true);
            self.agenda.clock = clock;
        }
        self.clock_pop = Some(ClockPop { output: output.into(), pinned: pinned || touch == Touch::Press, leaves: None });
    }

    /// The pointer did not come back in time.
    pub(crate) fn settle_clock(&mut self) {
        self.clock_pop.take_if(|p| p.leaves.is_some_and(|at| at <= self.now));
    }

    pub(crate) fn clock_leaves(&self) -> Option<Duration> {
        self.clock_pop.as_ref()?.leaves
    }

    /// When a clock next needs the shell. `None` while nothing runs, or only
    /// something that nobody sees.
    pub(crate) fn beat(&self) -> Option<SystemTime> {
        let clock = self.agenda.clock;
        let page = self.side_open(Side::Right) && !self.color_open() && !self.agenda_folded() && self.agenda.tab == crate::agenda::Tab::Timer;
        let face = page || self.clock_pop.is_some();
        let cell = self.live_clock().filter(|_| self.bar_seen());
        let seen = |c| cell == Some(c) || face && clock == c;
        let pomodoro = self.agenda.pomodoro.timer.next_change(self.unix, seen(Clock::Pomodoro));
        let step = if face && clock == Clock::Stopwatch { 100 } else { 1000 };
        let stopwatch = (self.agenda.stopwatch.running() && seen(Clock::Stopwatch))
            .then(|| unix_ms(self.unix) + step - self.agenda.stopwatch.ms(self.unix) % step);
        pomodoro.into_iter().chain(stopwatch).min().map(|ms| UNIX_EPOCH + Duration::from_millis(ms))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agenda::tests::{MIN, at, state};
    use crate::agenda::{self, Tab};
    use crate::config::Rhythm;

    fn cell(s: &State) -> Option<(String, bool, bool)> {
        s.view_model().bars["DP-2"].timer.clone().map(|c| (c.text, c.running, c.over))
    }

    /// The bar is in sight, no panel is.
    fn closed() -> State {
        let mut s = state();
        s.close_side(Side::Right);
        s
    }

    fn on_page() -> State {
        let mut s = state();
        s.agenda(agenda::Hand::Turn(Tab::Timer));
        s
    }

    fn view(s: &State) -> ClockView {
        s.clock_view()
    }

    const POMODORO: Option<Clock> = Some(Clock::Pomodoro);
    const STOPWATCH: Option<Clock> = Some(Clock::Stopwatch);

    #[test]
    fn the_cell_is_there_while_a_clock_is_under_way_and_only_then() {
        let mut s = closed();
        assert_eq!(cell(&s), None);
        s.clock(None, Do::Toggle);
        assert_eq!(cell(&s), Some(("25:00".into(), true, false)));
        s.unix = at(MIN);
        s.clock(None, Do::Toggle);
        assert_eq!(cell(&s), Some(("24:00".into(), false, false)), "paused");
        s.clock(None, Do::Reset);
        assert_eq!(cell(&s), None);
        s.clock(STOPWATCH, Do::Start);
        s.unix = at(75 * MIN + 1_900);
        assert_eq!(cell(&s), Some(("1:14:01".into(), true, false)), "whole seconds, and hours");
    }

    #[test]
    fn a_covered_bar_has_no_cell_and_nothing_wakes_for_it() {
        let mut s = closed();
        s.clock(STOPWATCH, Do::Start);
        assert!(s.view_model().beat.is_some());
        s.set_fullscreen_monitors(&["DP-2".into()]);
        assert_eq!((cell(&s), s.view_model().beat), (None, None));
    }

    #[test]
    fn both_run_beside_each_other_and_the_bar_has_the_one_used_last() {
        let mut s = closed();
        s.clock(POMODORO, Do::Start);
        s.clock(STOPWATCH, Do::Start);
        s.unix = at(2 * MIN);
        assert_eq!(cell(&s).unwrap().0, "02:00");
        s.clock(None, Do::Reset);
        assert_eq!(cell(&s), Some(("23:00".into(), true, false)), "the other one goes on");
        assert_eq!(s.clock(None, Do::Toggle), Order::Keep);
        assert!(!cell(&s).unwrap().1, "the middle button is for the one in the cell");
    }

    #[test]
    fn it_wakes_for_what_is_seen_and_for_the_end() {
        let mut s = closed();
        s.unix = at(250);
        s.clock(POMODORO, Do::Start);
        s.unix = at(600);
        assert_eq!(s.view_model().beat, Some(at(1_250)), "the cell");
        s.toggle();
        assert_eq!(s.view_model().beat, Some(at(25 * MIN + 250)), "hidden: the end");
        s.clock(POMODORO, Do::Stop);
        s.clock(STOPWATCH, Do::Start);
        assert_eq!(s.view_model().beat, None, "a stopwatch nobody sees is nothing");

        let mut s = on_page();
        s.clock(STOPWATCH, Do::Start);
        s.unix = at(1_234);
        assert_eq!(s.view_model().beat, Some(at(1_300)), "tenths on its page");
        s.agenda(agenda::Hand::Turn(Tab::Days));
        assert_eq!(s.view_model().beat, Some(at(2_000)));
        s.agenda(agenda::Hand::Turn(Tab::Timer));
        s.agenda(agenda::Hand::Turn(Tab::Timer));
        assert_eq!(s.view_model().beat, Some(at(2_000)), "folded");
        s.agenda(agenda::Hand::Turn(Tab::Timer));
        s.clock_hand(Hand::Show(Clock::Pomodoro));
        assert_eq!(s.view_model().beat, Some(at(2_000)), "its cell only, beside the other one's face");
        s.clock(POMODORO, Do::Start);
        s.unix = at(1_900);
        s.clock(POMODORO, Do::Stop);
        assert_eq!(s.view_model().beat, None, "it runs, and neither shows it");
    }

    #[test]
    fn a_round_that_is_over_says_what_is_next_and_waits() {
        let mut s = closed();
        s.clock(POMODORO, Do::Start);
        s.unix = at(25 * MIN - 1);
        assert_eq!(s.clock_over(), None);
        // The machine slept over its end.
        s.unix = at(40 * MIN);
        let Over { note, sound } = s.clock_over().expect("it is over");
        assert_eq!((note.app.as_str(), note.title.as_str(), note.body.as_str()), ("timer", "focus is over", "break, 5 min"));
        assert_eq!((note.urgent, note.time), (true, at(25 * MIN).into()), "it says when it ended");
        assert_eq!((note.buttons().next().unwrap().label.as_str(), sound), ("start break", None));
        let _ = s.note_arrived(note, None);
        assert_eq!((s.clock_over(), cell(&s), s.view_model().beat), (None, Some(("00:00".into(), false, true)), None));
        let v = view(&s);
        assert_eq!((v.says, v.go, v.done, v.beside), ("focus is over", "start break", 1.0, Beside::Rounds { now: 0, rest: true }));
        s.clock(None, Do::Toggle);
        assert_eq!((cell(&s).unwrap(), s.notes.history().len()), (("05:00".into(), true, false), 0), "the note is dealt with");
        s.config.timer.sound = true;
        s.unix = at(50 * MIN);
        assert_eq!(s.clock_over().unwrap().sound.unwrap()[0], "ffplay");
    }

    #[test]
    fn the_end_is_a_card_also_in_quiet() {
        let mut s = closed();
        s.notes.set_quiet(true);
        s.clock(POMODORO, Do::Start);
        s.unix = at(25 * MIN);
        let over = s.clock_over().unwrap();
        let _ = s.note_arrived(over.note, None);
        assert_eq!(s.view_model().toasts.unwrap().cards.len(), 1);
    }

    #[test]
    fn the_page_shows_the_round_or_the_minute() {
        let mut s = on_page();
        assert_eq!((view(&s).face.as_str(), view(&s).done, view(&s).go), ("25:00", 0.0, "start"));
        s.clock_hand(Hand::Do(Do::Toggle));
        s.unix = at(5 * MIN + 1);
        let v = view(&s);
        assert_eq!((v.face.as_str(), v.says, v.done, v.go), ("20:00", "focus", 0.2, "pause"));
        s.clock_hand(Hand::Show(Clock::Stopwatch));
        assert!(s.agenda.pomodoro.timer.running(), "looking at one does not stop the other");
        s.clock_hand(Hand::Do(Do::Start));
        s.unix = at(5 * MIN + 30_051);
        s.clock_hand(Hand::Do(Do::Lap));
        let v = view(&s);
        assert_eq!((v.face.as_str(), v.done, v.beside), ("00:30.0", 0.5, Beside::Laps(vec![(1, "00:30.0".into())])));
        s.unix = at(5 * MIN + 30_090);
        assert_eq!(view(&s).face, "00:30.0", "nothing new between two tenths");
    }

    #[test]
    fn the_rhythm_goes_round_and_into_the_file() {
        let mut s = on_page();
        assert_eq!(s.clock_hand(Hand::Rhythm), Order::Save);
        assert_eq!((s.config.timer.rhythm, view(&s).face.as_str()), (Rhythm::Long, "50:00"));
        s.clock_hand(Hand::Rhythm);
        s.clock_hand(Hand::Rhythm);
        assert_eq!((s.config.timer.rhythm, view(&s).face.as_str()), (Rhythm::Usual, "25:00"));
        // By hand in the file, too.
        let mut c = s.config.clone();
        c.timer.rhythm = Rhythm::Short;
        s.set_config(Ok(c.clone()));
        assert_eq!(view(&s).face, "15:00");
        s.clock_hand(Hand::Do(Do::Start));
        s.unix = at(5 * MIN);
        s.clock_hand(Hand::Do(Do::Stop));
        s.set_config(Ok(c));
        assert_eq!(view(&s).face, "10:00", "the same rhythm again changes nothing");
    }

    #[test]
    fn the_pointer_opens_the_clock_over_the_bar_and_has_time_to_reach_it() {
        let ms = Duration::from_millis;
        let mut s = closed();
        let open = |s: &State| s.view_model().clock_pop.map(|p| p.output);
        s.touch_timer("DP-2", Touch::Enter);
        assert_eq!(open(&s), None, "no cell, no clock");
        s.clock(POMODORO, Do::Start);
        s.touch_timer("DP-2", Touch::Enter);
        assert_eq!(open(&s).as_deref(), Some("DP-2"));
        assert!(s.view_model().bars["DP-2"].timer.as_ref().unwrap().open);
        let now = s.now;
        s.touch_timer("DP-2", Touch::Leave);
        assert_eq!(s.view_model().wake, Some(now + ms(180)));
        s.advance(now + ms(100));
        s.touch_timer("DP-2", Touch::Enter);
        s.advance(now + ms(300));
        assert!(open(&s).is_some(), "it is on the clock now");
        s.touch_timer("DP-2", Touch::Leave);
        s.advance(now + ms(480));
        assert_eq!(open(&s), None);
        s.touch_timer("DP-2", Touch::Press);
        s.touch_timer("DP-2", Touch::Leave);
        s.advance(now + ms(900));
        assert!(open(&s).is_some(), "pinned");
        s.touch_timer("DP-2", Touch::Enter);
        s.touch_timer("DP-2", Touch::Leave);
        s.advance(now + ms(1_900));
        assert!(open(&s).is_some(), "the pointer passing by does not unpin it");
        s.touch_timer("DP-2", Touch::Press);
        assert_eq!(open(&s), None);
    }

    #[test]
    fn the_clock_over_the_bar_goes_with_its_cell_and_for_other_things() {
        let mut s = closed();
        let pin = |s: &mut State| {
            s.clock(POMODORO, Do::Start);
            s.touch_timer("DP-2", Touch::Press);
            assert!(s.view_model().clock_pop.is_some());
        };
        let gone: [fn(&mut State); 5] = [
            |s| drop(s.clock_hand(Hand::Do(Do::Reset))),
            |s| s.open_side(Side::Left, "DP-2"),
            |s| s.set_fullscreen_monitors(&["DP-2".into()]),
            |s| s.monitor_removed("DP-2"),
            |s| s.toggle(),
        ];
        for (i, go) in gone.iter().enumerate() {
            let mut s = s.clone();
            pin(&mut s);
            go(&mut s);
            assert_eq!(s.view_model().clock_pop, None, "{i}");
        }
        // The stopwatch in the cell is the clock that opens.
        s.clock(POMODORO, Do::Start);
        s.clock(STOPWATCH, Do::Start);
        s.agenda.clock = Clock::Pomodoro;
        s.clock(POMODORO, Do::Reset);
        s.touch_timer("DP-2", Touch::Enter);
        assert_eq!(s.view_model().clock_pop.unwrap().clock.clock, Clock::Stopwatch);
    }
}

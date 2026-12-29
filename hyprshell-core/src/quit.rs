//! The quit menu: a card in the middle of one monitor, a swirl column on its
//! left and what the machine can do to the session in
//! lettering. Which entry is
//! selected, and where each moving part is right now.
//!
//! As in the side panels, every part is a number from 1 (away) to 0 (home),
//! and durations, delays and easings are `motion.json`'s.

use crate::motion::{EASE, FAST, OUT, Pace, SHUT, SLOW, Tween, cascade};
use crate::session::{Action, Running};
use std::time::Duration;

/// The last part to leave has left after this.
const CLOSE_MS: u64 = 500;

/// Where the parts of the card are, 1 away and 0 home.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Parts<T> {
    /// The column's plate, opening downward.
    pub col: T,
    /// The column's swirl, opening upward.
    pub swirl: T,
    /// The plate with the menu, sliding out from under the column.
    pub main: T,
    /// The title, fading.
    pub title: T,
    /// What runs, dropping into place.
    pub caption: T,
}

/// The menu. It exists while it is open and for as long as it takes to leave.
#[derive(Clone, PartialEq, Debug)]
pub struct Quit {
    pub output: String,
    pub open: bool,
    /// When the last part has left, once it was told to close.
    gone_at: Duration,
    /// One entry is always selected.
    pub selected: usize,
    /// Where the pointer was last seen on the surface.
    pointer: Option<(i32, i32)>,
    /// What would stop halfway if the session ended now.
    pub found: Running,
    /// Programs that hold a lock of logind against it.
    pub held: Vec<String>,
    /// The program about which the selected entry asks `sure?`.
    sure: Option<String>,
    pub parts: Parts<Tween>,
    /// What this machine can do, from the top.
    pub entries: Vec<Action>,
    /// The entries, each dropping into place.
    pub rows: Vec<Tween>,
}

impl Quit {
    /// A menu opening on a monitor, with the harmless entry selected.
    pub fn opening(output: &str, entries: &[Action], now: Duration, pace: Pace) -> Quit {
        let away = Tween::still(1.0);
        let mut quit = Quit {
            output: output.to_string(),
            open: false,
            gone_at: now,
            selected: 0,
            pointer: None,
            found: Running::default(),
            held: Vec::new(),
            sure: None,
            parts: Parts { col: away, swirl: away, main: away, title: away, caption: away },
            entries: entries.to_vec(),
            rows: vec![away; entries.len()],
        };
        quit.open(now, pace);
        quit
    }

    /// Open, from wherever the parts are.
    pub fn open(&mut self, now: Duration, pace: Pace) {
        self.open = true;
        self.sure = None;
        let (c, d) = (|ms| pace.control(ms), |ms| pace.decor(ms));
        let p = &mut self.parts;
        p.col.retarget(0.0, now, 0, d(380), SLOW);
        p.swirl.retarget(0.0, now, d(300), d(560), SLOW);
        p.main.retarget(0.0, now, 0, c(130), FAST);
        p.title.retarget(0.0, now, d(260), d(320), EASE);
        p.caption.retarget(0.0, now, 0, c(90), FAST);
        let parts = self.rows.len() + 1;
        for (i, row) in self.rows.iter_mut().enumerate() {
            row.retarget(0.0, now, c(cascade(i + 1, parts)), c(90), FAST);
        }
    }

    /// Close, from wherever the parts are. The title and the entries keep
    /// their places and leave with their plate.
    pub fn close(&mut self, now: Duration, pace: Pace) {
        self.open = false;
        let (c, d) = (|ms| pace.control(ms), |ms| pace.decor(ms));
        self.gone_at = now + Duration::from_millis(c(100).max(d(CLOSE_MS)));
        let p = &mut self.parts;
        p.col.retarget(1.0, now, d(220), d(280), SHUT);
        p.swirl.retarget(1.0, now, 0, d(280), SHUT);
        p.main.retarget(1.0, now, 0, c(100), OUT);
    }

    /// Gone: closed, and every part has left.
    pub fn gone(&self, now: Duration) -> bool {
        !self.open && now >= self.gone_at
    }

    /// Something is still on its way.
    pub fn running(&self, now: Duration) -> bool {
        // A leaving menu is done when it is gone, whatever was still arriving.
        if !self.open {
            return !self.gone(now);
        }
        let p = &self.parts;
        [p.col, p.swirl, p.main, p.title, p.caption].iter().chain(&self.rows).any(|t| t.running(now))
    }

    pub fn parts_at(&self, now: Duration) -> Parts<f32> {
        let p = &self.parts;
        Parts { col: p.col.value(now), swirl: p.swirl.value(now), main: p.main.value(now), title: p.title.value(now), caption: p.caption.value(now) }
    }

    /// The arrows: down for a positive number, and round at both ends.
    pub fn step(&mut self, by: isize) {
        self.select((self.selected as isize + by).rem_euclid(self.entries.len() as isize) as usize);
    }

    /// Go to an entry. Another one than before takes the question back.
    pub fn select(&mut self, entry: usize) {
        let entry = entry.min(self.entries.len() - 1);
        if entry != self.selected {
            self.sure = None;
        }
        self.selected = entry;
    }

    /// The pointer is over an entry. Only one that moves selects: where it
    /// rested when the menu opened under it means nothing, and the middle of
    /// the screen is `log out`. Its place counts and not its entry, for the
    /// entries pass under it as they drop.
    pub fn pointer(&mut self, entry: usize, at: (i32, i32)) {
        if self.pointer.is_some_and(|was| was.0.abs_diff(at.0) <= 1 && was.1.abs_diff(at.1) <= 1) {
            return;
        }
        if self.pointer.replace(at).is_some() {
            self.select(entry);
        }
    }

    pub fn action(&self) -> Action {
        self.entries[self.selected]
    }

    /// The program that is named, of those that would stop halfway: the one
    /// that does the most harm. `recording` is the shell's own video.
    pub fn busy(&self, recording: bool) -> Option<&str> {
        let recorder = recording.then_some("recorder");
        let found = &self.found;
        found.package.as_deref().or(recorder).or(self.held.first().map(String::as_str)).or(found.download.as_deref())
    }

    /// The selected entry asks `sure?`. Not about a program that has ended.
    pub fn sure(&self, recording: bool) -> bool {
        self.sure.is_some() && self.sure.as_deref() == self.busy(recording)
    }

    /// Enter: the selected action, or `None` when it asks first.
    pub fn pick(&mut self, recording: bool) -> Option<Action> {
        let action = self.action();
        let busy = self.busy(recording).map(String::from);
        if action.ends() && busy.is_some() && !self.sure(recording) {
            self.sure = busy;
            return None;
        }
        Some(action)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn all(q: &Quit, now: Duration) -> Vec<f32> {
        let p = q.parts_at(now);
        [p.col, p.swirl, p.main, p.title, p.caption].into_iter().chain(q.rows.iter().map(|t| t.value(now))).collect()
    }

    #[test]
    fn the_menu_is_usable_long_before_the_decoration_is_home() {
        let q = Quit::opening("DP-3", &Action::ALL, ms(0), Pace::DESIGN);
        assert!(all(&q, ms(0)).iter().all(|v| *v == 1.0));
        // The caption is the first control, the last entry starts 128 ms in.
        assert_eq!(q.parts_at(ms(90)).caption, 0.0);
        assert!(q.rows[7].value(ms(128)) == 1.0 && q.rows[0].value(ms(17)) < 1.0);
        assert!(q.rows.iter().all(|t| t.value(ms(218)) == 0.0) && q.parts_at(ms(218)).main == 0.0);
        assert_eq!(q.parts_at(ms(218)).swirl, 1.0, "the swirl has not started yet");
        // The swirl is the last part: 300 + 560 ms.
        assert!(q.running(ms(859)) && !q.running(ms(861)));
        assert!(all(&q, ms(861)).iter().all(|v| *v == 0.0));
    }

    #[test]
    fn closing_and_reopening_never_jump() {
        let mut q = Quit::opening("DP-3", &Action::ALL, ms(0), Pace::DESIGN);
        let before = all(&q, ms(100));
        q.close(ms(100), Pace::DESIGN);
        assert_eq!(all(&q, ms(100)), before);
        assert!(q.running(ms(599)) && !q.gone(ms(599)) && q.gone(ms(600)));
        assert_eq!(all(&q, ms(600))[..3], [1.0, 1.0, 1.0]);

        let before = all(&q, ms(150));
        q.open(ms(150), Pace::DESIGN);
        assert_eq!(all(&q, ms(150)), before);
        assert!(!q.gone(ms(9000)));
        assert!(all(&q, ms(2000)).iter().all(|v| *v == 0.0));
    }

    #[test]
    fn the_pace_stretches_the_motion_or_turns_it_off() {
        let mut q = Quit::opening("DP-3", &Action::ALL, ms(0), Pace { controls: 6.0, decor: 6.0 });
        assert!(q.running(ms(5100)) && !q.running(ms(5161)));
        q.close(ms(6000), Pace { controls: 0.0, decor: 0.0 });
        assert!(q.gone(ms(6000)));
    }

    #[test]
    fn the_arrows_go_round_and_the_pointer_selects_the_same_thing() {
        let mut q = Quit::opening("DP-3", &[Action::Lock, Action::Sleep, Action::ShutDown], ms(0), Pace::DESIGN);
        assert_eq!((q.action(), q.rows.len()), (Action::Lock, 3));
        q.step(-1);
        assert_eq!(q.action(), Action::ShutDown);
        q.step(1);
        q.step(1);
        assert_eq!(q.action(), Action::Sleep);
        q.select(99);
        assert_eq!(q.action(), Action::ShutDown);
    }

    #[test]
    fn what_would_stop_halfway_is_asked_about_once_and_moving_away_takes_it_back() {
        let mut q = Quit::opening("DP-3", &Action::ALL, ms(0), Pace::DESIGN);
        q.held = vec!["backup".into()];
        // Lock, sleep and hibernate stop nothing.
        for i in 0..3 {
            q.select(i);
            assert_eq!(q.pick(false), Some(Action::ALL[i]));
        }
        q.select(6);
        assert_eq!((q.pick(false), q.sure(false)), (None, true));
        q.step(-1);
        q.step(1);
        assert!(!q.sure(false), "moving away took it back");
        assert_eq!(q.pick(false), None);
        q.pointer(6, (10, 10));
        q.pointer(6, (14, 10));
        assert!(q.sure(false), "a pointer on the entry itself takes nothing back");
        assert_eq!(q.pick(false), Some(Action::ShutDown));

        // Something else runs now than what was asked about.
        assert_eq!(q.pick(true), None);
        assert_eq!(q.pick(true), Some(Action::ShutDown));
        q.held.clear();
        assert_eq!(q.pick(false), Some(Action::ShutDown), "nothing runs, nothing is asked");
        q.select(7);
        assert_eq!(q.pick(true), Some(Action::Kill), "the last resort asks nothing");
    }

    #[test]
    fn the_worst_to_stop_is_the_one_that_is_named() {
        let mut q = Quit::opening("DP-3", &Action::ALL, ms(0), Pace::DESIGN);
        assert_eq!(q.busy(false), None);
        q.found.download = Some("wget".into());
        assert_eq!(q.busy(false), Some("wget"));
        q.held = vec!["backup".into(), "other".into()];
        assert_eq!(q.busy(false), Some("backup"));
        assert_eq!(q.busy(true), Some("recorder"));
        q.found.package = Some("pacman".into());
        assert_eq!(q.busy(true), Some("pacman"));
    }

    #[test]
    fn a_menu_that_turns_around_asks_anew() {
        let mut q = Quit::opening("DP-3", &Action::ALL, ms(0), Pace::DESIGN);
        q.select(6);
        assert_eq!(q.pick(true), None);
        q.close(ms(10), Pace::DESIGN);
        q.open(ms(20), Pace::DESIGN);
        assert!(!q.sure(true));
    }

    #[test]
    fn a_pointer_that_rests_where_the_menu_opens_selects_nothing() {
        let mut q = Quit::opening("DP-3", &Action::ALL, ms(0), Pace::DESIGN);
        // The menu opened under the pointer, on `log out`.
        q.pointer(3, (120, 20));
        q.pointer(3, (120, 20));
        assert_eq!(q.action(), Action::Lock);
        // A place on a scaled output is not whole, and is rounded either way.
        q.pointer(3, (121, 20));
        assert_eq!(q.action(), Action::Lock);
        q.pointer(3, (122, 20));
        assert_eq!(q.action(), Action::LogOut, "it moved");
        q.step(1);
        q.pointer(3, (121, 20));
        assert_eq!(q.action(), Action::Restart, "the arrows win over a pointer that rests");
        // While the entries drop, one after the other passes under it.
        q.pointer(2, (121, 20));
        assert_eq!(q.action(), Action::Restart, "the entry moved, not the pointer");
    }
}

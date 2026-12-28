//! The quit menu: a card in the middle of one monitor, a swirl column on its
//! left and the session's five actions in lettering. Which entry is
//! selected, and where each moving part is right now.
//!
//! As in the side panels, every part is a number from 1 (away) to 0 (home),
//! and durations, delays and easings are `motion.json`'s.

use crate::motion::{EASE, FAST, OUT, Pace, SHUT, SLOW, Tween, cascade};
use crate::session::{Action, Warning};
use std::time::Duration;

/// The last part to leave has left after this.
const CLOSE_MS: u64 = 500;
const ENTRIES: usize = Action::ALL.len();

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
    /// Where the pointer was last seen: an entry, and a place on it.
    pointer: Option<(usize, i32, i32)>,
    /// What speaks against ending the session now. Looked for at every
    /// opening.
    pub warnings: Vec<Warning>,
    pub parts: Parts<Tween>,
    /// The entries, each dropping into place.
    pub rows: [Tween; ENTRIES],
}

impl Quit {
    /// A menu opening on a monitor, with the harmless entry selected.
    pub fn opening(output: &str, now: Duration, pace: Pace) -> Quit {
        let away = Tween::still(1.0);
        let mut quit = Quit {
            output: output.to_string(),
            open: false,
            gone_at: now,
            selected: 0,
            pointer: None,
            warnings: Vec::new(),
            parts: Parts { col: away, swirl: away, main: away, title: away },
            rows: [away; ENTRIES],
        };
        quit.open(now, pace);
        quit
    }

    /// Open, from wherever the parts are.
    pub fn open(&mut self, now: Duration, pace: Pace) {
        self.open = true;
        let (c, d) = (|ms| pace.control(ms), |ms| pace.decor(ms));
        let p = &mut self.parts;
        p.col.retarget(0.0, now, 0, d(380), SLOW);
        p.swirl.retarget(0.0, now, d(300), d(560), SLOW);
        p.main.retarget(0.0, now, 0, c(130), FAST);
        p.title.retarget(0.0, now, d(260), d(320), EASE);
        for (i, row) in self.rows.iter_mut().enumerate() {
            row.retarget(0.0, now, c(cascade(i, ENTRIES)), c(90), FAST);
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
        [p.col, p.swirl, p.main, p.title].iter().chain(&self.rows).any(|t| t.running(now))
    }

    pub fn parts_at(&self, now: Duration) -> Parts<f32> {
        let p = &self.parts;
        Parts { col: p.col.value(now), swirl: p.swirl.value(now), main: p.main.value(now), title: p.title.value(now) }
    }

    /// The arrows: down for a positive number, and round at both ends.
    pub fn step(&mut self, by: isize) {
        self.selected = (self.selected as isize + by).rem_euclid(ENTRIES as isize) as usize;
    }

    /// A click: the entry it is on.
    pub fn select(&mut self, entry: usize) {
        self.selected = entry.min(ENTRIES - 1);
    }

    /// The pointer is over an entry. Only one that moves selects: where it
    /// rested when the menu opened under it means nothing, and the middle of
    /// the screen is `log out`.
    pub fn pointer(&mut self, entry: usize, at: (i32, i32)) {
        let seen = Some((entry, at.0, at.1));
        if self.pointer.is_some() && self.pointer != seen {
            self.select(entry);
        }
        self.pointer = seen;
    }

    pub fn action(&self) -> Action {
        Action::ALL[self.selected]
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
        [p.col, p.swirl, p.main, p.title].into_iter().chain(q.rows.iter().map(|t| t.value(now))).collect()
    }

    #[test]
    fn the_menu_is_usable_long_before_the_decoration_is_home() {
        let q = Quit::opening("DP-3", ms(0), Pace::DESIGN);
        assert!(all(&q, ms(0)).iter().all(|v| *v == 1.0));
        // The last entry starts 64 ms in and takes 90.
        assert!(q.rows.iter().all(|t| t.value(ms(154)) == 0.0) && q.parts_at(ms(154)).main == 0.0);
        assert_eq!(q.parts_at(ms(154)).swirl, 1.0, "the swirl has not started yet");
        // The swirl is the last part: 300 + 560 ms.
        assert!(q.running(ms(859)) && !q.running(ms(861)));
        assert!(all(&q, ms(861)).iter().all(|v| *v == 0.0));
    }

    #[test]
    fn closing_and_reopening_never_jump() {
        let mut q = Quit::opening("DP-3", ms(0), Pace::DESIGN);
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
        let mut q = Quit::opening("DP-3", ms(0), Pace { controls: 6.0, decor: 6.0 });
        assert!(q.running(ms(5100)) && !q.running(ms(5161)));
        q.close(ms(6000), Pace { controls: 0.0, decor: 0.0 });
        assert!(q.gone(ms(6000)));
    }

    #[test]
    fn the_arrows_go_round_and_the_pointer_selects_the_same_thing() {
        let mut q = Quit::opening("DP-3", ms(0), Pace::DESIGN);
        assert_eq!(q.action(), Action::Lock);
        q.step(-1);
        assert_eq!(q.action(), Action::ShutDown);
        q.step(1);
        q.step(1);
        assert_eq!(q.action(), Action::Sleep);
        q.select(3);
        assert_eq!(q.action(), Action::Restart);
        q.select(99);
        assert_eq!(q.action(), Action::ShutDown);
    }

    #[test]
    fn a_pointer_that_rests_where_the_menu_opens_selects_nothing() {
        let mut q = Quit::opening("DP-3", ms(0), Pace::DESIGN);
        // The menu opened under the pointer, on `log out`.
        q.pointer(2, (120, 20));
        q.pointer(2, (120, 20));
        assert_eq!(q.action(), Action::Lock);
        q.pointer(2, (121, 20));
        assert_eq!(q.action(), Action::LogOut, "it moved");
        q.step(1);
        q.pointer(2, (121, 20));
        assert_eq!(q.action(), Action::Restart, "the arrows win over a pointer that rests");
    }
}

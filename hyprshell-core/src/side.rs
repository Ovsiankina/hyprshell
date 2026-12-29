//! The two side panels, ask on the left and control on the right: which is
//! open, on which monitor, and where each moving part is right now.
//!
//! Every part is a number from 1 (away) to 0 (home). What a number means is
//! the view's business: a slide, a fall, a shutter, a fade. Durations, delays
//! and easings are `motion.json`'s.

use crate::mark::Mark;
use crate::motion::{EASE, FAST, OUT, Pace, SHUT, SLOW, Tween, cascade};
use std::time::Duration;

/// How far `hs-out-x` and the `hs-out-*` falls go: past the edge.
const OUT_X: f32 = 1.3;
const OUT_Y: f32 = 1.01;
/// The last part to leave has left after this.
const CLOSE_MS: u64 = 500;
/// A part the closing does not name returns in this when the panel reopens.
const RETURN_MS: u64 = 110;
/// How many controls each plate of the color menu holds: the two lines of
/// swatches, the wheel and what is under it, night mode to the preset, the
/// words that end it.
pub const COLOR_ROWS: [usize; 4] = [2, 5, 4, 3];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Side {
    /// Ask, on the left.
    Left,
    /// Control, on the right.
    Right,
}

impl Side {
    pub const ALL: [Side; 2] = [Side::Left, Side::Right];

    /// How many controls each plate holds, top to bottom, with so many
    /// notifications on the list.
    pub fn rows(self, notes: usize) -> Vec<usize> {
        match self {
            // `chats` and `new`, the caption, the questions, the thread, the field.
            Side::Left => vec![2, 1, crate::ask::QUESTIONS.len(), 0, 1],
            // Sliders, buttons, the line above the list, the list, the mark
            // in what is left, the agenda. No more notes fit than ten.
            Side::Right => vec![3, 15, 1, notes.min(10), 0, 11],
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Side::Left => "ask menu",
            Side::Right => "control menu",
        }
    }
}

/// Where the parts of the frame are, 1 away and 0 home.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Frame<T> {
    /// The ground slab, sliding in from the screen edge.
    pub ground: T,
    /// The strip's plate, falling from above.
    pub top: T,
    /// The strip's swirl, opening downward.
    pub strip: T,
    /// The title's notch, sliding in from the screen edge.
    pub notch: T,
    /// The title, fading.
    pub title: T,
    /// The cross, dropping.
    pub cross: T,
    /// The column's plate, falling from above.
    pub column: T,
    /// The column's swirl, opening upward.
    pub swirl: T,
    /// The frame between the column and the plates, rising from below.
    pub frame: T,
    /// Everything that hangs off the frame, leaving as one.
    pub body: T,
}

/// One panel. It exists while it is open and for as long as it takes to leave.
#[derive(Clone, PartialEq, Debug)]
pub struct Panel {
    pub output: String,
    pub open: bool,
    /// When the last part has left, once it was told to close.
    gone_at: Duration,
    pub frame: Frame<Tween>,
    pub page: Page,
    /// The color menu takes the control menu's place in the same frame. There
    /// once it was asked for.
    pub color: Option<Color>,
}

/// What hangs off the frame.
#[derive(Clone, PartialEq, Debug)]
pub struct Page {
    /// How far it has gone for the other page, 0 to 1.
    pub fade: Tween,
    /// The plates, top to bottom, each sliding out from under the frame.
    pub plates: Vec<Tween>,
    /// The controls on each plate, each dropping into place.
    pub rows: Vec<Vec<Tween>>,
    /// The mark that stands on it. It has its own way to come and go.
    pub mark: Option<Mark>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Color {
    /// It shows, and not the panel's own page.
    pub shown: bool,
    pub page: Page,
    /// Each page has a swirl of its own and the new one grows over the old
    /// one. Which lies on top, and how far its strip and its column are shut.
    on_top: bool,
    strip: Tween,
    column: Tween,
}

impl Page {
    fn away(rows: &[usize]) -> Page {
        let away = Tween::still(1.0);
        Page { fade: away, plates: vec![away; rows.len()], rows: rows.iter().map(|&n| vec![away; n]).collect(), mark: None }
    }

    /// Slide in, from wherever the plates are.
    fn hang(&mut self, now: Duration, pace: Pace) {
        let c = |ms| pace.control(ms);
        // Controls are fast: the last one is home within 300 ms.
        let total: usize = self.rows.iter().map(Vec::len).sum();
        let mut nth = 0;
        for (i, (plate, rows)) in self.plates.iter_mut().zip(&mut self.rows).enumerate() {
            let slide = 8 * i as u64;
            plate.retarget(0.0, now, c(slide), c(110), FAST);
            for row in rows {
                row.retarget(0.0, now, c(slide + cascade(nth, total)), c(90), FAST);
                nth += 1;
            }
        }
    }

    fn running(&self, now: Duration) -> bool {
        self.fade.running(now) || self.plates.iter().chain(self.rows.iter().flatten()).any(|t| t.running(now))
    }
}

impl Panel {
    /// A panel opening on a monitor, with `rows[i]` controls on plate `i`.
    pub fn opening(output: &str, rows: &[usize], now: Duration, pace: Pace) -> Panel {
        let away = Tween::still(1.0);
        let mut panel = Panel {
            output: output.to_string(),
            open: false,
            gone_at: now,
            frame: Frame {
                ground: away,
                top: away,
                strip: away,
                notch: away,
                title: away,
                cross: away,
                column: away,
                swirl: away,
                frame: away,
                body: Tween::still(0.0),
            },
            page: Page { fade: Tween::still(0.0), ..Page::away(rows) },
            color: None,
        };
        panel.open(now, pace);
        panel
    }

    /// Open, from wherever the parts are.
    pub fn open(&mut self, now: Duration, pace: Pace) {
        self.open = true;
        let (c, d) = (|ms| pace.control(ms), |ms| pace.decor(ms));
        let f = &mut self.frame;
        f.ground.retarget(0.0, now, 0, c(100), FAST);
        f.top.retarget(0.0, now, 0, d(300), SLOW);
        f.strip.retarget(0.0, now, d(260), d(420), SLOW);
        f.notch.retarget(0.0, now, 0, c(100), FAST);
        f.title.retarget(0.0, now, d(260), d(320), EASE);
        f.cross.retarget(0.0, now, 0, c(90), FAST);
        f.column.retarget(0.0, now, 0, d(420), SLOW);
        f.swirl.retarget(0.0, now, d(360), d(560), SLOW);
        f.frame.retarget(0.0, now, 0, d(420), SLOW);
        f.body.retarget(0.0, now, 0, c(RETURN_MS), FAST);
        self.shown().hang(now, pace);
    }

    /// The page that shows.
    pub fn shown(&mut self) -> &mut Page {
        match &mut self.color {
            Some(color) if color.shown => &mut color.page,
            _ => &mut self.page,
        }
    }

    pub fn color_shown(&self) -> bool {
        self.color.as_ref().is_some_and(|c| c.shown)
    }

    pub fn marks(&self) -> impl Iterator<Item = &Mark> {
        self.page.mark.iter().chain(self.color.iter().flat_map(|c| &c.page.mark))
    }

    pub fn marks_mut(&mut self) -> impl Iterator<Item = &mut Mark> {
        self.page.mark.iter_mut().chain(self.color.iter_mut().flat_map(|c| &mut c.page.mark))
    }

    /// To the color menu, or back. The frame stays. The page that comes has
    /// `rows[i]` controls on plate `i`.
    pub fn swap(&mut self, rows: &[usize], now: Duration, pace: Pace) {
        let (c, d) = (|ms| pace.control(ms), |ms| pace.decor(ms));
        let away = Tween::still(1.0);
        let color = self.color.get_or_insert_with(|| Color { shown: false, page: Page::away(rows), on_top: false, strip: away, column: away });
        color.shown = !color.shown;
        let (comes, goes) = if color.shown { (&mut color.page, &mut self.page) } else { (&mut self.page, &mut color.page) };
        goes.fade.retarget(1.0, now, 0, c(60), EASE);
        if let Some(mark) = &mut goes.mark {
            mark.leave(now, pace);
        }
        match comes.fade.value(now) < 1.0 {
            // It had not left yet: it turns around.
            true => comes.fade.retarget(0.0, now, 0, c(RETURN_MS), FAST),
            false => *comes = Page { fade: Tween::still(0.0), mark: comes.mark.take(), ..Page::away(rows) },
        }
        comes.hang(now, pace);
        if color.strip.running(now) || color.column.running(now) {
            let (to, strip, column, ease) = if color.on_top == color.shown { (0.0, 420, 560, SLOW) } else { (1.0, 260, 300, SHUT) };
            color.strip.retarget(to, now, 0, d(strip), ease);
            color.column.retarget(to, now, 0, d(column), ease);
        } else {
            (color.on_top, color.strip, color.column) = (color.shown, away, away);
            color.strip.retarget(0.0, now, d(80), d(420), SLOW);
            color.column.retarget(0.0, now, d(80), d(560), SLOW);
        }
        let f = &mut self.frame;
        (f.title, f.cross) = (away, away);
        f.title.retarget(0.0, now, d(260), d(320), EASE);
        f.cross.retarget(0.0, now, 0, c(90), FAST);
    }

    /// Whether the swirl of the frame is the color menu's, and how far the
    /// strip and the column of the other one, which lies over it, are shut.
    pub fn paint_at(&self, now: Duration) -> (bool, Option<(f32, f32)>) {
        let Some(c) = &self.color else { return (false, None) };
        match (c.strip.value(now), c.column.value(now)) {
            (0.0, 0.0) => (c.on_top, None),
            (1.0, 1.0) => (!c.on_top, None),
            shut => (!c.on_top, Some(shut)),
        }
    }

    /// Close, from wherever the parts are. The plates and their controls
    /// keep their places and leave with the body.
    pub fn close(&mut self, now: Duration, pace: Pace) {
        self.open = false;
        let (c, d) = (|ms| pace.control(ms), |ms| pace.decor(ms));
        self.gone_at = now + Duration::from_millis(c(100).max(d(CLOSE_MS)));
        let f = &mut self.frame;
        f.ground.retarget(OUT_X, now, 0, c(100), OUT);
        f.top.retarget(OUT_Y, now, d(220), d(200), SHUT);
        f.strip.retarget(1.0, now, 0, d(260), SHUT);
        f.notch.retarget(OUT_X, now, 0, c(100), OUT);
        f.column.retarget(OUT_Y, now, d(200), d(300), SHUT);
        f.swirl.retarget(1.0, now, 0, d(300), SHUT);
        f.frame.retarget(OUT_Y, now, d(200), d(300), SHUT);
        f.body.retarget(OUT_X, now, 0, c(100), OUT);
        for mark in self.marks_mut() {
            mark.leave(now, pace);
        }
    }

    /// Gone: closed, and every part has left.
    pub fn gone(&self, now: Duration) -> bool {
        !self.open && now >= self.gone_at
    }

    /// Something is still on its way.
    pub fn running(&self, now: Duration) -> bool {
        let f = &self.frame;
        let frame = [f.ground, f.top, f.strip, f.notch, f.title, f.cross, f.column, f.swirl, f.frame, f.body];
        (!self.open && !self.gone(now))
            || frame.iter().any(|t| t.running(now))
            || self.page.running(now)
            || self.color.as_ref().is_some_and(|c| c.page.running(now) || c.strip.running(now) || c.column.running(now))
    }

    pub fn frame_at(&self, now: Duration) -> Frame<f32> {
        let f = &self.frame;
        Frame {
            ground: f.ground.value(now),
            top: f.top.value(now),
            strip: f.strip.value(now),
            notch: f.notch.value(now),
            title: f.title.value(now),
            cross: f.cross.value(now),
            column: f.column.value(now),
            swirl: f.swirl.value(now),
            frame: f.frame.value(now),
            body: f.body.value(now),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn all(p: &Panel, now: Duration) -> Vec<f32> {
        let f = p.frame_at(now);
        [f.ground, f.top, f.strip, f.notch, f.title, f.cross, f.column, f.swirl, f.frame, f.body]
            .into_iter()
            .chain(p.page.plates.iter().map(|t| t.value(now)))
            .chain(p.page.rows.iter().flatten().map(|t| t.value(now)))
            .collect()
    }

    #[test]
    fn a_panel_opens_from_away_to_home() {
        let p = Panel::opening("DP-3", &[3, 11], ms(0), Pace::DESIGN);
        let start = p.frame_at(ms(0));
        assert_eq!((start.ground, start.strip, start.title, start.body), (1.0, 1.0, 1.0, 0.0));
        assert!(p.running(ms(500)));
        // The column's swirl is the last part: 360 + 560 ms.
        assert!(!p.running(ms(921)));
        assert!(all(&p, ms(921)).iter().all(|v| *v == 0.0));
    }

    #[test]
    fn controls_are_home_long_before_the_decoration() {
        let p = Panel::opening("DP-3", &[3, 11, 4, 12], ms(0), Pace::DESIGN);
        let controls = |now| p.page.plates.iter().chain(p.page.rows.iter().flatten()).all(|t: &Tween| t.value(now) == 0.0);
        assert!(controls(ms(300)));
        assert!(p.frame_at(ms(300)).swirl == 1.0, "the column's swirl has not started yet");
    }

    #[test]
    fn closing_halfway_through_opening_does_not_jump() {
        let mut p = Panel::opening("DP-3", &[3], ms(0), Pace::DESIGN);
        let before = all(&p, ms(150));
        p.close(ms(150), Pace::DESIGN);
        assert_eq!(all(&p, ms(150)), before);
        assert!(!p.gone(ms(649)));
        assert!(p.gone(ms(650)));
        let f = p.frame_at(ms(650));
        assert_eq!((f.ground, f.top, f.strip, f.body), (OUT_X, OUT_Y, 1.0, OUT_X));
    }

    #[test]
    fn opening_halfway_through_closing_does_not_jump_and_brings_the_body_back() {
        let mut p = Panel::opening("DP-3", &[3], ms(0), Pace::DESIGN);
        p.close(ms(2000), Pace::DESIGN);
        let before = all(&p, ms(2050));
        assert!(before[9] > 0.0, "the body is on its way out");
        p.open(ms(2050), Pace::DESIGN);
        assert_eq!(all(&p, ms(2050)), before);
        assert!(!p.gone(ms(9000)));
        assert!(all(&p, ms(3000)).iter().all(|v| *v == 0.0));
    }

    #[test]
    fn the_pace_stretches_the_motion_or_turns_it_off() {
        let slow = Pace { controls: 6.0, decor: 6.0 };
        let mut p = Panel::opening("DP-3", &[3], ms(0), slow);
        assert!(p.running(ms(5500)) && !p.running(ms(5521)));
        p.close(ms(6000), slow);
        assert!(!p.gone(ms(8999)) && p.gone(ms(9000)));

        let off = Pace { controls: 0.0, decor: 0.0 };
        let mut p = Panel::opening("DP-3", &[3], ms(0), off);
        assert!(all(&p, ms(0)).iter().all(|v| *v == 0.0), "everything is home at once");
        p.close(ms(10), off);
        assert!(p.gone(ms(10)));
    }

    #[test]
    fn the_pages_swap_while_the_frame_stands() {
        let mut p = Panel::opening("DP-3", &[3, 11], ms(0), Pace::DESIGN);
        assert_eq!(p.paint_at(ms(1000)), (false, None));
        p.swap(&COLOR_ROWS, ms(1000), Pace::DESIGN);
        assert!(p.color_shown() && p.running(ms(1001)));
        let f = p.frame_at(ms(1050));
        assert_eq!((f.ground, f.top, f.strip, f.notch, f.column, f.swirl, f.frame, f.body), Default::default());
        assert_eq!(f.title, 1.0, "the new title comes later");
        let color = |p: &Panel| p.color.clone().unwrap().page;
        assert_eq!(color(&p).plates.iter().map(|t| t.value(ms(1000))).collect::<Vec<_>>(), [1.0; 4]);
        assert_eq!((p.page.fade.value(ms(1000)), p.page.fade.value(ms(1060))), (0.0, 1.0));
        // The new swirl grows over the old one.
        assert_eq!(p.paint_at(ms(1079)), (false, None));
        let (under, over) = p.paint_at(ms(1300));
        assert!(!under && over.is_some_and(|(strip, column)| strip < column && column < 1.0), "{over:?}");
        assert_eq!(p.paint_at(ms(1640)), (true, None));
        assert!(!p.running(ms(1641)));

        p.swap(&[3, 11], ms(5000), Pace::DESIGN);
        assert!(!p.color_shown());
        assert_eq!(p.page.plates[0].value(ms(5000)), 1.0, "the control menu slides in anew");
        assert_eq!(p.paint_at(ms(5300)).0, true);
        assert_eq!(p.paint_at(ms(5640)), (false, None));
    }

    #[test]
    fn swapping_back_halfway_does_not_jump() {
        let mut p = Panel::opening("DP-3", &[3, 11], ms(0), Pace::DESIGN);
        p.swap(&COLOR_ROWS, ms(1000), Pace::DESIGN);
        let look = |p: &Panel, now| {
            let c = p.color.as_ref().unwrap();
            let pages = [&p.page, &c.page].map(|q| (q.fade.value(now), q.plates[0].value(now), q.rows[0][0].value(now)));
            (pages, p.paint_at(now))
        };
        let before = look(&p, ms(1030));
        assert!(before.0[0].0 > 0.0 && before.0[0].0 < 1.0);
        p.swap(&[3, 11], ms(1030), Pace::DESIGN);
        assert_eq!(look(&p, ms(1030)), before);
        p.swap(&COLOR_ROWS, ms(1100), Pace::DESIGN);
        let before = look(&p, ms(1300));
        assert!(before.1.1.is_some());
        p.swap(&[3, 11], ms(1300), Pace::DESIGN);
        assert_eq!(look(&p, ms(1300)).1, before.1, "the new swirl shuts again");
        assert_eq!(p.paint_at(ms(1600)), (false, None));
    }

    #[test]
    fn a_closing_panel_keeps_asking_for_frames_until_it_is_gone() {
        let mut p = Panel::opening("DP-3", &[], ms(0), Pace::DESIGN);
        p.close(ms(1000), Pace::DESIGN);
        assert!(p.running(ms(1499)));
        assert!(!p.running(ms(1500)));
    }
}

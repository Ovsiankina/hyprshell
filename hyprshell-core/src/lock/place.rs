//! Where the parts of the lock stand on an output of any size: the column in
//! parts of the width and the height, the rest in pixels from its right rail
//! (`docs/design/lock/HOWTO.md`, "What is on screen"; `source/lock.css` and
//! `tick()` in `lock.js` for the rest). Whole pixels, so nothing is blurred.

use crate::feed;
use crate::mark;
use crate::shapes::PITCH;

pub const RAIL: f32 = 20.0;
/// The gap in the column that holds the title, and the date's line.
pub const NOTCH: f32 = 56.0;
/// Width and height of the three plates, as designed.
pub const PASSWORD: (f32, f32) = (880.0, 96.0);
pub const PLAYER: (f32, f32) = (836.0, 120.0);
pub const MODE: (f32, f32) = (280.0, 54.0);
/// Between two plates.
const GAP: f32 = 3.0;
/// Between two readings, and the pitch of their heartbeats.
pub const CELL_GAP: f32 = 24.0;
pub const BEAT_PITCH: f32 = 2.0;
/// The design's heartbeats have dots this far apart: their width stays whole
/// ones of these.
const BEAT_STEP: f32 = 6.0;
/// The row of shapes in a password plate of the designed width.
const ROW: f32 = 672.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Place {
    /// The column without its rails: from where, how wide.
    pub lx: f32,
    pub lw: f32,
    /// Where the right rail ends and the plates begin.
    pub right: f32,
    /// How high the swirl above the title is.
    pub top: f32,
    /// From dot to dot of the clock, which is 33 of them wide.
    pub pitch: f32,
    /// How many columns the heartbeat of a reading has.
    pub cols: usize,
    /// Where each plate begins, from the top of the screen.
    pub password: f32,
    pub player: Option<f32>,
    pub mode: f32,
    /// How much narrower than designed the password and the player are, on an
    /// output with too little room right of the rail.
    pub shrink: f32,
    /// How many shapes fit before the row shifts.
    pub fit: usize,
}

impl Place {
    /// Where the jokes run by: under the lowest plate, on the line of what is
    /// read, and before the emblem where there is one. And how many lines.
    pub fn jokes(&self, w: f32, h: f32, emblem: bool) -> ([f32; 4], usize) {
        let (x, top) = (self.right + 44.0, self.mode + MODE.1 + 16.0);
        let end = if emblem { w - 72.0 - 232.0 - mark::MARGIN } else { w - 16.0 };
        let rows = ((h - feed::UNDER - top) / feed::LINE).floor().max(0.0);
        let high = rows * feed::LINE;
        ([x, h - feed::UNDER - high, (end - x).max(0.0), high], rows as usize)
    }
}

/// `cells` readings are shown, a player or none, and the field with the day
/// and night plate, or neither of the two: then the player hangs lowest.
pub fn place(w: f32, h: f32, cells: usize, player: bool, field: bool) -> Place {
    let (lx, lw) = ((w * 0.09).round(), (w * 0.34).round());
    let right = lx + lw + RAIL;
    let pitch = (h * 0.026).min((w * 0.57 - 140.0) / 33.0).floor().max(1.0);
    let n = cells.max(1) as f32;
    let cols = ((33.0 * pitch - 5.0 - CELL_GAP * (n - 1.0)) / n / BEAT_STEP).floor().max(1.0) * (BEAT_STEP / BEAT_PITCH);
    let cols = cols as usize;
    // The lowest plate ends 1.05 column offsets above the floor.
    let mode = (h - lx * 1.05).round() - MODE.1;
    let above = |y: f32, height: f32| y - GAP - height;
    let player = player.then(|| if field { above(mode, PLAYER.1) } else { mode + MODE.1 - PLAYER.1 });
    let password = above(player.unwrap_or(mode), PASSWORD.1);
    // A plate shows its round end: 20px stay free beside the widest.
    let shrink = (PASSWORD.0 + 20.0 - (w - right)).max(0.0);
    let fit = (((ROW - shrink - 6.0) / PITCH).floor() as usize).max(4);
    Place { lx, lw, right, top: (h * 0.096).round(), pitch, cols, password, player, mode, shrink, fit }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes::{caret, shift};

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() <= 0.5
    }

    /// `docs/design/lock/source/geometry.txt`.
    #[test]
    fn at_1920_by_1080_every_part_is_where_the_design_measured_it() {
        let p = place(1920.0, 1080.0, 4, true, true);
        assert_eq!((p.lx, p.lw, p.right), (173.0, 653.0, 846.0));
        assert!(near(p.top, 103.7));
        assert_eq!((p.pitch, p.cols), (28.0, 105));
        assert!(near(p.password, 622.4) && near(p.player.unwrap(), 721.4) && near(p.mode, 844.4), "{p:?}");
        assert_eq!((p.shrink, p.fit), (0.0, 13));
    }

    #[test]
    fn three_readings_share_the_width_of_four_and_no_player_lets_the_password_down() {
        let p = place(1920.0, 1080.0, 3, false, true);
        // 3 * 48 * 6 + 2 * 24 = 912 = 4 * 35 * 6 + 3 * 24.
        assert_eq!(p.cols, 144);
        assert_eq!(p.player, None);
        assert!(near(p.password, 745.4), "{p:?}");
    }

    #[test]
    fn the_monitors_on_the_desk() {
        for w in [2560.0, 3440.0] {
            let p = place(w, 1440.0, 3, true, true);
            assert_eq!((p.pitch, p.cols, p.shrink, p.fit), (37.0, 192, 0.0, 13), "{w}");
            assert_eq!(p.right, (w * 0.09).round() + (w * 0.34).round() + 20.0);
        }
    }

    #[test]
    fn without_a_field_the_player_hangs_where_the_lowest_plate_ends() {
        let (with, without) = (place(1920.0, 1080.0, 4, true, true), place(1920.0, 1080.0, 4, true, false));
        assert_eq!(without.player.unwrap() + PLAYER.1, with.mode + MODE.1);
        assert_eq!((without.top, without.right, without.cols), (with.top, with.right, with.cols));
        assert_eq!(place(1920.0, 1080.0, 4, false, false).player, None);
    }

    #[test]
    fn a_narrow_output_gets_narrower_plates_and_fewer_shapes() {
        // 1920 x 1080 at a scale of 1.25.
        let p = place(1536.0, 864.0, 3, true, true);
        assert_eq!((p.right, p.shrink, p.fit), (680.0, 44.0, 12));
        assert_eq!((shift(12, p.fit), shift(14, p.fit), caret(14, p.fit)), (0.0, -96.0, 12.0 * 48.0 + 1.0));
        assert_eq!((caret(0, 13), caret(2, 13)), (0.0, 97.0));
    }
}

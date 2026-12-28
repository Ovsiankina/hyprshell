//! The wallpaper: which of its two pictures it shows, and where the parts
//! that arrive slowly are right now, 1 away and 0 home.

use crate::motion::{Pace, SLOW, Tween};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Wallpaper {
    /// One swirl column with the date in its notch, a ghost clock and the
    /// dot field, on plain ground.
    #[default]
    Slate,
    /// The swirl fills the screen.
    Swirl,
}

impl Wallpaper {
    pub fn other(self) -> Wallpaper {
        match self {
            Wallpaper::Slate => Wallpaper::Swirl,
            Wallpaper::Swirl => Wallpaper::Slate,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Arrival<T> {
    /// The column, falling from above.
    pub column: T,
    /// Its swirl above the date, opening downward.
    pub top: T,
    /// Its swirl below the date, opening upward.
    pub bottom: T,
    /// The swirl that fills the screen, opening upward.
    pub full: T,
}

impl Arrival<Tween> {
    /// Every part away, on its way home.
    pub fn playing(now: Duration, pace: Pace) -> Self {
        let d = |ms| pace.decor(ms);
        let mut a = Arrival { column: Tween::still(1.0), top: Tween::still(1.0), bottom: Tween::still(1.0), full: Tween::still(1.0) };
        a.column.retarget(0.0, now, 0, d(480), SLOW);
        a.top.retarget(0.0, now, d(400), d(520), SLOW);
        a.bottom.retarget(0.0, now, d(400), d(700), SLOW);
        a.full.retarget(0.0, now, 0, d(800), SLOW);
        a
    }

    pub fn running(&self, now: Duration) -> bool {
        [self.column, self.top, self.bottom, self.full].iter().any(|t| t.running(now))
    }

    pub fn at(&self, now: Duration) -> Arrival<f32> {
        Arrival { column: self.column.value(now), top: self.top.value(now), bottom: self.bottom.value(now), full: self.full.value(now) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_column_falls_and_its_windows_open_after_it() {
        let ms = Duration::from_millis;
        let a = Arrival::playing(ms(0), Pace::DESIGN);
        let start = a.at(ms(0));
        assert_eq!((start.column, start.top, start.bottom, start.full), (1.0, 1.0, 1.0, 1.0));
        let mid = a.at(ms(480));
        assert_eq!(mid.column, 0.0);
        assert!(mid.top < 1.0 && mid.top > 0.0);
        // The lower window is the last part: 400 + 700 ms.
        assert!(a.running(ms(1099)) && !a.running(ms(1100)));
        let off = Arrival::playing(ms(0), Pace { controls: 1.0, decor: 0.0 });
        assert!(!off.running(ms(0)) && off.at(ms(0)).bottom == 0.0);
    }
}

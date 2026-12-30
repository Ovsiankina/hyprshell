//! Motion that can be cut short. Lives in `hyprshell-core`: no iced, no clock
//! of its own, every call takes the time.
//!
//! The one rule: interrupting never jumps. `retarget` starts from the value on
//! screen, so a surface closed halfway through opening turns around in place.

use std::time::Duration;

/// CSS-style cubic bezier, `(x1, y1, x2, y2)`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Ease(pub f32, pub f32, pub f32, pub f32);

/// Controls arriving: nearly there in the first frames.
pub const FAST: Ease = Ease(0.12, 0.8, 0.2, 1.0);
/// Swirl, frames and titles arriving at the game's pace.
pub const SLOW: Ease = Ease(0.35, 0.55, 0.2, 1.0);
/// Controls leaving.
pub const OUT: Ease = Ease(0.5, 0.0, 0.9, 0.5);
/// Swirl and frames leaving.
pub const SHUT: Ease = Ease(0.5, 0.0, 0.6, 1.0);
pub const LINEAR: Ease = Ease(0.0, 0.0, 1.0, 1.0);
/// CSS `ease`, which a title's fade uses.
pub const EASE: Ease = Ease(0.25, 0.1, 0.25, 1.0);

impl Ease {
    pub fn at(self, x: f32) -> f32 {
        // Exact at both ends: a turn-around starts at precisely the value on screen.
        if x <= 0.0 {
            return 0.0;
        }
        if x >= 1.0 {
            return 1.0;
        }
        let curve = |a: f32, b: f32, t: f32| {
            let u = 1.0 - t;
            3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
        };
        // x is monotonic in t, so bisection always lands.
        let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
        for _ in 0..24 {
            let mid = (lo + hi) * 0.5;
            if curve(self.0, self.2, mid) < x { lo = mid } else { hi = mid }
        }
        curve(self.1, self.3, (lo + hi) * 0.5)
    }
}

/// One moving value: an offset in px, an alpha, an inset.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tween {
    from: f32,
    to: f32,
    start: Duration,
    duration: Duration,
    ease: Ease,
}

impl Tween {
    pub const fn still(value: f32) -> Self {
        Self { from: value, to: value, start: Duration::ZERO, duration: Duration::ZERO, ease: LINEAR }
    }

    pub fn value(&self, now: Duration) -> f32 {
        if now < self.start {
            return self.from;
        }
        let elapsed = now - self.start;
        if elapsed >= self.duration {
            return self.to;
        }
        self.from + (self.to - self.from) * self.ease.at(elapsed.as_secs_f32() / self.duration.as_secs_f32())
    }

    /// Where it is heading, or rests.
    pub fn target(&self) -> f32 {
        self.to
    }

    /// Head for a new value from wherever this one is right now.
    pub fn retarget(&mut self, to: f32, now: Duration, delay_ms: u64, duration_ms: u64, ease: Ease) {
        *self = Self {
            from: self.value(now),
            to,
            start: now + Duration::from_millis(delay_ms),
            duration: Duration::from_millis(duration_ms),
            ease,
        };
    }

    /// While any tween of a surface is running, ask for the next frame.
    /// When none is, ask for nothing: idle means zero work.
    pub fn running(&self, now: Duration) -> bool {
        self.from != self.to && now < self.start + self.duration
    }

    /// How long until it is there.
    pub fn left(&self, now: Duration) -> Duration {
        if self.running(now) { self.start + self.duration - now } else { Duration::ZERO }
    }
}

/// Delay of control `i` of `n` in a cascade, top to bottom.
pub fn cascade(i: usize, n: usize) -> u64 {
    let step = 16.0_f32.min(180.0 / n.max(1) as f32);
    (i as f32 * step).round() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(v: u64) -> Duration {
        Duration::from_millis(v)
    }

    #[test]
    fn eases_start_and_end_where_they_should() {
        for e in [FAST, SLOW, OUT, SHUT, LINEAR] {
            assert!(e.at(0.0).abs() < 1e-3);
            assert!((e.at(1.0) - 1.0).abs() < 1e-3);
        }
        assert!((LINEAR.at(0.5) - 0.5).abs() < 1e-3);
        assert!(FAST.at(0.2) > 0.6, "controls are mostly there after a fifth of the time");
    }

    #[test]
    fn interrupting_never_jumps() {
        for cut in [0, 15, 40, 60, 89, 90, 200] {
            let mut x = Tween::still(-440.0);
            x.retarget(0.0, ms(1000), 0, 90, FAST);
            let now = ms(1000 + cut);
            let before = x.value(now);
            x.retarget(-440.0, now, 0, 100, OUT);
            assert_eq!(before, x.value(now), "cut after {cut} ms");
            assert_eq!(x.value(now + ms(100)), -440.0);
        }
    }

    #[test]
    fn waiting_for_a_delay_holds_the_current_look() {
        let mut x = Tween::still(0.0);
        x.retarget(1.0, ms(0), 140, 560, SLOW);
        assert_eq!(x.value(ms(139)), 0.0);
        assert!(x.running(ms(139)));
        assert!(!x.running(ms(700)));
    }

    #[test]
    fn long_cascades_are_capped() {
        assert_eq!(cascade(3, 5), 48);
        assert!(cascade(59, 60) <= 180);
    }
}

/// How much longer than designed things take: 1 is the design, 6 is the
/// prototype's slow motion, 0 is no motion at all.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pace {
    /// Controls: rows, plates, the slabs they sit on.
    pub controls: f32,
    /// Decoration: swirls, frames, titles.
    pub decor: f32,
}

impl Pace {
    pub const DESIGN: Pace = Pace { controls: 1.0, decor: 1.0 };

    pub fn control(self, ms: u64) -> u64 {
        (ms as f32 * self.controls).round() as u64
    }

    pub fn decor(self, ms: u64) -> u64 {
        (ms as f32 * self.decor).round() as u64
    }
}

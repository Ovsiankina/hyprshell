//! The slider: rows of small dots that grow together into one bar
//! (`docs/design/specs/options.md`, `grain` in the prototype). What is drawn
//! is a list of [`Dot`]s, one per place of the [`Grid`]; the value on screen
//! is a [`Seen`], which follows the real one over a few frames.

use std::time::Instant;

/// The grid of an options row.
pub const ROWS: usize = 4;
pub const PITCH: f32 = 5.0;
/// Over how many columns the loose dots fade into the ground.
pub const TAIL: f32 = 14.0;
/// A dot's radius as a part of the pitch: 2.2px at 5.
pub const RADIUS: f32 = 0.44;
/// How thin a neck is drawn towards: the control point of its curve, as a
/// part of the radius. In the middle that leaves 0.7 of the dot's width.
pub const NECK: f32 = 0.4;
/// How many columns the edge is ragged over.
const RAG: f64 = 5.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Grid {
    pub columns: usize,
    pub rows: usize,
    pub pitch: f32,
    pub tail: f32,
}

/// One dot as it is drawn. The dots of a grid come column by column.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Dot {
    /// Its radius as a part of a whole dot's.
    pub scale: f32,
    /// Its color: 0 is the bar's, 0.4 is `swirl-2`, 1 is `slit`, straight
    /// lines between them.
    pub step: f32,
    /// Grown together with the dot to its right, and with the one below.
    pub right: bool,
    pub down: bool,
}

impl Grid {
    /// As many columns as fit into `width`.
    pub fn new(width: f32, rows: usize, pitch: f32, tail: f32) -> Self {
        Self { columns: (width / pitch).floor() as usize, rows, pitch, tail }
    }

    /// Four rows, 5px apart: a slider of an options row.
    pub fn row(width: f32) -> Self {
        Self::new(width, ROWS, PITCH, TAIL)
    }

    /// What the dots take up, which is where a hand finds 0 and 1.
    pub fn size(&self) -> (f32, f32) {
        (self.columns as f32 * self.pitch, self.rows as f32 * self.pitch)
    }

    /// The bar reaches a dot when its key is under [`Grid::edge`]. Always the
    /// same for the same place.
    pub fn key(x: usize, y: usize) -> f64 {
        let n = (x as f64 * 12.9 + y as f64 * 78.2).sin() * 43758.5;
        x as f64 + (n - n.floor()) * RAG
    }

    fn edge(&self, value: f32) -> f64 {
        f64::from(value) * (self.columns as f64 + RAG)
    }

    pub fn reached(&self, x: usize, y: usize, value: f32) -> bool {
        x < self.columns && y < self.rows && Self::key(x, y) < self.edge(value) - 0.001
    }

    /// Every dot for a value of 0 to 1.
    pub fn dots(&self, value: f32, muted: bool) -> Vec<Dot> {
        let (edge, nothing) = (self.edge(value), value < 0.001);
        let is = |x: usize, y: usize| self.reached(x, y, value);
        let dot = |(x, y): (usize, usize)| {
            let (right, down) = (is(x, y) && is(x + 1, y), is(x, y) && is(x, y + 1));
            if right || down || is(x, y) && (x > 0 && is(x - 1, y) || y > 0 && is(x, y - 1)) {
                return Dot { scale: 1.0, step: 0.0, right, down };
            }
            // Loose: only these carry the gradient.
            let t = ((Self::key(x, y) - edge + RAG) / (f64::from(self.tail) + RAG)).clamp(0.0, 1.0) as f32;
            let scale = if is(x, y) { 1.0 } else if nothing { 0.5 } else { 0.84 - 0.34 * t };
            Dot { scale, step: if muted || nothing { 1.0 } else { t }, right, down }
        };
        (0..self.columns).flat_map(|x| (0..self.rows).map(move |y| (x, y))).map(dot).collect()
    }
}

/// The value on screen. It goes 40% of what is left in each frame of a 60th
/// of a second, and is there when less than 0.002 is left.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Seen {
    at: f32,
    /// When it last moved; `None` while it rests.
    last: Option<Instant>,
}

impl Seen {
    pub fn at(value: f32) -> Self {
        Self { at: value, last: None }
    }

    pub fn value(&self) -> f32 {
        self.at
    }

    /// Call it before each frame that is drawn. `pace` stretches the time:
    /// 1 is the design's, 0 is there at once. Answers whether it needs
    /// another frame.
    pub fn step(&mut self, to: f32, now: Instant, pace: f32) -> bool {
        // After a rest the first frame is one frame's worth.
        let frames = self.last.map_or(1.0, |last| now.saturating_duration_since(last).as_secs_f32() * 60.0);
        let left = (to - self.at) * 0.6_f32.powf(frames / pace.max(f32::MIN_POSITIVE));
        if pace <= 0.0 || left.abs() < 0.002 {
            (self.at, self.last) = (to, None);
            return false;
        }
        (self.at, self.last) = (to - left, Some(now));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const CONTROL: f32 = 194.0;

    fn at(grid: &Grid, dots: &[Dot], x: usize, y: usize) -> Dot {
        dots[x * grid.rows + y]
    }

    #[test]
    fn as_many_columns_as_fit() {
        let grid = Grid::row(CONTROL);
        assert_eq!((grid.columns, grid.rows), (38, 4));
        assert_eq!(grid.size(), (190.0, 20.0));
        assert_eq!(Grid::row(134.0).size(), (130.0, 20.0));
        let level = Grid::new(324.0, 4, 6.0, 16.0);
        assert_eq!((level.columns, level.size()), (54, (324.0, 24.0)));
    }

    #[test]
    fn the_key_is_the_prototypes() {
        // Computed with the prototype's own `key` in a browser's console.
        let js = |x: f64, y: f64| {
            let n = (x * 12.9 + y * 78.2).sin() * 43758.5;
            x + (n - n.floor()) * 5.0
        };
        assert_eq!(Grid::key(0, 0), 0.0);
        for (x, y) in [(1, 0), (0, 3), (17, 2), (37, 3)] {
            let key = Grid::key(x, y);
            assert_eq!(key, js(x as f64, y as f64));
            assert!(key >= x as f64 && key < x as f64 + 5.0, "an offset of up to 5 columns");
        }
        assert!((Grid::key(1, 0) - 4.9512).abs() < 1e-4 && (Grid::key(17, 2) - 20.8131).abs() < 1e-4);
    }

    #[test]
    fn a_value_only_adds_or_takes_dots_at_the_edge() {
        let grid = Grid::row(CONTROL);
        let all = || (0..grid.columns).flat_map(|x| (0..grid.rows).map(move |y| (x, y)));
        let mut before = 0;
        for step in 0..=20 {
            let (low, high) = ((step - 1).max(0) as f32 / 20.0, step as f32 / 20.0);
            for (x, y) in all() {
                let (was, is) = (grid.reached(x, y, low), grid.reached(x, y, high));
                assert!(is || !was, "a higher value takes no dot away");
                if is != was {
                    let key = Grid::key(x, y);
                    assert!(key >= low as f64 * 43.0 - 0.001 && key < high as f64 * 43.0, "only between the two edges");
                }
            }
            let now = all().filter(|(x, y)| grid.reached(*x, *y, high)).count();
            assert!(now >= before);
            before = now;
        }
        assert_eq!(all().filter(|(x, y)| grid.reached(*x, *y, 0.0)).count(), 0);
        assert_eq!(before, 38 * 4, "at 1 the bar is whole");
    }

    #[test]
    fn it_grows_dot_by_dot() {
        // Not column by column: somewhere a column is reached in part.
        let grid = Grid::row(CONTROL);
        let partly = (0..grid.columns).filter(|x| {
            let n = (0..grid.rows).filter(|y| grid.reached(*x, *y, 0.5)).count();
            n > 0 && n < grid.rows
        });
        assert!(partly.count() >= 2);
    }

    #[test]
    fn reached_neighbours_grow_together() {
        let grid = Grid::row(CONTROL);
        let dots = grid.dots(0.5, false);
        assert_eq!(dots.len(), 38 * 4);
        let is = |x: usize, y: usize| x < grid.columns && y < grid.rows && grid.reached(x, y, 0.5);
        for x in 0..grid.columns {
            for y in 0..grid.rows {
                let dot = at(&grid, &dots, x, y);
                assert_eq!(dot.right, is(x, y) && is(x + 1, y), "{x},{y}");
                assert_eq!(dot.down, is(x, y) && is(x, y + 1), "{x},{y}");
                let held = is(x, y) && (is(x + 1, y) || is(x, y + 1) || x > 0 && is(x - 1, y) || y > 0 && is(x, y - 1));
                if held {
                    assert_eq!((dot.scale, dot.step), (1.0, 0.0), "the bar is whole dots of one ink");
                }
            }
        }
        // The first columns are all reached, so each of their dots is held.
        assert_eq!(at(&grid, &dots, 0, 0), Dot { scale: 1.0, step: 0.0, right: true, down: true });
        assert_eq!(at(&grid, &dots, 0, 3), Dot { scale: 1.0, step: 0.0, right: true, down: false });
    }

    #[test]
    fn loose_dots_fade_and_shrink() {
        let grid = Grid::row(CONTROL);
        let dots = grid.dots(0.5, false);
        let edge = 0.5 * 43.0;
        for x in 27..grid.columns {
            let dot = at(&grid, &dots, x, 0);
            let t = ((Grid::key(x, 0) - edge + 5.0) / 19.0).clamp(0.0, 1.0) as f32;
            assert!((dot.step - t).abs() < 1e-5 && (dot.scale - (0.84 - 0.34 * t)).abs() < 1e-5, "{x}: {dot:?}");
            assert!(!dot.right && !dot.down);
        }
        // 14 columns after the edge the gradient is over.
        let last = at(&grid, &dots, 37, 0);
        assert!((last.scale - 0.5).abs() < 1e-6 && last.step == 1.0, "{last:?}");
    }

    #[test]
    fn a_reached_dot_that_touches_no_other_is_whole() {
        // Search every value for one; the ragged edge leaves some.
        let grid = Grid::row(CONTROL);
        let mut found = 0;
        for step in 1..200 {
            let value = step as f32 / 200.0;
            let dots = grid.dots(value, false);
            let is = |x: usize, y: usize| x < grid.columns && y < grid.rows && grid.reached(x, y, value);
            for x in 0..grid.columns {
                for y in 0..grid.rows {
                    let alone = is(x, y) && !(is(x + 1, y) || is(x, y + 1) || x > 0 && is(x - 1, y) || y > 0 && is(x, y - 1));
                    if alone {
                        found += 1;
                        let dot = at(&grid, &dots, x, y);
                        assert_eq!(dot.scale, 1.0);
                        assert!(dot.step < 5.0 / 19.0, "it carries the gradient's color: {dot:?}");
                        assert_eq!(at(&grid, &grid.dots(value, true), x, y).step, 1.0, "and the ground's when muted");
                    }
                }
            }
        }
        assert!(found > 0);
    }

    #[test]
    fn at_nothing_every_dot_is_small_and_of_the_ground() {
        let grid = Grid::row(CONTROL);
        for muted in [false, true] {
            let dots = grid.dots(0.0, muted);
            assert!(dots.iter().all(|d| *d == Dot { scale: 0.5, step: 1.0, right: false, down: false }));
        }
        // One step up the bar has begun.
        assert!(grid.reached(0, 0, 0.05) && at(&grid, &grid.dots(0.05, false), 0, 0).scale == 1.0);
    }

    #[test]
    fn muted_the_loose_dots_are_the_grounds() {
        let grid = Grid::row(CONTROL);
        let (loud, muted) = (grid.dots(0.5, false), grid.dots(0.5, true));
        for (a, b) in loud.iter().zip(&muted) {
            assert_eq!((a.scale, a.right, a.down), (b.scale, b.right, b.down), "the same shapes");
            let held = a.right || a.down || (a.scale, a.step) == (1.0, 0.0);
            assert_eq!(b.step, if held { 0.0 } else { 1.0 });
        }
    }

    #[test]
    fn a_larger_grid_fades_over_its_own_tail() {
        let level = Grid::new(324.0, 4, 6.0, 16.0);
        let dots = level.dots(0.5, false);
        let edge = 0.5 * 59.0;
        let dot = at(&level, &dots, 40, 1);
        let t = ((Grid::key(40, 1) - edge + 5.0) / 21.0) as f32;
        assert!((dot.step - t).abs() < 1e-5, "{dot:?}");
    }

    const FRAME: Duration = Duration::from_micros(16_667);

    /// Steps frame by frame until it rests; answers the frames it took.
    fn run(seen: &mut Seen, to: f32, start: Instant, pace: f32) -> u32 {
        let mut frames = 0;
        while seen.step(to, start + FRAME * frames, pace) {
            frames += 1;
            assert!(frames < 1000, "it never ends");
        }
        frames + 1
    }

    #[test]
    fn the_seen_value_goes_forty_percent_a_frame() {
        let start = Instant::now();
        let mut seen = Seen::at(0.0);
        assert!(seen.step(1.0, start, 1.0));
        assert!((seen.value() - 0.4).abs() < 1e-6);
        assert!(seen.step(1.0, start + FRAME, 1.0));
        assert!((seen.value() - 0.64).abs() < 1e-4);
        // A frame that comes late has moved as far as the ones it stands for.
        let mut late = Seen::at(0.0);
        late.step(1.0, start, 1.0);
        late.step(1.0, start + 3 * FRAME, 1.0);
        let mut steady = Seen::at(0.0);
        for i in 0..4 {
            steady.step(1.0, start + i * FRAME, 1.0);
        }
        assert!((late.value() - steady.value()).abs() < 1e-4);
    }

    #[test]
    fn it_ends() {
        let start = Instant::now();
        // The whole way: 0.6^13 is under 0.002.
        let mut seen = Seen::at(0.0);
        assert_eq!(run(&mut seen, 1.0, start, 1.0), 13);
        assert_eq!(seen.value(), 1.0, "exactly there");
        assert!(!seen.step(1.0, start + Duration::from_secs(5), 1.0), "and it asks for nothing more");
        // One step of 5%: about 100 ms.
        assert_eq!(run(&mut seen, 0.95, start + Duration::from_secs(6), 1.0), 7);
        assert_eq!(seen.value(), 0.95);
        // Downwards, and from every twentieth to every other.
        for (from, to) in (0..=20).flat_map(|a| (0..=20).map(move |b| (a as f32 / 20.0, b as f32 / 20.0))) {
            let mut seen = Seen::at(from);
            assert!(run(&mut seen, to, start, 1.0) <= 13);
            assert_eq!(seen.value(), to);
        }
    }

    #[test]
    fn a_rest_starts_the_clock_anew() {
        // After a long rest the first frame is one step, not the whole way.
        let start = Instant::now();
        let mut seen = Seen::at(0.0);
        run(&mut seen, 0.5, start, 1.0);
        assert!(seen.step(1.0, start + Duration::from_secs(60), 1.0));
        assert!((seen.value() - 0.7).abs() < 1e-6);
    }

    #[test]
    fn the_pace_stretches_it_and_none_is_at_once() {
        let start = Instant::now();
        let mut slow = Seen::at(0.0);
        let frames = run(&mut slow, 1.0, start, 6.0);
        assert!((70..=78).contains(&frames), "six times slower: {frames}");
        let mut none = Seen::at(0.0);
        assert!(!none.step(1.0, start, 0.0));
        assert_eq!(none.value(), 1.0);
    }

    #[test]
    fn a_turn_starts_from_what_is_seen() {
        let start = Instant::now();
        let mut seen = Seen::at(0.0);
        seen.step(1.0, start, 1.0);
        let was = seen.value();
        assert!(seen.step(0.0, start + FRAME, 1.0));
        assert!((seen.value() - was * 0.6).abs() < 1e-4);
    }
}

//! The living dot field: the motif of `dots`, where dots duplicate into the
//! next cell and merge again, very slowly (`docs/design/specs/living-dots.md`).
//! This is where the dots are; whoever draws them gets a [`Drawn`].
//!
//! Lengths are in cells: 1 is the pitch.

use std::collections::BTreeSet;
use std::hash::{BuildHasher, RandomState};
use std::f64::consts::{PI, SQRT_2};
use std::sync::{Arc, LazyLock};

const RADIUS: f64 = 0.41;
/// Half of a neck's thickness between two neighbours.
const WAIST: f64 = 0.1;
/// What the shader has room for. A field has always fewer links than dots.
pub const ROOM: usize = 40;
/// The motion goes on in steps of at most this many seconds.
const STEP: f64 = 0.05;
/// Dots in a group, and motions at a time.
const GROUP: usize = 5;
const RUNS: usize = 5;

type Cell = (i32, i32);

/// Two dots that are one shape, and the two circles that cut the neck.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Link {
    pub middle: [f32; 2],
    /// Unit vector from one dot to the other.
    pub along: [f32; 2],
    /// Half of the distance between the dots.
    pub half: f32,
    /// How far the circles are from the axis, and their radius.
    pub height: f32,
    pub radius: f32,
}

/// The field as it is now.
#[derive(Clone, PartialEq, Debug)]
pub struct Drawn {
    /// Columns and rows.
    pub size: (u32, u32),
    pub dots: Vec<[f32; 2]>,
    pub links: Vec<Link>,
}

/// The wallpaper's field as designed: what stands where nothing moves.
pub static DESIGN: LazyLock<Arc<Drawn>> = LazyLock::new(|| Field::new(&crate::dots::FIELD, 0).drawn());

#[derive(Clone, PartialEq, Debug)]
struct Dot {
    id: u32,
    cell: Cell,
    at: [f64; 2],
    born: f64,
    busy: bool,
}

/// One dot on its way out of another, or into it.
#[derive(Clone, PartialEq, Debug)]
struct Run {
    done: f64,
    lasts: f64,
    dot: u32,
    other: u32,
    from: [f64; 2],
    to: [f64; 2],
    sides: [Cell; 2],
    merges: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Field {
    size: (i32, i32),
    dots: Vec<Dot>,
    links: Vec<(u32, u32)>,
    /// Cells with a dot, and those beside the path of one that moves.
    held: BTreeSet<Cell>,
    runs: Vec<Run>,
    design: Vec<Cell>,
    now: f64,
    /// Until the next one begins.
    wait: f64,
    next: u32,
    random: u32,
    drawn: Arc<Drawn>,
}

/// Another one each time, so that no two fields move in step.
pub fn seed() -> u32 {
    RandomState::new().hash_one(()) as u32
}

fn centre((i, j): Cell) -> [f64; 2] {
    [f64::from(i) + 0.5, f64::from(j) + 0.5]
}

/// The two cells a diagonal step passes between.
fn sides(a: Cell, b: Cell) -> [Cell; 2] {
    [(a.0, b.1), (b.0, a.1)]
}

/// Height and radius of the circles that cut the neck between two dots.
fn neck(d: f64) -> (f64, f64) {
    let w = RADIUS - (RADIUS - WAIST) * (d / SQRT_2).min(1.0).powi(4);
    let radius = ((d * d / 4.0 + w * w - RADIUS * RADIUS) / (2.0 * (RADIUS - w)).max(1e-6)).min(30.0);
    (((RADIUS + radius).powi(2) - d * d / 4.0).max(0.0).sqrt(), radius)
}

impl Field {
    /// `rows` as in [`crate::dots`].
    pub fn new(rows: &[&str], seed: u32) -> Self {
        let size = (rows.iter().map(|r| r.len()).max().unwrap_or(0) as i32, rows.len() as i32);
        let mut cells: Vec<Cell> = Vec::new();
        let mut put = |cell| {
            cells.iter().position(|c| *c == cell).unwrap_or_else(|| {
                cells.push(cell);
                cells.len() - 1
            }) as u32
        };
        let mut links = Vec::new();
        for (row, j) in rows.iter().zip(0..) {
            for (c, i) in row.chars().zip(0..).filter(|(c, _)| !matches!(c, '.' | ' ')) {
                let here = put((i, j));
                let below = (i + if c == '/' { -1 } else { 1 }, j + 1);
                if c != 'o' && (0..size.0).contains(&below.0) && below.1 < size.1 {
                    links.push((here, put(below)));
                }
            }
        }
        let dots: Vec<Dot> = cells.iter().zip(0..).map(|(&cell, id)| Dot { id, cell, at: centre(cell), born: 0.0, busy: false }).collect();
        let mut field = Self {
            size,
            next: dots.len() as u32,
            dots,
            links,
            held: cells.iter().copied().collect(),
            runs: Vec::new(),
            design: cells,
            now: 0.0,
            wait: 0.8,
            random: seed,
            drawn: Arc::new(Drawn { size: (0, 0), dots: Vec::new(), links: Vec::new() }),
        };
        field.draw();
        field
    }

    pub fn drawn(&self) -> Arc<Drawn> {
        self.drawn.clone()
    }

    /// The motion goes on by so many seconds. Without this call nothing moves.
    pub fn step(&mut self, mut seconds: f64) {
        if seconds <= 0.0 {
            return;
        }
        while seconds > 0.0 {
            self.advance(seconds.min(STEP));
            seconds -= STEP;
        }
        self.draw();
    }

    fn advance(&mut self, dt: f64) {
        self.now += dt;
        self.wait -= dt;
        if self.wait <= 0.0 {
            self.wait = 2.8 + self.random() * 4.4;
            if self.runs.len() < RUNS {
                let more = (self.dots.len() as f64) < self.design.len() as f64 + (self.random() - 0.5) * 6.0;
                let _ = if more { self.duplicate() || self.merge() } else { self.merge() || self.duplicate() };
            }
        }
        for i in (0..self.runs.len()).rev() {
            let run = &mut self.runs[i];
            run.done = (run.done + dt / run.lasts).min(1.0);
            let e = 0.5 - (PI * run.done).cos() / 2.0;
            let at = [0, 1].map(|k| run.from[k] + (run.to[k] - run.from[k]) * e);
            let (dot, over) = (run.dot, run.done >= 1.0);
            self.dot(dot).at = at;
            if over {
                self.end(i);
            }
        }
    }

    fn end(&mut self, i: usize) {
        let run = self.runs.remove(i);
        for side in run.sides {
            self.held.remove(&side);
        }
        self.dot(run.other).busy = false;
        self.dot(run.dot).busy = false;
        if run.merges {
            let cell = self.dot(run.dot).cell;
            self.held.remove(&cell);
            self.dots.retain(|d| d.id != run.dot);
            self.links.retain(|&(a, b)| a != run.dot && b != run.dot);
        }
    }

    /// A twin slides out of a dot into the next cell.
    fn duplicate(&mut self) -> bool {
        if self.dots.len() >= ROOM {
            return false;
        }
        let idle: Vec<(u32, Cell)> = self.dots.iter().filter(|d| !d.busy && self.group(d.id) < GROUP).map(|d| (d.id, d.cell)).collect();
        let mut can = Vec::new();
        for (id, cell) in idle {
            let mut free = Vec::new();
            for (x, y) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
                let to = (cell.0 + x, cell.1 + y);
                let inside = (0..self.size.0).contains(&to.0) && (0..self.size.1).contains(&to.1);
                if inside && !self.held.contains(&to) && self.clear(cell, to) && self.random() < self.weight(to) {
                    free.push(to);
                }
            }
            if let Some(to) = self.pick(&free) {
                can.push((id, cell, to));
            }
        }
        let Some((other, cell, to)) = self.pick(&can) else { return false };
        let dot = self.next;
        self.next += 1;
        self.held.insert(to);
        self.dots.push(Dot { id: dot, cell: to, at: centre(cell), born: self.now, busy: true });
        self.links.push((other, dot));
        self.run(dot, other, (cell, to), false);
        true
    }

    /// A dot at the end of its group slides into the one it hangs on. Only
    /// there: a neck is never cut. And never an older one into a younger:
    /// after a duplicate that would look like a dot walking.
    fn merge(&mut self) -> bool {
        let can: Vec<_> = self
            .dots
            .iter()
            .filter(|b| !b.busy)
            .filter_map(|b| {
                let mut links = self.links.iter().filter(|l| l.0 == b.id || l.1 == b.id);
                let (&(one, two), None) = (links.next()?, links.next()) else { return None };
                let a = self.dots.iter().find(|d| d.id == if one == b.id { two } else { one })?;
                (!a.busy && b.born >= a.born && self.clear(b.cell, a.cell)).then_some((b.id, a.id, (b.cell, a.cell)))
            })
            .collect();
        let Some((dot, other, path)) = self.pick(&can) else { return false };
        self.run(dot, other, path, true);
        true
    }

    fn run(&mut self, dot: u32, other: u32, (from, to): (Cell, Cell), merges: bool) {
        let sides = sides(from, to);
        self.held.extend(sides);
        self.dot(dot).busy = true;
        self.dot(other).busy = true;
        let lasts = 28.0 + self.random() * 8.0;
        self.runs.push(Run { done: 0.0, lasts, dot, other, from: centre(from), to: centre(to), sides, merges });
    }

    fn dot(&mut self, id: u32) -> &mut Dot {
        self.dots.iter_mut().find(|d| d.id == id).expect("a dot that moves stays until it has arrived")
    }

    fn clear(&self, from: Cell, to: Cell) -> bool {
        sides(from, to).iter().all(|side| !self.held.contains(side))
    }

    /// How many dots hang together with this one, itself included.
    fn group(&self, id: u32) -> usize {
        let mut all = vec![id];
        let mut i = 0;
        while let Some(&here) = all.get(i) {
            for &(a, b) in self.links.iter().filter(|l| l.0 == here || l.1 == here) {
                let other = if a == here { b } else { a };
                if !all.contains(&other) {
                    all.push(other);
                }
            }
            i += 1;
        }
        all.len()
    }

    /// How much a cell belongs to the design: the field keeps its silhouette.
    fn weight(&self, (i, j): Cell) -> f64 {
        let near: f64 = self.design.iter().map(|&(x, y)| (-f64::from((x - i).pow(2) + (y - j).pow(2)) / 1.1).exp()).sum();
        (near * 0.7).min(1.0)
    }

    fn pick<T: Copy>(&mut self, all: &[T]) -> Option<T> {
        let at = (self.random() * all.len() as f64) as usize;
        all.get(at).copied()
    }

    /// 0 to 1, the numbers of the design's `lava.js` for the same seed.
    fn random(&mut self) -> f64 {
        self.random = self.random.wrapping_add(0x6d2b_79f5);
        let a = self.random;
        let mut t = (a ^ (a >> 15)).wrapping_mul(1 | a);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }

    fn draw(&mut self) {
        let at = |id: u32| self.dots.iter().find(|d| d.id == id).map(|d| d.at);
        let links = self.links.iter().filter_map(|&(a, b)| {
            let (a, b) = (at(a)?, at(b)?);
            let (x, y) = (b[0] - a[0], b[1] - a[1]);
            let d = x.hypot(y);
            // On top of each other they are one circle.
            (d >= 0.001).then(|| {
                let (height, radius) = neck(d);
                Link {
                    middle: [((a[0] + b[0]) / 2.0) as f32, ((a[1] + b[1]) / 2.0) as f32],
                    along: [(x / d) as f32, (y / d) as f32],
                    half: (d / 2.0) as f32,
                    height: height as f32,
                    radius: radius as f32,
                }
            })
        });
        let links = links.collect();
        let dots = self.dots.iter().map(|d| d.at.map(|v| v as f32)).collect();
        self.drawn = Arc::new(Drawn { size: (self.size.0 as u32, self.size.1 as u32), dots, links });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dots::FIELD;

    /// What the design's `lava.js` gives for the same rows, seed and steps.
    #[test]
    fn the_motion_is_the_designs() {
        for (rows, seed, at) in [
            (&FIELD[..], 7, [(20, 24, 8, 147.999863, 63.999863), (600, 26, 10, 152.039904, 69.616039), (72000, 27, 11, 168.704769, 72.739379)]),
            (&FIELD[..5], 11, [(600, 23, 9, 161.029165, 54.295147), (2400, 22, 8, 148.785437, 53.064596), (72000, 22, 8, 147.897088, 51.983969)]),
        ] {
            let mut field = Field::new(rows, seed);
            let mut done = 0;
            for (steps, dots, links, x, y) in at {
                (done..steps).for_each(|_| field.advance(STEP));
                done = steps;
                field.draw();
                let sum = |k: usize| field.dots.iter().map(|d| d.at[k]).sum::<f64>();
                assert_eq!((field.dots.len(), field.drawn.links.len()), (dots, links), "{seed} {steps}");
                assert!((sum(0) - x).abs() < 1e-4 && (sum(1) - y).abs() < 1e-4, "{seed} {steps}: {} {}", sum(0), sum(1));
            }
        }
    }

    #[test]
    fn it_begins_as_the_design_and_stays_close_to_it() {
        let mut field = Field::new(&FIELD, 3);
        assert_eq!((field.drawn().size, field.drawn().dots.len(), field.drawn().links.len()), ((13, 7), 24, 8));
        for _ in 0..3600 {
            field.step(1.0);
            assert!((20..=28).contains(&field.dots.len()), "{}", field.dots.len());
            assert!(field.links.len() < field.dots.len() && field.runs.len() <= RUNS);
        }
    }

    #[test]
    fn the_neck_is_the_tables() {
        for (d, radius, height) in [(0.2, 30.0, 30.4098), (0.6, 4.0753, 4.4753), (1.0, 1.2417, 1.5742), (SQRT_2, 0.5515, 0.6515)] {
            let (h, r) = neck(d);
            assert!((h - height).abs() < 1e-3 && (r - radius).abs() < 1e-3, "{d}: {h} {r}");
        }
    }
}

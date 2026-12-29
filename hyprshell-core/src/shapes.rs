//! What was typed into a password field, as a row of shapes: one for each
//! letter, picked at random, so that it says how many there are and nothing
//! else. The lock screen and the permission card draw the same row.
//!
//! The times are `shape` in `docs/design/motion.json`: a shape lands torn, in
//! held frames of 0.2 s, shivers while the password is checked and breaks up
//! where it stood.

use crate::motion::Pace;
use std::time::Duration;

/// The shapes of `docs/design/assets/shapes/`.
pub const SHAPES: [&str; 20] = [
    "blob", "splat", "puddle", "drip", "bean", "pair", "trio", "clover", "petal", "slab", "leaf", "tri", "kite", "hex", "star",
    "burst", "arch", "pill", "step", "cross",
];
/// From one shape to the next.
pub const PITCH: f32 = 48.0;
/// A shape is not one of the last so many.
const APART: usize = 8;

const SHIVER_MS: u64 = 420;
const BREAK_MS: u64 = 120;

const WHOLE: Glitch = Glitch::WHOLE;
const fn torn(red: f32, cyan: f32, top: f32, bottom: f32) -> Glitch {
    Glitch { red, cyan, top, bottom }
}
/// Held frames: from when, and how the shape is drawn from then on.
const ARRIVE: [(u64, Glitch); 5] =
    [(0, torn(-9.0, 8.0, 0.10, 0.58)), (52, torn(-6.0, 7.0, 0.34, 0.0)), (100, torn(-4.0, 4.0, 0.0, 0.0)), (152, torn(-2.0, 2.0, 0.0, 0.0)), (200, WHOLE)];
const SHIVER: [(u64, Glitch); 3] = [(0, torn(-2.0, 2.0, 0.0, 0.0)), (139, torn(2.0, -3.0, 0.0, 0.0)), (277, torn(-3.0, 1.0, 0.0, 0.0))];
const BREAK: [(u64, Glitch); 3] = [(0, torn(-6.0, 6.0, 0.0, 0.38)), (41, torn(9.0, -9.0, 0.52, 0.12)), (80, torn(-12.0, 12.0, 0.22, 0.66))];

/// How a shape is drawn in one held frame: itself, a copy in `glitch-red`
/// moved by `red` px and one in `glitch-cyan` moved by `cyan`, all three cut
/// to a band: `top` and `bottom` are the parts of its height that are cut off.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Glitch {
    pub red: f32,
    pub cyan: f32,
    pub top: f32,
    pub bottom: f32,
}

impl Glitch {
    pub const WHOLE: Glitch = torn(0.0, 0.0, 0.0, 0.0);
}

#[derive(Clone, PartialEq, Debug)]
pub struct ShapeView {
    /// One of [`SHAPES`].
    pub name: &'static str,
    /// From the first place of the row, px, before the row is shifted.
    pub x: f32,
    pub glitch: Glitch,
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Shape {
    name: &'static str,
    born: Duration,
}

/// Shapes that break up where they stood.
#[derive(Clone, PartialEq, Debug)]
struct Broken {
    shapes: Vec<&'static str>,
    since: Duration,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Row {
    pace: Pace,
    seed: u64,
    /// The shapes a letter can become.
    pub set: Vec<&'static str>,
    shapes: Vec<Shape>,
    /// They are those of the password that is being checked, since then.
    held: Option<Duration>,
    broken: Option<Broken>,
}

impl Row {
    /// `seed` picks the shapes; any number that is not the same every time
    /// will do. `set`: only these stand for letters. One is enough, none is not.
    pub fn new(pace: Pace, seed: u64, set: Vec<&'static str>) -> Row {
        // xorshift does not leave zero.
        Row { pace, seed: seed | 1, set, shapes: Vec::new(), held: None, broken: None }
    }

    #[allow(clippy::len_without_is_empty)]
    pub fn len(&self) -> usize {
        self.shapes.len()
    }

    /// One more letter.
    pub fn push(&mut self, now: Duration) {
        let name = self.pick();
        self.shapes.push(Shape { name, born: now });
    }

    /// One letter less.
    pub fn pop(&mut self) {
        self.shapes.pop();
    }

    /// The password is being checked from now on.
    pub fn hold(&mut self, now: Duration) {
        self.held.get_or_insert(now);
    }

    pub fn held(&self) -> bool {
        self.held.is_some()
    }

    /// The shapes break up where they stand.
    pub fn wipe(&mut self, now: Duration) {
        let shapes: Vec<_> = self.shapes.drain(..).map(|s| s.name).collect();
        self.held = None;
        if !shapes.is_empty() && self.pace.decor(BREAK_MS) > 0 {
            self.broken = Some(Broken { shapes, since: now });
        }
    }

    /// Any shape but the last eight. The key has no part in it.
    fn pick(&mut self) -> &'static str {
        // Of a short list as many as leave a choice.
        let apart = APART.min(self.set.len().saturating_sub(1));
        loop {
            self.seed ^= self.seed << 13;
            self.seed ^= self.seed >> 7;
            self.seed ^= self.seed << 17;
            let name = self.set[(self.seed >> 32) as usize % self.set.len()];
            let recent = &self.shapes[self.shapes.len().saturating_sub(apart)..];
            if recent.iter().all(|s| s.name != name) {
                return name;
            }
        }
    }

    /// Call with every message, before anything else.
    pub fn advance(&mut self, now: Duration) {
        if self.broken.as_ref().is_some_and(|b| now >= b.since + self.ms(BREAK_MS)) {
            self.broken = None;
        }
    }

    /// A decoration's time at this pace.
    fn ms(&self, ms: u64) -> Duration {
        Duration::from_millis(self.pace.decor(ms))
    }

    /// The frame of `frames` that holds `since` after its start, and when
    /// the next one comes.
    fn frame(&self, frames: &[(u64, Glitch)], since: Duration) -> (Glitch, Option<Duration>) {
        let now = frames.iter().rposition(|(from, _)| since >= self.ms(*from)).unwrap_or(0);
        (frames[now].1, frames.get(now + 1).map(|(from, _)| self.ms(*from)))
    }

    fn glitch(&self, shape: &Shape, now: Duration) -> (Glitch, Option<Duration>) {
        if self.pace.decor == 0.0 {
            return (WHOLE, None);
        }
        if let Some(held) = self.held {
            // Not stretched by the pace: the design's loop has one length.
            let since = now.saturating_sub(held);
            let turn = Duration::from_millis(SHIVER_MS);
            let turns = (since.as_millis() / turn.as_millis()) as u32;
            let into = since - turn * turns;
            let at = SHIVER.iter().rposition(|(from, _)| into >= Duration::from_millis(*from)).unwrap_or(0);
            let next = SHIVER.get(at + 1).map_or(turn, |(from, _)| Duration::from_millis(*from));
            return (SHIVER[at].1, Some(held + turn * turns + next));
        }
        let (glitch, next) = self.frame(&ARRIVE, now.saturating_sub(shape.born));
        (glitch, next.map(|at| shape.born + at))
    }

    /// When a shape has its next held frame.
    pub fn wake(&self, now: Duration) -> Option<Duration> {
        let broken = self.broken.as_ref().map(|b| {
            let next = self.frame(&BREAK, now.saturating_sub(b.since)).1.unwrap_or(self.ms(BREAK_MS));
            b.since + next
        });
        self.shapes.iter().filter_map(|s| self.glitch(s, now).1).chain(broken).min()
    }

    /// The row. How many fit is the drawer's business: [`shift`] says how far
    /// it is moved, [`caret`] where the caret stands.
    pub fn view(&self, now: Duration) -> Vec<ShapeView> {
        self.shapes.iter().enumerate().map(|(i, s)| ShapeView { name: s.name, x: i as f32 * PITCH, glitch: self.glitch(s, now).0 }).collect()
    }

    /// The shapes that break up, in a layer nothing moves: the row as it was.
    pub fn broken(&self, now: Duration) -> Vec<ShapeView> {
        self.broken.as_ref().filter(|b| now < b.since + self.ms(BREAK_MS)).map_or_else(Vec::new, |b| {
            let glitch = self.frame(&BREAK, now.saturating_sub(b.since)).0;
            b.shapes.iter().enumerate().map(|(i, &name)| ShapeView { name, x: i as f32 * PITCH, glitch }).collect()
        })
    }
}

/// How far the row of `n` shapes is moved when `fit` of them fit.
pub fn shift(n: usize, fit: usize) -> f32 {
    -(n.saturating_sub(fit) as f32) * PITCH
}

/// Where the caret stands, from the first place of the row.
pub fn caret(n: usize, fit: usize) -> f32 {
    if n == 0 { 0.0 } else { n.min(fit) as f32 * PITCH + 1.0 }
}

//! The three pictures from the game's menus, and how they arrive: broken,
//! like a video that lost its keyframe.
//!
//! A [`Mark`] says when each frame is due and what kind of frame it is (a
//! [`Beat`]). It never moves and never fades. What a frame does to the picture
//! is a [`Cut`]: a function of the arrival's seed and the frame's number, so
//! that whoever draws it (`hyprshell/src/mark.rs`) can apply every beat once,
//! in order, however many it has missed. The numbers are the prototype's
//! `mosh` and `unmosh`.
//!
//! Wiring: keep the `Mark` with the surface it stands on, call `advance` with
//! every message, wake the shell at `next_deadline`, draw `view`.

use crate::motion::Pace;
use std::time::Duration;

/// Room around the mark for the pieces that fly off, logical px.
pub const MARGIN: f32 = 60.0;
/// The most bands and slices one frame has; the shader has room for them.
pub const MAX_BANDS: usize = 40;
pub const MAX_SLICES: usize = 9;
pub const MAX_BLOCKS: usize = 400;

const STEP_MS: u64 = 34;
const STEPS: f32 = 30.0;
const EXIT_STEP_MS: u64 = 25;
const EXIT_STEPS: u32 = 4;
/// Blocks keep their direction for so many frames.
const DRAG_STEPS: u32 = 5;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Which {
    /// Ask.
    Antenna,
    /// Control.
    Emblem,
    /// The color menu.
    Brain,
    /// The emblem at the lock's size.
    Lock,
}

impl Which {
    /// Its size where the design hangs it, logical px.
    pub fn size(self) -> (f32, f32) {
        match self {
            Which::Antenna => (104.0, 193.0),
            Which::Emblem => (118.0, 49.0),
            Which::Brain => (92.0, 108.0),
            Which::Lock => (232.0, 96.0),
        }
    }

    /// The same with the margin around it.
    pub fn sheet(self) -> (f32, f32) {
        let (w, h) = self.size();
        (w + 2.0 * MARGIN, h + 2.0 * MARGIN)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// The whole mark, to break up from.
    Whole,
    /// A few red and cyan slices, to arrive from.
    Litter,
    Arrive,
    Leave,
}

/// One frame.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Beat {
    pub kind: Kind,
    /// How broken the picture is, 1 to 0.
    pub left: f32,
    /// The part of the blocks that is put right, or wiped.
    land: f32,
    wipe: f32,
    /// How far red and cyan are apart, 1 to 0.
    split: f32,
    /// The frame that chose where the blocks are dragged, and its `left`.
    drag: (u32, f32),
}

/// What is on screen: nothing but the plain mark when there are no beats.
#[derive(Clone, PartialEq, Debug)]
pub struct MarkView {
    pub which: Which,
    pub seed: u64,
    /// Every frame of this picture so far, oldest first.
    pub beats: Vec<Beat>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Block {
    Stay,
    /// The block of the whole mark.
    Land,
    Wipe,
    /// The last frame's picture from so far away, over what is there.
    Drag(f32, f32),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ink {
    Good,
    Red,
    Cyan,
}

/// A slice of the mark laid over the picture, shifted sideways.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Slice {
    pub y: f32,
    pub height: f32,
    pub shift: f32,
    pub ink: Ink,
    /// Nothing of the picture stays under it.
    pub clears: bool,
}

/// What one beat does to the picture: the blocks first, then the slices.
#[derive(Clone, PartialEq, Debug)]
pub struct Cut {
    pub block: (f32, f32),
    pub cols: u32,
    pub blocks: Vec<Block>,
    pub slices: Vec<Slice>,
}

/// Down to `until`, red is pulled left and cyan right by `shift`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Band {
    pub until: f32,
    pub shift: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Stage {
    Gone,
    Arriving,
    Whole,
    /// So many frames of the exit are out.
    Leaving(u32),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Mark {
    which: Which,
    stage: Stage,
    seed: u64,
    beats: Vec<Beat>,
    /// How many of them dragged blocks.
    smears: u32,
    /// How far it has come, 0 to 1.
    p: f32,
    drag: (u32, f32),
    next: Duration,
    step: Duration,
}

impl Mark {
    pub fn new(which: Which) -> Mark {
        let zero = Duration::ZERO;
        Mark { which, stage: Stage::Gone, seed: 0, beats: Vec::new(), smears: 0, p: 0.0, drag: (0, 0.0), next: zero, step: zero }
    }

    /// Arrive, `wait` ms from now; at once from whatever is left of it.
    pub fn arrive(&mut self, now: Duration, wait: u64, pace: Pace) {
        let fresh = self.stage == Stage::Gone;
        if matches!(self.stage, Stage::Arriving | Stage::Whole) {
            return;
        }
        if pace.decor(STEP_MS) == 0 {
            self.stage = Stage::Whole;
            return self.beats.clear();
        }
        if fresh {
            self.start(now);
            self.p = 0.0;
        }
        self.stage = Stage::Arriving;
        self.step = Duration::from_millis(pace.decor(STEP_MS));
        self.next = now + Duration::from_millis(if fresh { pace.decor(wait) } else { 0 });
    }

    /// Break up, from whatever is on screen.
    pub fn leave(&mut self, now: Duration, pace: Pace) {
        match self.stage {
            Stage::Gone | Stage::Leaving(_) => return,
            Stage::Whole => {
                self.start(now);
                self.beat(Kind::Whole, 0.0, 0.0, 0.0, 0.0);
                self.p = 1.0;
            }
            Stage::Arriving => {}
        }
        if self.beats.is_empty() || pace.decor(EXIT_STEP_MS) == 0 {
            self.stage = Stage::Gone;
            return self.beats.clear();
        }
        self.stage = Stage::Leaving(0);
        self.step = Duration::from_millis(pace.decor(EXIT_STEP_MS));
        self.next = now;
        self.advance(now);
    }

    pub fn advance(&mut self, now: Duration) {
        while self.next_deadline().is_some_and(|at| at <= now) {
            self.next += self.step;
            match self.stage {
                Stage::Arriving if self.p > 1.0 - 0.5 / STEPS => {
                    self.stage = Stage::Whole;
                    self.beats.clear();
                }
                Stage::Arriving => {
                    if self.beats.is_empty() {
                        self.beat(Kind::Litter, 1.0, 0.0, 0.0, 0.0);
                    }
                    let left = 1.0 - self.p;
                    self.beat(Kind::Arrive, left, self.p.powf(1.4) * 0.55, 0.0, left);
                    self.p += 1.0 / STEPS;
                }
                Stage::Leaving(EXIT_STEPS) => {
                    self.stage = Stage::Gone;
                    self.beats.clear();
                }
                Stage::Leaving(n) => {
                    let n = n + 1;
                    let k = n as f32;
                    self.beat(Kind::Leave, 0.3 + k * 0.12, 0.0, 0.16 + k * 0.14, k / 5.0);
                    self.p = (self.p - 0.25).max(0.0);
                    self.stage = Stage::Leaving(n);
                }
                Stage::Gone | Stage::Whole => {}
            }
        }
    }

    /// When the next frame is due. `None` once it stands or is gone.
    pub fn next_deadline(&self) -> Option<Duration> {
        matches!(self.stage, Stage::Arriving | Stage::Leaving(_)).then_some(self.next)
    }

    pub fn view(&self) -> Option<MarkView> {
        let shown = self.stage == Stage::Whole || !self.beats.is_empty();
        shown.then(|| MarkView { which: self.which, seed: self.seed, beats: self.beats.clone() })
    }

    /// A new picture. The shell's clock makes it another one every time.
    fn start(&mut self, now: Duration) {
        self.seed = now.as_nanos() as u64;
        self.beats.clear();
        self.smears = 0;
    }

    fn beat(&mut self, kind: Kind, left: f32, land: f32, wipe: f32, split: f32) {
        if matches!(kind, Kind::Arrive | Kind::Leave) {
            if self.smears.is_multiple_of(DRAG_STEPS) || wipe > 0.0 {
                self.drag = (self.beats.len() as u32, left);
            }
            self.smears += 1;
        }
        self.beats.push(Beat { kind, left, land, wipe, split, drag: self.drag });
    }
}

impl MarkView {
    /// What beat `n` does to the picture.
    pub fn cut(&self, n: usize) -> Cut {
        let beat = self.beats[n];
        let (w, h) = self.which.sheet();
        let block = ((w / 15.0).round().max(8.0), (h / 20.0).round().max(6.0));
        let cols = (w / block.0).ceil() as u32;
        let count = cols as usize * (h / block.1).ceil() as usize;
        let (mut r, mut drags) = (Rng::new(self.seed, n as u64), Rng::new(self.seed, u64::from(beat.drag.0) | 1 << 32));
        let pull = beat.drag.1;
        let blocks = (0..count)
            .map(|_| {
                // Drawn for every block, so that a block keeps its own.
                let (moves, x, y) = (drags.next(), drags.next(), drags.next());
                match beat.kind {
                    Kind::Whole => Block::Land,
                    Kind::Litter => Block::Stay,
                    _ if r.next() < beat.wipe => Block::Wipe,
                    _ if r.next() < beat.land => Block::Land,
                    _ if moves < 0.55 * pull + 0.1 => Block::Drag((x - 0.5) * 46.0 * pull, (y - 0.35) * 16.0 * pull),
                    _ => Block::Stay,
                }
            })
            .collect();
        let bad = |r: &mut Rng| if r.next() < 0.5 { Ink::Red } else { Ink::Cyan };
        let slices = match beat.kind {
            Kind::Whole | Kind::Leave => Vec::new(),
            Kind::Litter => (0..MAX_SLICES)
                .map(|i| Slice {
                    y: r.next() * h,
                    height: 4.0 + r.next() * 22.0,
                    shift: (r.next() - 0.5) * 90.0,
                    ink: if i % 2 == 0 { Ink::Red } else { Ink::Cyan },
                    clears: false,
                })
                .collect(),
            Kind::Arrive => (0..(5.0 * beat.left * beat.left + r.next() * 1.4).round() as usize)
                .map(|_| Slice {
                    y: r.next() * h,
                    height: 3.0 + r.next() * 16.0,
                    clears: r.next() < 0.5,
                    ink: if r.next() < 0.4 + (1.0 - beat.left) * 0.4 { Ink::Good } else { bad(&mut r) },
                    shift: (r.next() - 0.5) * 60.0 * beat.left,
                })
                .collect(),
        };
        Cut { block, cols, blocks, slices }
    }

    /// How far red and cyan are pulled apart in the frame of beat `n`.
    pub fn bands_of(&self, n: usize) -> Vec<Band> {
        let left = self.beats[n].split;
        let height = self.which.sheet().1;
        let base = 2.0 + 15.0 * left.powf(0.8);
        let mut r = Rng::new(self.seed, n as u64 | 2 << 32);
        let mut bands = Vec::new();
        let mut until = 0.0;
        while until < height {
            until += 8.0 + r.next() * 34.0;
            let far = if r.next() < 0.16 * left { 2.4 } else { 1.0 };
            bands.push(Band { until, shift: base * (0.6 + r.next() * 0.8) * far });
        }
        bands
    }
}

/// splitmix64: a stream of its own for every seed and frame.
pub(crate) struct Rng(u64);

impl Rng {
    pub(crate) fn new(seed: u64, stream: u64) -> Rng {
        Rng(seed ^ stream.wrapping_mul(0xD6E8_FEB8_6659_FD93))
    }

    /// 0 to 1, without 1.
    pub(crate) fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    /// Let it run to `end`, woken only when it asks to be.
    fn run(mark: &mut Mark, end: Duration) {
        while let Some(at) = mark.next_deadline().filter(|at| *at <= end) {
            mark.advance(at);
        }
    }

    fn arriving() -> Mark {
        let mut mark = Mark::new(Which::Antenna);
        mark.arrive(ms(1000), 200, Pace::DESIGN);
        mark
    }

    #[test]
    fn it_arrives_in_thirty_frames_and_then_asks_for_nothing() {
        let mut mark = arriving();
        assert_eq!((mark.view(), mark.next_deadline()), (None, Some(ms(1200))));
        run(&mut mark, ms(1200));
        // The litter it starts from, and the first frame.
        assert_eq!(mark.view().unwrap().beats.len(), 2);
        run(&mut mark, ms(1200 + 29 * 34));
        let torn = mark.view().unwrap();
        assert_eq!(torn.beats.len(), 31);
        assert!(torn.beats.last().unwrap().left < 0.04);
        run(&mut mark, ms(1200 + 30 * 34));
        assert_eq!(mark.view().unwrap().beats, [], "the plain mark");
        assert_eq!(mark.next_deadline(), None);
    }

    #[test]
    fn a_late_wake_up_catches_up() {
        let (mut late, mut prompt) = (arriving(), arriving());
        late.advance(ms(1500));
        run(&mut prompt, ms(1500));
        assert_eq!(late, prompt);
    }

    #[test]
    fn it_leaves_in_four_frames_on_the_spot() {
        let mut mark = arriving();
        run(&mut mark, ms(9000));
        mark.leave(ms(9000), Pace::DESIGN);
        let torn = mark.view().unwrap();
        assert_eq!(torn.beats.iter().map(|b| b.kind).collect::<Vec<_>>(), [Kind::Whole, Kind::Leave]);
        run(&mut mark, ms(9099));
        assert_eq!(mark.view().unwrap().beats.len(), 5);
        run(&mut mark, ms(9100));
        assert_eq!((mark.view(), mark.next_deadline()), (None, None));
    }

    #[test]
    fn leaving_in_the_middle_starts_from_the_torn_picture_and_so_does_coming_back() {
        let mut mark = arriving();
        run(&mut mark, ms(1500));
        let torn = mark.view().unwrap();
        mark.leave(ms(1500), Pace::DESIGN);
        let after = mark.view().unwrap();
        assert_eq!(after.seed, torn.seed, "the same picture goes on");
        assert_eq!(after.beats[..torn.beats.len()], torn.beats);
        assert_eq!(after.beats.len(), torn.beats.len() + 1);

        mark.arrive(ms(1510), 200, Pace::DESIGN);
        assert_eq!(mark.next_deadline(), Some(ms(1510)), "no wait: it is still there");
        run(&mut mark, ms(9000));
        assert_eq!(mark.view().unwrap().beats, []);
    }

    #[test]
    fn told_twice_it_does_not_start_over() {
        let mut mark = arriving();
        run(&mut mark, ms(1500));
        let before = mark.clone();
        mark.arrive(ms(1501), 200, Pace::DESIGN);
        assert_eq!(mark, before);
        mark.leave(ms(1501), Pace::DESIGN);
        let before = mark.clone();
        mark.leave(ms(1502), Pace::DESIGN);
        assert_eq!(mark, before);
    }

    #[test]
    fn before_its_first_frame_there_is_nothing_to_break_up() {
        let mut mark = arriving();
        mark.leave(ms(1100), Pace::DESIGN);
        assert_eq!((mark.view(), mark.next_deadline()), (None, None));
    }

    #[test]
    fn without_decoration_it_is_whole_at_once_and_gone_at_once() {
        let off = Pace { controls: 1.0, decor: 0.0 };
        let mut mark = Mark::new(Which::Antenna);
        mark.arrive(ms(5), 200, off);
        assert_eq!((mark.view().unwrap().beats, mark.next_deadline()), (vec![], None));
        mark.leave(ms(6), off);
        assert_eq!((mark.view(), mark.next_deadline()), (None, None));
    }

    #[test]
    fn every_arrival_is_another_one() {
        let mut mark = arriving();
        run(&mut mark, ms(1200));
        let first = mark.view().unwrap();
        run(&mut mark, ms(3000));
        mark.leave(ms(3000), Pace::DESIGN);
        run(&mut mark, ms(4000));
        mark.arrive(ms(4000), 200, Pace::DESIGN);
        run(&mut mark, ms(4200));
        let second = mark.view().unwrap();
        assert_ne!(first.cut(1), second.cut(1));
        assert_eq!(first.cut(1), first.cut(1), "but one frame is one picture");
    }

    #[test]
    fn correct_blocks_land_more_and_more() {
        let mut mark = arriving();
        run(&mut mark, ms(1200 + 29 * 34));
        let v = mark.view().unwrap();
        let landed = |n: usize| v.cut(n).blocks.iter().filter(|b| **b == Block::Land).count();
        assert_eq!(v.cut(1).blocks.len(), 15 * 20);
        assert_eq!(landed(1), 0);
        assert!((100..230).contains(&landed(30)), "{}", landed(30));
        assert!(v.cut(0).slices.len() == 9 && v.cut(0).slices.iter().all(|s| s.ink != Ink::Good));
    }

    #[test]
    fn motion_is_kept_for_five_frames() {
        let mut mark = arriving();
        run(&mut mark, ms(1500));
        let v = mark.view().unwrap();
        // One block, over the frames in which it does not land.
        let drags = |n: usize| v.cut(n).blocks;
        let same = drags(1).iter().zip(drags(2)).filter(|(a, b)| matches!((a, b), (Block::Drag(..), Block::Drag(..)))).all(|(a, b)| *a == b);
        assert!(same && drags(1) != drags(6));
    }

    #[test]
    fn red_and_cyan_close_on_the_mark() {
        let mut mark = arriving();
        run(&mut mark, ms(1200 + 29 * 34));
        let v = mark.view().unwrap();
        let widest = |n: usize| v.bands_of(n).iter().map(|b| b.shift).fold(0.0, f32::max);
        assert!(widest(1) > 10.0 && widest(30) < 5.0, "{} {}", widest(1), widest(30));
        let bands = v.bands_of(1);
        assert!(bands.last().unwrap().until >= Which::Antenna.sheet().1);
        assert!(bands.len() <= MAX_BANDS);
    }
}

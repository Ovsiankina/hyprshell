//! A picture of more than fits on the screen: turn the wheel over a box, look,
//! and put what is new below what was there.
//!
//! No program says how far it scrolled, so each look is compared with the one
//! before. That has limits a plugin in the compositor would share, because a
//! page is only drawn where it is seen:
//! - What moves by itself (a video, an animation) over most of the box looks
//!   like nothing that was there before.
//! - What stands still beside what scrolls is cut into the picture again and
//!   again: pick the part that scrolls. Bars above and below it are fine.
//! - Lines that repeat exactly say nothing about how far they went.

use super::{Frame, Rect, Runner, Screen, SnipError, capture, wheel::Wheel};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Asks a scroll to end. Clones are the same.
#[derive(Clone, Debug, Default)]
pub struct Halt(Arc<AtomicBool>);

impl Halt {
    pub fn now(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub(super) fn asked(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

impl PartialEq for Halt {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// Longer pictures are of no use to a viewer, and a feed has no end.
const TALLEST: usize = 20_000;
/// Between two looks.
const LOOK: Duration = Duration::from_millis(60);
/// Without a change, so many looks after the wheel turned and moved something,
/// or moved nothing yet: a program may take its time.
const RESTED: u32 = 2;
const PATIENT: u32 = 6;
/// The wheel turned so often for nothing: this is the end.
const TURNS: u32 = 2;
/// One turn moves at most this part of the box.
const STRIDE: f32 = 0.4;
/// So long without anything known from before.
const LOST: Duration = Duration::from_millis(2500);

/// Why a picture may be shorter than the page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum End {
    /// The wheel moves nothing any more, or it was asked to end.
    Done,
    /// It never moved.
    Still,
    Tallest,
    Lost,
}

impl End {
    /// For the note, when there is something to say.
    pub fn why(self) -> Option<&'static str> {
        match self {
            End::Done => None,
            End::Still => Some("nothing scrolled there"),
            End::Tallest => Some("cut off: that is as tall as a picture gets"),
            End::Lost => Some("ends early: what came next looked like nothing before it"),
        }
    }
}

/// The screen and the hand, so that a test can be both.
pub(super) trait Page {
    fn look(&mut self) -> Result<Frame, SnipError>;
    /// The wheel, downwards. `false` while the pointer is not over the box:
    /// the user has it.
    fn turn(&mut self, notches: i32) -> bool;
    fn rest(&mut self, time: Duration);
    fn now(&self) -> Duration;
}

struct Live<'a> {
    runner: &'a dyn Runner,
    screen: &'a Screen,
    rect: Rect,
    wheel: Wheel,
    start: Instant,
}

impl Page for Live<'_> {
    fn look(&mut self) -> Result<Frame, SnipError> {
        Ok(self.screen.picture(&capture(self.runner, &self.screen.name)?, self.rect))
    }

    fn turn(&mut self, notches: i32) -> bool {
        let over = super::pointer().is_some_and(|(x, y)| self.rect.contains((x - self.screen.origin.0, y - self.screen.origin.1)));
        if over && let Err(e) = self.wheel.turn(notches) {
            tracing::warn!("snip scroll: {e}");
        }
        over
    }

    fn rest(&mut self, time: Duration) {
        std::thread::sleep(time);
    }

    fn now(&self) -> Duration {
        self.start.elapsed()
    }
}

/// Blocks until the end of the page, or until `halt`. `tall` hears how tall
/// the picture is so far. The pointer is put over the box, and stays there.
pub fn scroll(runner: &dyn Runner, screen: &Screen, rect: Rect, halt: &Halt, tall: impl FnMut(u32)) -> Result<(Frame, End), SnipError> {
    let failed = |e: String| SnipError::Run { program: "the wheel".into(), source: std::io::Error::other(e) };
    let mut wheel = Wheel::new(&screen.name).map_err(failed)?;
    // Some screens have the pointer in their picture. Here it is below every seam, see `append`,
    // and above most bars at the lower edge.
    wheel.go((rect.x + rect.w / 2, rect.y + rect.h * 3 / 4), screen.size).map_err(failed)?;
    let mut page = Live { runner, screen, rect, wheel, start: Instant::now() };
    // What lay over the screen while the box was picked goes first.
    page.rest(Duration::from_millis(150));
    follow(&mut page, halt, tall)
}

pub(super) fn follow(page: &mut dyn Page, halt: &Halt, mut tall: impl FnMut(u32)) -> Result<(Frame, End), SnipError> {
    let mut last = page.look()?;
    let mut all = last.clone();
    let most = (last.height as f32 * STRIDE).max(1.0);
    let (mut still, mut turns, mut notches) = (RESTED, 0, 1);
    // What the last turn moved, and what one notch did at most.
    let (mut went, mut notch, mut seen) = (0, 0.0_f32, page.now());
    let end = loop {
        if halt.asked() {
            break End::Done;
        }
        if all.height as usize >= TALLEST {
            break End::Tallest;
        }
        if still >= if turns > 0 { PATIENT } else { RESTED } {
            if turns == TURNS {
                break if all.height == last.height { End::Still } else { End::Done };
            }
            if went > 0 {
                notch = notch.max(went as f32 / notches as f32);
                notches = ((most / notch) as i32).clamp(1, 10);
            }
            if page.turn(notches) {
                (turns, went) = (turns + 1, 0);
            }
            still = 0;
        }
        page.rest(LOOK);
        // The monitor is gone: what there is by now is kept.
        let Ok(next) = page.look() else { break End::Lost };
        match shift(&last, &next, (notch * notches as f32) as usize) {
            Shift::None => {
                still += 1;
                seen = page.now();
            }
            Shift::Down(by) => {
                append(&mut all, &next, by);
                (last, still, turns, seen) = (next, 0, 0, page.now());
                went += by;
                tall(all.height);
            }
            // Halfway through a smooth scroll a page may be blurred.
            Shift::Unknown if page.now().saturating_sub(seen) < LOST => {}
            Shift::Unknown => break End::Lost,
        }
    };
    Ok((all, end))
}

/// `next` is `by` rows further down than what `all` ends with. The two are
/// joined in the middle of what they share: whatever stands still in the lower
/// half of the box (a bar, a button, the pointer) is replaced each time and
/// stays only where the picture ends.
fn append(all: &mut Frame, next: &Frame, by: usize) {
    let row = next.width as usize * 3;
    let high = next.height as usize;
    let seam = (high - by) / 2;
    let keep = all.height as usize - (high - seam - by);
    all.rgb.truncate(keep * row);
    all.rgb.extend_from_slice(&next.rgb[seam * row..]);
    all.height = (keep + high - seam) as u32;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Shift {
    None,
    /// By so many rows.
    Down(usize),
    Unknown,
}

/// So many columns are looked at.
const COLUMNS: usize = 160;
/// Two brightnesses this near are the same.
const NEAR: u8 = 14;
/// Below this part of the places something moves *in* the page.
const FEW: f32 = 0.004;
const SOME: f32 = 0.08;
/// This part of the places has to agree, and so much more than elsewhere.
const AGREE: f32 = 0.7;
const CLEAR: f32 = 0.05;

/// Brightness at every row of some columns, row by row.
fn samples(f: &Frame) -> (Vec<u8>, usize) {
    let (w, columns) = (f.width as usize, (f.width as usize).min(COLUMNS));
    let at: Vec<usize> = (0..columns).map(|c| (2 * c + 1) * w / (2 * columns) * 3).collect();
    let light = |p: &[u8]| ((p[0] as u32 * 2 + p[1] as u32 * 5 + p[2] as u32) / 8) as u8;
    (f.rgb.chunks_exact(w * 3).flat_map(|row| at.iter().map(move |&x| light(&row[x..x + 3]))).collect(), columns)
}

/// How far the page went between two looks. `expected` decides between places
/// that agree equally well.
pub(super) fn shift(before: &Frame, after: &Frame, expected: usize) -> Shift {
    if (before.width, before.height) != (after.width, after.height) || before.width == 0 {
        return Shift::Unknown;
    }
    if before.rgb == after.rgb {
        return Shift::None;
    }
    let ((a, n), (b, _)) = (samples(before), samples(after));
    let high = before.height as usize;
    // Only columns in which something changed: what stands still beside a page
    // would vote for no move at all.
    let mut changed = vec![0_usize; n];
    for (i, (a, b)) in a.iter().zip(&b).enumerate() {
        changed[i % n] += usize::from(a.abs_diff(*b) > NEAR);
    }
    let part = changed.iter().sum::<usize>() as f32 / a.len() as f32;
    if part < FEW {
        return Shift::None;
    }
    let moving: Vec<usize> = (0..n).filter(|&c| changed[c] > high / 100).collect();
    let pick = |all: &[u8]| -> Vec<u8> { all.chunks_exact(n).flat_map(|row| moving.iter().map(|&c| row[c])).collect() };
    let (a, b, n) = (pick(&a), pick(&b), moving.len());
    if n == 0 {
        return Shift::None;
    }
    // A flat ground agrees everywhere: only places with an edge above count.
    let edges = |all: &[u8]| -> Vec<u8> {
        let first = std::iter::repeat_n(0, n);
        first.chain(all.iter().zip(&all[n..]).map(|(up, here)| u8::from(up.abs_diff(*here) > NEAR))).collect()
    };
    let (ea, eb) = (edges(&a), edges(&b));
    // Bars that stand still above and below the page: they match nothing else.
    let same = |y: usize| a[y * n..(y + 1) * n].iter().zip(&b[y * n..]).all(|(a, b)| a.abs_diff(*b) <= NEAR);
    let top = (0..high).take_while(|&y| same(y)).count();
    let low = high - (top..high).rev().take_while(|&y| same(y)).count();
    // Rows that both still have, at least: with fewer a chance hit is too easy.
    let shared = ((low - top) / 8).max(8);
    // How much of it agrees when it went `by` rows, from every `step`th row.
    let score = |by: usize, step: usize| {
        let (mut of, mut same) = (0_u32, 0_u32);
        for y in (top..low - by).step_by(step) {
            let (up, down) = (y * n..(y + 1) * n, (y + by) * n..(y + by + 1) * n);
            for ((a, b), (ea, eb)) in a[down.clone()].iter().zip(&b[up.clone()]).zip(ea[down].iter().zip(&eb[up])) {
                let counts = ea | eb;
                of += u32::from(counts);
                same += u32::from(counts & u8::from(a.abs_diff(*b) <= NEAR));
            }
        }
        if of as usize * step >= 2 * shared.min(32) { same as f32 / of as f32 } else { 0.0 }
    };
    // Roughly first, then only what may be it.
    let places = (low - top).saturating_sub(shared);
    let mut scores: Vec<f32> = (0..places).map(|by| if by == 0 { 0.0 } else { score(by, 5) }).collect();
    let hopeful = scores.iter().copied().fold(0.0, f32::max) - 0.15;
    for (by, s) in scores.iter_mut().enumerate().skip(1) {
        *s = if *s >= hopeful { score(by, 1) } else { 0.0 };
    }
    let best = scores.iter().copied().fold(0.0, f32::max);
    if best < AGREE {
        return if part < SOME { Shift::None } else { Shift::Unknown };
    }
    let equal = scores.iter().enumerate().filter(|(_, s)| **s >= best - CLEAR * (best < 1.0) as u8 as f32);
    match expected {
        // The best of them, and the nearest one of equals.
        0 => equal.max_by(|a, b| a.1.total_cmp(b.1).then(b.0.cmp(&a.0))),
        _ if equal.clone().count() > 3 => equal.min_by_key(|(by, _)| by.abs_diff(expected)),
        _ => equal.max_by(|a, b| a.1.total_cmp(b.1).then(b.0.cmp(&a.0))),
    }
    .map_or(Shift::Unknown, |(by, _)| Shift::Down(by))
}

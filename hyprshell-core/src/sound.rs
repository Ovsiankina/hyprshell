//! What the computer plays, as a spectrum, and how the little screen on the
//! player's arm shows it (`docs/design/specs/cd.md`). `cava` listens to the
//! output, so everything that can be heard is in it. Music that Spotify plays on
//! a phone is not: then nothing is heard, and the screen has a flat line.

use crate::control::stand_in;
use crate::mark::Rng;
use crate::sysbus::Stop;
use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The bass first, each from 0 to 255.
pub const BANDS: usize = 96;
pub type Levels = [u8; BANDS];
pub const SILENT: Levels = [0; BANDS];

/// Cells of a bar.
pub const CELLS: usize = 6;

/// How many cells of a bar are green, from its foot, and how many with the
/// yellow ones. The rest is red: the louder the output is turned, the more.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Zones {
    green: usize,
    yellow: usize,
}

impl Zones {
    pub fn at(volume: f32) -> Self {
        let gone = (volume.clamp(0.0, 1.0) * (CELLS - 1) as f32).round() as usize;
        Self { green: CELLS - gone, yellow: (CELLS + 2 - gone).min(CELLS) }
    }

    /// 0 is green, 1 yellow, 2 red.
    pub fn of(self, cell: usize) -> usize {
        usize::from(cell >= self.green) + usize::from(cell >= self.yellow)
    }
}

/// Where nobody knows the volume, as on the lock.
impl Default for Zones {
    fn default() -> Self {
        Self::at(0.6)
    }
}

/// Read at every frame of the paint: a message for each would be a second timer.
static LEVELS: Mutex<Levels> = Mutex::new(SILENT);

fn heard() -> MutexGuard<'static, Levels> {
    LEVELS.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn levels() -> Levels {
    *heard()
}

struct Ended(Child);

impl Drop for Ended {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
        *heard() = SILENT;
    }
}

/// Listens so many times a second until what this returns is dropped.
// shortcut: when cava ends, the line is flat until the next pause or start of
// the music; start it again here if that is ever seen.
pub fn listen(fps: u32) -> std::io::Result<Stop> {
    let program = stand_in("cava").ok_or_else(|| std::io::Error::other("no stand-in for cava"))?;
    let mut child = Command::new(program).args(["-p", "/dev/stdin"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
    let config = format!(
        "[general]\nbars={BANDS}\nframerate={fps}\n[input]\nmethod=pipewire\nsource=auto\n[output]\nmethod=raw\nraw_target=/dev/stdout\ndata_format=binary\nbit_format=8bit\nchannels=mono\n"
    );
    let (mut stdin, mut out) = (child.stdin.take().expect("stdin is piped"), child.stdout.take().expect("stdout is piped"));
    let end = Ended(child);
    stdin.write_all(config.as_bytes())?;
    drop(stdin);
    std::thread::Builder::new().name("sound".into()).spawn(move || {
        let mut frame = SILENT;
        while out.read_exact(&mut frame).is_ok() {
            *heard() = frame;
        }
        *heard() = SILENT;
    })?;
    Ok(Stop::new(move || drop(end)))
}

/// How many cells of each of `bars` are lit. A bar that stands for several
/// bands has the loudest.
pub fn cells(levels: &Levels, bars: usize) -> Vec<usize> {
    let lit = |i: usize| {
        let from = i * BANDS / bars;
        let to = ((i + 1) * BANDS / bars).max(from + 1);
        let loud = levels[from..to].iter().copied().max().unwrap_or(0);
        (f32::from(loud) / 255.0 * CELLS as f32).round() as usize
    };
    (0..bars).map(lit).collect()
}

/// The screen fails for a moment: blocks of its cells are somewhere else or in
/// one color, and all of it is a little darker.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Glitch {
    pub blocks: [Block; 6],
    /// Of the light that is left.
    pub light: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Block {
    /// Where it begins, in parts of the screen, and how many bars it is long.
    pub at: f32,
    pub bars: usize,
    /// Its lowest cell and how many it is high.
    pub cell: usize,
    pub cells: usize,
    /// It shows what is so many bars further on.
    pub slip: isize,
    pub ink: Ink,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ink {
    Own,
    Red,
    Cyan,
}

/// Seconds that have one glitch at most, how many of them have one, the
/// longest, and how long one picture of it stays.
const SPAN: f64 = 12.0;
const OFTEN: f32 = 0.7;
const LONGEST: f32 = 0.4;
const HELD: f64 = 0.08;

/// The glitch at this time of the screen, the same for the same time.
pub fn glitch(clock: f64) -> Option<Glitch> {
    let (span, into) = ((clock / SPAN) as u64, clock % SPAN);
    let mut of = Rng::new(0x5C12_EE17, span);
    let (there, start, long) = (of.next() < OFTEN, of.next() * (SPAN as f32 - LONGEST), 0.15 + of.next() * (LONGEST - 0.15));
    let since = into - f64::from(start);
    if !there || since < 0.0 || since >= f64::from(long) {
        return None;
    }
    let mut now = Rng::new(span, (since / HELD) as u64);
    let mut upto = |n: usize| (now.next() * n as f32) as usize;
    let blocks = std::array::from_fn(|i| {
        let cell = upto(CELLS);
        let slip = 2 + upto(5) as isize;
        Block {
            at: upto(100) as f32 / 100.0,
            bars: 2 + upto(7),
            cell,
            cells: 1 + upto((CELLS - cell).min(3)),
            slip: if upto(2) == 0 { -slip } else { slip },
            ink: [Ink::Own, Ink::Own, Ink::Red, Ink::Own, Ink::Cyan, Ink::Own][i],
        }
    });
    Some(Glitch { blocks, light: 0.7 + now.next() * 0.3 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bar_has_the_loudest_of_its_bands_and_silence_lights_nothing() {
        let mut levels = SILENT;
        (levels[0], levels[5], levels[BANDS - 1]) = (128, 255, 255);
        assert_eq!(cells(&levels, 8), [CELLS, 0, 0, 0, 0, 0, 0, CELLS]);
        assert_eq!(cells(&levels, BANDS)[..6], [3, 0, 0, 0, 0, CELLS]);
        let wide = cells(&levels, 200);
        assert_eq!((wide.len(), wide[0], wide[199]), (200, 3, CELLS), "more bars than bands");
        assert!(cells(&SILENT, 17).iter().all(|lit| *lit == 0));
    }

    #[test]
    fn red_begins_lower_the_louder_it_is() {
        let counts = |volume| {
            let zones = Zones::at(volume);
            let of = |zone| (0..CELLS).filter(|cell| zones.of(*cell) == zone).count();
            [of(0), of(1), of(2)]
        };
        assert_eq!([0.0, 0.2, 0.4, 0.6, 0.8, 1.0, 1.5].map(counts), [[6, 0, 0], [5, 1, 0], [4, 2, 0], [3, 2, 1], [2, 2, 2], [1, 2, 3], [1, 2, 3]]);
        assert_eq!(Zones::default(), Zones::at(0.6), "where nobody knows the volume");
    }

    #[test]
    fn glitches_are_short_and_now_and_then() {
        let frames: Vec<bool> = (0..24 * 600).map(|i| glitch(f64::from(i) / 24.0).is_some()).collect();
        let on = frames.iter().filter(|on| **on).count() as f32 / frames.len() as f32;
        assert!((0.005..0.03).contains(&on), "{on}");
        let longest = frames.split(|on| !on).map(<[bool]>::len).max().unwrap();
        assert!(longest <= (LONGEST * 24.0) as usize + 2, "{longest}");
        let some = (0..14400).find_map(|i| glitch(f64::from(i) / 24.0)).unwrap();
        assert!(some.blocks.iter().all(|b| b.cells > 0 && b.cell + b.cells <= CELLS));
    }
}

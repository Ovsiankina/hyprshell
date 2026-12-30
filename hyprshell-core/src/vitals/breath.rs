//! The battery's cell breathes: its fill goes to green and back while it
//! charges, to red and back while it is low. No other vital does.

use super::trace::STEP_MS;
use crate::color::Rgba;
use crate::theme::Palette;
use std::f64::consts::TAU;

/// One breath, in steps of the heartbeats' timer: it costs no frame of its own.
const STEPS: u32 = (4000 / STEP_MS) as u32;
/// What the number keeps on the full color.
const RATIO: f64 = 4.6;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Charges,
    Low,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Breath {
    tone: Option<Tone>,
    at: u32,
}

impl Breath {
    /// Another tone, or none, turns it around from where it is: it never jumps.
    pub fn step(&mut self, wants: Option<Tone>) {
        if self.at == 0 {
            self.tone = wants;
        } else if wants != self.tone && self.at < STEPS / 2 {
            self.at = STEPS - self.at;
        }
        if self.tone.is_some() {
            self.at = (self.at + 1) % STEPS;
        }
    }

    fn depth(&self) -> f64 {
        (1.0 - (TAU * f64::from(self.at) / f64::from(STEPS)).cos()) / 2.0
    }

    /// The fill of the cell now. `None` at rest.
    pub fn fill(&self, p: &Palette) -> Option<Rgba> {
        let color = match self.tone? {
            Tone::Charges => p.vitals[0],
            Tone::Low => p.red,
        };
        Some(p.ground.mix(color.readable(&[p.ink], RATIO), self.depth()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{DAY, NIGHT};

    /// How far the cell is from its ground, 0 to 1, a step at a time.
    fn depths(b: &mut Breath, wants: Option<Tone>, steps: u32) -> Vec<f64> {
        (0..steps).map(|_| { b.step(wants); b.depth() }).collect()
    }

    #[test]
    fn it_goes_to_the_color_and_back_without_a_jump() {
        let mut b = Breath::default();
        let depths = depths(&mut b, Some(Tone::Charges), 2 * STEPS);
        assert_eq!(depths.iter().filter(|d| **d > 0.999).count(), 2, "two breaths");
        assert!(depths[STEPS as usize - 1] < 0.001);
        assert!(depths.windows(2).all(|d| (d[1] - d[0]).abs() < 0.06), "{depths:?}");
    }

    #[test]
    fn another_tone_waits_until_it_breathed_out_from_where_it_is() {
        let mut b = Breath::default();
        let last = *depths(&mut b, Some(Tone::Low), STEPS / 4).last().unwrap();
        b.step(Some(Tone::Charges));
        assert!(b.depth() < last && last - b.depth() < 0.06 && b.tone == Some(Tone::Low));
        depths(&mut b, Some(Tone::Charges), STEPS / 4 + 1);
        assert_eq!(b.tone, Some(Tone::Charges));
        // Unplugged: out, and then it rests.
        depths(&mut b, None, STEPS);
        assert_eq!((b, b.fill(&DAY)), (Breath::default(), None));
    }

    #[test]
    fn the_number_reads_on_every_color_of_a_breath() {
        for p in [DAY, NIGHT] {
            for tone in [Tone::Charges, Tone::Low] {
                let mut b = Breath::default();
                let mut fills = Vec::new();
                for _ in 0..STEPS - 1 {
                    b.step(Some(tone));
                    fills.push(b.fill(&p).unwrap());
                }
                assert!(fills.iter().all(|f| p.ink.contrast(*f) >= 4.5), "{tone:?}");
                let full = fills[STEPS as usize / 2 - 1];
                assert!(if tone == Tone::Charges { full.g > full.r } else { full.r > full.g }, "{tone:?} {}", full.hex());
            }
        }
    }
}

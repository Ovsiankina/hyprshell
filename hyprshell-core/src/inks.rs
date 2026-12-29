//! The inks of a picture: four for the paint and one for the accent, found in
//! its hues. The rules are the design's (`specs/wallpaper-menu.md`).

use crate::color::{Hsl, Rgba};
use image::{RgbaImage, imageops};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Inks {
    pub swirl: [Rgba; 4],
    pub accent: Rgba,
}

/// The pixels of one hue: their weighted means, and how much they weigh.
#[derive(Clone, Copy, Default)]
struct Bin {
    weight: f64,
    hue: f64,
    s: f64,
    l: f64,
}

const BINS: usize = 15;

/// Two hues in degrees, how far apart.
fn far(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(360.0);
    d.min(360.0 - d)
}

fn bins(small: &RgbaImage) -> Vec<Bin> {
    let mut sums = [[0.0; 5]; BINS];
    for p in small.pixels() {
        let c = Rgba::from_rgba8(p[0], p[1], p[2], 255).hsl();
        // The small share keeps the hue of a picture with no strength at all.
        let w = c.s * (1.0 - (2.0 * c.l - 1.0).abs()) + 0.002;
        let (sin, cos) = c.h.to_radians().sin_cos();
        let bin = &mut sums[(c.h * BINS as f64 / 360.0).round() as usize % BINS];
        for (sum, part) in bin.iter_mut().zip([1.0, cos, sin, c.s, c.l]) {
            *sum += part * w;
        }
    }
    let mut all: Vec<Bin> = sums
        .iter()
        .filter(|[w, ..]| *w > 0.0)
        .map(|[w, x, y, s, l]| Bin { weight: *w, hue: y.atan2(*x).to_degrees().rem_euclid(360.0), s: s / w, l: l / w })
        .collect();
    all.sort_by(|a, b| b.weight.total_cmp(&a.weight));
    all
}

/// The first is what covers most, the second the strongest far from it, the
/// third the loudest light one far from both, the fourth its palest.
pub fn of(picture: &RgbaImage) -> Inks {
    // A few points of it, not its mean: lit windows stay lit in a dark city.
    let (w, h) = (picture.width() as f32, picture.height() as f32);
    let at = |i: u32, of: f32, long: f32| ((i as f32 + 0.5) * long / of - 0.5).clamp(0.0, long - 1.0);
    let small = RgbaImage::from_fn(64, 36, |x, y| imageops::interpolate_bilinear(picture, at(x, 64.0, w), at(y, 36.0, h)).unwrap_or(image::Rgba([0; 4])));
    let all = bins(&small);
    let first = all.first().copied().unwrap_or_default();
    // A picture in one hue gets neighbours.
    let near = |hue: f64, s: f64| Bin { hue: hue + 40.0, s, ..first };
    let most = |of: &mut dyn Iterator<Item = &Bin>, worth: &dyn Fn(&Bin) -> f64| of.max_by(|a, b| worth(a).total_cmp(&worth(b))).copied();
    let second = most(&mut all.iter().skip(1), &|b| b.weight * far(b.hue, first.hue));
    let second = second.filter(|b| far(b.hue, first.hue) >= 22.0).unwrap_or(near(first.hue, first.s));
    let apart = |b: &&Bin| far(b.hue, first.hue) > 18.0 && far(b.hue, second.hue) > 18.0;
    // Yellow is the loudest at the same lightness.
    let loud = |b: &Bin| b.weight * b.l * if b.hue > 25.0 && b.hue < 70.0 { 1.6 } else { 1.0 };
    let third = most(&mut all.iter().skip(1).filter(apart), &loud).unwrap_or(near(second.hue, 0.9));
    let strong = |s: f64| (s * 1.15).clamp(0.45, 0.92);
    let ink = |h: f64, s: f64, l: f64| Hsl { h, s, l }.rgba();
    Inks {
        swirl: [
            ink(first.hue, strong(first.s), 0.37),
            ink(second.hue, strong(second.s), 0.47),
            ink(third.hue, strong(third.s).max(0.8), 0.62),
            ink(third.hue, 0.5, 0.9),
        ],
        accent: ink(first.hue, strong(first.s), 0.42),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Upright stripes, each as wide as its share.
    fn stripes(parts: &[(u32, Hsl)]) -> RgbaImage {
        let width: u32 = parts.iter().map(|p| p.0).sum();
        RgbaImage::from_fn(width * 64, 36, |x, _| {
            let mut left = x / 64;
            let (_, c) = parts.iter().find(|(n, _)| left < *n || { left -= n; false }).unwrap();
            let [r, g, b, _] = c.rgba().to_array().map(|v| (v * 255.0).round() as u8);
            image::Rgba([r, g, b, 255])
        })
    }

    fn hues(i: &Inks) -> [i32; 4] {
        i.swirl.map(|c| c.hsl().h.round() as i32)
    }

    const fn c(h: f64, s: f64, l: f64) -> Hsl {
        Hsl { h, s, l }
    }

    #[test]
    fn most_of_it_then_the_furthest_then_the_loudest_light_one() {
        let i = of(&stripes(&[(4, c(230.0, 0.6, 0.4)), (2, c(40.0, 0.7, 0.5)), (2, c(190.0, 0.7, 0.6))]));
        assert_eq!(hues(&i), [230, 40, 190, 190]);
        let l = i.swirl.map(|c| (c.hsl().l * 100.0).round() as i32);
        assert_eq!((l, (i.accent.hsl().l * 100.0).round() as i32), ([37, 47, 62, 90], 42));
        assert!((i.swirl[0].hsl().s - 0.69).abs() < 0.02, "15 in a hundred stronger");
        // At the same weight and lightness yellow is the louder one.
        let i = of(&stripes(&[(6, c(230.0, 0.7, 0.5)), (4, c(120.0, 0.7, 0.5)), (2, c(320.0, 0.7, 0.5)), (2, c(48.0, 0.7, 0.5))]));
        assert_eq!(hues(&i)[1..3], [120, 48]);
    }

    #[test]
    fn a_picture_in_one_hue_gets_neighbours_and_a_grey_one_colors() {
        let i = of(&stripes(&[(1, c(100.0, 0.5, 0.4))]));
        assert_eq!(hues(&i), [100, 140, 180, 180]);
        for picture in [stripes(&[(1, c(0.0, 0.0, 0.5))]), stripes(&[(1, c(0.0, 0.0, 0.0))]), RgbaImage::new(1, 1)] {
            let i = of(&picture);
            assert!(i.swirl.iter().all(|c| c.hsl().s > 0.4), "{i:?}");
        }
    }
}

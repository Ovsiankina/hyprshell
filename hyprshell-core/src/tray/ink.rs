//! An icon of another program in one ink: only how much of it covers each
//! pixel. A symbolic icon is its own alpha, a colored one its lightness. One
//! that leaves a blob has none, and its program's first letter stands in.

use super::{Icon, Pixels, menu::png};
use resvg::{tiny_skia, usvg};
use std::sync::Arc;

/// Twice the 16px an icon has on the bar.
pub const SIDE: usize = 32;
/// Pixels that differ less than this in lightness are of one color.
const FLAT: f32 = 0.25;
/// More of its own box than this, and nothing is left to know it by: a full
/// disc covers 0.785.
const BLOB: f32 = 0.75;

/// `SIDE * SIDE` alphas.
#[derive(Clone, PartialEq, Eq)]
pub struct Mask(pub Arc<[u8]>);

impl std::fmt::Debug for Mask {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a mask")
    }
}

/// Reads the icon's file when it has one: not on the loop.
pub fn of(icon: &Icon) -> Option<Mask> {
    match icon {
        Icon::Pixels(pixels) => shape(pixels),
        Icon::File(path) => {
            let bytes = std::fs::read(path).ok()?;
            shape(&if path.extension().is_some_and(|e| e == "svg") { drawn(&bytes)? } else { png(&bytes)? })
        }
    }
}

fn drawn(svg: &[u8]) -> Option<Pixels> {
    let tree = usvg::Tree::from_data(svg, &usvg::Options::default()).ok()?;
    let mut map = tiny_skia::Pixmap::new(SIDE as u32, SIDE as u32)?;
    let (w, h, side) = (tree.size().width(), tree.size().height(), SIDE as f32);
    let by = side / w.max(h);
    let place = tiny_skia::Transform::from_scale(by, by).post_translate((side - w * by) / 2.0, (side - h * by) / 2.0);
    resvg::render(&tree, place, &mut map.as_mut());
    let rgba = map.pixels().iter().map(|p| p.demultiply()).flat_map(|c| [c.red(), c.green(), c.blue(), c.alpha()]).collect();
    Some(Pixels { width: SIDE as u32, height: SIDE as u32, rgba })
}

fn shape(pixels: &Pixels) -> Option<Mask> {
    let dots = shrunk(pixels);
    let solid = || dots.iter().filter(|(alpha, _)| *alpha > 0.5).map(|(_, light)| *light);
    let (least, most) = (solid().fold(1.0, f32::min), solid().fold(0.0, f32::max));
    let flat = most - least < FLAT;
    let ink: Vec<f32> = dots.iter().map(|(alpha, light)| if flat { *alpha } else { (alpha * light / most).min(1.0) }).collect();

    // The box around what is left, and how much of it is covered.
    let seen = || ink.iter().enumerate().filter(|(_, v)| **v > 0.1).map(|(i, _)| (i % SIDE, i / SIDE));
    let span = |at: fn((usize, usize)) -> usize| Some(seen().map(at).max()? + 1 - seen().map(at).min()?);
    let (w, h) = (span(|p| p.0)?, span(|p| p.1)?);
    // A slim one is a mark, however full: an exclamation mark, a bar.
    let slim = w.min(h) * 2 < w.max(h);
    (slim || ink.iter().sum::<f32>() / (w * h) as f32 <= BLOB).then(|| Mask(ink.iter().map(|v| (v * 255.0).round() as u8).collect()))
}

/// Alpha and lightness of the picture, as large as it fits into the square.
fn shrunk(p: &Pixels) -> Vec<(f32, f32)> {
    let (w, h) = (p.width as f32, p.height as f32);
    let by = w.max(h) / SIDE as f32;
    let (left, top) = ((SIDE as f32 - w / by) / 2.0, (SIDE as f32 - h / by) / 2.0);
    // The pixels under one dot along one side; one at least.
    let under = |at: usize, off: f32, len: u32| {
        let middle = (at as f32 + 0.5 - off) * by;
        if middle < 0.0 || middle >= len as f32 {
            return 0..0;
        }
        let from = ((at as f32 - off) * by + 0.001).max(0.0) as u32;
        from..(from + (by.round() as u32).max(1)).min(len)
    };
    let dot = |i: usize| {
        let (mut alpha, mut light, mut count) = (0.0, 0.0, 0.0);
        for y in under(i / SIDE, top, p.height) {
            for x in under(i % SIDE, left, p.width) {
                let at = (y * p.width + x) as usize * 4;
                let Some(&[r, g, b, a]) = p.rgba.get(at..at + 4) else { continue };
                let a = f32::from(a) / 255.0;
                alpha += a;
                light += a * (0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b)) / 255.0;
                count += 1.0;
            }
        }
        if alpha > 0.0 { (alpha / count, light / alpha) } else { (0.0, 0.0) }
    };
    (0..SIDE * SIDE).map(dot).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: [u8; 4] = [255; 4];
    const BLUE: [u8; 4] = [40, 60, 200, 255];
    const NONE: [u8; 4] = [0; 4];

    fn picture(side: u32, at: impl Fn(f32, f32) -> [u8; 4]) -> Pixels {
        let half = side as f32 / 2.0;
        let rgba = (0..side * side).flat_map(|i| at((i % side) as f32 + 0.5 - half, (i / side) as f32 + 0.5 - half)).collect();
        Pixels { width: side, height: side, rgba }
    }

    fn at(mask: &Mask, x: usize, y: usize) -> u8 {
        mask.0[y * SIDE + x]
    }

    #[test]
    fn a_symbolic_icon_is_its_alpha_whatever_its_color() {
        for ink in [WHITE, BLUE, [0, 0, 0, 255]] {
            let mask = shape(&picture(64, |x, y| if x.hypot(y) < 30.0 && x.hypot(y) > 20.0 { ink } else { NONE })).unwrap();
            assert_eq!(mask.0.len(), SIDE * SIDE);
            assert_eq!((at(&mask, 16, 16), at(&mask, 16, 3), at(&mask, 0, 0)), (0, 255, 0));
        }
    }

    #[test]
    fn a_colored_icon_is_its_lightness() {
        let mask = shape(&picture(64, |x, y| if x.abs() < 10.0 && y.abs() < 20.0 { WHITE } else if x.hypot(y) < 30.0 { BLUE } else { NONE })).unwrap();
        assert_eq!((at(&mask, 16, 16), at(&mask, 0, 0)), (255, 0));
        assert!((40..110).contains(&at(&mask, 25, 16)), "{}", at(&mask, 25, 16));
    }

    #[test]
    fn a_blob_is_no_icon() {
        assert_eq!(shape(&picture(22, |_, _| BLUE)), None, "a square");
        assert_eq!(shape(&picture(64, |x, y| if x.hypot(y) < 30.0 { BLUE } else { NONE })), None, "a disc");
        assert_eq!(shape(&picture(22, |_, _| NONE)), None, "nothing");
        assert!(shape(&picture(64, |x, y| if x.abs() < 4.0 && y.abs() < 26.0 && (y < 10.0 || y > 16.0) { WHITE } else { NONE })).is_some(), "an exclamation mark");
    }

    #[test]
    fn a_small_or_long_picture_keeps_its_shape() {
        let small = shape(&picture(16, |x, y| if x.abs() < 1.0 || y.abs() < 1.0 { WHITE } else { NONE })).unwrap();
        assert_eq!((at(&small, 15, 2), at(&small, 13, 2), at(&small, 2, 15)), (255, 0, 255));
        // Twice as wide as high: it lies in the middle.
        let bar = |i: u32| if i % 40 < 4 || i / 40 < 2 { WHITE } else { NONE };
        let long = shape(&Pixels { width: 40, height: 20, rgba: (0..800).flat_map(bar).collect() }).unwrap();
        assert_eq!((at(&long, 16, 3), at(&long, 16, 8), at(&long, 1, 20), at(&long, 1, 28)), (0, 255, 255, 0));
    }

    #[test]
    fn a_file_is_read_by_its_kind() {
        let dir = std::env::temp_dir().join(format!("hyprshell-tray-ink-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("plus.svg");
        std::fs::write(&file, r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M7 1h2v14h-2zM1 7h14v2h-14z" fill="#123456"/></svg>"##).unwrap();
        let mask = of(&Icon::File(file)).unwrap();
        assert_eq!((at(&mask, 16, 4), at(&mask, 4, 4)), (255, 0));
        assert_eq!(of(&Icon::File(dir.join("none.png"))), None);
        let bad = dir.join("bad.svg");
        std::fs::write(&bad, "no picture").unwrap();
        assert_eq!(of(&Icon::File(bad)), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

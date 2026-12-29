//! The wallpapers made of slate's parts in other places: `shelf`, `rails`,
//! `pair` and `corner` (`docs/design/specs/wallpapers.md`). Sheets with windows
//! onto one paint, the date, the ghost clock and a dot field.
//!
//! Every number is a pixel of a 1920 x 1080 screen. On another one they grow
//! with its width, see [`Sheets::place`].

use crate::cd::{Exit, Spot};
use crate::dots::FIELD;
use crate::living::{Drawn, Field};
use std::sync::{Arc, LazyLock};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Sheets {
    Shelf,
    Rails,
    Pair,
    Corner,
}

/// The edge of the screen a part comes from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edge {
    Top,
    Right,
    Bottom,
    Left,
}

/// x, y, width and height.
pub type Box4 = [f32; 4];

/// A sheet, or a window onto the paint.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Part {
    pub at: Box4,
    /// Round corners: top left, top right, bottom right, bottom left.
    pub round: [bool; 4],
    pub from: Edge,
}

/// How far the workspace's number is from the right and from the top.
pub const WORKSPACE: [f32; 2] = [48.0, 60.0];

#[derive(PartialEq, Debug)]
pub struct Design {
    pub about: &'static str,
    pub sheets: &'static [Part],
    pub paint: [Part; 2],
    /// The right edge of the date, and the middle of its two lines.
    pub date: [f32; 2],
    /// The top left corners of the ghost clock and of the dot field.
    pub clock: [f32; 2],
    pub dots: [f32; 2],
    /// As in [`crate::dots`].
    pub rows: &'static [&'static str],
    /// In parts of the screen.
    pub eye: [f32; 2],
    pub seed: f32,
    /// The angle between two sheets, filled but for an ellipse around its
    /// bottom left corner.
    pub inner: Option<Box4>,
    /// The middle of what a narrow slat of the wallpaper menu shows.
    pub slat: f32,
    /// The player that parts the second window, see [`crate::cd`].
    pub cd: Spot,
}

const NONE: [bool; 4] = [false; 4];
const TOP: [bool; 4] = [true, true, false, false];
const RIGHT: [bool; 4] = [false, true, true, false];
const BOTTOM: [bool; 4] = [false, false, true, true];
const LEFT: [bool; 4] = [true, false, false, true];
const TOP_LEFT: [bool; 4] = [true, false, false, false];
const TOP_RIGHT: [bool; 4] = [false, true, false, false];
const BOTTOM_RIGHT: [bool; 4] = [false, false, true, false];
const BOTTOM_LEFT: [bool; 4] = [false, false, false, true];

const fn part(at: Box4, round: [bool; 4], from: Edge) -> Part {
    Part { at, round, from }
}

static SHELF: Design = Design {
    about: "the slate lying down",
    sheets: &[part([0.0, 588.0, 1920.0, 284.0], NONE, Edge::Left)],
    paint: [part([0.0, 600.0, 268.0, 260.0], RIGHT, Edge::Left), part([600.0, 600.0, 1320.0, 260.0], LEFT, Edge::Right)],
    date: [576.0, 730.0],
    clock: [1612.0, 516.0],
    dots: [640.0, 196.0],
    rows: &[r"o..o.....\..o", r"...../o....\..o", r"o.\.o..o.o..o", r"...oo.../....\..o", r".o...../o..\...o", r"..........o..o"],
    eye: [0.6, 0.7],
    seed: 52.0,
    inner: None,
    slat: 760.0,
    cd: Spot { middle: [1330.0, 730.0], exit: Exit::Right },
};

static RAILS: Design = Design {
    about: "a wide slate between two rails",
    sheets: &[
        part([1200.0, 0.0, 520.0, 1080.0], NONE, Edge::Top),
        part([1180.0, 38.0, 21.0, 1042.0], TOP_LEFT, Edge::Bottom),
        part([1719.0, 0.0, 21.0, 850.0], BOTTOM_RIGHT, Edge::Top),
    ],
    paint: [part([1200.0, 0.0, 520.0, 120.0], BOTTOM, Edge::Top), part([1200.0, 212.0, 520.0, 868.0], TOP, Edge::Bottom)],
    date: [1716.0, 166.0],
    clock: [858.0, 60.0],
    dots: [590.0, 420.0],
    rows: &[r"o../o.o./....", r"o.o..\oo.....", r".....\o\o....", r"....o...\./.o", r".......o.o...", r"........o../.", r"..........o.."],
    eye: [0.74, 0.5],
    seed: 31.0,
    inner: None,
    slat: 1460.0,
    cd: Spot { middle: [1460.0, 850.0], exit: Exit::Right },
};

static PAIR: Design = Design {
    about: "one hangs, one stands",
    sheets: &[part([640.0, 0.0, 320.0, 716.0], BOTTOM_LEFT, Edge::Top), part([960.0, 340.0, 320.0, 740.0], TOP_RIGHT, Edge::Bottom)],
    paint: [part([652.0, 0.0, 296.0, 612.0], BOTTOM, Edge::Top), part([972.0, 352.0, 296.0, 728.0], TOP, Edge::Bottom)],
    date: [936.0, 664.0],
    clock: [972.0, 268.0],
    dots: [1330.0, 440.0],
    rows: &FIELD,
    eye: [0.5, 0.45],
    seed: 77.0,
    inner: None,
    slat: 960.0,
    cd: Spot { middle: [1120.0, 850.0], exit: Exit::Floor },
};

static CORNER: Design = Design {
    about: "the frame of a menu, screen size",
    sheets: &[part([180.0, 0.0, 1740.0, 152.0], BOTTOM_LEFT, Edge::Top), part([1540.0, 150.0, 380.0, 930.0], NONE, Edge::Bottom)],
    paint: [part([192.0, 0.0, 1728.0, 140.0], BOTTOM_LEFT, Edge::Top), part([1552.0, 244.0, 368.0, 836.0], TOP_LEFT, Edge::Bottom)],
    date: [1896.0, 192.0],
    clock: [192.0, 176.0],
    dots: [900.0, 420.0],
    rows: &FIELD,
    eye: [0.64, 0.36],
    seed: 63.0,
    inner: Some([1510.0, 151.0, 31.0, 20.0]),
    slat: 1640.0,
    cd: Spot { middle: [1736.0, 850.0], exit: Exit::Right },
};

/// The fields where nothing moves, in the order of [`Sheets::ALL`].
static STILL: LazyLock<[Arc<Drawn>; 4]> = LazyLock::new(|| Sheets::ALL.map(|sheets| Field::new(sheets.design().rows, 0).drawn()));

impl Sheets {
    pub const ALL: [Sheets; 4] = [Sheets::Shelf, Sheets::Rails, Sheets::Pair, Sheets::Corner];

    pub const fn key(self) -> &'static str {
        match self {
            Sheets::Shelf => "shelf",
            Sheets::Rails => "rails",
            Sheets::Pair => "pair",
            Sheets::Corner => "corner",
        }
    }

    pub fn design(self) -> &'static Design {
        match self {
            Sheets::Shelf => &SHELF,
            Sheets::Rails => &RAILS,
            Sheets::Pair => &PAIR,
            Sheets::Corner => &CORNER,
        }
    }

    pub fn still(self) -> Arc<Drawn> {
        STILL[self as usize].clone()
    }

    /// How large a pixel of the design is on this screen. The band of shelf
    /// lies: on a wide screen it grows with the height, or it would leave it.
    pub fn scale(self, (width, height): (f32, f32)) -> f32 {
        match self {
            Sheets::Shelf => (width / 1920.0).min(height / 1080.0),
            _ => width / 1920.0,
        }
    }

    /// Where a box of the design is on this screen, its edges on whole pixels.
    /// What ends at the floor or at the right edge of the design ends there on
    /// any screen.
    pub fn place(self, [x, y, w, h]: Box4, (width, height): (f32, f32)) -> Box4 {
        let at = |v: f32| (v * self.scale((width, height))).round();
        let bottom = if y + h == 1080.0 { height } else { at(y + h) };
        let right = if x + w == 1920.0 { width } else { at(x + w) };
        [at(x), at(y), right - at(x), (bottom - at(y)).max(0.0)]
    }

    /// The top left corner of the ghost clock, as far from the right edge as in
    /// the design.
    pub fn clock(self, size: (f32, f32)) -> [f32; 2] {
        let ([x, y], k) = (self.design().clock, self.scale(size));
        [size.0 - (1920.0 - x) * k, y * k]
    }

    /// The top right corner of the workspace's number: as far in the ground's
    /// top right corner everywhere. That of corner is under its band (David).
    pub fn workspace(self, size: (f32, f32)) -> [f32; 2] {
        let ([right, top], k) = (if self == Sheets::Corner { [1540.0, 152.0] } else { [1920.0, 0.0] }, self.scale(size));
        [size.0 - (1920.0 - right + WORKSPACE[0]) * k, (top + WORKSPACE[1]) * k]
    }
}

impl Edge {
    /// How far a sheet of this size is from its place, `away` from 1 to 0.
    pub fn slide(self, away: f32, w: f32, h: f32) -> [f32; 2] {
        match self {
            Edge::Top => [0.0, -away * h],
            Edge::Right => [away * w, 0.0],
            Edge::Bottom => [0.0, away * h],
            Edge::Left => [-away * w, 0.0],
        }
    }

    /// What is still covered of a window that is uncovered from this edge:
    /// from its top, right, bottom and left.
    pub fn cover(self, away: f32, w: f32, h: f32) -> [f32; 4] {
        match self {
            Edge::Top => [0.0, 0.0, away * h, 0.0],
            Edge::Right => [0.0, 0.0, 0.0, away * w],
            Edge::Bottom => [away * h, 0.0, 0.0, 0.0],
            Edge::Left => [0.0, away * w, 0.0, 0.0],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn numbers<const N: usize>(v: &Value, keys: [&str; N]) -> [f32; N] {
        keys.map(|k| v[k].as_f64().unwrap() as f32)
    }

    fn boxed(v: &Value) -> Box4 {
        numbers(v, ["x", "y", "w", "h"])
    }

    fn pair(v: &Value) -> [f32; 2] {
        [0, 1].map(|i| v[i].as_f64().unwrap() as f32)
    }

    fn parts(v: &Value) -> Vec<Part> {
        let edge = |v: &Value| match v.as_str().unwrap() {
            "top" => Edge::Top,
            "right" => Edge::Right,
            "bottom" => Edge::Bottom,
            "left" => Edge::Left,
            other => panic!("{other}"),
        };
        let corners = ["top_left", "top_right", "bottom_right", "bottom_left"];
        v.as_array().unwrap().iter().map(|p| Part { at: boxed(p), round: corners.map(|c| p["round"][c].as_bool().unwrap()), from: edge(&p["from"]) }).collect()
    }

    #[test]
    fn every_number_is_the_designs() {
        let all: Value = serde_json::from_str(include_str!("../../docs/design/tokens/wallpapers.json")).unwrap();
        for sheets in Sheets::ALL {
            let (d, v) = (sheets.design(), &all["wallpapers"][sheets.key()]);
            assert_eq!(d.sheets, parts(&v["sheets"]), "{sheets:?}");
            assert_eq!(d.paint[..], parts(&v["paint"]), "{sheets:?}");
            assert_eq!([d.date, d.clock, d.dots, d.eye], [numbers(&v["date"], ["right", "middle"]), pair(&v["clock"]), pair(&v["dots"]["at"]), pair(&v["eye"])], "{sheets:?}");
            let rows: Vec<_> = v["dots"]["rows"].as_array().unwrap().iter().map(|r| r.as_str().unwrap()).collect();
            assert_eq!((d.rows, d.seed, d.about), (&rows[..], v["seed"].as_f64().unwrap() as f32, v["about"].as_str().unwrap()));
            assert_eq!(d.inner, v.get("inner_corner").map(boxed));
            for p in d.sheets.iter().chain(&d.paint) {
                assert_eq!(sheets.place(p.at, (1920.0, 1080.0)), p.at);
            }
            assert_eq!(sheets.clock((1920.0, 1080.0)), d.clock);
            assert!(sheets.still().dots.len() < crate::living::ROOM);
        }
    }

    #[test]
    fn it_grows_with_the_width_and_what_stands_reaches_the_floor() {
        // 2560 x 1600: a third larger, and 160 taller than that.
        let to = (2560.0, 1600.0);
        assert_eq!(Sheets::Corner.place(CORNER.paint[1].at, to), [2069.0, 325.0, 491.0, 1275.0]);
        assert_eq!(Sheets::Rails.place(RAILS.sheets[2].at, to), [2292.0, 0.0, 28.0, 1133.0], "one that hangs keeps its height");
        assert_eq!(Sheets::Shelf.place(SHELF.sheets[0].at, to), [0.0, 784.0, 2560.0, 379.0]);
        // The window ends where its sheet does.
        let (sheet, window) = (Sheets::Rails.place(RAILS.sheets[0].at, to), Sheets::Rails.place(RAILS.paint[1].at, to));
        assert_eq!((window[0], window[2], window[1] + window[3]), (sheet[0], sheet[2], 1600.0));
        // A part that starts below the floor of a wide screen is not there.
        assert_eq!(Sheets::Pair.place(PAIR.sheets[1].at, (7680.0, 1080.0))[3], 0.0);
    }

    #[test]
    fn on_a_wide_screen_the_band_of_shelf_grows_with_the_height() {
        let (wide, usual) = ((3440.0, 1440.0), (2560.0, 1440.0));
        let shelf = |at, size| Sheets::Shelf.place(at, size);
        assert_eq!(shelf(SHELF.sheets[0].at, wide), [0.0, 784.0, 3440.0, 379.0]);
        assert_eq!(shelf(SHELF.paint[0].at, wide), shelf(SHELF.paint[0].at, usual));
        assert_eq!(shelf(SHELF.paint[1].at, wide), [800.0, 800.0, 2640.0, 347.0], "to the edge");
        assert_eq!(wide.0 - Sheets::Shelf.clock(wide)[0], usual.0 - Sheets::Shelf.clock(usual)[0]);
    }

    #[test]
    fn a_part_comes_from_its_edge() {
        assert_eq!((Edge::Bottom.slide(1.0, 10.0, 40.0), Edge::Left.slide(0.5, 10.0, 40.0)), ([0.0, 40.0], [-5.0, 0.0]));
        assert_eq!((Edge::Right.cover(1.0, 10.0, 40.0), Edge::Top.cover(0.5, 10.0, 40.0)), ([0.0, 0.0, 0.0, 10.0], [0.0, 0.0, 20.0, 0.0]));
    }
}

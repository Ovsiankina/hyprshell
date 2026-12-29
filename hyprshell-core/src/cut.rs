//! How a window of paint ends: the design's seven cuts (`specs/swirl.md`,
//! "Cuts"; `CUTS` in the prototype's `10-bar-parts.js`). What is cut away shows
//! the plate behind.
//!
//! Wiring: a window gets its cut with `Swirl::cut(kind, end)` in the shell,
//! which calls [`Cut::mask`] with the window's size and hands the pieces to
//! the shader. Nothing here moves: the mask depends on the size alone.

/// The seven ways. Which window has which is the table in `specs/swirl.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Two thin pieces, then an end with its corner clipped.
    Two,
    /// Six pieces that get thinner towards the end.
    Tally,
    /// Two slanted pieces.
    Slash,
    /// Five slanted pieces that get thinner.
    Rake,
    /// Two pieces bent like arrowheads.
    Arrow,
    /// One wide break with clipped corners and a dot in it.
    Gap,
    /// One cut near each end, opposite corners clipped.
    Ends,
}

/// The end of the window that is cut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Right,
    Left,
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cut {
    pub kind: Kind,
    pub end: End,
}

/// The most pieces a mask has: the six of `tally` and what is left.
pub const PIECES: usize = 7;

/// A piece of paint that is left, in a strip `long` by `high` that ends at
/// the right: everything between two sides. A side is where it lies at the
/// top, `at` down, and at the bottom, so it may have one bend.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub at: f32,
}

/// What is left of a window. The pieces are in the strip's own measure;
/// `upright` and `back` say how the strip lies in the window.
#[derive(Debug, Clone, PartialEq)]
pub struct Mask {
    /// The strip: its length towards the cut end, and across.
    pub long: f32,
    pub high: f32,
    /// The strip runs down the window: its top is the window's left side.
    pub upright: bool,
    /// The cut end is the window's left or top.
    pub back: bool,
    pub pieces: Vec<Piece>,
    /// The dot of `gap`: x, y, radius.
    pub dot: Option<[f32; 3]>,
}

/// A gap and the thinnest whole piece, for a strip this long and high.
pub fn sizes(long: f32, high: f32) -> (f32, f32) {
    if high < 14.0 {
        return (4.0, 6.0);
    }
    let f = (long / 330.0).clamp(0.5, 1.0);
    (7.0 * f, 10.0 * f)
}

impl Piece {
    /// Upright, `wide` from `x`.
    fn bar(x: f32, wide: f32, high: f32) -> Self {
        Self { from: [x; 3], to: [x + wide; 3], at: high / 2.0 }
    }

    /// Between two sides that lean by `k`, the top further out; `a` and `b`
    /// are where they stand at the bottom.
    fn lean(a: f32, b: f32, k: f32, high: f32) -> Self {
        Self { from: [a + k, a + k / 2.0, a], to: [b + k, b + k / 2.0, b], at: high / 2.0 }
    }

    /// The two sides at this height.
    fn span(&self, y: f32, high: f32) -> (f32, f32) {
        let side = |s: [f32; 3]| match y < self.at {
            true => s[0] + (s[1] - s[0]) * y / self.at.max(1e-3),
            false => s[1] + (s[2] - s[1]) * (y - self.at) / (high - self.at).max(1e-3),
        };
        (side(self.from), side(self.to))
    }
}

impl Cut {
    pub const fn new(kind: Kind, end: End) -> Self {
        Self { kind, end }
    }

    /// The mask of a window `width` by `height`, in the window's pixels.
    pub fn mask(self, width: f32, height: f32) -> Mask {
        let upright = matches!(self.end, End::Up | End::Down);
        // W and H of the spec: along the strip towards its cut end, and across.
        let (w, h) = if upright { (height, width) } else { (width, height) };
        let (g, s) = sizes(w, h);
        let lean = (h * 0.6).min(w * 0.2).min(60.0);
        let mut pieces = Vec::with_capacity(PIECES);
        let mut dot = None;
        match self.kind {
            Kind::Two => {
                let e = 3.4 * s;
                pieces.push(Piece::bar(0.0, w - e - 2.0 * s - 3.0 * g, h));
                pieces.push(Piece::bar(w - e - 2.0 * s - 2.0 * g, s, h));
                pieces.push(Piece::bar(w - e - s - g, s, h));
                pieces.push(Piece { from: [w - e; 3], to: [w - 0.75 * e, w, w], at: (0.37 * h).min(0.55 * e) });
            }
            Kind::Tally => {
                let mut x = w;
                for k in [0.5, 0.9, 1.4, 2.1, 3.1, 4.6] {
                    if w - x + k * s <= w * 0.6 {
                        pieces.push(Piece::bar(x - k * s, k * s, h));
                        x -= k * s + g;
                    }
                }
                pieces.push(Piece::bar(0.0, x, h));
            }
            Kind::Slash => {
                let mut x = w - 2.0 * g - 3.8 * s - lean;
                pieces.push(Piece { from: [0.0; 3], ..Piece::lean(0.0, x, lean, h) });
                for n in [1.4, 2.4] {
                    pieces.push(Piece::lean(x + g, x + g + n * s, lean, h));
                    x += g + n * s;
                }
            }
            Kind::Rake => {
                let mut x = w - lean;
                for n in [0.6, 1.0, 1.6, 2.4, 3.4] {
                    if w - x + n * s <= w * 0.6 {
                        pieces.push(Piece::lean(x - n * s, x, lean, h));
                        x -= n * s + g;
                    }
                }
                pieces.push(Piece { from: [0.0; 3], ..Piece::lean(0.0, x, lean, h) });
            }
            Kind::Arrow => {
                let k = (h * 0.4).min(w * 0.15).min(30.0);
                let mut x = w - k - 2.0 * g - 3.8 * s;
                pieces.push(Piece { from: [0.0; 3], to: [x, x + k, x], at: h / 2.0 });
                for n in [2.4, 1.4] {
                    let (a, b) = (x + g, x + g + n * s);
                    pieces.push(Piece { from: [a, a + k, a], to: [b, b + k, b], at: h / 2.0 });
                    x = b;
                }
            }
            Kind::Gap => {
                let m = w * 0.66;
                let wide = (3.0 * g).max(h * 0.7).min(w * 0.2).min(40.0);
                let c = (s * 1.6).min(w * 0.1);
                let up = (h * 0.45).min(2.0 * c);
                pieces.push(Piece { from: [0.0; 3], to: [m, m, m - c], at: h - up });
                pieces.push(Piece { from: [m + wide + c, m + wide, m + wide], to: [w; 3], at: up });
                dot = Some([m + wide / 2.0, h / 2.0, (wide * 0.26).min(h * 0.3)]);
            }
            Kind::Ends => {
                let e = (s * 3.4).min(w * 0.28);
                let c = e * 0.65;
                let down = (h * 0.5).min(c * 1.4);
                pieces.push(Piece { from: [c, 0.0, 0.0], to: [e; 3], at: down });
                pieces.push(Piece::bar(e + g, w - 2.0 * e - 2.0 * g, h));
                pieces.push(Piece { from: [w - e; 3], to: [w, w, w - c], at: h - down });
            }
        }
        Mask { long: w, high: h, upright, back: matches!(self.end, End::Left | End::Up), pieces, dot }
    }
}

impl Mask {
    /// Whether paint is left at this point of the window. The shader does the
    /// same with soft edges; this one is for tests.
    pub fn covers(&self, x: f32, y: f32) -> bool {
        let (x, y) = if self.upright { (y, x) } else { (x, y) };
        let x = if self.back { self.long - x } else { x };
        let inside = |p: &Piece| {
            let (from, to) = p.span(y, self.high);
            from <= x && x < to
        };
        self.pieces.iter().any(inside) || self.dot.is_some_and(|[cx, cy, r]| (x - cx).hypot(y - cy) < r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [Kind; 7] = [Kind::Two, Kind::Tally, Kind::Slash, Kind::Rake, Kind::Arrow, Kind::Gap, Kind::Ends];

    fn right(kind: Kind, w: f32, h: f32) -> Mask {
        Cut::new(kind, End::Right).mask(w, h)
    }

    /// Every number of every piece, rounded to a hundredth: top, bend, bottom of both sides, and the bend's height.
    fn rounded(m: &Mask) -> Vec<[f32; 7]> {
        let r = |v: f32| (v * 100.0).round() / 100.0;
        m.pieces.iter().map(|p| [p.from[0], p.from[1], p.from[2], p.to[0], p.to[1], p.to[2], p.at].map(r)).collect()
    }

    /// An upright piece from `a` to `b`.
    fn bar(a: f32, b: f32, h: f32) -> [f32; 7] {
        [a, a, a, b, b, b, h / 2.0]
    }

    /// A piece that leans by `k`, the top further out; `a` and `b` are its bottom.
    fn lean(a: f32, b: f32, k: f32, h: f32) -> [f32; 7] {
        [a + k, a + k / 2.0, a, b + k, b + k / 2.0, b, h / 2.0]
    }

    /// To a hundredth.
    fn near((g, s): (f32, f32)) -> (f32, f32) {
        ((g * 100.0).round() / 100.0, (s * 100.0).round() / 100.0)
    }

    #[test]
    fn gaps_are_7_and_pieces_10_from_330_on_and_shrink_below_down_to_half() {
        assert_eq!(near(sizes(330.0, 40.0)), (7.0, 10.0));
        assert_eq!(near(sizes(1900.0, 40.0)), (7.0, 10.0));
        assert_eq!(near(sizes(264.0, 40.0)), (5.6, 8.0));
        assert_eq!(near(sizes(165.0, 40.0)), (3.5, 5.0));
        assert_eq!(near(sizes(40.0, 40.0)), (3.5, 5.0));
    }

    #[test]
    fn a_strip_under_14_high_uses_4_and_6_whatever_its_length() {
        assert_eq!(sizes(1900.0, 13.9), (4.0, 6.0));
        assert_eq!(sizes(100.0, 8.0), (4.0, 6.0));
        assert_eq!(near(sizes(1900.0, 14.0)), (7.0, 10.0));
        // Across is the width of a window that is cut at its bottom.
        let thin = Cut::new(Kind::Tally, End::Down).mask(10.0, 400.0);
        assert_eq!(rounded(&thin)[0], bar(397.0, 400.0, 10.0));
    }

    #[test]
    fn two_is_an_end_with_a_clipped_corner_and_two_pieces() {
        // e = 34, clipped 25.5 along and min(0.37 * 40, 18.7) down.
        let m = right(Kind::Two, 400.0, 40.0);
        assert_eq!(rounded(&m), [bar(0.0, 325.0, 40.0), bar(332.0, 342.0, 40.0), bar(349.0, 359.0, 40.0), [366.0, 366.0, 366.0, 374.5, 400.0, 400.0, 14.8]]);
        // A high window clips 1.87 s down, not 0.37 of its height.
        assert_eq!(rounded(&right(Kind::Two, 400.0, 300.0))[3][6], 18.7);
        assert_eq!(m.dot, None);
    }

    #[test]
    fn tally_is_six_pieces_that_get_thinner_with_a_gap_after_each() {
        let ends = [(395.0, 400.0), (379.0, 388.0), (358.0, 372.0), (330.0, 351.0), (292.0, 323.0), (239.0, 285.0), (0.0, 232.0)];
        assert_eq!(rounded(&right(Kind::Tally, 400.0, 40.0)), ends.map(|(a, b)| bar(a, b, 40.0)));
    }

    #[test]
    fn tally_leaves_out_what_lies_beyond_60_percent_of_the_length() {
        // s = 5, g = 3.5. The fourth piece ends at 35 of 36; the fifth would end at 54.
        let ends = [(57.5, 60.0), (49.5, 54.0), (39.0, 46.0), (25.0, 35.5), (0.0, 21.5)];
        assert_eq!(rounded(&right(Kind::Tally, 60.0, 40.0)), ends.map(|(a, b)| bar(a, b, 40.0)));
    }

    #[test]
    fn slash_leans_by_k_with_pieces_of_2_4_and_1_4_from_the_end() {
        // k = min(0.6 * 40, 0.2 * 400, 60) = 24.
        let m = right(Kind::Slash, 400.0, 40.0);
        assert_eq!(rounded(&m), [[0.0, 0.0, 0.0, 348.0, 336.0, 324.0, 20.0], lean(331.0, 345.0, 24.0, 40.0), lean(352.0, 376.0, 24.0, 40.0)]);
        // A high window leans by a fifth of its length, and never by more than 60.
        assert_eq!(rounded(&right(Kind::Slash, 200.0, 300.0))[2][3], 200.0);
        assert_eq!(rounded(&right(Kind::Slash, 200.0, 300.0))[2][5], 160.0);
        assert_eq!(rounded(&right(Kind::Slash, 1000.0, 300.0))[2][5], 940.0);
    }

    #[test]
    fn rake_is_five_leaning_pieces_that_get_thinner() {
        let m = right(Kind::Rake, 400.0, 40.0);
        let pieces = [(370.0, 376.0), (353.0, 363.0), (330.0, 346.0), (299.0, 323.0), (258.0, 292.0)];
        let mut all: Vec<_> = pieces.iter().map(|&(a, b)| lean(a, b, 24.0, 40.0)).collect();
        all.push([0.0, 0.0, 0.0, 275.0, 263.0, 251.0, 20.0]);
        assert_eq!(rounded(&m), all);
    }

    #[test]
    fn rake_leaves_out_what_lies_beyond_60_percent_of_the_length() {
        // s = 5, g = 3.5, k = 20. The fifth piece would end at 79 of 60.
        let m = right(Kind::Rake, 100.0, 40.0);
        let pieces = [(77.0, 80.0), (68.5, 73.5), (57.0, 65.0), (41.5, 53.5)];
        let mut all: Vec<_> = pieces.iter().map(|&(a, b)| lean(a, b, 20.0, 40.0)).collect();
        all.push([0.0, 0.0, 0.0, 58.0, 48.0, 38.0, 20.0]);
        assert_eq!(rounded(&m), all);
    }

    #[test]
    fn arrow_bends_pieces_of_1_4_and_2_4_towards_the_end() {
        // k = min(0.4 * 40, 0.15 * 400, 30) = 16; the end and the rest have the same point.
        let m = right(Kind::Arrow, 400.0, 40.0);
        assert_eq!(
            rounded(&m),
            [[0.0, 0.0, 0.0, 332.0, 348.0, 332.0, 20.0], [339.0, 355.0, 339.0, 363.0, 379.0, 363.0, 20.0], [370.0, 386.0, 370.0, 384.0, 400.0, 384.0, 20.0]]
        );
        assert_eq!(rounded(&right(Kind::Arrow, 1000.0, 300.0))[2][4], 1000.0);
        assert_eq!(rounded(&right(Kind::Arrow, 1000.0, 300.0))[2][3], 970.0);
    }

    #[test]
    fn gap_is_one_break_at_66_percent_with_clipped_corners_and_a_dot() {
        // 28 wide: max(3 * 7, 0.7 * 40). Corners clipped by 16 along and 18 up.
        let m = right(Kind::Gap, 400.0, 40.0);
        assert_eq!(rounded(&m), [[0.0, 0.0, 0.0, 264.0, 264.0, 248.0, 22.0], [308.0, 292.0, 292.0, 400.0, 400.0, 400.0, 18.0]]);
        assert_eq!(m.dot.unwrap().map(|v| (v * 100.0).round()), [27800.0, 2000.0, 728.0]);
        // Never wider than a fifth of the length, nor than 40.
        assert_eq!(right(Kind::Gap, 100.0, 300.0).dot.unwrap()[0].round(), 76.0);
        assert_eq!(right(Kind::Gap, 1000.0, 300.0).dot.unwrap()[0].round(), 680.0);
    }

    #[test]
    fn ends_cuts_once_near_each_end_and_clips_opposite_corners() {
        // e = 34, clipped 22.1 along and 20 down: half the height.
        let m = right(Kind::Ends, 400.0, 40.0);
        assert_eq!(rounded(&m), [[22.1, 0.0, 0.0, 34.0, 34.0, 34.0, 20.0], bar(41.0, 359.0, 40.0), [366.0, 366.0, 366.0, 400.0, 400.0, 377.9, 20.0]]);
        // A short window: e is 0.28 of its length.
        assert_eq!(rounded(&right(Kind::Ends, 50.0, 40.0))[0][3], 14.0);
    }

    #[test]
    fn covers_says_where_paint_is_left() {
        let m = right(Kind::Two, 400.0, 40.0);
        for (x, y, there) in [(100.0, 20.0, true), (328.0, 20.0, false), (337.0, 20.0, true), (345.0, 39.0, false), (399.0, 1.0, false), (399.0, 30.0, true)] {
            assert_eq!(m.covers(x, y), there, "{x} {y}");
        }
        let m = right(Kind::Slash, 400.0, 40.0);
        // The top lies further out: at 350 the rest is over at the top and a gap follows at the bottom.
        assert!(!m.covers(350.0, 1.0) && m.covers(340.0, 1.0) && !m.covers(327.0, 39.0) && m.covers(399.0, 1.0) && !m.covers(399.0, 39.0));
        let m = right(Kind::Gap, 400.0, 40.0);
        assert!(m.covers(278.0, 20.0) && !m.covers(278.0, 30.0) && !m.covers(268.0, 20.0));
    }

    #[test]
    fn the_other_ends_are_the_same_shape_turned() {
        for kind in KINDS {
            let (w, h) = (400.0, 40.0);
            let model = right(kind, w, h);
            let (left, up, down) = (Cut::new(kind, End::Left).mask(w, h), Cut::new(kind, End::Up).mask(h, w), Cut::new(kind, End::Down).mask(h, w));
            for i in 0..400 {
                for j in 0..40 {
                    let (x, y) = (i as f32 + 0.5, j as f32 + 0.5);
                    let there = model.covers(x, y);
                    assert_eq!(left.covers(w - x, y), there, "{kind:?} left {x} {y}");
                    // The strip's top is the window's left side.
                    assert_eq!(down.covers(y, x), there, "{kind:?} down {x} {y}");
                    assert_eq!(up.covers(y, w - x), there, "{kind:?} up {x} {y}");
                }
            }
        }
    }

    // The bar's left window can shrink to nothing.
    #[test]
    fn a_window_of_no_size_still_has_numbers() {
        for kind in KINDS {
            for (w, h) in [(0.0, 26.0), (20.0, 26.0), (300.0, 0.0), (0.0, 0.0)] {
                let m = right(kind, w, h);
                let numbers = m.pieces.iter().flat_map(|p| p.from.into_iter().chain(p.to).chain([p.at])).chain(m.dot.into_iter().flatten());
                assert!(numbers.clone().all(f32::is_finite), "{kind:?} {w} {h}");
            }
        }
        // Too short for its two thin pieces: only the end is left. What lies
        // before the window is cut by the window itself.
        let m = right(Kind::Two, 20.0, 26.0);
        assert!(!m.covers(1.0, 13.0) && m.covers(10.0, 20.0));
    }

    #[test]
    fn pieces_lie_in_the_window_in_order_and_apart() {
        for kind in KINDS {
            for (w, h) in [(60.0, 8.0), (60.0, 32.0), (100.0, 300.0), (200.0, 13.0), (329.0, 24.0), (440.0, 44.0), (1900.0, 26.0)] {
                let m = right(kind, w, h);
                assert!(!m.pieces.is_empty() && m.pieces.len() <= PIECES, "{kind:?} {w} {h}");
                for p in &m.pieces {
                    assert!((0.0..=h).contains(&p.at), "{kind:?} {w} {h}: {p:?}");
                    for i in 0..3 {
                        assert!(p.from[i] >= 0.0 && p.from[i] < p.to[i] + 1e-3 && p.to[i] <= w + 1e-3, "{kind:?} {w} {h}: {p:?}");
                    }
                }
                // Along the middle, paint and gaps follow each other.
                let (mut runs, mut was) = (0, false);
                for i in 0..(w as usize * 4) {
                    let there = m.covers(i as f32 / 4.0, h / 2.0);
                    runs += (there && !was) as usize;
                    was = there;
                }
                let dot = m.dot.is_some() as usize;
                assert_eq!(runs, m.pieces.len() + dot, "{kind:?} {w} {h}");
            }
        }
    }
}

//! Where the borders, the name tab, the tag and the time plate go. Numbers
//! from the prototype, checked against `geometry/snip-*.txt`.

use super::Rect;

const LINE: i32 = 2;
const PAINT: i32 = 6;
/// The line around the box a click would take.
const HIT: i32 = 3;
const TAB_HEIGHT: i32 = 32;
const PLATE_HEIGHT: i32 = 40;

/// The strips of a border: `lines` in `snip-line`, `paint` as windows onto the
/// swirl. None of them covers a pixel of the box, except along a side that
/// has no room before the screen's edge: there it lies just inside.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Border {
    pub lines: Vec<Rect>,
    pub paint: Vec<Rect>,
}

/// Top, right, bottom, left.
type Sides = [bool; 4];

impl Border {
    /// Around the box a click would take.
    pub fn hit(b: Rect, screen: (i32, i32)) -> Border {
        let (outer, _) = outside(b, HIT, screen);
        Border { lines: strips(outer, 0, HIT, [false; 4]), paint: Vec::new() }
    }

    /// Around your own box.
    pub fn own(b: Rect, screen: (i32, i32)) -> Border {
        Self::painted(outside(b, 2 * LINE + PAINT, screen).0, [false; 4])
    }

    /// While recording: a side that would lie inside is left out, or it would
    /// be in the video.
    pub fn recording(b: Rect, screen: (i32, i32)) -> Border {
        let (outer, inside) = outside(b, 2 * LINE + PAINT, screen);
        Self::painted(outer, inside)
    }

    fn painted(outer: Rect, gone: Sides) -> Border {
        let mut lines = strips(outer, 0, LINE, gone);
        lines.extend(strips(outer, LINE + PAINT, LINE, gone));
        Border { lines, paint: strips(outer, LINE, PAINT, gone) }
    }
}

/// The outer bounds of a border of `width`, and the sides that lie inside.
fn outside(b: Rect, width: i32, screen: (i32, i32)) -> (Rect, Sides) {
    let inside = [b.y < width, b.right() + width > screen.0, b.bottom() + width > screen.1, b.x < width];
    let [top, right, bottom, left] = inside.map(|inside| if inside { 0 } else { width });
    (Rect { x: b.x - left, y: b.y - top, w: b.w + left + right, h: b.h + top + bottom }, inside)
}

/// A band of `width` that starts `from` inside `outer`. Where a side is gone
/// its neighbours run on to the edge.
fn strips(outer: Rect, from: i32, width: i32, gone: Sides) -> Vec<Rect> {
    let [top, right, bottom, left] = gone.map(|gone| if gone { 0 } else { from });
    let (x0, y0, x1, y1) = (outer.x + left, outer.y + top, outer.right() - right, outer.bottom() - bottom);
    let (y2, y3) = (if gone[0] { y0 } else { y0 + width }, if gone[2] { y1 } else { y1 - width });
    let all = [
        Rect { x: x0, y: y0, w: x1 - x0, h: width },
        Rect { x: x1 - width, y: y2, w: width, h: y3 - y2 },
        Rect { x: x0, y: y1 - width, w: x1 - x0, h: width },
        Rect { x: x0, y: y2, w: width, h: y3 - y2 },
    ];
    all.into_iter().zip(gone).filter(|(s, gone)| !gone && s.w > 0 && s.h > 0).map(|(s, _)| s).collect()
}

/// The plate with the tools of a drawing: below the box, above it, or along
/// its lower edge. It always has a place: there is no other way to its buttons.
pub fn tools_plate(b: Rect, (w, h): (i32, i32), screen: (i32, i32)) -> Rect {
    const OFF: i32 = 14;
    let y = if b.bottom() + OFF + h <= screen.1 {
        b.bottom() + OFF
    } else if b.y >= OFF + h {
        b.y - OFF - h
    } else {
        b.bottom() - OFF - h
    };
    let x = (b.x + (b.w - w) / 2).min(screen.0 - w - 3).max(3);
    Rect { x, y: y.max(3), w, h }
}

/// The plate with the wheel: over or under the one with the tools, wherever
/// there is room, its middle at `x`.
pub fn wheel_plate(tools: Rect, x: i32, (w, h): (i32, i32), screen: (i32, i32)) -> Rect {
    const OFF: i32 = 10;
    let under = tools.bottom() + OFF;
    let y = if under + h <= screen.1 { under } else { tools.y - OFF - h };
    Rect { x: (x - w / 2).min(screen.0 - w - 3).max(3), y: y.max(3), w, h }
}

/// Which side of its box a plate hangs on. It decides the round corners.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Above,
    Below,
    Inside,
}

/// The tab with the name and size of the lit box, `width` wide.
pub fn name_tab(b: Rect, width: i32, screen: (i32, i32)) -> (Rect, Side) {
    let (side, x, y) = if b.y > 40 {
        (Side::Above, b.x - HIT, b.y - HIT - TAB_HEIGHT)
    } else if b.bottom() + 40 < screen.1 {
        (Side::Below, b.x - HIT, b.bottom() + HIT)
    } else {
        (Side::Inside, b.x, b.y)
    };
    (Rect { x: x.min(screen.0 - width).max(0), y, w: width, h: TAB_HEIGHT }, side)
}

/// The corner of the tag that points at its anchor is the sharp one: top left,
/// or the other side where it flips.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TagPlace {
    pub at: (i32, i32),
    pub flip_x: bool,
    pub flip_y: bool,
}

/// `tab` is the name tab, which the tag steps aside for.
pub fn tag_place(anchor: (i32, i32), size: (i32, i32), screen: (i32, i32), tab: Option<Rect>) -> TagPlace {
    const OFF: i32 = 14;
    let flip = |at: i32, size: i32, screen: i32| {
        let flips = at + OFF + size > screen;
        (if flips { at - OFF - size } else { at + OFF }, flips)
    };
    let (mut x, flip_x) = flip(anchor.0, size.0, screen.0);
    let (y, flip_y) = flip(anchor.1, size.1, screen.1);
    if let Some(tab) = tab {
        let near = Rect { x: tab.x - 6, y: tab.y - 6, w: tab.w + 12, h: tab.h + 12 };
        if near.intersect(Rect { x, y, w: size.0, h: size.1 }).is_some() {
            let after = tab.right() + 12;
            x = if after + size.0 < screen.0 { after } else { (tab.x - size.0 - 12).max(0) };
        }
    }
    TagPlace { at: (x, y), flip_x, flip_y }
}

/// The plate with the time and `stop`, `width` wide, outside the painted
/// border. `None` when there is no room: the bar's cell has them as well.
pub fn time_plate(b: Rect, width: i32, screen: (i32, i32)) -> Option<(Rect, Side)> {
    const OFF: i32 = 11;
    let (side, y) = if b.bottom() + 60 < screen.1 {
        (Side::Below, b.bottom() + OFF)
    } else if b.y > 60 {
        (Side::Above, b.y - OFF - PLATE_HEIGHT)
    } else {
        return None;
    };
    let x = (b.right() + OFF).min(screen.0) - width;
    Some((Rect { x: x.max(0), y, w: width, h: PLATE_HEIGHT }, side))
}

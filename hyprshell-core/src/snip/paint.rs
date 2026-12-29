//! The pixels of a drawing. What is on the screen while one draws and what is
//! in the file come from here, so they are the same.

use super::{Frame, Rect};
use super::draw::{Point, Shape, Tool};
use crate::color::Rgba;
use resvg::tiny_skia::{Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, PremultipliedColorU8, Stroke, Transform};
use ttf_parser::{Face, OutlineBuilder};

const FONT: &[u8] = include_bytes!("../../../hyprshell/assets/fonts/GemunuLibre-SemiBold.ttf");
/// How much of a marker covers what is below.
const MARKER_ALPHA: f32 = 0.4;
/// The head of an arrow, in widths of its line, and how much of its length it
/// takes at most.
const HEAD: (f32, f32) = (5.0, 3.6);
const HEAD_MOST: f32 = 0.6;
/// Round corners, as the small square family of the design has them.
const CORNER: f32 = 2.0;

/// All pixels a shape can touch, its caret included.
pub fn bounds(s: &Shape) -> Rect {
    let far = |pick: fn(&Point) -> f32| {
        let all = s.points.iter().map(pick);
        (all.clone().fold(f32::MAX, f32::min), all.fold(f32::MIN, f32::max))
    };
    let ((x0, x1), (y0, y1)) = (far(|p| p.0), far(|p| p.1));
    let (left, up, right, down) = match s.tool {
        // Slack for what a letter does outside its own width.
        Tool::Text => (s.width, s.width, letters(&s.words, s.width).1 + s.width, s.width),
        Tool::Arrow => [s.width * HEAD.0; 4].into(),
        _ => [s.width; 4].into(),
    };
    let (x, y) = ((x0 - left - 2.0).floor() as i32, (y0 - up - 2.0).floor() as i32);
    Rect { x, y, w: (x1 + right + 2.0).ceil() as i32 - x, h: (y1 + down + 2.0).ceil() as i32 - y }
}

/// The part `area` of the frame with the shapes on it, opaque, for a texture.
/// `caret`: the last of them is being typed.
pub fn paint(base: &Frame, shapes: &[Shape], caret: bool, area: Rect) -> Vec<u8> {
    let part = base.crop(area);
    let Some(mut on) = Pixmap::new(part.width, part.height) else { return Vec::new() };
    for (to, from) in on.pixels_mut().iter_mut().zip(part.rgb.chunks_exact(3)) {
        *to = PremultipliedColorU8::from_rgba(from[0], from[1], from[2], 255).unwrap_or(*to);
    }
    let to = Transform::from_translate(-area.x as f32, -area.y as f32);
    for s in shapes.iter().filter(|s| bounds(s).intersect(area).is_some()) {
        shape(&mut on, s, to);
    }
    if let Some(s) = shapes.last().filter(|_| caret) {
        let x = s.points[0].0 + letters(&s.words, s.width).1 + s.width * 0.06;
        let half = s.width * 0.5;
        let line = polyline(&[(x, s.points[0].1 - half), (x, s.points[0].1 + half)]);
        stroke(&mut on, line, s.color, s.width * 0.08, to);
    }
    on.take()
}

/// The box `area` of the frame as a picture, with the shapes in it.
pub fn painted(base: &Frame, shapes: &[Shape], area: Rect) -> Frame {
    if shapes.is_empty() {
        return base.crop(area);
    }
    let rgba = paint(base, shapes, false, area);
    let rgb = rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    Frame { width: area.w as u32, height: area.h as u32, rgb }
}

fn shape(on: &mut Pixmap, s: &Shape, to: Transform) {
    let first = s.points[0];
    let last = s.points.last().copied().unwrap_or(first);
    match s.tool {
        Tool::Pen => stroke(on, curve(&s.points), s.color, s.width, to),
        Tool::Marker => stroke(on, curve(&s.points), Rgba { a: MARKER_ALPHA, ..s.color }, s.width, to),
        Tool::Arrow if s.points.len() > 1 => {
            let (dx, dy) = (last.0 - first.0, last.1 - first.1);
            let long = dx.hypot(dy).max(0.001);
            let (dx, dy) = (dx / long, dy / long);
            let head = (s.width * HEAD.0).min(long * HEAD_MOST);
            let half = head * HEAD.1 / HEAD.0 / 1.5;
            let neck = (last.0 - dx * head, last.1 - dy * head);
            stroke(on, polyline(&[first, neck]), s.color, s.width, to);
            let mut b = PathBuilder::new();
            b.move_to(last.0, last.1);
            b.line_to(neck.0 - dy * half, neck.1 + dx * half);
            b.line_to(neck.0 + dy * half, neck.1 - dx * half);
            b.close();
            fill(on, b.finish(), s.color, to);
        }
        Tool::Box if s.points.len() > 1 => {
            let mut line = Stroke { width: s.width, line_join: LineJoin::Round, ..Stroke::default() };
            line.line_cap = LineCap::Round;
            if let Some(path) = square(first, last, CORNER) {
                on.stroke_path(&path, &ink(s.color), &line, to, None);
            }
        }
        // Whole pixels: at a soft edge something would shine through.
        Tool::Hide if s.points.len() > 1 => fill(on, square(first, last, 0.0), s.color, to),
        Tool::Arrow | Tool::Box | Tool::Hide => {}
        Tool::Text => {
            let (path, _) = letters(&s.words, s.width);
            fill(on, path, s.color, to.pre_translate(first.0, first.1));
        }
    }
}

fn ink(c: Rgba) -> Paint<'static> {
    let mut paint = Paint { anti_alias: true, ..Paint::default() };
    let part = |v: f32| v.clamp(0.0, 1.0);
    paint.set_color(Color::from_rgba(part(c.r), part(c.g), part(c.b), part(c.a)).unwrap_or(Color::BLACK));
    paint
}

fn fill(on: &mut Pixmap, path: Option<Path>, color: Rgba, to: Transform) {
    if let Some(path) = path {
        on.fill_path(&path, &ink(color), FillRule::Winding, to, None);
    }
}

fn stroke(on: &mut Pixmap, path: Option<Path>, color: Rgba, width: f32, to: Transform) {
    let line = Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
    if let Some(path) = path {
        on.stroke_path(&path, &ink(color), &line, to, None);
    }
}

fn polyline(points: &[Point]) -> Option<Path> {
    let mut b = PathBuilder::new();
    b.move_to(points[0].0, points[0].1);
    points[1..].iter().for_each(|p| b.line_to(p.0, p.1));
    b.finish()
}

/// Through the middle between each two places, bent at the places: a hand
/// that is sampled in whole pixels leaves no corners. One place is a dot.
fn curve(points: &[Point]) -> Option<Path> {
    let (first, last) = (points[0], points[points.len() - 1]);
    let mut b = PathBuilder::new();
    b.move_to(first.0, first.1);
    for two in points.windows(2).skip(1) {
        b.quad_to(two[0].0, two[0].1, (two[0].0 + two[1].0) / 2.0, (two[0].1 + two[1].1) / 2.0);
    }
    // A line of no length has no round ends.
    let dot = if points.len() == 1 { 0.01 } else { 0.0 };
    b.line_to(last.0 + dot, last.1);
    b.finish()
}

/// Between two corners, on whole pixels.
fn square(a: Point, b: Point, corner: f32) -> Option<Path> {
    let (x0, x1) = (a.0.min(b.0).floor(), a.0.max(b.0).ceil());
    let (y0, y1) = (a.1.min(b.1).floor(), a.1.max(b.1).ceil());
    let r = corner.min((x1 - x0) / 2.0).min((y1 - y0) / 2.0);
    let mut p = PathBuilder::new();
    p.move_to(x0 + r, y0);
    p.line_to(x1 - r, y0);
    p.quad_to(x1, y0, x1, y0 + r);
    p.line_to(x1, y1 - r);
    p.quad_to(x1, y1, x1 - r, y1);
    p.line_to(x0 + r, y1);
    p.quad_to(x0, y1, x0, y1 - r);
    p.line_to(x0, y0 + r);
    p.quad_to(x0, y0, x0 + r, y0);
    p.close();
    p.finish()
}

/// The outline of a line of text from its left end, halfway up its capitals,
/// and how wide it is.
// shortcut: one glyph per character, no kerning or shaping, and what the font
// lacks is its empty box; shape it with cosmic-text when someone writes more
// than Latin.
fn letters(words: &str, size: f32) -> (Option<Path>, f32) {
    let Ok(face) = Face::parse(FONT, 0) else { return (None, 0.0) };
    let scale = size / face.units_per_em() as f32;
    let down = face.capital_height().unwrap_or_else(|| face.ascender()) as f32 * scale / 2.0;
    let mut pen = Pen { to: PathBuilder::new(), scale, x: 0.0, down };
    for c in words.chars() {
        let glyph = face.glyph_index(c).unwrap_or_default();
        face.outline_glyph(glyph, &mut pen);
        pen.x += face.glyph_hor_advance(glyph).unwrap_or(0) as f32 * scale;
    }
    (pen.to.finish(), pen.x)
}

struct Pen {
    to: PathBuilder,
    scale: f32,
    x: f32,
    down: f32,
}

impl Pen {
    fn at(&self, x: f32, y: f32) -> Point {
        (self.x + x * self.scale, self.down - y * self.scale)
    }
}

impl OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.at(x, y);
        self.to.move_to(x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.at(x, y);
        self.to.line_to(x, y);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let ((x1, y1), (x, y)) = (self.at(x1, y1), self.at(x, y));
        self.to.quad_to(x1, y1, x, y);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let ((x1, y1), (x2, y2), (x, y)) = (self.at(x1, y1), self.at(x2, y2), self.at(x, y));
        self.to.cubic_to(x1, y1, x2, y2, x, y);
    }
    fn close(&mut self) {
        self.to.close();
    }
}

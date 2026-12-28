//! A side panel: ask on the left, control on the right. A frame of swirl
//! (a strip on top, a column on the screen edge) with a title notch, and
//! plates that hang off the frame through a double slit.
//!
//! The surface keeps its full size; every part is moved in layout by the
//! numbers of its `SideView`, 1 away and 0 home.

use crate::ask::{self, Touch};
use crate::mark;
use crate::plate::Plate;
use crate::quads::{Quads, Shape};
use crate::swirl::Swirl;
use hyprshell_core::Rgba;
use hyprshell_core::config::SwirlMode;
use hyprshell_core::mark::MARGIN;
use hyprshell_core::side::Side;
use hyprshell_core::theme::{size, text as type_};
use hyprshell_core::view::{PlateView, SideView};
use iced::alignment::Vertical;
use iced::widget::text::LineHeight;
use iced::widget::{Space, container, mouse_area, pin, responsive, row, shader, stack, svg, text};
use iced::{Background, Color, Element, Font, Length, Padding, Rectangle, Size};

pub const WIDTH: u32 = size::SIDE_WIDTH as u32;

const STRIP: f32 = size::SPACE_5;
const NOTCH: f32 = 40.0;
/// Where the column, the frame and the body start.
const BELOW: f32 = STRIP + NOTCH;
const FRAME: f32 = size::SPACE_3;
const COLUMN: f32 = size::COLUMN_WIDTH;
/// The body's padding above and below, and the gap between two plates.
const BODY_PAD: f32 = 14.0;
const GAP: f32 = size::SPACE_3;
/// A plate's padding: 8 all round, 32 on the side of the slits.
const PLATE_PAD: f32 = 8.0;
const SLIT_PAD: f32 = 32.0;
/// A control drops this far into place.
const DROP: f32 = 14.0;
const CROSS: f32 = 30.0;
/// The notch is plate number ten, after every plate of the body.
const NOTCH_SLOT: u32 = 10;
/// Field units across the output's diagonal.
const UNITS: f32 = 30.0;

const CROSS_SVG: &[u8] = include_bytes!("../assets/icons/cross.svg");

/// One plate of the body: how tall, how far below the one before, and
/// where its controls sit inside it.
struct Hang {
    /// `None`, here or in `height`, takes what the others leave.
    gap: Option<f32>,
    height: Option<f32>,
    /// Controls per line, their height and the gap between lines.
    lines: &'static [usize],
    line: f32,
    between: f32,
}

// shortcut: the plates of control with stand-in controls, so the cascade can
// be judged; step 6 replaces them with the real ones.
const CONTROL: [Hang; 4] = [
    Hang { gap: Some(0.0), height: Some(112.0), lines: &[1, 1, 1], line: 32.0, between: 0.0 },
    Hang { gap: Some(GAP), height: Some(218.0), lines: &[2, 2, 3, 4], line: 46.0, between: 6.0 },
    Hang { gap: Some(52.0), height: None, lines: &[1, 1, 1], line: 68.0, between: 9.0 },
    Hang { gap: Some(GAP), height: Some(284.0), lines: &[1, 1, 1, 1, 1, 1, 1, 1], line: 28.0, between: 6.0 },
];

pub fn view<'a, Message: Clone + 'a>(v: &SideView, on_close: Message, on_ask: fn(Touch) -> Message) -> Element<'a, Message> {
    let v = v.clone();
    // The compositor decides the height: the output's, less the bar's.
    responsive(move |size| panel(&v, size, on_close.clone(), on_ask)).into()
}

fn panel<'a, Message: Clone + 'a>(v: &SideView, size: Size, on_close: Message, on_ask: fn(Touch) -> Message) -> Element<'a, Message> {
    let p = &v.palette;
    let f = v.frame;
    let (w, h) = (size.width, size.height);
    let right = v.side == Side::Right;
    // Parts slide in from the screen edge the panel sits on.
    let edge = if right { 1.0 } else { -1.0 };
    let below = h - BELOW;
    let body_w = w - COLUMN - FRAME;
    let plate_w = body_w - FRAME;
    let (column_x, frame_x, plate_x) = if right { (w - COLUMN, w - COLUMN - FRAME, FRAME) } else { (0.0, COLUMN, COLUMN + FRAME) };
    let big = [size::CORNER_X, size::CORNER_Y];
    let none = [0.0; 2];
    // The corner that points into the screen.
    let inner = |top: bool| match (top, right) {
        (true, true) => [big, none, none, none],
        (true, false) => [none, big, none, none],
        (false, true) => [none, none, none, big],
        (false, false) => [none, none, big, none],
    };

    let screen = v.swirl == SwirlMode::Screen;
    let (out_w, out_h) = (v.output.0 as f32, v.output.1 as f32);
    // The strip and the column are two windows onto one pattern.
    let swirl = |slot, radii, inset| Swirl {
        slot,
        phase: v.phase + if screen { 31.0 } else if right { 47.0 } else { 12.0 },
        origin: if screen { [if right { out_w - w } else { 0.0 }, 0.0] } else { [0.0; 2] },
        eye: if screen { [out_w / 2.0, out_h / 2.0] } else { [w * if right { 0.7 } else { 0.3 }, h * 0.12] },
        diagonal: out_w.hypot(out_h),
        units: UNITS,
        radii,
        inset,
        inks: p.swirl,
        dim: p.swirl_dim,
        half: screen,
    };

    let ground = pin(slab(p.ground, w, h)).x(f.ground * w * edge);

    // The plates slide out from under the frame; the body leaves as one.
    let x = |plate: &PlateView| plate_x + (plate.slide * plate_w + f.body * body_w) * edge;
    let body_h = below - 2.0 * BODY_PAD;
    let mut body = stack![].width(Length::Fill).height(Length::Fill);
    if let Some(a) = &v.ask {
        for (plate, (y, what)) in v.plates.iter().zip(ask::plates(v, a, plate_w, body_h, on_ask)) {
            body = body.push(pin(what).x(x(plate)).y(BELOW + BODY_PAD + y));
        }
    } else {
        let fixed: f32 = CONTROL.iter().map(|g| g.gap.unwrap_or(0.0) + g.height.unwrap_or(0.0)).sum();
        let rest = (body_h - fixed).max(0.0);
        let mut y = BELOW + BODY_PAD;
        for (i, (hang, plate)) in CONTROL.iter().zip(&v.plates).enumerate() {
            y += hang.gap.unwrap_or(rest);
            let tall = hang.height.unwrap_or(rest);
            body = body.push(pin(hung(v, i as u32, hang, plate, plate_w, tall)).x(x(plate)).y(y));
            y += tall;
        }
    }

    let top = pin(stack![
        slab(p.plate, w, STRIP),
        shader(swirl(0, inner(false), [0.0, 0.0, f.strip * STRIP, 0.0])).width(w).height(STRIP),
    ])
    .y(-f.top * STRIP);

    let title = text(v.side.title())
        .font(Font::with_name(type_::LETTERING))
        .size(type_::TITLE.0)
        .line_height(LineHeight::Absolute(type_::TITLE.1.into()))
        .color(ink(Rgba { a: p.ink.a * (1.0 - f.title), ..p.ink }));
    let accent = ink(p.accent);
    let cross: Element<'a, Message> = if f.cross < 1.0 {
        let mark = svg(svg::Handle::from_memory(CROSS_SVG))
            .width(17.0)
            .height(17.0)
            .style(move |_, _| svg::Style { color: Some(accent) });
        container(mouse_area(container(mark).center(CROSS)).on_press(on_close))
            .padding(Padding::ZERO.bottom(2.0 * DROP * f.cross))
            .into()
    } else {
        Space::new().width(CROSS).into()
    };
    let grow = || Space::new().width(Length::Fill);
    let words = match right {
        true => row![cross, grow(), title].padding(Padding::ZERO.left(14.0).right(12.0)),
        false => row![title, grow(), cross].padding(Padding::ZERO.left(12.0).right(14.0)),
    };
    let notch = pin(stack![
        shader(Plate { slot: NOTCH_SLOT, color: p.plate, radii: inner(false), inset: [0.0; 4], slits: [[0.0; 2]; 2], ring: 0.0 })
            .width(w)
            .height(NOTCH),
        words.width(w).height(NOTCH).align_y(Vertical::Center),
    ])
    .x(f.notch * w * edge)
    .y(STRIP);

    let column = pin(stack![
        slab(p.plate, COLUMN, below),
        shader(swirl(1, inner(true), [f.swirl * below, 0.0, 0.0, 0.0])).width(COLUMN).height(below),
    ])
    .x(column_x)
    .y(BELOW - f.column * below);
    let frame = pin(slab(p.plate, FRAME, below)).x(frame_x).y(BELOW + f.frame * below);

    // The mark stands in the middle of the thread and moves with nothing. It
    // shows only where it has room.
    let fixture = v.mark.as_ref().and_then(|m| {
        let (from, to) = ask::thread(body_h);
        let (mark_w, mark_h) = m.which.size();
        let middle = BELOW + BODY_PAD + (from + to) / 2.0;
        // The thread's text column lies 16 from the left and 4 from the right.
        let x = plate_x + (plate_w + 12.0 - mark_w) / 2.0;
        (to - from >= mark_h).then(|| pin(mark::view(m, p)).x(x - MARGIN).y((middle - mark_h / 2.0).round() - MARGIN))
    });

    // What hangs off the frame passes under it: the frame is drawn last.
    stack![ground, body, top, notch, column, frame, fixture].width(Length::Fill).height(Length::Fill).into()
}

/// A plate with its double slit and its controls.
fn hung<'a, Message: 'a>(v: &SideView, slot: u32, hang: &Hang, plate: &PlateView, w: f32, h: f32) -> Element<'a, Message> {
    let p = &v.palette;
    let right = v.side == Side::Right;
    let big = [size::CORNER_X, size::CORNER_Y];
    let none = [0.0; 2];
    let s = size::SPACE_1;
    // The slits are on the side of the frame, 10 and 22 from the edge.
    let (radii, slits, left) = match right {
        true => ([big, none, none, big], [[w - 25.0, s], [w - 13.0, s]], PLATE_PAD),
        false => ([none, big, big, none], [[10.0, s], [22.0, s]], SLIT_PAD),
    };
    let inner_w = w - PLATE_PAD - SLIT_PAD;
    let mut shapes: Vec<Shape> = Vec::new();
    let mut drops = plate.rows.iter();
    let mut y = PLATE_PAD;
    for &n in hang.lines {
        let each = (inner_w - hang.between * (n as f32 - 1.0)) / n as f32;
        for i in 0..n {
            // A control is not there until its turn, then it drops into place.
            let Some(&drop) = drops.next().filter(|d| **d < 1.0) else { continue };
            let rect = Rectangle { x: left + i as f32 * (each + hang.between), y: y - DROP * drop, width: each, height: hang.line };
            shapes.push((rect, size::CORNER_SM_Y, ink(p.ground)));
        }
        y += hang.line + hang.between;
    }
    stack![
        shader(Plate { slot, color: p.plate, radii, inset: [0.0; 4], slits, ring: 0.0 }).width(w).height(h),
        Quads { size: Size::new(w, h), shapes },
    ]
    .into()
}

fn slab<'a, Message: 'a>(color: Rgba, w: f32, h: f32) -> Element<'a, Message> {
    let color = ink(color);
    container(Space::new())
        .width(w)
        .height(h)
        .style(move |_| container::Style { background: Some(Background::Color(color)), ..Default::default() })
        .into()
}

fn ink(c: Rgba) -> Color {
    Color::from_rgba(c.r, c.g, c.b, c.a)
}

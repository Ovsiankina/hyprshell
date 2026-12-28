//! A side panel: ask on the left, control on the right. A frame of swirl
//! (a strip on top, a column on the screen edge) with a title notch, and
//! plates that hang off the frame through a double slit.
//!
//! The surface keeps its full size; every part is moved in layout by the
//! numbers of its `SideView`, 1 away and 0 home.

use crate::control::{self, Touch};
use crate::face::Face;
use crate::little;
use crate::lettering::{self, CROSS_SIZE, chip, icon, ink};
use crate::plate::Plate;
use crate::quads::{Quads, Shape};
use crate::swirl::Swirl;
use hyprshell_core::Rgba;
use hyprshell_core::config::SwirlMode;
use hyprshell_core::side::Side;
use hyprshell_core::theme::{size, text as type_};
use hyprshell_core::view::{PlateView, SideView};
use iced::alignment::Vertical;
use iced::widget::text::LineHeight;
use iced::widget::{Space, container, pin, responsive, row, shader, stack, text};
use iced::{Background, Element, Font, Length, Padding, Rectangle, Size};

pub const WIDTH: u32 = size::SIDE_WIDTH as u32;

const STRIP: f32 = size::SPACE_5;
const NOTCH: f32 = 40.0;
/// Where the column, the frame and the body start.
const BELOW: f32 = STRIP + NOTCH;
const FRAME: f32 = size::SPACE_3;
const COLUMN: f32 = size::COLUMN_WIDTH;
/// The body's padding above and below.
const BODY_PAD: f32 = 14.0;
/// A plate's padding: 8 all round, 32 on the side of the slits.
const PLATE_PAD: f32 = 8.0;
const SLIT_PAD: f32 = 32.0;
/// A control drops this far into place.
const DROP: f32 = 14.0;
const CROSS: f32 = 30.0;
/// The notch is plate number ten, after every plate of the body.
const NOTCH_SLOT: u32 = 10;
const CROSS_SLOT: u32 = 11;
/// Field units across the output's diagonal.
const UNITS: f32 = 30.0;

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

// shortcut: the plates of ask with stand-in controls, so the cascade can be
// judged; step 8 replaces them with the real ones.
const ASK: [Hang; 2] = [
    Hang { gap: Some(33.0), height: Some(112.0), lines: &[1, 1, 1], line: 32.0, between: 0.0 },
    Hang { gap: None, height: Some(52.0), lines: &[1], line: 44.0, between: 0.0 },
];

pub fn view<'a, Message: Clone + 'a>(v: &SideView, on_close: Message, on_touch: fn(Touch) -> Message) -> Element<'a, Message> {
    let v = v.clone();
    // The compositor decides the height: the output's, less the bar's.
    responsive(move |size| panel(&v, size, on_close.clone(), on_touch)).into()
}

fn panel<'a, Message: Clone + 'a>(v: &SideView, size: Size, on_close: Message, on_touch: fn(Touch) -> Message) -> Element<'a, Message> {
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
    let mut body = stack![].width(Length::Fill).height(Length::Fill);
    if let Some(c) = &v.control {
        // The list and the mark under it slide as one.
        let slides = v.plates[..4].iter().chain(v.plates.last());
        for (plate, (y, what)) in slides.zip(control::plates(v, c, plate_w, below, BODY_PAD, on_touch)) {
            body = body.push(pin(what).x(x(plate)).y(BELOW + y));
        }
        // A click that nothing took ends the typing.
        body = stack![Face::new(Space::new().width(w).height(h)).on_press(Some(on_touch(Touch::Rest))), body];
    } else {
        let fixed: f32 = ASK.iter().map(|g| g.gap.unwrap_or(0.0) + g.height.unwrap_or(0.0)).sum();
        let rest = (below - 2.0 * BODY_PAD - fixed).max(0.0);
        let mut y = BELOW + BODY_PAD;
        for (i, (hang, plate)) in ASK.iter().zip(&v.plates).enumerate() {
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
    let cross: Element<'a, Message> = if f.cross < 1.0 {
        let mark = container(icon(lettering::CROSS, CROSS_SIZE, ink(p.accent))).center(CROSS);
        Face::new(mark).hover(chip(CROSS_SLOT, p.plate_hi)).on_press(Some(on_close)).drop(f.cross).into()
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

    // A little menu slides out from behind the column too, over the plates.
    let little = v.control.as_ref().and_then(|c| c.little.as_ref()).map(|m| {
        let hand = move |hand| on_touch(Touch::Little(hand));
        let slider = move |which, slides, by| on_touch(if slides { Touch::Slide(which, by) } else { Touch::Step(which, by) });
        let menu = little::view(p, m, control::hung(p, 0, plate_w), h, hand, slider);
        stack![
            Space::new().width(Length::Fill).height(Length::Fill),
            pin(little::dim(p, m, (body_w, below), hand)).y(BELOW),
            pin(menu).x(plate_x + m.slide * plate_w - little::RING).y(little::TOP - little::RING),
        ]
    });
    // Always there: what is after it must keep its place among the others.
    let little = stack![Space::new(), little].width(Length::Fill).height(Length::Fill);

    // What hangs off the frame passes under it: the frame is drawn last.
    stack![ground, body, little, top, notch, column, frame].width(Length::Fill).height(Length::Fill).into()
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

//! A side panel: ask on the left, control on the right. A frame of swirl
//! (a strip on top, a column on the screen edge) with a title notch, and
//! plates that hang off the frame through a double slit.
//!
//! The surface keeps its full size; every part is moved in layout by the
//! numbers of its `SideView`, 1 away and 0 home.

use crate::ask;
use crate::ask_lists;
use crate::color;
use crate::control::{self, Touch};
use crate::face::Face;
use crate::icons;
use crate::little;
use crate::lettering::{self, CROSS_SIZE, chip, icon, ink};
use crate::mark;
use crate::plate::Plate;
use crate::swirl::Swirl;
use hyprshell_core::Rgba;
use hyprshell_core::config::SwirlMode;
use hyprshell_core::ctl::Command;
use hyprshell_core::cut::{End, Kind};
use hyprshell_core::mark::MARGIN;
use hyprshell_core::side::Side;
use hyprshell_core::color_menu::Hand;
use hyprshell_core::theme::{size, text as type_};
use hyprshell_core::view::{PlateView, SideView};
use iced::alignment::Vertical;
use iced::widget::text::LineHeight;
use iced::widget::{Space, container, pin, responsive, row, shader, stack, text};
use iced::{Background, Element, Font, Length, Padding, Size};

pub const WIDTH: u32 = size::SIDE_WIDTH as u32;

const STRIP: f32 = size::SPACE_5;
const NOTCH: f32 = 40.0;
/// Where the column, the frame and the body start.
const BELOW: f32 = STRIP + NOTCH;
const FRAME: f32 = size::SPACE_3;
const COLUMN: f32 = size::COLUMN_WIDTH;
/// The body's padding above and below.
const BODY_PAD: f32 = 14.0;
const CROSS: f32 = 30.0;
/// Power, healthcheck and reload, beside the cross.
const HEAD_ICON: f32 = 16.0;
/// The notch is plate number ten, after every plate of the body.
const NOTCH_SLOT: u32 = 10;
const CROSS_SLOT: u32 = 11;
const SYNC_SLOT: u32 = 14;
const POWER_SLOT: u32 = 15;
const VITALS_SLOT: u32 = 16;
/// The plate under the other page's paint, strip and column.
const OVER_SLOT: u32 = 12;
/// Field units across the output's diagonal.
const UNITS: f32 = 30.0;

pub fn view<'a, Message: Clone + 'a>(
    v: &SideView,
    on_close: Message,
    on_head: fn(Command) -> Message,
    on_ask: fn(ask::Touch) -> Message,
    on_control: fn(control::Touch) -> Message,
) -> Element<'a, Message> {
    let v = v.clone();
    // The compositor decides the height: the output's, less the bar's.
    responsive(move |size| panel(&v, size, on_close.clone(), on_head, on_ask, on_control)).into()
}

fn panel<'a, Message: Clone + 'a>(
    v: &SideView,
    size: Size,
    on_close: Message,
    on_head: fn(Command) -> Message,
    on_ask: fn(ask::Touch) -> Message,
    on_control: fn(control::Touch) -> Message,
) -> Element<'a, Message> {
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
    let swirl = |slot, colors, radii, inset| Swirl {
        slot,
        phase: v.phase + if screen { 31.0 } else if colors { 83.0 } else if right { 47.0 } else { 12.0 },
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
    // How the strip and the column end: each menu in its own way.
    let cuts = |colors| match (right, colors) {
        (false, _) => (Kind::Rake, Kind::Ends),
        (true, false) => (Kind::Slash, Kind::Two),
        (true, true) => (Kind::Arrow, Kind::Tally),
    };
    let strip = |slot, colors, inset| shader(swirl(slot, colors, inner(false), inset).cut(cuts(colors).0, if right { End::Left } else { End::Right }));
    let column = |slot, colors, inset| shader(swirl(slot, colors, inner(true), inset).cut(cuts(colors).1, End::Down));
    // The other page's paint grows over the first one's on a plate of its
    // own: its cut must not show the paint below.
    let under = |i, inset| shader(Plate { slot: OVER_SLOT + i, color: p.plate, radii: [[0.0; 2]; 4], inset, slits: [[0.0; 2]; 2], ring: 0.0 });

    let ground = pin(slab(p.ground, w, h)).x(f.ground * w * edge);

    // The plates slide out from under the frame; the body leaves as one.
    let x = |plate: &PlateView| plate_x + (plate.slide * plate_w + f.body * body_w) * edge;
    let body_h = below - 2.0 * BODY_PAD;
    let mut body = stack![].width(Length::Fill).height(Length::Fill);
    if let Some(c) = &v.control {
        // Going for the color menu, it fades.
        let faded = (v.fade > 0.0).then(|| SideView { palette: p.faded(1.0 - v.fade), ..v.clone() });
        let v = faded.as_ref().unwrap_or(v);
        // The list and the mark under it slide as one.
        let slides = v.plates[..4].iter().chain(v.plates.last());
        let strayed = x(&v.plates[3]) - plate_x;
        for (plate, (y, what)) in slides.zip(control::plates(v, c, plate_w, below, BODY_PAD, strayed, on_control)) {
            body = body.push(pin(what).x(x(plate)).y(BELOW + y));
        }
    }
    if let Some(c) = &v.color {
        let p = p.faded(1.0 - c.fade);
        for (plate, (y, what)) in c.plates.iter().zip(color::plates(&p, c, plate_w, BODY_PAD, move |hand| on_control(Touch::Colors(hand)))) {
            body = body.push(pin(what).x(x(plate)).y(BELOW + y));
        }
    }
    if right {
        // A click that nothing took ends the typing.
        let rest = on_control(if v.color.is_some() { Touch::Colors(Hand::Rest) } else { Touch::Rest });
        body = stack![Face::new(Space::new().width(w).height(h)).on_press(Some(rest)), body];
    }
    if let Some(a) = &v.ask {
        for (plate, (y, what)) in v.plates.iter().zip(ask::plates(v, a, plate_w, body_h, on_ask)) {
            body = body.push(pin(what).x(x(plate)).y(BELOW + BODY_PAD + y));
        }
    }

    let (base, over) = v.paint;
    let top = pin(stack![
        slab(p.plate, w, STRIP),
        strip(0, base, [0.0, 0.0, f.strip * STRIP, 0.0]).width(w).height(STRIP),
        // The other page's grows over it.
        over.map(|(by, _)| under(0, [0.0, 0.0, by.max(f.strip) * STRIP, 0.0]).width(w).height(STRIP)),
        over.map(|(by, _)| strip(2, !base, [0.0, 0.0, by.max(f.strip) * STRIP, 0.0]).width(w).height(STRIP)),
    ])
    .y(-f.top * STRIP);

    let title = text(v.title)
        .font(Font::with_name(type_::LETTERING))
        .size(type_::TITLE.0)
        .line_height(LineHeight::Absolute(type_::TITLE.1.into()))
        .color(ink(Rgba { a: p.ink.a * (1.0 - f.title), ..p.ink }));
    let button = |slot, svg, size, press| -> Element<'a, Message> {
        if f.cross < 1.0 {
            let mark = container(icon(svg, size, ink(p.accent))).center(CROSS);
            Face::new(mark).hover(chip(slot, p.plate_hi)).on_press(Some(press)).drop(f.cross).into()
        } else {
            Space::new().width(CROSS).into()
        }
    };
    let cross = button(CROSS_SLOT, lettering::CROSS, CROSS_SIZE, on_close);
    let grow = || Space::new().width(Length::Fill);
    let words = match right {
        true => row![
            cross,
            button(POWER_SLOT, icons::POWER, HEAD_ICON, on_head(Command::Quit)),
            button(VITALS_SLOT, icons::VITALS, HEAD_ICON, on_head(Command::Healthcheck(false))),
            button(SYNC_SLOT, icons::SYNC, HEAD_ICON, on_head(Command::Restart)),
            grow(),
            title,
        ]
        .padding(Padding::ZERO.left(14.0).right(12.0)),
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
        column(1, base, [f.swirl * below, 0.0, 0.0, 0.0]).width(COLUMN).height(below),
        over.map(|(_, by)| under(1, [by.max(f.swirl) * below, 0.0, 0.0, 0.0]).width(COLUMN).height(below)),
        over.map(|(_, by)| column(3, !base, [by.max(f.swirl) * below, 0.0, 0.0, 0.0]).width(COLUMN).height(below)),
    ])
    .x(column_x)
    .y(BELOW - f.column * below);
    let frame = pin(slab(p.plate, FRAME, below)).x(frame_x).y(BELOW + f.frame * below);

    // A little menu slides out from behind the column too, over the plates.
    let little = v.control.as_ref().and_then(|c| c.little.as_ref()).or(v.color.as_ref().and_then(|c| c.little.as_ref())).map(|m| {
        let hand = move |hand| on_control(Touch::Little(hand));
        let slider = move |which, slides, by| on_control(if slides { Touch::Slide(which, by) } else { Touch::Step(which, by) });
        let menu = little::view(p, m, control::hung(p, 0, plate_w), h, hand, slider);
        stack![
            Space::new().width(Length::Fill).height(Length::Fill),
            pin(little::dim(p, m, (body_w, below), hand)).y(BELOW),
            pin(menu).x(plate_x + m.slide * plate_w - little::RING).y(little::TOP - little::RING),
        ]
    });

    // The antenna stands in the middle of the thread and moves with nothing.
    // It shows only where it has room.
    let fixture = v.ask.as_ref().and(v.mark.as_ref()).and_then(|m| {
        let (from, to) = ask::thread(body_h, false);
        let (mark_w, mark_h) = m.which.size();
        let middle = BELOW + BODY_PAD + (from + to) / 2.0;
        // The thread's text column lies 16 from the left and 4 from the right.
        let x = plate_x + (plate_w + 12.0 - mark_w) / 2.0;
        (to - from >= mark_h).then(|| pin(mark::view(m, p)).x(x - MARGIN).y((middle - mark_h / 2.0).round() - MARGIN))
    });

    // The brain of the color menu.
    let brain = (|| {
        let m = v.color.as_ref()?.mark.as_ref()?;
        let (mark_w, mark_h) = m.which.size();
        let y = h - BODY_PAD - 2.0 - mark_h;
        let words = BELOW + BODY_PAD + color::height(v.color.as_ref()?.picture);
        // Under the last word, or beside it where the output is too low.
        let x = if y >= words { FRAME } else { color::RIGHT - mark_w };
        (y >= words - color::WORD).then(|| pin(mark::view(m, p)).x(plate_x + x - MARGIN).y(y - MARGIN))
    })();

    // The lists of the ask panel lie over it, and over the plates.
    let lists = v.ask.as_ref().map(|a| ask_lists::view(p, a, (body_w, plate_w, body_h), (plate_x, BELOW + BODY_PAD), on_ask));
    // Always there: what is after it must keep its place among the others.
    let little = stack![Space::new(), ask::held(fixture.or(brain)), ask::held(little), ask::held(lists)].width(Length::Fill).height(Length::Fill);

    // What hangs off the frame passes under it: the frame is drawn last.
    stack![ground, body, little, top, notch, column, frame].width(Length::Fill).height(Length::Fill).into()
}

fn slab<'a, Message: 'a>(color: Rgba, w: f32, h: f32) -> Element<'a, Message> {
    let color = ink(color);
    container(Space::new())
        .width(w)
        .height(h)
        .style(move |_| container::Style { background: Some(Background::Color(color)), ..Default::default() })
        .into()
}

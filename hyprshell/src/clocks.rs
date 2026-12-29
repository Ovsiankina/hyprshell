//! The agenda's timer: a face in a ring, the rounds or the laps beside it, and
//! its buttons. The control menu and the bar show the same one.

use crate::bar::bold;
use crate::face::Face;
use crate::hit::Hit;
use crate::lettering::{OUTLINE, chip, faded, ink, known_width, outlined, words};
use hyprshell_core::Rgba;
use hyprshell_core::clocks::{Beside, Clock, ClockView, Do, Hand};
use hyprshell_core::pomodoro::ROUNDS;
use hyprshell_core::readout::Touch;
use hyprshell_core::theme::{Palette, size, text as type_};
use hyprshell_core::view::ClockPopView;
use iced::alignment::Vertical;
use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::{Column, Space, column, container, mouse_area, row, scrollable, stack, svg};
use iced::{Background, Border, Element, Length, Padding};
use std::fmt::Write;

const KIND: (f32, f32) = (20.0, 30.0);
const BUTTON: (f32, f32) = (21.0, 30.0);
const LAP: (f32, f32) = (17.0, 22.0);
/// A face with tenths is longer.
const FACE: (f32, f32) = (32.0, 36.0);
const FACE_LONG: (f32, f32) = (24.0, 36.0);
const RING: f32 = 150.0;
/// Of the dots, from the middle.
const RADIUS: f32 = 68.0;
const DOTS: u32 = 60;
/// From one round's dot to the next.
const ROUND: f32 = 26.0;
const LAPS: f32 = 66.0;

/// The plate over the bar.
const POP: f32 = 348.0;
const POP_PAD: Padding = Padding { top: 12.0, right: 18.0, bottom: 14.0, left: 18.0 };
pub const POP_WIDTH: f32 = POP + 2.0 * crate::readout::RIM;

/// How tall the ring is with what is beside it.
fn dial_height(v: &ClockView) -> f32 {
    match v.beside {
        Beside::Rounds { .. } => 156.0,
        Beside::Laps(_) => 172.0,
    }
}

/// The surface over the bar.
pub fn pop_height(v: &ClockPopView) -> u32 {
    (KIND.1 + 4.0 + dial_height(&v.clock) + POP_PAD.top + POP_PAD.bottom + 2.0 * crate::readout::RIM) as u32
}

/// Its plates have the six slots from `slot` on. `page` is the width of the page
/// it stands on; over the bar nothing is free on the left. `drop` is how far above its place
/// each of the two parts still is.
pub fn view<'a, Message: Clone + 'a>(
    p: &Palette,
    slot: u32,
    v: &ClockView,
    page: Option<f32>,
    drop: impl Fn(usize) -> f32,
    on: impl Fn(Hand) -> Message + Copy + 'a,
) -> Element<'a, Message> {
    // The lettering sits a pixel low in iced at this size.
    let raised = |side: f32| Padding { top: 1.0, bottom: 3.0, left: side, right: side };
    let kind = |i: usize, clock: Clock| -> Element<'a, Message> {
        let face = match clock == v.clock {
            true => Face::new(container(outlined(clock.name(), KIND, ink(p.on_accent), ink(p.accent_fill))).padding(raised(0.0))),
            false => {
                let word = words(clock.name().into(), type_::LETTERING, KIND, ink(p.accent));
                Face::new(container(word).padding(raised(OUTLINE))).hover(chip(slot + i as u32, p.plate_hi))
            }
        };
        face.on_press(Some(on(Hand::Show(clock)))).drop(drop(0)).into()
    };
    let kinds = container(row![kind(0, Clock::Pomodoro), kind(1, Clock::Stopwatch)].spacing(18.0));
    let (kinds, indent) = match page {
        Some(width) => (kinds.center_x(width), size::SPACE_3),
        None => (kinds, 0.0),
    };

    let face = if v.clock == Clock::Stopwatch { FACE_LONG } else { FACE };
    let says: Option<Element<'a, Message>> = (!v.says.is_empty()).then(|| match v.over {
        true => {
            let says = words(v.says.into(), type_::TEXT, type_::SMALL, ink(p.on_swirl_3));
            Face::new(container(says).padding([0.0, 10.0])).plate(chip(slot + 5, p.swirl[2])).into()
        }
        false => words(v.says.into(), type_::TEXT, type_::SMALL, ink(p.ink_2)).into(),
    });
    let face = column![words(v.face.clone(), type_::LETTERING, face, ink(p.ink)), says].align_x(iced::Alignment::Center);
    let dial = stack![ring(p, v), container(face).center(RING)];

    let button = |i: u32, word: &'static str, what: Option<Do>| {
        let color = if what.is_some() { ink(p.accent) } else { faded(p.accent, 0.4) };
        let word = Face::new(container(words(word.into(), type_::LETTERING, BUTTON, color)).padding([0.0, 6.0]));
        match what {
            Some(what) => word.hover(chip(slot + 2 + i, p.plate_hi)).on_press(Some(on(Hand::Do(what)))),
            None => word,
        }
    };
    let second = match v.clock {
        Clock::Stopwatch => Some(button(1, "lap", v.running.then_some(Do::Lap))),
        Clock::Pomodoro => (!v.over).then(|| button(1, "skip", Some(Do::Skip))),
    };
    let buttons = column![button(0, v.go, Some(Do::Toggle)), second, button(2, "reset", Some(Do::Reset))].spacing(2.0);
    let side = column![
        container(beside(p, &v.beside)).padding(Padding::ZERO.left(6.0)),
        container(buttons).padding(Padding::ZERO.top(6.0)),
    ];
    // What is beside it starts 6 further left than its words: the buttons have
    // that much around them.
    let dial = row![dial, side].spacing(8.0).height(dial_height(v)).padding(Padding { top: 4.0, bottom: 2.0, ..Padding::ZERO }).align_y(Vertical::Center);
    column![kinds, Face::new(container(dial).padding(Padding::ZERO.left(indent))).drop(drop(1))].into()
}

fn beside<'a, Message: Clone + 'a>(p: &Palette, beside: &Beside) -> Element<'a, Message> {
    let small = |text: String| words(text, type_::TEXT, type_::SMALL, ink(p.ink_2));
    match beside {
        Beside::Rounds { now, rest } => {
            column![rounds(p, *now, *rest), small(format!("round {} of {ROUNDS}", now + 1))].spacing(2.0).height(44.0).into()
        }
        Beside::Laps(laps) if laps.is_empty() => container(small("no laps yet".into())).height(LAPS).into(),
        Beside::Laps(laps) => {
            let lap = |(number, time): &(usize, String)| {
                let number = number.to_string();
                let wide = known_width(&number, type_::TEXT, LAP.0).max(14.0);
                let number = container(words(number, type_::TEXT, LAP, ink(p.ink_2))).width(wide);
                row![number, words(time.clone(), type_::TEXT, LAP, ink(p.ink)).font(bold())].spacing(10.0).into()
            };
            scrollable(Column::with_children(laps.iter().map(lap))).direction(Direction::Vertical(Scrollbar::hidden())).height(LAPS).into()
        }
    }
}

/// Shapes of one color. Of more than one iced draws the soft edges too dark.
fn picture<'a>(inside: &str, w: f32, h: f32, color: Rgba) -> svg::Svg<'a> {
    let text = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">{inside}</svg>"#);
    let color = ink(color);
    svg(svg::Handle::from_memory(text.into_bytes())).width(w).height(h).opacity(color.a).style(move |_, _| svg::Style { color: Some(color) })
}

fn dot(s: &mut String, x: f32, y: f32, r: f32) {
    let _ = write!(s, r#"<circle cx="{x:.3}" cy="{y:.3}" r="{r}"/>"#);
}

/// What is done is one line behind the round dot, what is ahead single dots.
fn ring<'a, Message: 'a>(p: &Palette, v: &ClockView) -> Element<'a, Message> {
    let middle = RING / 2.0;
    let at = |part: f32| {
        let (sin, cos) = (part * std::f32::consts::TAU).sin_cos();
        (middle + RADIUS * sin, middle - RADIUS * cos)
    };
    let (mut ahead, mut done, mut hole) = (String::new(), String::new(), String::new());
    for i in 0..DOTS {
        let (x, y) = at(i as f32 / DOTS as f32);
        dot(&mut ahead, x, y, if i % 15 == 0 { 3.2 } else { 2.0 });
    }
    if v.done > 0.0 {
        let around = std::f32::consts::TAU * RADIUS;
        let dash = if v.done < 1.0 { format!(r#" stroke-dasharray="{} {around}""#, v.done * around) } else { String::new() };
        let _ = write!(
            done,
            r##"<circle cx="{middle}" cy="{middle}" r="{RADIUS}" fill="none" stroke="#000" stroke-width="7" stroke-linecap="round"{dash} transform="rotate(-90 {middle} {middle})"/>"##
        );
    }
    if !v.over {
        let (x, y) = at(v.done);
        dot(&mut done, x, y, 7.5);
        dot(&mut hole, x, y, 4.5);
    }
    let color = match (v.over, v.running) {
        (true, _) => p.swirl[2],
        (false, true) => p.accent,
        (false, false) => p.ink_2,
    };
    let part = |s: &str, color| picture(s, RING, RING, color);
    stack![part(&ahead, p.slit), part(&done, color), part(&hole, p.plate)].into()
}

/// The rounds that are done, joined; the one it is in; those ahead.
fn rounds<'a, Message: 'a>(p: &Palette, now: u32, rest: bool) -> Element<'a, Message> {
    let (mut ahead, mut done, mut hole) = (String::new(), String::new(), String::new());
    for i in 0..ROUNDS {
        let x = 8.0 + ROUND * i as f32;
        if i < now {
            let _ = write!(done, r#"<path d="M{x} 2Q{} 7 {} 2V14Q{} 9 {x} 14Z"/>"#, x + 13.0, x + ROUND, x + 13.0);
        }
        match i {
            _ if i == now && !rest => {
                dot(&mut done, x, 8.0, 6.25);
                dot(&mut hole, x, 8.0, 3.75);
            }
            _ => dot(if i <= now { &mut done } else { &mut ahead }, x, 8.0, 6.0),
        }
    }
    let part = |s: &str, color| picture(s, ROUND * ROUNDS as f32 - 10.0, 16.0, color);
    stack![part(&ahead, p.slit), part(&done, p.accent), part(&hole, p.plate)].into()
}

/// Over its cell in the bar.
pub fn pop<'a, Message: Clone + 'a>(v: &ClockPopView, on: impl Fn(Hand) -> Message + Copy + 'a, on_touch: impl Fn(Touch) -> Message) -> Element<'a, Message> {
    let p = &v.palette;
    let filled = |fill: Rgba, radius: f32| move |_: &iced::Theme| container::Style {
        background: Some(Background::Color(ink(fill))),
        border: Border { radius: radius.into(), ..Default::default() },
        ..Default::default()
    };
    let plate = container(Space::new()).width(Length::Fill).height(Length::Fill).style(filled(p.plate, size::CELL));
    let sheet = container(plate).width(Length::Fill).height(Length::Fill).padding(crate::readout::RIM).style(filled(p.ground, size::CELL + crate::readout::RIM));
    let clock = container(view(p, 0, &v.clock, None, |_| 0.0, on)).padding(Padding {
        top: POP_PAD.top + crate::readout::RIM,
        left: POP_PAD.left + crate::readout::RIM,
        ..Padding::ZERO
    });
    let area = mouse_area(stack![sheet, clock]).on_enter(on_touch(Touch::Enter)).on_exit(on_touch(Touch::Leave));
    stack![area, Hit].into()
}

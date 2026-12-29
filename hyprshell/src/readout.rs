//! The readout above a cell of the bar: the frame that all of them hang in,
//! and what a vital has to say. The music is in `music.rs`, the weather in
//! `weather.rs`. Nothing in them moves but the position and the paint.

use crate::bar::{ink, level_ink, line};
use crate::graph::Graph;
use crate::hit::Hit;
use crate::{music, weather};
use hyprshell_core::readout::{Cell, Hand};
use hyprshell_core::theme::{size, text as type_};
use hyprshell_core::view::{PulseView, ReadoutView, Shown};
use hyprshell_core::vitals::trace::READOUT;
use iced::alignment::Horizontal;
use iced::widget::text::Wrapping;
use iced::widget::{Column, container, mouse_area, row, stack};
use iced::{Background, Border, Element, Font, Length, Padding};

/// The `ground` around the plate, which is the gap to the bar too.
pub const RIM: f32 = 6.0;
/// The plate alone: above a vital, and with more to say.
const NARROW: f32 = 264.0;
pub const WIDE: f32 = 372.0;
/// The plate's padding at the sides, and above.
pub const SIDE: f32 = 18.0;
pub const TOP: f32 = 12.0;
/// One line of facts and the gap above the next.
const LINE: f32 = 22.0;
/// The plate without its lines.
const REST: f32 = 149.0;

/// The surface: its size, and how far it is from the left edge of an output
/// so wide.
pub fn place(v: &ReadoutView, output: u32) -> ((u32, u32), i32) {
    let (width, height) = match &v.shows {
        Shown::Vital(pulse) => (NARROW, REST + LINE * pulse.facts.len() as f32),
        Shown::Music(_) => (WIDE, music::HEIGHT),
        Shown::Weather(..) => (WIDE, weather::HEIGHT),
    };
    let (width, height) = (width + 2.0 * RIM, height + 2.0 * RIM);
    let left = (v.x - RIM).min(output as f32 - width).max(0.0).round();
    ((width as u32, height as u32), left as i32)
}

pub fn view<'a, Message: Clone + 'a>(v: &ReadoutView, screen: (u32, u32), on: impl Fn(Hand) -> Message + Clone + 'a) -> Element<'a, Message> {
    let p = &v.palette;
    let (plate, ground) = (ink(p.plate), ink(p.ground));
    let filled = |fill, radius: f32| move |_: &iced::Theme| container::Style {
        background: Some(Background::Color(fill)),
        border: Border { radius: radius.into(), ..Default::default() },
        ..Default::default()
    };
    let inside = match &v.shows {
        Shown::Vital(pulse) => vital(v, pulse),
        Shown::Music(m) => music::view(m, p, screen, on.clone()),
        Shown::Weather(place, report) => weather::view(place, report, p),
    };
    let sheet = container(inside).width(Length::Fill).height(Length::Fill).style(filled(plate, size::CELL));
    let framed = container(sheet).width(Length::Fill).height(Length::Fill).padding(RIM).style(filled(ground, size::CELL + RIM));
    // A pinned one takes the pointer too, or a click on it would be a click
    // on the window below.
    let takes = v.pinned || !matches!(v.cell, Cell::Vital(_));
    stack![mouse_area(framed).on_enter(on(Hand::Over(true))).on_exit(on(Hand::Over(false))), takes.then_some(Hit)].into()
}

fn vital<'a, Message: 'a>(v: &ReadoutView, pulse: &PulseView) -> Element<'a, Message> {
    let p = &v.palette;
    let plain = Font::with_name(type_::TEXT);
    // A name on the left, its value at the right edge.
    let pair = |name: Element<'a, Message>, value: String, color, down: f32| {
        let value = line(value, plain, type_::SMALL, color).wrapping(Wrapping::None);
        let value = container(value).padding(Padding::ZERO.top(down)).width(Length::Fill).align_x(Horizontal::Right).clip(true);
        row![name, value].spacing(size::SPACE_3)
    };
    // 2 less than the design's line: the lettering sits a pixel low in iced.
    let title = line(pulse.name, Font::with_name(type_::LETTERING), (30.0, 38.0), p.ink);
    let facts = pulse.facts.iter().map(|(name, value)| pair(line(*name, plain, type_::SMALL, p.ink_2).into(), value.clone(), p.ink, 0.0).height(LINE).into());
    let inside = Column::new()
        // 11 down, both stand on one line.
        .push(pair(title.into(), pulse.place.clone(), p.ink_2, 11.0).height(48.0))
        .push(container(Graph::beat(0, &pulse.trace, READOUT, level_ink(p, pulse.level), p.slit)).height(77.0))
        .extend(facts);
    container(inside).padding(Padding::from([TOP, SIDE])).into()
}

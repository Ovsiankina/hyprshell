//! The readout above a vital of the bar: its title, a larger heartbeat and
//! what the machine says. It takes no input, and nothing in it moves.

use crate::bar::{ink, line, trace};
use hyprshell_core::theme::{size, text as type_};
use hyprshell_core::view::ReadoutView;
use iced::alignment::Horizontal;
use iced::widget::text::Wrapping;
use iced::widget::{Column, container, row};
use iced::{Background, Border, Element, Font, Length, Padding};

/// The `ground` around the plate, which is the gap to the bar too.
pub const RIM: f32 = 6.0;
/// The plate alone.
pub const WIDTH: f32 = 264.0;
/// One line of facts and the gap above the next.
const LINE: f32 = 22.0;
/// The plate without its lines.
const REST: f32 = 149.0;
const PITCH: f32 = 7.0;

/// The surface: it is as tall as what it has to say.
pub fn height(v: &ReadoutView) -> u32 {
    (REST + LINE * v.facts.len() as f32 + 2.0 * RIM) as u32
}

pub fn view<'a, Message: 'a>(v: &ReadoutView) -> Element<'a, Message> {
    let p = &v.palette;
    let plain = Font::with_name(type_::TEXT);
    // A name on the left, its value at the right edge.
    let pair = |name: Element<'a, Message>, value: String, color, down: f32| {
        let value = line(value, plain, type_::SMALL, color).wrapping(Wrapping::None);
        let value = container(value).padding(Padding::ZERO.top(down)).width(Length::Fill).align_x(Horizontal::Right).clip(true);
        row![name, value].spacing(size::SPACE_3)
    };
    // 2 less than the design's line: the lettering sits a pixel low in iced.
    let title = line(v.name, Font::with_name(type_::LETTERING), (30.0, 38.0), p.ink);
    let facts = v.facts.iter().map(|(name, value)| pair(line(*name, plain, type_::SMALL, p.ink_2).into(), value.clone(), p.ink, 0.0).height(LINE).into());
    let (plate, ground) = (ink(p.plate), ink(p.ground));
    let filled = |fill, radius: f32| move |_: &iced::Theme| container::Style {
        background: Some(Background::Color(fill)),
        border: Border { radius: radius.into(), ..Default::default() },
        ..Default::default()
    };
    let inside = Column::new()
        // 11 down, both stand on one line.
        .push(pair(title.into(), v.place.clone(), p.ink_2, 11.0).height(48.0))
        .push(container(trace(&v.trace, PITCH, ink(p.accent), ink(p.slit))).height(77.0))
        .extend(facts);
    let sheet = container(inside).width(Length::Fill).height(Length::Fill).padding(Padding::from([12.0, 18.0])).style(filled(plate, size::CELL));
    container(sheet).width(Length::Fill).height(Length::Fill).padding(RIM).style(filled(ground, size::CELL + RIM)).into()
}

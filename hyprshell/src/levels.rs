//! The level: the bar bulges in its middle and says what a key, the wheel or
//! another program just changed. It rises from behind the bar, so everything
//! of it is cut at the bar's upper edge, wherever that is at the moment.

use crate::grain::{self, Grain};
use crate::hit::Hit;
use crate::icons;
use crate::lettering::{icon, ink, known_width, width_in, words};
use crate::link::{self, link};
use crate::quads::Quads;
use hyprshell_core::grain::Grid;
use hyprshell_core::osd::{Value, What};
use hyprshell_core::theme::{size, text as type_};
use hyprshell_core::view::LevelView;
use iced::widget::{Row, Space, container, mouse_area, pin, stack, svg};
use iced::{Color, Element, Rectangle, Size};

/// Room for the widest one and its feet, from the edge of the screen up.
pub const SIZE: (u32, u32) = (700, (size::BAR_HEIGHT + HEIGHT) as u32);
const HEIGHT: f32 = 46.0;
/// What stands out at each side of the plate where it meets the bar.
const FOOT: f32 = size::CORNER_X;
/// It leaves this far down, so that the last of it is gone at any bar.
const WAY: f32 = SIZE.1 as f32;
const PAD: (f32, f32) = (20.0, 22.0);
const GAP: f32 = 12.0;
const ICON: f32 = 20.0;
const TITLE: (f32, f32) = type_::HEAD;
const VALUE: (f32, f32) = (20.0, 30.0);
/// Beside dots the name and the number keep their places from one to the next.
const NAME_MIN: f32 = 86.0;
const VALUE_MIN: f32 = 52.0;
/// The hand has this much room around the dots.
const HAND: f32 = 30.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Touch {
    Pointer(bool),
    /// Where along the dots the hand is.
    Slide(f32),
    /// Notches of the wheel, upwards.
    Step(f32),
}

fn name(what: What) -> &'static str {
    match what {
        What::Volume => "volume",
        What::Mic => "mic",
        What::Light => "light",
        What::Gamma => "gamma",
        What::Layout => "layout",
        What::CapsLock => "caps lock",
        What::Charging => "charging",
        What::Power => "power",
        What::GameMode => "game mode",
    }
}

fn picture(what: What, muted: bool) -> &'static [u8] {
    match what {
        What::Volume if muted => icons::MUTE,
        What::Volume => icons::SPEAKER,
        What::Mic if muted => icons::NOMIC,
        What::Mic => icons::MIC,
        What::Light => icons::SUN,
        What::Gamma => icons::CONTRAST,
        What::Layout | What::CapsLock => icons::KEYS,
        What::Charging | What::Power => icons::BOLT,
        What::GameMode => icons::PAD,
    }
}

/// The plate and the two feet it stands on the bar with, as one shape: no seam
/// between them. The plate begins a foot's width from the left.
fn outline(width: f32) -> svg::Handle {
    let (rx, ry) = (size::CORNER_X, size::CORNER_Y);
    let (l, r, h, low) = (FOOT, FOOT + width, HEIGHT, HEIGHT - size::CORNER_Y);
    let path = format!(
        "M0 {h}A{rx} {ry} 0 0 0 {l} {low}V{ry}A{rx} {ry} 0 0 1 {} 0H{}A{rx} {ry} 0 0 1 {r} {ry}V{low}A{rx} {ry} 0 0 0 {} {h}Z",
        l + rx,
        r - rx,
        r + FOOT
    );
    let whole = width + 2.0 * FOOT;
    svg::Handle::from_memory(format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {whole} {h}\"><path d=\"{path}\"/></svg>").into_bytes())
}

pub fn view<'a, Message: Clone + 'a>(v: &LevelView, on_touch: fn(Touch) -> Message) -> Element<'a, Message> {
    let p = &v.palette;
    let (muted, dots) = match v.value {
        Value::Part { at, muted } => (muted, Some(at)),
        _ => (false, None),
    };
    let value = match &v.value {
        Value::Part { muted: true, .. } => "muted".to_string(),
        Value::Part { at, .. } => format!("{:.0}%", at * 100.0),
        Value::On(on) => if *on { "on" } else { "off" }.into(),
        Value::Words(words) => words.clone(),
    };
    let (name_min, value_min) = if dots.is_some() { (NAME_MIN, VALUE_MIN) } else { (0.0, 0.0) };
    let name_width = known_width(name(v.what), type_::LETTERING, TITLE.0).max(name_min);
    let bold = crate::bar::bold();
    let value_width = width_in(&value, bold, VALUE.0).max(value_min);
    let grain = Grain::new(p, v.what as u32, Grid::new(324.0, 4, 6.0, 16.0), dots.unwrap_or_default(), muted);
    let middle: Option<(f32, Element<Message>)> = match v.value {
        Value::Part { .. } => {
            let width = grain.size().width;
            Some((width, grain::slider(grain, HAND, move |to| on_touch(Touch::Slide(to)), move |by| on_touch(Touch::Step(by)))))
        }
        Value::On(on) => Some((link::SIZE.width, link(p, on))),
        Value::Words(_) => None,
    };
    let width = PAD.0 + ICON + GAP + name_width + middle.as_ref().map_or(0.0, |(w, _)| GAP + w) + GAP + value_width + PAD.1;
    let row = Row::new()
        .push(icon(picture(v.what, muted), ICON, ink(p.accent)))
        .push(container(words(name(v.what).into(), type_::LETTERING, TITLE, ink(p.ink))).width(name_width))
        .push(middle.map(|(_, dots)| dots))
        .push(container(words(value, type_::TEXT, VALUE, ink(p.ink)).font(bold)).align_right(value_width))
        .spacing(GAP)
        .align_y(iced::Alignment::Center);
    let row = container(row).center_y(HEIGHT).padding(iced::Padding { left: PAD.0, ..iced::Padding::ZERO });
    let row = mouse_area(row.width(width)).on_enter(on_touch(Touch::Pointer(true))).on_exit(on_touch(Touch::Pointer(false)));

    let color = ink(p.plate);
    let plate = svg(outline(width)).width(width + 2.0 * FOOT).height(HEIGHT).style(move |_, _| svg::Style { color: Some(color) });
    // The bar's edge, from the top of the surface.
    let edge = SIZE.1 as f32 - v.base;
    let (left, top) = ((SIZE.0 as f32 - width) / 2.0, edge - HEIGHT + v.away * WAY);
    // A clipped part must not end with an empty layer.
    let last = Quads { size: Size::new(1.0, 1.0), shapes: vec![(Rectangle::with_size(Size::new(1.0, 1.0)), 0.0, Color::TRANSPARENT)] };
    let inside = stack![
        Space::new().width(SIZE.0 as f32).height(edge),
        pin(plate).x(left - FOOT).y(top),
        stack![pin(row).x(left).y(top)],
        last,
    ];
    // Without a bar below it, it leaves the strip free that brings the bar.
    let free = if v.base > 0.0 { 0.0 } else { 2.0 };
    let hit = if v.open { (width, (edge - top).clamp(0.0, HEIGHT) - free) } else { (0.0, 0.0) };
    stack![container(inside).width(SIZE.0 as f32).height(edge).clip(true), pin(container(Hit).width(hit.0).height(hit.1)).x(left).y(top)].into()
}

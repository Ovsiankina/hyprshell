//! The field of a password: a shape for each letter, on the lock screen and
//! on the permission card. The core says which and how torn
//! (`hyprshell_core::shapes`); it never gets a letter.

use crate::lettering::{faded, faded_rgba, ink, words};
use crate::quads::{Quads, Shape};
use hyprshell_core::Rgba;
use hyprshell_core::shapes::{Glitch, PITCH, ShapeView, caret, shift};
use hyprshell_core::theme::{Palette, text as type_};
use iced::widget::{Space, container, pin, stack, svg};
use iced::{Color, Element, Length, Rectangle, Size};
use std::sync::LazyLock;

/// A shape, and how far a copy of it may lie beside it.
const SHAPE: f32 = 40.0;
const BESIDE: f32 = 20.0;
/// The field.
const HIGH: f32 = 64.0;
/// Where the first shape stands in it.
const FIRST: (f32, f32) = (6.0, 12.0);

macro_rules! shapes {
    ($($name:literal),*) => {
        [$(($name, include_bytes!(concat!("../assets/shapes/", $name, ".svg")).as_slice())),*]
    };
}
static SHAPES: LazyLock<Vec<(&'static str, svg::Handle)>> = LazyLock::new(|| {
    let files: [(&str, &[u8]); 20] = shapes![
        "blob", "splat", "puddle", "drip", "bean", "pair", "trio", "clover", "petal", "slab", "leaf", "tri", "kite", "hex", "star",
        "burst", "arch", "pill", "step", "cross"
    ];
    files.into_iter().map(|(name, bytes)| (name, svg::Handle::from_memory(bytes))).collect()
});

pub fn slab(color: Rgba, w: f32, h: f32) -> Quads {
    let shape: Shape = (Rectangle::with_size(Size::new(w, h)), 0.0, ink(color));
    Quads { size: Size::new(w, h), shapes: vec![shape] }
}

pub fn tinted<'a>(handle: svg::Handle, w: f32, h: f32, color: Color) -> svg::Svg<'a> {
    // The filter takes the color and leaves its alpha.
    svg(handle).width(w).height(h).opacity(color.a).style(move |_, _| svg::Style { color: Some(color) })
}

/// One shape in one held frame: itself, with a red and a cyan copy beside it
/// under it, all three cut to one band. It takes `SHAPE + 2 * BESIDE` across.
fn shape<'a, Message: 'a>(one: &ShapeView, p: &Palette, alpha: f32) -> Element<'a, Message> {
    let Some(handle) = SHAPES.iter().find(|(n, _)| *n == one.name).map(|(_, h)| h.clone()) else { return Space::new().into() };
    let Glitch { red, cyan, top, bottom } = one.glitch;
    let (cut, band) = ((SHAPE * top).round(), (SHAPE * (1.0 - top - bottom)).round().max(0.0));
    let copy = |color: Rgba, by: f32| pin(tinted(handle.clone(), SHAPE, SHAPE, faded(color, alpha))).x(BESIDE + by).y(-cut);
    let mut all = stack![Space::new().width(SHAPE + 2.0 * BESIDE).height(band)];
    if cyan != 0.0 {
        all = all.push(copy(p.glitch_cyan, cyan));
    }
    if red != 0.0 {
        all = all.push(copy(p.glitch_red, red));
    }
    // The shape itself is the last layer, and it is never empty.
    let all = all.push(copy(p.accent_fill, 0.0));
    pin(container(all).width(SHAPE + 2.0 * BESIDE).height(band).clip(true)).y(cut).into()
}

/// The row of shapes, from `BESIDE` left of its first place.
fn row<'a, Message: 'a>(all: &[ShapeView], fit: usize, p: &Palette, alpha: f32) -> Element<'a, Message> {
    let by = shift(all.len(), fit);
    let mut row = stack![Space::new().width(Length::Fill).height(SHAPE)];
    for one in all {
        row = row.push(pin(shape(one, p, alpha)).x(one.x + by));
    }
    pin(row).x(FIRST.0 - BESIDE).y(FIRST.1).into()
}

/// How many shapes fit into a field this wide.
pub fn fit(width: f32) -> usize {
    ((width - FIRST.0) / PITCH).floor().max(1.0) as usize
}

/// The field, `width` wide and cut there: a row that is longer than `fit`
/// moves left. `placeholder` stands in it while it is empty.
pub fn field<'a, Message: 'a>(all: &[ShapeView], fit: usize, on: Option<&str>, has_caret: bool, width: f32, p: &Palette, alpha: f32) -> Element<'a, Message> {
    let mut letters = stack![Space::new().width(Length::Fill).height(HIGH)];
    if let Some(placeholder) = on {
        letters = letters.push(pin(words(placeholder.to_string(), type_::DOTS, type_::QUIET, faded(p.ink_2, alpha))).x(18.0).y(12.0));
    }
    letters = letters.push(row(all, fit, p, alpha));
    if has_caret {
        letters = letters.push(pin(slab(faded_rgba(p.accent, alpha), 3.0, 38.0)).x(FIRST.0 + caret(all.len(), fit)).y(13.0));
    }
    // The last layer of a clipped part is never empty (iced 0.14 `Stack::merge`).
    let letters = letters.push(slab(Rgba { a: 0.0, ..p.plate }, 1.0, 1.0));
    container(letters).width(width).height(HIGH).clip(true).into()
}

/// Shapes that break up, over the same field: nothing moves them.
pub fn broken<'a, Message: 'a>(all: &[ShapeView], fit: usize, width: f32, p: &Palette) -> Element<'a, Message> {
    match all.is_empty() {
        true => Space::new().into(),
        false => container(row(all, fit, p, 1.0)).width(width).height(HIGH).clip(true).into(),
    }
}

//! Words on the sheet: the design's faces and sizes, how wide a text is, and
//! the small shapes that go with them.

use crate::plate::Plate;
use hyprshell_core::Rgba;
use hyprshell_core::theme::size;
use iced::advanced::graphics::text::Paragraph;
use iced::advanced::text::{Paragraph as _, Shaping, Text};
use iced::widget::svg;
use iced::widget::text::{LineHeight, Wrapping};
use iced::{Color, Font, Size};
use std::cell::RefCell;
use std::collections::HashMap;

pub const CROSS: &[u8] = include_bytes!("../assets/icons/cross.svg");
/// Its side; the button around it is 30.
pub const CROSS_SIZE: f32 = 17.0;

/// One line of text. It does not wrap.
pub fn words<'a>(words: String, font: &'static str, (size, height): (f32, f32), color: Color) -> iced::widget::Text<'a> {
    iced::widget::text(words)
        .font(Font::with_name(font))
        .size(size)
        .line_height(LineHeight::Absolute(height.into()))
        .wrapping(Wrapping::None)
        .color(color)
}

pub fn icon<'a>(bytes: &'static [u8], side: f32, color: Color) -> iced::widget::Svg<'a> {
    // The filter takes the color and leaves its alpha.
    svg(svg::Handle::from_memory(bytes))
        .width(side)
        .height(side)
        .opacity(color.a)
        .style(move |_, _| svg::Style { color: Some(color) })
}

/// How wide a line of text is.
pub fn width_of(words: &str, font: &'static str, size: f32) -> f32 {
    width_in(words, Font::with_name(font), size)
}

/// [`width_of`] in a weight of its own.
pub fn width_in(words: &str, font: Font, size: f32) -> f32 {
    Paragraph::with_text(Text {
        content: words,
        bounds: Size::INFINITE,
        size: size.into(),
        line_height: LineHeight::default(),
        font,
        align_x: Default::default(),
        align_y: iced::alignment::Vertical::Top,
        shaping: Shaping::Auto,
        wrapping: Wrapping::None,
    })
    .min_width()
}

/// [`width_of`] for a view, which asks for the same few words every frame.
pub fn known_width(words: &str, font: &'static str, size: f32) -> f32 {
    thread_local!(static KNOWN: RefCell<HashMap<(String, &'static str, u32), f32>> = RefCell::default());
    KNOWN.with_borrow_mut(|known| {
        // shortcut: forgets all of them at once, count uses if it shows in a profile.
        if known.len() > 500 {
            known.clear();
        }
        *known.entry((words.to_string(), font, size.to_bits())).or_insert_with(|| width_of(words, font, size))
    })
}

/// A row, a chip, a button: the small ellipse on every corner.
pub fn chip(slot: u32, color: Rgba) -> Plate {
    Plate { slot, color, radii: small(), inset: [0.0; 4], slits: [[0.0; 2]; 2], ring: 0.0 }
}

pub fn small() -> [[f32; 2]; 4] {
    [[size::CORNER_SM_X, size::CORNER_SM_Y]; 4]
}

pub fn faded_rgba(c: Rgba, by: f32) -> Rgba {
    Rgba { a: c.a * by, ..c }
}

pub fn faded(c: Rgba, by: f32) -> Color {
    ink(faded_rgba(c, by))
}

pub fn ink(c: Rgba) -> Color {
    Color::from_rgba(c.r, c.g, c.b, c.a)
}

//! Words on the sheet: the design's faces and sizes, how wide a text is, and
//! the small shapes that go with them.

use crate::face::Face;
use crate::plate::Plate;
use hyprshell_core::Rgba;
use hyprshell_core::theme::{Palette, size, text as type_};
use iced::advanced::graphics::text::Paragraph;
use iced::advanced::text::{Paragraph as _, Shaping, Text};
use iced::widget::{Space, container, pin, stack, svg, text_input};
use iced::widget::text::{LineHeight, Wrapping};
use iced::{Border, Color, Element, Font, Size};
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

/// One line of code: the system's monospace in the design's `code` style. It
/// stands on `well`, in `on_well` or `on_well_2`.
#[allow(dead_code)]
pub fn code<'a>(words: String, color: Color) -> iced::widget::Text<'a> {
    iced::widget::text(words)
        .font(Font::MONOSPACE)
        .size(type_::CODE.0)
        .line_height(LineHeight::Absolute(type_::CODE.1.into()))
        .wrapping(Wrapping::None)
        .color(color)
}

/// A small tab on `swirl-3`: uppercase, the letters a little apart. iced has no
/// letter spacing, so each is a widget.
pub fn caption<'a, Message: Clone + 'a>(text: &str, slot: u32, p: &Palette) -> Element<'a, Message> {
    let letters = text.to_uppercase().chars().map(|c| words(c.to_string(), type_::TEXT, type_::CAPTION, ink(p.on_swirl_3)).into()).collect::<Vec<_>>();
    let line = container(iced::widget::Row::with_children(letters).spacing(0.6)).padding(iced::Padding::from([1.0, 12.0]));
    Face::new(line).plate(chip(slot, p.swirl[2])).into()
}

pub const OUTLINE: f32 = 4.0;

/// A word with a thick outline, as a chosen one has. iced has no text stroke:
/// it is the word on a square of places under itself, 4 to each side and close
/// enough to leave no gap between its strokes, and once more on top. It is
/// [`OUTLINE`] wider than the word on both sides.
pub fn outlined<'a, Message: 'a>(word: &'static str, at: (f32, f32), color: Color, fill: Color) -> Element<'a, Message> {
    let (across, down) = ((-4..=4).map(|x| x as f32), [-4.0, -2.0, 0.0, 2.0, 4.0]);
    // A stack takes the size of its first layer, and cuts the others to it.
    let mut layers = stack![Space::new().width(known_width(word, type_::LETTERING, at.0) + 2.0 * OUTLINE).height(at.1)];
    for (dx, dy) in across.flat_map(|dx| down.map(|dy| (dx, dy))) {
        layers = layers.push(pin(words(word.into(), type_::LETTERING, at, fill)).x(OUTLINE + dx).y(dy));
    }
    layers.push(pin(words(word.into(), type_::LETTERING, at, color)).x(OUTLINE)).into()
}

/// A field that has the keyboard, with quiet words in it while it is empty.
/// iced gives a field one font for both, so they are a text of their own.
/// `at` is the size and the height of what is typed.
#[allow(clippy::too_many_arguments)]
pub fn field<'a, Message: Clone + 'a>(
    p: &Palette,
    id: &'static str,
    value: &str,
    quiet: &'static str,
    quiet_size: (f32, f32),
    at: (f32, f32),
    width: f32,
    secure: bool,
    on_input: impl Fn(String) -> Message + 'a,
    on_submit: Message,
) -> Element<'a, Message> {
    let (text, selection) = (ink(p.ink), faded(p.accent_fill, 0.3));
    let height = at.1;
    let input = text_input("", value)
        .id(id)
        .secure(secure)
        .on_input(on_input)
        .on_submit(on_submit)
        .font(Font::with_name(type_::TEXT))
        .size(at.0)
        .line_height(LineHeight::Absolute(height.into()))
        .padding(0)
        .width(width)
        .style(move |_, _| text_input::Style {
            background: Color::TRANSPARENT.into(),
            border: Border::default(),
            icon: text,
            placeholder: text,
            value: text,
            selection,
        });
    // Always there, or the field would lose its place in the tree, and the
    // keyboard with it, at the first letter.
    let quiet = if value.is_empty() { quiet } else { "" };
    let quiet = container(words(quiet.into(), type_::DOTS, quiet_size, ink(p.ink_2))).center_y(height);
    // The caret is a quad: it needs a layer above the plate.
    stack![Space::new().width(width).height(height), quiet, input].into()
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

/// The shell's fonts, for a test that measures words. In every such test, or
/// they come while another one measures.
#[cfg(test)]
pub fn load_fonts() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let mut fonts = iced::advanced::graphics::text::font_system().write().unwrap();
        fonts.load_font(include_bytes!("../assets/fonts/SlateGrid-Regular.ttf").as_slice().into());
        fonts.load_font(include_bytes!("../assets/fonts/GemunuLibre-Regular.ttf").as_slice().into());
    });
}

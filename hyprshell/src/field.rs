//! The test field of step 1: a bare text field that holds the keyboard.
//! Step 4 replaces it with the launcher.

use hyprshell_core::Rgba;
use hyprshell_core::theme::{size, text as type_};
use hyprshell_core::view::FieldView;
use iced::widget::{container, text_input};
use iced::{Background, Border, Color, Element, Font, Length};

/// Logical pixels. The surface is anchored to the top with `MARGIN`.
pub const SIZE: (u32, u32) = (480, 64);
pub const MARGIN: u32 = 120;
/// The widget to focus as soon as the surface opens.
pub const ID: &str = "field";

pub fn view<'a, Message: Clone + 'a>(v: &FieldView, on_input: impl Fn(String) -> Message + 'a) -> Element<'a, Message> {
    let p = v.palette.clone();
    let field = text_input("type here", &v.text)
        .id(ID)
        .on_input(on_input)
        .font(Font::with_name(type_::TEXT))
        .size(type_::BODY.0)
        .padding(size::SPACE_4)
        .style(move |_, _| text_input::Style {
            background: Background::Color(ink(p.plate)),
            border: Border { color: ink(p.accent), width: 2.0, radius: size::CELL.into() },
            icon: ink(p.ink),
            placeholder: ink(p.ink_2),
            value: ink(p.ink),
            selection: ink(p.slit),
        });
    container(field).center_y(Length::Fill).into()
}

fn ink(c: Rgba) -> Color {
    Color::from_rgba(c.r, c.g, c.b, c.a)
}

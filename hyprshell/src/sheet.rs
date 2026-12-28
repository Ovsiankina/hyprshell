//! The test surface of step 0: the sheet and the paint. A ground card, a
//! plate with a double slit, two swirls and a line in each typeface. Step 3
//! replaces it with the frame of the side panels.

use crate::plate::Plate;
use crate::swirl::Swirl;
use hyprshell_core::Rgba;
use hyprshell_core::config::SwirlMode;
use hyprshell_core::theme::{size, text as type_};
use hyprshell_core::view::SheetView;
use iced::font::{Family, Weight};
use iced::widget::text::LineHeight;
use iced::widget::{column, container, pin, shader, stack, text};
use iced::{Color, Element, Font, Length};

/// Logical pixels. The surface is anchored to the top left with `MARGIN`.
pub const SIZE: (u32, u32) = (440, 300);
pub const MARGIN: u32 = 24;

const FRAME: f32 = size::SPACE_3;
const STRIP: f32 = size::SPACE_5;
const BELOW: f32 = FRAME + STRIP + FRAME;
const SEED: f32 = 12.0;

pub fn view<'a, Message: 'a>(v: &SheetView) -> Element<'a, Message> {
    let p = &v.palette;
    let (w, h) = (SIZE.0 as f32, SIZE.1 as f32);
    let big = [size::CORNER_X, size::CORNER_Y];
    let none = [0.0; 2];
    let column_x = w - FRAME - size::COLUMN_WIDTH;
    let plate_w = column_x - FRAME - FRAME;
    let below_h = h - BELOW - FRAME;

    let screen = v.swirl == SwirlMode::Screen;
    let (out_w, out_h) = (v.output.0 as f32, v.output.1 as f32);
    // Per panel the eye sits inside the surface; per screen it is the middle
    // of the output and every window shows its own part of one pattern.
    // shortcut: assumes no other surface's exclusive zone pushes this one
    // away from the corner; read the position from the compositor when a
    // real panel needs it.
    let (offset, eye) = if screen { (MARGIN as f32, [out_w / 2.0, out_h / 2.0]) } else { (0.0, [w * 0.7, h * 0.4]) };
    let swirl = |slot, x: f32, y: f32, radii| Swirl {
        slot,
        phase: v.phase + SEED,
        origin: [x + offset, y + offset],
        eye,
        diagonal: out_w.hypot(out_h),
        units: 30.0,
        radii,
        inset: [0.0; 4],
        inks: p.swirl,
        dim: p.swirl_dim,
        half: screen,
    };
    let plate = |slot, color, radii, slits| Plate { slot, color, radii, inset: [0.0; 4], slits };
    let line = |words: &'static str, font: Font, (size, height): (f32, f32), color: Rgba| {
        text(words).font(font).size(size).line_height(LineHeight::Absolute(height.into())).color(ink(color))
    };
    let semibold = Font { family: Family::Name(type_::TEXT), weight: Weight::Semibold, ..Font::DEFAULT };

    stack![
        shader(plate(0, p.ground, [big; 4], [[0.0; 2]; 2])).width(Length::Fill).height(Length::Fill),
        pin(shader(swirl(0, FRAME, FRAME, [big, big, none, big])).width(w - 2.0 * FRAME).height(STRIP)).x(FRAME).y(FRAME),
        pin(shader(swirl(1, column_x, BELOW, [big, none, big, none])).width(size::COLUMN_WIDTH).height(below_h))
            .x(column_x)
            .y(BELOW),
        pin(stack![
            // The double slit a plate hangs off its frame through.
            shader(plate(1, p.plate, [big, none, none, big], [[plate_w - 21.0, size::SPACE_1], [plate_w - 15.0, size::SPACE_1]]))
                .width(plate_w)
                .height(below_h),
            container(column![
                line("slate menu", Font::with_name(type_::LETTERING), type_::TITLE, p.ink),
                line("loading", Font::with_name(type_::DOTS), type_::QUIET, p.ink),
                line("the sheet and the paint", Font::with_name(type_::TEXT), type_::BODY, p.ink),
                line("gemunu libre 600", semibold, type_::SMALL, p.ink_2),
            ])
            .padding(size::SPACE_4),
        ])
        .x(FRAME)
        .y(BELOW),
    ]
    .into()
}

fn ink(c: Rgba) -> Color {
    Color::from_rgba(c.r, c.g, c.b, c.a)
}

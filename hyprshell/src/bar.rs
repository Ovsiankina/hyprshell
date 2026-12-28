//! The bottom bar: a strip of the sheet with small square cells that never
//! move, and two low windows onto the paint between them.

use crate::swirl::Swirl;
use hyprshell_core::Rgba;
use hyprshell_core::config::SwirlMode;
use hyprshell_core::theme::{Palette, size, text as type_};
use hyprshell_core::view::BarView;
use iced::alignment::Vertical;
use iced::widget::text::LineHeight;
use iced::widget::{Space, container, responsive, row, shader, stack, text};
use iced::{Background, Color, Element, Font, Length, Padding};

pub const HEIGHT: u32 = size::BAR_HEIGHT as u32;

/// The gap at both ends of the bar.
const EDGE: f32 = 8.0;
/// Padding left and right inside a cell.
const PAD: f32 = 8.0;
/// The workspaces cell, in the exact centre.
const CENTRE: f32 = 200.0;
/// A swirl window sits this far below the top of the bar and is flush with
/// the bottom.
const WINDOW_TOP: f32 = 7.0;
/// Field units across the output's diagonal, for these thin windows.
const UNITS: f32 = 74.0;

pub fn view<'a, Message: 'a>(v: &BarView) -> Element<'a, Message> {
    let p = &v.palette;
    let title = container(line("desktop", Font::with_name(type_::LETTERING), type_::HEAD, p.ink))
        .padding(Padding::ZERO.left(4.0).right(4.0))
        .center_y(Length::Fill);
    let clock = cell(
        p,
        row![
            // The lettering sits a pixel low next to plain text.
            container(line(v.time.clone(), Font::with_name(type_::LETTERING), type_::MENU_XS, p.ink))
                .padding(Padding::ZERO.top(1.0)),
            line(v.date.clone(), Font::with_name(type_::TEXT), type_::BAR, p.ink_2),
        ]
        .spacing(7.0),
    );

    // The cells are there from the first frame and gone at once; only the
    // sheet and the windows move.
    let left = row![v.cells.then_some(title), window(v, 0, [0.2, 0.4], 18.0)]
        .spacing(size::SPACE_2)
        .padding(Padding::ZERO.left(EDGE));
    let right = row![v.cells.then_some(clock), window(v, 1, [0.72, 0.6], 39.0)]
        .spacing(size::SPACE_2)
        .padding(Padding::ZERO.right(EDGE));
    let plate = ink(p.plate);
    let sheet = container(Space::new())
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| container::Style { background: Some(Background::Color(plate)), ..Default::default() });

    stack![
        container(sheet).padding(Padding::ZERO.top(v.rise * size::BAR_HEIGHT)),
        row![
            left.width(Length::FillPortion(1)).height(Length::Fill),
            Space::new().width(CENTRE),
            right.width(Length::FillPortion(1)).height(Length::Fill),
        ]
        .spacing(size::SPACE_2),
    ]
    .into()
}

/// A cell: `ground` on the bar's `plate`, the same shape everywhere.
fn cell<'a, Message: 'a>(p: &Palette, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    let ground = ink(p.ground);
    container(
        container(content)
            .height(size::CELL_HEIGHT)
            .padding(Padding::ZERO.left(PAD).right(PAD))
            .align_y(Vertical::Center)
            .style(move |_| container::Style {
                background: Some(Background::Color(ground)),
                border: iced::Border { radius: size::CELL.into(), ..Default::default() },
                ..Default::default()
            }),
    )
    .center_y(Length::Fill)
    .into()
}

/// A window onto the paint. It takes whatever width the cells leave.
fn window<'a, Message: 'a>(v: &BarView, slot: u32, eye: [f32; 2], seed: f32) -> Element<'a, Message> {
    let Some(mode) = v.swirl else {
        return Space::new().width(Length::Fill).into();
    };
    let (out_w, out_h) = (v.output.0 as f32, v.output.1 as f32);
    let bar_h = size::BAR_HEIGHT;
    let screen = mode == SwirlMode::Screen;
    let small = [size::CORNER_SM_X, size::CORNER_SM_Y];
    let swirl = Swirl {
        slot,
        // One pattern for the whole screen has one moment too.
        phase: v.phase + if screen { 31.0 } else { seed },
        origin: if screen { [0.0, out_h - bar_h] } else { [0.0; 2] },
        eye: if screen { [out_w / 2.0, out_h / 2.0] } else { [out_w * eye[0], bar_h * eye[1]] },
        diagonal: out_w.hypot(out_h),
        units: UNITS,
        radii: [small, small, [0.0; 2], [0.0; 2]],
        inset: [0.0; 4],
        inks: v.palette.swirl,
        dim: v.palette.swirl_dim,
        half: screen,
    };
    let (wide, drop) = (v.wide, v.drop * bar_h);
    // The window opens outward from the middle of its bottom edge, and
    // leaves downward. Its width is only known once it is laid out.
    let opening = responsive(move |size| {
        let inset = [(wide * size.height).max(drop).min(size.height), wide * size.width / 2.0, 0.0, wide * size.width / 2.0];
        shader(Swirl { inset, ..swirl.clone() }).width(Length::Fill).height(Length::Fill).into()
    });
    container(container(opening).width(Length::Fill).height(bar_h - WINDOW_TOP))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_y(Vertical::Bottom)
        .into()
}

fn line<'a>(words: impl text::IntoFragment<'a>, font: Font, (size, height): (f32, f32), color: Rgba) -> iced::widget::Text<'a> {
    text(words).font(font).size(size).line_height(LineHeight::Absolute(height.into())).color(ink(color))
}

fn ink(c: Rgba) -> Color {
    Color::from_rgba(c.r, c.g, c.b, c.a)
}

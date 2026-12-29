//! An outer corner of the desktop: while the pointer is held there the paint
//! wells out of it, and the name of what it opens stands beside it. At rest
//! nothing is drawn and only the outermost pixels feel the pointer.

use crate::edge::notches;
use crate::hit::Hit;
use crate::lettering::{ink, known_width, small, words};
use crate::plate::Plate;
use crate::swirl::{Paint, Swirl};
use hyprshell_core::config::SwirlMode;
use hyprshell_core::edges::CornerAt;
use hyprshell_core::side::Side;
use hyprshell_core::theme::text as type_;
use hyprshell_core::view::CornerView;
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{Tree, Widget};
use iced::widget::{Space, container, mouse_area, pin, shader, stack};
use iced::{Element, Length, Rectangle, Renderer, Size, Theme, mouse};
use iced_wgpu::primitive::Renderer as _;

/// The full quarter of paint on its sheet, and the name beside it.
pub const SIZE: (u32, u32) = (280, 99);
const SHEET: Size = Size::new(150.0, 96.0);
const PAINT: Size = Size::new(138.0, 84.0);
/// What feels the pointer at rest.
const REST: Size = Size::new(6.0, 6.0);
const NAME_AT: (f32, f32) = (158.0, 10.0);
const NAME_PAD: f32 = 14.0;
const NAME_HEIGHT: f32 = 32.0;
const RING: f32 = 3.0;
const UNITS: f32 = 60.0;

pub fn view<'a, Message: Clone + 'a>(
    at: CornerAt,
    v: Option<&CornerView>,
    on_pointer: impl Fn(bool) -> Message,
    on_press: Message,
    wheel: Option<impl Fn(f32) -> Message + 'a>,
) -> Element<'a, Message> {
    let (w, h) = (SIZE.0 as f32, SIZE.1 as f32);
    let held = v.is_some_and(|v| v.held);
    // At the bottom the cells of the bar lie under the paint: they stay to be clicked.
    let felt = if held && !at.bottom { SHEET } else { REST };
    // From the outer edges inwards.
    let x = |from: f32, width: f32| if at.side == Side::Left { from } else { w - from - width };
    let y = |from: f32, height: f32| if at.bottom { h - from - height } else { from };
    let mut area = mouse_area(Space::new().width(felt.width).height(felt.height)).on_enter(on_pointer(true)).on_exit(on_pointer(false)).on_press(on_press);
    if let Some(wheel) = wheel {
        area = area.on_scroll(move |delta| wheel(notches(delta)));
    }
    let mut page = stack![Space::new().width(w).height(h)];
    if let Some(v) = v.filter(|v| v.fill > 0.01) {
        page = page.push(Element::new(Well::of(v)));
    }
    if let Some(v) = v.filter(|v| v.held) {
        let p = &v.palette;
        let width = known_width(v.name, type_::LETTERING, type_::HEAD.0) + 2.0 * NAME_PAD;
        let plate = |slot, color, ring| Plate { slot, color, radii: small(), inset: [0.0; 4], slits: [[0.0; 2]; 2], ring };
        let ring = shader(plate(1, p.ground, 0.0)).width(width + 2.0 * RING).height(NAME_HEIGHT + 2.0 * RING);
        page = page
            .push(pin(ring).x(x(NAME_AT.0 - RING, width + 2.0 * RING)).y(y(NAME_AT.1 - RING, NAME_HEIGHT + 2.0 * RING)))
            .push(pin(shader(plate(2, p.plate, 0.0)).width(width).height(NAME_HEIGHT)).x(x(NAME_AT.0, width)).y(y(NAME_AT.1, NAME_HEIGHT)))
            .push(pin(container(words(v.name.into(), type_::LETTERING, type_::HEAD, ink(p.ink))).center_x(width).padding([3.0, 0.0])).x(x(NAME_AT.0, width)).y(y(NAME_AT.1, NAME_HEIGHT)));
    }
    // The area is always the last but one, so that it keeps what it knows of
    // the pointer.
    stack![page, pin(stack![area, Hit]).x(x(0.0, felt.width)).y(y(0.0, felt.height))].into()
}

/// Two ellipses around the corner, of which the edges of the surface leave a
/// quarter: a radius of the shaders reaches no further than half their size.
struct Well {
    sheet: (Rectangle, Plate),
    paint: (Rectangle, Paint),
}

impl Well {
    fn of(v: &CornerView) -> Self {
        let (left, bottom) = (v.at.side == Side::Left, v.at.bottom);
        let corner = [if left { 0.0 } else { SIZE.0 as f32 }, if bottom { SIZE.1 as f32 } else { 0.0 }];
        let around = |size: Size| Rectangle {
            x: corner[0] - size.width,
            y: corner[1] - size.height,
            width: 2.0 * size.width,
            height: 2.0 * size.height,
        };
        let (sheet, paint) = (SHEET * v.fill, PAINT * v.fill);
        let plate = Plate { slot: 0, color: v.palette.plate, radii: [[sheet.width, sheet.height]; 4], inset: [0.0; 4], slits: [[0.0; 2]; 2], ring: 0.0 };
        let screen = v.swirl == SwirlMode::Screen;
        let (out_w, out_h) = (v.size.0 as f32, v.size.1 as f32);
        let swirl = Swirl {
            slot: 0,
            phase: v.phase + if screen { 31.0 } else { 40.0 + f32::from(if left { b'l' } else { b'r' }) },
            origin: if screen { [if left { 0.0 } else { out_w - SIZE.0 as f32 }, if bottom { out_h - SIZE.1 as f32 } else { 0.0 }] } else { [0.0; 2] },
            // In the corner, and the pattern grows with the quarter.
            eye: if screen { [out_w / 2.0, out_h / 2.0] } else { corner },
            diagonal: out_w.hypot(out_h) * if screen { 1.0 } else { v.fill },
            units: UNITS,
            radii: [[paint.width, paint.height]; 4],
            inset: [0.0; 4],
            inks: v.palette.swirl,
            dim: v.palette.swirl_dim,
            half: screen,
        };
        Self { sheet: (around(sheet), plate), paint: (around(paint), swirl.into()) }
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Well {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn draw(&self, _: &Tree, renderer: &mut Renderer, _: &Theme, _: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, _: &Rectangle) {
        let at = layout.position() - iced::Point::ORIGIN;
        renderer.draw_primitive(self.sheet.0 + at, self.sheet.1.clone());
        renderer.draw_primitive(self.paint.0 + at, self.paint.1.clone());
    }
}

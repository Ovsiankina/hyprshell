//! A handful of flat shapes drawn as quads: the dots of a heartbeat, the
//! dots of the workspaces. One widget instead of a widget per dot.

use hyprshell_core::theme::size;
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::{Tree, Widget};
use iced::{Border, Color, Element, Length, Rectangle, Size, mouse};

/// A rectangle inside the widget, its corner radius and its color.
pub type Shape = (Rectangle, f32, Color);

pub struct Quads {
    pub size: Size,
    pub shapes: Vec<Shape>,
}

impl<Message, Theme, Renderer: renderer::Renderer> Widget<Message, Theme, Renderer> for Quads {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.size.width), Length::Fixed(self.size.height))
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &Renderer, _limits: &layout::Limits) -> layout::Node {
        layout::Node::new(self.size)
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let at = layout.bounds().position();
        for (rect, radius, color) in &self.shapes {
            let bounds = Rectangle { x: at.x + rect.x, y: at.y + rect.y, ..*rect };
            renderer.fill_quad(
                // Not snapped to whole pixels: a dot of 2.5px must stay round.
                Quad { bounds, border: Border { radius: (*radius).into(), ..Border::default() }, snap: false, ..Quad::default() },
                *color,
            );
        }
    }
}

/// What stands on an edge flares out into it: a hollow corner beside each of
/// its two sides, down to `bottom`. One bar for each column of pixels, and all
/// of them reach in to the side: bars side by side show seams at a fractional
/// scale. So `color` must be opaque.
pub fn flare(left: f32, right: f32, bottom: f32, (rx, ry): (f32, f32), color: Color) -> Vec<Shape> {
    let bars = |step: usize| {
        let hollow = ry * (1.0 - ((step as f32 + 0.5) / rx).min(1.0).powi(2)).sqrt();
        let width = rx - step as f32;
        [left - width, right - 1.0].map(|x| (Rectangle { x, y: hollow, width: width + 1.0, height: bottom - hollow }, 0.0, color))
    };
    (0..rx.ceil() as usize).flat_map(bars).collect()
}

/// As large as the round corners.
pub const CORNER: (f32, f32) = (size::CORNER_X, size::CORNER_Y);

/// The same for what hangs from the edge above it.
pub fn flare_up(left: f32, right: f32, color: Color) -> Vec<Shape> {
    let turned = |(rect, radius, color): Shape| (Rectangle { y: size::CORNER_Y - rect.y - rect.height, ..rect }, radius, color);
    flare(left, right, size::CORNER_Y, CORNER, color).into_iter().map(turned).collect()
}

/// A column of dots as tall as what stands beside it: a quote's left edge.
/// The dots are 6 wide and the gaps about as much, as a browser spreads a
/// dotted border.
pub struct Rail(pub Color);

const DOT: f32 = 6.0;

impl<Message, Theme, Renderer: renderer::Renderer> Widget<Message, Theme, Renderer> for Rail {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(DOT), Length::Fill)
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(Size::new(DOT, limits.max().height))
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let at = layout.bounds();
        let gaps = ((at.height - DOT) / (2.0 * DOT)).round().max(1.0);
        for i in 0..=gaps as u32 {
            let bounds = Rectangle { x: at.x, y: at.y + i as f32 * (at.height - DOT) / gaps, width: DOT, height: DOT };
            renderer.fill_quad(Quad { bounds, border: Border { radius: (DOT / 2.0).into(), ..Border::default() }, snap: false, ..Quad::default() }, self.0);
        }
    }
}

impl<'a, Message, Theme, Renderer: renderer::Renderer> From<Rail> for Element<'a, Message, Theme, Renderer> {
    fn from(rail: Rail) -> Self {
        Element::new(rail)
    }
}

impl<'a, Message, Theme, Renderer: renderer::Renderer> From<Quads> for Element<'a, Message, Theme, Renderer> {
    fn from(quads: Quads) -> Self {
        Element::new(quads)
    }
}

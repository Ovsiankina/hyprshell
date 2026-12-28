//! A handful of flat shapes drawn as quads: the dots of a heartbeat, the
//! dots of the workspaces. One widget instead of a widget per dot.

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

impl<'a, Message, Theme, Renderer: renderer::Renderer> From<Quads> for Element<'a, Message, Theme, Renderer> {
    fn from(quads: Quads) -> Self {
        Element::new(quads)
    }
}

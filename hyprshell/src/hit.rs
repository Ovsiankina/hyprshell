//! Where a surface takes the pointer. A surface that holds one of these
//! takes clicks only inside them; everywhere else they fall through to
//! whatever is below. Lay it over a control in a `stack!`.

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{Operation, Tree, Widget};
use iced::{Element, Length, Rectangle, Size, mouse};
use iced_exwlshell::{InputRegionActions, IntoRegionAction};

pub struct Hit;

impl<Message, Theme, Renderer: renderer::Renderer> Widget<Message, Theme, Renderer> for Hit {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn draw(
        &self,
        _tree: &Tree,
        _renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
    }

    // The runtime collects these after every update and hands the sum to
    // the compositor as the surface's input region.
    fn operate(&mut self, _tree: &mut Tree, layout: Layout<'_>, _renderer: &Renderer, operation: &mut dyn Operation) {
        let bounds = layout.bounds();
        if let Ok(add) = bounds.to_add() {
            operation.custom(None, bounds, &mut InputRegionActions(vec![add]));
        }
    }
}

impl<'a, Message, Theme, Renderer: renderer::Renderer> From<Hit> for Element<'a, Message, Theme, Renderer> {
    fn from(hit: Hit) -> Self {
        Element::new(hit)
    }
}

//! Something with plates behind it: a row, a button, a plate with what is on
//! it. Some plates are always there, some only under the pointer. All of it
//! is one layer, where a `stack!` would open one per plate.
//!
//! A control that arrives is drawn above its place and drops into it. It
//! takes input at its place from the first frame.

use crate::plate::Plate;
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell};
use iced::widget::shader;
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector, mouse};

/// A control drops this far into place.
const DROP: f32 = 14.0;

pub struct Face<'a, Message> {
    /// The content first, then the plates.
    parts: Vec<Element<'a, Message>>,
    /// How many of the plates are always there.
    still: usize,
    on_press: Option<Message>,
    on_right_press: Option<Message>,
    drop: f32,
}

impl<'a, Message: Clone + 'a> Face<'a, Message> {
    pub fn new(content: impl Into<Element<'a, Message>>) -> Self {
        Self { parts: vec![content.into()], still: 0, on_press: None, on_right_press: None, drop: 0.0 }
    }

    /// A plate that is always there. Call it before `hover`.
    pub fn plate(mut self, plate: Plate) -> Self {
        self.still += 1;
        self.parts.push(shader(plate).into());
        self
    }

    /// A plate that is there while the pointer is.
    pub fn hover(mut self, plate: Plate) -> Self {
        self.parts.push(shader(plate).into());
        self
    }

    pub fn on_press(mut self, message: Option<Message>) -> Self {
        self.on_press = message;
        self
    }

    pub fn on_right_press(mut self, message: Option<Message>) -> Self {
        self.on_right_press = message;
        self
    }

    /// How far above its place it still is, 1 to 0; at 1 it is not there yet.
    pub fn drop(mut self, drop: f32) -> Self {
        self.drop = drop;
        self
    }
}

impl<Message: Clone> Widget<Message, Theme, Renderer> for Face<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<bool>()
    }

    /// Whether the pointer is over it.
    fn state(&self) -> tree::State {
        tree::State::new(false)
    }

    fn children(&self) -> Vec<Tree> {
        self.parts.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.parts);
    }

    fn size(&self) -> Size<Length> {
        self.parts[0].as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        // A plate that slides over the edge of the surface keeps its size: it
        // must not be laid out anew in what is left of the room.
        let mut max = limits.max();
        if let Length::Fixed(width) = self.size().width {
            max.width = max.width.max(width);
        }
        let limits = layout::Limits::new(limits.min(), max);
        let content = self.parts[0].as_widget_mut().layout(&mut tree.children[0], renderer, &limits);
        layout::Node::with_children(content.size(), vec![content])
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        self.parts[0].as_widget_mut().operate(&mut tree.children[0], content(layout), renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.parts[0].as_widget_mut().update(
            &mut tree.children[0],
            event,
            content(layout),
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
        let is = cursor.is_over(layout.bounds());
        let over = tree.state.downcast_mut::<bool>();
        if std::mem::replace(over, is) != is && self.parts.len() > 1 + self.still {
            shell.request_redraw();
        }
        if !is || shell.is_event_captured() {
            return;
        }
        let message = match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => &self.on_press,
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => &self.on_right_press,
            _ => return,
        };
        if let Some(message) = message {
            shell.publish(message.clone());
            shell.capture_event();
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.parts[0].as_widget().mouse_interaction(&tree.children[0], content(layout), cursor, viewport, renderer)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        if self.drop >= 1.0 {
            return;
        }
        let up = DROP * self.drop;
        let shown = if cursor.is_over(layout.bounds()) { self.parts.len() } else { 1 + self.still };
        let draw = |renderer: &mut Renderer| {
            for (plate, tree) in self.parts.iter().zip(&tree.children).take(shown).skip(1) {
                plate.as_widget().draw(tree, renderer, theme, style, layout, cursor, viewport);
            }
            self.parts[0].as_widget().draw(&tree.children[0], renderer, theme, style, content(layout), cursor, viewport);
        };
        match up {
            0.0 => draw(renderer),
            _ => renderer.with_translation(Vector::new(0.0, -up), draw),
        }
    }
}

fn content(layout: Layout<'_>) -> Layout<'_> {
    layout.children().next().expect("a face has its content")
}

impl<'a, Message: Clone + 'a> From<Face<'a, Message>> for Element<'a, Message> {
    fn from(face: Face<'a, Message>) -> Self {
        Element::new(face)
    }
}

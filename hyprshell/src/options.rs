//! The rows of an options menu, 32 high: a name on the left, a value on the
//! right. So far the slider: a dashed line with a `0` as its knob.

use crate::face::Face;
use crate::lettering::{chip, ink, words};
use hyprshell_core::controls::Line;
use hyprshell_core::theme::{Palette, text as type_};
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell};
use iced::alignment::{Horizontal, Vertical};
use iced::widget::{Space, container, row};
use iced::{Border, Color, Element, Event, Length, Rectangle, Renderer, Size, Theme, mouse};

pub const ROW: f32 = 32.0;
const PAD: f32 = 12.0;
/// The knob, and one dash of the line.
const KNOB: (f32, f32) = (10.0, 18.0);
const MARK: f32 = 6.0;
const PITCH: f32 = 9.85;
/// What a touchpad scrolls for one step, as much as a notch of a wheel.
pub const NOTCH: f32 = 15.0;

/// `light -----0---- 70%`, with the widths of the name's column and of the
/// dashed line. `held` is the one the arrow keys move.
pub fn slider<'a, Message: Clone + 'a>(
    p: &Palette,
    slot: u32,
    (name, left, dash): (&str, f32, f32),
    line: &Line,
    held: bool,
    on_slide: impl Fn(f32) -> Message + 'a,
    on_step: impl Fn(f32) -> Message + 'a,
) -> Face<'a, Message> {
    let small = |text: String| words(text, type_::TEXT, type_::SMALL, ink(p.ink_2));
    let end: Element<'a, Message> = match line {
        Line::At { at, text, .. } => row![
            self::dash(p, dash, *at, on_slide, on_step),
            container(small(text.clone())).width(Length::Fill).align_x(Horizontal::Right),
        ]
        .align_y(Vertical::Center)
        .into(),
        Line::Loading => words("loading".into(), type_::DOTS, type_::QUIET_SM, ink(p.ink)).into(),
        Line::Words(why) => small((*why).into()).into(),
    };
    let name = container(words(name.into(), type_::TEXT, type_::OPTION, ink(p.ink))).width(left);
    let moves = matches!(line, Line::At { .. });
    let row = row![name, end].padding([0.0, PAD]).height(ROW).width(Length::Fill).align_y(Vertical::Center);
    let face = Face::new(row);
    match (moves, held) {
        (true, true) => face.plate(chip(slot, p.plate_hi)),
        (true, false) => face.hover(chip(slot, p.plate_hi)),
        _ => face,
    }
}

/// The dashed line alone, with its knob `at` 0 to 1.
pub fn dash<'a, Message: 'a>(
    p: &Palette,
    width: f32,
    at: f32,
    on_slide: impl Fn(f32) -> Message + 'a,
    on_step: impl Fn(f32) -> Message + 'a,
) -> Element<'a, Message> {
    Dash { width, at, ink: ink(p.ink), accent: ink(p.accent), on_slide: Box::new(on_slide), on_step: Box::new(on_step) }.into()
}

struct Dash<'a, Message> {
    width: f32,
    at: f32,
    ink: Color,
    accent: Color,
    on_slide: Box<dyn Fn(f32) -> Message + 'a>,
    on_step: Box<dyn Fn(f32) -> Message + 'a>,
}

#[derive(Default)]
struct Hand {
    down: bool,
    /// Scrolled so far towards the next step.
    scrolled: f32,
}

impl<Message> Widget<Message, Theme, Renderer> for Dash<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Hand>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Hand::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.width), Length::Fixed(ROW - 2.0))
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &Renderer, _limits: &layout::Limits) -> layout::Node {
        layout::Node::new(Size::new(self.width, ROW - 2.0))
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let Event::Mouse(event) = event else { return };
        let hand = tree.state.downcast_mut::<Hand>();
        let bounds = layout.bounds();
        let over = cursor.is_over(bounds);
        // The hand holds the knob until it lets go, wherever it moves.
        let along = cursor.position().map(|at| ((at.x - bounds.x) / bounds.width).clamp(0.0, 1.0));
        match (event, along) {
            (mouse::Event::ButtonPressed(mouse::Button::Left), Some(to)) if over => {
                hand.down = true;
                shell.publish((self.on_slide)(to));
            }
            (mouse::Event::CursorMoved { .. }, Some(to)) if hand.down => shell.publish((self.on_slide)(to)),
            (mouse::Event::ButtonReleased(mouse::Button::Left), _) if hand.down => hand.down = false,
            (mouse::Event::WheelScrolled { delta }, _) if over => {
                hand.scrolled += match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y,
                    mouse::ScrollDelta::Pixels { y, .. } => y / NOTCH,
                };
                let steps = hand.scrolled.trunc();
                hand.scrolled -= steps;
                if steps != 0.0 {
                    shell.publish((self.on_step)(steps));
                }
            }
            _ => return,
        }
        shell.capture_event();
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        match cursor.is_over(layout.bounds()) || tree.state.downcast_ref::<Hand>().down {
            true => mouse::Interaction::ResizingHorizontally,
            false => mouse::Interaction::None,
        }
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
        let b = layout.bounds();
        let knob = self.at * (b.width - KNOB.0);
        let mut quad = |x: f32, y: f32, size: (f32, f32), border: Border, color: Color| {
            let bounds = Rectangle { x: b.x + x, y: b.y + y, width: size.0, height: size.1 };
            renderer.fill_quad(Quad { bounds, border, ..Quad::default() }, color);
        };
        let marks = ((b.width - MARK) / PITCH).round();
        for i in 0..=marks as u32 {
            let x = i as f32 * (b.width - MARK) / marks;
            if x + MARK > knob - 1.0 && x < knob + KNOB.0 + 1.0 {
                continue;
            }
            match x < knob - 3.0 {
                true => quad(x, 13.0, (MARK, 4.0), Border::default(), self.accent),
                false => quad(x, 14.0, (MARK, 2.0), Border::default(), self.ink),
            }
        }
        let ring = Border { color: self.ink, width: 2.0, radius: (KNOB.0 / 2.0).into() };
        quad(knob, 6.0, KNOB, ring, Color::TRANSPARENT);
    }
}

impl<'a, Message: 'a> From<Dash<'a, Message>> for Element<'a, Message> {
    fn from(dash: Dash<'a, Message>) -> Self {
        // A layer of its own: the quads of a layer lie under its plates.
        iced::widget::stack![Space::new().width(dash.width).height(ROW - 2.0), Element::new(dash)].into()
    }
}

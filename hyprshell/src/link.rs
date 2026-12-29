//! The mark of a switch: two dots that join while it is on.

use hyprshell_core::Rgba;
use hyprshell_core::motion::{EASE, Tween};
use hyprshell_core::theme::Palette;
use iced::advanced::layout::{self, Layout};
use iced::advanced::svg::{Handle, Renderer as _, Svg};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, renderer};
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, mouse, window};
use std::time::{Duration, Instant};

pub const SIZE: Size = Size::new(30.0, 14.0);
/// Not a control's time: the design lets the dots take a quarter of a second.
const JOIN_MS: u64 = 250;
const FRAME: Duration = Duration::from_micros(8333);

pub fn link<'a, Message: 'a>(p: &Palette, on: bool) -> Element<'a, Message> {
    Element::new(Link { on, apart: p.slit, joined: p.accent })
}

struct Link {
    on: bool,
    apart: Rgba,
    joined: Rgba,
}

struct Join {
    since: Instant,
    at: Tween,
    now: Duration,
}

fn aim(on: bool) -> f32 {
    f32::from(u8::from(on))
}

impl<Message> Widget<Message, Theme, Renderer> for Link {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Join>()
    }

    /// One that appears is as it is: only a change moves.
    fn state(&self) -> tree::State {
        tree::State::new(Join { since: Instant::now(), at: Tween::still(aim(self.on)), now: Duration::ZERO })
    }

    fn size(&self) -> Size<Length> {
        Size::new(SIZE.width.into(), SIZE.height.into())
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, _: &layout::Limits) -> layout::Node {
        layout::Node::new(SIZE)
    }

    fn update(&mut self, tree: &mut Tree, event: &Event, _: Layout<'_>, _: mouse::Cursor, _: &Renderer, _: &mut dyn Clipboard, shell: &mut Shell<'_, Message>, _: &Rectangle) {
        let Event::Window(window::Event::RedrawRequested(now)) = event else { return };
        let join = tree.state.downcast_mut::<Join>();
        join.now = now.saturating_duration_since(join.since);
        if join.at.target() != aim(self.on) {
            join.at.retarget(aim(self.on), join.now, 0, crate::grain::pace(JOIN_MS), EASE);
        }
        if join.at.running(join.now) {
            shell.request_redraw_at(*now + FRAME);
        }
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, _: &Theme, _: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, _: &Rectangle) {
        let join = tree.state.downcast_ref::<Join>();
        let on = join.at.value(join.now);
        let mut draw = |bytes: &'static [u8], color: Rgba, opacity: f32| {
            if opacity > 0.0 {
                // The filter takes the color and leaves its alpha.
                let svg = Svg::new(Handle::from_memory(bytes)).color(crate::lettering::ink(color)).opacity(color.a * opacity);
                renderer.draw_svg(svg, layout.bounds(), layout.bounds());
            }
        };
        if on < 1.0 {
            draw(include_bytes!("../assets/icons/unlinked.svg"), self.apart, 1.0);
        }
        draw(include_bytes!("../assets/icons/linked.svg"), self.joined, on);
    }
}

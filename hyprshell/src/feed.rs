//! The feed at the bottom left of the wallpaper: lines nobody has to read. The
//! time is in the accent, the rest in a gray that can just be read.

use hyprshell_core::Rgba;
use hyprshell_core::feed::{self, LINE, SIZE};
use hyprshell_core::view::WallView;
use iced::widget::text::{LineHeight, Wrapping};
use iced::widget::{column, container, pin, row, text};
use iced::{Color, Element, Font};
use std::fmt::{Debug, Write};
use tracing::field::{Field, Visit};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::layer::Context;

/// Of `ink-2`: 2.3 to 1 on the ground by day, 3 to 1 at night. The gray of the
/// dots has 1.1 and cannot be read this small.
const QUIET: f32 = 0.55;

pub fn view<'a, Message: 'a>(v: &WallView) -> Option<Element<'a, Message>> {
    let ([x, y, w, h], rows) = feed::area(&v.base, v.output)?;
    let count = v.feed.len();
    let lines = v.feed.iter().enumerate().map(|(i, line)| {
        let left = feed::strength(count - 1 - i, rows);
        let word = |words: String, color: Rgba, left: f32| {
            text(words)
                .font(Font::MONOSPACE)
                .size(SIZE)
                .line_height(LineHeight::Absolute(LINE.into()))
                .wrapping(Wrapping::None)
                .color(Color::from_rgba(color.r, color.g, color.b, color.a * left))
        };
        row![word(format!("[{}] ", line.time), v.palette.accent, left), word(line.text.to_string(), v.palette.ink_2, left * QUIET)].into()
    });
    Some(pin(container(column(lines)).width(w).height(h).align_bottom(h).clip(true)).x(x).y(y).into())
}

/// Passes what the shell logs on to the feed.
pub struct Said;

impl<S: Subscriber> Layer<S> for Said {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        struct Words(String);
        impl Visit for Words {
            fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
                if field.name() == "message" {
                    let _ = write!(self.0, "{value:?}");
                }
            }
        }
        if *event.metadata().level() <= Level::INFO {
            let mut words = Words(String::new());
            event.record(&mut words);
            feed::logged(&words.0, *event.metadata().level() <= Level::WARN);
        }
    }
}

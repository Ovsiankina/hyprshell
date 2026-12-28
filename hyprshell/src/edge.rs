//! Surfaces that only feel the pointer: the strip along the bottom edge that
//! brings the bar back, and the corners that open the side panels. Nothing is
//! drawn on them.

use crate::hit::Hit;
use crate::options::NOTCH;
use iced::mouse::ScrollDelta;
use iced::widget::{Space, mouse_area, stack};
use iced::{Element, Length};

/// How high the strip is: Quickshell's `hoverRegionWidth`.
pub const STRIP: u32 = 2;

/// Notches, upwards.
pub fn notches(delta: ScrollDelta) -> f32 {
    match delta {
        ScrollDelta::Lines { y, .. } => y,
        ScrollDelta::Pixels { y, .. } => y / NOTCH,
    }
}

pub fn view<'a, Message: Clone + 'a>(
    enter: Message,
    exit: Option<Message>,
    wheel: Option<impl Fn(f32) -> Message + 'a>,
) -> Element<'a, Message> {
    let mut area = mouse_area(Space::new().width(Length::Fill).height(Length::Fill)).on_enter(enter);
    if let Some(exit) = exit {
        area = area.on_exit(exit);
    }
    if let Some(wheel) = wheel {
        area = area.on_scroll(move |delta| wheel(notches(delta)));
    }
    stack![area, Hit].into()
}

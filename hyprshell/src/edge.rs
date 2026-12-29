//! Surfaces that only feel the pointer: the strip along the bottom edge that
//! brings the bar back, the corners that open the side panels, and the rest of
//! the screen beside what is pinned above the bar. Nothing is drawn on them.

use crate::hit::Hit;
use crate::options::NOTCH;
use iced::mouse::ScrollDelta;
use iced::widget::{Space, column, mouse_area, row, stack};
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

/// Everything beside a menu or a readout that hangs over the bar: a press there
/// closes it. A readout was there before this surface, which then lies on top:
/// it leaves out the `hole` along the bottom edge, from the left so far, so
/// wide and so high.
pub fn away<'a, Message: Clone + 'a>(close: Message, hole: Option<(f32, f32, f32)>) -> Element<'a, Message> {
    let area = |width: Length| -> Element<'a, Message> {
        let area = mouse_area(Space::new().width(Length::Fill).height(Length::Fill));
        let area = area.on_press(close.clone()).on_right_press(close.clone()).on_middle_press(close.clone());
        stack![area, Hit].width(width).into()
    };
    let (left, width, height) = hole.unwrap_or_default();
    let beside = row![area(left.into()), Space::new().width(width), area(Length::Fill)].height(height);
    column![area(Length::Fill), beside].into()
}

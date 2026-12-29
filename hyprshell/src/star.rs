//! The star on a window that gets the focus: four long arms, and hardly a body.

use crate::lettering::ink;
use crate::shapes::tinted;
use hyprshell_core::star::{SIZE, StarView};
use iced::widget::{container, svg};
use iced::{Element, Length};
use std::sync::LazyLock;

/// Needles, drawn at twice their size: 2 px wide halfway, and a body of 5.
static STAR: LazyLock<svg::Handle> = LazyLock::new(|| {
    let path = "M90 0Q92 78 95 85Q102 88 180 90Q102 92 95 95Q92 102 90 180Q88 102 85 95Q78 92 0 90Q78 88 85 85Q88 78 90 0Z";
    svg::Handle::from_memory(format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 180 180\"><path d=\"{path}\"/></svg>").into_bytes())
});

pub fn view<'a, Message: 'a>(v: &StarView) -> Element<'a, Message> {
    // Whole and even: its middle stays on the same pixel.
    let size = (v.size * SIZE as f32 / 2.0).ceil() * 2.0;
    container(tinted(STAR.clone(), size, size, ink(v.color))).center(Length::Fill).into()
}

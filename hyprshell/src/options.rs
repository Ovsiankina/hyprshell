//! The rows of an options menu, 32 high: a name on the left, a value on the
//! right. So far the slider: rows of small dots that grow into one bar
//! (`grain.rs`).

use crate::face::Face;
use crate::grain::{self, Grain};
use crate::lettering::{chip, ink, words};
use crate::link::link;
use hyprshell_core::controls::Line;
use hyprshell_core::grain::Grid;
use hyprshell_core::theme::{Palette, text as type_};
use iced::alignment::{Horizontal, Vertical};
use iced::widget::{container, row};
use iced::{Element, Length};

pub const ROW: f32 = 32.0;
const PAD: f32 = 12.0;
/// What a touchpad scrolls for one step, as much as a notch of a wheel.
pub const NOTCH: f32 = 15.0;

/// `light ::::::::.. 70%`, with the widths of the name's column and of the
/// room for the dots, which take as many whole columns of it as fit. `held`
/// is the one the arrow keys move. `slot` is the row's plate and its dots.
pub fn slider<'a, Message: Clone + 'a>(
    p: &Palette,
    slot: u32,
    (name, left, dots): (&str, f32, f32),
    line: &Line,
    held: bool,
    on_slide: impl Fn(f32) -> Message + 'a,
    on_step: impl Fn(f32) -> Message + 'a,
) -> Face<'a, Message> {
    let small = |text: String| words(text, type_::TEXT, type_::SMALL, ink(p.ink_2));
    let end: Element<'a, Message> = match line {
        Line::At { at, text, muted, .. } => row![
            self::dots(p, slot, dots, *at, *muted, on_slide, on_step),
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

/// The value of a row that is on or off.
pub fn switch<'a, Message: 'a>(p: &Palette, on: bool) -> Element<'a, Message> {
    let word = words(if on { "on" } else { "off" }.into(), type_::TEXT, type_::OPTION, ink(p.ink));
    row![link(p, on), word].spacing(8.0).align_y(Vertical::Center).into()
}

/// The dots of a row alone, as a control: as many columns as fit into
/// `width`, reaching `at` 0 to 1.
pub fn dots<'a, Message: 'a>(
    p: &Palette,
    slot: u32,
    width: f32,
    at: f32,
    muted: bool,
    on_slide: impl Fn(f32) -> Message + 'a,
    on_step: impl Fn(f32) -> Message + 'a,
) -> Element<'a, Message> {
    grain::slider(Grain::new(p, slot, Grid::row(width), at, muted), ROW - 2.0, on_slide, on_step)
}

/// The dots under the name the dashed line had, for the one slider of the
/// lock, which is a process of its own: slot 0, never muted.
pub fn dash<'a, Message: 'a>(
    p: &Palette,
    width: f32,
    at: f32,
    on_slide: impl Fn(f32) -> Message + 'a,
    on_step: impl Fn(f32) -> Message + 'a,
) -> Element<'a, Message> {
    dots(p, 0, width, at, false, on_slide, on_step)
}

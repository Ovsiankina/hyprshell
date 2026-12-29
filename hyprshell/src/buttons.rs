//! The buttons of a panel: all the same height and as wide as their words
//! need. A row of them shares out what is left. One that is on is filled; one
//! that has a menu of its own has an arrow at its end, and a right click.

use crate::face::Face;
use crate::lettering::{chip, faded, icon, ink, known_width, small, words};
use crate::plate::Plate;
use crate::quads::Quads;
use hyprshell_core::Rgba;
use hyprshell_core::notify::fit;
use hyprshell_core::theme::{Palette, size, text as type_};
use iced::alignment::Vertical;
use iced::widget::{Space, column, container, row, stack};
use iced::{Element, Length, Rectangle, Size};

pub const HEIGHT: f32 = 46.0;
pub const GAP: f32 = size::SPACE_2;
const PAD: f32 = 9.0;
const ICON: f32 = 16.0;
const ICON_GAP: f32 = 8.0;
/// The arrow with the slit before it.
const MORE: f32 = 28.0;
const SLIT: f32 = 2.0;
const RING: f32 = 3.0;
const NAME: (f32, f32) = (18.0, 19.0);
const LINE: (f32, f32) = (15.0, 17.0);
/// The second line of a button that is on.
const LINE_ON: f32 = 0.86;
/// The color samples of `Under::Inks`.
const DOT: f32 = 13.0;
const DOT_GAP: f32 = 3.0;
/// Slots each button uses.
pub const SLOTS: u32 = 3;

const NEXT: &[u8] = include_bytes!("../assets/icons/next.svg");

/// The second line of a button.
#[derive(Clone)]
pub enum Under {
    Words(String),
    Inks([Rgba; 4]),
}

pub struct Button<Message> {
    pub icon: Option<&'static [u8]>,
    pub name: &'static str,
    pub under: Option<Under>,
    pub on: bool,
    pub on_press: Message,
    /// It has an arrow then.
    pub on_menu: Option<Message>,
    /// How far above its place it still is, 1 to 0.
    pub drop: f32,
}

impl<Message> Button<Message> {
    /// Everything but the words.
    fn around(&self, pad: f32) -> f32 {
        let icon = if self.icon.is_some() { ICON + ICON_GAP } else { 0.0 };
        let more = if self.on_menu.is_some() { MORE } else { 0.0 };
        2.0 * pad + icon + more
    }

    fn name_width(&self) -> f32 {
        known_width(self.name, type_::TEXT, NAME.0)
    }

    fn under_width(&self) -> f32 {
        match &self.under {
            None => 0.0,
            Some(Under::Words(line)) => known_width(line, type_::TEXT, LINE.0),
            Some(Under::Inks(_)) => 4.0 * DOT + 3.0 * DOT_GAP,
        }
    }
}

/// How wide each button of a row is, from what it has around its words, its
/// name and its second line. What is left is shared; what is missing comes
/// off the second lines, never off a name.
fn widths(all: &[(f32, f32, f32)], width: f32) -> Vec<f32> {
    let n = all.len() as f32;
    let room = width - GAP * (n - 1.0);
    let left = room - all.iter().map(|(around, name, line)| around + name.max(*line)).sum::<f32>();
    let extra: f32 = all.iter().map(|(_, name, line)| (line - name).max(0.0)).sum();
    all.iter()
        .map(|(around, name, line)| {
            let part = if left < 0.0 && extra > 0.0 { (line - name).max(0.0) / extra } else { 1.0 / n };
            around + name.max(*line) + left * part
        })
        .collect()
}

/// One row of buttons. It uses `SLOTS` plates for each, from `slot` on.
pub fn buttons<'a, Message: Clone + 'a>(p: &Palette, slot: u32, width: f32, all: Vec<Button<Message>>) -> Element<'a, Message> {
    let needs: Vec<_> = all.iter().map(|b| (b.around(PAD), b.name_width(), b.under_width())).collect();
    let faces = all.into_iter().zip(widths(&needs, width)).enumerate().map(|(i, (b, w))| button(p, slot + i as u32 * SLOTS, w, PAD, b).into());
    iced::widget::Row::with_children(faces).spacing(GAP).into()
}

/// The same as wide as their words and no wider, and how wide that is.
pub fn spaced<'a, Message: Clone + 'a>(p: &Palette, slot: u32, pad: f32, all: Vec<Button<Message>>) -> (f32, Element<'a, Message>) {
    let widths: Vec<f32> = all.iter().map(|b| b.around(pad) + b.name_width().max(b.under_width())).collect();
    let whole = widths.iter().sum::<f32>() + GAP * (all.len() as f32 - 1.0);
    let faces = all.into_iter().zip(widths).enumerate().map(|(i, (b, w))| button(p, slot + i as u32 * SLOTS, w, pad, b).into());
    (whole, iced::widget::Row::with_children(faces).spacing(GAP).into())
}

fn button<'a, Message: Clone + 'a>(p: &Palette, slot: u32, width: f32, pad: f32, b: Button<Message>) -> Face<'a, Message> {
    let (fill, on, line_on) = match b.on {
        true => (p.accent_fill, ink(p.on_accent), faded(p.on_accent, LINE_ON)),
        false => (p.ground, ink(p.ink), ink(p.ink_2)),
    };
    // A hair more: taking away what was added does not give the same number.
    let room = width - b.around(pad) + 0.01;
    let main_w = width - if b.on_menu.is_some() { MORE } else { 0.0 };
    // The two parts share the corners of the button, and a ring has its own.
    let light = |slot: u32, first: bool, last: bool| match b.on {
        true => Plate { ring: RING, ..chip(slot, p.on_accent) },
        false => {
            let [corner, ..] = small();
            let at = |is: bool| if is { corner } else { [0.0; 2] };
            Plate { radii: [at(first), at(last), at(last), at(first)], ..chip(slot, p.plate_hi) }
        }
    };
    let under: Option<Element<'a, Message>> = b.under.map(|under| match under {
        Under::Words(line) => {
            let line = fit(&line, room, 1, "…", |s| known_width(s, type_::TEXT, LINE.0)).pop().unwrap_or_default();
            words(line, type_::TEXT, LINE, line_on).into()
        }
        Under::Inks(inks) => {
            let dots = inks.iter().enumerate().flat_map(|(i, c)| {
                let x = i as f32 * (DOT + DOT_GAP);
                let dot = |inset: f32| Rectangle { x: x + inset, y: 2.0 + inset, width: DOT - 2.0 * inset, height: DOT - 2.0 * inset };
                [(dot(0.0), DOT / 2.0, ink(p.ink_2)), (dot(1.0), DOT / 2.0 - 1.0, ink(*c))]
            });
            let size = Size::new(4.0 * DOT + 3.0 * DOT_GAP, LINE.1);
            // A layer of its own: the quads of a layer lie under its plates.
            stack![Space::new().width(size.width).height(size.height), Quads { size, shapes: dots.collect() }].into()
        }
    });
    // The browser puts two lines a pixel higher.
    let words_pad = iced::Padding::ZERO.bottom(if under.is_some() { 2.0 } else { 0.0 });
    let main = row![b.icon.map(|i| icon(i, ICON, on)), column![words(b.name.into(), type_::TEXT, NAME, on), under].padding(words_pad)]
        .spacing(ICON_GAP)
        .padding([0.0, pad])
        .width(main_w)
        .height(HEIGHT)
        .align_y(Vertical::Center);
    let main = Face::new(main).hover(light(slot + 1, true, b.on_menu.is_none())).on_press(Some(b.on_press));
    let more = b.on_menu.clone().map(|open| {
        let arrow = container(icon(NEXT, ICON, on)).padding(iced::Padding::ZERO.left(SLIT)).center(HEIGHT).width(MORE);
        // The slit is a line of the plate the button lies on.
        let slit = stack![arrow, container(Space::new()).width(SLIT).height(Length::Fill).style({
            let color = ink(p.plate);
            move |_| container::Style { background: Some(color.into()), ..Default::default() }
        })];
        Face::new(slit).hover(light(slot + 2, false, true)).on_press(Some(open))
    });
    Face::new(row![main, more]).plate(chip(slot, fill)).on_right_press(b.on_menu).drop(b.drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_shares_what_is_left_and_takes_what_is_missing_from_the_second_lines() {
        // Internet and bluetooth, as the reference measures them.
        let w = widths(&[(70.0, 50.2, 30.0), (70.0, 61.4, 25.0)], 320.0);
        assert!((w[0] - 151.4).abs() < 0.05 && (w[1] - 162.6).abs() < 0.05, "{w:?}");
        let long = widths(&[(70.0, 50.0, 300.0), (70.0, 60.0, 25.0)], 320.0);
        assert_eq!(long, [184.0, 130.0]);
    }
}

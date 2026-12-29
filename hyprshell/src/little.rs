//! A little menu of the control or the color menu: a plate over the panel with a header, a
//! list whose rows open to their actions, and the buttons that end it.

use crate::face::Face;
use crate::lettering::{self, CROSS_SIZE, chip, faded, field, icon, ink, known_width, words};
use crate::options::{self, slider};
use crate::plate::Plate;
use crate::quads::Quads;
use hyprshell_core::controls::Slider;
use hyprshell_core::little::{Choice, Hand, LittleView, OptionView, RowView, Secret};
use hyprshell_core::notify::fit;
use hyprshell_core::Rgba;
use hyprshell_core::theme::{Palette, size, text as type_};
use iced::alignment::Vertical;
use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::{Column, Row, Space, column, container, opaque, row, scrollable, stack};
use iced::{Color, Element, Length, Padding, Radians, Rectangle, Size};

/// The password field of the open row.
pub const FIELD: &str = "password";
/// The one for the new name of a preset.
pub const NAME_FIELD: &str = "preset";

/// From the top of the panel, and how much of the panel's height it leaves.
pub const TOP: f32 = 220.0;
const LEAVES: f32 = 240.0;
/// The ground around the plate.
pub const RING: f32 = 6.0;
const WIDTH: f32 = 320.0;
const TEXT: f32 = 12.0;
const CROSS: f32 = 30.0;
const PAD: Padding = Padding { top: 10.0, right: 32.0, bottom: 12.0, left: 8.0 };
const HEADER: f32 = 44.0;
/// The dots of a scan: their line, one of them, how far apart, how many are
/// lit at once.
const SCAN: (f32, f32) = (296.0, 7.0);
const SCAN_BELOW: f32 = 6.0;
const DOT: f32 = 5.0;
const PITCH: f32 = 9.0;
const LIT: u32 = 7;
const FOOTER: f32 = 44.0;
const ICON: f32 = 16.0;
const NAME: (f32, f32) = (20.0, 22.0);
const LINE: (f32, f32) = (16.0, 18.0);
/// The second line of a row that is on.
const LINE_ON: f32 = 0.86;
const RING_ON: f32 = 3.0;
/// The room for the name of an option, for one that has a narrow value, and for
/// one whose value is a sentence.
const NAMES: (f32, f32, f32) = (162.0, 222.0, 84.0);
const APART: f32 = 12.0;
const ACT: (f32, f32) = (20.0, 30.0);

/// Slots of the plates.
const SLOT: u32 = 600;
const OPTION_SLOT: u32 = 700;
const ROW_SLOT: u32 = 1000;
const ROW_SLOTS: u32 = 6;
/// Never more actions on a row than this.
const _: () = assert!(ROW_SLOTS == 4 + 2);
/// The colors of a preset: one of them, the gap between two, and the gap
/// between those that are not of a kind.
const SWATCH: Size = Size::new(30.0, 14.0);
const BETWEEN: (f32, f32) = (4.0, 12.0);
const SWATCHES: f32 = 20.0;

/// As wide as the plate `hung`, with the ring around it: put it `RING` up and
/// left of its place. `height` is the panel's.
pub fn view<'a, Message: Clone + 'a>(
    p: &Palette,
    v: &LittleView,
    hung: Plate,
    height: f32,
    on: impl Fn(Hand) -> Message + Copy + 'a,
    on_slider: impl Fn(Slider, bool, f32) -> Message + Copy + 'a,
) -> Element<'a, Message> {
    let drop = |i: usize| v.drops.get(i).copied().unwrap_or(0.0);
    let title = words(v.title.into(), type_::LETTERING, type_::TITLE, ink(p.ink));
    let cross = container(icon(lettering::CROSS, CROSS_SIZE, ink(p.accent))).center(CROSS);
    let cross = Face::new(cross).hover(chip(SLOT + 2, p.plate_hi)).on_press(Some(on(Hand::Back)));
    let header = row![title, Space::new().width(Length::Fill), cross]
        .padding(Padding { left: TEXT, right: 4.0, bottom: 4.0, ..Padding::ZERO })
        .height(HEADER)
        .align_y(Vertical::Center);
    let header = Face::new(header).drop(drop(0));

    let mut part = 0;
    let mut next = || {
        part += 1;
        drop(part)
    };
    let mut body: Vec<Element<'a, Message>> = Vec::new();
    if let Some((which, line)) = &v.slider {
        let which = *which;
        let (slide, step) = (move |to| on_slider(which, true, to), move |by| on_slider(which, false, by));
        body.push(slider(p, SLOT + 5, (which.name(), 84.0, 164.0), line, false, slide, step).drop(next()).into());
    }
    if let Some(quiet) = v.quiet {
        let quiet = words(quiet.into(), type_::DOTS, type_::QUIET, ink(p.ink_2));
        body.push(Face::new(container(quiet).padding([0.0, TEXT])).drop(next()).into());
    }
    let mut n = 0;
    for (title, rows) in &v.groups {
        if let Some(title) = title {
            let title = words((*title).into(), type_::LETTERING, type_::HEAD, ink(p.ink));
            body.push(Face::new(container(title).padding(Padding { top: 8.0, right: TEXT, bottom: 2.0, left: TEXT })).drop(next()).into());
        }
        let list = rows.iter().map(|r| {
            n += 1;
            device(p, ROW_SLOT + (n - 1) * ROW_SLOTS, r, on).drop(next()).into()
        });
        body.push(Column::with_children(list).spacing(2.0).into());
    }
    for (i, option) in v.options.iter().enumerate() {
        if option.apart {
            body.push(Space::new().height(APART).into());
        }
        body.push(self::option(p, OPTION_SLOT + i as u32, option, on).drop(next()).into());
    }
    if let Some(small) = v.small {
        let small = words(small.into(), type_::TEXT, type_::SMALL, ink(p.ink_2));
        body.push(Face::new(container(small).padding(Padding { top: 8.0, right: TEXT, bottom: 2.0, left: TEXT })).drop(next()).into());
    }
    let fixed = PAD.top + HEADER + FOOTER + PAD.bottom + if v.scan.is_some() { SCAN.1 + SCAN_BELOW } else { 0.0 } + if v.save.is_some() { FOOTER } else { 0.0 };
    let body = scrollable(Column::with_children(body)).direction(Direction::Vertical(Scrollbar::hidden())).width(WIDTH);
    let body = container(body).max_height((height - LEAVES - fixed).max(0.0));

    let button = |i: u32, name: &str, hand: Hand, back: usize| {
        let word = container(words(name.into(), type_::LETTERING, type_::MENU_SM, ink(p.accent))).padding([2.0, 6.0]);
        let drop = v.drops.len().checked_sub(back).map_or(0.0, drop);
        Face::new(word).hover(chip(SLOT + 3 + i, p.plate_hi)).on_press(Some(on(hand))).drop(drop)
    };
    let again = v.scan.map(|_| button(0, "scan", Hand::Scan, 2));
    let save = v.save.map(|can| match can {
        true => button(0, "save as preset", Hand::SavePreset, 2),
        // Nothing to do: dimmed, and no light under the pointer.
        false => {
            let word = words("save as preset".into(), type_::LETTERING, type_::MENU_SM, faded(p.accent, 0.45));
            Face::new(container(word).padding([2.0, 6.0])).drop(v.drops.len().checked_sub(2).map_or(0.0, drop))
        }
    });
    let footer = row![again, Space::new().width(Length::Fill), button(1, "done", Hand::Back, 1)]
        .padding(Padding { top: 10.0, right: 8.0, bottom: 0.0, left: 8.0 })
        .height(FOOTER);
    // Too long to stand beside `done`.
    let save = save.map(|save| container(save).padding(Padding { top: 10.0, left: 8.0, ..Padding::ZERO }).height(FOOTER));

    let scan = v.scan.map(|at| dots(p, at));
    let all = column![header, scan, body, save, footer].width(WIDTH);
    let plate = Face::new(container(all).padding(PAD).width(WIDTH + PAD.left + PAD.right)).plate(Plate { slot: SLOT + 1, ..hung });
    let grown = hung.radii.map(|r| if r == [0.0; 2] { r } else { r.map(|r| r + RING) });
    let ring = Plate { slot: SLOT, color: p.ground, radii: grown, slits: [[0.0; 2]; 2], ..hung };
    let wide = WIDTH + PAD.left + PAD.right + 2.0 * RING;
    opaque(Face::new(container(plate).padding(RING).width(wide)).plate(ring))
}

/// The panel under a little menu: dimmed, and a click on it goes back.
pub fn dim<'a, Message: Clone + 'a>(p: &Palette, v: &LittleView, (w, h): (f32, f32), on: impl Fn(Hand) -> Message + Copy + 'a) -> Element<'a, Message> {
    let color: Color = faded(p.ground, 0.72 * (1.0 - v.dim));
    let slab = container(Space::new()).width(w).height(h).style(move |_| container::Style { background: Some(color.into()), ..Default::default() });
    opaque(Face::new(slab).on_press(Some(on(Hand::Back))))
}

fn dots<'a, Message: 'a>(p: &Palette, at: Option<u32>) -> Element<'a, Message> {
    let size = Size::new(SCAN.0, SCAN.1);
    let shapes = (0..(SCAN.0 / PITCH).ceil() as u32).map(|i| {
        // They come in on the left and leave on the right.
        let lit = at.is_some_and(|at| i < at && i + LIT >= at);
        let dot = Rectangle { x: i as f32 * PITCH + (PITCH - DOT) / 2.0, y: (SCAN.1 - DOT) / 2.0, width: DOT, height: DOT };
        (dot, DOT / 2.0, ink(if lit { p.accent } else { p.slit }))
    });
    // A layer of its own: the quads of a layer lie under its plates.
    let line = stack![Space::new().width(size.width).height(size.height), Quads { size, shapes: shapes.collect() }];
    container(line).padding(Padding { left: TEXT, bottom: SCAN_BELOW, ..Padding::ZERO }).into()
}

/// A name and what it is set to; a press changes it.
fn option<'a, Message: Clone + 'a>(p: &Palette, slot: u32, o: &OptionView, on: impl Fn(Hand) -> Message + Copy + 'a) -> Face<'a, Message> {
    let word = |word: String| words(word, type_::TEXT, type_::OPTION, ink(p.ink));
    let (names, value): (_, Element<'a, Message>) = match o.value {
        Choice::Switch { on, narrow } => (if narrow { NAMES.1 } else { NAMES.0 }, options::switch(p, on)),
        Choice::Says { on, word } => (NAMES.2, options::says(p, on, word)),
        Choice::Word(value) => (NAMES.0, word(value.into()).into()),
    };
    let row = row![container(word(o.name.clone())).width(names), value].padding([0.0, TEXT]).width(WIDTH).height(options::ROW).align_y(Vertical::Center);
    Face::new(row).hover(chip(slot, p.plate_hi)).on_press(Some(on(o.press.clone())))
}

/// A network, a device: a name with a line under it, and its actions while it
/// is open.
fn device<'a, Message: Clone + 'a>(p: &Palette, slot: u32, r: &RowView, on: impl Fn(Hand) -> Message + Copy + 'a) -> Face<'a, Message> {
    let (color, line_color, word) = match r.on {
        true => (ink(p.on_accent), faded(p.on_accent, LINE_ON), ink(p.on_accent)),
        false => (ink(p.ink), ink(p.ink_2), ink(p.accent)),
    };
    let light = |slot: u32| match r.on {
        true => Plate { ring: RING_ON, ..chip(slot, p.on_accent) },
        false => chip(slot, p.plate_hi),
    };
    let room = WIDTH - 2.0 * TEXT - if r.unfolded.is_some() { ICON + 10.0 } else { 0.0 };
    let name = fit(&r.name, room, 1, "…", |s| known_width(s, type_::TEXT, NAME.0)).pop().unwrap_or_default();
    let line = (!r.line.is_empty()).then(|| match r.busy {
        true => words(r.line.clone(), type_::DOTS, (type_::QUIET_SM.0, LINE.1), color),
        false => words(r.line.clone(), type_::TEXT, LINE, line_color),
    });
    let arrow = r.unfolded.map(|open| -> Element<'a, Message> {
        let turn = if open { std::f32::consts::PI } else { 0.0 };
        let arrow = icon(include_bytes!("../assets/icons/down.svg"), ICON, color).rotation(Radians(turn));
        match &r.fold {
            // It does something else than the row: a button in the padding.
            Some(fold) => container(Face::new(container(arrow).center(CROSS)).hover(light(slot + 5)).on_press(Some(on(fold.clone()))))
                .padding(Padding::ZERO.right((ICON - CROSS) / 2.0))
                .into(),
            None => arrow.into(),
        }
    });
    let swatches = (!r.swatches.is_empty()).then(|| swatches(&r.swatches, if r.on { p.on_accent } else { p.ink_2 }));
    let height = if swatches.is_some() { 54.0 } else if line.is_some() { 46.0 } else { 40.0 };
    let main = row![column![words(name, type_::TEXT, NAME, color), line, swatches].width(Length::Fill), arrow]
        .padding([0.0, TEXT])
        .width(WIDTH)
        .height(height)
        .align_y(Vertical::Center);
    let main = Face::new(main).hover(light(slot + 1)).on_press(r.press.clone().map(on));

    let connect = r.actions.iter().find(|(name, _)| *name == "connect").map(|(_, hand)| hand.clone());
    let typed = match (&r.password, &r.renamed) {
        (Some(Secret(typed)), _) => Some((typed, FIELD, "password", connect.unwrap_or(Hand::Password(Secret::default())))),
        (None, Some(typed)) => Some((typed, NAME_FIELD, "name", Hand::Name)),
        (None, None) => None,
    };
    let secret = r.password.is_some();
    let has_field = typed.is_some();
    let typed = typed.map(|(typed, id, quiet, submit)| {
        // `connect` needs 106px.
        let room = WIDTH - 2.0 * TEXT - if r.actions.is_empty() { 0.0 } else { 114.0 };
        let typing = move |text| on(if secret { Hand::Password(Secret(text)) } else { Hand::Named(text) });
        let field = field(p, id, typed, quiet, type_::QUIET_SM, type_::OPTION, room - 2.0 * TEXT, secret, typing, on(submit));
        Face::new(container(field).padding([0.0, TEXT]).width(room).center_y(ACT.1)).plate(chip(slot + 2, p.ground))
    });
    let actions = r.actions.iter().enumerate().map(|(i, (name, hand))| {
        let word = container(words((*name).into(), type_::LETTERING, ACT, word)).padding([0.0, 4.0]);
        Face::new(word).hover(light(slot + 3 + i as u32)).on_press(Some(on(hand.clone()))).into()
    });
    let open = (r.unfolded == Some(true)).then(|| {
        let actions = Row::new().push(typed).extend(actions).spacing(if has_field { 4.0 } else { 16.0 });
        container(actions).padding(Padding { top: 2.0, right: TEXT, bottom: 8.0, left: TEXT })
    });
    let all = Face::new(column![main, open].width(WIDTH));
    if r.on { all.plate(chip(slot, p.accent_fill)) } else { all }
}

/// The colors of a preset in a line, each with an outline.
fn swatches<'a, Message: 'a>(colors: &[Rgba], outline: Rgba) -> Element<'a, Message> {
    let mut x = 0.0;
    let mut shapes = Vec::new();
    for (i, c) in colors.iter().enumerate() {
        let box_of = |by: f32| Rectangle { x: x + by, y: SWATCHES - SWATCH.height + by - 2.0, width: SWATCH.width - 2.0 * by, height: SWATCH.height - 2.0 * by };
        shapes.extend([(box_of(0.0), size::CELL, ink(outline)), (box_of(1.0), size::CELL - 1.0, ink(*c))]);
        // The four inks, then the text and the accent, then the ground.
        x += SWATCH.width + if matches!(i, 3 | 5) { BETWEEN.1 } else { BETWEEN.0 };
    }
    let size = Size::new(x, SWATCHES);
    stack![Space::new().width(size.width).height(size.height), Quads { size, shapes }].into()
}

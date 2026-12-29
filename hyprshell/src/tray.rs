//! What hangs over the tray's cells: the name of the icon under the pointer,
//! the list of every program, or the menu of one of them. The list and the
//! menus end at the top in a thin strip of paint, each with a cut of its own.

use crate::bar::{self, ink};
use crate::plate::Plate;
use crate::face::Face;
use crate::hit::Hit;
use crate::icons;
use crate::lettering::{self, chip, faded, known_width, words};
use crate::readout::RIM;
use crate::swirl::Swirl;
use hyprshell_core::Rgba;
use hyprshell_core::config::SwirlMode;
use hyprshell_core::cut::{End, Kind};
use hyprshell_core::notify::fit;
use hyprshell_core::theme::{Palette, size, text as type_};
use hyprshell_core::tray::{Button, Hand, Row, Toggle, ink::Mask, ink::SIDE};
use hyprshell_core::view::{BarView, TrayPopView, TrayRow, TraySheet};
use iced::alignment::Vertical;
use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::{Column, Space, column, container, image, mouse_area, row, scrollable, shader, stack};
use iced::{Background, Color, Element, Length, Padding, border};
use std::cell::RefCell;

const ICON: f32 = 16.0;
/// The plate of a name or a menu, and of the list; a menu with long rows is as
/// wide as the list.
const NARROW: f32 = 232.0;
const WIDE: f32 = 300.0;
/// The plate's padding: top, left and right, bottom.
const TOP: f32 = 12.0;
const SIDES: f32 = 18.0;
const BOTTOM: f32 = 14.0;
/// The strip: this far from the plate's edges, its height, and where what is
/// below it begins.
const STRIP_X: f32 = 12.0;
const STRIP_Y: f32 = 10.0;
const STRIP: f32 = 8.0;
const BELOW: f32 = 28.0;
/// Field units across the output's diagonal, for so thin a window.
const UNITS: f32 = 40.0;
/// A program in the list: how far it reaches over the padding, its height, the
/// button with the pin.
const OUT: f32 = 10.0;
const PROGRAM: f32 = 46.0;
const PIN: f32 = 30.0;
const NAME: (f32, f32) = (18.0, 20.0);
const SAYS: (f32, f32) = (16.0, 18.0);
/// A row of a menu, the plate it leaves at both sides, and what separates two.
const ROW: f32 = 32.0;
const ROW_OUT: f32 = 6.0;
const ROW_PAD: f32 = 12.0;
const RULE: f32 = 9.0;
/// The gap above the rows, and the plate below them.
const ROWS_TOP: f32 = 8.0;
const ROWS_BOTTOM: f32 = 10.0;
/// The two dots of something that is on or off, as in the to do list.
const LINK: (f32, f32) = (30.0, 14.0);
/// At most this many lines of what a program says.
const LINES: usize = 3;
/// What stays free above the highest of them.
const FREE: f32 = 24.0;

/// A program's icon in one ink, or its first letter.
pub fn icon<'a, Message: 'a>(mask: Option<&Mask>, letter: char, color: Rgba) -> Element<'a, Message> {
    match mask {
        Some(mask) => image(inked(mask, color)).width(ICON).height(ICON).into(),
        None => words(letter.into(), type_::LETTERING, type_::HEAD, ink(color)).into(),
    }
}

/// The same picture for the same mask and ink: another one is another texture.
fn inked(mask: &Mask, color: Rgba) -> image::Handle {
    type Known = (Mask, [u8; 3], image::Handle);
    thread_local!(static KNOWN: RefCell<Vec<Known>> = const { RefCell::new(Vec::new()) });
    let rgb = [color.r, color.g, color.b].map(|c| (c * 255.0).round() as u8);
    KNOWN.with_borrow_mut(|known| {
        if let Some((.., handle)) = known.iter().find(|(m, c, _)| *c == rgb && m == mask) {
            return handle.clone();
        }
        // shortcut: forgets all of them at once; the oldest first if icons that move ever show in a profile.
        if known.len() > 100 {
            known.clear();
        }
        let pixels: Vec<u8> = mask.0.iter().flat_map(|a| [rgb[0], rgb[1], rgb[2], *a]).collect();
        let handle = image::Handle::from_rgba(SIDE as u32, SIDE as u32, pixels);
        known.push((mask.clone(), rgb, handle.clone()));
        handle
    })
}

/// The surface: its size, and how far it is from the left edge of the output.
/// With the pointer on it, it keeps its size and place from one level of a menu
/// to the next: a pointer at rest is not told that a surface moved under it.
pub fn place(v: &TrayPopView, bar: &BarView) -> ((u32, u32), i32) {
    let (width, height) = if v.pinned() { (WIDE, highest(v)) } else { (plate(v), tall(v)) };
    ((width as u32 + 2 * RIM as u32, height as u32 + 2 * RIM as u32), beside(v, bar, width))
}

/// Where something so wide starts, in the middle over its cell.
fn beside(v: &TrayPopView, bar: &BarView, plate: f32) -> i32 {
    let width = plate + 2.0 * RIM;
    (bar::tray_middle(bar, v.cell) - width / 2.0).clamp(0.0, (v.size.0 as f32 - width).max(0.0)).round() as i32
}

fn highest(v: &TrayPopView) -> f32 {
    v.size.1 as f32 - size::BAR_HEIGHT - 2.0 * RIM - FREE
}

fn plate(v: &TrayPopView) -> f32 {
    match &v.sheet {
        TraySheet::Name { .. } => NARROW,
        TraySheet::All(_) => WIDE,
        TraySheet::Menu { rows, .. } => {
            let fits = |r: &Row| known_width(&r.label.to_lowercase(), type_::TEXT, type_::OPTION.0) <= room(r, NARROW);
            if rows.iter().all(fits) { NARROW } else { WIDE }
        }
    }
}

/// How wide the words of a menu's row may be.
fn room(r: &Row, plate: f32) -> f32 {
    let mark = match (r.rows.is_empty(), r.toggle) {
        (false, _) | (_, Some(Toggle { radio: true, .. })) => ICON + ROWS_TOP,
        (_, Some(_)) => LINK.0 + ROWS_TOP,
        _ => 0.0,
    };
    plate - 2.0 * (ROW_OUT + ROW_PAD) - mark
}

fn said(says: &str, plate: f32) -> Vec<String> {
    fit(says, plate - 2.0 * SIDES, LINES, "\u{2026}", |s| known_width(s, type_::TEXT, type_::SMALL.0))
}

/// The rows of a menu, all of them.
fn length(rows: &[Row], back: bool) -> f32 {
    rows.iter().map(|r| if r.separator { RULE } else { ROW }).sum::<f32>() + if back { ROW } else { 0.0 }
}

/// The plate's height: as tall as it needs, no taller than the output.
fn tall(v: &TrayPopView) -> f32 {
    let head = |says: &str, plate| type_::HEAD.1 + said(says, plate).len() as f32 * type_::SMALL.1;
    let needs = match &v.sheet {
        TraySheet::Name { says, .. } => TOP + head(says, NARROW) + BOTTOM,
        TraySheet::All(rows) => BELOW + PROGRAM * rows.len() as f32 + BOTTOM,
        TraySheet::Menu { says, back, rows, .. } => BELOW + head(says, plate(v)) + ROWS_TOP + length(rows, back.is_some()) + ROWS_BOTTOM,
    };
    needs.min(highest(v))
}

pub fn view<'a, Message: Clone + 'a>(v: &TrayPopView, bar: &BarView, on: impl Fn(Hand) -> Message + Copy + 'a) -> Element<'a, Message> {
    let p = &v.palette;
    let (width, height) = (plate(v), tall(v));
    let left = beside(v, bar, width);
    let head = |name: &str, says: &str| {
        // Lettering has ASCII only.
        let face = if name.is_ascii() { type_::LETTERING } else { type_::TEXT };
        let name = cut(name, face, type_::HEAD.0, width - 2.0 * SIDES, "...");
        let says = said(says, width).into_iter().map(|l| words(l, type_::TEXT, type_::SMALL, ink(p.ink_2)).into());
        Column::new().push(words(name, face, type_::HEAD, ink(p.ink))).extend(says)
    };
    let below = Padding { top: BELOW, ..Padding::ZERO };
    let inside: Element<'a, Message> = match &v.sheet {
        TraySheet::Name { name, says } => container(head(name, says)).padding(Padding { top: TOP, left: SIDES, right: SIDES, bottom: 0.0 }).into(),
        TraySheet::All(rows) => {
            let rows = rows.iter().enumerate().map(|(i, r)| program(p, 2 * i as u32, r, on));
            let list = container(Column::with_children(rows)).padding([0.0, SIDES - OUT]);
            container(rolled(list, height - BELOW - BOTTOM)).padding(below).into()
        }
        TraySheet::Menu { name, says, back, rows, .. } => {
            let up = back.as_ref().map(|label| {
                let label = cut(&label.to_lowercase(), type_::TEXT, type_::OPTION.0, width - 2.0 * (ROW_OUT + ROW_PAD) - ICON - ROWS_TOP, "\u{2026}");
                let back = row![lettering::icon(PREV, ICON, ink(p.accent)), words(label, type_::TEXT, type_::OPTION, ink(p.ink_2))];
                pressed(p, 0, back.spacing(ROWS_TOP), width, on(Hand::Back))
            });
            let list = Column::new().push(up).extend(rows.iter().enumerate().map(|(i, r)| option(p, 1 + i as u32, r, width, on)));
            let list = container(list).padding([0.0, ROW_OUT]);
            let used = BELOW + type_::HEAD.1 + said(says, width).len() as f32 * type_::SMALL.1 + ROWS_TOP;
            let head = container(head(name, says)).padding(Padding { left: SIDES, right: SIDES, bottom: ROWS_TOP, top: 0.0 });
            container(column![head, rolled(list, height - used - ROWS_BOTTOM)]).padding(below).into()
        }
    };
    let filled = |fill: Color, radius: f32| move |_: &iced::Theme| container::Style {
        background: Some(Background::Color(fill)),
        border: border::rounded(radius),
        ..Default::default()
    };
    let sheet = container(inside).width(Length::Fill).height(Length::Fill).style(filled(ink(p.plate), size::CELL));
    let sheet = container(sheet).width(Length::Fill).height(Length::Fill).padding(RIM).style(filled(ink(p.ground), size::CELL + RIM));
    let all = stack![sheet, strip(v, width, height, left)];
    // A name takes no pointer: it is gone when the pointer comes to it.
    if !v.pinned() {
        return all.into();
    }
    let all = container(all.push(Hit)).width(width + 2.0 * RIM).height(height + 2.0 * RIM);
    let inset = (left - place(v, bar).1) as f32;
    container(all).height(Length::Fill).align_y(Vertical::Bottom).padding(Padding::ZERO.left(inset)).into()
}

const PREV: &[u8] = include_bytes!("../assets/icons/prev.svg");
const NEXT: &[u8] = include_bytes!("../assets/icons/next.svg");

pub fn cut(text: &str, face: &'static str, size: f32, room: f32, mark: &str) -> String {
    fit(text, room, 1, mark, |s| known_width(s, face, size)).pop().unwrap_or_default()
}

/// What does not fit rolls under the wheel.
fn rolled<'a, Message: 'a>(list: impl Into<Element<'a, Message>>, height: f32) -> Element<'a, Message> {
    scrollable(list).direction(Direction::Vertical(Scrollbar::hidden())).width(Length::Fill).height(height).into()
}

/// The strip of paint, and its cut: the list has `two`, the programs the
/// others in turn.
fn strip<'a, Message: 'a>(v: &TrayPopView, plate: f32, height: f32, left: i32) -> Option<Element<'a, Message>> {
    let (kind, seed) = match &v.sheet {
        TraySheet::Name { .. } => return None,
        TraySheet::All(_) => (Kind::Two, 73.0),
        TraySheet::Menu { turn, .. } => [(Kind::Slash, 87.0), (Kind::Arrow, 87.0), (Kind::Gap, 73.0), (Kind::Rake, 80.0)][turn % 4],
    };
    let width = plate - 2.0 * STRIP_X;
    let (x, y) = (RIM + STRIP_X, RIM + STRIP_Y);
    let (out_w, out_h) = (v.size.0 as f32, v.size.1 as f32);
    let screen = v.swirl == SwirlMode::Screen;
    let swirl = Swirl {
        slot: 0,
        phase: v.phase + if screen { 31.0 } else { seed },
        origin: if screen { [left as f32, out_h - size::BAR_HEIGHT - height - 2.0 * RIM] } else { [0.0; 2] },
        eye: if screen { [out_w / 2.0, out_h / 2.0] } else { [x + 0.7 * width, y + 0.5 * STRIP] },
        diagonal: out_w.hypot(out_h),
        units: UNITS,
        radii: [[0.0; 2]; 4],
        inset: [0.0; 4],
        inks: v.palette.swirl,
        dim: v.palette.swirl_dim,
        half: screen,
    };
    let paint = shader(swirl.cut(kind, End::Right)).width(width).height(STRIP);
    Some(container(paint).padding(Padding { top: y, left: x, ..Padding::ZERO }).into())
}

/// One program of the list. The pin says whether it has a place in the bar.
fn program<'a, Message: Clone + 'a>(p: &Palette, slot: u32, r: &TrayRow, on: impl Fn(Hand) -> Message) -> Element<'a, Message> {
    let wide = WIDE - 2.0 * (SIDES - OUT) - PIN;
    let room = wide - 2.0 * OUT - ICON - 12.0;
    let says = (!r.says.is_empty()).then(|| words(cut(&r.says, type_::TEXT, SAYS.0, room, "\u{2026}"), type_::TEXT, SAYS, ink(p.ink_2)));
    let name = words(cut(&r.name, type_::TEXT, NAME.0, room, "\u{2026}"), type_::TEXT, NAME, ink(p.ink));
    let shown = container(icon(r.ink.as_ref(), r.letter, p.ink)).center_x(ICON);
    let shown = row![shown, column![name, says]].spacing(12.0).align_y(Vertical::Center).padding([0.0, OUT]).width(wide).height(PROGRAM);
    let press = |button| on(Hand::Press(r.key.clone(), button));
    let main = Face::new(shown).hover(square(p, slot)).on_press(Some(press(Button::Left))).on_right_press(Some(press(Button::Right)));
    let main = mouse_area(main).on_middle_press(press(Button::Middle));
    let pin = lettering::icon(if r.pinned { PINNED } else { PINS }, ICON, ink(p.accent));
    let pin = Face::new(container(pin).center(PIN)).hover(chip(slot + 1, p.plate_hi)).on_press(Some(on(Hand::Pin(r.key.clone()))));
    row![main, pin].align_y(Vertical::Center).into()
}

const PINS: &[u8] = include_bytes!("../assets/icons/pin.svg");
const PINNED: &[u8] = include_bytes!("../assets/icons/pinned.svg");

/// What lies under a row while the pointer is on it.
fn square(p: &Palette, slot: u32) -> Plate {
    Plate { radii: [[size::CELL; 2]; 4], ..chip(slot, p.plate_hi) }
}

/// A row to press: 32 high.
fn pressed<'a, Message: Clone + 'a>(p: &Palette, slot: u32, content: iced::widget::Row<'a, Message>, plate: f32, message: Message) -> Element<'a, Message> {
    let row = content.align_y(Vertical::Center).padding([0.0, ROW_PAD]).width(plate - 2.0 * ROW_OUT).height(ROW);
    Face::new(row).hover(square(p, slot)).on_press(Some(message)).into()
}

fn option<'a, Message: Clone + 'a>(p: &Palette, slot: u32, r: &Row, plate: f32, on: impl Fn(Hand) -> Message) -> Element<'a, Message> {
    if r.separator {
        let color = ink(p.slit);
        let rule = container(Space::new()).width(Length::Fill).height(1.0).style(move |_| container::Style { background: Some(color.into()), ..Default::default() });
        return container(rule).padding([0.0, ROW_PAD]).center_y(RULE).into();
    }
    // What cannot be picked is as faint as what is off in the status cell.
    let shown = |c: Rgba| if r.enabled { ink(c) } else { faded(p.ink_2, 0.5) };
    let label = cut(&r.label.to_lowercase(), type_::TEXT, type_::OPTION.0, room(r, plate), "\u{2026}");
    let mark = match (r.rows.is_empty(), r.toggle) {
        (false, _) => Some(lettering::icon(NEXT, ICON, shown(p.accent))),
        (_, Some(Toggle { radio: true, on })) => (on == Some(true)).then(|| lettering::icon(icons::CHECK, ICON, shown(p.accent))),
        (_, Some(Toggle { on: Some(true), .. })) => Some(lettering::icon(LINKED, LINK.0, shown(p.accent)).height(LINK.1)),
        (_, Some(_)) => Some(lettering::icon(UNLINKED, LINK.0, ink(p.slit)).height(LINK.1)),
        _ => None,
    };
    let content = row![words(label, type_::TEXT, type_::OPTION, shown(p.ink)), Space::new().width(Length::Fill), mark];
    match r.enabled {
        true => pressed(p, slot, content, plate, on(Hand::Row(r.id))),
        false => content.align_y(Vertical::Center).padding([0.0, ROW_PAD]).width(plate - 2.0 * ROW_OUT).height(ROW).into(),
    }
}

const LINKED: &[u8] = include_bytes!("../assets/icons/linked.svg");
const UNLINKED: &[u8] = include_bytes!("../assets/icons/unlinked.svg");

//! The on-screen keyboard: a bulge of the bar that rises from behind it, with
//! the paint left and right and the keys between them. By what is no key it can
//! be pulled off the bar and lies anywhere then. Its surface is the whole
//! output, so that it moves without the surface; what is not up yet is cut at
//! the bar's edge.
//!
//! `docs/design/reference/geometry/keyboard.txt` has the places.

use crate::icons;
use crate::lettering::faded_rgba;
use crate::plate::Plate;
use crate::quads::flare;
use crate::sheet::{Drawing, LETTERING, Pile, Pointer, Sheet, Surface, TEXT, Type, ink, width};
use crate::swirl::Swirl;
use hyprshell_core::config::SwirlMode;
use hyprshell_core::cut::{End, Kind as Cut};
use hyprshell_core::osk::{HEIGHT, KeyView, Kind, Latch, OskView, board, wide};
use hyprshell_core::theme::{Palette, size};
use iced::mouse::Interaction;
use iced::{Element, Rectangle, Vector};
use std::sync::{Arc, LazyLock};

/// The two windows of paint: from the sides and the top, and their size.
const PAD: f32 = 12.0;
const PAINT: (f32, f32) = (120.0, 260.0);
const UNITS: f32 = 44.0;
/// The keys: from the sides, a row and the next one, a key and the gap beside
/// it. A row is 60 quarters of a letter's key wide.
const KEYS: f32 = PAD + PAINT.0 + PAD - GAP / 2.0;
const QUARTERS: f32 = 60.0;
const ROW: f32 = 53.0;
const KEY: f32 = 48.0;
const GAP: f32 = 5.0;
/// Of a key: its corner, and the ring of a modifier that waits.
const CELL: f32 = 4.0;
const RING: f32 = 3.0;
const ICON: f32 = 18.0;
/// A key that types nothing now.
const DIM: f32 = 0.45;

const LETTER: Type = (TEXT, (22.0, 24.0));
const THIRD: Type = (TEXT, (15.0, 16.0));
const WORD: Type = (LETTERING, (18.0, 20.0));

/// iced rounds the baseline of both the other way than the browser: a letter
/// sits 1px lower, a word 1px higher. Measured against the reference.
const NUDGE: f32 = 1.0;

/// The shell's arrows with the heavier line of these keys: left, up, down, right.
static ARROWS: LazyLock<[Vec<u8>; 4]> = LazyLock::new(|| {
    [icons::PREV, icons::UP, icons::DOWN, icons::NEXT]
        .map(|svg| String::from_utf8_lossy(svg).replace("stroke-width=\"1.5\"", "stroke-width=\"2\"").into_bytes())
});

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Spot {
    Key(u16),
    /// What is no key: it is dragged by it.
    Frame,
}

pub fn view<'a, Message: 'a>(v: &Arc<OskView>, on_pointer: fn(Pointer<Spot>) -> Message) -> Element<'a, Message> {
    let cursor = |spot| if spot == Spot::Frame { Interaction::Grab } else { Interaction::Pointer };
    Surface { view: v.clone(), draw, held: v.held, on_pointer, cursor }.into()
}

fn draw(v: &OskView) -> Drawing<Spot> {
    let p = &v.palette;
    let (out_w, out_h) = (v.size.0 as f32, v.size.1 as f32);
    let wide = wide(v.size.0);
    let (x, y) = (v.at.0.round(), v.at.1.round());
    let edge = out_h - v.base;
    // The bar may still be on its way up, or the keyboard on its way down to it.
    let tall = HEIGHT + v.stuck * (edge - y - HEIGHT).max(0.0);
    let mut sheet = Sheet::new(0, Vector::new(x, y));

    // Below, the corners go flat before they turn the other way.
    let turn = 2.0 * v.stuck - 1.0;
    let corner = |much: f32| [size::CORNER_X * much, size::CORNER_Y * much];
    let (big, low) = (corner(1.0), corner((-turn).max(0.0)));
    let body = Plate { slot: 0, color: p.plate, radii: [big, big, low, low], inset: [0.0; 4], slits: [[0.0; 2]; 2], ring: 0.0 };
    let whole = Rectangle { x: 0.0, y: 0.0, width: wide, height: tall };
    sheet.plates.push((whole, body));
    let [rx, ry] = corner(turn.max(0.0));
    sheet.shapes = flare(0.0, wide, ry, (rx, ry), ink(p.plate)).into_iter().map(|(r, radius, color)| (Rectangle { y: r.y + tall - ry, ..r }, radius, color)).collect();
    sheet.spots.push((whole, Some(Spot::Frame)));

    let screen = v.swirl == SwirlMode::Screen;
    // Nearer the corner of the body it lies in, a corner is larger.
    let (small, large) = ([14.0, 9.0], [size::CORNER_X - 8.0, size::CORNER_Y - 5.0]);
    let paint = |slot, seed, eye: [f32; 2], radii| Swirl {
        slot,
        phase: v.phase + if screen { 31.0 } else { seed },
        origin: if screen { [0.0; 2] } else { [-x, -y] },
        eye: if screen { [out_w / 2.0, out_h / 2.0] } else { [wide * eye[0], HEIGHT * eye[1]] },
        diagonal: out_w.hypot(out_h),
        units: UNITS,
        radii,
        inset: [0.0; 4],
        inks: p.swirl,
        dim: p.swirl_dim,
        half: screen,
    };
    let at = |x| Rectangle { x, y: PAD, width: PAINT.0, height: PAINT.1 };
    sheet.swirls = vec![
        (at(PAD), paint(0, 71.0, [0.05, 0.4], [large, small, small, small]).cut(Cut::Gap, End::Down)),
        (at(wide - PAD - PAINT.0), paint(1, 12.0, [0.95, 0.6], [small, large, small, small]).cut(Cut::Rake, End::Up)),
    ];

    let quarter = (wide - 2.0 * KEYS) / QUARTERS;
    for (row, keys) in v.rows.iter().enumerate() {
        let mut from = 0;
        for k in keys {
            let x = KEYS + f32::from(from) * quarter + GAP / 2.0;
            let place = (x, PAD + row as f32 * ROW, f32::from(k.span) * quarter - GAP, KEY);
            key(&mut sheet, p, k, place, v.over == Some(k.code));
            from += u16::from(k.span);
        }
    }

    let clip = Rectangle { x: 0.0, y: 0.0, width: out_w, height: edge };
    // Without a window to hold the focus Hyprland takes a pressed pointer from
    // a surface when it leaves its region, and the hand may be ahead.
    let region = if v.held { Some(clip) } else { (whole + Vector::new(x, y)).intersection(&clip).filter(|_| v.open) };
    Drawing { piles: vec![Pile { clip, sheets: vec![sheet] }], region: region.into_iter().collect() }
}

fn key(sheet: &mut Sheet<Spot>, p: &Palette, k: &KeyView, (x, y, w, h): (f32, f32, f32, f32), over: bool) {
    let nothing = k.kind == Kind::Text && k.label.is_empty();
    let much = if nothing { DIM } else { 1.0 };
    let full = k.down || k.latch == Latch::Kept;
    let ground = faded_rgba(if full { p.accent_fill } else if over { p.plate_hi } else { p.ground }, much);
    let ring = if k.latch == Latch::Next { RING } else { 0.0 };
    if ring > 0.0 {
        sheet.block((x, y, w, h), CELL, p.accent);
    }
    sheet.block((x + ring, y + ring, w - 2.0 * ring, h - 2.0 * ring), CELL - ring, ground);
    let color = |c| if full { p.on_accent } else { faded_rgba(c, much) };
    let middle = x + w / 2.0;
    let arrow = match k.code {
        board::LEFT | board::BACKSPACE => Some(0),
        board::UP => Some(1),
        board::DOWN => Some(2),
        board::RIGHT => Some(3),
        _ => None,
    };
    let mut icon = |x: f32| {
        if let Some(i) = arrow {
            sheet.mark(Rectangle { x, y: y + (h - ICON) / 2.0, width: ICON, height: ICON }, &ARROWS[i], color(p.accent));
        }
    };
    let word_y = y + (h - WORD.1.1) / 2.0 + NUDGE;
    match k.kind {
        Kind::Text => {
            sheet.middle(middle, y + (h - LETTER.1.1) / 2.0 - NUDGE, &k.label, LETTER, color(p.ink));
            if !k.third.is_empty() {
                sheet.right(x + w - 6.0, y + h - 3.0 - THIRD.1.1, &k.third, THIRD, color(p.ink_2));
            }
        }
        _ if k.code == board::BACKSPACE => {
            let words = format!(" {}", k.label);
            let from = middle - (ICON + width(&words, WORD)) / 2.0;
            icon(from);
            sheet.left(from + ICON, word_y, words, WORD, color(p.accent));
        }
        _ if arrow.is_some() => icon(middle - ICON / 2.0),
        _ => sheet.middle(middle, word_y, &k.label, WORD, color(if k.code == board::SPACE { p.ink_2 } else { p.accent })),
    }
    // One that types nothing now is still no handle.
    sheet.spots.push((Rectangle { x, y, width: w, height: h }, (!nothing).then_some(Spot::Key(k.code))));
}

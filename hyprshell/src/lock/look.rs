//! The lock as `docs/design/lock/HOWTO.md` draws it: every part where
//! `hyprshell_core::lock::place` puts it, at the number the core gives it.
//! `source/geometry.txt` has the places at 1920 x 1080.
//!
//! Order, from below: the still, the ground, the dot field, date, clock and
//! readings, the plates (cut at the rail), the shapes that break up (in a
//! layer nothing moves), the column, the emblem.

use super::dots::{Dots, FLAT};
use super::{Message, Stroke};
use crate::bar::trace;
use crate::face::Face;
use crate::freeze::{Freeze, Frozen};
use crate::lettering::{chip, faded, faded_rgba, icon, ink, known_width, small, words};
use crate::options;
use crate::plate::Plate;
use crate::quads::{Quads, Shape};
use crate::swirl::Swirl;
use hyprshell_core::config::SwirlMode;
use hyprshell_core::cut::{End, Kind};
use hyprshell_core::lock::place::{self, BEAT_PITCH, CELL_GAP, MODE, NOTCH, PASSWORD, PLAYER, Place, RAIL};
use hyprshell_core::lock::readings::{Reading, Vitals};
use hyprshell_core::lock::{Glitch, LockView, ShapeView, Sheet};
use hyprshell_core::mark::MARGIN;
use hyprshell_core::media::{Do, Playback, PlayerView};
use hyprshell_core::snip::Rect;
use hyprshell_core::theme::{Palette, size, text as type_};
use hyprshell_core::vitals::Level;
use hyprshell_core::{Rgba, dots};
use iced::alignment::Horizontal;
use iced::font::{Family, Weight};
use iced::widget::{Space, column, container, image, pin, row, shader, stack, svg};
use iced::{Color, ContentFit, Element, Font, Length, Padding, Rectangle, Size};
use std::sync::{Arc, LazyLock, Mutex};

/// What plays, as the player's plate shows it.
#[derive(Clone, PartialEq)]
pub struct Player {
    pub view: PlayerView,
    /// How much of the track is over: the hand's word while it holds the knob.
    pub at: Option<f32>,
    pub cover: Option<image::Handle>,
    /// Of the paint that stands in for a cover: it moves while the track does.
    pub phase: f32,
}

/// What one surface shows.
pub struct Scene<'a> {
    pub v: &'a LockView,
    pub palette: &'a Palette,
    pub swirl: SwirlMode,
    /// `monday 28 december`, `21:21`, `up 6 h 20 min`, `night mode`.
    pub date: &'a str,
    pub time: &'a str,
    pub uptime: &'a str,
    pub mode: &'static str,
    /// The output as it was just before the lock, under the dots.
    pub still: Option<&'a Arc<Frozen>>,
    /// The ground comes as dots: there was a still for them to grow over.
    pub dots: bool,
    /// The one output with the field, the day and night button and the emblem.
    pub field: bool,
    pub vitals: &'a Vitals,
    pub player: Option<&'a Player>,
}

const SEED: f32 = 52.0;
const COVER_SEED: f32 = 77.0;
const UNITS: f32 = 30.0;
const COVER_UNITS: f32 = 60.0;
const COVER: f32 = 92.0;
/// Slate Grid at 30px sits 1px lower in iced than in the browser.
const RAISE: f32 = 1.0;
/// A shape, and how far a copy of it may lie beside it.
const SHAPE: f32 = 40.0;
const BESIDE: f32 = 20.0;
/// The two slits of a plate: 3 wide, 13 and 25 from the rail.
const SLITS: [[f32; 2]; 2] = [[10.0, 3.0], [22.0, 3.0]];
/// The lock's own dot field.
const FIELD: [&str; 5] = [r"....\.o.o\..o", r".....oo/..o.o", r"....o/o/.....", r"o.\./...o....", r"...o.o......."];
const CONTRAST: &[u8] = include_bytes!("../../assets/icons/contrast.svg");

macro_rules! shapes {
    ($($name:literal),*) => {
        [$(($name, include_bytes!(concat!("../../assets/shapes/", $name, ".svg")).as_slice())),*]
    };
}
static SHAPES: LazyLock<Vec<(&'static str, svg::Handle)>> = LazyLock::new(|| {
    let files: [(&str, &[u8]); 20] = shapes![
        "blob", "splat", "puddle", "drip", "bean", "pair", "trio", "clover", "petal", "slab", "leaf", "tri", "kite", "hex", "star",
        "burst", "arch", "pill", "step", "cross"
    ];
    files.into_iter().map(|(name, bytes)| (name, svg::Handle::from_memory(bytes))).collect()
});
/// The player's two arrows: the shell's icons with the lock's heavier line.
static ARROWS: LazyLock<[svg::Handle; 2]> = LazyLock::new(|| {
    let heavy = |bytes: &[u8]| svg::Handle::from_memory(String::from_utf8_lossy(bytes).replace("stroke-width=\"1.5\"", "stroke-width=\"2.4\"").into_bytes());
    [heavy(include_bytes!("../../assets/icons/prev.svg")), heavy(include_bytes!("../../assets/icons/next.svg"))]
});

type Picture = (svg::Handle, f32, f32);

fn picture(rows: &[impl AsRef<str>], pitch: f64) -> Picture {
    let (svg, w, h) = dots::svg(rows, pitch);
    (svg::Handle::from_memory(svg.into_bytes()), w, h)
}

/// The time in dots, drawn anew when it or its size changes.
fn clock(time: &str, pitch: f64) -> Picture {
    static LAST: Mutex<Option<(String, u64, Picture)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    match &*last {
        Some((shown, at, picture)) if shown == time && *at == pitch.to_bits() => picture.clone(),
        _ => {
            let picture = picture(&dots::digits(time), pitch);
            *last = Some((time.to_string(), pitch.to_bits(), picture.clone()));
            picture
        }
    }
}

fn slab(color: Rgba, w: f32, h: f32) -> Quads {
    let shape: Shape = (Rectangle::with_size(Size::new(w, h)), 0.0, ink(color));
    Quads { size: Size::new(w, h), shapes: vec![shape] }
}

fn tinted<'a>(handle: svg::Handle, w: f32, h: f32, color: Color) -> svg::Svg<'a> {
    // The filter takes the color and leaves its alpha.
    svg(handle).width(w).height(h).opacity(color.a).style(move |_, _| svg::Style { color: Some(color) })
}

fn bold() -> Font {
    Font { family: Family::Name(type_::TEXT), weight: Weight::Semibold, ..Font::DEFAULT }
}

/// One shape in one held frame: itself, with a red and a cyan copy beside it
/// under it, all three cut to one band. It takes `SHAPE + 2 * BESIDE` across.
fn shape<'a>(one: &ShapeView, p: &Palette, alpha: f32) -> Element<'a, Message> {
    let Some(handle) = SHAPES.iter().find(|(n, _)| *n == one.name).map(|(_, h)| h.clone()) else { return Space::new().into() };
    let Glitch { red, cyan, top, bottom } = one.glitch;
    let (cut, band) = ((SHAPE * top).round(), (SHAPE * (1.0 - top - bottom)).round().max(0.0));
    let copy = |color: Rgba, by: f32| pin(tinted(handle.clone(), SHAPE, SHAPE, faded(color, alpha))).x(BESIDE + by).y(-cut);
    let mut all = stack![Space::new().width(SHAPE + 2.0 * BESIDE).height(band)];
    if cyan != 0.0 {
        all = all.push(copy(p.glitch_cyan, cyan));
    }
    if red != 0.0 {
        all = all.push(copy(p.glitch_red, red));
    }
    // The shape itself is the last layer, and it is never empty.
    let all = all.push(copy(p.accent_fill, 0.0));
    pin(container(all).width(SHAPE + 2.0 * BESIDE).height(band).clip(true)).y(cut).into()
}

/// The row of shapes, from `BESIDE` left of its first place.
fn shapes<'a>(all: &[ShapeView], shift: f32, p: &Palette, alpha: f32) -> iced::widget::Stack<'a, Message> {
    let mut row = stack![Space::new().width(Length::Fill).height(SHAPE)];
    for one in all {
        row = row.push(pin(shape(one, p, alpha)).x(one.x + shift));
    }
    row
}

/// A tab above the plate: uppercase, a little apart, on `swirl-3`.
fn caption<'a>(text: &str, slot: u32, p: &Palette) -> Element<'a, Message> {
    let letters = text.to_uppercase().chars().map(|c| words(c.to_string(), type_::TEXT, type_::CAPTION, ink(p.on_swirl_3)).into()).collect::<Vec<_>>();
    let line = container(iced::widget::Row::with_children(letters).spacing(0.6)).padding(Padding::from([1.0, 12.0]));
    Face::new(line).plate(chip(slot, p.swirl[2])).into()
}

/// One reading: its name and its value, its heartbeat, a line below.
fn cell<'a>(r: &Reading, beat: Option<&hyprshell_core::vitals::trace::Trace>, width: f32, p: &Palette, alpha: f32) -> Element<'a, Message> {
    // The level changes the whole cell, as in the bar.
    let (fill, on, on_2, lit, unlit) = match r.level {
        Level::Normal => (None, p.ink, p.ink_2, p.accent, p.slit),
        Level::Heavy => (Some(p.swirl[2]), p.on_swirl_3, p.on_swirl_3, p.on_swirl_3, Rgba { a: 0.18, ..p.on_swirl_3 }),
        Level::Critical => (Some(p.red), p.on_red, p.on_red, p.on_red, Rgba { a: 0.28, ..p.on_red }),
    };
    let value = iced::widget::text(r.value.clone()).font(bold()).size(type_::OPTION.0).line_height(iced::widget::text::LineHeight::Absolute(type_::OPTION.1.into())).color(faded(on, alpha));
    let head = row![words(r.name.into(), type_::TEXT, type_::OPTION, faded(on, alpha)), Space::new().width(Length::Fill), value].width(width).height(30.0);
    let beat: Element<'a, Message> = match beat {
        Some(beat) => trace(beat, BEAT_PITCH, faded(lit, alpha), faded(unlit, alpha)).into(),
        None => Space::new().width(width).height(42.0).into(),
    };
    let all = column![head, Space::new().height(4.0), beat, Space::new().height(6.0), words(r.line.clone(), type_::TEXT, type_::SMALL, faded(on_2, alpha))].width(width).height(102.0);
    match fill {
        // The fill reaches 9px around the cell.
        Some(fill) => {
            let under: Shape = (Rectangle { x: 0.0, y: 0.0, width: width + 18.0, height: 120.0 }, 1.0, faded(fill, alpha));
            stack![Space::new().width(width).height(102.0), pin(Quads { size: Size::new(width + 18.0, 120.0), shapes: vec![under] }).x(-9.0).y(-9.0), all].into()
        }
        None => all.into(),
    }
}

/// A plate that hangs off the right rail.
fn plate<'a>(slot: u32, (w, h): (f32, f32), p: &Palette) -> iced::widget::Shader<Message, Plate> {
    let big = [size::CORNER_X, size::CORNER_Y];
    shader(Plate { slot, color: p.plate, radii: [[0.0; 2], big, big, [0.0; 2]], inset: [0.0; 4], slits: SLITS, ring: 0.0 }).width(w).height(h)
}

/// Lettering that is pressed, with the lighter plate under the pointer.
fn word<'a>(text: &str, at: (f32, f32), pad: f32, slot: u32, press: Message, p: &Palette, (alpha, drop): (f32, f32)) -> Face<'a, Message> {
    let width = known_width(text, type_::LETTERING, at.0) + 2.0 * pad;
    let face = container(words(text.into(), type_::LETTERING, at, faded(p.accent, alpha))).center_x(width).center_y(at.1);
    Face::new(face).hover(chip(slot, p.plate_hi)).on_press(Some(press)).drop(drop)
}

fn player<'a>(m: &Player, width: f32, at: (f32, f32), p: &Palette, screen: Size, units: [(f32, f32); 3]) -> Element<'a, Message> {
    let v = &m.view;
    let shrink = PLAYER.0 - width;
    let cover: Element<'a, Message> = match &m.cover {
        Some(handle) => {
            // An image has round corners only; the plate's own colour, as a
            // ring around it, cuts the design's ellipse out of it.
            let ring = Plate { slot: 37, color: p.plate, radii: [[size::CORNER_SM_X + 6.0, size::CORNER_SM_Y + 6.0]; 4], inset: [0.0; 4], slits: [[0.0; 2]; 2], ring: 6.0 };
            // A stack is as large as its first layer: the ring needs its whole size.
            let framed = stack![
                Space::new().width(COVER + 12.0).height(COVER + 12.0),
                pin(image(handle.clone()).width(COVER).height(COVER).content_fit(ContentFit::Cover)).x(6.0).y(6.0),
                shader(ring).width(COVER + 12.0).height(COVER + 12.0),
            ];
            framed.into()
        }
        // No cover: a piece of paint that moves while it plays.
        None => {
            let here = [at.0 + 44.0, at.1 + 14.0];
            let paint = Swirl {
                slot: 2,
                phase: m.phase + COVER_SEED,
                origin: [-here[0], -here[1]],
                eye: [COVER * 0.3, COVER * 0.7],
                diagonal: screen.width.hypot(screen.height),
                units: COVER_UNITS,
                radii: small(),
                inset: [0.0; 4],
                inks: p.swirl,
                dim: p.swirl_dim,
                half: false,
            };
            container(shader(paint).width(COVER).height(COVER)).padding(6.0).into()
        }
    };
    let said = |i: usize, c: Rgba| faded(c, units[i].0);
    let room = 474.0 - shrink;
    // Cut where the controls begin. A clipped part is never empty.
    let cut = |text: Option<&String>, at: (f32, f32), color: Rgba| -> Element<'a, Message> {
        match text.filter(|t| !t.trim().is_empty()) {
            Some(text) => container(words(text.clone(), type_::TEXT, at, said(0, color))).width(room).height(at.1).clip(true).into(),
            None => Space::new().width(room).height(at.1).into(),
        }
    };
    let text = column![cut(v.title.as_ref(), (type_::OPTION.0, 26.0), p.ink), cut(v.artist.as_ref(), type_::SMALL, p.ink_2)];
    // Three controls. One the player cannot carry out is left out; its place stays.
    let arrow = |i: usize, can: bool, what: Do, slot: u32| -> Element<'a, Message> {
        let glyph = container(tinted(ARROWS[i].clone(), 16.0, 16.0, said(1, p.accent))).center(30.0);
        match can {
            true => Face::new(glyph).hover(chip(slot, p.plate_hi)).on_press(Some(Message::Player(what))).drop(units[1].1).into(),
            false => Space::new().width(30.0).height(30.0).into(),
        }
    };
    let toggle: Element<'a, Message> = match v.can_play_pause {
        true => {
            let name = if v.status == Playback::Playing { "pause" } else { "play" };
            let face = container(words(name.into(), type_::LETTERING, type_::MENU_SM, said(1, p.accent))).center_x(96.0).center_y(30.0);
            Face::new(face).hover(chip(32, p.plate_hi)).on_press(Some(Message::Player(Do::PlayPause))).drop(units[1].1).into()
        }
        false => Space::new().width(96.0).height(30.0).into(),
    };
    let controls = row![arrow(0, v.can_previous, Do::Previous, 31), toggle, arrow(1, v.can_next, Do::Next, 33)].spacing(4.0);
    let time = match (&v.position, &v.length) {
        (Some(at), Some(length)) => format!("{at} / {length}"),
        (Some(at), None) => at.clone(),
        _ => String::new(),
    };
    let line: Element<'a, Message> = match m.at {
        Some(part) => options::dots(p, 0, 498.0 - shrink, part, false, Message::Seek, Message::SeekBy),
        None => Space::new().width(498.0 - shrink).height(30.0).into(),
    };
    stack![
        plate(21, (width, PLAYER.1), p),
        // Both kinds of cover have a rim of 6 around them.
        pin(cover).x(38.0).y(8.0),
        pin(text).x(156.0).y(15.0 - 14.0 * units[0].1),
        pin(controls).x(width - 186.0).y(23.0),
        pin(line).x(156.0).y(69.0 - 14.0 * units[2].1),
        pin(container(words(time, type_::TEXT, type_::SMALL, said(2, p.ink_2))).width(150.0).align_x(Horizontal::Right)).x(654.0 - shrink).y(74.0 - 14.0 * units[2].1),
    ]
    .into()
}

pub fn view<'a>(s: Scene<'a>, screen: Size) -> Element<'a, Message> {
    let (w, h) = (screen.width, screen.height);
    let (v, p) = (s.v, s.palette);
    let a = v.parts;
    let cells = s.vitals.readings();
    let pl: Place = place::place(w, h, cells.len(), s.player.is_some(), s.field);
    let (lx, lw, right, top) = (pl.lx, pl.lw, pl.right, pl.top);
    let big = [size::CORNER_X, size::CORNER_Y];
    let none = [0.0; 2];
    let seen = 1.0 - a.fade;

    // The ground: over the still while its dots grow; on the way out it
    // closes in to the column and leaves with it.
    let (left, cut) = (a.part * lx, a.part * (w - lx - lw));
    let ground: Element<'a, Message> = match v.sheet {
        Sheet::Dots { t_ms } => {
            let t_ms = if s.dots { t_ms } else { FLAT };
            shader(Dots { ground: p.ground, t_ms, away: [left, cut, a.ground * h] }).width(w).height(h).into()
        }
        Sheet::Flat => pin(slab(p.ground, w - left - cut, h)).x(left).y(-a.ground * h).into(),
    };
    let still: Element<'a, Message> = match s.still.filter(|_| matches!(v.sheet, Sheet::Dots { .. })) {
        Some(frozen) => {
            let whole = Rect { x: 0, y: 0, w: frozen.frame.width as i32, h: frozen.frame.height as i32 };
            shader(Freeze { frozen: frozen.clone(), hole: whole, scrim: Rgba { a: 0.0, ..p.ground } }).width(w).height(h).into()
        }
        None => Space::new().into(),
    };

    // The column: two windows onto one paint, the title between them, a rail
    // on each side.
    let below = h - top - NOTCH;
    let window = |slot, radii, inset| Swirl {
        slot,
        phase: v.phase + SEED,
        origin: if s.swirl == SwirlMode::Screen { [0.0; 2] } else { [-lx, 0.0] },
        eye: if s.swirl == SwirlMode::Screen { [w / 2.0, h / 2.0] } else { [lw * 0.56, h * 0.6] },
        diagonal: w.hypot(h),
        units: UNITS,
        radii,
        inset,
        inks: p.swirl,
        dim: p.swirl_dim,
        half: s.swirl == SwirlMode::Screen,
    };
    let rail = |slot, height, radii| shader(Plate { slot, color: p.plate, radii, inset: [0.0; 4], slits: [[0.0; 2]; 2], ring: 0.0 }).width(RAIL).height(height);
    let title = container(words("locked".into(), type_::LETTERING, type_::TITLE, faded(p.ink, 1.0 - a.title))).width(lw - 2.0).height(NOTCH - 2.0 * RAISE).align_x(Horizontal::Right).center_y(NOTCH - 2.0 * RAISE);
    let column = stack![
        pin(rail(10, (h * 0.82).round(), [none, none, none, [RAIL, size::CORNER_Y]])).x(0.0),
        pin(rail(11, h - 38.0, [none, [RAIL, size::CORNER_Y], none, none])).x(RAIL + lw).y(38.0),
        pin(slab(p.plate, lw, h)).x(RAIL),
        pin(shader(window(0, [none, none, big, big], [0.0, 0.0, a.swirl_top * top, 0.0]).cut(Kind::Slash, End::Down)).width(lw).height(top)).x(RAIL),
        pin(title).x(RAIL).y(top),
        pin(shader(window(1, [big, big, none, none], [a.swirl_bottom * below, 0.0, 0.0, 0.0]).cut(Kind::Two, End::Up)).width(lw).height(below)).x(RAIL).y(top + NOTCH),
    ]
    .width(lw + 2.0 * RAIL)
    .height(h);

    // Top right: the date, the time in dots, the readings. The block fades
    // in as a whole while its first unit does, and each unit drops in.
    let across = 33.0 * pl.pitch;
    let block = seen * (1.0 - a.top[0]);
    let unit = |i: usize| (block * (1.0 - a.top[i.min(5)]), -14.0 * a.top[i.min(5)]);
    let (date_alpha, date_drop) = unit(0);
    let (time_alpha, time_drop) = unit(1);
    let date = row![
        container(words(s.date.to_string(), type_::LETTERING, type_::TITLE, faded(p.ink, date_alpha))).padding(Padding::ZERO.bottom(2.0 * RAISE)),
        Space::new().width(Length::Fill),
        words(s.uptime.to_string(), type_::TEXT, type_::OPTION, faded(p.ink_2, date_alpha)),
    ]
    .align_y(iced::Alignment::Center)
    .width(across - 5.0)
    .height(NOTCH);
    let (digits, dw, dh) = clock(s.time, f64::from(pl.pitch));
    let field = picture(&FIELD, 40.0);
    let wide = pl.cols as f32 * BEAT_PITCH;
    let mut readings = stack![Space::new().width(across + 18.0).height(140.0)];
    for (i, r) in cells.iter().enumerate() {
        let (alpha, drop) = unit(2 + i);
        readings = readings.push(pin(cell(r, s.vitals.trace(pl.cols, i), wide, p, alpha)).x(9.0 + i as f32 * (wide + CELL_GAP)).y(14.0 + drop));
    }

    // The plates hang off the right rail and are cut at it: they come out
    // from under it. What is on them fades in and drops, unit by unit.
    let floor = (h * 0.44).round();
    let content = |i: usize| (1.0 - a.content[i], a.content[i]);
    let password_w = PASSWORD.0 - pl.shrink;
    let n = v.shapes.len();
    let (field_alpha, field_drop) = content(0);
    let mut letters = stack![Space::new().width(Length::Fill).height(64.0)];
    if v.shapes.is_empty() && v.broken.is_empty() {
        letters = letters.push(pin(words(v.placeholder.to_string(), type_::DOTS, type_::QUIET, faded(p.ink_2, field_alpha))).x(18.0).y(12.0));
    }
    letters = letters.push(pin(shapes(&v.shapes, place::shift(n, pl.fit), p, field_alpha)).x(6.0 - BESIDE).y(12.0));
    if v.caret {
        letters = letters.push(pin(slab(faded_rgba(p.accent, field_alpha), 3.0, 38.0)).x(6.0 + place::caret(n, pl.fit)).y(13.0));
    }
    // The last layer of a clipped part is never empty (iced 0.14 `Stack::merge`).
    letters = letters.push(slab(Rgba { a: 0.0, ..p.plate }, 1.0, 1.0));
    let unlock = word("unlock", type_::MENU, 12.0, 30, Message::Stroke(Stroke::Enter), p, (field_alpha, field_drop));
    let password = stack![
        plate(20, (password_w, PASSWORD.1), p),
        // Cut 6px into the field, so a row that was shifted ends there.
        pin(container(letters).width(666.0 - pl.shrink).height(64.0).clip(true)).x(38.0).y(16.0 - 14.0 * field_drop),
        pin(container(unlock).width(password_w - 20.0).align_x(Horizontal::Right)).y(26.0 - RAISE),
    ];
    let (mode_alpha, mode_drop) = content(4);
    let mode_word = row![
        container(icon(CONTRAST, 22.0, faded(p.accent, mode_alpha))).center_y(30.0),
        words(s.mode.to_string(), type_::LETTERING, type_::MENU_SM, faded(p.accent, mode_alpha)),
    ]
    .spacing(12.0);
    let mode_face = Face::new(container(mode_word).padding(Padding::from([2.0, 12.0]))).hover(chip(34, p.plate_hi)).on_press(Some(Message::Mode)).drop(mode_drop);
    let mode = stack![plate(22, MODE, p), pin(mode_face).x(32.0).y(10.0)];
    // The captions are a tab above the plate, so nothing below them moves.
    let mut captions = row![].spacing(8.0);
    if let Some(warn) = v.warn.as_deref().filter(|_| !v.leaving) {
        captions = captions.push(caption(warn, 35, p));
    }
    if v.caps && !v.leaving {
        captions = captions.push(caption("caps lock is on", 36, p));
    }
    let slid = -a.plates[0] * password_w;
    let mut hang = stack![Space::new().width(Length::Fill).height(Length::Fill)];
    if s.field {
        hang = hang.push(pin(password).x(slid).y(pl.password - floor));
    }
    if let (Some(m), Some(y)) = (s.player, pl.player) {
        let width = PLAYER.0 - pl.shrink;
        let x = -a.plates[1] * width;
        let units = [content(1), content(2), content(3)];
        hang = hang.push(pin(player(m, width, (right + x, y), p, screen, units)).x(x).y(y - floor));
    }
    if s.field {
        hang = hang.push(pin(captions).x(44.0 + slid).y(pl.password - floor - 10.0 - 24.0));
        hang = hang.push(pin(mode).x(-a.plates[2] * MODE.0).y(pl.mode - floor));
    }
    // The last layer of a clipped part is never empty.
    hang = hang.push(slab(Rgba { a: 0.0, ..p.plate }, 1.0, 1.0));

    // Shapes that break up do so where they stood: nothing here moves.
    let broken: Element<'a, Message> = match v.broken.is_empty() || !s.field {
        true => Space::new().into(),
        false => {
            let row = shapes(&v.broken, place::shift(v.broken.len(), pl.fit), p, 1.0);
            container(pin(row).x(6.0 - BESIDE).y(12.0)).width(666.0 - pl.shrink).height(64.0).clip(true).into()
        }
    };

    let mut all = stack![
        still,
        ground,
        pin(tinted(field.0, field.1, field.2, faded(p.plate, seen * (1.0 - a.field)))).x(w - 30.0 - field.1).y(floor),
        pin(container(date).height(NOTCH)).x(right + 44.0).y(top + date_drop),
        pin(tinted(digits, dw, dh, faded(p.ink, time_alpha))).x(right + 44.0).y(top + NOTCH + 14.0 + time_drop),
        pin(readings).x(right + 35.0).y(top + NOTCH + 14.0 + 6.0 * pl.pitch + 16.0),
        pin(container(hang).width(w - right).height(h - floor).clip(true)).x(right).y(floor),
        pin(broken).x(right + 38.0).y(pl.password + 16.0),
        pin(column).x(lx - RAIL).y(-a.column * h),
    ]
    .width(Length::Fill)
    .height(Length::Fill);
    if let Some(emblem) = v.emblem.as_ref().filter(|_| s.field) {
        all = all.push(pin(crate::mark::view(emblem, p)).x(w - 72.0 - 232.0 - MARGIN).y(h - 64.0 - 96.0 - MARGIN));
    }
    all.into()
}

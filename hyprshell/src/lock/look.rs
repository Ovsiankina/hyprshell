//! The lock, drawn plainly: every part in its place and at the number the
//! core gives it, nothing of the finish. The parts and their places are
//! `docs/design/lock/source/geometry.txt`.
//!
//! Not drawn yet: the readings and their heartbeats, the player, the torn
//! look of a shape that lands, shivers or breaks up (they are drawn whole),
//! the slits and the icon. The emblem has the control menu's size.

use super::dots::Dots;
use super::{Message, Stroke};
use crate::freeze::{Freeze, Frozen};
use crate::lettering::{faded, ink, words};
use crate::plate::Plate;
use crate::quads::{Quads, Shape};
use crate::swirl::Swirl;
use hyprshell_core::config::SwirlMode;
use hyprshell_core::lock::{LockView, Sheet};
use hyprshell_core::mark::MARGIN;
use hyprshell_core::snip::Rect;
use hyprshell_core::theme::{Palette, size, text as type_};
use hyprshell_core::{Rgba, dots};
use iced::alignment::Horizontal;
use iced::widget::{Space, container, mouse_area, pin, row, shader, stack, svg};
use iced::{Color, Element, Length, Rectangle, Size};
use std::sync::{Arc, LazyLock, Mutex};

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
}

const RAIL: f32 = 20.0;
const NOTCH: f32 = 56.0;
/// The plates: width and height, from the top one down. No player yet.
const PASSWORD: (f32, f32) = (880.0, 96.0);
const MODE: (f32, f32) = (280.0, 54.0);
const SEED: f32 = 52.0;
const UNITS: f32 = 30.0;
/// The lock's own dot field.
const FIELD: [&str; 5] = [r"....\.o.o\..o", r".....oo/..o.o", r"....o/o/.....", r"o.\./...o....", r"...o.o......."];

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
    svg(handle).width(w).height(h).style(move |_, _| svg::Style { color: Some(color) })
}

pub fn view<'a>(s: Scene<'a>, screen: Size) -> Element<'a, Message> {
    let (w, h) = (screen.width, screen.height);
    let (v, p) = (s.v, s.palette);
    let a = v.parts;
    let (lx, lw) = ((w * 0.09).round(), (w * 0.34).round());
    let right = lx + lw + RAIL;
    let big = [size::CORNER_X, size::CORNER_Y];
    let none = [0.0; 2];
    let seen = 1.0 - a.fade;

    // The ground: over the still while its dots grow; on the way out it
    // closes in to the column and leaves with it.
    let lift = -a.column * h;
    let ground: Element<'a, Message> = match v.sheet {
        Sheet::Dots { t_ms } => shader(Dots { ground: p.ground, t_ms }).width(w).height(h).into(),
        Sheet::Flat => {
            let (left, cut) = (a.part * lx, a.part * (w - lx - lw));
            pin(slab(p.ground, w - left - cut, h)).x(left).y(if v.leaving { lift } else { 0.0 }).into()
        }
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
    let top = (h * 0.096).round();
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
    let title = container(words("locked".into(), type_::LETTERING, type_::TITLE, ink(p.ink))).width(lw - 2.0).height(NOTCH).align_x(Horizontal::Right).center_y(NOTCH);
    let column = stack![
        pin(rail(10, h * 0.82, [none, none, none, [RAIL, size::CORNER_Y]])).x(0.0),
        pin(rail(11, h - 38.0, [none, [RAIL, size::CORNER_Y], none, none])).x(RAIL + lw).y(38.0),
        pin(slab(p.plate, lw, h)).x(RAIL),
        pin(shader(window(0, [none, none, big, big], [0.0, 0.0, a.swirl_top * top, 0.0])).width(lw).height(top)).x(RAIL),
        pin(title).x(RAIL).y(top),
        pin(shader(window(1, [big, big, none, none], [a.swirl_bottom * below, 0.0, 0.0, 0.0])).width(lw).height(below)).x(RAIL).y(top + NOTCH),
    ]
    .width(lw + 2.0 * RAIL)
    .height(h);

    // Top right: the date, the time in dots.
    let pitch = (h * 0.026).min((w * 0.57 - 140.0) / 33.0).floor().max(1.0);
    let across = 33.0 * pitch;
    let unit = |i: usize| (seen * (1.0 - a.top[i]), -14.0 * a.top[i]);
    let (date_alpha, date_drop) = unit(0);
    let (time_alpha, time_drop) = unit(1);
    let date = row![
        words(s.date.to_string(), type_::LETTERING, type_::TITLE, faded(p.ink, date_alpha)),
        Space::new().width(Length::Fill),
        words(s.uptime.to_string(), type_::TEXT, type_::OPTION, faded(p.ink_2, date_alpha)),
    ]
    .align_y(iced::Alignment::Center)
    .width(across - 5.0)
    .height(NOTCH);
    let (digits, dw, dh) = clock(s.time, f64::from(pitch));
    let field = picture(&FIELD, 40.0);

    // The plates hang off the right rail, the lowest 1.05 column offsets
    // above the floor. They are cut at the rail: they come out from under it.
    let floor = h - (lx * 1.05) - h * 0.44;
    let mode_y = floor - MODE.1;
    let password_y = mode_y - size::SPACE_1 - PASSWORD.1;
    let plate = |slot, (pw, ph): (f32, f32)| shader(Plate { slot, color: p.plate, radii: [none, big, big, none], inset: [0.0; 4], slits: [[0.0; 2]; 2], ring: 0.0 }).width(pw).height(ph);
    let content = |i: usize| (1.0 - a.content[i], -14.0 * a.content[i]);

    // The row of shapes, cut 6px into the field; the caret; the word.
    let shape = |name: &str, x: f32| {
        let handle = SHAPES.iter().find(|(n, _)| *n == name).map(|(_, h)| h.clone());
        pin(match handle {
            Some(handle) => Element::from(tinted(handle, 40.0, 40.0, ink(p.accent_fill))),
            None => Space::new().into(),
        })
        .x(x)
        .y(12.0)
    };
    let (field_alpha, field_drop) = content(0);
    let mut letters = stack![Space::new().width(672.0).height(64.0)];
    if v.shapes.is_empty() && v.broken.is_empty() {
        letters = letters.push(pin(words(v.placeholder.to_string(), type_::DOTS, type_::QUIET, faded(p.ink_2, field_alpha))).x(24.0).y(12.0));
    }
    for one in &v.shapes {
        letters = letters.push(shape(one.name, 12.0 + one.x + v.shift));
    }
    if let Some(x) = v.caret {
        letters = letters.push(pin(slab(Rgba { a: field_alpha, ..p.accent }, 3.0, 38.0)).x(12.0 + x).y(13.0));
    }
    let unlock = mouse_area(container(words("unlock".into(), type_::LETTERING, type_::MENU, faded(p.accent, field_alpha))).padding([0, 12]))
        .on_press(Message::Stroke(Stroke::Enter))
        .interaction(iced::mouse::Interaction::Pointer);
    let password = stack![
        plate(20, PASSWORD),
        pin(container(letters).width(666.0).height(64.0).clip(true)).x(38.0).y(16.0 + field_drop),
        pin(container(unlock).width(PASSWORD.0 - 20.0).height(44.0).align_x(Horizontal::Right)).y(26.0 + field_drop),
    ];
    let (mode_alpha, mode_drop) = content(4);
    let mode = stack![
        plate(21, MODE),
        pin(mouse_area(words(s.mode.to_string(), type_::LETTERING, type_::MENU_SM, faded(p.accent, mode_alpha)))
            .on_press(Message::Mode)
            .interaction(iced::mouse::Interaction::Pointer))
        .x(78.0)
        .y(12.0 + mode_drop),
    ];
    // The captions are a tab above the plate, so nothing below them moves.
    let caption = |words_: String| container(words(words_, type_::TEXT, type_::CAPTION, ink(p.on_swirl_3))).padding([0, 12]).style(move |_| container::background(ink(p.swirl[2])));
    let mut captions = row![].spacing(8.0);
    if let Some(warn) = v.warn.clone().filter(|_| !v.leaving) {
        captions = captions.push(caption(warn));
    }
    if v.caps && !v.leaving {
        captions = captions.push(caption("caps lock is on".into()));
    }
    let hang = stack![
        pin(password).x(-a.plates[0] * PASSWORD.0).y(password_y),
        pin(mode).x(-a.plates[2] * MODE.0).y(mode_y),
        pin(captions).x(44.0 - a.plates[0] * PASSWORD.0).y(password_y - 10.0 - type_::CAPTION.1),
    ]
    .width(w - right)
    .height(h * 0.56);

    // Shapes that break up do so where they stood: nothing here moves.
    let mut broken = stack![Space::new().width(672.0).height(64.0)];
    for one in &v.broken {
        broken = broken.push(shape(one.name, 12.0 + one.x));
    }

    let mut all = stack![
        still,
        ground,
        pin(tinted(field.0, field.1, field.2, faded(p.plate, seen * (1.0 - a.field)))).x(w - 30.0 - field.1).y(h * 0.44),
        pin(container(date).height(NOTCH)).x(right + 44.0).y(top + date_drop),
        pin(tinted(digits, dw, dh, faded(p.ink, time_alpha))).x(right + 44.0).y(top + NOTCH + 14.0 + time_drop),
        pin(container(hang).clip(true)).x(right).y(h * 0.44),
        pin(container(broken).width(666.0).height(64.0).clip(true)).x(right + 38.0).y(h * 0.44 + password_y + 16.0),
        pin(column).x(lx - RAIL).y(lift),
    ]
    .width(Length::Fill)
    .height(Length::Fill);
    if let Some(emblem) = &v.emblem {
        all = all.push(pin(crate::mark::view(emblem, p)).x(w - 72.0 - 232.0 - MARGIN).y(h - 64.0 - 96.0 - MARGIN));
    }
    all.into()
}

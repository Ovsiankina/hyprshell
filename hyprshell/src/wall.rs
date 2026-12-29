//! The wallpaper: plain ground with one swirl column in the middle, the date
//! in its notch, a ghost clock and the dot field. Or the swirl over the whole
//! screen. Or a picture, over all of it or in the column where the paint was;
//! it comes in slats over what was there. It takes no input.

use crate::quads::{Quads, Shape};
use crate::slats::{Picture, Slats, Window};
use crate::swirl::Swirl;
use hyprshell_core::Rgba;
use hyprshell_core::config::SwirlMode;
use hyprshell_core::dots;
use hyprshell_core::theme::{size, text as type_};
use hyprshell_core::view::WallView;
use hyprshell_core::wall::{Base, Fit, LATE_MS, Pic};
use iced::alignment::Horizontal;
use iced::widget::text::LineHeight;
use iced::widget::{column, container, pin, shader, stack, svg, text};
use iced::{Color, Element, Font, Length, Rectangle, Size};
use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock, Mutex};

/// The column, and the sheet on both sides of its windows.
const COLUMN: f32 = 320.0;
const PAD: f32 = 12.0;
/// The notch that holds the date: two lines of lettering.
const NOTCH: f32 = 92.0;
const LINE: f32 = 38.0;
/// The dot field starts this far right of the column, this far down.
const FIELD: (f32, f32) = (10.0, 300.0);
/// The ghost clock starts this far left of the column, this far down.
const GHOST: (f32, f32) = (300.0, 60.0);
/// Field units across the output's diagonal.
const UNITS: f32 = 30.0;
const SEED: f32 = 31.0;

/// One picture, by the size in pixels of the outputs it was made for, and all
/// of them.
pub type Cuts = BTreeMap<(u32, u32), Arc<Picture>>;
pub type Pictures = BTreeMap<Pic, Cuts>;

pub fn view<'a, Message: 'a>(v: &WallView, pictures: &Pictures) -> Element<'a, Message> {
    let p = &v.palette;
    let (w, h) = (v.output.0 as f32, v.output.1 as f32);
    let a = v.arrival;
    let screen = v.swirl == SwirlMode::Screen;
    let x = ((w - COLUMN) / 2.0).round();
    // A window onto the paint. In `panel` mode the pattern belongs to `panel`,
    // a box at `left` on the surface; in `screen` mode to the whole output.
    let swirl = |slot, left: f32, panel: [f32; 2], eye: [f32; 2], radii, inset| Swirl {
        slot,
        phase: v.phase + SEED,
        origin: if screen { [0.0; 2] } else { [-left, 0.0] },
        eye: if screen { [w / 2.0, h / 2.0] } else { [panel[0] * eye[0], panel[1] * eye[1]] },
        diagonal: w.hypot(h),
        units: UNITS,
        radii,
        inset,
        inks: p.swirl,
        dim: p.swirl_dim,
        half: screen,
    };
    let ground = slab(p.ground, w, h);

    // The two windows of the column share one pattern, a sixth above the
    // date and the rest below it.
    let above = (h - NOTCH) / 6.0;
    let below = h - NOTCH - above;
    let inner = COLUMN - 2.0 * PAD;
    let part = |x, y, width, height| Rectangle { x, y, width, height };
    let picture = |slot: usize, pic: &Pic, fit: Fit, ms: f32| {
        // One of another size until this output's own is there.
        let cuts = pictures.get(pic)?;
        let picture = v.pixels.and_then(|size| cuts.get(&size)).or_else(|| cuts.values().next())?.clone();
        let windows = match fit {
            Fit::Screen => [Some(Window { rect: part(0.0, 0.0, w, h), late: 0.0, round: [false; 2] }), None],
            Fit::Column => [
                Some(Window { rect: part(x + PAD, 0.0, inner, above), late: 0.0, round: [false, true] }),
                Some(Window { rect: part(x + PAD, above + NOTCH, inner, below), late: LATE_MS, round: [true, false] }),
            ],
        };
        Some(shader(Slats { slot: slot as u32, picture, windows, ms }).width(w).height(h))
    };
    let under = match &v.base {
        Base::Picture(pic, fit) => picture(0, pic, *fit, f32::INFINITY),
        _ => None,
    };
    let coming = || v.coming.iter().enumerate().filter_map(|(i, c)| picture(i + 1, &c.pic, c.fit, c.ms));

    if !v.base.has_column() {
        let full = (v.base == Base::Swirl).then(|| {
            let full = swirl(2, 0.0, [w, h], [0.5, 0.5], [[0.0; 2]; 4], [a.full * h, 0.0, 0.0, 0.0]);
            shader(full).width(w).height(h)
        });
        return coming().fold(stack![ground, full, under], |all, one| all.push(one)).into();
    }

    let big = [size::CORNER_X, size::CORNER_Y];
    let none = [0.0; 2];
    let window = |slot, radii, inset| swirl(slot, x, [COLUMN, h], [0.62, 0.58], radii, inset);
    let line = |words: &str| {
        text(words.to_string())
            .font(Font::with_name(type_::LETTERING))
            .size(type_::TITLE.0)
            .line_height(LineHeight::Absolute(LINE.into()))
            .color(ink(p.ink))
    };
    let date = container(column![line(&v.day), line(&v.date)].align_x(Horizontal::Right))
        .width(inner)
        .height(NOTCH)
        .align_x(Horizontal::Right)
        .center_y(NOTCH);
    // Under a picture that stands there is no paint.
    let painted = v.base.paints();
    let upper = painted.then(|| pin(shader(window(0, [none, none, big, big], [0.0, 0.0, a.top * above, 0.0])).width(inner).height(above)).x(PAD));
    let lower = painted.then(|| {
        pin(shader(window(1, [big, big, none, none], [a.bottom * below, 0.0, 0.0, 0.0])).width(inner).height(below)).x(PAD).y(above + NOTCH)
    });
    let pillar = stack![slab(p.plate, COLUMN, h), upper, pin(date).x(PAD).y(above), lower];

    // Ghosts: `plate` on `ground`, decoration only.
    let ghost = |(handle, w, h): (svg::Handle, f32, f32)| {
        let color = ink(p.plate);
        svg(handle).width(w).height(h).style(move |_, _| svg::Style { color: Some(color) })
    };
    let slate = stack![
        ground,
        pin(ghost(FIELD_SVG.clone())).x(x + COLUMN + FIELD.0).y(FIELD.1),
        pin(ghost(clock(&v.time))).x(x - GHOST.0).y(GHOST.1),
        pin(pillar).x(x).y(-a.column * h),
        under,
    ];
    coming().fold(slate, |all, one| all.push(one)).width(Length::Fill).height(Length::Fill).into()
}

type Dots = (svg::Handle, f32, f32);

fn drawn(rows: &[impl AsRef<str>], pitch: f64) -> Dots {
    let (svg, w, h) = dots::svg(rows, pitch);
    (svg::Handle::from_memory(svg.into_bytes()), w, h)
}

static FIELD_SVG: LazyLock<Dots> = LazyLock::new(|| drawn(&dots::FIELD, dots::FIELD_PITCH));

/// The time in dots. It is drawn anew once per minute, not once per view.
fn clock(time: &str) -> Dots {
    static LAST: Mutex<Option<(String, Dots)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    match &*last {
        Some((shown, picture)) if shown == time => picture.clone(),
        _ => {
            let picture = drawn(&dots::digits(time), dots::DIGIT_PITCH);
            *last = Some((time.to_string(), picture.clone()));
            picture
        }
    }
}

fn slab(color: Rgba, w: f32, h: f32) -> Quads {
    let shape: Shape = (Rectangle::with_size(Size::new(w, h)), 0.0, ink(color));
    Quads { size: Size::new(w, h), shapes: vec![shape] }
}

fn ink(c: Rgba) -> Color {
    Color::from_rgba(c.r, c.g, c.b, c.a)
}

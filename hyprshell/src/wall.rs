//! The wallpaper: plain ground with one swirl column in the middle, the date
//! in its notch, a ghost clock and the dot field. Or, in its other mode, the
//! swirl over the whole screen, or an image file and nothing else. It takes no
//! input.

use crate::freeze::{Freeze, Frozen};
use crate::quads::{Quads, Shape};
use crate::swirl::Swirl;
use hyprshell_core::Rgba;
use hyprshell_core::config::SwirlMode;
use hyprshell_core::dots;
use hyprshell_core::snip::Rect;
use hyprshell_core::theme::{size, text as type_};
use hyprshell_core::view::WallView;
use hyprshell_core::wall::Wallpaper;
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

/// The picture, by the size in pixels of the output it was made for.
pub type Pictures = BTreeMap<(u32, u32), Arc<Frozen>>;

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

    if v.mode == Wallpaper::Picture {
        // Until it is decoded there is only the ground.
        let Some(frozen) = v.pixels.and_then(|size| pictures.get(&size)) else { return ground.into() };
        let hole = Rect { x: 0, y: 0, w: frozen.frame.width as i32, h: frozen.frame.height as i32 };
        let picture = Freeze { frozen: frozen.clone(), hole, scrim: p.scrim };
        return stack![ground, shader(picture).width(w).height(h)].into();
    }

    if v.mode == Wallpaper::Swirl {
        let full = swirl(2, 0.0, [w, h], [0.5, 0.5], [[0.0; 2]; 4], [a.full * h, 0.0, 0.0, 0.0]);
        return stack![ground, shader(full).width(w).height(h)].into();
    }

    // The two windows of the column share one pattern, a sixth above the
    // date and the rest below it.
    let above = (h - NOTCH) / 6.0;
    let below = h - NOTCH - above;
    let inner = COLUMN - 2.0 * PAD;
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
    let pillar = stack![
        slab(p.plate, COLUMN, h),
        pin(shader(window(0, [none, none, big, big], [0.0, 0.0, a.top * above, 0.0])).width(inner).height(above)).x(PAD),
        pin(date).x(PAD).y(above),
        pin(shader(window(1, [big, big, none, none], [a.bottom * below, 0.0, 0.0, 0.0])).width(inner).height(below))
            .x(PAD)
            .y(above + NOTCH),
    ];

    // Ghosts: `plate` on `ground`, decoration only.
    let ghost = |(handle, w, h): (svg::Handle, f32, f32)| {
        let color = ink(p.plate);
        svg(handle).width(w).height(h).style(move |_, _| svg::Style { color: Some(color) })
    };
    stack![
        ground,
        pin(ghost(FIELD_SVG.clone())).x(x + COLUMN + FIELD.0).y(FIELD.1),
        pin(ghost(clock(&v.time))).x(x - GHOST.0).y(GHOST.1),
        pin(pillar).x(x).y(-a.column * h),
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

type Picture = (svg::Handle, f32, f32);

fn picture(rows: &[impl AsRef<str>], pitch: f64) -> Picture {
    let (svg, w, h) = dots::svg(rows, pitch);
    (svg::Handle::from_memory(svg.into_bytes()), w, h)
}

static FIELD_SVG: LazyLock<Picture> = LazyLock::new(|| picture(&dots::FIELD, dots::FIELD_PITCH));

/// The time in dots. It is drawn anew once per minute, not once per view.
fn clock(time: &str) -> Picture {
    static LAST: Mutex<Option<(String, Picture)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    match &*last {
        Some((shown, picture)) if shown == time => picture.clone(),
        _ => {
            let picture = picture(&dots::digits(time), dots::DIGIT_PITCH);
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

//! The wallpaper: plain ground with one swirl column in the middle, the date
//! in its notch, a ghost clock and the dot field. Or the same parts in other
//! places ([`scene`]), or the swirl over the whole screen. Or a picture, over all of it or in the column where the paint was;
//! it comes in slats over what was there. It takes no input.

use crate::hit::Hit;
use crate::cd;
use crate::feed;
use crate::living;
use crate::plate::Plate;
use crate::quads::{Quads, Shape};
use crate::slats::{Picture, Slats, Window};
use crate::swirl::Swirl;
use hyprshell_core::Rgba;
use hyprshell_core::cd as cd_core;
use hyprshell_core::config::SwirlMode;
use hyprshell_core::dots;
use hyprshell_core::sheets::{Sheets, WORKSPACE};
use hyprshell_core::theme::{Palette, size, text as type_};
use hyprshell_core::view::WallView;
use hyprshell_core::wall::{Arrival, Base, COLUMN, Fit, LATE_MS, Pic};
use iced::alignment::Horizontal;
use iced::widget::text::LineHeight;
use iced::widget::{column, container, pin, shader, stack, svg, text};
use iced::{Color, Element, Font, Length, Rectangle, Size};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// The sheet on both sides of the column's windows.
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

pub fn view<'a, Message: Clone + 'a>(v: &WallView, pictures: &Pictures, discs: &[cd::Cut], on_peek: impl Fn(bool) -> Message) -> Element<'a, Message> {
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
    // The gap grows no faster than the paint around it arrives.
    let player = v.cd.as_ref().and_then(|c| Some((cd_core::place(&v.base, (w, h))?, c.open * (1.0 - a.bottom))));
    let the_cd = || v.cd.as_ref().zip(player).map(|(c, (place, open))| {
        let hit = pin(container(Hit).width(place.side).height(place.side)).x(place.at[0]).y(place.at[1]);
        stack![cd::view(c, place, open, discs, p, (w, h), &on_peek), hit]
    });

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

    if let Some(sheets) = v.base.sheets() {
        let own = Scene { sheets, palette: p, size: (w, h), slot: 0, time: &v.time, workspace: &v.workspace, date: Some([&v.day, &v.date]), away: a, player };
        let field = living::view(v.dots.clone(), p.plate, dots::FIELD_PITCH as f32 * sheets.scale((w, h)));
        // In `screen` mode it is the paint of every other surface.
        let paint = |slot, eye, seed| Swirl { phase: v.phase + if screen { SEED } else { seed }, ..swirl(slot, 0.0, [w, h], eye, [[0.0; 2]; 4], [0.0; 4]) };
        return coming().fold(stack![scene(&own, field, paint), feed::view(v), the_cd()], |all, one| all.push(one)).into();
    }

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
    let date = container(date([&v.day, &v.date], p.ink, 1.0))
        .width(inner)
        .height(NOTCH)
        .align_x(Horizontal::Right)
        .center_y(NOTCH);
    // Under a picture that stands there is no paint.
    let painted = v.base.paints();
    let upper = painted.then(|| pin(shader(window(0, [none, none, big, big], [0.0, 0.0, a.top * above, 0.0])).width(inner).height(above)).x(PAD));
    let mut pillar = stack![slab(p.plate, COLUMN, h), upper, pin(date).x(PAD).y(above)];
    if painted {
        let lower = cd_core::part([x + PAD, above + NOTCH, inner, below], [true, true, false, false], [a.bottom * below, 0.0, 0.0, 0.0], player);
        for (([left, y, w, h], round, inset), slot) in lower.into_iter().zip(1..) {
            pillar = pillar.push(pin(shader(window(slot, round.map(|r| big.map(|v| v * r)), inset)).width(w).height(h)).x(left - x).y(y));
        }
    }

    let slate = stack![
        ground,
        pin(living::view(v.dots.clone(), p.plate, dots::FIELD_PITCH as f32)).x(x + COLUMN + FIELD.0).y(FIELD.1),
        pin(ghost(clock(&v.time), p.plate, 1.0)).x(x - GHOST.0).y(GHOST.1),
        number(&v.workspace, [w - WORKSPACE[0], WORKSPACE[1]], p.plate, 1.0),
        feed::view(v),
        pin(pillar).x(x).y(-a.column * h),
        the_cd(),
        under,
    ];
    coming().fold(slate, |all, one| all.push(one)).width(Length::Fill).height(Length::Fill).into()
}

/// One of [`Sheets`] on a screen of this size, or in small on a slat of the
/// wallpaper menu.
pub struct Scene<'s> {
    pub sheets: Sheets,
    pub palette: &'s Palette,
    pub size: (f32, f32),
    /// The first of three slots, for the plates and for the paint.
    pub slot: u32,
    pub time: &'s str,
    pub workspace: &'s str,
    pub date: Option<[&'s str; 2]>,
    pub away: Arrival<f32>,
    /// Where the player is, and how far the second window has parted for it.
    pub player: Option<(cd_core::Place, f32)>,
}

/// `paint` gives the paint for a slot, an eye in parts of the screen and a seed.
pub fn scene<'a, Message: 'a>(s: &Scene, field: Element<'a, Message>, paint: impl Fn(u32, [f32; 2], f32) -> Swirl) -> Element<'a, Message> {
    let (p, d, (w, h)) = (s.palette, s.sheets.design(), s.size);
    let k = s.sheets.scale(s.size);
    let clock_at = s.sheets.clock(s.size);
    let radii = |round: [bool; 4]| round.map(|r| if r { [size::CORNER_X * k, size::CORNER_Y * k] } else { [0.0; 2] });
    let mut all = stack![
        slab(p.ground, w, h),
        pin(field).x(d.dots[0] * k).y(d.dots[1] * k),
        pin(ghost(clock(s.time), p.plate, k)).x(clock_at[0]).y(clock_at[1]),
        number(s.workspace, s.sheets.workspace(s.size), p.plate, k),
    ];
    for (part, slot) in d.sheets.iter().zip(s.slot..) {
        let [x, y, w, h] = s.sheets.place(part.at, s.size);
        let [dx, dy] = part.from.slide(s.away.column, w, h);
        let plate = Plate { slot, color: p.plate, radii: radii(part.round), inset: [0.0; 4], slits: [[0.0; 2]; 2], ring: 0.0 };
        all = all.push(pin(shader(plate).width(w).height(h)).x(x + dx).y(y + dy));
    }
    if let Some(inner) = d.inner {
        let [x, y, w, h] = s.sheets.place(inner, s.size);
        all = all.push(pin(hollow(w, h, size::CORNER_X * k, size::CORNER_Y * k, p.plate).opacity(1.0 - s.away.inner)).x(x).y(y));
    }
    let windows = d.paint.iter().zip([None, s.player]).flat_map(|(part, player)| {
        let at = s.sheets.place(part.at, s.size);
        cd_core::part(at, part.round, part.from.cover(s.away.bottom, at[2], at[3]), player)
    });
    for (([x, y, w, h], round, inset), slot) in windows.zip(s.slot..) {
        let radii = round.map(|r| [size::CORNER_X * k * r, size::CORNER_Y * k * r]);
        let window = Swirl { radii, inset, ..paint(slot, d.eye, d.seed) };
        all = all.push(pin(shader(window).width(w).height(h)).x(x).y(y));
    }
    let words = s.date.map(|lines| {
        let color = Rgba { a: p.ink.a * (1.0 - s.away.date), ..p.ink };
        let [right, middle] = d.date.map(|v| v * k);
        // 1px up: Slate Grid sits lower here than in the browser.
        pin(container(date(lines, color, k)).width(right).align_x(Horizontal::Right)).y(middle - (LINE + 1.0) * k)
    });
    all.push(words).into()
}

/// Weekday over day and month.
fn date<'a, Message: 'a>(lines: [&str; 2], color: Rgba, scale: f32) -> Element<'a, Message> {
    let line = |words: &str| {
        text(words.to_string())
            .font(Font::with_name(type_::LETTERING))
            .size(type_::TITLE.0 * scale)
            .line_height(LineHeight::Absolute((LINE * scale).into()))
            .color(ink(color))
    };
    let [day, date] = lines;
    column![line(day), line(date)].align_x(Horizontal::Right).into()
}

/// A box in this color, but for an ellipse around its bottom left corner.
fn hollow<'a>(w: f32, h: f32, rx: f32, ry: f32, color: Rgba) -> svg::Svg<'a> {
    shape(&format!("M0 0H{w}V{h}H{rx}A{rx} {ry} 0 0 0 0 {}Z", h - ry), w, h, color)
}

/// What rounds the corners of the box it lies over: all outside of them.
pub fn frame<'a>(w: f32, h: f32, r: f32, color: Rgba) -> svg::Svg<'a> {
    let (x, y) = (w - r, h - r);
    shape(&format!("M0 0V{h}H{w}V0ZM{r} 0H{x}A{r} {r} 0 0 1 {w} {r}V{y}A{r} {r} 0 0 1 {x} {h}H{r}A{r} {r} 0 0 1 0 {y}V{r}A{r} {r} 0 0 1 {r} 0Z"), w, h, color)
}

/// An SVG path in one color.
fn shape<'a>(path: &str, w: f32, h: f32, color: Rgba) -> svg::Svg<'a> {
    let picture = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><path d="{path}"/></svg>"#);
    let color = ink(color);
    svg(svg::Handle::from_memory(picture.into_bytes())).width(w).height(h).style(move |_, _| svg::Style { color: Some(color) })
}

pub type Dots = (svg::Handle, f32, f32);

/// Ghosts: `plate` on `ground`, decoration only.
pub fn ghost<'a>((handle, w, h): Dots, color: Rgba, scale: f32) -> svg::Svg<'a> {
    let color = ink(color);
    svg(handle).width(w * scale).height(h * scale).style(move |_, _| svg::Style { color: Some(color) })
}

pub fn drawn(rows: &[impl AsRef<str>], pitch: f64) -> Dots {
    let (svg, w, h) = dots::svg(rows, pitch);
    (svg::Handle::from_memory(svg.into_bytes()), w, h)
}

/// The workspace in the clock's dots, half as large, from its top right corner.
fn number<'a, Message: 'a>(workspace: &str, [right, top]: [f32; 2], color: Rgba, scale: f32) -> Option<Element<'a, Message>> {
    let scale = scale / 2.0;
    (!workspace.is_empty()).then(|| {
        let dots = clock(workspace);
        let x = right - dots.1 * scale;
        pin(ghost(dots, color, scale)).x(x).y(top).into()
    })
}

/// The time or a workspace in dots. The last few are kept: each is drawn once,
/// not once per view.
fn clock(time: &str) -> Dots {
    static LAST: Mutex<Vec<(String, Dots)>> = Mutex::new(Vec::new());
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, picture)) = last.iter().find(|(shown, _)| shown == time) {
        return picture.clone();
    }
    let picture = drawn(&dots::digits(time), dots::DIGIT_PITCH);
    if last.len() == 8 {
        last.remove(0);
    }
    last.push((time.to_string(), picture.clone()));
    picture
}

pub fn slab(color: Rgba, w: f32, h: f32) -> Quads {
    let shape: Shape = (Rectangle::with_size(Size::new(w, h)), 0.0, ink(color));
    Quads { size: Size::new(w, h), shapes: vec![shape] }
}

fn ink(c: Rgba) -> Color {
    Color::from_rgba(c.r, c.g, c.b, c.a)
}

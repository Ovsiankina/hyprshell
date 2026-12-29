//! The wallpaper menu: run's bar, and under it every wallpaper as a slat with
//! the selected one open, its name, and five buttons. The surface keeps its
//! full size; every part is placed by the numbers of its view.

use crate::buttons::{self, Button, Under, spaced};
use crate::face::Face;
use crate::icons;
use crate::lettering::{chip, ink, known_width, words};
use crate::plate::Plate;
use crate::quads::{Quads, Shape};
use crate::run::{BAR_H, BAR_W, Bar, JOIN, held, hit, join, notches, plate};
use crate::swirl::Swirl;
use crate::wall::{self, Dots, Scene};
use hyprshell_core::config::SwirlMode;
use hyprshell_core::cut::Kind;
use hyprshell_core::dots;
use hyprshell_core::notify::fit;
use hyprshell_core::sheets::Sheets;
use hyprshell_core::snip::Rect;
use hyprshell_core::theme::{size, text as type_};
use hyprshell_core::wall::{Arrival, Show};
use hyprshell_core::wall_menu::{Button as Does, Hand, PAD, SLAT, SlatView, WallMenuView};
use iced::widget::{Space, container, image, mouse_area, pin, shader, stack, svg};
use iced::{ContentFit, Element, Length, Rectangle, Size};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::LazyLock;

/// The widget to focus as soon as the surface opens.
pub const ID: &str = "walls";
pub const HEIGHT: f32 = BAR_H + PLATE;
const PLATE: f32 = 398.0;
const TALL: f32 = SLAT.1 as f32;
/// From the top of the plate: the name, 1px up as its font sits lower here than
/// in the browser, the line under it, and the buttons.
const NAME: f32 = 342.0;
const LINE: f32 = 367.0;
const FOOT: f32 = 342.0;
const NAME_X: f32 = 24.0;
/// Between the name, the buttons and `use`, and from there to the edge.
const APART: f32 = 20.0;
const BUTTON_PAD: f32 = 14.0;
const USE_PAD: f32 = 12.0;
const RING: f32 = 3.0;
/// The mark of the one in use.
const DOT: f32 = 12.0;
const DOT_UP: f32 = 10.0;
/// The slate wallpaper in small: its column, the paint in it, the date's
/// notch, the upper window, and the dots from the middle of the slat.
const COLUMN: f32 = 96.0;
const WINDOW: f32 = 88.0;
const NOTCH: f32 = 28.0;
const UPPER: f32 = (TALL - NOTCH) / 6.0;
const FIELD: (f32, f32) = (52.0, 90.0);
const FIELD_PITCH: f64 = 12.0;
/// The first slot of the plates and of the paint of [`sheets`], and how many
/// each of them has.
const SHEETS: u32 = 40;
const SLOTS: u32 = 3;

/// The small pictures, by their file.
pub type Small = HashMap<PathBuf, image::Handle>;

/// The parts in sight, for snip. In the coordinates of the surface.
pub fn boxes(v: &WallMenuView) -> [(&'static str, Rect); 2] {
    let bar = Rect { x: ((v.width - BAR_W) / 2.0) as i32, y: 0, w: BAR_W as i32, h: BAR_H as i32 };
    [("wallpapers", Rect { x: 0, y: BAR_H as i32, w: v.width as i32, h: PLATE as i32 }), ("search", bar)]
}

pub fn view<'a, Message: Clone + 'a>(v: &WallMenuView, small: &Small, on: fn(Hand) -> Message) -> Element<'a, Message> {
    let bar = Bar {
        palette: &v.palette,
        swirl: v.swirl,
        phase: v.phase,
        output: v.size,
        surface: v.width,
        paint: [(23.0, Kind::Two), (37.0, Kind::Ends)],
        shutter: v.parts.paint,
        away: v.parts.field,
        ring: Some(2),
        open: v.open,
    };
    let typed: fn(String) -> Hand = Hand::Type;
    let bar = bar.view(ID, &v.text, "find a picture", typed).map(on);
    // Leaving, it takes no click: see `run::view`.
    let none = (!v.open).then(|| pin(hit(0.0, 0.0)));
    stack![
        pin(body(v, small).map(on)).y(BAR_H - JOIN - v.parts.body * PLATE),
        pin(bar).x((v.width - BAR_W) / 2.0).y(-v.parts.top * BAR_H),
        none
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

/// The plate with the slats, joined to the bar.
fn body<'a>(v: &WallMenuView, small: &Small) -> Element<'a, Hand> {
    let p = &v.palette;
    let w = v.width;
    let big = [size::CORNER_X, size::CORNER_Y];
    let button = |name, under, on, does| Button { icon: None, name, under: Some(under), on, on_press: Hand::Button(does), on_menu: None, drop: 0.0 };
    let line = |words: &str| Under::Words(words.into());
    let mut all = vec![
        button("fit", line(v.fit), false, Does::Fit),
        button("its colors", Under::Inks(v.inks), v.colors, Does::Colors),
        button("change", line(v.change), false, Does::Change),
        button("on", line(v.on), false, Does::On),
        Button { icon: Some(icons::DICE), name: "random", under: None, on: false, on_press: Hand::Button(Does::Random), on_menu: None, drop: 0.0 },
    ];
    for (button, drop) in all.iter_mut().zip(v.parts.buttons) {
        button.drop = drop;
    }
    let (wide, row) = spaced(p, 10, BUTTON_PAD, all);
    let use_w = known_width("use", type_::LETTERING, type_::MENU_SM.0) + 2.0 * USE_PAD;
    let use_x = w - APART - use_w;
    let row_x = use_x - APART - wide;
    let take = v.usable.then(|| {
        let word = words("use".into(), type_::LETTERING, type_::MENU_SM, ink(p.accent));
        let word = container(word).width(use_w).height(buttons::HEIGHT).padding(iced::Padding::ZERO.top(8.0).left(USE_PAD));
        Face::new(word).hover(chip(30, p.plate_hi)).on_press(Some(Hand::Use)).drop(v.parts.buttons[5])
    });
    let cut = |words: &str, font, size: f32| {
        fit(words, (row_x - APART - NAME_X).max(0.0), 1, "...", |s| known_width(s, font, size)).pop().unwrap_or_default()
    };
    let name = words(cut(&v.name, type_::LETTERING, type_::HEAD.0), type_::LETTERING, type_::HEAD, ink(p.ink));
    let line = words(cut(&v.line, type_::TEXT, type_::SMALL.0), type_::TEXT, type_::SMALL, ink(p.ink_2));
    let top = JOIN;
    stack![
        Space::new().width(w).height(JOIN + PLATE),
        pin(shader(plate(1, p.plate, [big; 4])).width(w).height(PLATE)).y(top),
        Quads { size: Size::new(w, JOIN + 1.0), shapes: join(p.plate, (w - BAR_W) / 2.0) },
        pin(slats(v, small)).x(PAD).y(top + PAD),
        pin(name).x(NAME_X).y(top + NAME),
        pin(line).x(NAME_X).y(top + LINE),
        pin(row).x(row_x).y(top + FOOT),
        pin(held(take)).x(use_x).y(top + FOOT),
        held(v.open.then(|| pin(hit(w, PLATE)).y(top))),
    ]
    .into()
}

fn slats<'a>(v: &WallMenuView, small: &Small) -> Element<'a, Hand> {
    let p = &v.palette;
    let wide = v.width - 2.0 * PAD;
    let mut layers = stack![Space::new().width(wide).height(TALL)];
    let mut marks: Vec<Shape> = Vec::new();
    for s in &v.slats {
        let slat = match (&s.show, s.ready.as_ref().and_then(|path| small.get(path))) {
            (Show::Slate, _) => Some(slate(v, s)),
            (Show::Sheets(kind), _) => Some(sheets(v, s, *kind)),
            (Show::Swirl, _) => Some(shader(paint(v, s, 2, 44.0, 24.0, [[size::CELL; 2]; 4])).width(s.w).height(TALL).into()),
            (_, Some(picture)) => {
                // Its middle, as wide as the slat.
                let w = (s.w.round() as u32).clamp(1, SLAT.0);
                let middle = Rectangle { x: (SLAT.0 - w) / 2, y: 0, width: w, height: SLAT.1 };
                let picture = image(picture.clone()).crop(middle).content_fit(ContentFit::Fill).border_radius(size::CELL);
                Some(picture.width(s.w).height(TALL).into())
            }
            // The plate shows until it is ready.
            _ => None,
        };
        layers = layers.push(pin(held::<Hand>(slat)).x(s.x));
        if s.used {
            for (side, color) in [(DOT + 2.0 * RING, p.plate), (DOT, p.accent_fill)] {
                let far = (side - DOT) / 2.0;
                let at = Rectangle { x: s.x + (s.w - side) / 2.0, y: TALL - DOT_UP - DOT - far, width: side, height: side };
                marks.push((at, side / 2.0, ink(color)));
            }
        }
    }
    // Every picture lies over the quads of its own layer.
    layers = layers.push(Quads { size: Size::new(wide, TALL), shapes: marks });
    let ring = v.slats.iter().find(|s| s.over && !s.open).map(|s| {
        let ring = Plate { ring: RING, ..plate(3, p.accent, [[size::CELL; 2]; 4]) };
        pin(shader(ring).width(s.w).height(TALL)).x(s.x)
    });
    mouse_area(layers.push(held(ring)))
        .on_move(|at| Hand::Point(at.x))
        .on_exit(Hand::Leave)
        .on_press(Hand::Press)
        .on_scroll(|delta| Hand::Scroll(notches(delta)))
        .into()
}

/// The slate wallpaper on a slat: its middle.
fn slate<'a>(v: &WallMenuView, s: &SlatView) -> Element<'a, Hand> {
    let p = &v.palette;
    let round = [size::CELL; 2];
    let small = [size::CORNER_X * 0.3, size::CORNER_Y * 0.3];
    // A slat that is narrower than the paint has the paint's edges for its own.
    let thin = s.w < COLUMN;
    let (outer, inner) = if thin { (round, [0.0; 2]) } else { ([0.0; 2], small) };
    let wide = s.w.min(WINDOW);
    let x = (s.w - wide) / 2.0;
    let color = ink(p.plate);
    let field = {
        let (handle, w, h) = FIELD_SVG.clone();
        svg(handle).width(w).height(h).style(move |_, _| svg::Style { color: Some(color) })
    };
    let whole = |x, width, radius, color| (Rectangle { x, y: 0.0, width, height: TALL }, radius, ink(color));
    let mut back = vec![whole(0.0, s.w, size::CELL, p.ground)];
    let column = s.w.min(COLUMN);
    back.push(whole((s.w - column) / 2.0, column, 0.0, p.plate));
    let dots = (s.w / 2.0 > FIELD.0).then(|| {
        let left = s.w / 2.0 + FIELD.0;
        container(field).width(s.w - left).clip(true)
    });
    stack![
        Quads { size: Size::new(s.w, TALL), shapes: back },
        pin(shader(paint(v, s, 3, 31.0, 60.0, [outer, outer, inner, inner])).width(wide).height(UPPER)).x(x),
        pin(shader(paint(v, s, 4, 31.0, 60.0, [inner, inner, outer, outer])).width(wide).height(TALL - UPPER - NOTCH)).x(x).y(UPPER + NOTCH),
        pin(held(dots)).x(s.w / 2.0 + FIELD.0).y(FIELD.1),
    ]
    .into()
}

static FIELD_SVG: LazyLock<Dots> = LazyLock::new(|| wall::drawn(&dots::FIELD, FIELD_PITCH));

/// The fields of [`Sheets::ALL`], at the pitch of the screen.
static FIELDS: LazyLock<[Dots; 4]> = LazyLock::new(|| Sheets::ALL.map(|kind| wall::drawn(kind.design().rows, dots::FIELD_PITCH)));

/// One of the sheets on a slat: all of it when the slat is open, else what
/// matters in it.
fn sheets<'a>(v: &WallMenuView, s: &SlatView, kind: Sheets) -> Element<'a, Hand> {
    let p = &v.palette;
    let (w, k) = (SLAT.0 as f32, kind.scale((SLAT.0 as f32, TALL)));
    let slot = SHEETS + SLOTS * kind as u32;
    let x = (s.w / 2.0 - if s.open { w / 2.0 } else { kind.design().slat * k }).round();
    let small = Scene { sheets: kind, palette: p, size: (w, TALL), slot, time: &v.time, workspace: "", date: None, away: Arrival::default(), player: None };
    let field = wall::ghost(FIELDS[kind as usize].clone(), p.plate, k);
    let paint = |slot, eye: [f32; 2], seed| {
        let paint = paint(v, s, slot, seed, 60.0, [[0.0; 2]; 4]);
        match v.swirl {
            SwirlMode::Screen => paint,
            _ => Swirl { eye: [PAD + s.x + x + eye[0] * w, BAR_H + PAD + eye[1] * TALL], ..paint },
        }
    };
    // The clip is square.
    let edge = wall::frame(s.w, TALL, size::CELL, p.plate);
    // A stack does not clip its first child.
    stack![Space::new().width(s.w).height(TALL), pin(wall::scene(&small, field.into(), paint)).x(x), edge].clip(true).into()
}

/// Paint whose eye is the middle of a slat.
fn paint(v: &WallMenuView, s: &SlatView, slot: u32, seed: f32, units: f32, radii: [[f32; 2]; 4]) -> Swirl {
    let (w, h) = (v.size.0 as f32, v.size.1 as f32);
    let screen = v.swirl == SwirlMode::Screen;
    Swirl {
        slot,
        phase: v.phase + if screen { 31.0 } else { seed },
        origin: if screen { [(w - v.width) / 2.0, 0.0] } else { [0.0; 2] },
        eye: if screen { [w / 2.0, h / 2.0] } else { [PAD + s.x + s.w / 2.0, BAR_H + PAD + TALL / 2.0] },
        diagonal: w.hypot(h),
        units,
        radii,
        inset: [0.0; 4],
        inks: v.palette.swirl,
        dim: v.palette.swirl_dim,
        half: screen,
    }
}

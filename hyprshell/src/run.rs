//! Run: a search bar hanging from the top centre of the screen, between two
//! swirl windows, and under it the workspaces or the matches.
//!
//! The surface keeps its full size; every part is placed by the numbers of
//! its `RunView`. What hangs under the bar is drawn before it and passes
//! behind it.

use crate::hit::Hit;
use crate::options::NOTCH;
use crate::plate::Plate;
use crate::quads::{CORNER, Quads, Shape, flare};
use crate::swirl::Swirl;
use hyprshell_core::Rgba;
use hyprshell_core::apps::Row;
use hyprshell_core::config::SwirlMode;
use hyprshell_core::cut::{End, Kind};
use hyprshell_core::run::{Do, PAGE};
use hyprshell_core::snip::Rect;
use hyprshell_core::theme::{Palette, size, text as type_};
use hyprshell_core::view::{CellView, MatchView, MatchesView, MiniView, PreviewsView, RunView};
use iced::alignment::Vertical;
use iced::font::{Family, Weight};
use iced::mouse::ScrollDelta;
use iced::widget::text::{LineHeight, Wrapping};
use iced::widget::{Space, container, image, mouse_area, pin, row, shader, stack, svg, text, text_input};
use std::collections::HashMap;
use iced::{Background, Border, Color, ContentFit, Element, Font, Length, Padding, Point, Rectangle, Size};
use std::path::Path;
use std::sync::LazyLock;

/// The surface: as wide as the previews, as tall as the longest list.
pub const SIZE: (u32, u32) = (1040, (BAR_H + LIST_MAX) as u32);
/// The widget to focus as soon as the surface opens.
pub const ID: &str = "run";

const W: f32 = 1040.0;
pub const BAR_W: f32 = size::RUN_WIDTH;
pub const BAR_H: f32 = 56.0;
const BAR_X: f32 = (W - BAR_W) / 2.0;
const PAD: f32 = size::SPACE_3;
/// A swirl window, and the field between the two.
const WINDOW: (f32, f32) = (96.0, size::SPACE_5);
const FIELD_W: f32 = BAR_W - 2.0 * (PAD + WINDOW.0);
/// A part drops this far into place.
const DROP: f32 = 14.0;
/// The curve that ties the previews to the bar, and the strip of plate
/// behind the bar's round corners: one corner high.
pub const JOIN: f32 = size::CORNER_Y;
/// From one cell to the next: a fifth of the row, gaps of 8 between.
const CELL_STEP: f32 = (W - 2.0 * PAD + 8.0) / 5.0;
/// The design's 196.8 x 110.7 (16:9), on whole pixels: the ring, the
/// outline under it and the plates are not drawn by the same code, and on
/// parts of a pixel their edges would not meet.
const CELL_W: f32 = 197.0;
const CELL_H: f32 = 111.0;
const ROW_H: f32 = CELL_H + 2.0 * PAD;
/// A cell falls this far and grows from this much smaller.
const CELL_FALL: f32 = 46.0;
const CELL_SHRINK: f32 = 0.14;
const RING: f32 = 3.0;
const TILE: f32 = 28.0;
const ICON: f32 = 24.0;
/// The matches: a row, a rule with its margins, and the longest list.
const LINE: f32 = 44.0;
const RULE: f32 = 15.0;
const LIST_MAX: f32 = 2.0 * RULE + PAGE as f32 * LINE + PAD;
/// A picture has this many pixels for each one of its place, so that it
/// stays sharp on a monitor at any scale.
const SHARP: f32 = 2.0;
/// Field units across the output's diagonal.
const UNITS: f32 = 30.0;

/// The pictures of the windows, by `Mini::id`.
pub type Pictures = HashMap<String, image::Handle>;

/// A window to take pictures of, and how large.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Want {
    pub id: String,
    pub size: (u32, u32),
    pub live: bool,
}

/// Every window in the row, while the row is what run shows.
pub fn wants(v: &RunView) -> Vec<Want> {
    let row = v.previews.as_ref().filter(|_| v.open && v.matches.is_none());
    let windows = row.into_iter().flat_map(|r| &r.cells).flat_map(|c| &c.windows).filter(|m| !m.mini.id.is_empty());
    let pixels = |long: f32| (long * SHARP).round().max(1.0) as u32;
    windows
        .map(|m| {
            let (w, h) = mini_size(m, CELL_W, CELL_H);
            Want { id: m.mini.id.clone(), size: (pixels(w), pixels(h)), live: m.mini.live }
        })
        .collect()
}

/// A window's size in a cell of `w` by `h`.
fn mini_size(m: &MiniView, w: f32, h: f32) -> (f32, f32) {
    ((m.mini.w * 0.96 - 0.01) * w, (m.mini.h * 0.94 - 0.01) * h)
}

pub fn view<'a, Message: Clone + 'a>(v: &RunView, pictures: &Pictures, on_input: fn(String) -> Message, on: fn(Do) -> Message) -> Element<'a, Message> {
    let previews = v.previews.as_ref().map(|r| pin(previews(v, r, pictures, on)).y(row_top(r)));
    let matches = v.matches.as_ref().map(|m| {
        let tall = list_height(m);
        pin(list(v, m, tall, on)).x(BAR_X).y(list_top(m, tall))
    });
    // Leaving, it takes no click. An empty rectangle, because a surface
    // with no `Hit` at all keeps the region it had.
    let none = (!v.open).then(|| pin(hit(0.0, 0.0)));
    // What hangs under the bar passes behind it: the bar is drawn last.
    let bar = Bar {
        palette: &v.palette,
        swirl: v.swirl,
        phase: v.phase,
        output: v.size,
        surface: W,
        paint: [(64.0, Kind::Slash), (71.0, Kind::Slash)],
        shutter: v.shutter,
        away: v.field,
        ring: None,
        open: v.open,
    };
    let bar = bar.view(ID, &v.text, "run anything", on_input);
    stack![held(previews), held(matches), pin(bar).x(BAR_X).y(-v.top * BAR_H), none].width(Length::Fill).height(Length::Fill).into()
}

/// Where the previews and the list are on the surface, on their way or home.
fn row_top(r: &PreviewsView) -> f32 {
    BAR_H - JOIN - r.away * ROW_H
}

fn list_top(m: &MatchesView, tall: f32) -> f32 {
    BAR_H - JOIN - m.away * tall
}

/// The pointer over part `i`, whose corner is at `x`, `y`: where it is on the
/// surface, because the part moves and a pointer at rest does not.
fn hover<Message>(i: usize, (x, y): (f32, f32), on: fn(Do) -> Message) -> impl Fn(Point) -> Message {
    move |at| on(Do::Hover(i, ((at.x + x).round() as i32, (at.y + y).round() as i32)))
}

/// The parts in sight, for snip. In the coordinates of the surface.
pub fn boxes(v: &RunView) -> impl Iterator<Item = (&'static str, Rect)> {
    let under = (BAR_H - JOIN) as i32;
    let list = v.matches.as_ref().map(|m| ("matches", Rect { x: BAR_X as i32, y: under, w: BAR_W as i32, h: list_height(m) as i32 }));
    let row = v.previews.as_ref().filter(|_| list.is_none()).map(|_| ("workspaces", Rect { x: 0, y: under, w: W as i32, h: ROW_H as i32 }));
    let bar = ("run", Rect { x: BAR_X as i32, y: 0, w: BAR_W as i32, h: BAR_H as i32 });
    row.into_iter().chain(list).chain([bar])
}

/// The search bar: the field between two windows onto the paint. The wallpaper
/// menu has one too.
pub struct Bar<'p> {
    pub palette: &'p Palette,
    pub swirl: SwirlMode,
    pub phase: f32,
    pub output: (u32, u32),
    /// How wide the surface is; the bar is in its middle.
    pub surface: f32,
    /// The seed and the cut of the left window and of the right one.
    pub paint: [(f32, Kind); 2],
    /// How far the windows are shut, and how far away the field is, 1 to 0.
    pub shutter: f32,
    pub away: f32,
    /// The slot of the plate that frames the field.
    pub ring: Option<u32>,
    pub open: bool,
}

impl Bar<'_> {
    /// It uses plate 0 and swirls 0 and 1.
    pub fn view<'a, Message: Clone + 'a>(&self, id: &'static str, text: &str, quiet: &'static str, on_input: fn(String) -> Message) -> Element<'a, Message> {
        let (v, p) = (self, self.palette);
        let bar_x = (v.surface - BAR_W) / 2.0;
        let big = [size::CORNER_X, size::CORNER_Y];
        let radii = [[0.0; 2], [0.0; 2], big, big];
        let screen = v.swirl == SwirlMode::Screen;
        let (out_w, out_h) = (v.output.0 as f32, v.output.1 as f32);
        let window = |slot: u32, eye: [f32; 2], end| {
            let (seed, cut) = v.paint[slot as usize];
            shader(Swirl {
                slot,
                phase: v.phase + if screen { 31.0 } else { seed },
                origin: if screen { [(out_w - v.surface) / 2.0, 0.0] } else { [0.0; 2] },
                eye: if screen { [out_w / 2.0, out_h / 2.0] } else { [bar_x + BAR_W * eye[0], BAR_H * eye[1]] },
                diagonal: out_w.hypot(out_h),
                units: UNITS,
                radii,
                inset: [0.0, 0.0, v.shutter * WINDOW.1, 0.0],
                inks: p.swirl,
                dim: p.swirl_dim,
                half: screen,
            }
            .cut(cut, end))
            .width(WINDOW.0)
            .height(WINDOW.1)
        };
        let shown = (1.0 - v.away).clamp(0.0, 1.0);
        let (value, selection) = (ink(p.ink, shown), ink(p.accent_fill, 0.3 * shown));
        let field = text_input("", text)
            .id(id)
            .on_input(on_input)
            .font(Font::with_name(type_::TEXT))
            .size(22.0)
            .line_height(LineHeight::Absolute(type_::OPTION.1.into()))
            .padding(Padding::from([(WINDOW.1 - type_::OPTION.1) / 2.0, size::SPACE_4]))
            .width(FIELD_W)
            // The plate shows through. iced draws the caret in the text's color
            // and has no color for selected text, so the selection is a tint.
            .style(move |_, _| text_input::Style {
                background: Background::Color(Color::TRANSPARENT),
                border: Border::default(),
                icon: value,
                placeholder: value,
                value,
                selection,
            });
        // The field has one font for its text and its placeholder; the design
        // has two, so the quiet words are a text of their own under it.
        let quiet = text.is_empty().then(|| {
            container(line(quiet, Font::with_name(type_::DOTS), (type_::QUIET.0, WINDOW.1), ink(p.ink_2, shown)))
                .padding(Padding::ZERO.left(size::SPACE_4).top(2.0))
        });
        let ring = v.ring.map(|slot| {
            let color = Rgba { a: shown, ..p.accent };
            shader(Plate { ring: RING, ..plate(slot, color, [[size::CORNER_SM_X, size::CORNER_SM_Y]; 4]) }).width(FIELD_W).height(WINDOW.1)
        });
        stack![
            shader(plate(0, p.plate, radii)).width(BAR_W).height(BAR_H),
            pin(window(0, [0.06, 0.2], End::Right)).x(PAD),
            pin(window(1, [0.94, 0.8], End::Left)).x(BAR_W - PAD - WINDOW.0),
            pin(stack![Space::new().width(FIELD_W).height(WINDOW.1), held(quiet), field, held(ring)]).x(PAD + WINDOW.0).y(-DROP * v.away),
            v.open.then(|| pin(hit(BAR_W, BAR_H))),
        ]
        .into()
    }
}

/// The bar flares out into the plate under it: a strip as wide as the bar at
/// `x`, and a hollow corner on each side of it.
pub fn join(color: Rgba, x: f32) -> Vec<Shape> {
    let color = ink(color, 1.0);
    let mut join: Vec<Shape> = vec![(Rectangle { x, y: 0.0, width: BAR_W, height: JOIN + 1.0 }, 0.0, color)];
    join.extend(flare(x, x + BAR_W, JOIN + 1.0, CORNER, color));
    join
}

/// The five workspaces on their plate, with the curve that joins it to the bar.
fn previews<'a, Message: Clone + 'a>(v: &RunView, r: &PreviewsView, pictures: &Pictures, on: fn(Do) -> Message) -> Element<'a, Message> {
    let p = &v.palette;
    let big = [size::CORNER_X, size::CORNER_Y];
    let mut layers = stack![
        Space::new().width(W).height(JOIN + ROW_H),
        pin(shader(plate(1, p.plate, [big; 4])).width(W).height(ROW_H)).y(JOIN),
        Quads { size: Size::new(W, JOIN + 1.0), shapes: join(p.plate, BAR_X) },
    ];
    for (i, c) in r.cells.iter().enumerate() {
        // How much of the ring is on this cell: its windows give way to it.
        let ringed = (1.0 - (r.ring - i as f32).abs()).clamp(0.0, 1.0);
        let grown = 1.0 - CELL_SHRINK * c.drop;
        let (w, h) = (CELL_W * grown, CELL_H * grown);
        let x = cell_x(i as f32) + (CELL_W - w) / 2.0;
        let y = JOIN + PAD + (CELL_H - h) / 2.0 - CELL_FALL * c.drop;
        let pressed = mouse_area(cell(p, c, pictures, i, r.cells.len(), ringed, w, h, on))
            .on_move(hover(i, (x, row_top(r) + y), on))
            .on_press(on(Do::Press(i)));
        layers = layers.push(pin(pressed).x(x).y(y));
    }
    let line = Rgba { a: 1.0 - r.ring_faint, ..p.ink };
    let ring = shader(Plate { ring: RING, ..plate(14, line, [[size::CELL; 2]; 4]) }).width(CELL_W).height(CELL_H);
    layers.push(pin(ring).x(cell_x(r.ring)).y(JOIN + PAD)).push(v.open.then(|| pin(hit(W, ROW_H)).y(JOIN))).into()
}

/// Where cell `i` starts; the ring is between two cells on its way.
fn cell_x(i: f32) -> f32 {
    (PAD + i * CELL_STEP).round()
}

/// One workspace: its windows where they are tiled, each with the first
/// letter of its app, or its number in dots when it is empty.
#[allow(clippy::too_many_arguments)]
fn cell<'a, Message: Clone + 'a>(p: &Palette, c: &CellView, pictures: &Pictures, i: usize, of: usize, ringed: f32, w: f32, h: f32, on: fn(Do) -> Message) -> Element<'a, Message> {
    let shown = (1.0 - c.drop).clamp(0.0, 1.0);
    let small = [size::CELL; 2];
    let big = [size::CORNER_X, size::CORNER_Y];
    // The row's outer cells follow the plate's corners.
    let radii = [small, small, if i + 1 == of { big } else { small }, if i == 0 { big } else { small }];
    let slot = 4 + 2 * i as u32;
    // The workspace we are on has an outline.
    let outline = c.current.then(|| shader(Plate { ring: RING, ..plate(slot + 1, Rgba { a: shown, ..p.accent_fill }, radii) }).width(w).height(h));
    let mut layers = stack![shader(plate(slot, Rgba { a: shown, ..p.ground }, radii)).width(w).height(h), outline];
    if c.windows.is_empty() {
        layers = layers.push(container(digits(c.number, 1.0 - c.wipe, ink(p.plate, shown))).center_x(w).center_y(h));
    }
    for (j, m) in c.windows.iter().enumerate() {
        // The picked cell pulls its windows apart and its letters forward.
        let (shrink, grow) = (1.0 - 0.07 * ringed, 1.0 + 0.18 * ringed);
        let (mw, mh) = mini_size(m, w, h);
        let (from_x, from_y) = m.mini.enters();
        let x = (0.02 + m.mini.x * 0.96) * w + mw * (1.0 - shrink) / 2.0 + from_x * mw * m.slide;
        let y = (0.03 + m.mini.y * 0.94) * h + mh * (1.0 - shrink) / 2.0 + from_y * mh * m.slide;
        let tile = TILE * (1.0 - m.pop).max(0.0) * grow * w / CELL_W;
        let letter = m.mini.letter.filter(|_| tile > 1.0).map(|letter| {
            let slit = ink(p.slit, shown);
            container(line(letter.to_string(), bold(), (19.0 * tile / TILE, tile), ink(p.ink, shown)))
                .center(tile)
                .style(move |_| container::Style {
                    background: Some(Background::Color(slit)),
                    border: Border { radius: size::CELL.into(), ..Default::default() },
                    ..Default::default()
                })
        });
        // A flat dark rectangle until there is a picture.
        let (fill, edge) = (ink(p.scrim_ink, shown), ink(p.accent_fill, shown));
        let (mw, mh) = ((mw * shrink).max(0.0), (mh * shrink).max(0.0));
        let picture = pictures.get(&m.mini.id).filter(|_| m.picture > 0).map(|picture| {
            // Inside the line around it.
            let picture = image(picture.clone()).content_fit(ContentFit::Fill).border_radius(1.0).opacity(shown);
            container(picture.width((mw - 2.0).max(0.0)).height((mh - 2.0).max(0.0))).padding(1.0)
        });
        let window = container(stack![Space::new().width(mw).height(mh), held(picture), container(letter).center_x(mw).center_y(mh)])
            .width(mw)
            .height(mh)
            .clip(true)
            .style(move |_| container::Style {
                background: Some(Background::Color(fill)),
                border: Border { color: edge, width: 1.0, radius: 2.0.into() },
                ..Default::default()
            });
        let window = mouse_area(window).on_press(on(Do::PressWindow(i, j))).on_middle_press(on(Do::CloseWindow(i, j)));
        layers = layers.push(pin(window).x(x).y(y));
    }
    // Nothing to see, but it must be there: when the last layer of a clipped
    // part draws nothing, iced 0.14 merges the layers above into it and cuts
    // them to this cell (`target_index` in `iced_graphics` `Stack::merge`).
    layers = layers.push(Quads { size: Size::new(w, h), shapes: vec![(Rectangle::with_size(Size::new(w, h)), 0.0, Color::TRANSPARENT)] });
    container(layers).width(w).height(h).clip(true).into()
}

/// A number as dots, the way the prototype's `digits` draws it: seven
/// columns and six rows per figure, `visible` of its width from the left.
fn digits(number: u32, visible: f32, color: Color) -> Quads {
    const PITCH: f32 = 7.0;
    const R: f32 = PITCH * 0.41;
    // One figure per line, one row per byte, the left column in bit 6.
    const FIGURES: [[u8; 6]; 10] = [
        [0b0111110, 0b1100011, 0b1101011, 0b1101011, 0b1100011, 0b0111110],
        [0b0011000, 0b0111000, 0b0011000, 0b0011000, 0b0011000, 0b1111111],
        [0b1111110, 0b0000011, 0b0111111, 0b1100000, 0b1100000, 0b1111111],
        [0b1111110, 0b0000011, 0b0011110, 0b0000011, 0b0000011, 0b1111110],
        [0b1100011, 0b1100011, 0b1111111, 0b0000011, 0b0000011, 0b0000011],
        [0b1111111, 0b1100000, 0b1111110, 0b0000011, 0b0000011, 0b1111110],
        [0b0111110, 0b1100000, 0b1111110, 0b1100011, 0b1100011, 0b0111110],
        [0b1111111, 0b0000011, 0b0000110, 0b0001100, 0b0001100, 0b0001100],
        [0b0111110, 0b1100011, 0b0111110, 0b1100011, 0b1100011, 0b0111110],
        [0b0111110, 0b1100011, 0b0111111, 0b0000011, 0b0000011, 0b0111110],
    ];
    let figures: Vec<usize> = number.to_string().bytes().map(|b| (b - b'0') as usize).collect();
    let cols = figures.len() * 8 - 1;
    let mut shapes = Vec::new();
    for (n, figure) in figures.iter().enumerate() {
        for (row, bits) in FIGURES[*figure].iter().enumerate() {
            for col in (0..7).filter(|col| bits & (0b1000000 >> col) != 0) {
                let at = |i: usize| (i as f32 + 0.5) * PITCH - R;
                let x = at(n * 8 + col);
                if x + R < visible * cols as f32 * PITCH {
                    shapes.push((Rectangle { x, y: at(row), width: 2.0 * R, height: 2.0 * R }, R, color));
                }
            }
        }
    }
    Quads { size: Size::new(cols as f32 * PITCH, 6.0 * PITCH), shapes }
}

/// How many of the rows stand above the second rule: the sum and the apps.
fn found(m: &MatchesView) -> usize {
    m.rows.iter().filter(|r| matches!(r.row, Row::Sum(_) | Row::App(_))).count()
}

fn list_height(m: &MatchesView) -> f32 {
    RULE + m.rows.len() as f32 * LINE + if found(m) > 0 { RULE } else { 0.0 } + PAD
}

/// The matches on their plate, which starts behind the bar's round corners.
fn list<'a, Message: Clone + 'a>(v: &RunView, m: &MatchesView, tall: f32, on: fn(Do) -> Message) -> Element<'a, Message> {
    let p = &v.palette;
    let big = [size::CORNER_X, size::CORNER_Y];
    let small = [size::CORNER_SM_X, size::CORNER_SM_Y];
    let wide = BAR_W - 2.0 * PAD;
    let found = found(m);
    let top = |i: usize| JOIN + RULE + i as f32 * LINE + if i >= found && found > 0 { RULE } else { 0.0 };
    let rule = |y: f32| (Rectangle { x: PAD, y: y + 6.0, width: wide, height: size::SPACE_1 }, 0.0, ink(p.ground, 1.0));
    let mut rules = vec![rule(JOIN)];
    if found > 0 {
        rules.push(rule(top(found) - RULE));
    }
    let mut layers = stack![
        shader(plate(2, p.plate, [[0.0; 2], [0.0; 2], big, big])).width(BAR_W).height(JOIN + tall),
        Quads { size: Size::new(BAR_W, JOIN + tall), shapes: rules },
    ];
    for (i, r) in m.rows.iter().enumerate() {
        let selected = i == m.selected;
        let shown = (1.0 - r.drop).clamp(0.0, 1.0);
        let y = top(i) - DROP * r.drop;
        if selected {
            layers = layers.push(pin(shader(plate(3, Rgba { a: shown, ..p.plate_hi }, [small; 4])).width(wide).height(LINE)).x(PAD).y(y));
        }
        let pressed = mouse_area(found_row(p, r, selected, shown, wide))
            .on_move(hover(i, (BAR_X + PAD, list_top(m, tall) + y), on))
            .on_press(on(Do::Press(i)))
            .on_scroll(move |delta| on(Do::Scroll(notches(delta))));
        layers = layers.push(pin(pressed).x(PAD).y(y));
    }
    layers.push(v.open.then(|| pin(hit(BAR_W, tall)).y(JOIN))).into()
}

/// Down is positive.
pub fn notches(delta: ScrollDelta) -> f32 {
    match delta {
        ScrollDelta::Lines { y, .. } => -y,
        ScrollDelta::Pixels { y, .. } => -y / NOTCH,
    }
}

/// One match: what it is, the typed letters underlined, and on the
/// selected one what enter does.
fn found_row<'a, Message: 'a>(p: &Palette, r: &MatchView, selected: bool, shown: f32, wide: f32) -> Element<'a, Message> {
    let plain = Font::with_name(type_::TEXT);
    let small = |words: String| line(words, plain, type_::SMALL, ink(p.ink_2, shown));
    let typed = |words: &str| line(words.to_string(), plain, type_::OPTION, ink(p.ink, shown)).wrapping(Wrapping::None);
    let kind = |name: &str| container(small(name.to_string())).width(76.0);
    let gap = || Space::new().width(14.0);
    let (does, what): (&str, Element<'a, Message>) = match &r.row {
        Row::Sum(value) => (
            "copy",
            row![tile(p, None, Some("=".into()), bold(), shown), gap(), line(value.clone(), bold(), type_::OPTION, ink(p.ink, shown))].align_y(Vertical::Center).into(),
        ),
        Row::App(m) => {
            let app = &m.app;
            let letter = app.name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_lowercase().take(1).collect());
            let sub = app.generic_name.as_deref().unwrap_or_default().to_lowercase();
            // The name stands 4 inside its box, so the gaps beside it are 10.
            let named = name(p, &app.name, &m.hits, selected, shown);
            let parts = row![tile(p, r.icon.as_deref(), letter, bold(), shown), Space::new().width(10.0), named, Space::new().width(10.0), small(sub).wrapping(Wrapping::None)];
            ("open", parts.align_y(Vertical::Center).into())
        }
        Row::Emoji { emoji, note, nerd } => {
            // A colored glyph is drawn whole at any alpha: it waits for its row.
            let glyph = (shown > 0.5).then(|| emoji.tile.into());
            let parts = row![tile(p, None, glyph, if *nerd { *NERD } else { bold() }, shown), Space::new().width(10.0), name(p, emoji.name, &[], selected, shown), Space::new().width(10.0), small(note.to_string()).wrapping(Wrapping::None)];
            ("copy", parts.align_y(Vertical::Center).into())
        }
        Row::Clip(clip) => ("copy", row![kind(if clip.image { "image" } else { "text" }), gap(), typed(&clip.text)].align_y(Vertical::Center).into()),
        Row::Nothing { place, why } => ("", row![kind(place), gap(), typed(why)].align_y(Vertical::Center).into()),
        Row::Command(words) | Row::Action(words) => ("run", row![kind("command"), gap(), typed(words)].align_y(Vertical::Center).into()),
        Row::Search { text: words, .. } => ("search", row![kind("web"), gap(), typed(words)].align_y(Vertical::Center).into()),
    };
    let does = selected.then(|| line(does, plain, type_::SMALL, ink(p.ink, shown)));
    container(row![container(what).width(Length::Fill).clip(true), does].spacing(14.0).align_y(Vertical::Center))
        .width(wide)
        .height(LINE)
        .padding(Padding::ZERO.left(14.0).right(14.0))
        .align_y(Vertical::Center)
        .into()
}

/// An app's name in lettering, the letters that matched underlined. The
/// selected one is white with an outline of solid accent.
fn name<'a, Message: 'a>(p: &Palette, name: &str, hits: &[usize], selected: bool, shown: f32) -> Element<'a, Message> {
    let lettering = Font::with_name(type_::LETTERING);
    let color = ink(if selected { p.on_accent } else { p.accent }, shown);
    let (under, fill) = (ink(p.accent, shown), ink(p.accent_fill, shown));
    let letters = || name.chars().enumerate().map(|(i, c)| {
        // One widget per letter: an underline is as wide as its letter.
        let c = c.to_lowercase().next().unwrap_or(c);
        let letter = line(c.to_string(), lettering, (22.0, type_::MENU_SM.1), color);
        match hits.contains(&i) {
            true => stack![
                letter,
                container(container(Space::new()).width(Length::Fill).height(size::SPACE_1).style(move |_| container::Style {
                    background: Some(Background::Color(under)),
                    ..Default::default()
                }))
                .padding(Padding::ZERO.top(25.0).left(1.0).right(1.0)),
            ]
            .into(),
            false => Element::from(letter),
        }
    });
    let word = || iced::widget::Row::with_children(letters()).padding(Padding::ZERO.left(4.0).right(4.0));
    if !selected {
        return word().into();
    }
    // iced has no text stroke: as in the quit menu, the word on a square of
    // places under itself, 4 to each side and close enough to leave no gap.
    // A stack takes the size of its first layer, so the word is there twice:
    // once for the size, once on top.
    let whole: String = name.chars().map(|c| c.to_lowercase().next().unwrap_or(c)).collect();
    let steps = [-4.0, -2.0, 0.0, 2.0, 4.0];
    let mut layers = stack![word()];
    for (dx, dy) in steps.iter().flat_map(|dx| steps.iter().map(move |dy| (dx, dy))) {
        let copy = line(whole.clone(), lettering, (22.0, type_::MENU_SM.1), fill).wrapping(Wrapping::None);
        layers = layers.push(pin(copy).x(4.0 + dx).y(*dy));
    }
    layers.push(word()).into()
}

/// The small square in front of a match: the app's icon, or a letter.
fn tile<'a, Message: 'a>(p: &Palette, icon: Option<&Path>, letter: Option<String>, font: Font, shown: f32) -> Element<'a, Message> {
    match (icon, icon.and_then(|path| path.extension()).and_then(|e| e.to_str())) {
        (Some(path), Some("svg")) => container(svg(svg::Handle::from_path(path)).width(ICON).height(ICON).opacity(shown)).center(TILE).into(),
        (Some(path), _) => container(image(image::Handle::from_path(path)).width(ICON).height(ICON).opacity(shown)).center(TILE).into(),
        _ => {
            let slit = ink(p.slit, shown);
            container(letter.map(|c| line(c, font, (19.0, TILE), ink(p.ink, shown))))
                .center(TILE)
                .style(move |_| container::Style {
                    background: Some(Background::Color(slit)),
                    border: Border { radius: size::CELL.into(), ..Default::default() },
                    ..Default::default()
                })
                .into()
        }
    }
}

/// A part that may be absent, keeping its place among its siblings. A
/// stack drops a `None`, the parts after it move up one place, and the
/// state of their widgets goes with the place: the field after a part that
/// came or went would lose its focus.
pub fn held<'a, Message: 'a>(part: Option<impl Into<Element<'a, Message>>>) -> Element<'a, Message> {
    part.map_or_else(|| Space::new().into(), Into::into)
}

pub fn plate(slot: u32, color: Rgba, radii: [[f32; 2]; 4]) -> Plate {
    Plate { slot, color, radii, inset: [0.0; 4], slits: [[0.0; 2]; 2], ring: 0.0 }
}

/// A piece of the surface that takes the pointer.
pub fn hit<'a, Message: 'a>(w: f32, h: f32) -> Element<'a, Message> {
    container(Hit).width(w).height(h).into()
}

/// The installed Nerd Font, the one of symbols only if it is there. It has to be
/// named: other icon fonts have other pictures at the same private codepoints,
/// and a glyph without a name takes whichever font comes first.
static NERD: LazyLock<Font> = LazyLock::new(|| {
    let mut fonts = iced::advanced::graphics::text::font_system().write().unwrap();
    let family = |face: &str| face.contains("Nerd Font").then(|| (face != "Symbols Nerd Font", face.to_string()));
    let best = fonts.raw().db().faces().filter_map(|f| family(&f.families.first()?.0)).min();
    best.map_or(bold(), |(_, name)| Font::with_name(name.leak()))
});

fn bold() -> Font {
    Font { family: Family::Name(type_::TEXT), weight: Weight::Semibold, ..Font::DEFAULT }
}

fn line<'a>(words: impl text::IntoFragment<'a>, font: Font, (size, height): (f32, f32), color: Color) -> iced::widget::Text<'a> {
    text(words).font(font).size(size).line_height(LineHeight::Absolute(height.into())).color(color)
}

/// A palette color, `shown` of it.
fn ink(c: Rgba, shown: f32) -> Color {
    Color::from_rgba(c.r, c.g, c.b, c.a * shown)
}

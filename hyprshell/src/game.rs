//! The system overlay: the dimmed screen, a strip of paint with tabs hanging from
//! the top, and the tools as cards that float under them. One surface, drawn
//! as a stack of sheets (`sheet.rs`), because the system card has hundreds of
//! words and is painted with every frame of its swirl.
//!
//! Every place is measured in `docs/design/reference/geometry/game.txt`.
//! Every part is moved by the numbers of its `GameView`, 1 away and 0 home.

use crate::bar::level_ink;
use crate::graph::Graph;
use crate::plate::Plate;
use crate::sheet::{BOLD, Drawing, LETTERING, Pile, Pointer, QUIET, Sheet, Surface, TEXT, Type, fit, ink, width};
use crate::swirl::Swirl;
use crate::system;
use hyprshell_core::Rgba;
use hyprshell_core::config::SwirlMode;
use crate::grain::Grain;
use hyprshell_core::cut::{End, Kind as Cut};
use hyprshell_core::feed;
use hyprshell_core::game::{DASH, DOTS, Extent, LINES, LogView, Shape, Spot, Tool};
use hyprshell_core::grain::Grid;
use hyprshell_core::snip::Kind;
use hyprshell_core::theme::{Palette, size, text as type_};
use hyprshell_core::view::{Body, CardView, GameFrame, GameView, RecorderView, VitalView};
use hyprshell_core::vitals::trace::READOUT;
use iced::mouse::Interaction;
use std::sync::Arc;
use iced::widget::{pin, stack, text_input};
use iced::{Background, Border, Color, Element, Font, Point, Rectangle, Vector};

/// The filter of the process list, while it has the keyboard.
pub const FILTER: &str = "game-filter";

/// The strip of paint with the tabs under it.
const STRIP: (f32, f32) = (960.0, 26.0);
const TAB: f32 = 46.0;
const TAB_PAD: f32 = 18.0;
/// What is left of it when they are many, before the strip gets longer.
const TAB_PAD_LEAST: f32 = 11.0;
const TAB_GAP: f32 = 8.0;
/// How far up the row of tabs leaves: 180% of itself.
const OUT: f32 = 1.8 * TAB;
/// The frame around a card.
const FRAME: f32 = 5.0;
const PAD: f32 = 12.0;
/// The header of a card, and where its body starts.
const HEADER: f32 = 34.0;
pub const BODY: f32 = PAD + HEADER + 8.0;
const BUTTON: f32 = 30.0;
/// A control drops this far into place.
const DROP: f32 = 14.0;
const ROW: f32 = 32.0;
/// A heartbeat and the gap below it.
const BEAT: f32 = (READOUT.rows as u32 * READOUT.pitch) as f32 + size::SPACE_3;
/// A line nobody clicks.
const LINE: f32 = 24.0;
/// Field units across the output's diagonal: in the strip, and in a card.
const UNITS: (f32, f32) = (30.0, 44.0);
/// One slot for the row the pointer is over, one for the one with the keys.
const LIFTS: (u32, u32) = (90, 91);

pub const OPTION: Type = (TEXT, type_::OPTION);
pub const SMALL: Type = (TEXT, type_::SMALL);
pub const SMALL_BOLD: Type = (BOLD, type_::SMALL);
const VALUE: Type = (BOLD, (28.0, 34.0));
const TITLE: Type = (LETTERING, type_::TITLE);
const WORD: Type = (LETTERING, type_::MENU_SM);
/// The lines of the log, as on the wallpaper.
const CODE: Type = (Font::MONOSPACE, (feed::SIZE, feed::LINE));
/// The same words on a tab and under the process list.
pub const WORD_22: Type = (LETTERING, (22.0, 30.0));

const CROSS_SVG: &[u8] = include_bytes!("../assets/icons/cross.svg");
const PIN_SVG: &[u8] = include_bytes!("../assets/icons/pin.svg");
/// The same pin, filled.
const PINNED_SVG: &[u8] = include_bytes!("../assets/icons/pinned.svg");

pub type Page = Sheet<Spot>;

/// What a card is drawn with.
pub struct Pen<'a> {
    pub p: &'a Palette,
    pub over: Option<Spot>,
    pub focus: Option<Spot>,
}

impl Pen<'_> {
    /// A row or a word that answers: it lifts under the pointer and with the
    /// keyboard's focus.
    pub fn control(&self, page: &mut Page, at: (f32, f32, f32, f32), spot: Spot) {
        page.spot(at, spot);
        for (here, slot) in [(self.over, LIFTS.0), (self.focus, LIFTS.1)] {
            if here == Some(spot) {
                page.plates.push((rect(at), small(slot, self.p.plate_hi)));
            }
        }
    }

    fn row(&self, page: &mut Page, y: f32, label: &str, value: &str, x: f32, spot: Spot) {
        self.control(page, (0.0, y, 356.0, ROW), spot);
        page.left(PAD, y + 1.0, label, OPTION, self.p.ink);
        page.left(x, y + 1.0, fit(value, OPTION, 344.0 - x), OPTION, self.p.ink);
    }

    /// A row with the dots of a slider at its end. `slot` is unique among
    /// the sliders of the menu. The row is the spot; the core knows where
    /// in it the dots are.
    fn slider(&self, page: &mut Page, y: f32, label: &str, (value, muted): (f32, bool), slot: u32, spot: Spot) {
        let p = self.p;
        self.control(page, (0.0, y, 356.0, ROW), spot);
        let percent = format!("{:.0}%", value * 100.0);
        let label = fit(label, OPTION, 190.0 - width(&percent, SMALL));
        page.left(PAD, y + 1.0, label.as_str(), OPTION, p.ink);
        page.left(PAD + width(&label, OPTION) + 4.0, y + 7.0, percent, SMALL, p.ink_2);
        page.grain(DOTS, y + 6.0, Grain::new(p, slot, Grid::row(DASH), value, muted));
    }

    /// A word in lettering that does something. `x` is the word's own box,
    /// `pad` around it. Answers how wide the box is.
    pub fn word(&self, page: &mut Page, (x, y): (f32, f32), word: &str, font: Type, pad: f32, lit: bool, spot: Spot) -> f32 {
        let wide = width(word, font) + 2.0 * pad;
        self.control(page, (x, y, wide, 34.0), spot);
        match lit {
            true => page.outlined(x + pad, y + 2.0, word, font, self.p.on_accent, self.p.accent_fill),
            false => page.left(x + pad, y + 2.0, word, font, self.p.accent),
        }
        wide
    }
}

/// `filter` is what typing in the filter sends.
pub fn view<'a, Message: Clone + 'a>(v: &Arc<GameView>, on_pointer: fn(Pointer<Spot>) -> Message, filter: fn(String) -> Message) -> Element<'a, Message> {
    let surface = Surface { view: v.clone(), draw, held: v.held, on_pointer, cursor };
    let field = v.cards.iter().filter(|_| v.typing).find_map(|((x, y), card)| match &card.body {
        Body::System(view, _) => Some((Vector::new(x + PAD, y + BODY) + system::FILTER_AT, &view.filter)),
        _ => None,
    });
    let Some((at, words)) = field else { return surface.into() };
    let p = &v.palette;
    let (ground, text, quiet, slit) = (ink(p.ground), ink(p.ink), ink(p.ink_2), ink(p.slit));
    let input = text_input("filter", words)
        .id(FILTER)
        .on_input(filter)
        .font(TEXT)
        .size(type_::SMALL.0)
        .padding([0.0, 8.0])
        .line_height(iced::widget::text::LineHeight::Absolute(28.0.into()))
        .width(system::FILTER_SIZE.width)
        .style(move |_, _| text_input::Style {
            background: Background::Color(ground),
            border: Border { color: Color::TRANSPARENT, width: 0.0, radius: size::CELL.into() },
            icon: text,
            placeholder: quiet,
            value: text,
            selection: slit,
        });
    stack![surface, pin(input).x(at.x).y(at.y)].into()
}

fn draw(v: &GameView) -> Drawing<Spot> {
    let p = &v.palette;
    let (w, h) = (v.size.0 as f32, v.size.1 as f32);
    let whole = Rectangle { x: 0.0, y: 0.0, width: w, height: h };
    let mut piles = Vec::new();

    let mut back = Page::new(0, Vector::ZERO);
    if let Some(frame) = &v.frame {
        back.block((0.0, 0.0, w, h), 0.0, Rgba { a: p.scrim.a * (1.0 - frame.scrim), ..p.scrim });
        back.spot((0.0, 0.0, w, h), Spot::Scrim);
    }
    if let Some((shape, much)) = v.aim {
        aim(&mut back, p, (w / 2.0, h / 2.0), shape, much);
    }
    piles.push(Pile { clip: whole, sheets: vec![back] });

    let mut region = Vec::new();
    for ((x, y), card) in &v.cards {
        let tall = height(card);
        let faded;
        let p = if card.fade > 0.0 {
            faded = p.faded(1.0 - card.fade);
            &faded
        } else {
            p
        };
        let pen = Pen { p, over: v.over, focus: v.focus };
        let at = Vector::new(*x, *y);
        let box_ = Rectangle { x: *x, y: *y, width: card.tool.width(), height: tall };
        region.push(box_);
        // It rolls down: its frame is cut from the bottom.
        let clip = Rectangle { x: x - 6.0, y: y - 6.0, width: box_.width + 12.0, height: (tall + 12.0) * (1.0 - card.roll) };
        let mut sheets = vec![header(v, card, &pen, at, tall)];
        // Parts are the pin and the cross, then the body's from the top. One
        // that is not there yet has not had its turn.
        let part = |i: usize, dy: f32| {
            let drop = card.parts.get(i + 2).or(card.parts.last()).copied().unwrap_or(0.0);
            (drop < 1.0).then(|| Page::new(key(card.tool, i + 1), at + Vector::new(PAD, BODY + dy - DROP * drop)))
        };
        match &card.body {
            Body::Crosshair { shape, size } => crosshair(&pen, part, &mut sheets, *shape, *size),
            Body::Recorder(r) => recorder(&pen, part, &mut sheets, r),
            Body::Mixer { inputs, device, apps } => mixer(&pen, part, &mut sheets, *inputs, device, apps),
            Body::Keys(all) => keys(&pen, part, &mut sheets, all),
            Body::Vitals(all, fans) => vitals(&pen, part, &mut sheets, all, fans),
            Body::Log(view) => log(&pen, part, &mut sheets, view),
            Body::System(view, joins) => system::panel(&pen, part, &mut sheets, view, *joins, v.typing),
        }
        piles.push(Pile { clip, sheets });
    }

    if let Some(frame) = &v.frame {
        piles.push(Pile { clip: whole, sheets: vec![tabs(v, frame)] });
    }

    Drawing { piles, region: if v.open { vec![whole] } else { region } }
}

fn cursor(spot: Spot) -> Interaction {
    match spot {
        Spot::Scrim | Spot::Card(_) | Spot::Log => Interaction::Idle,
        Spot::Header(_) => Interaction::Grab,
        Spot::Filter => Interaction::Text,
        Spot::Size | Spot::App(_) => Interaction::ResizingHorizontally,
        _ => Interaction::Pointer,
    }
}

fn key(tool: Tool, part: usize) -> u32 {
    (tool as u32 + 1) * 32 + part as u32
}

pub fn height(card: &CardView) -> f32 {
    BODY + PAD
        + match &card.body {
            Body::Crosshair { .. } => 164.0,
            Body::Recorder(_) => 160.0,
            // A side nothing uses says so on one line.
            Body::Mixer { apps, .. } => 72.0 + ROW * apps.len().max(1) as f32,
            Body::System(..) => system::HEIGHT,
            Body::Keys(all) => LINE * all.len().max(1) as f32,
            Body::Log(_) => feed::LINE * LINES as f32,
            Body::Vitals(all, fans) => BEAT * all.len().max(1) as f32 - if fans.is_empty() { size::SPACE_3 } else { 0.0 } + LINE * fans.len().div_ceil(2) as f32,
        }
}

/// The strip of paint, and the tabs that hang from it.
fn tabs(v: &GameView, f: &GameFrame) -> Page {
    let p = &v.palette;
    let time: Type = (LETTERING, type_::MENU_XS);
    let last = width("system overlay", TITLE) + 14.0 + width(&f.time, time);
    let words: Vec<f32> = f.tabs.iter().map(|(tool, ..)| width(tool.name(), WORD_22)).chain([last]).collect();
    let n = words.len() as f32;
    let needs = words.iter().sum::<f32>() + 2.0 * TAB_PAD * n + TAB_GAP * (n - 1.0);
    let least = needs - 2.0 * (TAB_PAD - TAB_PAD_LEAST) * n;
    let (strip_w, strip_h) = (STRIP.0.max(least.ceil()), STRIP.1);
    let mut page = Page::new(1, Vector::new(((v.size.0 as f32 - strip_w) / 2.0).round(), 0.0));
    let end = [size::CORNER_X, size::CORNER_Y];
    let hanging = |slot, color| Plate { slot, color, radii: [[0.0; 2], [0.0; 2], end, end], inset: [0.0; 4], slits: [[0.0; 2]; 2], ring: 0.0 };
    let up = -OUT * f.out;
    // The sheet behind the strip, which shows at its corners.
    page.plates.push((rect((0.0, up, strip_w, strip_h + 1.0)), Plate { radii: [[0.0; 2]; 4], ..hanging(1, p.plate) }));
    page.spots.push((rect((0.0, 0.0, strip_w, strip_h)), None));

    // Each grows by the same share of what is left.
    let spare = (strip_w - needs) / n;
    let mut x = 0.0;
    for (i, word) in words.iter().enumerate() {
        let wide = word + 2.0 * TAB_PAD + spare;
        let (drop, tool) = match f.tabs.get(i) {
            Some((tool, on, drop)) => (*drop, Some((*tool, *on))),
            None => (f.title, None),
        };
        if drop < 1.0 {
            let y = strip_h + up - DROP * drop;
            let over = tool.is_some_and(|(tool, _)| v.over == Some(Spot::Tab(tool)));
            let at = rect((x, y, wide, TAB));
            page.plates.push((at, hanging(2 + i as u32, if over { p.plate_hi } else { p.plate })));
            page.spots.push((at, tool.map(|(tool, _)| Spot::Tab(tool))));
            let from = x + (wide - word) / 2.0;
            match tool {
                Some((tool, true)) => page.outlined(from, y + 8.0, tool.name(), WORD_22, p.on_accent, p.accent_fill),
                Some((tool, false)) => page.left(from, y + 8.0, tool.name(), WORD_22, p.accent),
                None => {
                    page.left(from, y + 3.0, "system overlay", TITLE, p.ink);
                    page.left(from + word - width(&f.time, time), y + 11.0, f.time.as_str(), time, p.ink);
                }
            }
        }
        x += wide + TAB_GAP;
    }

    // It opens downward and outward from the middle, and shuts upward.
    let side = f.wide * strip_w / 2.0;
    let inset = [0.0, side, f.wide.max(f.shut) * strip_h, side];
    let radii = [[0.0; 2], [0.0; 2], end, end];
    let paint = swirl(v, 0, (strip_w, strip_h), [0.3, 0.4], 57.0, UNITS.0, page.at);
    page.swirls.push((rect((0.0, 0.0, strip_w, strip_h)), Swirl { inset, radii, ..paint }.cut(Cut::Ends, End::Right)));
    page
}

/// A window onto the paint of a part of the surface whose corner is `at`.
fn swirl(v: &GameView, slot: u32, (w, h): (f32, f32), eye: [f32; 2], seed: f32, units: f32, at: Vector) -> Swirl {
    let screen = v.swirl == SwirlMode::Screen;
    let (out_w, out_h) = (v.size.0 as f32, v.size.1 as f32);
    Swirl {
        slot,
        phase: v.phase + if screen { 31.0 } else { seed },
        origin: if screen { [0.0; 2] } else { [-at.x, -at.y] },
        eye: if screen { [out_w / 2.0, out_h / 2.0] } else { [w * eye[0], h * eye[1]] },
        diagonal: out_w.hypot(out_h),
        units,
        radii: [[0.0; 2]; 4],
        inset: [0.0; 4],
        inks: v.palette.swirl,
        dim: v.palette.swirl_dim,
        half: screen,
    }
}

/// The card's plate in its frame, and its header: paint, name, pin, cross.
fn header(v: &GameView, card: &CardView, pen: &Pen, at: Vector, tall: f32) -> Page {
    let (p, tool, w) = (pen.p, card.tool, card.tool.width());
    let mut page = Page::new(key(tool, 0), at);
    // After those of the tabs.
    let slot = 12 + 4 * tool as u32;
    let round = |by: f32| [[size::CORNER_X + by, size::CORNER_Y + by]; 4];
    let plate = |slot, color, radii| Plate { slot, color, radii, inset: [0.0; 4], slits: [[0.0; 2]; 2], ring: 0.0 };
    page.plates.push((rect((-FRAME, -FRAME, w + 2.0 * FRAME, tall + 2.0 * FRAME)), plate(slot, p.ground, round(FRAME))));
    page.plates.push((rect((0.0, 0.0, w, tall)), plate(slot + 1, p.plate, round(0.0))));
    page.spot((0.0, 0.0, w, tall), Spot::Card(tool));
    page.spot((0.0, 0.0, w, PAD + HEADER), Spot::Header(tool));

    // From the right: cross, pin, name; the paint takes the rest.
    let end = w - PAD - 2.0 * BUTTON - 2.0 * size::SPACE_2 - 10.0;
    let name = width(tool.name(), TITLE);
    page.left(end - name, 9.0, tool.name(), TITLE, Rgba { a: p.ink.a * (1.0 - card.title), ..p.ink });
    let wide = end - name - PAD - size::SPACE_2 - PAD;
    let (big, corner) = ([size::CORNER_X - 8.0, size::CORNER_Y - 5.0], [size::CORNER_SM_X, size::CORNER_SM_Y]);
    let seed = 20.0 + 9.0 * tool.name().len() as f32;
    let paint = Swirl {
        radii: [big, corner, corner, big],
        inset: [0.0, card.swirl * wide, 0.0, 0.0],
        inks: p.swirl,
        ..swirl(v, 1 + tool as u32, (w, tall), [0.2, 0.08], seed, UNITS.1, at)
    };
    let kind = match tool {
        Tool::Crosshair => Cut::Slash,
        Tool::Recorder => Cut::Two,
        Tool::Mixer => Cut::Arrow,
        Tool::System => Cut::Tally,
        Tool::Keys => Cut::Rake,
        Tool::Log => Cut::Gap,
        Tool::Vitals => Cut::Rake,
    };
    page.swirls.push((rect((PAD, PAD, wide, HEADER)), paint.cut(kind, End::Right)));

    for (i, spot) in [Spot::Pin(tool), Spot::Close(tool)].into_iter().enumerate() {
        let drop = card.parts.get(i).copied().unwrap_or(0.0);
        if drop >= 1.0 {
            continue;
        }
        let x = w - PAD - BUTTON - (1 - i) as f32 * (BUTTON + size::SPACE_2);
        let y = 14.0 - DROP * drop;
        pen.control(&mut page, (x, y, BUTTON, BUTTON), spot);
        let mark = |side: f32| {
            let inset = ((BUTTON - side) / 2.0).ceil();
            Rectangle { x: x + inset, y: y + inset, width: side, height: side }
        };
        match (spot, card.pinned) {
            (Spot::Pin(_), true) => {
                page.plates.push((rect((x, y, BUTTON, BUTTON)), small(slot + 2, p.accent_fill)));
                page.mark(mark(16.0), PINNED_SVG, p.on_accent);
            }
            (Spot::Pin(_), false) => page.mark(mark(16.0), PIN_SVG, p.accent),
            _ => page.mark(mark(17.0), CROSS_SVG, p.accent),
        }
    }
    page
}

fn crosshair(pen: &Pen, part: impl Fn(usize, f32) -> Option<Page>, sheets: &mut Vec<Page>, shape: Shape, much: f32) {
    sheets.extend(part(0, 0.0).map(|mut page| {
        page.block((0.0, 0.0, 356.0, 92.0), size::CELL, pen.p.well);
        aim(&mut page, pen.p, (178.0, 46.0), shape, much);
        page
    }));
    sheets.extend(part(1, 100.0).map(|mut page| {
        pen.row(&mut page, 0.0, "shape", shape.name(), 210.0, Spot::Shape);
        page
    }));
    sheets.extend(part(2, 132.0).map(|mut page| {
        pen.slider(&mut page, 0.0, "size", (much, false), 0, Spot::Size);
        page
    }));
}

/// The crosshair with its middle at a point, as `shape()` in the reference
/// draws it: a dark edge, then the color.
fn aim(page: &mut Page, p: &Palette, (x, y): (f32, f32), shape: Shape, much: f32) {
    // A whole number, so that the lines lie on whole pixels.
    let s = (10.0 + much * 26.0).round();
    let (near, far) = (s * 0.3, s * 0.9);
    let layer = |color: Rgba, wide: f32, dot: f32| {
        let what = match shape {
            Shape::Cross => format!(r#"<path d="M-{far} 0H-{near}M{near} 0H{far}M0 -{far}V-{near}M0 {near}V{far}"/>"#),
            Shape::Circle => format!(r#"<circle r="{}"/><circle r="{dot}"/>"#, s * 0.7),
            Shape::Dot => format!(r#"<circle r="{}"/>"#, s * 0.14),
        };
        format!(r#"<g fill="none" stroke="{}" stroke-opacity="{}" stroke-width="{wide}">{what}</g>"#, color.hex(), color.a)
    };
    let inside = layer(p.scrim_ink, 5.0, 2.2) + &layer(p.swirl[2], 2.0, 0.8);
    let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-{s} -{s} {d} {d}">{inside}</svg>"#, d = 2.0 * s);
    page.picture(Rectangle { x: x - s, y: y - s, width: 2.0 * s, height: 2.0 * s }, svg.into_bytes());
}

fn recorder(pen: &Pen, part: impl Fn(usize, f32) -> Option<Page>, sheets: &mut Vec<Page>, r: &RecorderView) {
    let p = pen.p;
    for (i, (name, kind)) in [("screenshot", Kind::Picture), ("record", Kind::Video)].into_iter().enumerate() {
        let Some(mut page) = part(i, 40.0 * i as f32) else { continue };
        page.left(PAD, 5.0, name, OPTION, p.ink);
        let mut x = 344.0;
        for (word, extent) in [("screen", Extent::Screen), ("area", Extent::Area)] {
            let stops = kind == Kind::Video && r.running.as_ref().is_some_and(|(e, _)| *e == extent);
            let word = if stops { "stop" } else { word };
            x -= width(word, WORD) + 8.0;
            pen.word(&mut page, (x, 3.0), word, WORD, 4.0, stops, Spot::Capture(kind, extent));
            x -= 22.0;
        }
        sheets.push(page);
    }
    sheets.extend(part(2, 80.0).map(|mut page| {
        pen.control(&mut page, (0.0, 0.0, 356.0, ROW), Spot::Recordings);
        page.left(PAD, 1.0, "open recordings", OPTION, p.ink);
        page.left(210.0, 6.0, fit(&r.folder, SMALL, 146.0), SMALL, p.ink_2);
        page
    }));
    sheets.extend(part(3, 112.0).map(|mut page| {
        match &r.running {
            Some((_, words)) => page.left(PAD, 6.0, words.as_str(), SMALL, p.ink_2),
            None => page.left(PAD, 4.0, "not recording", (QUIET, type_::QUIET), p.ink_2),
        }
        page
    }));
}

fn mixer(pen: &Pen, part: impl Fn(usize, f32) -> Option<Page>, sheets: &mut Vec<Page>, inputs: bool, device: &str, apps: &[(String, f32, bool)]) {
    sheets.extend(part(0, 0.0).map(|mut page| {
        let wide = pen.word(&mut page, (PAD, 3.0), "output", WORD, 4.0, !inputs, Spot::Inputs(false));
        pen.word(&mut page, (PAD + wide + 22.0, 3.0), "input", WORD, 4.0, inputs, Spot::Inputs(true));
        page
    }));
    sheets.extend(part(1, 40.0).map(|mut page| {
        pen.row(&mut page, 0.0, "device", device, 174.0, Spot::Device);
        page
    }));
    if apps.is_empty() {
        sheets.extend(part(2, 72.0).map(|mut page| {
            let words = if inputs { "nobody listens" } else { "nothing plays" };
            page.left(PAD, 6.0, words, (QUIET, type_::QUIET_SM), pen.p.ink);
            page
        }));
    }
    for (i, (name, volume, muted)) in apps.iter().enumerate() {
        sheets.extend(part(i + 2, 72.0 + ROW * i as f32).map(|mut page| {
            pen.slider(&mut page, 0.0, &name.to_lowercase(), (*volume, *muted), 1 + i as u32, Spot::App(i));
            page
        }));
    }
}

/// The keys of the shell, a line each.
fn keys(pen: &Pen, part: impl Fn(usize, f32) -> Option<Page>, sheets: &mut Vec<Page>, all: &[(String, String)]) {
    if all.is_empty() {
        sheets.extend(part(0, 0.0).map(|mut page| {
            page.left(PAD, 2.0, "no line has -- [hyprshell]", (QUIET, type_::QUIET_SM), pen.p.ink);
            page
        }));
    }
    for (i, (keys, says)) in all.iter().enumerate() {
        sheets.extend(part(i, LINE * i as f32).map(|mut page| {
            page.left(PAD, 2.0, keys.as_str(), SMALL_BOLD, pen.p.ink);
            page.left(180.0, 2.0, fit(says, SMALL, 244.0), SMALL, pen.p.ink);
            page
        }));
    }
}

/// The vitals of the bar with the heartbeats of their readouts, and the fans.
fn vitals(pen: &Pen, part: impl Fn(usize, f32) -> Option<Page>, sheets: &mut Vec<Page>, all: &[VitalView], fans: &[(String, String)]) {
    let p = pen.p;
    for (i, vital) in all.iter().enumerate() {
        sheets.extend(part(i, BEAT * i as f32).map(|mut page| {
            let (on, lit, unlit) = match vital.alarms {
                true => (p.on_red, p.on_red, Rgba { a: 0.28 * p.on_red.a, ..p.on_red }),
                false => (p.ink, level_ink(p, vital.level), p.slit),
            };
            if vital.alarms {
                page.block((0.0, -4.0, 356.0, BEAT - 4.0), size::CELL, p.red);
            }
            page.left(PAD, 4.0, vital.name, OPTION, on);
            page.left(PAD, 34.0, vital.text.as_str(), VALUE, on);
            // After the graphs of the system panel.
            let graph = Graph::beat(8 + i as u32, &vital.trace, READOUT, lit, unlit);
            page.graphs.push((Rectangle::new(Point::new(344.0 - graph.size().width, 0.0), graph.size()), graph));
            page
        }));
    }
    let y = BEAT * all.len().max(1) as f32;
    for (i, (name, speed)) in fans.iter().enumerate() {
        // Two in a line.
        sheets.extend(part(all.len() + i, y + LINE * (i / 2) as f32).map(|mut page| {
            let (left, right) = if i % 2 == 0 { (PAD, 170.0) } else { (186.0, 344.0) };
            let from = right - width(speed, SMALL);
            page.left(left, 2.0, fit(name, SMALL, from - left - 6.0), SMALL, p.ink_2);
            page.left(from, 2.0, speed.as_str(), SMALL, p.ink);
            page
        }));
    }
}

/// What happened on the desktop, to be read: the end of it, or where somebody
/// scrolled to.
fn log(pen: &Pen, part: impl Fn(usize, f32) -> Option<Page>, sheets: &mut Vec<Page>, v: &LogView) {
    let p = pen.p;
    sheets.extend(part(0, 0.0).map(|mut page| {
        let (wide, tall) = (Tool::Log.width() - 2.0 * PAD, feed::LINE * LINES as f32);
        page.spot((0.0, 0.0, wide, tall), Spot::Log);
        if pen.focus == Some(Spot::Log) {
            page.plates.push((rect((0.0, 0.0, wide, tall)), small(LIFTS.1, p.plate_hi)));
        }
        let letter = width("0", CODE);
        for (i, (time, words)) in v.rows.iter().enumerate() {
            let y = feed::LINE * i as f32;
            page.left(PAD, y, time.as_str(), CODE, p.accent);
            page.left(PAD + letter * time.len() as f32, y, words.as_str(), CODE, p.ink);
        }
        if let Some((from, share)) = v.thumb {
            let high = (share * tall).max(12.0);
            page.block((wide - 4.0, from / (1.0 - share) * (tall - high), 4.0, high), 2.0, p.slit);
        }
        page
    }));
}

/// A small rounded plate: under a row, around a button.
fn small(slot: u32, color: Rgba) -> Plate {
    Plate { slot, color, radii: [[size::CORNER_SM_X, size::CORNER_SM_Y]; 4], inset: [0.0; 4], slits: [[0.0; 2]; 2], ring: 0.0 }
}

fn rect((x, y, width, height): (f32, f32, f32, f32)) -> Rectangle {
    Rectangle { x, y, width, height }
}

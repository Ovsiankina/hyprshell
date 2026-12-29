//! What hangs in the color menu: a swatch for every color, the wheel with its
//! dots and what sets the chosen one, night mode, how the paint moves, the programs
//! that follow and the preset, and the words that end it.
//! `side.rs` draws the frame and slides these in under it.

use crate::control::hung;
use crate::face::Face;
use crate::lettering::{chip, faded_rgba, field, icon, ink, words};
use crate::options::{self, dots};
use crate::plate::Plate;
use crate::quads::{Quads, Shape};
use crate::sheet::{self, fit};
use hyprshell_core::Rgba;
use hyprshell_core::color::Hsl;
use hyprshell_core::color_menu::{ColorView, Hand};
use hyprshell_core::config::Mode;
use hyprshell_core::theme::{Palette, size, text as type_};
use hyprshell_core::wheel::{self, Chip, Harmony, Swatch};
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell};
use iced::alignment::Vertical;
use iced::font::{Family, Weight};
use iced::widget::text::{LineHeight, Wrapping};
use iced::widget::{Space, column, container, pin, row, stack, text};
use iced::{Element, Event, Font, Length, Padding, Rectangle, Renderer, Size, Theme, mouse};

/// The field of the hex value.
pub const FIELD: &str = "hex";

const PAD: Padding = Padding { top: 8.0, right: 32.0, bottom: 8.0, left: 8.0 };
/// How wide a row is, and the part of it in front of the value.
const INNER: f32 = 320.0;
const TEXT: f32 = 12.0;
const NAME: f32 = 162.0;
const VALUE: f32 = 134.0;
const GAP: f32 = size::SPACE_3;
/// What a swatch is, above it.
const LABEL: f32 = type_::SMALL.1;
/// A line of swatches with their labels and the room for the ring.
const LINE: f32 = LABEL + 2.0 * RING + SWATCH.height + 2.0 * RING;
const SWATCHES: f32 = 16.0 + 2.0 * LINE;
const WHEEL: f32 = 16.0 + OVER + wheel::SIZE as f32 + UNDER + 3.0 * options::ROW + NOTE;
/// Night mode to the preset.
const NIGHT: f32 = 16.0 + 4.0 * options::ROW;
/// The arrow of a row that opens a list.
const NEXT: f32 = 16.0;
/// A word at the end with the gap below it.
pub const WORD: f32 = 38.0 + 8.0;
/// Where the values of the rows end, from the left of a plate.
pub const RIGHT: f32 = PAD.left + INNER - TEXT;
/// What is above the wheel and below it.
const OVER: f32 = 6.0;
const UNDER: f32 = 10.0;
const NOTE: f32 = 50.0;
/// Radius of a dot of the matrix.
const DOT: f32 = 3.6;
/// The ring around the chosen swatch: the sheet, then the ink.
const RING: f32 = 3.0;
const SWATCH: Size = Size::new(69.5, 34.0);
/// The dot on a color that is the user's: its radius, and how far it is from the corner.
const OWN: (f32, f32) = (2.5, 8.0);
const HEX: (f32, f32) = (18.0, 28.0);
const HEX_WIDTH: f32 = 110.0;
const NUMBER: (f32, f32) = (15.0, 15.0);
const REVERT: f32 = 0.45;

/// Slots of the plates.
const SLOT: u32 = 20_000;

/// The plates top to bottom, as `COLOR_ROWS` counts them, and how far down
/// each one is. `top` is where the first one is.
pub fn plates<'a, Message: Clone + 'a>(
    p: &Palette,
    v: &ColorView,
    width: f32,
    top: f32,
    on: impl Fn(Hand) -> Message + Copy + 'a,
) -> [(f32, Element<'a, Message>); 4] {
    let drop = |plate: usize, row: usize| v.plates[plate].rows.get(row).copied().unwrap_or(0.0);
    let plate = |slot: u32, height: f32, what: Element<'a, Message>| -> Element<'a, Message> {
        Face::new(container(what).padding(PAD).width(width).height(height)).plate(hung(p, SLOT + slot, width)).into()
    };
    let (inks, others) = v.chips.split_at(4);
    let lines = column![
        Face::new(swatches(p, v, inks, on)).drop(drop(0, 0)),
        Face::new(swatches(p, v, others, on)).drop(drop(0, 1)),
    ];

    let percent = words(format!("{:.0}%", v.lightness * 100.0), type_::TEXT, type_::SMALL, ink(p.ink_2));
    let line = dots(p, SLOT + 14, VALUE, v.lightness as f32, false, move |to| on(Hand::Light(to)), move |by| on(Hand::LightStep(by)));
    let light = option("lightness", p, Some(percent.into()), line);
    let light = if v.light { light.plate(chip(SLOT + 14, p.plate_hi)) } else { light.hover(chip(SLOT + 14, p.plate_hi)) };

    let room = HEX_WIDTH - 20.0;
    let hex: Element<'a, Message> = match v.typing {
        true => field(p, FIELD, &v.hex, "", HEX, HEX, room, false, move |text| on(Hand::Typed(text)), on(Hand::Enter)),
        false => words(v.hex.clone(), type_::TEXT, HEX, ink(p.ink)).into(),
    };
    let hex = Face::new(container(hex).padding([0.0, 10.0]).width(HEX_WIDTH).height(HEX.1))
        .plate(Plate { radii: [[size::CELL; 2]; 4], ..chip(SLOT + 16, p.ground) })
        .on_press((!v.typing).then(|| on(Hand::Type)));
    let hex = option("hex", p, None, hex.into()).hover(chip(SLOT + 15, p.plate_hi));

    let value = |text: &str| words(text.into(), type_::TEXT, type_::OPTION, ink(p.ink));
    let tie = |p: &Palette, name, says: &str| option(name, p, None, words(says.into(), type_::TEXT, type_::OPTION, ink(p.ink)).into());
    let light_up = chip(SLOT + 17, p.plate_hi);
    let tie = match v.swatch {
        Swatch::Ink(_) => tie(p, "harmony", v.harmony.name()).hover(light_up).on_press(Some(on(Hand::Harmony))),
        Swatch::Ground(_) => tie(p, "day and night", if v.manual { "manual" } else { "automatic" }).hover(light_up).on_press(Some(on(Hand::Manual))),
        // One color alone has nothing to go with; the row keeps its place.
        Swatch::Text | Swatch::Accent => tie(&p.faded(REVERT), "harmony", v.harmony.name()),
    };

    let note = text(v.note.clone())
        .font(Font::with_name(type_::TEXT))
        .size(type_::SMALL.0)
        .line_height(LineHeight::Absolute(type_::SMALL.1.into()))
        .wrapping(Wrapping::Word)
        .color(ink(p.ink_2));
    let note = container(note).padding(Padding { top: 6.0, right: TEXT, bottom: 4.0, left: TEXT }).width(INNER).height(NOTE);

    let dots = column![
        Face::new(disc(p, v, on)).drop(drop(1, 0)),
        light.drop(drop(1, 1)),
        hex.drop(drop(1, 2)),
        tie.drop(drop(1, 3)),
        Face::new(note).drop(drop(1, 4)),
    ];

    let night = option("night mode", p, None, options::switch(p, v.night)).hover(chip(SLOT + 18, p.plate_hi)).on_press(Some(on(Hand::Night)));
    // A name from the file can be as long as the user likes.
    let name = fit(&v.preset, (sheet::TEXT, type_::OPTION), VALUE - NEXT - 8.0);
    let opens = |says: &str| row![value(says), icon(include_bytes!("../assets/icons/next.svg"), NEXT, ink(p.ink))].spacing(8.0).align_y(Vertical::Center);
    let preset = option("preset", p, None, opens(&name).into()).hover(chip(SLOT + 19, p.plate_hi)).on_press(Some(on(Hand::Presets)));
    let moves = option("swirl moves", p, None, value(v.moves.says()).into()).hover(chip(SLOT + 24, p.plate_hi)).on_press(Some(on(Hand::Moves)));
    let programs = option("other programs", p, None, opens(&v.programs).into()).hover(chip(SLOT + 25, p.plate_hi)).on_press(Some(on(Hand::Programs)));
    let night = column![night.drop(drop(2, 0)), moves.drop(drop(2, 1)), programs.drop(drop(2, 2)), preset.drop(drop(2, 3))];

    let word = |i: u32, name: &'static str, color: Rgba| {
        let word = container(words(name.into(), type_::LETTERING, type_::MENU_SM, ink(color))).padding([4.0, 8.0]);
        (Face::new(word).drop(drop(3, i as usize)), chip(SLOT + 20 + i, p.plate_hi))
    };
    // Dimmed when there is nothing to do.
    let maybe = |i: u32, name: &'static str, can: bool, hand: Hand| match can {
        true => {
            let (face, light) = word(i, name, p.accent);
            face.hover(light).on_press(Some(on(hand)))
        }
        false => word(i, name, faded_rgba(p.accent, REVERT)).0,
    };
    let from = u32::from(v.picture);
    let take = v.picture.then(|| maybe(0, "take the picture's", true, Hand::Picture));
    let revert = maybe(from, v.reverts, v.can_revert, Hand::Revert);
    let (back, light) = word(from + 1, "back", p.accent);
    let foot = column![take, revert, back.hover(light).on_press(Some(on(Hand::Back)))].spacing(8.0);
    let foot = container(foot).padding(Padding { top: 18.0, left: TEXT, ..Padding::ZERO }).width(width);

    let below = top + SWATCHES + GAP;
    [
        (top, plate(0, SWATCHES, lines.into())),
        (below, plate(1, WHEEL, dots.into())),
        (below + WHEEL + GAP, plate(2, NIGHT, night.into())),
        (below + WHEEL + GAP + NIGHT, Face::new(foot).into()),
    ]
}

/// Where the last word ends, at most.
pub fn height(picture: bool) -> f32 {
    SWATCHES + GAP + WHEEL + GAP + NIGHT + 18.0 + 2.0 * WORD - 8.0 + if picture { WORD } else { 0.0 }
}

/// A row: what it is, and its value in a column of its own.
fn option<'a, Message: Clone + 'a>(name: &'static str, p: &Palette, small: Option<Element<'a, Message>>, value: Element<'a, Message>) -> Face<'a, Message> {
    // On the baseline of the name.
    let small = small.map(|small| container(small).padding(Padding::ZERO.top(2.0)));
    let name = row![words(name.into(), type_::TEXT, type_::OPTION, ink(p.ink)), small].spacing(6.0).align_y(Vertical::Center);
    Face::new(row![container(name).width(NAME), value].padding([0.0, TEXT]).width(INNER).height(options::ROW).align_y(Vertical::Center))
}

fn circle(x: f32, y: f32, radius: f32, color: Rgba) -> Shape {
    (Rectangle { x: x - radius, y: y - radius, width: 2.0 * radius, height: 2.0 * radius }, radius, ink(color))
}

fn number<'a>(n: usize, color: Rgba, (size, height): (f32, f32)) -> iced::widget::Text<'a> {
    let bold = Font { family: Family::Name(type_::TEXT), weight: Weight::Semibold, ..Font::DEFAULT };
    words((n + 1).to_string(), type_::TEXT, (size, height), ink(color)).font(bold)
}

/// The wheel in the middle of a row.
fn disc<'a, Message: Clone + 'a>(p: &Palette, v: &ColorView, on: impl Fn(Hand) -> Message + Copy + 'a) -> Element<'a, Message> {
    let side = wheel::SIZE as f32;
    let middle = side / 2.0;
    let there = 1.0 - v.fade;
    let mut shapes: Vec<Shape> =
        wheel::matrix().map(|(x, y, c)| circle(middle + x as f32, middle + y as f32, DOT, faded_rgba(c, there))).collect();
    if matches!(v.swatch, Swatch::Ink(_)) && v.harmony != Harmony::Free {
        // iced has no lines at an angle without its canvas: beads, close
        // enough to be one.
        for (a, b) in [(0, 1), (1, 2), (2, 0)] {
            let (a, b) = (&v.dots[a], &v.dots[b]);
            let beads = ((b.x - a.x).hypot(b.y - a.y)).ceil().max(1.0) as u32;
            shapes.extend((0..=beads).map(|i| {
                let t = f64::from(i) / f64::from(beads);
                circle(middle + (a.x + (b.x - a.x) * t) as f32, middle + (a.y + (b.y - a.y) * t) as f32, 1.0, p.ink)
            }));
        }
    }
    let size = Size::new(side, side);
    let mut all = stack![Space::new().width(side).height(side), Quads { size, shapes }];
    // The chosen one lies over the others.
    let order = (0..v.dots.len()).filter(|i| *i != v.selected).chain([v.selected]);
    for i in order {
        let dot = &v.dots[i];
        let (x, y) = (middle + dot.x as f32, middle + dot.y as f32);
        let (radius, gap, ring) = if i == v.selected { (16.0, 3.0, p.ink) } else { (13.0, 2.0, p.ink_2) };
        let shapes = vec![
            circle(x, y, radius + 2.0 * gap, ring),
            circle(x, y, radius + gap, p.plate),
            circle(x, y, radius, faded_rgba(dot.color, there)),
        ];
        // Every color but an ink has one dot, without a number.
        let number = (v.dots.len() > 1).then(|| pin(container(number(i, faded_rgba(dot.letters, there), NUMBER)).center(2.0 * radius)).x(x - radius).y(y - radius));
        all = all.push(stack![Space::new().width(side).height(side), Quads { size, shapes }, number]);
    }
    let pad = Pad { on: Box::new(move |down, x, y| on(if down { Hand::Press(x, y) } else { Hand::Drag(x, y) })) };
    container(all.push(Element::new(pad))).padding(Padding { top: OVER, bottom: UNDER, ..Padding::ZERO }).center_x(INNER).into()
}

/// The wheel alone, `side` wide, with one dot on it: for a drawing.
pub fn small<'a, Message: 'a>(p: &Palette, color: Hsl, side: f32, on: impl Fn(f64, f64) -> Message + 'a) -> Element<'a, Message> {
    let (middle, scale) = (side / 2.0, side / wheel::SIZE as f32);
    let on_it = |x: f64, y: f64| (middle + x as f32 * scale, middle + y as f32 * scale);
    let mut shapes: Vec<Shape> = wheel::matrix()
        .map(|(x, y, c)| {
            let (x, y) = on_it(x, y);
            circle(x, y, DOT * scale, c)
        })
        .collect();
    let (x, y) = wheel::place(color);
    let (x, y) = on_it(x, y);
    shapes.extend([(10.0, p.ink), (8.5, p.plate), (7.0, color.rgba())].map(|(radius, c)| circle(x, y, radius, c)));
    let pad = Pad { on: Box::new(move |_, x, y| on(x / f64::from(scale), y / f64::from(scale))) };
    stack![Quads { size: Size::new(side, side), shapes }, Element::new(pad)].into()
}

/// A line of swatches under what they are: the inks by their numbers, or the
/// text, the accent and the background, which fills the line.
fn swatches<'a, Message: Clone + 'a>(p: &Palette, v: &ColorView, line: &[Chip], on: impl Fn(Hand) -> Message + Copy + 'a) -> Element<'a, Message> {
    let there = 1.0 - v.fade;
    let around = 2.0 * RING;
    let top = LABEL + around;
    let size = Size::new(INNER, LINE);
    let mut shapes = Vec::new();
    let mut labels = stack![Space::new().width(size.width).height(size.height)];
    let mut chips = row![].spacing(size::SPACE_2);
    for (i, c) in line.iter().enumerate() {
        let x = TEXT + i as f32 * (SWATCH.width + size::SPACE_2);
        let width = match c.swatch {
            Swatch::Ground(_) if !v.manual => 2.0 * SWATCH.width + size::SPACE_2,
            _ => SWATCH.width,
        };
        let mut grown = |by: f32, color: Rgba| {
            let rect = Rectangle { x: x - by, y: top - by, width: width + 2.0 * by, height: SWATCH.height + 2.0 * by };
            shapes.push((rect, size::CELL + by, ink(color)));
        };
        if c.swatch == v.swatch {
            grown(around, p.ink);
            grown(RING, p.plate);
            grown(0.0, faded_rgba(c.color, there));
        } else {
            grown(0.0, p.slit);
            grown(-1.0, faded_rgba(c.color, there));
        }
        let letters = faded_rgba(c.letters, there);
        if c.own {
            shapes.push(circle(x + width - OWN.1, top + OWN.1, OWN.0, letters));
        }
        let (label, says) = match c.swatch {
            Swatch::Ink(i) => ((i == 0).then_some("swirl"), Some(number(i, letters, type_::BODY))),
            Swatch::Text => (Some("text"), None),
            Swatch::Accent => (Some("accent"), None),
            Swatch::Ground(_) if !v.manual => (Some("background"), None),
            Swatch::Ground(Mode::Day) => (Some("background"), Some(words("day".into(), type_::TEXT, type_::BODY, ink(letters)))),
            Swatch::Ground(Mode::Night) => (None, Some(words("night".into(), type_::TEXT, type_::BODY, ink(letters)))),
        };
        labels = labels.push(label.map(|label| pin(words(label.into(), type_::TEXT, type_::SMALL, ink(p.ink_2))).x(x)));
        let face = container(says.map_or_else(|| Space::new().into(), Element::from)).center_x(width).center_y(SWATCH.height);
        chips = chips.push(Face::new(face).on_press(Some(on(Hand::Pick(c.swatch)))));
    }
    stack![labels, Quads { size, shapes }, pin(chips).x(TEXT).y(top)].into()
}

/// The pointer on the wheel: down, and moved while it is down, from the middle.
struct Pad<'a, Message> {
    on: Box<dyn Fn(bool, f64, f64) -> Message + 'a>,
}

impl<Message> Widget<Message, Theme, Renderer> for Pad<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<bool>()
    }

    /// Whether the hand is on it.
    fn state(&self) -> tree::State {
        tree::State::new(false)
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let Event::Mouse(event) = event else { return };
        let held = tree.state.downcast_mut::<bool>();
        let from_middle = cursor.position().map(|at| {
            let middle = layout.bounds().center();
            (f64::from(at.x - middle.x), f64::from(at.y - middle.y))
        });
        match (event, from_middle) {
            (mouse::Event::ButtonPressed(mouse::Button::Left), Some((x, y))) if cursor.is_over(layout.bounds()) => {
                *held = true;
                shell.publish((self.on)(true, x, y));
                shell.capture_event();
            }
            (mouse::Event::CursorMoved { .. }, Some((x, y))) if *held => shell.publish((self.on)(false, x, y)),
            (mouse::Event::ButtonReleased(mouse::Button::Left), _) => *held = false,
            _ => {}
        }
    }

    fn mouse_interaction(&self, _tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, _viewport: &Rectangle, _renderer: &Renderer) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) { mouse::Interaction::Crosshair } else { mouse::Interaction::None }
    }

    fn draw(&self, _: &Tree, _: &mut Renderer, _: &Theme, _: &renderer::Style, _: Layout<'_>, _: mouse::Cursor, _: &Rectangle) {}
}

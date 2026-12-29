//! Snip and record: the frozen screen with what can be picked in boxes, and
//! what hangs off the pointer. While recording, only the painted border and
//! the plate with the time.
//!
//! Where everything goes is decided in `hyprshell_core::snip`; the widths of
//! the texts are measured here.

use crate::freeze::{Freeze, Frozen};
use crate::hit::Hit;
use crate::lettering::{CROSS, CROSS_SIZE, icon, ink, small, width_in, width_of, words};
use crate::plate::{Hover, Plate};
use crate::swirl::Swirl;
use crate::grain::{self, Grain};
use crate::quads::Quads;
use crate::{bar, color, game, quit, run, side, toasts, wall_menu};
use hyprshell_core::Rgba;
use hyprshell_core::color::Hsl;
use hyprshell_core::Side as Edge;
use hyprshell_core::config::SwirlMode;
use hyprshell_core::snip::{Border as Strips, Desk, Hand, How, Key, Kind, Look, OWN, Pick, Rect, Says, Side, Sight, Tool, WIDTHS, Way, cut, name_tab, tag_place, time_plate, tools_plate, wheel_plate};
use hyprshell_core::theme::{Palette, size, text as type_};
use hyprshell_core::view::{PinsView, SnipView, ViewModel};
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::{Tree, Widget};
use iced::font::{Family, Weight};
use iced::mouse::{self, Interaction};
use iced::widget::{Row, Space, container, image, mouse_area, opaque, pin, row, shader, stack};
use iced::{Border, Color, Element, Event, Font, Length, Rectangle, Size};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Lines around everything that can be picked, and around what is inside
/// the one under the pointer.
const LINE: i32 = 2;
const LINE_ALPHA: f32 = 0.62;
const PART_ALPHA: f32 = 0.36;
/// The sheet around the tag and the time plate. Both use plates 1 and 2.
const RING: f32 = 3.0;
const TAB_PAD: (f32, f32) = (12.0, 16.0);
/// The tag: its height, the room beside its icon, and around its words.
const TAG: f32 = 38.0;
const TAG_PAD: f32 = 8.0;
const TAG_ICON: f32 = 22.0;
const WORDS_PAD: (f32, f32) = (10.0, 6.0);
/// Between a key and what it does, and between two of those.
const WORD_GAP: f32 = 3.6;
const PAIR_GAP: f32 = 12.6;
const TIME_PAD: (f32, f32) = (16.0, 10.0);
const TIME_ICON: f32 = 16.0;
const STOP_PAD: (f32, f32) = (2.0, 8.0);
/// The plate with the tools of a drawing: around its row, between two groups,
/// a square that is a color or a width, and what is seen of it.
// Not David's design yet: what looks like something is here and in `desk`.
const DESK_PAD: f32 = 8.0;
const DESK_GAP: f32 = 12.0;
const DESK_HIGH: f32 = 40.0;
const DAB: f32 = 24.0;
const DAB_INK: f32 = 14.0;
/// The wheel over it, half as wide as the color menu's, the row of its
/// lightness, and around and between them.
const WHEEL: f32 = 126.0;
const LIGHT: f32 = 24.0;
const WHEEL_PAD: f32 = 10.0;
/// The plates of its buttons, after the six of the rest.
const DESK_SLOT: u32 = 6;
/// The tab of a pin, as wide as the tab of a box is high.
const PIN_TAB: i32 = 30;
/// Field units across the output's diagonal: the border is thin.
const UNITS: f32 = 78.0;
const SEED: f32 = 91.0;

const SCISSORS: &[u8] = include_bytes!("../assets/icons/scissors.svg");
pub const CAMERA: &[u8] = include_bytes!("../assets/icons/camera.svg");

/// What the pointer or a key does to the selection.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Input {
    Moved((i32, i32)),
    /// The left button, or the right one.
    Press { left: bool },
    Release,
    /// For a bigger box.
    Scroll { bigger: bool },
    Key(Key),
}

/// Everything snip listens to while something is picked.
pub fn input(event: &Event) -> Option<Input> {
    use iced::keyboard::{Event::KeyPressed, Key as K, key::Named};
    use mouse::{Button, Event as M, ScrollDelta};
    Some(match event {
        Event::Mouse(M::CursorMoved { position }) => Input::Moved((position.x.round() as i32, position.y.round() as i32)),
        Event::Mouse(M::ButtonPressed(b @ (Button::Left | Button::Right))) => Input::Press { left: *b == Button::Left },
        Event::Mouse(M::ButtonReleased(Button::Left | Button::Right)) => Input::Release,
        Event::Mouse(M::WheelScrolled { delta: ScrollDelta::Lines { y, .. } | ScrollDelta::Pixels { y, .. } }) if *y != 0.0 => {
            Input::Scroll { bigger: *y > 0.0 }
        }
        Event::Keyboard(KeyPressed { key, modifiers, repeat, .. }) if !(modifiers.control() || modifiers.alt() || modifiers.logo()) => {
            let key = match key.as_ref() {
                K::Named(Named::Escape) => Key::Escape,
                K::Named(Named::Enter) => Key::Enter,
                K::Named(Named::Space) => Key::Space,
                K::Named(Named::Tab) => Key::Tab,
                K::Named(Named::ArrowLeft) | K::Character("h") => Key::Go(Way::Left),
                K::Named(Named::ArrowDown) | K::Character("j") => Key::Go(Way::Down),
                K::Named(Named::ArrowUp) | K::Character("k") => Key::Go(Way::Up),
                K::Named(Named::ArrowRight) | K::Character("l") => Key::Go(Way::Right),
                K::Character("e") => Key::Edit,
                K::Character("d") => Key::Draw,
                K::Character("p") => Key::Pin,
                K::Character("s") => Key::Scroll,
                _ => return None,
            };
            if *repeat && !matches!(key, Key::Go(_)) {
                return None;
            }
            Input::Key(key)
        }
        _ => return None,
    })
}

/// The keys of a drawing. While a text is typed the letters are its.
pub fn draw_key(event: &Event, typing: bool) -> Option<Hand> {
    use iced::keyboard::{Event::KeyPressed, Key as K, key::Named};
    let Event::Keyboard(KeyPressed { key, modifiers, repeat, text, .. }) = event else { return None };
    let letter = match key.as_ref() {
        K::Character(c) => c.to_lowercase(),
        _ => String::new(),
    };
    if modifiers.control() {
        return match letter.as_str() {
            "z" if modifiers.shift() => Some(Hand::Redo),
            "z" => Some(Hand::Undo),
            "c" if !repeat => Some(Hand::Take(How::Copy)),
            "s" if !repeat => Some(Hand::Take(How::Save)),
            _ => None,
        };
    }
    match key.as_ref() {
        K::Named(Named::Escape) => (!repeat).then_some(Hand::Escape),
        K::Named(Named::Enter) => (!repeat).then_some(Hand::Enter),
        K::Named(Named::Backspace) => Some(Hand::Backspace),
        _ if typing => text.as_ref().map(|t| Hand::Type(t.to_string())),
        _ => Tool::of_key(&letter).map(Hand::Tool),
    }
}

/// The shell's own panels on one output, with their names. Its surfaces are
/// larger than what is seen of them.
pub fn panels(vm: &ViewModel, name: &str) -> Vec<(String, Rect)> {
    let Some(b) = vm.bars.get(name) else { return Vec::new() };
    let (w, h) = (b.output.0 as i32, b.output.1 as i32);
    let mut all = vec![("bar", Rect { x: 0, y: h - bar::HEIGHT as i32, w, h: bar::HEIGHT as i32 })];
    for (_, edge) in vm.sides.keys().filter(|(output, _)| output == name) {
        let wide = side::WIDTH as i32;
        let x = if *edge == Edge::Left { 0 } else { w - wide };
        all.push((edge.title(), Rect { x, y: 0, w: wide, h: h - bar::HEIGHT as i32 }));
    }
    for t in vm.toasts.iter().filter(|t| t.output == name) {
        let wide = toasts::WIDTH as i32;
        all.extend(t.cards.iter().map(|c| ("notification", Rect { x: w - wide, y: c.y as i32, w: wide, h: c.height as i32 })));
    }
    for r in vm.run.iter().filter(|r| r.output == name) {
        all.extend(run::boxes(r).map(|(name, b)| (name, Rect { x: b.x + (w - run::SIZE.0 as i32) / 2, ..b })));
    }
    for m in vm.wall_menu.iter().filter(|m| m.output == name) {
        all.extend(wall_menu::boxes(m).map(|(name, b)| (name, Rect { x: b.x + (w - m.width as i32) / 2, ..b })));
    }
    if let Some(q) = vm.quit.as_ref().filter(|q| q.output == name) {
        let (wide, tall) = quit::size(q.entries.len());
        all.push(("quit menu", Rect { x: (w - wide as i32) / 2, y: quit::top(h as u32, tall), w: wide as i32, h: tall as i32 }));
    }
    for g in vm.game.iter().filter(|g| g.output == name) {
        all.extend(g.cards.iter().map(|((x, y), card)| {
            (card.tool.name(), Rect { x: *x as i32, y: *y as i32, w: card.tool.width() as i32, h: game::height(card) as i32 })
        }));
    }
    all.extend(vm.pins.get(name).iter().flat_map(|v| &v.pins).map(|(_, b)| ("pin", *b)));
    all.into_iter().map(|(name, b)| (name.to_string(), b)).collect()
}

pub fn view<'a, Message: Clone + 'a>(
    v: &SnipView,
    frozen: Option<&Arc<Frozen>>,
    on_stop: Message,
    on_draw: impl Fn(Hand) -> Message + Copy + 'a,
) -> Element<'a, Message> {
    let p = &v.palette;
    let screen = (v.size.0 as i32, v.size.1 as i32);
    let all = match &v.sight {
        Sight::Pick { look, says, fold, size } => {
            let Some(frozen) = frozen else { return Space::new().into() };
            let hole = look.own.or(look.lit.as_ref().map(|l| l.rect)).unwrap_or_default();
            let hole = cut(hole, screen, (frozen.frame.width, frozen.frame.height));
            let picture = shader(Freeze { frozen: frozen.clone(), hole, scrim: p.scrim }).width(Length::Fill).height(Length::Fill);
            let (tab, tab_at) = look.lit.as_ref().map(|lit| tab(p, lit, size, screen)).unzip();
            stack![
                picture,
                border(v, look, screen),
                tab.unwrap_or_else(|| Space::new().into()),
                look.tag.as_ref().map(|t| tag(p, t.kind, t.anchor, says.as_ref(), *fold, screen, tab_at)),
                // The whole surface takes the pointer.
                mouse_area(Hit).interaction(Interaction::Crosshair),
            ]
        }
        Sight::Draw { rect, desk } => {
            let Some(frozen) = frozen else { return Space::new().into() };
            let hole = cut(*rect, screen, (frozen.frame.width, frozen.frame.height));
            let lines = Strips::hit(*rect, screen).lines.iter().map(|b| (*b, Border::default(), ink(p.snip_line))).collect();
            stack![
                shader(Freeze { frozen: frozen.clone(), hole, scrim: p.scrim }).width(Length::Fill).height(Length::Fill),
                Snapped(lines),
                mouse_area(Hit).interaction(Interaction::Crosshair),
                self::desk(p, desk, *rect, screen, on_draw),
            ]
        }
        Sight::Flash { rect, alpha } => {
            stack![Snapped(vec![(*rect, Border::default(), ink(Rgba { a: *alpha, ..p.snip_line }))]), nothing()]
        }
        Sight::Record { rect, time } => {
            let strips = Strips::recording(*rect, screen);
            stack![painted(v, &strips), plate_with_time(p, time, *rect, screen, on_stop).unwrap_or_else(nothing)]
        }
    };
    all.width(Length::Fill).height(Length::Fill).into()
}

/// An empty input region: with no `Hit` at all a surface keeps the one it had.
fn nothing<'a, Message: 'a>() -> Element<'a, Message> {
    container(Hit).width(0.0).height(0.0).into()
}

/// The boxes, and the border of the one that is lit or drawn.
fn border<'a, Message: 'a>(v: &SnipView, look: &Look, screen: (i32, i32)) -> Element<'a, Message> {
    if let Some(own) = look.own {
        return painted(v, &Strips::own(own, screen));
    }
    let line = v.palette.snip_line;
    let ring = |b: &Rect, alpha: f32| {
        let b = Rect { x: b.x - LINE, y: b.y - LINE, w: b.w + 2 * LINE, h: b.h + 2 * LINE };
        let border = Border { color: ink(Rgba { a: line.a * alpha, ..line }), width: LINE as f32, radius: 3.0.into() };
        (b, border, Color::TRANSPARENT)
    };
    let lit = look.lit.as_ref().map(|l| Strips::hit(l.rect, screen)).unwrap_or_default();
    let mut all: Vec<_> = look.lines.iter().map(|b| ring(b, LINE_ALPHA)).collect();
    all.extend(look.parts.iter().map(|b| ring(b, PART_ALPHA)));
    all.extend(lit.lines.iter().map(|b| (*b, Border::default(), ink(line))));
    Snapped(all).into()
}

/// Two lines with a window onto the paint between them.
fn painted<'a, Message: 'a>(v: &SnipView, strips: &Strips) -> Element<'a, Message> {
    let p = &v.palette;
    let (w, h) = (v.size.0 as f32, v.size.1 as f32);
    let screen = v.swirl == SwirlMode::Screen;
    let mut all = stack![Space::new().width(Length::Fill).height(Length::Fill)];
    for (i, b) in strips.paint.iter().enumerate() {
        let swirl = Swirl {
            slot: i as u32,
            phase: v.phase + if screen { 31.0 } else { SEED },
            origin: [0.0; 2],
            eye: [w / 2.0, h / 2.0],
            diagonal: w.hypot(h),
            units: UNITS,
            radii: [[0.0; 2]; 4],
            inset: [0.0; 4],
            inks: p.swirl,
            dim: p.swirl_dim,
            half: false,
        };
        // A pixel further, under the lines: at a fractional scale the two round
        // differently and leave a gap.
        let b = Rect { x: b.x - 1, y: b.y - 1, w: b.w + 2, h: b.h + 2 };
        all = all.push(at(shader(swirl).width(Length::Fill).height(Length::Fill), b));
    }
    all.push(Snapped(strips.lines.iter().map(|b| (*b, Border::default(), ink(p.snip_line))).collect())).into()
}

/// The lit box says what it is and how large its picture will be.
fn tab<'a, Message: 'a>(p: &Palette, lit: &Pick, size: &str, screen: (i32, i32)) -> (Element<'a, Message>, Rect) {
    let plain = type_::TEXT;
    let grid = type_::LETTERING;
    let wide = TAB_PAD.0 + width_of(&lit.name, grid, type_::HEAD.0) + 12.0 + width_of(size, plain, type_::SMALL.0) + TAB_PAD.1;
    let (place, side) = name_tab(lit.rect, wide.ceil() as i32, screen);
    let (small, none) = ([size::CORNER_SM_X, size::CORNER_SM_Y], [0.0; 2]);
    let radii = if side == Side::Above { [none, small, none, none] } else { [none, none, small, none] };
    let words = row![
        words(lit.name.clone(), grid, type_::HEAD, ink(p.ink)),
        words(size.to_string(), plain, type_::SMALL, ink(p.ink_2)),
    ]
    .spacing(12.0)
    .align_y(iced::Center);
    let tab = stack![
        shader(plate(0, p.plate, radii)).width(Length::Fill).height(Length::Fill),
        container(words).padding(iced::Padding::ZERO.left(TAB_PAD.0)).center_y(Length::Fill),
    ];
    (at(tab, place), place)
}

/// What hangs off the pointer: scissors or a camera, and words for a moment.
fn tag<'a, Message: 'a>(
    p: &Palette,
    kind: Kind,
    anchor: (i32, i32),
    says: Option<&Says>,
    fold: f32,
    screen: (i32, i32),
    tab: Option<Rect>,
) -> Element<'a, Message> {
    let plain = Font::with_name(type_::TEXT);
    let word = |s: String, font: Font, color: Rgba| {
        let wide = width_in(&s, font, type_::BODY.0);
        (Element::from(words(s, type_::TEXT, type_::BODY, ink(color)).font(font)), wide)
    };
    let mut line = Row::new();
    let mut wide = 0.0;
    match says {
        Some(Says::Size(size)) => {
            let (size, w) = word(size.clone(), plain, p.ink);
            (line, wide) = (line.push(size), w);
        }
        Some(Says::Words(pairs)) => {
            for (i, (key, does)) in pairs.iter().enumerate() {
                let (key, a) = word(key.to_string(), bold(), p.accent);
                let (does, b) = word(does.to_string(), plain, p.ink);
                let gap = if i > 0 { PAIR_GAP } else { 0.0 };
                line = line.push(Space::new().width(gap)).push(key).push(Space::new().width(WORD_GAP)).push(does);
                wide += gap + a + WORD_GAP + b;
            }
        }
        None => {}
    }
    let shown = (WORDS_PAD.0 + wide + WORDS_PAD.1) * fold;
    let wide = (2.0 * TAG_PAD + TAG_ICON + shown).ceil();
    let place = tag_place(anchor, (wide as i32, TAG as i32), screen, tab);
    // The sharp corner points at the pointer.
    let mut radii = [[14.0; 2]; 4];
    radii[match (place.flip_x, place.flip_y) {
        (false, false) => 0,
        (true, false) => 1,
        (true, true) => 2,
        (false, true) => 3,
    }] = [2.0; 2];
    let icon = if kind.is_video() { CAMERA } else { SCISSORS };
    let on = stack![
        pin(self::icon(icon, TAG_ICON, ink(p.accent))).x(TAG_PAD).y((TAG - TAG_ICON) / 2.0),
        pin(container(line).padding(iced::Padding::ZERO.left(WORDS_PAD.0)).width(shown).height(type_::BODY.1).clip(true))
            .x(TAG_PAD + TAG_ICON)
            .y((TAG - type_::BODY.1) / 2.0),
    ];
    let (x, y) = place.at;
    sheet(p, Rect { x, y, w: wide as i32, h: TAG as i32 }, radii, on)
}

/// The tools of a drawing, in one row: tools, colors, widths, and what to do
/// with it.
fn desk<'a, Message: Clone + 'a>(p: &Palette, d: &Desk, rect: Rect, screen: (i32, i32), on: impl Fn(Hand) -> Message + Copy + 'a) -> Element<'a, Message> {
    let (grid, style) = (type_::LETTERING, type_::MENU_SM);
    let mut wide = 0.0;
    let mut slot = DESK_SLOT;
    // A button: how wide, what is on it, whether it is the chosen one.
    let mut button = |w: f32, face: Element<'a, Message>, chosen: bool, hand: Hand| -> Element<'a, Message> {
        let ground = plate(slot, p.plate_hi, small());
        slot += 1;
        wide += w;
        let ground: Element<'a, Message> = match chosen {
            true => shader(ground).width(Length::Fill).height(Length::Fill).into(),
            false => shader(Hover(ground)).width(Length::Fill).height(Length::Fill).into(),
        };
        let press = mouse_area(container(face).center(Length::Fill)).on_press(on(hand)).interaction(Interaction::Pointer);
        stack![ground, press].width(w).height(DAB).into()
    };
    let mut word = |name: &str, color: Rgba, chosen: bool, hand: Hand| {
        let w = width_of(name, grid, style.0) + 2.0 * STOP_PAD.1;
        button(w, words(name.to_string(), grid, style, ink(color)).into(), chosen, hand)
    };
    let tools: Vec<_> = Tool::ALL
        .into_iter()
        .map(|t| word(t.name(), if t == d.tool { p.accent } else { p.ink }, t == d.tool, Hand::Tool(t)))
        .collect();
    let faint = |can: bool| if can { p.ink } else { p.ink_2 };
    let back = vec![word("undo", faint(d.undo), false, Hand::Undo), word("redo", faint(d.redo), false, Hand::Redo)];
    let take = [("pin", How::Pin), ("save", How::Save), ("copy", How::Copy)];
    let take: Vec<_> = take.into_iter().map(|(name, how)| word(name, p.accent, false, Hand::Take(how))).collect();
    let tools_w: f32 = Tool::ALL.iter().map(|t| width_of(t.name(), grid, style.0) + 2.0 * STOP_PAD.1).sum();
    let bar = |w: f32, h: f32, color: Rgba, line: Rgba| {
        let border = Border { color: ink(line), width: 1.0, radius: (h / 2.0).min(4.0).into() };
        let style = container::Style { background: Some(ink(color).into()), border, ..container::Style::default() };
        container(Space::new()).width(w).height(h).style(move |_| style)
    };
    let mut inks: Vec<_> = (0..OWN)
        .map(|i| button(DAB, bar(DAB_INK, DAB_INK, d.inks[i], if i == d.ink { p.ink } else { p.slit }).into(), i == d.ink, Hand::Ink(i)))
        .collect();
    inks.push(button(DAB, any(d.inks[OWN]), d.ink == OWN, Hand::Ink(OWN)));
    let widths: Vec<_> = (0..WIDTHS.len())
        .map(|i| {
            let color = if i == d.width { p.accent } else { p.ink };
            button(DAB, bar(DAB_INK, WIDTHS[i], color, color).into(), i == d.width, Hand::Width(i))
        })
        .collect();
    let groups = [tools, inks, widths, back, take];
    let wide = (wide + 2.0 * DESK_PAD + DESK_GAP * (groups.len() - 1) as f32).ceil() as i32;
    let line = Row::with_children(groups.into_iter().map(|g| Row::with_children(g).into())).spacing(DESK_GAP).align_y(iced::Center);
    let place = tools_plate(rect, (wide, DESK_HIGH as i32), screen);
    // What misses a button is no stroke either.
    let row = opaque(stack![container(line).center(Length::Fill), Hit]);
    let radii = [[size::CORNER_X, size::CORNER_Y]; 4];
    let desk = sheet(p, place, radii, row);
    let Some(own) = d.wheel else { return desk };
    let x = place.x + (DESK_PAD + tools_w + DESK_GAP + (OWN as f32 + 0.5) * DAB) as i32;
    let high = WHEEL + LIGHT + 3.0 * WHEEL_PAD;
    let at = wheel_plate(place, x, ((WHEEL + 2.0 * WHEEL_PAD) as i32, high as i32), screen);
    let light = Grain::new(p, 0, hyprshell_core::grain::Grid::row(WHEEL), own.l as f32, false);
    let parts = iced::widget::column![
        container(color::small(p, own, WHEEL, move |x, y| on(Hand::Mix(x, y)))).width(WHEEL).height(WHEEL),
        grain::slider(light, LIGHT, move |l| on(Hand::Light(f64::from(l))), move |by| on(Hand::LightStep(f64::from(by)))),
    ]
    .spacing(WHEEL_PAD);
    let wheel = sheet_on(4, p, at, radii, opaque(stack![container(parts).center(Length::Fill), Hit]));
    stack![desk, wheel].into()
}

/// A color in a ring of all hues: this one is anything.
fn any<'a, Message: 'a>(color: Rgba) -> Element<'a, Message> {
    const HUES: usize = 10;
    let dot = |x: f32, y: f32, r: f32, color: Rgba| (Rectangle { x: x - r, y: y - r, width: 2.0 * r, height: 2.0 * r }, r, ink(color));
    let middle = DAB / 2.0;
    let ring = (0..HUES).map(|i| {
        let turn = i as f64 / HUES as f64 * 360.0;
        let (sin, cos) = (turn as f32).to_radians().sin_cos();
        dot(middle + 8.5 * cos, middle + 8.5 * sin, 1.8, Hsl { h: turn, s: 1.0, l: 0.56 }.rgba())
    });
    let shapes = ring.chain([dot(middle, middle, 5.0, color)]).collect();
    Quads { size: Size::new(DAB, DAB), shapes }.into()
}

/// The pinned pictures of one output: each with a line around it and a tab to
/// close it.
pub fn pins<'a, Message: Clone + 'a>(
    v: &PinsView,
    pictures: &BTreeMap<u32, image::Handle>,
    grab: impl Fn(u32) -> Message,
    close: impl Fn(u32) -> Message,
) -> Element<'a, Message> {
    let p = &v.palette;
    let (w, h) = (v.size.0 as i32, v.size.1 as i32);
    let mut all = stack![Space::new().width(Length::Fill).height(Length::Fill)];
    for (i, (id, b)) in v.pins.iter().enumerate() {
        let Some(picture) = pictures.get(id) else { continue };
        let around = Rect { x: b.x - LINE, y: b.y - LINE, w: b.w + 2 * LINE, h: b.h + 2 * LINE };
        let line = Border { color: ink(p.snip_line), width: LINE as f32, radius: 3.0.into() };
        // The tab hangs on what is seen of it.
        let seen = b.intersect(Rect { x: 0, y: 0, w, h }).unwrap_or(*b);
        let (tab, side) = name_tab(seen, PIN_TAB, (w, h));
        let (small, none) = ([size::CORNER_SM_X, size::CORNER_SM_Y], [0.0; 2]);
        let radii = if side == Side::Above { [small, small, none, none] } else { [none, none, small, none] };
        let cross = stack![
            shader(plate(i as u32, p.plate, radii)).width(Length::Fill).height(Length::Fill),
            mouse_area(container(icon(CROSS, CROSS_SIZE, ink(p.accent))).center(Length::Fill)).on_press(close(*id)).interaction(Interaction::Pointer),
            Hit,
        ];
        let hand = mouse_area(Space::new().width(Length::Fill).height(Length::Fill)).on_press(grab(*id)).interaction(Interaction::Grab);
        all = all
            .push(Snapped(vec![(around, line, ink(p.ground))]))
            .push(Photo(picture.clone(), *b))
            .push(at(stack![hand, Hit], *b))
            .push(at(cross, tab));
    }
    all.into()
}

/// The plate under a recording. `None` when there is no room for it.
fn plate_with_time<'a, Message: Clone + 'a>(
    p: &Palette,
    time: &str,
    rect: Rect,
    screen: (i32, i32),
    on_stop: Message,
) -> Option<Element<'a, Message>> {
    let grid = type_::LETTERING;
    // As wide as with zeros: `stop` stays where it is while a 1 goes by.
    let zeros: String = time.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect();
    let time_w = width_of(&zeros, grid, type_::HEAD.0);
    let stop_w = width_of("stop", grid, type_::MENU_SM.0) + 2.0 * STOP_PAD.1;
    let wide = (TIME_PAD.0 + TIME_ICON + 12.0 + time_w + 12.0 + stop_w + TIME_PAD.1).ceil();
    let (place, side) = time_plate(rect, wide as i32, screen)?;
    let (big, none) = ([size::CORNER_X, size::CORNER_Y], [0.0; 2]);
    let radii = if side == Side::Above { [big, big, none, none] } else { [none, none, big, big] };
    let stop = stack![
        shader(Hover(plate(3, p.plate_hi, small()))).width(Length::Fill).height(Length::Fill),
        mouse_area(container(words("stop".into(), grid, type_::MENU_SM, ink(p.accent))).padding([STOP_PAD.0, STOP_PAD.1])).on_press(on_stop),
    ]
    .width(stop_w)
    .height(type_::MENU_SM.1 + 2.0 * STOP_PAD.0);
    let line = row![
        icon(CAMERA, TIME_ICON, ink(p.ink)),
        container(words(time.to_string(), grid, type_::HEAD, ink(p.ink))).width(time_w),
        stop,
    ]
    .spacing(12.0)
    .align_y(iced::Center);
    let on = stack![
        container(line).padding(iced::Padding::ZERO.left(TIME_PAD.0)).center_y(Length::Fill),
        Hit,
    ];
    Some(sheet(p, place, radii, on))
}

/// A plate at `b` with a ring of sheet around it, and what lies on it.
fn sheet<'a, Message: 'a>(p: &Palette, b: Rect, radii: [[f32; 2]; 4], on: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    sheet_on(1, p, b, radii, on)
}

/// The same with the plates `slot` and the one after it.
fn sheet_on<'a, Message: 'a>(slot: u32, p: &Palette, b: Rect, radii: [[f32; 2]; 4], on: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    let around = radii.map(|r| r.map(|v| if v > 0.0 { v + RING } else { 0.0 }));
    let ring = RING as i32;
    stack![
        at(shader(plate(slot, p.ground, around)).width(Length::Fill).height(Length::Fill), Rect { x: b.x - ring, y: b.y - ring, w: b.w + 2 * ring, h: b.h + 2 * ring }),
        at(shader(plate(slot + 1, p.plate, radii)).width(Length::Fill).height(Length::Fill), b),
        at(on, b),
    ]
    .into()
}

/// Something at its place on the surface.
fn at<'a, Message: 'a>(part: impl Into<Element<'a, Message>>, b: Rect) -> Element<'a, Message> {
    pin(container(part).width(b.w as f32).height(b.h as f32)).x(b.x as f32).y(b.y as f32).into()
}

fn plate(slot: u32, color: Rgba, radii: [[f32; 2]; 4]) -> Plate {
    Plate { slot, color, radii, inset: [0.0; 4], slits: [[0.0; 2]; 2], ring: 0.0 }
}

fn bold() -> Font {
    Font { family: Family::Name(type_::TEXT), weight: Weight::Semibold, ..Font::DEFAULT }
}

/// Rectangles over the whole surface whose edges lie on whole pixels, at a
/// fractional scale too: a border must not reach into the box by a part of
/// one. `Quads` leaves edges where they are.
struct Snapped(Vec<(Rect, Border, Color)>);

impl<Message, Theme, Renderer: renderer::Renderer> Widget<Message, Theme, Renderer> for Snapped {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let from = layout.bounds().position();
        for (b, border, color) in &self.0 {
            let bounds = Rectangle { x: from.x + b.x as f32, y: from.y + b.y as f32, width: b.w as f32, height: b.h as f32 };
            renderer.fill_quad(Quad { bounds, border: *border, snap: true, ..Quad::default() }, *color);
        }
    }
}

impl<'a, Message, Theme, Renderer: renderer::Renderer> From<Snapped> for Element<'a, Message, Theme, Renderer> {
    fn from(quads: Snapped) -> Self {
        Element::new(quads)
    }
}

/// A picture at its place and in its size. `at` would shrink one that hangs
/// over the edge of the screen.
struct Photo(image::Handle, Rect);

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer> for Photo
where
    Renderer: iced::advanced::image::Renderer<Handle = image::Handle>,
{
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let (all, b) = (layout.bounds(), self.1);
        let bounds = Rectangle { x: all.x + b.x as f32, y: all.y + b.y as f32, width: b.w as f32, height: b.h as f32 };
        renderer.draw_image(iced::advanced::image::Image::new(self.0.clone()), bounds, all);
    }
}

impl<'a, Message, Theme, Renderer> From<Photo> for Element<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::image::Renderer<Handle = image::Handle>,
{
    fn from(photo: Photo) -> Self {
        Element::new(photo)
    }
}

//! Snip and record: the frozen screen with what can be picked in boxes, and
//! what hangs off the pointer. While recording, only the painted border and
//! the plate with the time.
//!
//! Where everything goes is decided in `hyprshell_core::snip`; the widths of
//! the texts are measured here.

use crate::freeze::{Freeze, Frozen};
use crate::hit::Hit;
use crate::plate::{Hover, Plate};
use crate::swirl::Swirl;
use crate::toasts::width_of;
use crate::{bar, game, quit, run, side, toasts};
use hyprshell_core::Rgba;
use hyprshell_core::Side as Edge;
use hyprshell_core::config::SwirlMode;
use hyprshell_core::snip::{Border as Strips, Key, Kind, Look, Pick, Rect, Says, Side, Sight, Way, cut, name_tab, tag_place, time_plate};
use hyprshell_core::theme::{Palette, size, text as type_};
use hyprshell_core::view::{SnipView, ViewModel};
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::{Tree, Widget};
use iced::font::{Family, Weight};
use iced::mouse::{self, Interaction};
use iced::widget::text::{LineHeight, Wrapping};
use iced::widget::{Row, Space, container, mouse_area, pin, row, shader, stack, svg, text};
use iced::{Border, Color, Element, Event, Font, Length, Rectangle, Size};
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
        Event::Keyboard(KeyPressed { key, modifiers, .. }) if !(modifiers.control() || modifiers.alt() || modifiers.logo()) => {
            Input::Key(match key.as_ref() {
                K::Named(Named::Escape) => Key::Escape,
                K::Named(Named::Enter) => Key::Enter,
                K::Named(Named::Space) => Key::Space,
                K::Named(Named::Tab) => Key::Tab,
                K::Named(Named::ArrowLeft) | K::Character("h") => Key::Go(Way::Left),
                K::Named(Named::ArrowDown) | K::Character("j") => Key::Go(Way::Down),
                K::Named(Named::ArrowUp) | K::Character("k") => Key::Go(Way::Up),
                K::Named(Named::ArrowRight) | K::Character("l") => Key::Go(Way::Right),
                K::Character("e") => Key::Edit,
                _ => return None,
            })
        }
        _ => return None,
    })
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
        let wide = toasts::size(t.max).0 as i32;
        all.extend(t.cards.iter().map(|c| ("notification", Rect { x: w - wide, y: c.y as i32, w: wide, h: c.height as i32 })));
    }
    for r in vm.run.iter().filter(|r| r.output == name) {
        all.extend(run::boxes(r).map(|(name, b)| (name, Rect { x: b.x + (w - run::SIZE.0 as i32) / 2, ..b })));
    }
    if vm.quit.as_ref().is_some_and(|q| q.output == name) {
        let (wide, tall) = (quit::SIZE.0 as i32, quit::SIZE.1 as i32);
        all.push(("quit menu", Rect { x: (w - wide) / 2, y: quit::top(h as u32), w: wide, h: tall }));
    }
    for g in vm.game.iter().filter(|g| g.output == name) {
        all.extend(g.cards.iter().map(|((x, y), card)| {
            (card.tool.name(), Rect { x: *x as i32, y: *y as i32, w: card.tool.width() as i32, h: game::height(card) as i32 })
        }));
    }
    all.into_iter().map(|(name, b)| (name.to_string(), b)).collect()
}

pub fn view<'a, Message: Clone + 'a>(v: &SnipView, frozen: Option<&Arc<Frozen>>, on_stop: Message) -> Element<'a, Message> {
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
    let plain = Font::with_name(type_::TEXT);
    let grid = Font::with_name(type_::LETTERING);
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
        let wide = width_of(&s, font, type_::BODY.0);
        (Element::from(words(s, font, type_::BODY, ink(color))), wide)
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
    let icon = if kind == Kind::Video { CAMERA } else { SCISSORS };
    let on = stack![
        pin(self::icon(icon, TAG_ICON, p.accent)).x(TAG_PAD).y((TAG - TAG_ICON) / 2.0),
        pin(container(line).padding(iced::Padding::ZERO.left(WORDS_PAD.0)).width(shown).height(type_::BODY.1).clip(true))
            .x(TAG_PAD + TAG_ICON)
            .y((TAG - type_::BODY.1) / 2.0),
    ];
    let (x, y) = place.at;
    sheet(p, Rect { x, y, w: wide as i32, h: TAG as i32 }, radii, on)
}

/// The plate under a recording. `None` when there is no room for it.
fn plate_with_time<'a, Message: Clone + 'a>(
    p: &Palette,
    time: &str,
    rect: Rect,
    screen: (i32, i32),
    on_stop: Message,
) -> Option<Element<'a, Message>> {
    let grid = Font::with_name(type_::LETTERING);
    // As wide as with zeros: `stop` stays where it is while a 1 goes by.
    let zeros: String = time.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect();
    let time_w = width_of(&zeros, grid, type_::HEAD.0);
    let stop_w = width_of("stop", grid, type_::MENU_SM.0) + 2.0 * STOP_PAD.1;
    let wide = (TIME_PAD.0 + TIME_ICON + 12.0 + time_w + 12.0 + stop_w + TIME_PAD.1).ceil();
    let (place, side) = time_plate(rect, wide as i32, screen)?;
    let (big, none) = ([size::CORNER_X, size::CORNER_Y], [0.0; 2]);
    let radii = if side == Side::Above { [big, big, none, none] } else { [none, none, big, big] };
    let small = [[size::CORNER_SM_X, size::CORNER_SM_Y]; 4];
    let stop = stack![
        shader(Hover(plate(3, p.plate_hi, small))).width(Length::Fill).height(Length::Fill),
        mouse_area(container(words("stop".into(), grid, type_::MENU_SM, ink(p.accent))).padding([STOP_PAD.0, STOP_PAD.1])).on_press(on_stop),
    ]
    .width(stop_w)
    .height(type_::MENU_SM.1 + 2.0 * STOP_PAD.0);
    let line = row![
        icon(CAMERA, TIME_ICON, p.ink),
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
    let around = radii.map(|r| r.map(|v| if v > 0.0 { v + RING } else { 0.0 }));
    let ring = RING as i32;
    stack![
        at(shader(plate(1, p.ground, around)).width(Length::Fill).height(Length::Fill), Rect { x: b.x - ring, y: b.y - ring, w: b.w + 2 * ring, h: b.h + 2 * ring }),
        at(shader(plate(2, p.plate, radii)).width(Length::Fill).height(Length::Fill), b),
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

fn icon<'a>(bytes: &'static [u8], size: f32, color: Rgba) -> svg::Svg<'a> {
    let color = ink(color);
    svg(svg::Handle::from_memory(bytes)).width(size).height(size).style(move |_, _| svg::Style { color: Some(color) })
}

fn words<'a>(words: String, font: Font, (size, height): (f32, f32), color: Color) -> iced::widget::Text<'a> {
    text(words).font(font).size(size).line_height(LineHeight::Absolute(height.into())).wrapping(Wrapping::None).color(color)
}

fn bold() -> Font {
    Font { family: Family::Name(type_::TEXT), weight: Weight::Semibold, ..Font::DEFAULT }
}

fn ink(c: Rgba) -> Color {
    Color::from_rgba(c.r, c.g, c.b, c.a)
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

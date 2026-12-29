//! A surface drawn by hand: plates, paint, dots and words at fixed places,
//! and the spots of it that answer the pointer. For a surface with hundreds
//! of words that is painted with every frame of a swirl: words are prepared
//! once and drawn again as they are until they change.
//!
//! Everything in a [`Sheet`] is placed from the sheet's own corner. `S` is
//! what a spot means.

use crate::grain::{self, Grain};
use crate::graph::Graph;
use crate::plate::Plate;
use crate::quads::Shape;
use crate::swirl::Paint;
use hyprshell_core::Rgba;
use hyprshell_core::grain::Seen;
use hyprshell_core::theme::text as type_;
use iced::advanced::graphics::geometry::Renderer as _;
use iced::advanced::graphics::text::Paragraph;
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad, Renderer as _};
use iced::advanced::svg::Renderer as _;
use iced::advanced::text::{self, Paragraph as _};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, svg};
use iced::alignment::{Horizontal, Vertical};
use iced::font::{Family, Weight};
use iced::mouse::{self, Button, Cursor, Interaction, ScrollDelta};
use iced::touch::{self, Finger};
use iced::widget::canvas;
use iced::widget::text::LineHeight;
use iced::{Border, Color, Element, Event, Font, Length, Point, Rectangle, Size, Vector, window};
use iced_wgpu::primitive::Renderer as _;
use iced_exwlshell::{InputRegionActions, IntoRegionAction};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

/// A font and `(size, line height)`.
pub type Type = (Font, (f32, f32));

pub const LETTERING: Font = Font::with_name(type_::LETTERING);
pub const QUIET: Font = Font::with_name(type_::DOTS);
pub const TEXT: Font = Font::with_name(type_::TEXT);
pub const BOLD: Font = Font { family: Family::Name(type_::TEXT), weight: Weight::Semibold, ..Font::DEFAULT };

/// Larger than any sheet: the words are cut by their pile.
const WHOLE: Size = Size::new(8192.0, 8192.0);

/// Half the outline of a selected word in lettering.
const OUTLINE: f32 = 4.0;

#[derive(Clone, PartialEq, Debug)]
pub struct Label {
    at: Point,
    words: String,
    font: Type,
    color: Color,
    align: Horizontal,
    outline: Option<Color>,
}

pub struct Sheet<S> {
    /// Unique on the surface, stable from frame to frame.
    pub key: u32,
    pub at: Vector,
    pub plates: Vec<(Rectangle, Plate)>,
    pub swirls: Vec<(Rectangle, Paint)>,
    /// Over the plates and the paint: rectangles, then graphs, icons, words.
    pub shapes: Vec<Shape>,
    pub graphs: Vec<(Rectangle, Graph)>,
    /// Sliders, by the corner of their dots.
    grains: Vec<(Point, Grain)>,
    marks: Vec<(Rectangle, svg::Svg)>,
    labels: Vec<Label>,
    /// What answers the pointer; the last one is on top. `None` answers
    /// nothing, but nothing below it does either.
    pub spots: Vec<(Rectangle, Option<S>)>,
}

impl<S> Sheet<S> {
    pub fn new(key: u32, at: Vector) -> Self {
        let (plates, swirls, shapes, graphs) = Default::default();
        Self { key, at, plates, swirls, shapes, graphs, grains: Vec::new(), marks: Vec::new(), labels: Vec::new(), spots: Vec::new() }
    }

    fn label(&mut self, x: f32, y: f32, words: impl Into<String>, font: Type, color: Rgba, align: Horizontal) -> &mut Label {
        // iced rounds the baseline of the lettering another way than the
        // browser, by its size. Measured against the reference.
        let raise = match font.0 == LETTERING {
            true if font.1 == type_::MENU_SM => -1.0,
            true => 1.0,
            false => 0.0,
        };
        self.labels.push(Label { at: Point::new(x, y - raise), words: words.into(), font, color: ink(color), align, outline: None });
        self.labels.last_mut().expect("just pushed")
    }

    /// Words from `x` on, their line box from `y` down.
    pub fn left(&mut self, x: f32, y: f32, words: impl Into<String>, font: Type, color: Rgba) {
        self.label(x, y, words, font, color, Horizontal::Left);
    }

    /// Words that end at `x`.
    pub fn right(&mut self, x: f32, y: f32, words: impl Into<String>, font: Type, color: Rgba) {
        self.label(x, y, words, font, color, Horizontal::Right);
    }

    /// Words with their middle at `x`.
    pub fn middle(&mut self, x: f32, y: f32, words: impl Into<String>, font: Type, color: Rgba) {
        self.label(x, y, words, font, color, Horizontal::Center);
    }

    /// The selected one of a few words in lettering.
    pub fn outlined(&mut self, x: f32, y: f32, words: impl Into<String>, font: Type, color: Rgba, outline: Rgba) {
        self.label(x, y, words, font, color, Horizontal::Left).outline = Some(ink(outline));
    }

    pub fn mark(&mut self, bounds: Rectangle, bytes: &'static [u8], color: Rgba) {
        self.marks.push((bounds, svg::Svg::new(svg::Handle::from_memory(bytes)).color(ink(color))));
    }

    pub fn picture(&mut self, bounds: Rectangle, bytes: Vec<u8>) {
        self.marks.push((bounds, svg::Svg::new(svg::Handle::from_memory(bytes))));
    }

    /// A rectangle with round corners.
    pub fn block(&mut self, (x, y, width, height): (f32, f32, f32, f32), radius: f32, color: Rgba) {
        self.shapes.push((Rectangle { x, y, width, height }, radius, ink(color)));
    }

    /// The dots of a slider, their corner at `x`, `y`. The surface moves the
    /// value on screen; the slot is unique on it.
    pub fn grain(&mut self, x: f32, y: f32, grain: Grain) {
        self.grains.push((Point::new(x, y), grain));
    }

    pub fn spot(&mut self, (x, y, width, height): (f32, f32, f32, f32), spot: S) {
        self.spots.push((Rectangle { x, y, width, height }, Some(spot)));
    }

    fn draw_paint(&self, r: &mut iced::Renderer) {
        for (b, plate) in &self.plates {
            r.draw_primitive(*b + self.at, plate.clone());
        }
        for (b, swirl) in &self.swirls {
            r.draw_primitive(*b + self.at, swirl.clone());
        }
    }

    fn draw_ink(&self, r: &mut iced::Renderer, words: &mut Words, seen: &HashMap<u32, Seen>, clip: Rectangle) {
        for (rect, radius, color) in &self.shapes {
            let border = Border { radius: (*radius).into(), ..Border::default() };
            r.fill_quad(Quad { bounds: *rect + self.at, border, snap: false, ..Quad::default() }, *color);
        }
        for (b, graph) in &self.graphs {
            r.draw_primitive(*b + self.at, graph.clone());
        }
        for (at, grain) in &self.grains {
            let seen = seen.get(&grain.slot).map_or(grain.value, Seen::value);
            r.draw_primitive(Rectangle::new(*at + self.at, grain.size()), grain.seen(seen));
        }
        for (b, svg) in &self.marks {
            r.draw_svg(svg.clone(), *b + self.at, clip);
        }
        if self.labels.is_empty() {
            return;
        }
        // iced drops the glyphs a clip hides when it prepares them, and does
        // not look again when only the clip grows.
        if words.clip != clip || words.labels != self.labels {
            words.cache.clear();
            (words.clip, words.labels) = (clip, self.labels.clone());
        }
        let geometry = words.cache.draw(r, WHOLE, |frame| self.labels.iter().for_each(|l| write(frame, l)));
        r.with_translation(self.at, |r| r.draw_geometry(geometry));
    }
}

/// The prepared words of one sheet.
struct Words {
    cache: canvas::Cache,
    labels: Vec<Label>,
    clip: Rectangle,
}

impl Default for Words {
    fn default() -> Self {
        // One glyph atlas for all of them.
        static GROUP: OnceLock<canvas::Group> = OnceLock::new();
        let cache = canvas::Cache::with_group(*GROUP.get_or_init(canvas::Group::unique));
        Self { cache, labels: Vec::new(), clip: Rectangle::default() }
    }
}

fn write(frame: &mut canvas::Frame, l: &Label) {
    let mut word = |dx: f32, dy: f32, color: Color| {
        let (font, (size, height)) = l.font;
        frame.fill_text(canvas::Text {
            content: l.words.clone(),
            position: l.at + Vector::new(dx, dy),
            max_width: f32::INFINITY,
            color,
            size: size.into(),
            line_height: LineHeight::Absolute(height.into()),
            font,
            align_x: l.align.into(),
            align_y: Vertical::Top,
            shaping: text::Shaping::Auto,
        });
    };
    // iced has no text stroke: see `quit::entry`. Without the corners, which
    // the browser cuts.
    if let Some(outline) = l.outline {
        let steps = [-1.0, -0.5, 0.0, 0.5, 1.0].map(|t| t * OUTLINE);
        let all = steps.iter().flat_map(|dx| steps.iter().map(move |dy| (*dx, *dy)));
        for (dx, dy) in all.filter(|(dx, dy)| dx.abs() + dy.abs() < 2.0 * OUTLINE) {
            word(dx, dy, outline);
        }
    }
    word(0.0, 0.0, l.color);
}

/// Sheets that are cut and stacked as one: a card.
pub struct Pile<S> {
    pub clip: Rectangle,
    pub sheets: Vec<Sheet<S>>,
}

/// What the pointer does, in the coordinates of the surface.
#[derive(Clone, Copy, Debug)]
pub enum Pointer<S> {
    /// On a spot: where on it, and where on the surface.
    Press(S, (f32, f32), (f32, f32)),
    /// Moved while `held`.
    Drag((f32, f32)),
    Release,
    /// The wheel over a spot, up for 1 and down for -1.
    Wheel(S, f32),
    Over(Option<S>),
}

/// A surface as it is drawn.
pub struct Drawing<S> {
    /// The lowest first.
    pub piles: Vec<Pile<S>>,
    /// Where the surface takes the pointer.
    pub region: Vec<Rectangle>,
}

/// iced builds the widgets of every surface again after every message of any
/// of them. This one is drawn again only when `view` is another one.
pub struct Surface<V, S, Message> {
    pub view: Arc<V>,
    pub draw: fn(&V) -> Drawing<S>,
    /// The pointer holds something: tell every move.
    pub held: bool,
    pub on_pointer: fn(Pointer<S>) -> Message,
    pub cursor: fn(S) -> Interaction,
}

struct State<V, S> {
    view: Arc<V>,
    drawing: Drawing<S>,
    words: RefCell<HashMap<u32, Words>>,
    over: Option<S>,
    /// A button went down here and has not come up. The view hears of it
    /// later than the pointer may let go.
    pressed: bool,
    /// The last finger that went down, until it leaves.
    finger: Option<Finger>,
    /// Parts of a step of the wheel, from a touchpad.
    wheel: f32,
    /// The value on screen of each slider, by its slot.
    seen: HashMap<u32, Seen>,
}

/// Pixels of a touchpad that count as one step of a wheel.
const STEP: f32 = 24.0;

impl<S: Copy> Drawing<S> {
    /// The spot under a point, and its corner.
    fn find(&self, at: Point) -> Option<(S, Point)> {
        let sheets = self.piles.iter().rev().filter(|p| p.clip.contains(at)).flat_map(|p| p.sheets.iter().rev());
        let (rect, spot) = sheets.flat_map(|s| s.spots.iter().rev().map(|(r, spot)| (*r + s.at, *spot))).find(|(r, _)| r.contains(at))?;
        Some((spot?, rect.position()))
    }
}

impl<V: 'static, S: Copy + PartialEq + 'static, Message, Theme> Widget<Message, Theme, iced::Renderer> for Surface<V, S, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State<V, S>>()
    }

    fn state(&self) -> tree::State {
        let drawing = (self.draw)(&self.view);
        tree::State::new(State { view: self.view.clone(), drawing, words: RefCell::default(), over: None, pressed: false, finger: None, wheel: 0.0, seen: HashMap::new() })
    }

    fn diff(&self, tree: &mut Tree) {
        let state = tree.state.downcast_mut::<State<V, S>>();
        if !Arc::ptr_eq(&state.view, &self.view) {
            state.view = self.view.clone();
            state.drawing = (self.draw)(&self.view);
        }
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &iced::Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn draw(
        &self,
        tree: &Tree,
        r: &mut iced::Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: Cursor,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State<V, S>>();
        let piles = &state.drawing.piles;
        let mut words = state.words.borrow_mut();
        words.retain(|key, _| piles.iter().flat_map(|p| &p.sheets).any(|s| s.key == *key));
        for pile in piles {
            let Some(clip) = pile.clip.intersection(&layout.bounds()) else { continue };
            r.with_layer(clip, |r| pile.sheets.iter().for_each(|s| s.draw_paint(r)));
            r.with_layer(clip, |r| pile.sheets.iter().for_each(|s| s.draw_ink(r, words.entry(s.key).or_default(), &state.seen, clip)));
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        _layout: Layout<'_>,
        cursor: Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State<V, S>>();
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            // The sliders go one frame further, and ask for the next while they move.
            let mut before = std::mem::take(&mut state.seen);
            let grains = state.drawing.piles.iter().flat_map(|p| &p.sheets).flat_map(|s| &s.grains);
            let after = grains.map(|(_, g)| {
                let mut seen = before.remove(&g.slot).unwrap_or(Seen::at(g.value));
                if let Some(next) = grain::step(&mut seen, g.value, *now) {
                    shell.request_redraw_at(next);
                }
                (g.slot, seen)
            });
            state.seen = after.collect();
            return;
        }
        let pair = |p: Point| (p.x, p.y);
        if let Event::Touch(event) = event {
            let what = match *event {
                touch::Event::FingerPressed { id, position } => state.drawing.find(position).map(|(spot, corner)| {
                    state.finger = Some(id);
                    Pointer::Press(spot, pair(Point::ORIGIN + (position - corner)), pair(position))
                }),
                touch::Event::FingerMoved { id, position } if self.held && state.finger == Some(id) => Some(Pointer::Drag(pair(position))),
                touch::Event::FingerLifted { id, .. } | touch::Event::FingerLost { id, .. } if state.finger == Some(id) => {
                    state.finger = None;
                    Some(Pointer::Release)
                }
                _ => None,
            };
            if let Some(what) = what {
                shell.publish((self.on_pointer)(what));
                shell.capture_event();
            }
            return;
        }
        let Event::Mouse(event) = event else { return };
        let under = cursor.position().and_then(|at| Some((at, state.drawing.find(at)?)));
        let mut tell = |what| shell.publish((self.on_pointer)(what));
        match event {
            mouse::Event::ButtonPressed(Button::Left) => {
                if let Some((at, (spot, corner))) = under {
                    state.pressed = true;
                    tell(Pointer::Press(spot, pair(Point::ORIGIN + (at - corner)), pair(at)));
                    shell.capture_event();
                }
            }
            mouse::Event::ButtonReleased(Button::Left) if std::mem::take(&mut state.pressed) || self.held => tell(Pointer::Release),
            mouse::Event::CursorMoved { position } if self.held => tell(Pointer::Drag(pair(*position))),
            mouse::Event::CursorMoved { .. } | mouse::Event::CursorLeft => {
                // Pressed, it leaves only for good: another surface hears of
                // the button going up.
                if matches!(event, mouse::Event::CursorLeft) && std::mem::take(&mut state.pressed) {
                    tell(Pointer::Release);
                }
                let over = under.map(|(_, (spot, _))| spot).filter(|_| !matches!(event, mouse::Event::CursorLeft));
                if state.over != over {
                    state.over = over;
                    tell(Pointer::Over(over));
                }
            }
            mouse::Event::WheelScrolled { delta } => {
                let Some((_, (spot, _))) = under else { return };
                state.wheel += match delta {
                    ScrollDelta::Lines { y, .. } => *y,
                    ScrollDelta::Pixels { y, .. } => y / STEP,
                };
                let steps = state.wheel.trunc();
                state.wheel -= steps;
                for _ in 0..steps.abs() as usize {
                    tell(Pointer::Wheel(spot, steps.signum()));
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(&self, tree: &Tree, _layout: Layout<'_>, cursor: Cursor, _viewport: &Rectangle, _renderer: &iced::Renderer) -> Interaction {
        let drawing = &tree.state.downcast_ref::<State<V, S>>().drawing;
        match cursor.position().and_then(|at| drawing.find(at)) {
            Some((spot, _)) if !self.held => (self.cursor)(spot),
            Some(_) => Interaction::Grabbing,
            None => Interaction::None,
        }
    }

    /// See `hit.rs`. A region without a pixel is still a region: without one
    /// the surface would keep the last.
    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, _renderer: &iced::Renderer, operation: &mut dyn Operation) {
        let nothing = [Rectangle::default()];
        let region = &tree.state.downcast_ref::<State<V, S>>().drawing.region;
        let region = if region.is_empty() { &nothing[..] } else { &region[..] };
        let add = region.iter().filter_map(|r| r.to_add().ok()).collect();
        operation.custom(None, layout.bounds(), &mut InputRegionActions(add));
    }
}

impl<'a, V: 'static, S: Copy + PartialEq + 'static, Message: 'a, Theme> From<Surface<V, S, Message>> for Element<'a, Message, Theme, iced::Renderer> {
    fn from(surface: Surface<V, S, Message>) -> Self {
        Element::new(surface)
    }
}

fn paragraph(words: &str, (font, (size, height)): Type) -> Paragraph {
    Paragraph::with_text(text::Text {
        content: words,
        bounds: Size::INFINITE,
        size: size.into(),
        line_height: LineHeight::Absolute(height.into()),
        font,
        align_x: text::Alignment::Default,
        align_y: Vertical::Top,
        shaping: text::Shaping::Auto,
        wrapping: text::Wrapping::None,
    })
}

thread_local! {
    /// Widths and cuts that were asked before. A view asks for the same ones
    /// with every frame.
    static WIDTHS: RefCell<HashMap<(String, u32, bool), f32>> = RefCell::default();
    static CUTS: RefCell<HashMap<(String, u32, u32), String>> = RefCell::default();
}
const REMEMBERED: usize = 2000;

/// How wide words are.
pub fn width(words: &str, font: Type) -> f32 {
    // Of the families, only the plain one comes in two weights and shares
    // its sizes with the lettering.
    let key = (words.to_string(), font.1.0.to_bits() ^ u32::from(font.0 == LETTERING) << 31, font.0 == BOLD);
    WIDTHS.with_borrow_mut(|known| {
        if known.len() > REMEMBERED {
            known.clear();
        }
        *known.entry(key).or_insert_with(|| paragraph(words, font).min_width())
    })
}

/// Words cut to a width, with an ellipsis when something is missing.
pub fn fit(words: &str, font: Type, room: f32) -> String {
    // A command can be pages long.
    let words = words.char_indices().nth(200).map_or(words, |(i, _)| &words[..i]);
    if width(words, font) <= room {
        return words.to_string();
    }
    CUTS.with_borrow_mut(|known| {
        if known.len() > REMEMBERED {
            known.clear();
        }
        let key = (words.to_string(), font.1.0.to_bits(), room.to_bits());
        let cut = || {
            let at = Point::new((room - width("…", font)).max(0.0), font.1.1 / 2.0);
            let mut end = paragraph(words, font).hit_test(at).map_or(0, |hit| hit.cursor()).min(words.len());
            // The hit is the nearest gap between two letters, maybe past it.
            while end > 0 && (!words.is_char_boundary(end) || width(&words[..end], font) > at.x) {
                end -= 1;
            }
            format!("{}…", words[..end].trim_end())
        };
        known.entry(key).or_insert_with(cut).clone()
    })
}

pub fn ink(c: Rgba) -> Color {
    Color::from_rgba(c.r, c.g, c.b, c.a)
}

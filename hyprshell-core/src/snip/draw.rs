//! Drawing on a picture before it is taken: the shapes, and what the hand and
//! the keys do to them. `paint.rs` makes pixels of them.
//!
//! Shapes count in pixels of the frame, the hand in logical ones.

use super::paint::bounds;
use super::{How, Rect};
use crate::color::{Hsl, Rgba};
use crate::theme::Palette;
use crate::wheel;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Pen,
    /// Wide, and what is below shows through.
    Marker,
    Arrow,
    Box,
    /// A filled box. Nothing of what was below is left in the picture.
    Hide,
    Text,
}

impl Tool {
    pub const ALL: [Tool; 6] = [Tool::Pen, Tool::Marker, Tool::Arrow, Tool::Box, Tool::Hide, Tool::Text];

    /// Its first letter is its key.
    pub fn name(self) -> &'static str {
        match self {
            Tool::Pen => "pen",
            Tool::Marker => "marker",
            Tool::Arrow => "arrow",
            Tool::Box => "box",
            Tool::Hide => "hide",
            Tool::Text => "text",
        }
    }

    pub fn of_key(key: &str) -> Option<Tool> {
        Tool::ALL.into_iter().find(|t| t.name()[..1] == *key)
    }
}

/// How wide a line is, and how large a text, in logical pixels.
pub const WIDTHS: [f32; 3] = [2.0, 4.0, 8.0];
const LETTERS: [f32; 3] = [20.0, 32.0, 52.0];
const MARKER: f32 = 5.0;
/// One step of lightness.
const STEP: f64 = 0.02;
pub const INKS: usize = 6;
/// The last one is whatever the wheel says.
pub const OWN: usize = INKS - 1;

/// The inks of a drawing: they are kept in the picture, so they are those of
/// the moment it was opened. `own` was picked on the wheel before.
pub fn inks(p: &Palette, own: Option<Rgba>) -> [Rgba; INKS] {
    [p.accent_fill, p.swirl[1], p.swirl[2], p.swirl[3], p.scrim_ink, own.unwrap_or(p.accent_fill)]
}

pub type Point = (f32, f32);

#[derive(Clone, PartialEq, Debug)]
pub struct Shape {
    pub tool: Tool,
    /// Every place of a pen; where the others start and end; of a text its
    /// left end, halfway up.
    pub points: Vec<Point>,
    pub words: String,
    pub color: Rgba,
    /// Of the line, or the size of the letters.
    pub width: f32,
}

/// What a hand or a key does.
#[derive(Clone, PartialEq, Debug)]
pub enum Hand {
    Press((i32, i32)),
    Moved((i32, i32)),
    Release,
    Tool(Tool),
    /// The last one opens the wheel, and closes it again.
    Ink(usize),
    /// A place on the wheel, from its middle, as [`wheel::place`] counts.
    Mix(f64, f64),
    /// The lightness of that color, 0 to 1, or steps of it.
    Light(f64),
    LightStep(f64),
    Width(usize),
    /// Letters for the text that is typed.
    Type(String),
    Backspace,
    Enter,
    Escape,
    Undo,
    Redo,
    Take(How),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Then {
    Nothing,
    Close,
    Take(How),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Drawing {
    /// The box, in pixels of the frame.
    pub area: Rect,
    /// Pixels of the frame for one logical pixel.
    scale: (f32, f32),
    pub inks: [Rgba; INKS],
    pub tool: Tool,
    pub ink: usize,
    /// The last ink as the wheel has it: a grey keeps its hue here.
    own: Hsl,
    /// The wheel is open.
    pub mixing: bool,
    pub width: usize,
    shapes: Vec<Shape>,
    undone: Vec<Shape>,
    /// The last shape is under the hand.
    held: bool,
    /// The last shape is a text that is being typed.
    typing: bool,
    stale: Option<Rect>,
    /// Counts what changed in the picture.
    pub changes: u32,
}

impl Drawing {
    pub fn new(area: Rect, scale: (f32, f32), inks: [Rgba; INKS]) -> Self {
        Self {
            area,
            scale,
            inks,
            tool: Tool::Pen,
            ink: 0,
            own: inks[OWN].hsl(),
            mixing: false,
            width: 1,
            shapes: Vec::new(),
            undone: Vec::new(),
            held: false,
            typing: false,
            stale: None,
            changes: 0,
        }
    }

    pub fn own(&self) -> Hsl {
        self.own
    }

    pub fn shapes(&self) -> &[Shape] {
        &self.shapes
    }

    pub fn typing(&self) -> bool {
        self.typing
    }

    pub fn can_undo(&self) -> bool {
        !self.shapes.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    /// The part of the frame that has to be painted anew since this was asked last.
    pub fn take_stale(&mut self) -> Option<Rect> {
        self.stale.take()
    }

    pub fn hand(&mut self, hand: Hand) -> Then {
        match hand {
            Hand::Press(at) => self.press(self.place(at)),
            Hand::Moved(at) if self.held => self.moved(self.place(at)),
            Hand::Moved(_) => {}
            Hand::Release => self.release(),
            Hand::Tool(tool) => {
                self.end_text();
                self.tool = tool;
            }
            Hand::Ink(ink) if ink < INKS => {
                self.mixing = ink == OWN && !(self.mixing && self.ink == OWN);
                self.ink = ink;
                self.dye();
            }
            Hand::Mix(x, y) => {
                let (h, s) = wheel::under(x, y);
                self.mix(Hsl { h: h.rem_euclid(360.0), s: s.min(1.0), ..self.own });
            }
            Hand::Light(l) => self.mix(Hsl { l: l.clamp(0.0, 1.0), ..self.own }),
            Hand::LightStep(by) => self.mix(Hsl { l: (self.own.l + by * STEP).clamp(0.0, 1.0), ..self.own }),
            Hand::Width(width) if width < WIDTHS.len() => {
                self.width = width;
                let size = self.thickness(Tool::Text);
                self.change_text(|s| s.width = size);
            }
            Hand::Ink(_) | Hand::Width(_) => {}
            Hand::Type(text) => self.change_text(|s| s.words.extend(text.chars().filter(|c| !c.is_control()))),
            Hand::Backspace => self.change_text(|s| {
                s.words.pop();
            }),
            Hand::Enter if self.typing => self.end_text(),
            Hand::Enter => return self.take(How::Copy),
            Hand::Escape if self.mixing => self.mixing = false,
            Hand::Escape if self.typing => self.end_text(),
            Hand::Escape => return Then::Close,
            // Not halfway through a stroke.
            Hand::Undo | Hand::Redo if self.held => {}
            Hand::Undo => {
                self.typing = false;
                if let Some(shape) = self.shapes.pop() {
                    self.spoil(bounds(&shape));
                    // A text without a letter is nothing to bring back.
                    if shape.tool != Tool::Text || !shape.words.is_empty() {
                        self.undone.push(shape);
                    }
                }
            }
            Hand::Redo => {
                self.end_text();
                if let Some(shape) = self.undone.pop() {
                    self.spoil(bounds(&shape));
                    self.shapes.push(shape);
                }
            }
            Hand::Take(how) => return self.take(how),
        }
        Then::Nothing
    }

    fn take(&mut self, how: How) -> Then {
        self.release();
        self.end_text();
        Then::Take(how)
    }

    fn place(&self, at: (i32, i32)) -> Point {
        (at.0 as f32 * self.scale.0, at.1 as f32 * self.scale.1)
    }

    fn thickness(&self, tool: Tool) -> f32 {
        self.scale.1
            * match tool {
                Tool::Text => LETTERS[self.width],
                Tool::Marker => WIDTHS[self.width] * MARKER,
                _ => WIDTHS[self.width],
            }
    }

    fn press(&mut self, at: Point) {
        self.release();
        self.end_text();
        self.undone.clear();
        self.mixing = false;
        let shape = Shape { tool: self.tool, points: vec![at], words: String::new(), color: self.inks[self.ink], width: self.thickness(self.tool) };
        self.spoil(bounds(&shape));
        self.shapes.push(shape);
        self.typing = self.tool == Tool::Text;
        self.held = !self.typing;
    }

    fn moved(&mut self, at: Point) {
        let Some(shape) = self.shapes.last_mut() else { return };
        if shape.points.last() == Some(&at) {
            return;
        }
        let spoilt = match shape.tool {
            Tool::Pen | Tool::Marker => {
                shape.points.push(at);
                // The curve only changes between its last places.
                let from = shape.points.len().saturating_sub(4);
                bounds(&Shape { points: shape.points[from..].to_vec(), words: String::new(), ..*shape })
            }
            _ => {
                let before = bounds(shape);
                shape.points.truncate(1);
                shape.points.push(at);
                before.around(bounds(shape))
            }
        };
        self.spoil(spoilt);
    }

    fn release(&mut self) {
        if !std::mem::take(&mut self.held) {
            return;
        }
        // A click with one of these is a slip of the hand.
        let slip = self.shapes.last().is_some_and(|s| matches!(s.tool, Tool::Arrow | Tool::Box | Tool::Hide) && s.points.len() < 2);
        if slip && let Some(shape) = self.shapes.pop() {
            self.spoil(bounds(&shape));
        }
    }

    fn mix(&mut self, own: Hsl) {
        self.own = own;
        self.inks[OWN] = own.rgba();
        self.ink = OWN;
        self.dye();
    }

    /// The text that is typed takes the ink.
    fn dye(&mut self) {
        let color = self.inks[self.ink];
        self.change_text(|s| s.color = color);
    }

    fn change_text(&mut self, change: impl FnOnce(&mut Shape)) {
        let Some(shape) = self.shapes.last_mut().filter(|_| self.typing) else { return };
        let before = bounds(shape);
        change(shape);
        let spoilt = before.around(bounds(shape));
        self.spoil(spoilt);
    }

    fn end_text(&mut self) {
        if !std::mem::take(&mut self.typing) {
            return;
        }
        let Some(shape) = self.shapes.last() else { return };
        // The caret goes.
        let spoilt = bounds(shape);
        if shape.words.trim().is_empty() {
            self.shapes.pop();
        }
        self.spoil(spoilt);
    }

    fn spoil(&mut self, part: Rect) {
        self.changes = self.changes.wrapping_add(1);
        if let Some(part) = part.intersect(self.area) {
            self.stale = Some(self.stale.map_or(part, |s| s.around(part)));
        }
    }
}

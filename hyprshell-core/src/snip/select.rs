//! Picking a box: the state behind the pointer, the wheel and the keys.

use super::{Pick, Rect, Screen, Way};
use std::time::Duration;

/// How long each text of the tag stays.
pub const TIP_MS: u64 = 1400;
/// The pointer has to travel further than this for a press to be a drag.
const DRAG: f32 = 4.0;
/// A box of your own under this is a slip of the hand.
const LEAST: i32 = 4;

/// Keys and what they do, as the tag writes them.
type Words = &'static [(&'static str, &'static str)];

/// Said each time while a box is asked about.
const ASKS: Words = &[("tab", "ask or google lens")];
const MORE: [Words; 5] = [
    &[("scroll", "bigger or smaller box")],
    &[("space", "whole screen")],
    &[("tab", "picture or video")],
    &[("h j k l", "next box")],
    &[("d", "draw"), ("p", "pin"), ("s", "scroll")],
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Picture,
    /// A picture that goes to the other editor.
    Editor,
    /// A picture to draw on before it is taken.
    Draw,
    /// A picture that stays on the screen.
    Pin,
    /// A picture of all that scrolls by in the box.
    Scroll,
    /// The text in it.
    Text,
    Translation,
    /// A question about it, to the assistant.
    Ask,
    /// A search for what is in it.
    Search,
    Video,
    /// A video with sound, whatever the config says.
    Sound,
    /// A video that ends up as a GIF.
    Gif,
}

impl Kind {
    pub fn is_video(self) -> bool {
        matches!(self, Kind::Video | Kind::Sound | Kind::Gif)
    }
}

/// For a picture the left button copies and the right one opens the editor;
/// every other [`Kind`] has one way for both.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum How {
    Copy,
    Edit,
    OtherEditor,
    /// Only the file.
    Save,
    Draw,
    Pin,
    Scroll,
    Text,
    Translate,
    Ask,
    Search,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Enter,
    /// `e`.
    Edit,
    /// `d`, `p` and `s`.
    Draw,
    Pin,
    Scroll,
    Escape,
    Space,
    Tab,
    /// `h j k l` and the arrows.
    Go(Way),
}

/// What the shell has to do now.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Act {
    None,
    Close,
    Shot { output: String, rect: Rect, how: How },
    Record { output: String, rect: Rect, kind: Kind },
}

/// One surface at one moment.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Look {
    /// Windows and panels, without the lit one.
    pub lines: Vec<Rect>,
    /// The content of the one under the pointer, without the lit one.
    pub parts: Vec<Rect>,
    /// What a click would take.
    pub lit: Option<Pick>,
    /// The box being drawn.
    pub own: Option<Rect>,
    pub tag: Option<Tag>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Tag {
    /// Scissors or a camera.
    pub kind: Kind,
    /// For [`super::tag_place`].
    pub anchor: (i32, i32),
    /// `None`: folded to the icon.
    pub says: Option<Says>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Says {
    Words(Words),
    Size(String),
}

#[derive(Clone, PartialEq, Debug)]
struct Press {
    from: (i32, i32),
    how: How,
    /// What was lit when the button went down; that is what a click takes.
    lit: Option<Pick>,
    dragging: bool,
}

/// Points are logical, from the corner of the surface that got the event.
#[derive(Clone, PartialEq, Debug)]
pub struct Selection {
    pub kind: Kind,
    screens: Vec<Screen>,
    /// The screen with the pointer.
    on: usize,
    at: (i32, i32),
    /// Which box of the stack is lit, from the innermost.
    depth: usize,
    /// A box chosen with the keys, until the pointer moves.
    key: Option<Pick>,
    press: Option<Press>,
    tip: Duration,
    tips: usize,
    hint_since: Duration,
}

impl Selection {
    /// `pointer` counts from the layout's origin. `tips` is how many tips were
    /// shown before, so that each time has another one: keep
    /// [`Selection::tips`] when it closes.
    pub fn new(kind: Kind, screens: Vec<Screen>, pointer: (i32, i32), tip: Duration, tips: usize, now: Duration) -> Selection {
        let local = |s: &Screen| (pointer.0 - s.origin.0, pointer.1 - s.origin.1);
        let on = screens.iter().position(|s| s.whole().contains(local(s))).unwrap_or(0);
        let at = screens.get(on).map_or((0, 0), local);
        Selection { kind, screens, on, at, depth: 0, key: None, press: None, tip, tips, hint_since: now }
    }

    pub fn screen(&self, output: &str) -> Option<&Screen> {
        self.screens.iter().find(|s| s.name == output)
    }

    /// Where the pointer is, on the screen it is on.
    pub fn at(&self) -> (i32, i32) {
        self.at
    }

    /// For the next [`Selection::new`].
    pub fn tips(&self) -> usize {
        self.tips + 1
    }

    pub fn add_content(&mut self, output: &str, found: Vec<Vec<Rect>>) {
        if let Some(s) = self.screens.iter_mut().find(|s| s.name == output) {
            s.add_content(found);
        }
    }

    /// The pointer moved, or entered a surface.
    pub fn moved(&mut self, output: &str, at: (i32, i32)) {
        let Some(on) = self.screens.iter().position(|s| s.name == output) else { return };
        if self.press.is_some() && on != self.on {
            return;
        }
        let before = (self.on, self.screens[self.on].top(self.at));
        let at = clamp(at, self.screens[on].size);
        if (on, at) == (self.on, self.at) {
            return;
        }
        (self.on, self.at, self.key) = (on, at, None);
        if let Some(p) = &mut self.press {
            p.dragging |= ((at.0 - p.from.0) as f32).hypot((at.1 - p.from.1) as f32) > DRAG;
        } else if before != (on, self.screens[on].top(at)) {
            self.depth = 0;
        }
    }

    /// The left button is `Copy`, the right one `Edit`.
    pub fn press(&mut self, at: (i32, i32), how: How) {
        if let Some(name) = self.screens.get(self.on).map(|s| s.name.clone()) {
            self.moved(&name, at);
            self.press = Some(Press { from: self.at, how, lit: self.lit(), dragging: false });
        }
    }

    pub fn release(&mut self, at: (i32, i32)) -> Act {
        let Some(screen) = self.screens.get(self.on) else { return Act::None };
        self.at = clamp(at, screen.size);
        let own = self.own();
        match self.press.take() {
            Some(p) => self.take(if p.dragging { own } else { p.lit.map(|l| l.rect) }, p.how),
            None => Act::None,
        }
    }

    pub fn scroll(&mut self, bigger: bool) {
        self.key = None;
        let last = self.stack().len().saturating_sub(1);
        let depth = self.depth.min(last);
        self.depth = if bigger { (depth + 1).min(last) } else { depth.saturating_sub(1) };
    }

    pub fn key(&mut self, key: Key, now: Duration) -> Act {
        match key {
            Key::Escape => return Act::Close,
            Key::Enter => return self.take(self.chosen(), How::Copy),
            Key::Edit => return self.take(self.chosen(), How::Edit),
            Key::Draw => return self.take(self.chosen(), How::Draw),
            Key::Pin => return self.take(self.chosen(), How::Pin),
            Key::Scroll => return self.take(self.chosen(), How::Scroll),
            Key::Space => return self.take(self.screens.get(self.on).map(Screen::whole), How::Copy),
            Key::Tab => {
                let other = match self.kind {
                    Kind::Picture => Kind::Video,
                    Kind::Ask => Kind::Search,
                    Kind::Search => Kind::Ask,
                    _ => Kind::Picture,
                };
                self.turn(other, now);
            }
            Key::Go(way) => {
                let from = self.lit().map_or(Rect { x: self.at.0, y: self.at.1, w: 0, h: 0 }, |p| p.rect);
                if let Some(next) = self.screens.get(self.on).and_then(|s| s.next(from, way)) {
                    self.key = Some(next);
                }
            }
        }
        Act::None
    }

    /// Another command, or the same, while this is open.
    pub fn again(&mut self, kind: Kind, now: Duration) -> Act {
        if kind == self.kind {
            return Act::Close;
        }
        self.turn(kind, now);
        Act::None
    }

    fn turn(&mut self, kind: Kind, now: Duration) {
        self.kind = kind;
        self.tips += 1;
        self.hint_since = now;
    }

    fn take(&self, rect: Option<Rect>, how: How) -> Act {
        match (self.screens.get(self.on), rect) {
            (Some(s), Some(rect)) if rect.w >= LEAST && rect.h >= LEAST => {
                let output = s.name.clone();
                let how = match self.kind {
                    Kind::Picture => how,
                    Kind::Editor => How::OtherEditor,
                    Kind::Draw => How::Draw,
                    Kind::Pin => How::Pin,
                    Kind::Scroll => How::Scroll,
                    Kind::Text => How::Text,
                    Kind::Translation => How::Translate,
                    Kind::Ask => How::Ask,
                    Kind::Search => How::Search,
                    Kind::Video | Kind::Sound | Kind::Gif => return Act::Record { output, rect, kind: self.kind },
                };
                Act::Shot { output, rect, how }
            }
            _ => Act::None,
        }
    }

    fn stack(&self) -> Vec<Pick> {
        self.screens.get(self.on).map_or(Vec::new(), |s| s.stack(self.at))
    }

    fn lit(&self) -> Option<Pick> {
        self.key.clone().or_else(|| {
            let mut stack = self.stack();
            let i = self.depth.min(stack.len().checked_sub(1)?);
            Some(stack.swap_remove(i))
        })
    }

    /// The box being drawn.
    pub fn own(&self) -> Option<Rect> {
        let p = self.press.as_ref().filter(|p| p.dragging)?;
        let (x, y) = (p.from.0.min(self.at.0), p.from.1.min(self.at.1));
        Some(Rect { x, y, w: (p.from.0 - self.at.0).abs(), h: (p.from.1 - self.at.1).abs() })
    }

    fn chosen(&self) -> Option<Rect> {
        self.own().or_else(|| self.lit().map(|p| p.rect))
    }

    /// What the tag says by itself, and until when.
    fn hint(&self, now: Duration) -> Option<(Words, Duration)> {
        let age = now.saturating_sub(self.hint_since);
        if age < self.tip {
            let buttons: Words = match self.kind {
                Kind::Picture => &[("lmb", "snip"), ("rmb", "edit")],
                Kind::Editor => &[("lmb", "edit")],
                Kind::Draw => &[("lmb", "draw")],
                Kind::Pin => &[("lmb", "pin")],
                Kind::Scroll => &[("lmb", "scroll")],
                Kind::Text => &[("lmb", "copy text")],
                Kind::Translation => &[("lmb", "translate")],
                Kind::Ask => &[("lmb", "ask")],
                Kind::Search => &[("lmb", "google lens")],
                Kind::Video => &[("lmb", "record")],
                Kind::Sound => &[("lmb", "record with sound")],
                Kind::Gif => &[("lmb", "record a gif")],
            };
            Some((buttons, self.tip - age))
        } else if age < self.tip * 2 {
            let more = if matches!(self.kind, Kind::Ask | Kind::Search) { ASKS } else { MORE[self.tips % MORE.len()] };
            Some((more, self.tip * 2 - age))
        } else {
            None
        }
    }

    /// What the tag says; `None` when it is only its icon.
    pub fn says(&self, now: Duration) -> Option<Says> {
        match (self.own(), self.screens.get(self.on)) {
            (Some(own), Some(screen)) => Some(Says::Size(screen.size_text(own))),
            _ => self.hint(now).map(|(words, _)| Says::Words(words)),
        }
    }

    /// How long until the tag changes by itself; `None` when it will not.
    pub fn wake(&self, now: Duration) -> Option<Duration> {
        self.hint(now).map(|(_, rest)| rest)
    }

    pub fn look(&self, output: &str, now: Duration) -> Look {
        let Some(i) = self.screens.iter().position(|s| s.name == output) else { return Look::default() };
        let screen = &self.screens[i];
        let here = i == self.on;
        let own = self.own().filter(|_| here);
        let tag = |anchor| Some(Tag { kind: self.kind, anchor, says: self.says(now) });
        if let Some(own) = own {
            return Look { own: Some(own), tag: tag(self.at), ..Look::default() };
        }
        let press = self.press.as_ref().filter(|_| here);
        let lit = if let Some(p) = press { p.lit.clone() } else if here { self.lit() } else { None };
        let others = |b: &Rect| lit.as_ref().is_none_or(|l| l.rect != *b);
        let holder = match &self.key {
            _ if !here => None,
            Some(k) => screen.targets.iter().rfind(|t| t.rect == k.rect || t.kids.contains(&k.rect)),
            None => screen.top(self.at).map(|i| &screen.targets[i]),
        };
        let anchor = self.key.as_ref().map_or(self.at, |k| (k.rect.right(), k.rect.bottom()));
        Look {
            lines: screen.targets.iter().filter(|t| t.offered).map(|t| t.rect).filter(others).collect(),
            parts: holder.map_or(Vec::new(), |t| t.kids.iter().copied().filter(others).collect()),
            own: None,
            tag: if here { tag(anchor) } else { None },
            lit,
        }
    }
}

fn clamp(at: (i32, i32), size: (i32, i32)) -> (i32, i32) {
    (at.0.clamp(0, size.0), at.1.clamp(0, size.1))
}

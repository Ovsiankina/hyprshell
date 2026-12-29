//! The color menu: a wheel of dots, hue around and strength outward, that
//! edits the swirl inks, the text, the accent or the ground. A pure model: plain data, no
//! clock, no file.
//!
//! Wiring, done in [`crate::color_menu`]:
//! - Opening the menu builds a [`Wheel::new`] from `config.colors`. After every
//!   hand `config.colors` is [`Wheel::colors`], so everything recolors during a
//!   drag.
//! - Pointer positions are logical pixels from the middle of the [`SIZE`]
//!   square. Down is [`Wheel::press`], moving with the button held is
//!   [`Wheel::drag`]. Arrow keys are [`Wheel::nudge`]. The lightness slider,
//!   the hex field (on enter or on leaving it), the swatches, the harmony row,
//!   the row of the background and the word that reverts have a method each.
//! - On button release, key release and after every other change, ask
//!   [`Wheel::release`]. When it gives colors, write them with
//!   `config::write_look` on the blocking pool, one write at a time. `None`
//!   means there is nothing new to write.
//! - On every config reload call [`Wheel::sync`] with the new `config.colors`.
//!   It ignores the echo of the wheel's own write, so a dot in the hand stays.
//!   The presets go the same way: they change `config.colors`.
//! - Night mode, here or in the control menu, is [`Wheel::set_mode`].

use crate::color::{Hsl, Rgba};
use crate::config::{Colors, Ground, Mode};
use crate::theme::Palette;

/// Side of the wheel, how far full strength is from its middle, and how near
/// to a dot the pointer takes it, in logical pixels.
pub const SIZE: f64 = 252.0;
pub const RADIUS: f64 = 116.0;
const REACH: f64 = 26.0;
/// The lightness of the four inks when they become monochrome.
const SHADES: [f64; 4] = [0.04, 0.12, 0.26, 0.52];

/// One color the menu changes. The four inks revert as one, and so do the two
/// sides of the background.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Swatch {
    /// The number of a swirl ink, from 0.
    Ink(usize),
    Text,
    Accent,
    /// The background of this mode. While it is automatic there is one for
    /// both, under the mode that is on.
    Ground(Mode),
}

/// A color as the plate at the top shows it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Chip {
    pub swatch: Swatch,
    pub color: Rgba,
    /// What is written on it.
    pub letters: Rgba,
    /// It is the user's and not the design's.
    pub own: bool,
}

/// What ties the hues of the first three inks.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Harmony {
    #[default]
    Free,
    Triad,
    Opposite,
    Neighbours,
    /// All four in one hue and strength, from dark to bright.
    Monochrome,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Arrow {
    Left,
    Right,
    Up,
    Down,
}

/// One dot in the hand's reach, and its chip below the wheel.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Dot {
    /// From the middle of the wheel.
    pub x: f64,
    pub y: f64,
    pub color: Rgba,
    /// The number on it.
    pub letters: Rgba,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Wheel {
    /// The one that is on the wheel.
    swatch: Swatch,
    harmony: Harmony,
    /// Kept as hue, strength and lightness: a grey still knows its hue.
    dots: Vec<Hsl>,
    colors: Colors,
    /// What the config file has, as far as the wheel knows.
    saved: Colors,
    /// The backgrounds set by hand, and the one that automatic made of them.
    by_hand: Option<(Option<Ground>, Ground)>,
}

impl Harmony {
    pub const ALL: [Harmony; 5] = [Harmony::Free, Harmony::Triad, Harmony::Opposite, Harmony::Neighbours, Harmony::Monochrome];

    pub const fn name(self) -> &'static str {
        match self {
            Harmony::Free => "free",
            Harmony::Triad => "triad",
            Harmony::Opposite => "opposite",
            Harmony::Neighbours => "neighbours",
            Harmony::Monochrome => "monochrome",
        }
    }

    /// Hue of the first three inks, in degrees from the first.
    const fn turns(self) -> Option<[f64; 3]> {
        match self {
            Harmony::Free | Harmony::Monochrome => None,
            Harmony::Triad => Some([0.0, 120.0, 240.0]),
            Harmony::Opposite => Some([0.0, 180.0, 210.0]),
            Harmony::Neighbours => Some([0.0, 35.0, 70.0]),
        }
    }
}

impl Wheel {
    pub fn new(colors: &Colors) -> Self {
        let mut wheel = Self {
            swatch: Swatch::Ink(0),
            harmony: Harmony::default(),
            dots: Vec::new(),
            colors: colors.clone(),
            saved: colors.clone(),
            by_hand: None,
        };
        wheel.pull();
        wheel
    }

    /// The colors as the wheel has them now, written or not.
    pub fn colors(&self) -> &Colors {
        &self.colors
    }

    pub fn swatch(&self) -> Swatch {
        self.swatch
    }

    /// The four inks, then the text, the accent and the background, which is
    /// two while it is manual.
    pub fn chips(&self) -> Vec<Chip> {
        let c = &self.colors;
        let sides: &[Mode] = if self.manual() { &[Mode::Day, Mode::Night] } else { &[c.mode] };
        let all = (0..4).map(Swatch::Ink).chain([Swatch::Text, Swatch::Accent]).chain(sides.iter().map(|side| Swatch::Ground(*side)));
        let chip = |swatch| {
            let own = match swatch {
                Swatch::Ink(_) => c.swirl.is_some(),
                Swatch::Text => c.text.is_some(),
                Swatch::Accent => c.accent.is_some(),
                Swatch::Ground(side) => c.ground.and_then(|g| g.picked(side)).is_some(),
            };
            let color = self.color(swatch);
            Chip { swatch, color, letters: color.letters(), own }
        };
        all.map(chip).collect()
    }

    /// What a swatch shows: the color as it was picked, or the design's.
    fn color(&self, swatch: Swatch) -> Rgba {
        let c = &self.colors;
        let palette = |mode| Palette::of(&Colors { mode, preset: Vec::new(), ..c.clone() });
        match swatch {
            Swatch::Ink(i) => palette(c.mode).swirl[i],
            Swatch::Text => c.text.unwrap_or_else(|| palette(c.mode).ink),
            Swatch::Accent => palette(c.mode).accent_fill,
            Swatch::Ground(side) => c.ground.and_then(|g| g.picked(side)).unwrap_or_else(|| palette(side).ground),
        }
    }

    /// While it is not `Free` and the swirl shows, a line joins the first
    /// three dots.
    pub fn harmony(&self) -> Harmony {
        self.harmony
    }

    /// The number of the dot in the hand, from 0.
    pub fn selected(&self) -> usize {
        match self.swatch {
            Swatch::Ink(i) => i,
            _ => 0,
        }
    }

    /// The background is set for each mode by hand.
    pub fn manual(&self) -> bool {
        matches!(self.colors.ground, Some(Ground::Each { .. }))
    }

    /// Automatic to manual and back. To manual, both sides begin as they show;
    /// the design's stay the design's. Back, the side of the mode that is on is
    /// the one color; manual again, and both are there as they were.
    pub fn turn_manual(&mut self) {
        let Colors { mode, ground, .. } = self.colors;
        let shows = |mode| Some(Palette::of(&Colors { mode, ground, ..Colors::default() }).ground);
        self.colors.ground = match ground {
            _ if !self.manual() && let Some((one, each)) = self.by_hand && one == ground => Some(each),
            None => Some(Ground::Each { day: None, night: None }),
            Some(Ground::One(_)) => Some(Ground::Each { day: shows(Mode::Day), night: shows(Mode::Night) }),
            Some(each) => {
                let one = each.picked(mode).map(Ground::One);
                self.by_hand = Some((one, each));
                one
            }
        };
        self.pull();
    }

    /// Four for the swirl, one for each of the others.
    pub fn dots(&self) -> Vec<Dot> {
        let dot = |i: usize| {
            let ((x, y), color) = (self.place(i), self.dots[i].rgba());
            Dot { x, y, color, letters: color.letters() }
        };
        (0..self.dots.len()).map(dot).collect()
    }

    pub fn lightness(&self) -> f64 {
        self.dots[self.selected()].l
    }

    pub fn hex(&self) -> String {
        self.dots[self.selected()].rgba().hex()
    }

    /// Puts a color on the wheel.
    pub fn pick(&mut self, swatch: Swatch) {
        let inks = matches!((self.swatch, swatch), (Swatch::Ink(_), Swatch::Ink(_)));
        self.swatch = swatch;
        // The dots are there already, and a grey one knows its hue.
        if !inks {
            self.pull();
        }
    }

    /// Takes the swirl dot under the pointer, or moves the selected one there.
    pub fn press(&mut self, x: f64, y: f64) {
        // Monochrome dots lie on each other: the chosen one stays chosen.
        if matches!(self.swatch, Swatch::Ink(_)) && self.harmony != Harmony::Monochrome {
            let far = |i: usize| {
                let (dx, dy) = self.place(i);
                (dx - x).hypot(dy - y)
            };
            let near = (0..self.dots.len()).min_by(|a, b| far(*a).total_cmp(&far(*b)));
            if let Some(i) = near.filter(|i| far(*i) < REACH) {
                self.swatch = Swatch::Ink(i);
                return;
            }
        }
        self.drag(x, y);
    }

    /// Moves the selected dot to the pointer.
    pub fn drag(&mut self, x: f64, y: f64) {
        // The stock text is nearly black or white, where no hue shows.
        if self.swatch == Swatch::Text && self.colors.text.is_none() {
            self.dots[0].l = if self.colors.mode == Mode::Night { 0.85 } else { 0.2 };
        }
        let (hue, strength) = under(x, y);
        self.turn(hue, strength);
    }

    pub fn nudge(&mut self, arrow: Arrow) {
        let (hue, strength) = match arrow {
            Arrow::Left => (-4.0, 0.0),
            Arrow::Right => (4.0, 0.0),
            Arrow::Up => (0.0, 0.04),
            Arrow::Down => (0.0, -0.04),
        };
        let dot = self.dots[self.selected()];
        self.turn(dot.h + hue, dot.s + strength);
    }

    pub fn set_lightness(&mut self, l: f64) {
        let i = self.selected();
        self.dots[i].l = l.clamp(0.0, 1.0);
        self.push();
    }

    /// `#RRGGBB` or `#RGB`, with or without the `#`. `false` when it is
    /// neither: put [`Wheel::hex`] back in the field.
    pub fn set_hex(&mut self, typed: &str) -> bool {
        let typed = typed.trim().trim_start_matches('#');
        let six = match typed.chars().count() {
            3 => typed.chars().flat_map(|c| [c, c]).collect(),
            6 => typed.to_string(),
            _ => return false,
        };
        let Ok(color) = Rgba::parse_hex(&six) else { return false };
        let i = self.selected();
        self.dots[i] = color.hsl();
        self.harmony = Harmony::Free;
        self.push();
        true
    }

    pub fn set_harmony(&mut self, harmony: Harmony) {
        self.harmony = harmony;
        if let Swatch::Ink(i) = self.swatch
            && harmony != Harmony::Free
        {
            if harmony == Harmony::Monochrome {
                // Of the first ink that has a hue: black has none to give.
                self.tie(self.dots.iter().position(|d| d.s >= 0.2).unwrap_or(0));
                for (dot, l) in self.dots.iter_mut().zip(SHADES) {
                    dot.l = l;
                }
            } else {
                self.swatch = Swatch::Ink(i.min(2));
                self.tie(0);
            }
            self.push();
        }
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.colors.mode = mode;
        self.pull();
    }

    /// What the word at the end reverts.
    pub fn reverts(&self) -> &'static str {
        match self.swatch {
            Swatch::Ink(_) => "revert swirl",
            Swatch::Text => "revert text",
            Swatch::Accent => "revert accent",
            Swatch::Ground(_) => "revert background",
        }
    }

    /// Whether it has something to do; dimmed when not.
    pub fn can_revert(&self) -> bool {
        match self.swatch {
            Swatch::Ink(_) => self.colors.swirl.is_some(),
            Swatch::Text => self.colors.text.is_some(),
            Swatch::Accent => self.colors.accent.is_some(),
            Swatch::Ground(_) => self.colors.ground.is_some(),
        }
    }

    /// Back to the design's colors, for what is on the wheel and no other.
    pub fn revert(&mut self) {
        self.own();
        match self.swatch {
            Swatch::Ink(_) => self.colors.swirl = None,
            Swatch::Text => self.colors.text = None,
            Swatch::Accent => self.colors.accent = None,
            Swatch::Ground(_) => self.colors.ground = None,
        }
        self.harmony = Harmony::Free;
        self.pull();
    }

    /// The user let go: the colors to write, if they are not written yet.
    pub fn release(&mut self) -> Option<Colors> {
        if self.colors == self.saved {
            return None;
        }
        self.saved = self.colors.clone();
        Some(self.saved.clone())
    }

    /// The config was read again. Only news moves the dots.
    pub fn sync(&mut self, colors: &Colors) {
        if *colors != self.saved {
            self.saved = colors.clone();
            if colors.swirl != self.colors.swirl {
                self.harmony = Harmony::Free;
            }
            self.colors = colors.clone();
            self.pull();
        }
    }

    /// What the user's text, accent or ground shows as in this mode, when it could not
    /// be read as picked.
    pub fn corrected(&self) -> Option<Rgba> {
        let p = Palette::of(&self.colors);
        let (picked, shown) = match self.swatch {
            Swatch::Ink(_) => return None,
            Swatch::Text => (self.colors.text?, p.ink),
            Swatch::Accent => (self.colors.accent?, p.accent),
            // Each by hand is never moved.
            Swatch::Ground(_) if self.manual() => return None,
            Swatch::Ground(side) => (self.colors.ground?.picked(side)?, p.ground),
        };
        (picked != shown).then_some(shown)
    }

    /// The line under the wheel.
    pub fn note(&self) -> String {
        let p = Palette::of(&self.colors);
        let shown = match self.swatch {
            Swatch::Ink(i) => {
                let says = ["covers the most.", "also colors your messages and the count.", "also colors captions, urgent and heavy.", "covers the least."];
                return says[i].to_string();
            }
            Swatch::Text => p.ink,
            Swatch::Accent => p.accent,
            Swatch::Ground(side) if side != self.colors.mode => {
                return match side {
                    Mode::Day => "the background by day. it is night now, so it does not show yet.",
                    Mode::Night => "the background at night. it is day now, so it does not show yet.",
                }
                .into();
            }
            Swatch::Ground(_) => {
                let mut note = format!("text reads at {:.1}:1 on it.", p.ink.contrast(p.ground));
                if let Some(c) = self.corrected() {
                    note += &format!(" it shows as {}, so text stays readable.", c.hex());
                }
                return note;
            }
        };
        let mut note = format!("reads at {:.1}:1 on the sheet.", shown.contrast(p.plate));
        if let Some(c) = self.corrected() {
            note += &format!(" as text it shows as {}, so it stays readable.", c.hex());
        }
        note
    }

    fn place(&self, dot: usize) -> (f64, f64) {
        place(self.dots[dot])
    }

    fn turn(&mut self, hue: f64, strength: f64) {
        let i = self.selected();
        let dot = &mut self.dots[i];
        // Black and white have no hue: the dot would move and nothing change.
        if dot.l <= 0.0 || dot.l >= 1.0 {
            dot.l = dot.l.clamp(0.1, 0.9);
        }
        dot.h = hue.rem_euclid(360.0);
        dot.s = strength.clamp(0.0, 1.0);
        self.tie(i);
        self.push();
    }

    /// Turns the first three inks into the harmony, around the one that moved,
    /// or all four into its hue and strength.
    fn tie(&mut self, moved: usize) {
        if self.harmony == Harmony::Monochrome && matches!(self.swatch, Swatch::Ink(_)) {
            let Hsl { h, s, .. } = self.dots[moved];
            self.dots.iter_mut().for_each(|dot| (dot.h, dot.s) = (h, s));
            return;
        }
        let Some(turns) = self.harmony.turns().filter(|_| matches!(self.swatch, Swatch::Ink(_)) && moved < 3) else { return };
        let base = self.dots[moved].h - turns[moved];
        for (dot, turn) in self.dots.iter_mut().zip(turns) {
            dot.h = (base + turn).rem_euclid(360.0);
            if dot.s < 0.2 {
                dot.s = 0.8;
            }
        }
    }

    /// A hand on the paint or the accent takes them back from the picture on
    /// the wallpaper.
    fn own(&mut self) {
        self.colors.from_picture &= matches!(self.swatch, Swatch::Text | Swatch::Ground(_));
    }

    /// Dots to colors.
    fn push(&mut self) {
        self.own();
        let color = |i: usize| self.dots[i].rgba();
        match self.swatch {
            Swatch::Ink(_) => self.colors.swirl = Some(std::array::from_fn(color)),
            Swatch::Text => self.colors.text = Some(color(0)),
            Swatch::Accent => self.colors.accent = Some(color(0)),
            Swatch::Ground(side) => Ground::pick(&mut self.colors.ground, side, color(0)),
        }
    }

    /// Colors to dots.
    fn pull(&mut self) {
        if !self.manual()
            && let Swatch::Ground(side) = &mut self.swatch
        {
            *side = self.colors.mode;
        }
        self.dots = match self.swatch {
            Swatch::Ink(_) => (0..4).map(|i| self.color(Swatch::Ink(i)).hsl()).collect(),
            one => vec![self.color(one).hsl()],
        };
    }
}

/// Where a color lies on the wheel, from its middle.
pub fn place(Hsl { h, s, .. }: Hsl) -> (f64, f64) {
    let (sin, cos) = h.to_radians().sin_cos();
    (cos * s * RADIUS, sin * s * RADIUS)
}

/// The hue and the strength at a place. The strength goes past 1 outside.
pub fn under(x: f64, y: f64) -> (f64, f64) {
    (y.atan2(x).to_degrees(), x.hypot(y) / RADIUS)
}

/// The 575 dots of the wheel itself: middle and color of each, drawn with a
/// radius of 3.6. They never change, so build them once.
pub fn matrix() -> impl Iterator<Item = (f64, f64, Rgba)> {
    let line = || (0..28).map(|i| f64::from(i) * 9.0 - 120.5);
    line().flat_map(move |y| line().map(move |x| (x, y))).filter(|(x, y)| x.hypot(*y) <= RADIUS + 6.0).map(|(x, y)| {
        let color = Hsl { h: y.atan2(x).to_degrees(), s: (x.hypot(y) / RADIUS).min(1.0), l: 0.56 };
        (x, y, color.rgba())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Rgba {
        Rgba::parse_hex(s).unwrap()
    }

    fn inks(w: &Wheel) -> Vec<String> {
        w.dots().iter().map(|d| d.color.hex()).collect()
    }

    // Expected values are from the prototype's functions under node.

    #[test]
    fn it_opens_on_the_design_and_changes_nothing() {
        let w = Wheel::new(&Colors::default());
        assert_eq!((w.swatch(), w.harmony()), (Swatch::Ink(0), Harmony::Free));
        assert_eq!(inks(&w), ["#6F1FD0", "#12B5CE", "#FFD91F", "#ECE8CB"]);
        let d = w.dots()[0];
        assert!((d.x + 4.318_417).abs() < 1e-5 && (d.y + 85.799_342).abs() < 1e-5, "{d:?}");
        assert_eq!((d.letters.hex(), w.dots()[1].letters.hex()), ("#FFFFFF".into(), "#15101A".into()));
        assert_eq!(w.colors(), &Colors::default());
        assert!(!w.can_revert());
    }

    #[test]
    fn pressing_a_dot_takes_it_and_dragging_moves_it() {
        let mut w = Wheel::new(&Colors::default());
        let two = w.dots()[1];
        w.press(two.x + 10.0, two.y - 10.0);
        assert_eq!((w.selected(), w.colors()), (1, &Colors::default()), "taking a dot moves nothing");
        w.pick(Swatch::Ink(0));
        w.drag(58.0, 0.0);
        assert_eq!(inks(&w), ["#B33C3C", "#12B5CE", "#FFD91F", "#ECE8CB"]);
        assert_eq!(w.colors().swirl.unwrap()[0].hex(), "#B33C3C");
        w.drag(0.0, -500.0);
        assert_eq!(inks(&w)[0], "#7800EF", "strength ends at the edge");
        assert!(w.can_revert());
        // Away from every dot a press moves the selected one there.
        w.press(58.0, 0.0);
        assert_eq!(inks(&w)[0], "#B33C3C");
    }

    #[test]
    fn arrows_turn_the_hue_and_change_the_strength() {
        for (arrow, out) in [(Arrow::Right, "#7B1FD0"), (Arrow::Up, "#6F1AD5")] {
            let mut w = Wheel::new(&Colors::default());
            w.nudge(arrow);
            assert_eq!(inks(&w)[0], out);
        }
        let mut w = Wheel::new(&Colors::default());
        for arrow in [Arrow::Right, Arrow::Left, Arrow::Up, Arrow::Down] {
            w.nudge(arrow);
        }
        assert_eq!(inks(&w)[0], "#6F1FD0");
    }

    #[test]
    fn harmony_ties_the_first_three_inks() {
        for (harmony, tied, moved) in [
            (Harmony::Triad, ["#6F1FD0", "#CE6712", "#1FFF84"], ["#3D1FD0", "#CE3112", "#1FFF44"]),
            (Harmony::Opposite, ["#6F1FD0", "#79CE12", "#2AFF1F"], ["#1FB3D0", "#CE3112", "#FFB41F"]),
            (Harmony::Neighbours, ["#6F1FD0", "#CE12C7", "#FF1F74"], ["#D01F69", "#CE3112", "#FFC71F"]),
        ] {
            let mut w = Wheel::new(&Colors::default());
            w.pick(Swatch::Ink(3));
            w.set_harmony(harmony);
            assert_eq!(w.selected(), 2, "the fourth ink is not in it");
            assert_eq!(inks(&w)[..3], tied, "{harmony:?}");
            assert_eq!(inks(&w)[3], "#ECE8CB");
            // Move the second to hue 10, at the strength it has.
            w.pick(Swatch::Ink(1));
            let (a, r) = (10_f64.to_radians(), 0.839_285_714 * RADIUS);
            w.drag(a.cos() * r, a.sin() * r);
            assert_eq!(inks(&w)[..3], moved, "{harmony:?}");
            // The fourth moves alone, and `free` unties without moving.
            w.pick(Swatch::Ink(3));
            w.drag(0.0, -58.0);
            assert_eq!((&inks(&w)[..3], inks(&w)[3].as_str()), (&moved.map(String::from)[..], "#DCCAED"));
            let before = inks(&w);
            w.set_harmony(Harmony::Free);
            assert_eq!(inks(&w), before);
        }
    }

    #[test]
    fn monochrome_is_one_hue_from_dark_to_bright_and_turns_as_one() {
        let swirl = Some(["#000000", "#C72400", "#12B5CE", "#FFFFFF"].map(hex));
        let mut w = Wheel::new(&Colors { swirl, ..Colors::default() });
        w.pick(Swatch::Ink(3));
        w.set_harmony(Harmony::Monochrome);
        let red = hex("#C72400").hsl();
        let same = |w: &Wheel, h: f64, s: f64| w.dots.iter().all(|d| (d.h - h).abs() < 1e-9 && (d.s - s).abs() < 1e-9);
        assert!(same(&w, red.h, red.s), "black has no hue to give: {:?}", w.dots);
        assert_eq!((w.dots.iter().map(|d| d.l).collect::<Vec<_>>(), w.selected()), (SHADES.to_vec(), 3));
        // Pressed where all four lie, the chosen one stays chosen; all move.
        let at = w.dots()[3];
        w.press(at.x, at.y);
        assert_eq!(w.selected(), 3);
        w.drag(0.0, 0.5 * RADIUS);
        assert!(same(&w, 90.0, 0.5));
        assert_eq!(w.dots.iter().map(|d| d.l).collect::<Vec<_>>(), SHADES);
        // One shade can be moved alone, and stays through the next turn.
        w.set_lightness(0.7);
        w.nudge(Arrow::Right);
        assert_eq!(w.dots.iter().map(|d| d.l).collect::<Vec<_>>(), [SHADES[0], SHADES[1], SHADES[2], 0.7]);
        assert!(same(&w, 94.0, 0.5));
        let before = inks(&w);
        w.set_harmony(Harmony::Free);
        assert_eq!(inks(&w), before, "free unties without moving");
    }

    #[test]
    fn a_tied_grey_gets_enough_strength_to_show_its_hue() {
        let grey = hex("#808080");
        let mut w = Wheel::new(&Colors { swirl: Some([grey; 4]), ..Colors::default() });
        w.set_harmony(Harmony::Triad);
        assert!(w.dots()[..3].iter().all(|d| (d.x.hypot(d.y) - 0.8 * RADIUS).abs() < 1e-9));
        assert_eq!(w.dots()[3].color, grey);
    }

    #[test]
    fn lightness_and_hex_set_the_selected_dot() {
        let mut w = Wheel::new(&Colors::default());
        w.set_lightness(0.3);
        assert_eq!((w.hex().as_str(), w.lightness()), ("#471485", 0.3));
        w.set_harmony(Harmony::Triad);
        assert!(w.set_hex(" d3203a "));
        assert_eq!((w.hex().as_str(), w.harmony()), ("#D3203A", Harmony::Free), "a typed color unties");
        assert!(w.set_hex("#fa0"));
        assert_eq!(w.hex(), "#FFAA00");
        let before = w.clone();
        for bad in ["", "#12", "#6F1FD080", "zzzzzz", "éé"] {
            assert!(!w.set_hex(bad), "{bad}");
        }
        assert_eq!(w, before);
    }

    #[test]
    fn a_grey_keeps_its_hue_while_the_wheel_is_open() {
        let mut w = Wheel::new(&Colors::default());
        w.set_lightness(1.0);
        assert_eq!(w.hex(), "#FFFFFF");
        w.release();
        w.sync(&w.colors().clone());
        w.set_lightness(0.468_627_451);
        assert_eq!(w.hex(), "#6F1FD0");
    }

    #[test]
    fn text_and_accent_have_one_dot_on_the_mode_s_own_color() {
        let mut w = Wheel::new(&Colors { mode: Mode::Night, ..Colors::default() });
        w.pick(Swatch::Accent);
        assert_eq!(inks(&w), ["#8A3FF0"], "the fill, not the lettering");
        w.pick(Swatch::Text);
        assert_eq!(inks(&w), ["#ECE8CB"]);
        w.drag(0.0, 116.0);
        assert_eq!(w.colors().text.unwrap().hex(), "#D9FFB3");
        assert_eq!((w.colors().swirl, w.colors().accent), (None, None));

        // By day the default is nearly black: the first drag makes it light
        // enough to have a hue. Later drags keep the lightness.
        let mut w = Wheel::new(&Colors::default());
        w.pick(Swatch::Text);
        w.drag(0.0, 116.0);
        assert_eq!(w.hex(), "#336600");
        w.set_lightness(0.4);
        w.drag(0.0, 58.0);
        assert_eq!(w.lightness(), 0.4);
    }

    #[test]
    fn the_note_says_what_an_ink_does_and_when_a_color_was_corrected() {
        let mut w = Wheel::new(&Colors::default());
        assert_eq!(w.note(), "covers the most.");
        w.pick(Swatch::Ink(1));
        assert_eq!(w.note(), "also colors your messages and the count.");
        w.pick(Swatch::Text);
        assert_eq!(w.note(), "reads at 15.1:1 on the sheet.");
        assert_eq!(w.corrected(), None);
        w.set_hex("#12B5CE");
        assert_eq!(w.corrected(), Some(hex("#074A54")));
        assert_eq!(w.note(), "reads at 8.0:1 on the sheet. as text it shows as #074A54, so it stays readable.");
        w.set_mode(Mode::Night);
        assert_eq!(w.corrected(), Some(hex("#14CEEA")));
        w.pick(Swatch::Accent);
        assert_eq!(w.corrected(), None, "the stock accent has two shades at night, that is no correction");
        w.set_hex("#12B5CE");
        assert_eq!(w.corrected(), None, "it reads as it is");
    }

    #[test]
    fn a_ground_for_each_mode_is_changed_whatever_mode_is_on() {
        let (day, night) = (Some(hex("#F4E8E8")), Some(hex("#1A0505")));
        let mut w = Wheel::new(&Colors { ground: Some(Ground::Each { day, night }), ..Colors::default() });
        w.pick(Swatch::Ground(Mode::Day));
        assert_eq!((w.hex().as_str(), w.corrected()), ("#F4E8E8", None));
        assert!(w.note().starts_with("text reads at"));
        w.pick(Swatch::Ground(Mode::Night));
        assert_eq!((w.hex().as_str(), w.note().as_str()), ("#1A0505", "the background at night. it is day now, so it does not show yet."));
        let shown = Palette::of(w.colors()).ground;
        assert!(w.set_hex("#808080"));
        assert_eq!(w.colors().ground, Some(Ground::Each { day, night: Some(hex("#808080")) }));
        assert_eq!(Palette::of(w.colors()).ground, shown);
        w.set_mode(Mode::Night);
        assert_eq!((w.swatch(), w.hex().as_str(), w.corrected()), (Swatch::Ground(Mode::Night), "#808080", None));
        w.revert();
        assert_eq!((w.colors().ground, w.can_revert(), w.reverts()), (None, false, "revert background"));
    }

    #[test]
    fn an_automatic_ground_has_one_dot_for_both_modes() {
        let mut w = Wheel::new(&Colors { mode: Mode::Night, ..Colors::default() });
        w.pick(Swatch::Ground(Mode::Day));
        assert_eq!((w.swatch(), inks(&w), w.can_revert()), (Swatch::Ground(Mode::Night), vec!["#17121F".to_string()], false));
        w.set_hex("#101820");
        assert_eq!((w.colors().ground, w.corrected()), (Some(Ground::One(hex("#101820"))), None));
        w.set_mode(Mode::Day);
        assert_eq!((w.swatch(), w.hex().as_str()), (Swatch::Ground(Mode::Day), "#101820"), "the dot stays on what was picked");
        assert!(w.corrected().is_some() && w.note().contains("so text stays readable"), "{}", w.note());
    }

    #[test]
    fn a_hand_on_the_paint_takes_the_colors_back_from_the_picture() {
        type Move = fn(&mut Wheel);
        let moves: [(Swatch, Move, bool); 6] = [
            (Swatch::Ink(0), |w| w.drag(3.0, 4.0), false),
            (Swatch::Accent, |w| assert!(w.set_hex("#123456")), false),
            (Swatch::Accent, Wheel::revert, false),
            (Swatch::Text, |w| w.drag(3.0, 4.0), true),
            (Swatch::Ground(Mode::Day), |w| w.drag(3.0, 4.0), true),
            (Swatch::Ground(Mode::Day), Wheel::turn_manual, true),
        ];
        for (swatch, hand, still) in moves {
            let mut w = Wheel::new(&Colors { from_picture: true, ..Colors::default() });
            w.pick(swatch);
            hand(&mut w);
            assert_eq!(w.colors().from_picture, still, "{swatch:?}");
        }
    }

    #[test]
    fn automatic_and_back_keeps_both_backgrounds_until_another_is_picked() {
        let each = Ground::Each { day: Some(hex("#F4E8E8")), night: Some(hex("#1A0505")) };
        let mut w = Wheel::new(&Colors { ground: Some(each), ..Colors::default() });
        w.turn_manual();
        assert_eq!(w.colors().ground, Some(Ground::One(hex("#F4E8E8"))));
        w.set_mode(Mode::Night);
        w.turn_manual();
        assert_eq!(w.colors().ground, Some(each));
        w.turn_manual();
        w.pick(Swatch::Ground(Mode::Night));
        w.set_hex("#101820");
        w.turn_manual();
        assert_eq!(w.colors().ground.unwrap().picked(Mode::Night), Some(hex("#101820")), "the new one counts");
    }

    #[test]
    fn a_drag_colors_black_and_white_too() {
        for (from, l) in [("#000000", 0.1), ("#FFFFFF", 0.9)] {
            let mut w = Wheel::new(&Colors { ground: Some(Ground::One(hex(from))), ..Colors::default() });
            w.pick(Swatch::Ground(Mode::Day));
            w.drag(116.0, 0.0);
            assert_ne!(w.hex(), from);
            assert_eq!(w.lightness(), l);
        }
    }

    #[test]
    fn revert_resets_only_the_group_that_shows() {
        let own = Colors {
            mode: Mode::Night,
            swirl: Some([hex("#112233"); 4]),
            text: Some(hex("#445566")),
            accent: Some(hex("#778899")),
            ground: Some(Ground::One(hex("#101820"))),
            ..Colors::default()
        };
        for (swatch, left) in [
            (Swatch::Ink(0), Colors { swirl: None, ..own.clone() }),
            (Swatch::Text, Colors { text: None, ..own.clone() }),
            (Swatch::Accent, Colors { accent: None, ..own.clone() }),
            (Swatch::Ground(Mode::Day), Colors { ground: None, ..own.clone() }),
        ] {
            let mut w = Wheel::new(&own);
            w.pick(swatch);
            assert!(w.can_revert());
            w.revert();
            assert_eq!(w.colors(), &left);
            assert!(!w.can_revert());
            assert_eq!(w.release(), Some(left));
        }
    }

    #[test]
    fn a_release_gives_the_colors_once_and_the_echo_moves_nothing() {
        let mut w = Wheel::new(&Colors::default());
        assert_eq!(w.release(), None);
        w.drag(58.0, 0.0);
        let written = w.release().unwrap();
        assert_eq!(&written, w.colors());
        assert_eq!(w.release(), None);
        // The next drag has begun when the file watcher reports the write.
        w.drag(0.0, -58.0);
        let held = w.clone();
        w.sync(&written);
        assert_eq!(w, held);
        // An edit by hand wins.
        let by_hand = Colors { accent: Some(hex("#123456")), ..Colors::default() };
        w.sync(&by_hand);
        assert_eq!(w.release(), None);
        assert_eq!(w.colors(), &by_hand);
        assert_eq!(inks(&w)[0], "#6F1FD0");
    }

    #[test]
    fn the_swatches_say_every_color_and_whose_it_is() {
        let night = Some(hex("#1A0505"));
        let mut w = Wheel::new(&Colors { accent: Some(hex("#123456")), ..Colors::default() });
        let says = |w: &Wheel| w.chips().iter().map(|c| (c.swatch, c.color.hex(), c.own)).collect::<Vec<_>>();
        let all = says(&w);
        assert_eq!(all.len(), 7);
        assert_eq!(all[1], (Swatch::Ink(1), "#12B5CE".into(), false));
        assert_eq!(all[4], (Swatch::Text, "#15101A".into(), false));
        assert_eq!(all[5], (Swatch::Accent, "#123456".into(), true));
        assert_eq!(all[6], (Swatch::Ground(Mode::Day), "#DFDEC0".into(), false));
        w.sync(&Colors { ground: Some(Ground::Each { day: None, night }), ..Colors::default() });
        assert_eq!(says(&w)[6..], [(Swatch::Ground(Mode::Day), "#DFDEC0".into(), false), (Swatch::Ground(Mode::Night), "#1A0505".into(), true)]);
    }

    #[test]
    fn manual_begins_as_it_shows_and_automatic_takes_the_side_that_is_on() {
        for (mode, picked, back) in [(Mode::Day, "#FFFFFF", "#E1E1E1"), (Mode::Night, "#000000", "#000000")] {
            let mut w = Wheel::new(&Colors { mode, ground: Some(Ground::One(hex(picked))), ..Colors::default() });
            w.pick(Swatch::Ground(mode));
            let before = Palette::of(w.colors());
            w.turn_manual();
            assert!(w.manual());
            assert_eq!(Palette::of(w.colors()), before, "nothing changes on the screen");
            w.turn_manual();
            assert_eq!(w.colors().ground, Some(Ground::One(hex(back))));
        }
        // The design's stays the design's, both ways.
        let mut w = Wheel::new(&Colors::default());
        w.turn_manual();
        assert_eq!(w.colors().ground, Some(Ground::Each { day: None, night: None }));
        assert_eq!((Palette::of(w.colors()).plate, w.chips().len()), (Palette::of(&Colors::default()).plate, 8));
        w.turn_manual();
        assert_eq!(w.colors(), &Colors::default());
    }

    #[test]
    fn a_preset_put_on_beside_the_wheel_unties_the_harmony() {
        let mut w = Wheel::new(&Colors::default());
        w.set_harmony(Harmony::Triad);
        w.sync(&Colors { swirl: Some([hex("#112233"); 4]), ..Colors::default() });
        assert_eq!((w.harmony(), inks(&w)), (Harmony::Free, vec!["#112233".to_string(); 4]));
        assert_eq!(w.release(), None);
    }

    #[test]
    fn the_matrix_is_the_prototype_s() {
        let m: Vec<_> = matrix().collect();
        assert_eq!(m.len(), 575);
        assert_eq!((m[0].0, m[0].1, m[0].2.hex().as_str()), (-12.5, -120.5, "#791FFF"));
        assert!(m.iter().any(|(x, y, c)| (*x, *y, c.hex().as_str()) == (-3.5, -111.5, "#8823FB")));
    }
}

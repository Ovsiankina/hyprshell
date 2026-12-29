//! The color menu: a wheel of dots, hue around and strength outward, that
//! edits the swirl inks, the text or the accent. A pure model: plain data, no
//! clock, no file.
//!
//! Wiring, done in [`crate::color_menu`]:
//! - Opening the menu builds a [`Wheel::new`] from `config.colors`. After every
//!   hand `config.colors` is [`Wheel::colors`], so everything recolors during a
//!   drag.
//! - Pointer positions are logical pixels from the middle of the [`SIZE`]
//!   square. Down is [`Wheel::press`], moving with the button held is
//!   [`Wheel::drag`]. Arrow keys are [`Wheel::nudge`]. The lightness slider,
//!   the hex field (on enter or on leaving it), the numbered chips, the tabs,
//!   the harmony row, the preset row, `save as preset` and `revert to default`
//!   have a method each.
//! - On button release, key release and after every other change, ask
//!   [`Wheel::release`]. When it gives colors, write them with
//!   `config::write_look` on the blocking pool, one write at a time. `None`
//!   means there is nothing new to write.
//! - On every config reload call [`Wheel::sync`] with the new `config.colors`.
//!   It ignores the echo of the wheel's own write, so a dot in the hand stays.
//! - Night mode, here or in the control menu, is [`Wheel::set_mode`].

use crate::color::{Hsl, Rgba};
use crate::config::{Colors, DEFAULT, FREE, Mode, Own, PRESETS, Preset};
use crate::theme::Palette;

/// Side of the wheel, how far full strength is from its middle, and how near
/// to a dot the pointer takes it, in logical pixels.
pub const SIZE: f64 = 252.0;
pub const RADIUS: f64 = 116.0;
const REACH: f64 = 26.0;

/// The three things the menu changes, each with its own revert.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Group {
    #[default]
    Swirl,
    Text,
    Accent,
}

/// What ties the hues of the first three inks.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Harmony {
    #[default]
    Free,
    Triad,
    Opposite,
    Neighbours,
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
    group: Group,
    harmony: Harmony,
    selected: usize,
    /// Kept as hue, strength and lightness: a grey still knows its hue.
    dots: Vec<Hsl>,
    colors: Colors,
    /// What the config file has, as far as the wheel knows.
    saved: Colors,
}

impl Harmony {
    pub const ALL: [Harmony; 4] = [Harmony::Free, Harmony::Triad, Harmony::Opposite, Harmony::Neighbours];

    pub const fn name(self) -> &'static str {
        match self {
            Harmony::Free => "free",
            Harmony::Triad => "triad",
            Harmony::Opposite => "opposite",
            Harmony::Neighbours => "neighbours",
        }
    }

    /// Hue of the first three inks, in degrees from the first.
    const fn turns(self) -> Option<[f64; 3]> {
        match self {
            Harmony::Free => None,
            Harmony::Triad => Some([0.0, 120.0, 240.0]),
            Harmony::Opposite => Some([0.0, 180.0, 210.0]),
            Harmony::Neighbours => Some([0.0, 35.0, 70.0]),
        }
    }
}

impl Wheel {
    pub fn new(colors: &Colors) -> Self {
        let mut wheel = Self {
            group: Group::default(),
            harmony: Harmony::default(),
            selected: 0,
            dots: Vec::new(),
            colors: colors.clone(),
            saved: colors.clone(),
        };
        wheel.pull();
        wheel
    }

    /// The colors as the wheel has them now, written or not.
    pub fn colors(&self) -> &Colors {
        &self.colors
    }

    pub fn group(&self) -> Group {
        self.group
    }

    /// While it is not `Free` and the swirl shows, a line joins the first
    /// three dots.
    pub fn harmony(&self) -> Harmony {
        self.harmony
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    /// Four for the swirl, one for the text or the accent.
    pub fn dots(&self) -> Vec<Dot> {
        let dot = |i: usize| {
            let ((x, y), color) = (self.place(i), self.dots[i].rgba());
            Dot { x, y, color, letters: color.letters() }
        };
        (0..self.dots.len()).map(dot).collect()
    }

    pub fn lightness(&self) -> f64 {
        self.dots[self.selected].l
    }

    pub fn hex(&self) -> String {
        self.dots[self.selected].rgba().hex()
    }

    /// Shows another group.
    pub fn pick(&mut self, group: Group) {
        self.group = group;
        self.selected = 0;
        self.pull();
    }

    /// Selects a dot by its number, from 0.
    pub fn select(&mut self, dot: usize) {
        if dot < self.dots.len() {
            self.selected = dot;
        }
    }

    /// Takes the swirl dot under the pointer, or moves the selected one there.
    pub fn press(&mut self, x: f64, y: f64) {
        if self.group == Group::Swirl {
            let far = |i: usize| {
                let (dx, dy) = self.place(i);
                (dx - x).hypot(dy - y)
            };
            let near = (0..self.dots.len()).min_by(|a, b| far(*a).total_cmp(&far(*b)));
            if let Some(i) = near.filter(|i| far(*i) < REACH) {
                self.selected = i;
                return;
            }
        }
        self.drag(x, y);
    }

    /// Moves the selected dot to the pointer.
    pub fn drag(&mut self, x: f64, y: f64) {
        // The stock text is nearly black or white, where no hue shows.
        if self.group == Group::Text && self.colors.text.is_none() {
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
        let dot = self.dots[self.selected];
        self.turn(dot.h + hue, dot.s + strength);
    }

    pub fn set_lightness(&mut self, l: f64) {
        self.dots[self.selected].l = l.clamp(0.0, 1.0);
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
        self.dots[self.selected] = color.hsl();
        self.harmony = Harmony::Free;
        self.push();
        true
    }

    pub fn set_harmony(&mut self, harmony: Harmony) {
        self.harmony = harmony;
        if self.group == Group::Swirl && harmony != Harmony::Free {
            self.selected = self.selected.min(2);
            self.tie(0);
            self.push();
        }
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.colors.mode = mode;
        self.pull();
    }

    /// Whether `revert to default` has something to do; dimmed when not.
    pub fn can_revert(&self) -> bool {
        match self.group {
            Group::Swirl => self.colors.swirl.is_some(),
            Group::Text => self.colors.text.is_some(),
            Group::Accent => self.colors.accent.is_some(),
        }
    }

    /// Back to the design's colors, for the group that shows and no other.
    pub fn revert(&mut self) {
        self.own();
        match self.group {
            Group::Swirl => self.colors.swirl = None,
            Group::Text => self.colors.text = None,
            Group::Accent => self.colors.accent = None,
        }
        self.harmony = Harmony::Free;
        self.pull();
    }

    /// The name of the preset the colors are, `default` for the design's, or
    /// `free`. A preset is all three groups; day or night is no part of it.
    pub fn preset(&self) -> &str {
        match self.same(self.colors.own()) {
            Some(0) => DEFAULT,
            Some(i) => &self.colors.preset[i - 1].name,
            None => FREE,
        }
    }

    /// Whether `save as preset` has something to do; dimmed when not.
    pub fn can_save(&self) -> bool {
        self.preset() == FREE && self.colors.preset.len() < PRESETS
    }

    /// Keeps the colors under the first free number.
    pub fn save_preset(&mut self) {
        if !self.can_save() {
            return;
        }
        let all = &self.colors.preset;
        let name = (1..).map(|n| format!("preset {n}")).find(|name| all.iter().all(|p| p.name != *name));
        let (swirl, text, accent) = self.colors.own();
        self.colors.preset.extend(name.map(|name| Preset { name, swirl, text, accent }));
    }

    /// The next preset that looks like none before it; from `free` the
    /// design's colors.
    pub fn next_preset(&mut self) {
        let after = self.same(self.colors.own()).map_or(0, |i| i + 1);
        let next = (after..=self.colors.preset.len()).map(|i| (i, self.look(i))).find(|(i, own)| self.same(*own) == Some(*i));
        self.colors.from_picture = false;
        (self.colors.swirl, self.colors.text, self.colors.accent) = next.map_or_else(Own::default, |(_, own)| own);
        self.harmony = Harmony::Free;
        self.pull();
    }

    /// The design's colors are number 0, the presets follow.
    fn look(&self, i: usize) -> Own {
        i.checked_sub(1).map_or_else(Own::default, |i| self.colors.preset[i].own())
    }

    fn same(&self, own: Own) -> Option<usize> {
        (0..=self.colors.preset.len()).find(|i| self.look(*i) == own)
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
            self.colors = colors.clone();
            self.pull();
        }
    }

    /// What the user's text or accent shows as in this mode, when it could not
    /// be read as picked.
    pub fn corrected(&self) -> Option<Rgba> {
        let p = Palette::of(&self.colors);
        let (picked, shown) = match self.group {
            Group::Swirl => return None,
            Group::Text => (self.colors.text?, p.ink),
            Group::Accent => (self.colors.accent?, p.accent),
        };
        (picked != shown).then_some(shown)
    }

    /// The line under the wheel.
    pub fn note(&self) -> String {
        let p = Palette::of(&self.colors);
        let shown = match self.group {
            Group::Swirl => {
                let says = ["covers the most.", "also colors your messages and the count.", "also colors captions, urgent and heavy.", "covers the least."];
                return says[self.selected].to_string();
            }
            Group::Text => p.ink,
            Group::Accent => p.accent,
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
        let dot = &mut self.dots[self.selected];
        dot.h = hue.rem_euclid(360.0);
        dot.s = strength.clamp(0.0, 1.0);
        self.tie(self.selected);
        self.push();
    }

    /// Turns the first three inks into the harmony, around the one that moved.
    fn tie(&mut self, moved: usize) {
        let Some(turns) = self.harmony.turns().filter(|_| self.group == Group::Swirl && moved < 3) else { return };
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
        self.colors.from_picture &= self.group == Group::Text;
    }

    /// Dots to colors.
    fn push(&mut self) {
        self.own();
        let color = |i: usize| self.dots[i].rgba();
        match self.group {
            Group::Swirl => self.colors.swirl = Some(std::array::from_fn(color)),
            Group::Text => self.colors.text = Some(color(0)),
            Group::Accent => self.colors.accent = Some(color(0)),
        }
    }

    /// Colors to dots.
    fn pull(&mut self) {
        let p = Palette::of(&self.colors);
        self.dots = match self.group {
            Group::Swirl => p.swirl.map(Rgba::hsl).to_vec(),
            Group::Text => vec![self.colors.text.unwrap_or(p.ink).hsl()],
            Group::Accent => vec![p.accent_fill.hsl()],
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
        assert_eq!((w.group(), w.harmony(), w.selected()), (Group::Swirl, Harmony::Free, 0));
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
        w.select(0);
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
            w.select(3);
            w.set_harmony(harmony);
            assert_eq!(w.selected(), 2, "the fourth ink is not in it");
            assert_eq!(inks(&w)[..3], tied, "{harmony:?}");
            assert_eq!(inks(&w)[3], "#ECE8CB");
            // Move the second to hue 10, at the strength it has.
            w.select(1);
            let (a, r) = (10_f64.to_radians(), 0.839_285_714 * RADIUS);
            w.drag(a.cos() * r, a.sin() * r);
            assert_eq!(inks(&w)[..3], moved, "{harmony:?}");
            // The fourth moves alone, and `free` unties without moving.
            w.select(3);
            w.drag(0.0, -58.0);
            assert_eq!((&inks(&w)[..3], inks(&w)[3].as_str()), (&moved.map(String::from)[..], "#DCCAED"));
            let before = inks(&w);
            w.set_harmony(Harmony::Free);
            assert_eq!(inks(&w), before);
        }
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
        w.pick(Group::Accent);
        assert_eq!(inks(&w), ["#8A3FF0"], "the fill, not the lettering");
        w.pick(Group::Text);
        assert_eq!(inks(&w), ["#ECE8CB"]);
        w.drag(0.0, 116.0);
        assert_eq!(w.colors().text.unwrap().hex(), "#D9FFB3");
        assert_eq!((w.colors().swirl, w.colors().accent), (None, None));

        // By day the default is nearly black: the first drag makes it light
        // enough to have a hue. Later drags keep the lightness.
        let mut w = Wheel::new(&Colors::default());
        w.pick(Group::Text);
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
        w.select(1);
        assert_eq!(w.note(), "also colors your messages and the count.");
        w.pick(Group::Text);
        assert_eq!(w.note(), "reads at 15.1:1 on the sheet.");
        assert_eq!(w.corrected(), None);
        w.set_hex("#12B5CE");
        assert_eq!(w.corrected(), Some(hex("#074A54")));
        assert_eq!(w.note(), "reads at 8.0:1 on the sheet. as text it shows as #074A54, so it stays readable.");
        w.set_mode(Mode::Night);
        assert_eq!(w.corrected(), Some(hex("#14CEEA")));
        w.pick(Group::Accent);
        assert_eq!(w.corrected(), None, "the stock accent has two shades at night, that is no correction");
        w.set_hex("#12B5CE");
        assert_eq!(w.corrected(), None, "it reads as it is");
    }

    #[test]
    fn a_hand_on_the_paint_takes_the_colors_back_from_the_picture() {
        type Move = fn(&mut Wheel);
        let moves: [(Group, Move, bool); 5] = [
            (Group::Swirl, |w| w.drag(3.0, 4.0), false),
            (Group::Accent, |w| assert!(w.set_hex("#123456")), false),
            (Group::Accent, Wheel::revert, false),
            (Group::Text, |w| w.drag(3.0, 4.0), true),
            (Group::Text, Wheel::next_preset, false),
        ];
        for (group, hand, still) in moves {
            let mut w = Wheel::new(&Colors { from_picture: true, ..Colors::default() });
            w.pick(group);
            hand(&mut w);
            assert_eq!(w.colors().from_picture, still, "{group:?}");
        }
    }

    #[test]
    fn revert_resets_only_the_group_that_shows() {
        let own = Colors {
            mode: Mode::Night,
            swirl: Some([hex("#112233"); 4]),
            text: Some(hex("#445566")),
            accent: Some(hex("#778899")),
            ..Colors::default()
        };
        for (group, left) in [
            (Group::Swirl, Colors { swirl: None, ..own.clone() }),
            (Group::Text, Colors { text: None, ..own.clone() }),
            (Group::Accent, Colors { accent: None, ..own.clone() }),
        ] {
            let mut w = Wheel::new(&own);
            w.pick(group);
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
    fn a_saved_preset_is_the_current_colors_and_editing_leaves_it_alone() {
        let mut w = Wheel::new(&Colors { mode: Mode::Night, ..Colors::default() });
        assert_eq!((w.preset(), w.can_save()), ("default", false), "the design's colors are there already");
        w.save_preset();
        assert_eq!(w.release(), None);
        w.pick(Group::Accent);
        w.set_hex("#123456");
        assert_eq!((w.preset(), w.can_save()), ("free", true));
        w.save_preset();
        assert_eq!((w.preset(), w.can_save()), ("preset 1", false));
        let kept = Preset { name: "preset 1".into(), swirl: None, text: None, accent: Some(hex("#123456")) };
        assert_eq!(w.colors().preset, [kept.clone()], "what is the design's stays the design's, by day and at night");
        w.save_preset();
        assert_eq!(w.colors().preset.len(), 1, "once is enough");
        w.set_hex("#654321");
        assert_eq!((w.preset(), &w.colors().preset[..]), ("free", &[kept][..]));
        w.set_mode(Mode::Day);
        w.set_hex("#123456");
        assert_eq!(w.preset(), "preset 1", "day or night is no part of it");
    }

    #[test]
    fn the_smallest_free_number_names_a_preset_until_there_are_enough() {
        let named = |name: &str, accent: &str| Preset { name: name.into(), swirl: None, text: None, accent: Some(hex(accent)) };
        let preset = vec![named("preset 1", "#000001"), named("sea", "#000002"), named("preset 3", "#000003")];
        let mut w = Wheel::new(&Colors { preset, ..Colors::default() });
        w.pick(Group::Text);
        for n in 4..=PRESETS {
            w.set_hex(&format!("#0000{n:02}"));
            w.save_preset();
        }
        let names: Vec<_> = w.colors().preset.iter().map(|p| p.name.as_str()).collect();
        assert_eq!((names[3], names[4], names.len()), ("preset 2", "preset 4", PRESETS));
        w.set_hex("#abcdef");
        assert!(!w.can_save());
        w.save_preset();
        assert_eq!(w.colors().preset.len(), PRESETS);
    }

    #[test]
    fn the_presets_go_round_from_the_design_s_colors() {
        let sea = Preset { name: "sea".into(), swirl: Some([hex("#112233"); 4]), text: Some(hex("#445566")), accent: None };
        let copy = Preset { name: "copy".into(), ..sea.clone() };
        let red = Preset { name: "red".into(), swirl: None, text: None, accent: Some(hex("#AA0000")) };
        let mut w = Wheel::new(&Colors { mode: Mode::Night, preset: vec![sea.clone(), copy, red], ..Colors::default() });
        w.set_harmony(Harmony::Triad);
        assert_eq!(w.preset(), "free");
        // A copy looks like the first of its kind and does not hold the row up.
        for name in ["default", "sea", "red", "default", "sea"] {
            w.next_preset();
            assert_eq!(w.preset(), name);
        }
        assert_eq!(w.harmony(), Harmony::Free);
        let c = w.colors();
        assert_eq!((c.swirl, c.text, c.accent, c.mode), (sea.swirl, sea.text, None, Mode::Night));
        assert_eq!(inks(&w), ["#112233"; 4]);
        let mut w = Wheel::new(&Colors::default());
        w.next_preset();
        assert_eq!(w.preset(), "default", "nowhere to go");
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

//! The on-screen keyboard: which keys there are and what each types
//! ([`board`]), what a finger on one does (here), how that reaches the focused
//! window ([`door`]), and the finger that brings the keyboard up by itself
//! ([`touch`]).
//!
//! Its surface never takes the keyboard: what is typed goes to the window that
//! has it.
//!
//! A modifier is not held down for the compositor while it waits for its key:
//! it goes down just before the key and up just after. With Super held, the
//! next touch would be Hyprland's `SUPER + mouse` and never reach the key.

pub mod board;
pub mod door;
pub mod touch;

pub use board::{Board, Key, Kind, Mod};
pub use door::Door;

use crate::config::SwirlMode;
use crate::layout::Rules;
use crate::motion::{FAST, LINEAR, Pace, Tween};
use crate::osd;
use crate::state::State;
use crate::theme::{Palette, size};
use std::time::Duration;

/// As it lies on the monitor.
pub const HEIGHT: f32 = 282.0;
const WIDTH: f32 = 1300.0;
/// Up and down, ms.
const RISE: u64 = 110;
const SINK: u64 = 70;
/// Nearer to its place on the bar than this it sticks, and once it does the
/// hand has to pull it further to get it off.
const NEAR: f32 = 24.0;
const OFF: f32 = 40.0;
/// So much of it stays on the monitor both ways: one window of paint, to take
/// it by.
const GRIP: f32 = 132.0;

/// How wide it is on an output this wide: the hollow corners need room too.
// shortcut: on an output narrower than 1360 the keys get narrower and their
// words do not; drop the paint there when somebody has one.
pub fn wide(output: u32) -> f32 {
    WIDTH.min(output as f32 - 2.0 * size::CORNER_X)
}

/// Its upper edge while it stands on the bar.
fn home(screen: u32) -> f32 {
    screen as f32 - size::BAR_HEIGHT - HEIGHT
}

/// How long a modifier stays.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Latch {
    #[default]
    Off,
    /// For the next key.
    Next,
    /// Until it is touched again.
    Kept,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hand {
    /// A finger or a button on the key with this [`Key::code`].
    Down(u16),
    /// On what is no key, here on the monitor: it can be dragged now.
    Grab(f32, f32),
    Drag(f32, f32),
    /// It went up, wherever that was.
    Up,
    /// The mouse is over this key, without pressing it.
    Over(Option<u16>),
    Close,
}

/// One key for the compositor, by its Linux input code.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stroke {
    pub code: u16,
    pub down: bool,
}

/// What the compositor knows to be down: a key, and the modifiers that went
/// down for it.
#[derive(Clone, PartialEq, Debug)]
struct Held {
    code: u16,
    mods: Vec<u16>,
}

/// The keyboard, until it has left.
#[derive(Clone, PartialEq, Debug)]
pub struct Osk {
    pub output: String,
    /// Not on its way down.
    pub open: bool,
    /// 1 behind the bar, 0 home.
    away: Tween,
    /// Its middle, to the right of the monitor's.
    x: Tween,
    /// How far above its place on the bar the hand has it. Nothing shows of
    /// that while it sticks.
    lifted: f32,
    /// 1 on the bar, 0 free.
    stuck: Tween,
    /// While it is dragged: the hand, less `x` and `lifted`.
    grab: Option<(f32, f32)>,
    board: Board,
    mods: [Latch; Mod::ALL.len()],
    caps: bool,
    function: bool,
    /// The accent that waits for its letter.
    dead: Option<u16>,
    held: Option<Held>,
    /// The key under the finger.
    finger: Option<u16>,
    over: Option<u16>,
}

impl Osk {
    pub fn new(output: String, board: Board, now: Duration, pace: Pace) -> Self {
        let mut away = Tween::still(1.0);
        away.retarget(0.0, now, 0, pace.control(RISE), FAST);
        let (x, stuck) = (Tween::still(0.0), Tween::still(1.0));
        Self { output, open: true, away, x, lifted: 0.0, stuck, grab: None, board, mods: Default::default(), caps: false, function: false, dead: None, held: None, finger: None, over: None }
    }

    /// With the keys as they are now. One that was leaving comes back up from
    /// wherever it is, to the middle of the bar.
    pub fn again(&mut self, board: Board, now: Duration, pace: Pace) {
        let was = self.clone();
        *self = Self { away: was.away, x: was.x, lifted: was.lifted, stuck: was.stuck, grab: was.grab, ..Self::new(was.output, board, now, pace) };
        if !was.open {
            for (tween, home) in [(&mut self.away, 0.0), (&mut self.x, 0.0), (&mut self.stuck, 1.0)] {
                tween.retarget(home, now, 0, pace.control(RISE), FAST);
            }
        }
    }

    /// It sticks to the bar, or is on its way there.
    pub fn docked(&self) -> bool {
        self.stuck.target() == 1.0
    }

    /// Its upper left corner on a monitor of this size.
    fn at(&self, (w, h): (u32, u32), now: Duration) -> (f32, f32) {
        let x = (w as f32 - wide(w)) / 2.0 + self.x.value(now);
        let (away, off) = (self.away.value(now), self.lifted * (1.0 - self.stuck.value(now)));
        // Behind the bar it is gone, wherever it leaves from.
        let y = home(h) - off + away * (off + HEIGHT + size::BAR_HEIGHT);
        (x, y)
    }

    /// Whether it lies where the level comes up.
    pub fn over_level(&self, screen: (u32, u32), now: Duration) -> bool {
        let (_, y) = self.at(screen, now);
        self.x.value(now).abs() < (wide(screen.0) + osd::WIDTH) / 2.0 && y > home(screen.1) - osd::HEIGHT
    }

    fn keep_on(&mut self, (w, h): (u32, u32)) {
        let most = (w as f32 + wide(w)) / 2.0 - GRIP;
        if self.x.target().abs() > most {
            self.x = Tween::still(self.x.target().clamp(-most, most));
        }
        self.lifted = self.lifted.clamp(0.0, (home(h) + HEIGHT - GRIP).max(0.0));
    }

    fn drag(&mut self, (x, y): (f32, f32), now: Duration, pace: Pace) {
        let Some(grab) = self.grab else { return };
        self.x = Tween::still(x - grab.0);
        self.lifted = grab.1 - y;
        match self.docked() {
            true if self.lifted > OFF => self.stuck.retarget(0.0, now, 0, pace.control(SINK), LINEAR),
            false if self.lifted < NEAR => self.stuck.retarget(1.0, now, 0, pace.control(RISE), FAST),
            _ => {}
        }
    }

    pub fn rules(&self) -> &Rules {
        &self.board.rules
    }

    pub fn gone(&self, now: Duration) -> bool {
        !self.open && !self.away.running(now)
    }

    pub fn running(&self, now: Duration) -> bool {
        [self.away, self.x, self.stuck].iter().any(|t| t.running(now))
    }

    pub fn latch(&self, m: Mod) -> Latch {
        self.mods[m as usize]
    }

    fn on(&self, m: Mod) -> bool {
        self.latch(m) != Latch::Off
    }

    /// What the compositor must hear, in this order.
    pub fn hand(&mut self, hand: Hand, now: Duration, pace: Pace) -> Vec<Stroke> {
        match hand {
            _ if !self.open => Vec::new(),
            Hand::Down(code) => self.down(code, now, pace),
            Hand::Grab(x, y) => {
                let lifted = if self.docked() { 0.0 } else { self.lifted };
                self.grab = Some((x - self.x.value(now), y + lifted));
                (self.over, self.finger) = (None, None);
                self.up()
            }
            Hand::Drag(x, y) => {
                self.drag((x, y), now, pace);
                Vec::new()
            }
            Hand::Up => {
                (self.finger, self.grab) = (None, None);
                self.up()
            }
            Hand::Over(key) => {
                self.over = key;
                Vec::new()
            }
            Hand::Close => self.close(now, pace),
        }
    }

    fn close(&mut self, now: Duration, pace: Pace) -> Vec<Stroke> {
        self.open = false;
        (self.over, self.finger, self.grab) = (None, None, None);
        self.away.retarget(1.0, now, 0, pace.control(SINK), LINEAR);
        self.up()
    }

    fn down(&mut self, key: u16, now: Duration, pace: Pace) -> Vec<Stroke> {
        let (level, f) = (self.level(), self.function_key(key));
        let Some(k) = self.board.key(key) else { return Vec::new() };
        let accent = f.is_none() && k.dead[level] && ![Mod::Ctrl, Mod::Alt, Mod::Super].iter().any(|m| self.on(*m));
        if k.kind == Kind::Text && f.is_none() && k.labels[level].is_empty() {
            return Vec::new();
        }
        // A second finger types: the first one lets go of the frame.
        (self.finger, self.grab) = (Some(key), None);
        match k.kind {
            Kind::Mod(m) => {
                let latch = &mut self.mods[m as usize];
                *latch = match latch {
                    Latch::Off => Latch::Next,
                    Latch::Next => Latch::Kept,
                    Latch::Kept => Latch::Off,
                };
                return Vec::new();
            }
            Kind::Fn => {
                self.function = !self.function;
                return Vec::new();
            }
            Kind::Hide => return self.close(now, pace),
            Kind::Caps => self.caps = !self.caps,
            Kind::Text | Kind::Named => self.dead = Some(key).filter(|_| accent && self.dead.is_none()),
        }
        // A second finger: the first key is over.
        let mut strokes = self.up();
        let code = f.map_or(key, |n| board::FUNCTION[n]);
        let mods: Vec<u16> = Mod::ALL.into_iter().filter(|m| self.on(*m)).filter_map(|m| self.board.code(m)).collect();
        strokes.extend(mods.iter().chain([&code]).map(|&code| Stroke { code, down: true }));
        self.held = Some(Held { code, mods });
        strokes
    }

    fn level(&self) -> usize {
        board::level(self.on(Mod::Shift), self.on(Mod::AltGr), self.caps)
    }

    /// Which of F1 to F12 this key is now, from 0.
    fn function_key(&self, key: u16) -> Option<usize> {
        let first = self.board.rows.first().filter(|_| self.function)?;
        first.iter().take(board::FUNCTION.len()).position(|k| k.code == key)
    }

    fn up(&mut self) -> Vec<Stroke> {
        let Some(Held { code, mods }) = self.held.take() else { return Vec::new() };
        for latch in self.mods.iter_mut().filter(|l| **l == Latch::Next) {
            *latch = Latch::Off;
        }
        [code].into_iter().chain(mods.into_iter().rev()).map(|code| Stroke { code, down: false }).collect()
    }

    /// `base` is where the bar's upper edge is, above the edge of the screen.
    pub fn view(&self, palette: Palette, swirl: SwirlMode, phase: f32, size: (u32, u32), base: f32, now: Duration) -> OskView {
        let level = self.level();
        let third = |k: &Key| {
            let third = &k.labels[board::level(false, true, false)];
            let shown = k.kind == Kind::Text && !self.on(Mod::AltGr) && !self.function && *third != k.labels[0];
            if shown { third.clone() } else { String::new() }
        };
        let key = |k: &Key| KeyView {
            code: k.code,
            kind: k.kind,
            span: k.span,
            label: self.function_key(k.code).map_or_else(|| k.labels[level].clone(), |n| format!("F{}", n + 1)),
            third: third(k),
            latch: match k.kind {
                Kind::Mod(m) => self.latch(m),
                Kind::Caps if self.caps => Latch::Kept,
                Kind::Fn if self.function => Latch::Kept,
                _ => Latch::Off,
            },
            down: self.finger == Some(k.code) || self.dead == Some(k.code),
        };
        OskView {
            output: self.output.clone(),
            palette,
            swirl,
            phase,
            size,
            open: self.open,
            at: self.at(size, now),
            stuck: self.stuck.value(now),
            base,
            held: self.grab.is_some(),
            over: self.over,
            rows: self.board.rows.iter().map(|row| row.iter().map(key).collect()).collect(),
        }
    }
}

impl State {
    /// The keys are known: up it comes on this monitor, or goes on with them.
    pub fn open_osk(&mut self, output: &str, board: Board) {
        if !self.visible || !self.monitors.contains_key(output) {
            return;
        }
        let (now, pace) = (self.now, self.config.motion.pace());
        match self.osk.as_mut().filter(|k| k.output == output) {
            Some(osk) => osk.again(board, now, pace),
            None => self.osk = Some(Osk::new(output.into(), board, now, pace)),
        }
    }

    pub fn osk_open(&self) -> bool {
        self.osk.as_ref().is_some_and(|k| k.open)
    }

    /// What the compositor must hear, in this order.
    pub fn osk_hand(&mut self, hand: Hand) -> Vec<Stroke> {
        let (now, pace) = (self.now, self.config.motion.pace());
        let Some(osk) = &mut self.osk else { return Vec::new() };
        let strokes = osk.hand(hand, now, pace);
        if let Some(monitor) = self.monitors.get(&osk.output) {
            osk.keep_on(monitor.size);
        }
        strokes
    }
}

/// The keyboard for a widget.
#[derive(Clone, PartialEq, Debug)]
pub struct OskView {
    pub output: String,
    pub palette: Palette,
    pub swirl: SwirlMode,
    pub phase: f32,
    /// Of the output.
    pub size: (u32, u32),
    pub open: bool,
    /// Its upper left corner on the output.
    pub at: (f32, f32),
    /// 1 on the bar, 0 free.
    pub stuck: f32,
    /// How far above the edge of the screen the bar's own edge is: it is cut
    /// there. 0 without a bar.
    pub base: f32,
    /// The hand drags it.
    pub held: bool,
    /// The key under the mouse.
    pub over: Option<u16>,
    pub rows: Vec<Vec<KeyView>>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct KeyView {
    /// What [`Hand::Down`] takes.
    pub code: u16,
    pub kind: Kind,
    /// See [`Key::span`].
    pub span: u8,
    /// What it types with the modifiers that are on, or its name. Empty for
    /// a key that then types nothing.
    pub label: String,
    /// What it types with alt gr, small in its corner.
    pub third: String,
    /// For a modifier, fn and caps lock.
    pub latch: Latch,
    /// Under the finger, or an accent that waits for its letter.
    pub down: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::ClockTime;
    use crate::config::Config;

    const E: u16 = 18;
    const A: u16 = 30;
    const TWO: u16 = 3;
    const HAT: u16 = 13;
    const CTRL: u16 = 29;
    const SHIFT: u16 = 42;
    const RIGHT_SHIFT: u16 = 54;
    const ALT_GR: u16 = 100;
    const CAPS: u16 = 58;
    const FN: u16 = 464;
    const SCREEN: (u32, u32) = (1920, 1080);
    /// On the bar in the middle, as in the design's geometry.
    const HOME: (f32, f32) = (310.0, 766.0);

    /// Swiss French, as in the design.
    fn osk() -> Osk {
        let rules = Rules { layout: "ch".into(), variant: "fr".into(), ..Default::default() };
        Osk::new("H1".into(), Board::of(&rules).unwrap(), at(0), Pace::DESIGN)
    }

    /// `+30 -30`.
    fn said(strokes: Vec<Stroke>) -> String {
        strokes.iter().map(|s| format!("{}{}", if s.down { '+' } else { '-' }, s.code)).collect::<Vec<_>>().join(" ")
    }

    fn at(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    fn view(o: &Osk, now: u64) -> OskView {
        o.view(crate::theme::DAY.clone(), SwirlMode::Still, 0.0, SCREEN, size::BAR_HEIGHT, at(now))
    }

    fn key(o: &Osk, code: u16) -> KeyView {
        view(o, 200).rows.into_iter().flatten().find(|k| k.code == code).unwrap()
    }

    fn label(o: &Osk, code: u16) -> String {
        key(o, code).label
    }

    fn down(o: &mut Osk, code: u16) -> String {
        said(o.hand(Hand::Down(code), at(200), Pace::DESIGN))
    }

    fn up(o: &mut Osk) -> String {
        said(o.hand(Hand::Up, at(200), Pace::DESIGN))
    }

    fn tap(o: &mut Osk, code: u16) -> String {
        [down(o, code), up(o)].join(" ")
    }

    #[test]
    fn a_key_goes_down_with_the_finger_and_up_with_it() {
        let mut o = osk();
        assert_eq!(down(&mut o, A), "+30");
        assert!(key(&o, A).down);
        assert_eq!(up(&mut o), "-30", "held in between: the window repeats it");
        assert_eq!(up(&mut o), "", "nothing was down");
        assert_eq!(down(&mut o, 999), "", "no such key");
    }

    #[test]
    fn a_modifier_waits_for_one_key_and_wraps_it() {
        let mut o = osk();
        assert_eq!(down(&mut o, SHIFT), "", "the compositor hears nothing yet");
        assert!(key(&o, SHIFT).down && !key(&o, RIGHT_SHIFT).down);
        up(&mut o);
        assert!(!key(&o, SHIFT).down);
        assert_eq!((label(&o, A), o.latch(Mod::Shift)), ("A".into(), Latch::Next));
        assert_eq!(key(&o, RIGHT_SHIFT).latch, Latch::Next, "both of them show it");
        tap(&mut o, CTRL);
        assert_eq!(down(&mut o, A), "+42 +29 +30");
        assert_eq!(up(&mut o), "-30 -29 -42");
        assert_eq!((label(&o, A), o.latch(Mod::Ctrl)), ("a".into(), Latch::Off));
    }

    #[test]
    fn a_second_tap_locks_it_and_a_third_lets_go() {
        let mut o = osk();
        tap(&mut o, SHIFT);
        tap(&mut o, RIGHT_SHIFT);
        for _ in 0..2 {
            assert_eq!(tap(&mut o, A), "+42 +30 -30 -42");
            assert_eq!(o.latch(Mod::Shift), Latch::Kept);
        }
        tap(&mut o, SHIFT);
        assert_eq!(o.latch(Mod::Shift), Latch::Off);
    }

    #[test]
    fn caps_is_a_key_for_the_compositor_and_a_light_here() {
        let mut o = osk();
        assert_eq!(tap(&mut o, CAPS), "+58 -58");
        assert_eq!((label(&o, A), label(&o, TWO), key(&o, CAPS).latch), ("A".into(), "2".into(), Latch::Kept));
        tap(&mut o, CAPS);
        assert_eq!((label(&o, A), key(&o, CAPS).latch), ("a".into(), Latch::Off));
    }

    #[test]
    fn a_second_finger_ends_the_first_key() {
        let mut o = osk();
        tap(&mut o, CTRL);
        down(&mut o, A);
        assert_eq!(down(&mut o, 31), "-30 -29 +31");
    }

    #[test]
    fn the_third_sign_stands_in_the_corner_until_alt_gr_makes_it_the_first() {
        let mut o = osk();
        assert_eq!((label(&o, TWO), key(&o, TWO).third), ("2".into(), "@".into()));
        tap(&mut o, SHIFT);
        assert_eq!((label(&o, TWO), key(&o, TWO).third), ("\"".into(), "@".into()));
        tap(&mut o, ALT_GR);
        tap(&mut o, SHIFT);
        tap(&mut o, SHIFT);
        assert_eq!((label(&o, TWO), key(&o, TWO).third), ("@".into(), "".into()));
        let us = Osk::new("H1".into(), Board::of(&Rules { layout: "us".into(), ..Default::default() }).unwrap(), at(0), Pace::DESIGN);
        assert_eq!(key(&us, TWO).third, "", "no alt gr, no third sign");
    }

    #[test]
    fn fn_makes_the_first_twelve_keys_f1_to_f12_and_stays() {
        let mut o = osk();
        assert_eq!(tap(&mut o, FN), " ");
        assert_eq!((label(&o, 41), label(&o, 12), key(&o, FN).latch), ("F1".into(), "F12".into(), Latch::Kept));
        assert_eq!((label(&o, HAT), key(&o, TWO).third), ("^".into(), "".into()));
        tap(&mut o, SHIFT);
        assert_eq!(tap(&mut o, 12), "+42 +88 -88 -42");
        assert_eq!(tap(&mut o, 41), "+59 -59");
        assert_eq!(tap(&mut o, A), "+30 -30");
        tap(&mut o, FN);
        assert_eq!((label(&o, 41), key(&o, FN).latch), ("§".into(), Latch::Off));
    }

    #[test]
    fn an_accent_stays_lit_until_its_letter_came() {
        let mut o = osk();
        assert_eq!(tap(&mut o, HAT), "+13 -13", "the program puts them together");
        assert!(key(&o, HAT).down);
        tap(&mut o, SHIFT);
        assert!(key(&o, HAT).down, "a modifier is not its letter");
        tap(&mut o, E);
        assert!(!key(&o, HAT).down);
        // Twice is the accent alone.
        tap(&mut o, HAT);
        tap(&mut o, HAT);
        assert!(!key(&o, HAT).down);
        // With ctrl it is a shortcut, and nothing waits.
        tap(&mut o, CTRL);
        tap(&mut o, HAT);
        assert!(!key(&o, HAT).down);
        // Only with alt gr is this one an accent.
        tap(&mut o, ALT_GR);
        tap(&mut o, 12);
        assert!(key(&o, 12).down);
    }

    #[test]
    fn a_key_without_a_sign_types_nothing() {
        let mut o = osk();
        tap(&mut o, ALT_GR);
        let empty = view(&o, 200).rows.into_iter().flatten().find(|k| k.kind == Kind::Text && k.label.is_empty());
        let Some(empty) = empty else { panic!("every key of this layout has a third sign") };
        assert_eq!(tap(&mut o, empty.code), " ");
        assert_eq!(o.latch(Mod::AltGr), Latch::Next, "alt gr still waits");
    }

    #[test]
    fn hide_lets_go_of_everything_and_a_keyboard_that_leaves_is_deaf() {
        let mut o = osk();
        down(&mut o, A);
        o.hand(Hand::Over(Some(A)), at(200), Pace::DESIGN);
        assert_eq!(said(o.hand(Hand::Down(board::HIDE), at(200), Pace::DESIGN)), "-30");
        assert_eq!((o.open, view(&o, 200).over), (false, None));
        assert_eq!(down(&mut o, A), "");
    }

    #[test]
    fn it_turns_around_from_where_it_is() {
        let mut o = osk();
        assert_eq!(view(&o, 0).at, (310.0, 1080.0), "behind the bar");
        let half = view(&o, 30).at;
        assert!(half.1 > HOME.1 && half.1 < 1080.0);
        o.hand(Hand::Close, at(30), Pace::DESIGN);
        assert_eq!(view(&o, 30).at, half);
        assert!(!o.gone(at(99)) && o.gone(at(100)), "70 ms down");
        let part = view(&o, 60).at;
        o.again(o.board.clone(), at(60), Pace::DESIGN);
        assert_eq!((view(&o, 60).at, o.open), (part, true));
        assert!(o.running(at(169)) && !o.running(at(170)), "110 ms up");
        assert_eq!(view(&o, 170).at, HOME);
    }

    /// Dragged by the frame from its corner, at rest again.
    fn drag(s: &mut State, by: (f32, f32)) -> OskView {
        let (x, y) = s.view_model().osk.unwrap().at;
        s.osk_hand(Hand::Grab(x, y));
        s.osk_hand(Hand::Drag(x + by.0, y + by.1));
        s.osk_hand(Hand::Up);
        s.advance(s.now + at(200));
        s.view_model().osk.unwrap().as_ref().clone()
    }

    fn opened() -> State {
        let mut s = state();
        s.open_osk("H1", osk().board);
        s.advance(at(6000));
        s
    }

    #[test]
    fn it_comes_off_the_bar_and_sticks_to_nothing_else() {
        let mut s = opened();
        let v = drag(&mut s, (100.0, -30.0));
        assert_eq!((v.at, v.stuck), ((410.0, 766.0), 1.0), "along the bar");
        let v = drag(&mut s, (-90.0, -300.0));
        assert_eq!((v.at, v.stuck, v.held), ((320.0, 466.0), 0.0, false));
        let v = drag(&mut s, (-317.0, -463.0));
        assert_eq!((v.at, v.stuck), ((3.0, 3.0), 0.0), "in a corner");
        let v = drag(&mut s, (200.0, 745.0));
        assert_eq!((v.at, v.stuck), ((203.0, 766.0), 1.0), "dropped near the bar, where it is");
        let v = drag(&mut s, (0.0, 200.0));
        assert_eq!((v.at, v.stuck), ((203.0, 766.0), 1.0), "never under the bar");
        // The way it went below does not count.
        assert_eq!(drag(&mut s, (0.0, -50.0)).at, (203.0, 716.0));
    }

    #[test]
    fn it_follows_the_hand_and_the_change_starts_from_what_is_on_screen() {
        let mut s = opened();
        let look = |s: &State| s.view_model().osk.map(|v| (v.at, v.stuck)).unwrap();
        s.osk_hand(Hand::Grab(500.0, 780.0));
        assert!(s.view_model().osk.unwrap().held);
        s.osk_hand(Hand::Drag(510.0, 740.0));
        assert_eq!(look(&s), ((320.0, 766.0), 1.0));
        s.osk_hand(Hand::Drag(510.0, 739.0));
        assert_eq!(look(&s), ((320.0, 766.0), 1.0), "it does not jump off");
        assert!(s.view_model().motion);
        s.advance(s.now + at(35));
        let ((_, y), stuck) = look(&s);
        assert!(y > 725.0 && y < 766.0 && (stuck - 0.5).abs() < 0.01);
        s.osk_hand(Hand::Drag(510.0, 760.0));
        assert_eq!(look(&s).1, stuck);
        s.advance(s.now + at(110));
        assert_eq!((look(&s), s.view_model().motion), (((320.0, 766.0), 1.0), false));
        s.osk_hand(Hand::Drag(600.0, 580.0));
        s.advance(s.now + at(70));
        assert_eq!(look(&s).0, (410.0, 566.0));
        s.osk_hand(Hand::Drag(601.0, 579.0));
        assert_eq!(look(&s).0, (411.0, 565.0), "free, it is where the hand is");
    }

    #[test]
    fn a_part_to_take_it_by_stays_on_its_monitor() {
        let mut s = opened();
        assert_eq!(drag(&mut s, (9000.0, -9000.0)).at, (1920.0 - 132.0, 132.0 - 282.0));
        assert_eq!(drag(&mut s, (-10.0, 10.0)).at, (1778.0, -140.0), "the way beyond does not count");
        assert_eq!(drag(&mut s, (-9000.0, 0.0)).at.0, 132.0 - 1300.0);
    }

    #[test]
    fn a_drag_types_nothing_and_a_key_does_not_drag() {
        let mut o = osk();
        down(&mut o, A);
        assert_eq!(said(o.hand(Hand::Grab(320.0, 780.0), at(200), Pace::DESIGN)), "-30");
        assert_eq!(said(o.hand(Hand::Drag(420.0, 280.0), at(200), Pace::DESIGN)), "");
        assert_eq!(up(&mut o), "");
        assert!(!key(&o, A).down);
        // The second finger is on a key, and what moves then is that one.
        o.hand(Hand::Grab(320.0, 280.0), at(300), Pace::DESIGN);
        assert_eq!(down(&mut o, A), "+30");
        let before = view(&o, 400).at;
        o.hand(Hand::Drag(900.0, 600.0), at(400), Pace::DESIGN);
        assert_eq!(view(&o, 400).at, before);
    }

    #[test]
    fn it_opens_in_the_middle_of_the_bar_and_another_layout_leaves_it_where_it_is() {
        let mut s = opened();
        let free = drag(&mut s, (200.0, -400.0)).at;
        s.open_osk("H1", osk().board);
        assert_eq!(s.view_model().osk.unwrap().at, free);
        s.osk_hand(Hand::Close);
        s.advance(s.now + at(35));
        let half = s.view_model().osk.unwrap().at;
        assert!(half.0 == free.0 && half.1 > free.1);
        s.open_osk("H1", osk().board);
        assert_eq!(s.view_model().osk.unwrap().at, half);
        s.advance(s.now + at(110));
        assert_eq!(s.view_model().osk.unwrap().at, HOME);
        drag(&mut s, (200.0, -400.0));
        s.osk_hand(Hand::Close);
        s.advance(s.now + at(70));
        assert!(s.osk.is_none());
        s.open_osk("H1", osk().board);
        s.advance(s.now + at(110));
        assert_eq!(s.view_model().osk.unwrap().at, HOME);
    }

    fn state() -> State {
        let mut s = State::new(Config::default(), ClockTime::default(), chrono::NaiveDate::default());
        s.monitor_added("H1", (1920, 1080));
        s.toggle();
        s.toggle();
        s.advance(at(5000));
        s
    }

    #[test]
    fn it_is_seen_until_it_has_left_and_moves_only_on_its_way() {
        let mut s = state();
        s.open_osk("nowhere", osk().board);
        assert!(!s.osk_open());
        s.open_osk("H1", osk().board);
        assert!(s.osk_open() && s.view_model().motion);
        s.advance(at(5110));
        let vm = s.view_model();
        assert_eq!((vm.osk.unwrap().at, vm.motion), (HOME, false));
        s.osk_hand(Hand::Close);
        assert!(!s.osk_open() && s.view_model().osk.is_some());
        s.advance(at(5180));
        assert!(s.osk.is_none() && s.view_model().osk.is_none());
    }

    #[test]
    fn a_hidden_shell_has_no_keyboard() {
        let mut s = state();
        s.open_osk("H1", osk().board);
        s.toggle();
        assert!(s.osk.is_none());
        s.open_osk("H1", osk().board);
        assert!(s.osk.is_none());
    }

    #[test]
    fn a_bar_that_hides_is_there_as_long_as_the_keyboard_that_rises_from_it() {
        let mut s = state();
        s.config.bar.autohide = true;
        let bar = |s: &mut State, ms| {
            s.advance(at(ms));
            s.settle_bars();
            s.view_model().bars.contains_key("H1")
        };
        for ms in [5000, 6000] {
            bar(&mut s, ms);
        }
        assert!(!bar(&mut s, 6100));
        s.open_osk("H1", osk().board);
        assert!(bar(&mut s, 6101) && bar(&mut s, 9000));
        s.osk_hand(Hand::Close);
        for ms in [9001, 10000] {
            bar(&mut s, ms);
        }
        assert!(!bar(&mut s, 10100));
    }

    #[test]
    fn a_bar_that_hides_goes_when_the_keyboard_is_free_and_comes_back_with_it() {
        let mut s = opened();
        s.config.bar.autohide = true;
        let bar = |s: &mut State, later| {
            s.advance(s.now + at(later));
            s.settle_bars();
            let vm = s.view_model();
            (vm.bars.contains_key("H1"), vm.osk.unwrap().base)
        };
        bar(&mut s, 0);
        assert_eq!(bar(&mut s, 5000), (true, size::BAR_HEIGHT));
        drag(&mut s, (0.0, -300.0));
        for later in [0, 350] {
            bar(&mut s, later);
        }
        assert_eq!(bar(&mut s, 60), (false, 0.0));
        drag(&mut s, (0.0, 290.0));
        assert_eq!(bar(&mut s, 0), (true, 0.0), "it rises under it");
        assert_eq!(bar(&mut s, 2000), (true, size::BAR_HEIGHT));
    }
}

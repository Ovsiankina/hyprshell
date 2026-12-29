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
use crate::state::State;
use crate::theme::Palette;
use std::time::Duration;

/// The room it keeps above the bar.
pub const HEIGHT: u32 = 282;
/// Up and down, ms.
const RISE: u64 = 110;
const SINK: u64 = 70;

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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hand {
    /// A finger or a button on the key with this [`Key::code`].
    Down(u16),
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
        Self { output, open: true, away, board, mods: Default::default(), caps: false, function: false, dead: None, held: None, finger: None, over: None }
    }

    /// Back up from wherever it is, with the keys as they are now.
    pub fn again(&mut self, board: Board, now: Duration, pace: Pace) {
        let away = self.away;
        *self = Self::new(self.output.clone(), board, now, pace);
        self.away = away;
        self.away.retarget(0.0, now, 0, pace.control(RISE), FAST);
    }

    pub fn rules(&self) -> &Rules {
        &self.board.rules
    }

    pub fn gone(&self, now: Duration) -> bool {
        !self.open && !self.away.running(now)
    }

    pub fn running(&self, now: Duration) -> bool {
        self.away.running(now)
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
            Hand::Up => {
                self.finger = None;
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
        (self.over, self.finger) = (None, None);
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
        self.finger = Some(key);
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

    pub fn view(&self, palette: Palette, swirl: SwirlMode, phase: f32, size: (u32, u32), now: Duration) -> OskView {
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
            away: self.away.value(now),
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
        self.osk.as_mut().map(|k| k.hand(hand, now, pace)).unwrap_or_default()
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
    /// 1 behind the bar, 0 home.
    pub away: f32,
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
        o.view(crate::theme::DAY.clone(), SwirlMode::Still, 0.0, (1920, 1080), at(now))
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
        assert_eq!(view(&o, 0).away, 1.0);
        let half = view(&o, 30).away;
        assert!(half > 0.0 && half < 1.0);
        o.hand(Hand::Close, at(30), Pace::DESIGN);
        assert_eq!(view(&o, 30).away, half);
        assert!(!o.gone(at(99)) && o.gone(at(100)), "70 ms down");
        let part = view(&o, 60).away;
        o.again(o.board.clone(), at(60), Pace::DESIGN);
        assert_eq!((view(&o, 60).away, o.open), (part, true));
        assert!(o.running(at(169)) && !o.running(at(170)), "110 ms up");
        assert_eq!(view(&o, 170).away, 0.0);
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
        assert_eq!((vm.osk.unwrap().away, vm.motion), (0.0, false));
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
}

//! The on-screen keyboard without its keys on a screen: which keys there are
//! and what each types ([`board`]), what a finger on one does (here), and how
//! that reaches the focused window ([`door`]).
//!
//! Nothing draws it yet: [`shown`] says no, and then `hyprshellctl keyboard`
//! opens nothing. To wire the design: a widget draws `ViewModel::osk`, sends
//! a [`Hand`] as `Message::Osk` when a key goes down and when it goes up, and
//! `shown` becomes `true`. Its surface must never take the keyboard: what is
//! typed goes to the window that has it.
//!
//! A modifier is not held down for the compositor while it waits for its key:
//! it goes down just before the key and up just after. With Super held, the
//! next touch would be Hyprland's `SUPER + mouse` and never reach the key.

pub mod board;
pub mod door;

pub use board::{Board, Key, Kind, Mod};
pub use door::Door;

use std::time::Duration;

/// Something draws [`OskView`].
pub fn shown() -> bool {
    false
}

/// A second touch of a modifier within this keeps it on, as in Quickshell.
const TWICE: Duration = Duration::from_millis(300);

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
    /// Keep room for the keyboard, or lie over the windows.
    Pin,
    Close,
}

/// One key for the compositor, by its Linux input code.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stroke {
    pub code: u16,
    pub down: bool,
}

/// The keyboard while it is open.
#[derive(Clone, PartialEq, Debug)]
pub struct Osk {
    pub output: String,
    board: Board,
    pinned: bool,
    mods: [Latch; Mod::ALL.len()],
    /// The last touch of a modifier that began to wait.
    touched: Option<(Mod, Duration)>,
    caps: bool,
    /// The key under the finger and the modifiers that went down for it.
    held: Option<(u16, Vec<u16>)>,
}

impl Osk {
    pub fn new(output: String, board: Board) -> Self {
        Self { output, board, pinned: false, mods: Default::default(), touched: None, caps: false, held: None }
    }

    pub fn latch(&self, m: Mod) -> Latch {
        self.mods[m as usize]
    }

    /// What the compositor must hear, in this order.
    pub fn hand(&mut self, hand: Hand, now: Duration) -> Vec<Stroke> {
        match hand {
            Hand::Down(code) => self.down(code, now),
            Hand::Up => self.up(),
            Hand::Pin => {
                self.pinned = !self.pinned;
                Vec::new()
            }
            // The caller drops this and the door, which lets go of the rest.
            Hand::Close => Vec::new(),
        }
    }

    fn down(&mut self, code: u16, now: Duration) -> Vec<Stroke> {
        let Some(kind) = self.board.key(code).map(|k| k.kind) else { return Vec::new() };
        if let Kind::Mod(m) = kind {
            self.touch(m, now);
            return Vec::new();
        }
        // A second finger: the first key is over.
        let mut strokes = self.up();
        if kind == Kind::Caps {
            self.caps = !self.caps;
        }
        let mods: Vec<u16> =
            Mod::ALL.into_iter().filter(|m| self.latch(*m) != Latch::Off).filter_map(|m| self.board.code(m)).collect();
        strokes.extend(mods.iter().chain([&code]).map(|&code| Stroke { code, down: true }));
        self.held = Some((code, mods));
        strokes
    }

    fn up(&mut self) -> Vec<Stroke> {
        let Some((code, mods)) = self.held.take() else { return Vec::new() };
        for latch in self.mods.iter_mut().filter(|l| **l == Latch::Next) {
            *latch = Latch::Off;
        }
        self.touched = None;
        [code].into_iter().chain(mods.into_iter().rev()).map(|code| Stroke { code, down: false }).collect()
    }

    fn touch(&mut self, m: Mod, now: Duration) {
        let twice = self.touched.take().is_some_and(|(last, at)| last == m && now.saturating_sub(at) <= TWICE);
        let latch = &mut self.mods[m as usize];
        *latch = match latch {
            Latch::Off => {
                self.touched = Some((m, now));
                Latch::Next
            }
            Latch::Next if twice => Latch::Kept,
            _ => Latch::Off,
        };
    }

    pub fn view(&self) -> OskView {
        let on = |m| self.latch(m) != Latch::Off;
        let level = board::level(on(Mod::Shift), on(Mod::AltGr), self.caps);
        let key = |k: &Key| KeyView {
            code: k.code,
            kind: k.kind,
            label: k.labels[level].clone(),
            latch: match k.kind {
                Kind::Mod(m) => self.latch(m),
                Kind::Caps if self.caps => Latch::Kept,
                _ => Latch::Off,
            },
            down: self.held.as_ref().is_some_and(|(code, _)| *code == k.code),
        };
        OskView {
            output: self.output.clone(),
            pinned: self.pinned,
            rows: self.board.rows.iter().map(|row| row.iter().map(key).collect()).collect(),
        }
    }
}

/// The keyboard for a widget.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OskView {
    pub output: String,
    /// Its surface keeps room for itself: the windows end above it.
    pub pinned: bool,
    pub rows: Vec<Vec<KeyView>>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct KeyView {
    /// What [`Hand::Down`] takes.
    pub code: u16,
    pub kind: Kind,
    /// What it types with the modifiers that are on, or its name. Empty for
    /// a key that then types nothing.
    pub label: String,
    /// For a modifier and caps lock.
    pub latch: Latch,
    /// Under the finger.
    pub down: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: u16 = 30;
    const CTRL: u16 = 29;
    const SHIFT: u16 = 42;
    const CAPS: u16 = 58;

    fn osk() -> Osk {
        let key = |code, kind, small: &str, big: &str| Key {
            code,
            kind,
            labels: std::array::from_fn(|i| if (i & 1 != 0) != (i & 4 != 0) { big } else { small }.to_string()),
        };
        let row = vec![
            key(CTRL, Kind::Mod(Mod::Ctrl), "ctrl", "ctrl"),
            key(SHIFT, Kind::Mod(Mod::Shift), "shift", "shift"),
            key(CAPS, Kind::Caps, "caps", "caps"),
            key(A, Kind::Text, "a", "A"),
            key(31, Kind::Text, "s", "S"),
        ];
        Osk::new("H1".into(), Board { keymap: String::new(), rows: vec![row] })
    }

    /// `+30 -30`.
    fn said(strokes: Vec<Stroke>) -> String {
        strokes.iter().map(|s| format!("{}{}", if s.down { '+' } else { '-' }, s.code)).collect::<Vec<_>>().join(" ")
    }

    fn at(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    fn label(o: &Osk) -> String {
        o.view().rows[0][3].label.clone()
    }

    #[test]
    fn a_key_goes_down_with_the_finger_and_up_with_it() {
        let mut o = osk();
        assert_eq!(said(o.hand(Hand::Down(A), at(0))), "+30");
        assert!(o.view().rows[0][3].down);
        assert_eq!(said(o.hand(Hand::Up, at(900))), "-30", "held in between: the window repeats it");
        assert_eq!(said(o.hand(Hand::Up, at(901))), "", "nothing was down");
        assert_eq!(said(o.hand(Hand::Down(999), at(902))), "", "no such key");
    }

    #[test]
    fn a_modifier_waits_for_one_key_and_wraps_it() {
        let mut o = osk();
        assert_eq!(said(o.hand(Hand::Down(SHIFT), at(0))), "", "the compositor hears nothing yet");
        assert_eq!(said(o.hand(Hand::Up, at(50))), "");
        assert_eq!((label(&o), o.latch(Mod::Shift)), ("A".into(), Latch::Next));
        o.hand(Hand::Down(CTRL), at(400));
        assert_eq!(said(o.hand(Hand::Down(A), at(1000))), "+42 +29 +30");
        assert_eq!(said(o.hand(Hand::Up, at(1050))), "-30 -29 -42");
        assert_eq!((label(&o), o.latch(Mod::Ctrl)), ("a".into(), Latch::Off));
    }

    #[test]
    fn two_quick_touches_keep_it_and_a_third_lets_go() {
        let mut o = osk();
        o.hand(Hand::Down(SHIFT), at(0));
        o.hand(Hand::Down(SHIFT), at(300));
        for _ in 0..2 {
            assert_eq!(said(o.hand(Hand::Down(A), at(500))), "+42 +30");
            o.hand(Hand::Up, at(510));
            assert_eq!(o.latch(Mod::Shift), Latch::Kept);
        }
        o.hand(Hand::Down(SHIFT), at(600));
        assert_eq!(o.latch(Mod::Shift), Latch::Off);
    }

    #[test]
    fn a_slow_second_touch_takes_it_back() {
        let mut o = osk();
        o.hand(Hand::Down(SHIFT), at(0));
        o.hand(Hand::Down(SHIFT), at(301));
        assert_eq!(o.latch(Mod::Shift), Latch::Off);
        // Two different ones are not twice the same.
        o.hand(Hand::Down(SHIFT), at(1000));
        o.hand(Hand::Down(CTRL), at(1010));
        o.hand(Hand::Down(SHIFT), at(1020));
        assert_eq!((o.latch(Mod::Shift), o.latch(Mod::Ctrl)), (Latch::Off, Latch::Next));
    }

    #[test]
    fn caps_is_a_key_for_the_compositor_and_a_light_here() {
        let mut o = osk();
        assert_eq!(said(o.hand(Hand::Down(CAPS), at(0))), "+58");
        assert_eq!(said(o.hand(Hand::Up, at(10))), "-58");
        assert_eq!((label(&o), o.view().rows[0][2].latch), ("A".into(), Latch::Kept));
    }

    #[test]
    fn a_second_finger_ends_the_first_key() {
        let mut o = osk();
        o.hand(Hand::Down(CTRL), at(0));
        o.hand(Hand::Down(A), at(500));
        assert_eq!(said(o.hand(Hand::Down(31), at(510))), "-30 -29 +31");
    }

    #[test]
    fn a_pin_is_only_a_word_for_the_surface() {
        let mut o = osk();
        assert_eq!(said(o.hand(Hand::Pin, at(0))), "");
        assert!(o.view().pinned);
    }
}

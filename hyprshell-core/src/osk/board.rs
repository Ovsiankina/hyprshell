//! The keys as data, read from the keymap of the keyboard in use. What a key
//! types, which one is a modifier and what `caps:escape` made of caps lock
//! are the keymap's word; only the places of the keys are written here.

use crate::layout::Rules;
use xkbcommon::xkb::{self, Keysym, keysyms};

/// Linux input codes, row by row, as on the machine's own keyboard. The key
/// next to the left shift (`EXTRA`) is there when it types what no other does.
const ROWS: [&[u16]; 6] = [
    &[1, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 87, 88, 99, 111],
    &[41, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14],
    &[15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 43],
    &[58, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 28],
    &[42, EXTRA, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54],
    &[29, 125, 56, 57, 100, 127, 97, 105, 103, 108, 106],
];
const EXTRA: u16 = 86;
/// An xkb keycode is the Linux one plus this.
const XKB: u32 = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mod {
    Shift,
    AltGr,
    Ctrl,
    Alt,
    Super,
}

impl Mod {
    pub const ALL: [Self; 5] = [Self::Shift, Self::AltGr, Self::Ctrl, Self::Alt, Self::Super];
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// It types its label.
    Text,
    /// Escape, tab, an arrow: its label is its name.
    Named,
    Mod(Mod),
    Caps,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Key {
    /// The Linux input code, which names the key everywhere.
    pub code: u16,
    pub kind: Kind,
    /// By [`level`].
    pub labels: [String; 8],
}

/// Where a label is in [`Key::labels`].
pub fn level(shift: bool, alt_gr: bool, caps: bool) -> usize {
    usize::from(shift) | usize::from(alt_gr) << 1 | usize::from(caps) << 2
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Board {
    /// The whole keymap as text, for the compositor.
    pub keymap: String,
    pub rows: Vec<Vec<Key>>,
}

impl Board {
    pub fn of(rules: &Rules) -> Result<Board, String> {
        let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let Rules { rules, model, layout, variant, options } = rules;
        let keymap = xkb::Keymap::new_from_names(&context, rules, model, layout, variant, Some(options.clone()), xkb::KEYMAP_COMPILE_NO_FLAGS)
            .ok_or_else(|| format!("no keymap for {layout:?} {variant:?} {options:?}"))?;
        // Every level is what the keymap says with those keys really down.
        let base = xkb::State::new(&keymap);
        let codes = || ROWS.into_iter().flatten().copied();
        let named = |code: u16| base.key_get_one_sym(xkb_code(code));
        let of_mod = |m| codes().find(|c| modifier(named(*c)) == Some(m));
        let caps_code = codes().find(|c| named(*c) == Keysym::Caps_Lock);
        let states: [xkb::State; 8] = std::array::from_fn(|i| {
            let mut state = xkb::State::new(&keymap);
            let down = [(1, of_mod(Mod::Shift)), (2, of_mod(Mod::AltGr)), (4, caps_code)];
            for code in down.into_iter().filter(|(bit, _)| i & bit != 0).filter_map(|(_, code)| code) {
                state.update_key(xkb_code(code), xkb::KeyDirection::Down);
            }
            state
        });
        let key = |code: u16| {
            let sym = named(code);
            let text: [String; 8] = std::array::from_fn(|i| text(states[i].key_get_one_sym(xkb_code(code))));
            let kind = match modifier(sym) {
                Some(m) => Kind::Mod(m),
                None if sym == Keysym::Caps_Lock => Kind::Caps,
                None if text[0].is_empty() => Kind::Named,
                None => Kind::Text,
            };
            Key { code, kind, labels: if kind == Kind::Text { text } else { std::array::from_fn(|_| name(sym)) } }
        };
        let mut rows: Vec<Vec<Key>> = ROWS.iter().map(|row| row.iter().map(|c| key(*c)).collect()).collect();
        let others: Vec<&String> = rows.iter().flatten().filter(|k| k.code != EXTRA).flat_map(|k| &k.labels).collect();
        let needed = rows.iter().flatten().any(|k| k.code == EXTRA && k.labels.iter().any(|l| !others.contains(&l)));
        if !needed {
            rows.iter_mut().for_each(|row| row.retain(|k| k.code != EXTRA));
        }
        Ok(Board { keymap: keymap.get_as_string(xkb::KEYMAP_FORMAT_TEXT_V1), rows })
    }

    pub fn key(&self, code: u16) -> Option<&Key> {
        self.rows.iter().flatten().find(|k| k.code == code)
    }

    /// The key that is this modifier: the left one of two.
    pub fn code(&self, m: Mod) -> Option<u16> {
        self.rows.iter().flatten().find(|k| k.kind == Kind::Mod(m)).map(|k| k.code)
    }
}

pub(super) fn xkb_code(code: u16) -> xkb::Keycode {
    (u32::from(code) + XKB).into()
}

fn modifier(sym: Keysym) -> Option<Mod> {
    Some(match sym {
        Keysym::Shift_L | Keysym::Shift_R => Mod::Shift,
        Keysym::ISO_Level3_Shift | Keysym::Mode_switch => Mod::AltGr,
        Keysym::Control_L | Keysym::Control_R => Mod::Ctrl,
        Keysym::Alt_L | Keysym::Alt_R | Keysym::Meta_L | Keysym::Meta_R => Mod::Alt,
        Keysym::Super_L | Keysym::Super_R => Mod::Super,
        _ => return None,
    })
}

/// What a keysym puts on the screen, a dead one its accent. Empty for one
/// that shows nothing: a space, escape, no symbol at all.
fn text(sym: Keysym) -> String {
    let accent = match sym.raw() {
        keysyms::KEY_dead_grave => "`",
        keysyms::KEY_dead_acute => "´",
        keysyms::KEY_dead_circumflex => "^",
        keysyms::KEY_dead_tilde => "~",
        keysyms::KEY_dead_macron => "¯",
        keysyms::KEY_dead_breve => "˘",
        keysyms::KEY_dead_abovedot => "˙",
        keysyms::KEY_dead_diaeresis => "¨",
        keysyms::KEY_dead_abovering => "˚",
        keysyms::KEY_dead_doubleacute => "˝",
        keysyms::KEY_dead_caron => "ˇ",
        keysyms::KEY_dead_cedilla => "¸",
        keysyms::KEY_dead_ogonek => "˛",
        keysyms::KEY_dead_invertedbreve => "\u{311}",
        keysyms::KEY_dead_greek => "µ",
        keysyms::KEY_dead_currency => "¤",
        keysyms::KEY_dead_stroke => "/",
        _ => "",
    };
    if !accent.is_empty() {
        return accent.into();
    }
    let typed = xkb::keysym_to_utf8(sym);
    typed.trim_end_matches('\0').chars().filter(|c| !c.is_control() && !c.is_whitespace()).collect()
}

fn name(sym: Keysym) -> String {
    let name = xkb::keysym_get_name(sym);
    let short = match name.as_str() {
        "Escape" => "esc",
        "BackSpace" => "backspace",
        "Return" => "enter",
        "Delete" => "del",
        "Print" => "prtsc",
        "ISO_Level3_Shift" | "Mode_switch" => "altgr",
        "Caps_Lock" => "caps",
        "Control_L" | "Control_R" => "ctrl",
        "NoSymbol" | "VoidSymbol" => "",
        other => other.trim_end_matches("_L").trim_end_matches("_R"),
    };
    short.to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board(layout: &str, options: &str) -> Board {
        Board::of(&Rules { layout: layout.into(), options: options.into(), ..Default::default() }).unwrap()
    }

    /// Plain, shift, altgr, both.
    fn labels(b: &Board, code: u16) -> [&str; 4] {
        let k = b.key(code).unwrap();
        std::array::from_fn(|i| k.labels[i].as_str())
    }

    /// Skipped without the layout, which is a package of its own.
    #[test]
    fn a_key_says_what_it_types_with_every_modifier() {
        let rules = Rules { layout: "us_qwerty-fr".into(), options: "caps:escape".into(), ..Default::default() };
        let Ok(b) = Board::of(&rules) else { return };
        assert_eq!(labels(&b, 18), ["e", "E", "è", "È"]);
        assert_eq!(labels(&b, 7), ["6", "^", "^", "ˇ"], "a dead key shows its accent");
        assert_eq!(labels(&b, 47), ["v", "V", "", ""], "nothing there");
        assert_eq!((b.key(58).unwrap().kind, labels(&b, 58)[0]), (Kind::Named, "esc"), "caps:escape");
        assert_eq!(b.key(100).unwrap().kind, Kind::Mod(Mod::AltGr));
        assert_eq!(labels(&b, EXTRA)[2], "≤", "typed by no other key");
    }

    #[test]
    fn caps_lock_changes_letters_and_not_digits() {
        let b = board("us", "");
        let caps = level(false, false, true);
        assert_eq!((b.key(30).unwrap().labels[caps].as_str(), b.key(2).unwrap().labels[caps].as_str()), ("A", "1"));
        assert_eq!(b.key(30).unwrap().labels[level(true, false, true)], "a");
        assert_eq!(b.key(58).unwrap().kind, Kind::Caps);
        assert_eq!(b.key(100).unwrap().kind, Kind::Mod(Mod::Alt), "no altgr on this one");
    }

    #[test]
    fn german_has_its_letters_and_its_extra_key() {
        let b = board("de", "");
        assert_eq!(labels(&b, 26)[..2], ["ü", "Ü"]);
        assert_eq!(labels(&b, EXTRA)[..3], ["<", ">", "|"]);
        assert_eq!(labels(&b, 13)[0], "´");
        assert!(board("us", "").key(EXTRA).is_none(), "its two signs are elsewhere");
    }

    #[test]
    fn the_other_keys_have_short_names() {
        let b = board("us", "");
        let row = |i: usize| b.rows[i].iter().filter(|k| k.kind != Kind::Text).map(|k| k.labels[0].as_str()).collect::<Vec<_>>();
        assert_eq!(row(0).join(" "), "esc f1 f2 f3 f4 f5 f6 f7 f8 f9 f10 f11 f12 prtsc del");
        assert_eq!(row(5).join(" "), "ctrl super alt space alt menu ctrl left up down right");
        assert_eq!([row(1), row(2), row(3), row(4)].concat(), ["backspace", "tab", "caps", "enter", "shift", "shift"]);
        assert_eq!((b.code(Mod::Shift), b.code(Mod::Ctrl), b.code(Mod::AltGr)), (Some(42), Some(29), None));
    }

    #[test]
    fn a_layout_that_does_not_exist_is_an_error() {
        assert!(Board::of(&Rules { layout: "no-such-layout".into(), ..Default::default() }).is_err());
    }
}

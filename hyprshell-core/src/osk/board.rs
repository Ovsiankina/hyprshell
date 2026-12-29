//! The keys as data, read from the keymap of the keyboard in use. What a key
//! types, which one is a modifier and what `caps:escape` made of caps lock
//! are the keymap's word; only the places of the keys are written here.

use crate::layout::Rules;
use xkbcommon::xkb::{self, Keysym, keysyms};

/// The keys row by row, as the design has them: the Linux input code, and how
/// wide the key is in quarters of a letter's. A row is 60 of them.
const ROWS: [&[(u16, u8)]; 5] = [
    &[(41, 4), (2, 4), (3, 4), (4, 4), (5, 4), (6, 4), (7, 4), (8, 4), (9, 4), (10, 4), (11, 4), (12, 4), (13, 4), (14, 8)],
    &[(15, 6), (16, 4), (17, 4), (18, 4), (19, 4), (20, 4), (21, 4), (22, 4), (23, 4), (24, 4), (25, 4), (26, 4), (27, 4), (111, 6)],
    &[(58, 6), (30, 4), (31, 4), (32, 4), (33, 4), (34, 4), (35, 4), (36, 4), (37, 4), (38, 4), (39, 4), (40, 4), (43, 4), (28, 6)],
    &[(42, 5), (86, 4), (44, 4), (45, 4), (46, 4), (47, 4), (48, 4), (49, 4), (50, 4), (51, 4), (52, 4), (53, 4), (54, 11)],
    &[(29, 6), (FN, 4), (125, 5), (56, 4), (SPACE, 15), (100, 6), (LEFT, 4), (UP, 4), (DOWN, 4), (RIGHT, 4), (HIDE, 4)],
];
pub const SPACE: u16 = 57;
pub const BACKSPACE: u16 = 14;
pub const LEFT: u16 = 105;
pub const UP: u16 = 103;
pub const DOWN: u16 = 108;
pub const RIGHT: u16 = 106;
/// Keys of this keyboard only. The kernel has a code for each (`KEY_FN`,
/// `KEY_ONSCREEN_KEYBOARD`); no window ever gets them.
const FN: u16 = 464;
pub const HIDE: u16 = 632;
/// F1 to F12: what the first twelve keys are with fn.
pub const FUNCTION: [u16; 12] = [59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 87, 88];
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
    Fn,
    Hide,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Key {
    /// The Linux input code, which names the key everywhere.
    pub code: u16,
    pub kind: Kind,
    /// Its width in quarters of a letter's.
    pub span: u8,
    /// By [`level`].
    pub labels: [String; 8],
    /// Where it is an accent that waits for the next letter. By [`level`].
    pub dead: [bool; 8],
}

/// Where a label is in [`Key::labels`].
pub fn level(shift: bool, alt_gr: bool, caps: bool) -> usize {
    usize::from(shift) | usize::from(alt_gr) << 1 | usize::from(caps) << 2
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Board {
    /// What it was made from.
    pub rules: Rules,
    /// The whole keymap as text, for the compositor.
    pub keymap: String,
    pub rows: Vec<Vec<Key>>,
}

impl Board {
    pub fn of(from: &Rules) -> Result<Board, String> {
        let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let Rules { rules, model, layout, variant, options } = from;
        let keymap = xkb::Keymap::new_from_names(&context, rules, model, layout, variant, Some(options.clone()), xkb::KEYMAP_COMPILE_NO_FLAGS)
            .ok_or_else(|| format!("no keymap for {layout:?} {variant:?} {options:?}"))?;
        // Every level is what the keymap says with those keys really down.
        let base = xkb::State::new(&keymap);
        let codes = || ROWS.into_iter().flatten().map(|(code, _)| *code);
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
        // The space bar has the name of the layout: `ch fr`.
        let layout = format!("{layout} {variant}").replace('_', " ").trim().to_lowercase();
        let key = |&(code, span): &(u16, u8)| {
            let sym = named(code);
            let syms: [Keysym; 8] = std::array::from_fn(|i| states[i].key_get_one_sym(xkb_code(code)));
            let text = syms.map(text);
            let kind = match modifier(sym) {
                _ if code == FN => Kind::Fn,
                _ if code == HIDE => Kind::Hide,
                Some(m) => Kind::Mod(m),
                None if sym == Keysym::Caps_Lock => Kind::Caps,
                None if text[0].is_empty() => Kind::Named,
                None => Kind::Text,
            };
            let one = match kind {
                Kind::Fn => "fn".into(),
                Kind::Hide => "hide".into(),
                _ if code == SPACE && !layout.is_empty() => layout.clone(),
                _ => name(sym),
            };
            let labels = if kind == Kind::Text { text } else { std::array::from_fn(|_| one.clone()) };
            Key { code, kind, span, labels, dead: syms.map(|s| !accent(s).is_empty()) }
        };
        let rows = ROWS.iter().map(|row| row.iter().map(key).collect()).collect();
        Ok(Board { rules: from.clone(), keymap: keymap.get_as_string(xkb::KEYMAP_FORMAT_TEXT_V1), rows })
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

/// The accent of a dead key. Empty for any other.
fn accent(sym: Keysym) -> &'static str {
    match sym.raw() {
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
    }
}

/// What a keysym puts on the screen, a dead one its accent. Empty for one
/// that shows nothing: a space, escape, no symbol at all.
fn text(sym: Keysym) -> String {
    if !accent(sym).is_empty() {
        return accent(sym).into();
    }
    let typed = xkb::keysym_to_utf8(sym);
    typed.trim_end_matches('\0').chars().filter(|c| !c.is_control() && !c.is_whitespace()).collect()
}

fn name(sym: Keysym) -> String {
    let name = xkb::keysym_get_name(sym);
    let short = match name.as_str() {
        "Escape" => "esc",
        "BackSpace" => "delete",
        "Return" => "enter",
        "Delete" => "del",
        "ISO_Level3_Shift" | "Mode_switch" => "alt gr",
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
        assert_eq!(b.key(SPACE).unwrap().labels[0], "us qwerty-fr");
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
    fn swiss_french_is_as_in_the_design() {
        let b = Board::of(&Rules { layout: "ch".into(), variant: "fr".into(), ..Default::default() }).unwrap();
        let row = |i: usize| b.rows[i].iter().map(|k| k.labels[0].as_str()).collect::<Vec<_>>().join(" ");
        assert_eq!(row(0), "§ 1 2 3 4 5 6 7 8 9 0 ' ^ delete");
        assert_eq!(row(1), "tab q w e r t z u i o p è ¨ del");
        assert_eq!(row(2), "caps a s d f g h j k l é à $ enter");
        assert_eq!(row(3), "shift < y x c v b n m , . - shift");
        assert_eq!(row(4), "ctrl fn super alt ch fr alt gr left up down right hide");
        assert_eq!(labels(&b, 3)[..3], ["2", "\"", "@"]);
        let dead = |code, shift, alt_gr| b.key(code).unwrap().dead[level(shift, alt_gr, false)];
        assert!(dead(13, false, false) && dead(13, true, false) && dead(12, false, true));
        assert!(!dead(12, false, false) && !dead(18, false, false));
    }

    #[test]
    fn every_row_is_as_wide_as_the_others() {
        for row in board("us", "").rows {
            assert_eq!(row.iter().map(|k| u32::from(k.span)).sum::<u32>(), 60);
        }
    }

    #[test]
    fn german_has_its_letters_and_its_extra_key() {
        let b = board("de", "");
        assert_eq!(labels(&b, 26)[..2], ["ü", "Ü"]);
        assert_eq!(labels(&b, 86)[..3], ["<", ">", "|"]);
        assert_eq!((labels(&b, 13)[0], b.key(13).unwrap().dead[0]), ("´", true));
    }

    #[test]
    fn a_modifier_is_the_left_one_of_two() {
        let b = board("us", "");
        assert_eq!((b.code(Mod::Shift), b.code(Mod::Ctrl), b.code(Mod::AltGr)), (Some(42), Some(29), None));
    }

    #[test]
    fn a_layout_that_does_not_exist_is_an_error() {
        assert!(Board::of(&Rules { layout: "no-such-layout".into(), ..Default::default() }).is_err());
    }
}

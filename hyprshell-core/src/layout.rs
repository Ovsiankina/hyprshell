//! The layout of the main keyboard, for a machine that has more than one.
//! `j/devices` is asked again after every `activelayout` event and after a
//! reload of Hyprland's config.

use serde::Deserialize;

/// Something shows [`Layout`]. Nothing does until it is designed, and until
/// then Hyprland is not asked and its event does not wake the shell.
pub fn shown() -> bool {
    false
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Layout {
    /// The name the keyboard rules give it, `English (US)`.
    pub name: String,
    /// `us`: at most four letters, as in Quickshell.
    pub short: String,
    /// The one in use, and how many there are.
    pub index: usize,
    pub count: usize,
}

/// `hyprctl -j devices`, the parts used.
#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct Devices {
    keyboards: Vec<Keyboard>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Keyboard {
    name: String,
    rules: String,
    model: String,
    options: String,
    /// `us,ch`.
    layout: String,
    /// `,fr`: one for each layout, which may be empty.
    variant: String,
    active_layout_index: usize,
    active_keymap: String,
    main: bool,
}

/// What xkb makes a keymap from: the layout in use, not the others.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Rules {
    pub rules: String,
    pub model: String,
    pub layout: String,
    pub variant: String,
    pub options: String,
}

impl Rules {
    /// Of the main keyboard. A virtual one (`hl-virtual-keyboard…`) becomes
    /// the main one when it types and has the layout of the config, so any
    /// keyboard of the machine is asked before it.
    // shortcut: `input:kb_file` is in no answer of Hyprland's `devices`; read
    // that file here when somebody uses one.
    pub(crate) fn of(devices: &Devices) -> Option<Rules> {
        let real = || devices.keyboards.iter().filter(|k| !k.name.starts_with("hl-virtual-keyboard"));
        let k = real().find(|k| k.main).or_else(|| real().next()).or(devices.keyboards.first())?;
        let nth = |list: &str| list.split(',').nth(k.active_layout_index).unwrap_or_default().trim().to_string();
        Some(Rules { rules: k.rules.clone(), model: k.model.clone(), layout: nth(&k.layout), variant: nth(&k.variant), options: k.options.clone() })
    }
}

impl Layout {
    /// `None` with one layout: there is nothing to tell.
    pub(crate) fn of(devices: &Devices) -> Option<Layout> {
        let k = devices.keyboards.iter().find(|k| k.main)?;
        let codes: Vec<&str> = k.layout.split(',').map(str::trim).collect();
        let code = *codes.get(k.active_layout_index).filter(|_| codes.len() > 1)?;
        // Two of one language are told apart by their variants.
        let twice = codes.iter().filter(|c| **c == code).count() > 1;
        let variant = k.variant.split(',').nth(k.active_layout_index).map(str::trim).filter(|v| twice && !v.is_empty());
        let short = |code: &str| code.split(['-', '_']).next().unwrap_or(code).chars().take(4).collect::<String>().to_lowercase();
        Some(Layout { name: k.active_keymap.clone(), short: short(variant.unwrap_or(code)), index: k.active_layout_index, count: codes.len() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `j/devices` of 0.57.2, trimmed, with the values given.
    fn devices(layout: &str, variant: &str, index: usize, name: &str) -> Devices {
        let other = r#"{"address":"0x1","name":"a-mouse","layout":"de,fr","variant":"","options":"","active_layout_index":1,"active_keymap":"French","main":false}"#;
        let main = format!(r#"{{"address":"0x2","name":"kbd","rules":"","model":"","layout":"{layout}","variant":"{variant}","options":"caps:escape","active_layout_index":{index},"active_keymap":"{name}","capsLock":false,"numLock":true,"main":true}}"#);
        serde_json::from_str(&format!(r#"{{"mice":[],"keyboards":[{other},{main}],"tablets":[]}}"#)).unwrap()
    }

    #[test]
    fn the_main_keyboard_says_which_layout_is_in_use() {
        let l = Layout::of(&devices("us,ch", ",fr", 1, "Swiss (French)")).unwrap();
        assert_eq!((l.name.as_str(), l.short.as_str(), l.index, l.count), ("Swiss (French)", "ch", 1, 2));
    }

    #[test]
    fn the_rules_are_those_of_the_layout_in_use() {
        let r = Rules::of(&devices("us,ch", ",fr", 1, "Swiss (French)")).unwrap();
        assert_eq!((r.layout.as_str(), r.variant.as_str(), r.options.as_str()), ("ch", "fr", "caps:escape"));
        let mut typed = devices("us", "", 0, "English (US)");
        typed.keyboards[1].name = "hl-virtual-keyboard-1".into();
        assert_eq!(Rules::of(&typed).unwrap().layout, "fr", "a virtual keyboard is asked last");
        assert_eq!(Rules::of(&Devices::default()), None);
    }

    #[test]
    fn one_layout_is_none() {
        assert_eq!(Layout::of(&devices("us_qwerty-fr", "", 0, "US keyboard with french symbols - AltGr combination")), None);
        assert_eq!(Layout::of(&Devices::default()), None);
        assert_eq!(Layout::of(&devices("us,ch", "", 7, "x")), None, "an index that is not on the list");
    }

    #[test]
    fn short_names_are_short_and_two_of_one_language_differ() {
        let short = |layout, variant, index| Layout::of(&devices(layout, variant, index, "x")).unwrap().short;
        assert_eq!(short("us_qwerty-fr,ch", "", 0), "us");
        assert_eq!(short("custom,ch", "", 0), "cust");
        assert_eq!([short("us,us", ",intl", 0), short("us,us", ",intl", 1)], ["us", "intl"]);
    }
}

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
    /// `us,ch`.
    layout: String,
    /// `,fr`: one for each layout, which may be empty.
    variant: String,
    active_layout_index: usize,
    active_keymap: String,
    main: bool,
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

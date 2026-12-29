//! The layout of the main keyboard, for a machine that has more than one.
//! `j/devices` is asked again after every `activelayout` event and after a
//! reload of Hyprland's config. The bar bulges when it is another one.

use crate::osd::{Value, What};
use crate::state::State;
use serde::Deserialize;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Layout {
    /// What the level says: `us`, or `ch fr` with a variant.
    pub code: String,
    /// The one in use.
    pub index: usize,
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
        let variant = k.variant.split(',').nth(k.active_layout_index).unwrap_or_default();
        let code = format!("{code} {variant}").replace('_', " ").trim().to_lowercase();
        Some(Layout { code, index: k.active_layout_index })
    }
}

impl State {
    /// What Hyprland answered.
    pub fn layout_came(&mut self, layout: Option<Layout>) {
        let was = std::mem::replace(&mut self.layout, layout.clone());
        if let (Some(was), Some(is)) = (was, layout)
            && was != is
        {
            self.say_here(What::Layout, Value::Words(is.code));
        }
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
        assert_eq!((l.code.as_str(), l.index), ("ch fr", 1));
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
    fn its_name_is_what_the_config_calls_it() {
        let code = |layout, variant, index| Layout::of(&devices(layout, variant, index, "x")).unwrap().code;
        assert_eq!(code("us_qwerty-fr,ch", "", 0), "us qwerty-fr");
        assert_eq!([code("us,us", ",intl", 0), code("us,us", ",intl", 1)], ["us", "us intl"]);
    }

    #[test]
    fn another_layout_is_said_and_the_first_answer_is_not() {
        use crate::osd::{Value, What};
        let mut s = crate::state::State::new(Default::default(), Default::default(), Default::default());
        s.monitor_added("DP-2", (2560, 1440));
        s.hypr_monitors = vec![crate::hypr::Monitor { name: "DP-2".into(), focused: true, ..Default::default() }];
        let of = |index| Layout::of(&devices("ch,us", "fr,", index, "x"));
        s.layout_came(of(0));
        s.layout_came(of(0));
        assert_eq!(s.osd, None);
        s.layout_came(of(1));
        assert_eq!(s.osd.as_ref().map(|o| (o.what, o.value.clone())), Some((What::Layout, Value::Words("us".into()))));
        s.osd = None;
        s.layout_came(None);
        assert_eq!(s.osd, None);
    }

}

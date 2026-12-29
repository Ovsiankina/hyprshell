//! The effects of Hyprland game mode turns off while the shell runs. They are
//! back at every reload of Hyprland's config, so giving them back is a reload,
//! and after any other one the shell takes them away again.

use super::{ConfigProvider, HyprError, request, request_json};
use serde::Deserialize;

const OPTIONS: [(&str, &str); 6] = [
    ("animations:enabled", "false"),
    ("decoration:shadow:enabled", "false"),
    ("decoration:blur:enabled", "false"),
    ("decoration:rounding", "0"),
    ("general:gaps_in", "0"),
    ("general:gaps_out", "0"),
];
/// The same in one call.
const LUA: &str = "eval hl.config({ animations = { enabled = false }, \
    decoration = { shadow = { enabled = false }, blur = { enabled = false }, rounding = 0 }, \
    general = { gaps_in = 0, gaps_out = 0 } })";

/// The reply to `j/getoption`: one of these is there.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Value {
    bool: Option<bool>,
    int: Option<i64>,
    css: Option<String>,
}

impl Value {
    fn is(&self, value: &str) -> bool {
        self.bool.is_some_and(|b| b.to_string() == value)
            || self.int.is_some_and(|i| i.to_string() == value)
            || self.css.as_ref().is_some_and(|c| c.split_whitespace().all(|side| side == value))
    }
}

/// The request that turns the effects off.
fn off(provider: ConfigProvider) -> String {
    match provider {
        ConfigProvider::Lua => LUA.into(),
        ConfigProvider::Legacy => format!("[[BATCH]]{}", OPTIONS.map(|(name, value)| format!("keyword {name} {value}")).join(";")),
    }
}

/// Whether they are off in the Hyprland that runs: this shell may have done
/// it before it was started again. Blocking.
pub fn effects_off() -> Result<bool, HyprError> {
    for (name, value) in OPTIONS {
        if !request_json::<Value>(&format!("j/getoption {name}"))?.is(value) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Turn them off, or give them back. Blocking.
pub fn set_effects_off(yes: bool, provider: ConfigProvider) -> Result<(), HyprError> {
    tell(&if yes { off(provider) } else { "reload".into() })
}

pub(super) fn tell(line: &str) -> Result<(), HyprError> {
    let reply = request(line)?;
    // One `ok` for each request of a batch.
    match reply.split_whitespace().all(|word| word == "ok") {
        true => Ok(()),
        false => Err(HyprError::Refused(reply.trim().into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_languages_turn_off_the_same() {
        let old = off(ConfigProvider::Legacy);
        assert!(old.starts_with("[[BATCH]]keyword animations:enabled false;keyword decoration:shadow:enabled false;"), "{old}");
        for (name, value) in OPTIONS {
            let last = name.rsplit(':').next().unwrap();
            assert!(old.contains(&format!("{name} {value}")) && LUA.contains(&format!("{last} = {value}")), "{name}");
        }
        assert_eq!((LUA.matches('{').count(), LUA.matches("hl.config").count()), (LUA.matches('}').count(), 1));
    }

    #[test]
    fn an_option_is_read_whatever_its_kind() {
        // Replies of 0.57.2.
        let is = |reply: &str, value: &str| serde_json::from_str::<Value>(reply).unwrap().is(value);
        assert!(is(r#"{"option": "general:gaps_in", "css": "0 0 0 0", "set": true }"#, "0"));
        assert!(!is(r#"{"option": "general:gaps_in", "css": "0 5 0 5", "set": true }"#, "0"));
        assert!(is(r#"{"option": "animations:enabled", "bool": false, "set": true }"#, "false"));
        assert!(is(r#"{"option": "decoration:rounding", "int": 0, "set": false }"#, "0"));
        assert!(!is("{}", "0"));
    }
}

//! Game mode and anti-flash: options of Hyprland the shell sets while it runs.
//! They are gone at every reload of Hyprland's config, so turning one off is
//! a reload, and after one the shell sets again what is still on.

use super::{ConfigProvider, HyprError, instance_dir, request, request_json};
use serde::Deserialize;

/// What Quickshell's game mode sets.
const GAME: [(&str, &str); 8] = [
    ("animations:enabled", "false"),
    ("decoration:shadow:enabled", "false"),
    ("decoration:blur:enabled", "false"),
    ("general:gaps_in", "0"),
    ("general:gaps_out", "0"),
    ("general:border_size", "1"),
    ("decoration:rounding", "0"),
    ("general:allow_tearing", "true"),
];
const SHADER: &str = "decoration:screen_shader";
/// The shader looks at the whole screen, so all of it is drawn anew.
const DAMAGE: (&str, &str) = ("debug:damage_tracking", "1");
const FLASH: &str = include_str!("flash.glsl");

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Modes {
    pub game: bool,
    /// The brighter the screen, the darker it is shown.
    pub flash: bool,
}

/// The reply to `j/getoption`: one of these is there.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Value {
    bool: Option<bool>,
    int: Option<i64>,
    str: Option<String>,
    css: Option<String>,
}

impl Value {
    fn is(&self, value: &str) -> bool {
        self.bool.is_some_and(|b| b.to_string() == value)
            || self.int.is_some_and(|i| i.to_string() == value)
            || self.str.as_deref() == Some(value)
            || self.css.as_ref().is_some_and(|c| c.split_whitespace().all(|side| side == value))
    }
}

fn shader() -> Result<String, HyprError> {
    Ok(instance_dir()?.join("hyprshell-flash.glsl").to_string_lossy().into_owned())
}

/// The request that sets these options.
fn set(options: &[(&str, &str)], provider: ConfigProvider) -> String {
    let each = options.iter().map(|(name, value)| match provider {
        ConfigProvider::Legacy => format!("keyword {name} {value}"),
        ConfigProvider::Lua => {
            let value = if value.starts_with('/') { format!("{value:?}") } else { value.to_string() };
            let nested = name.rsplit(':').fold(value, |inner, part| format!("{{ {part} = {inner} }}"));
            format!("hl.config({nested})")
        }
    });
    match provider {
        ConfigProvider::Legacy => format!("[[BATCH]]{}", each.collect::<Vec<_>>().join(";")),
        ConfigProvider::Lua => format!("eval {}", each.collect::<Vec<_>>().join(" ")),
    }
}

impl Modes {
    /// What is set in the Hyprland that runs: another shell, or this one
    /// before it was started again, may have done it. Blocking.
    pub fn read() -> Result<Self, HyprError> {
        let is = |(name, value): (&str, &str)| Ok::<_, HyprError>(request_json::<Value>(&format!("j/getoption {name}"))?.is(value));
        let mut game = true;
        for option in GAME {
            game = game && is(option)?;
        }
        Ok(Self { game, flash: is((SHADER, &shader()?))? })
    }

    pub fn any(self) -> bool {
        self != Self::default()
    }

    /// Make it so, coming from `was`. Blocking.
    pub fn apply(self, was: Self, provider: ConfigProvider) -> Result<(), HyprError> {
        if was.game && !self.game || was.flash && !self.flash {
            request("reload")?;
        }
        let tell = |options: &[(&str, &str)]| {
            let reply = request(&set(options, provider))?;
            // One `ok` for each request of a batch.
            match reply.split_whitespace().all(|word| word == "ok") {
                true => Ok(()),
                false => Err(HyprError::Refused(reply.trim().into())),
            }
        };
        if self.game {
            tell(&GAME)?;
        }
        if self.flash {
            let path = shader()?;
            std::fs::write(&path, FLASH).map_err(|source| HyprError::Io { path: path.clone().into(), source })?;
            tell(&[(SHADER, &path), DAMAGE])?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_are_written_as_the_config_manager_wants_them() {
        let options = [("general:gaps_in", "0"), ("decoration:blur:enabled", "false"), (SHADER, "/run/a.glsl")];
        assert_eq!(
            set(&options, ConfigProvider::Lua),
            "eval hl.config({ general = { gaps_in = 0 } }) hl.config({ decoration = { blur = { enabled = false } } }) \
             hl.config({ decoration = { screen_shader = \"/run/a.glsl\" } })"
        );
        assert_eq!(
            set(&options[..2], ConfigProvider::Legacy),
            "[[BATCH]]keyword general:gaps_in 0;keyword decoration:blur:enabled false"
        );
    }

    #[test]
    fn an_option_is_read_whatever_its_kind() {
        // Replies of 0.57.2.
        let is = |reply: &str, value: &str| serde_json::from_str::<Value>(reply).unwrap().is(value);
        assert!(is(r#"{"option": "general:gaps_in", "css": "0 0 0 0", "set": true }"#, "0"));
        assert!(!is(r#"{"option": "general:gaps_in", "css": "0 5 0 5", "set": true }"#, "0"));
        assert!(is(r#"{"option": "animations:enabled", "bool": false, "set": true }"#, "false"));
        assert!(is(r#"{"option": "general:border_size", "int": 1, "set": false }"#, "1"));
        assert!(!is(r#"{"option": "decoration:screen_shader", "str": "[[EMPTY]]", "set": false }"#, "/run/a.glsl"));
        assert!(!is("{}", "0"));
    }
}

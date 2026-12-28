//! The shell's colors for other programs: a command from the config, `[colors]
//! apply`, which the shell runs when it has written another accent, mode or
//! picture into its file. What it is told is in its environment:
//!
//! - `HYPRSHELL_CHANGED`: `picture`, `accent` or `mode`, the first of them that
//!   is another one than last time
//! - `HYPRSHELL_ACCENT`: `#6F1FD0`, the design's when the user has none
//! - `HYPRSHELL_MODE`: `light` or `dark`
//! - `HYPRSHELL_PICTURE`: the file, or nothing when no picture is the wallpaper
//!
//! `docs/colors.md` has the lines that do what Quickshell did.

use crate::color::Rgba;
use crate::apps::exec;
use crate::config::{Look, Mode};
use crate::theme::Palette;
use crate::wall::Wallpaper;
use std::process::{Command, Stdio};

#[derive(Clone, PartialEq, Debug)]
pub struct Told {
    accent: String,
    /// The user's own accent. The design's is not the same by day and at night,
    /// and that is a new mode, not a new accent.
    own: Option<Rgba>,
    mode: &'static str,
    picture: Option<String>,
}

impl Told {
    pub fn of(look: &Look) -> Self {
        let picture = (look.wallpaper.kind == Wallpaper::Picture).then(|| look.wallpaper.path().to_string_lossy().into_owned());
        Self {
            accent: Palette::of(&look.colors).accent_fill.hex(),
            own: look.colors.accent,
            mode: if look.colors.mode == Mode::Night { "dark" } else { "light" },
            picture,
        }
    }

    /// Why the command runs, if it does. Another wallpaper that is no picture
    /// is no reason: it has no colors to give.
    pub fn changed(&self, before: &Told) -> Option<&'static str> {
        match () {
            () if self.picture.is_some() && self.picture != before.picture => Some("picture"),
            () if self.own != before.own => Some("accent"),
            () if self.mode != before.mode => Some("mode"),
            () => None,
        }
    }

    /// Runs the command of the config to its end, for as long as a minute.
    /// Blocks: off the loop, and one at a time. In a dry run only a stand-in
    /// for its program is started.
    pub fn tell(&self, line: &str, changed: &str) -> Result<(), String> {
        let argv = exec::argv(line).map_err(|e| e.to_string())?;
        let Some(program) = crate::control::stand_in(&argv[0]) else {
            tracing::warn!("dry run, not started: {argv:?}, {changed}: {self:?}");
            return Ok(());
        };
        // `timeout` puts what it starts in a group of its own: it lives on when
        // the shell ends. What it leaves running does not hold this up.
        let status = Command::new("timeout")
            .arg("60")
            .arg(program)
            .args(&argv[1..])
            .env("HYPRSHELL_CHANGED", changed)
            .env("HYPRSHELL_ACCENT", &self.accent)
            .env("HYPRSHELL_MODE", self.mode)
            .env("HYPRSHELL_PICTURE", self.picture.as_deref().unwrap_or_default())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|e| e.to_string())?;
        if status.success() { Ok(()) } else { Err(format!("{:?}: {status}", argv[0])) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    fn told(config: &str) -> Told {
        Told::of(&Look::of(&Config::parse(config).unwrap()))
    }

    const PICTURE: &str = "[wallpaper]\nkind = \"picture\"\npicture = \"/w/a 'b' $c.png\"\n";

    #[test]
    fn the_command_runs_for_an_accent_a_mode_and_a_picture_only() {
        let plain = told("");
        assert_eq!((plain.accent.as_str(), plain.mode, &plain.picture), ("#6F1FD0", "light", &None));
        assert_eq!(told("[colors]\nmode = \"night\"").changed(&plain), Some("mode"), "the design's other accent is no reason");
        let own = told("[colors]\nmode = \"night\"\naccent = \"#123456\"");
        assert_eq!((own.changed(&plain), own.accent.as_str()), (Some("accent"), "#123456"));
        assert_eq!(told(PICTURE).changed(&own), Some("picture"));
        assert_eq!(told(&PICTURE.replace("a 'b'", "b")).changed(&told(PICTURE)), Some("picture"));
        assert_eq!(told(&format!("{PICTURE}[colors]\nmode = \"night\"")).changed(&told(PICTURE)), Some("mode"));
        // No picture, or the same: nothing to say.
        assert_eq!(plain.changed(&told(PICTURE)), None);
        assert_eq!(told("[wallpaper]\nkind = \"swirl\"").changed(&plain), None);
        assert_eq!(told("[colors]\ntext = \"#111111\"").changed(&plain), None);
    }

    /// The line of `docs/colors.md`, with a script that prints its arguments in
    /// the place of Quickshell's.
    #[test]
    fn the_documented_line_calls_quickshells_script_as_quickshell_does() {
        use std::os::unix::fs::PermissionsExt;
        let doc = include_str!("../../docs/colors.md");
        let line = doc.lines().find_map(|l| l.strip_prefix("apply = \"\"\"")?.strip_suffix("\"\"\"")).expect("the line");
        let parsed = Config::parse(&format!("[colors]\napply = \"\"\"{line}\"\"\"\n")).unwrap().colors.apply;
        let dir = std::env::temp_dir().join(format!("hyprshell-apply-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (script, said) = (dir.join("switchwall.sh"), dir.join("said"));
        std::fs::write(&script, format!("#!/bin/sh\nprintf '%s|' \"$@\" > '{}'\n", said.display())).unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let there = "~/.config/quickshell/ii/scripts/colors/switchwall.sh";
        assert!(parsed.contains(there));
        let line = parsed.replace(there, &script.display().to_string());
        let run = |told: Told, changed: &str| {
            told.tell(&line, changed).unwrap();
            std::fs::read_to_string(&said).unwrap()
        };
        assert_eq!(run(told(PICTURE), "picture"), "--mode|light|--image|/w/a 'b' $c.png|");
        assert_eq!(run(told("[colors]\naccent = \"#123456\"\nmode = \"night\""), "accent"), "--noswitch|--mode|dark|--color|#123456|");
        assert_eq!(run(told(""), "mode"), "--noswitch|--mode|light|");
        assert!(told("").tell("false", "mode").is_err());
        assert!(told("").tell("/no/such/program", "mode").is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

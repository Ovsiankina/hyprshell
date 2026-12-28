//! The `hyprshellctl` wire protocol: one line in, one line out, over a Unix
//! socket next to Hyprland's own sockets.

use std::path::PathBuf;
use std::str::FromStr;

pub const SOCKET_NAME: &str = ".hyprshell.sock";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    /// Re-read the config file and Hyprland options.
    Reload,
    /// Show or hide every surface.
    Toggle,
    /// Open the test field of step 1 on the focused monitor, or close it.
    Field,
    /// Open the ask panel on the focused monitor, or close it.
    Ask,
    /// Open the control panel on the focused monitor, or close it.
    Control,
    /// Open the quit menu on the focused monitor, or close it.
    Quit,
    /// Open the game menu on the focused monitor, or close it.
    Game,
    /// Switch the wallpaper between its two pictures, slate and swirl.
    Wallpaper,
}

impl Command {
    pub const ALL: [Command; 8] = [
        Command::Reload,
        Command::Toggle,
        Command::Field,
        Command::Ask,
        Command::Control,
        Command::Quit,
        Command::Game,
        Command::Wallpaper,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Command::Reload => "reload",
            Command::Toggle => "toggle",
            Command::Field => "field",
            Command::Ask => "ask",
            Command::Control => "control",
            Command::Quit => "quit",
            Command::Game => "game",
            Command::Wallpaper => "wallpaper",
        }
    }

    /// Every command's word, for a usage line.
    pub fn words() -> String {
        Command::ALL.map(Command::as_str).join("|")
    }
}

impl FromStr for Command {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let word = s.trim();
        Command::ALL
            .into_iter()
            .find(|c| c.as_str() == word)
            .ok_or_else(|| format!("unknown command {word:?}; expected one of: {}", Command::words()))
    }
}

/// `$XDG_RUNTIME_DIR/hypr/$HYPRLAND_INSTANCE_SIGNATURE/.hyprshell.sock`.
pub fn socket_path() -> Result<PathBuf, crate::hypr::HyprError> {
    Ok(crate::hypr::instance_dir()?.join(SOCKET_NAME))
}

/// Reply line for a handled command.
pub fn reply_ok() -> &'static str {
    "ok"
}

pub fn reply_err(msg: &str) -> String {
    format!("err {msg}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_roundtrip() {
        for c in Command::ALL {
            assert_eq!(c.as_str().parse::<Command>().unwrap(), c);
        }
        assert_eq!(" toggle\n".parse::<Command>().unwrap(), Command::Toggle);
        assert_eq!("field".parse::<Command>().unwrap(), Command::Field);
        assert!("hide".parse::<Command>().is_err());
    }
}

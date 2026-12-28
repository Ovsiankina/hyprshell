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
    /// Open run on the focused monitor, or close it.
    Run,
    /// Open run on the clipboard history, or close it.
    Clipboard,
    /// Open run on the emoji, or close it.
    Emoji,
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
    /// Pick a part of the screen as a picture, or leave. Ends a recording.
    Snip,
    /// The same, and the picture opens in the other editor.
    SnipEdit,
    /// Pick a part of the screen and search the web for what is in it.
    SnipSearch,
    /// Pick a part of the screen as a video, or leave. Ends a recording.
    Record,
    /// The same with sound.
    RecordSound,
    /// Pick a part of the screen and copy the text in it.
    Ocr,
    /// The same, and copy what the text means.
    OcrTranslate,
    /// Find out what song is playing, or stop listening.
    Song,
}

impl Command {
    pub const ALL: [Command; 18] = [
        Command::Reload,
        Command::Toggle,
        Command::Run,
        Command::Clipboard,
        Command::Emoji,
        Command::Ask,
        Command::Control,
        Command::Quit,
        Command::Game,
        Command::Wallpaper,
        Command::Snip,
        Command::SnipEdit,
        Command::SnipSearch,
        Command::Record,
        Command::RecordSound,
        Command::Ocr,
        Command::OcrTranslate,
        Command::Song,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Command::Reload => "reload",
            Command::Toggle => "toggle",
            Command::Run => "run",
            Command::Clipboard => "clipboard",
            Command::Emoji => "emoji",
            Command::Ask => "ask",
            Command::Control => "control",
            Command::Quit => "quit",
            Command::Game => "game",
            Command::Wallpaper => "wallpaper",
            Command::Snip => "snip",
            Command::SnipEdit => "snip edit",
            Command::SnipSearch => "snip search",
            Command::Record => "record",
            Command::RecordSound => "record sound",
            Command::Ocr => "ocr",
            Command::OcrTranslate => "ocr translate",
            Command::Song => "song",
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
        let word = s.split_whitespace().collect::<Vec<_>>().join(" ");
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
        assert_eq!("run".parse::<Command>().unwrap(), Command::Run);
        assert_eq!("record  sound".parse::<Command>().unwrap(), Command::RecordSound);
        assert_eq!("ocr".parse::<Command>().unwrap(), Command::Ocr);
        assert!("sound".parse::<Command>().is_err());
        assert!("hide".parse::<Command>().is_err());
    }
}

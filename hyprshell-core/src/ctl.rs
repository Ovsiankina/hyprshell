//! The `hyprshellctl` wire protocol: one line in, one line out, over a Unix
//! socket next to Hyprland's own sockets.

use crate::agenda::Go;
use crate::media::Do;
use crate::osd::{Press, Turn};
use crate::session::Action;
use std::path::PathBuf;
use std::str::FromStr;

pub const SOCKET_NAME: &str = ".hyprshell.sock";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    /// Re-read the config file and Hyprland options.
    Reload,
    /// Show or hide every surface.
    Toggle,
    /// Super went down, or up: held a moment, it shows the bars that hide
    /// by themselves.
    Peek(bool),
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
    /// What the quit menu does and two more, at once and without asking.
    Session(Action),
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
    /// Turn to this power profile, or to the next one.
    Profile(Option<&'static str>),
    /// Hyprland without gaps, blur, shadow and motion, and with tearing; or
    /// as it was.
    GameMode,
    /// Darken the screen the more, the brighter what is on it; or not.
    Flashbang,
    Pomodoro(Go),
    Stopwatch(Go),
    Lap,
    /// Find out what song is playing, or stop listening.
    Song,
    /// Lock the session: start `hyprshell lock`. `hyprshellctl` does that
    /// itself, so it also works while the shell does not run.
    Lock,
    /// Tell the player the bar shows. Also while the shell is hidden.
    Media(Do),
    /// The volume and light keys, for the focused monitor.
    Press(Press),
    /// Open the on-screen keyboard on the focused monitor, or close it. Not
    /// before something draws it: `hyprshellctl` says so.
    Keyboard,
    /// Print the keybinds Hyprland has, all or those with the words behind it.
    /// `hyprshellctl` asks Hyprland itself; the shell is not asked.
    Keys,
    /// Print what a tray would show. `hyprshellctl` reads it from the session
    /// bus itself and prints it; the shell is not asked.
    Tray,
}

impl Command {
    pub const ALL: &[Command] = &[
        Command::Reload,
        Command::Toggle,
        Command::Peek(true),
        Command::Peek(false),
        Command::Run,
        Command::Clipboard,
        Command::Emoji,
        Command::Ask,
        Command::Control,
        Command::Quit,
        Command::Session(Action::Lock),
        Command::Session(Action::Sleep),
        Command::Session(Action::Hibernate),
        Command::Session(Action::LogOut),
        Command::Session(Action::Restart),
        Command::Session(Action::Firmware),
        Command::Session(Action::ShutDown),
        Command::Game,
        Command::Wallpaper,
        Command::Snip,
        Command::SnipEdit,
        Command::SnipSearch,
        Command::Record,
        Command::RecordSound,
        Command::Ocr,
        Command::OcrTranslate,
        Command::Profile(None),
        Command::Profile(Some("power-saver")),
        Command::Profile(Some("balanced")),
        Command::Profile(Some("performance")),
        Command::GameMode,
        Command::Flashbang,
        Command::Pomodoro(Go::Start),
        Command::Pomodoro(Go::Stop),
        Command::Pomodoro(Go::Reset),
        Command::Stopwatch(Go::Start),
        Command::Lap,
        Command::Stopwatch(Go::Stop),
        Command::Stopwatch(Go::Reset),
        Command::Song,
        Command::Lock,
        Command::Media(Do::PlayPause),
        Command::Media(Do::Next),
        Command::Media(Do::Previous),
        Command::Press(Press::Volume(Turn::Up)),
        Command::Press(Press::Volume(Turn::Down)),
        Command::Press(Press::Mute),
        Command::Press(Press::MicMute),
        Command::Press(Press::Light(Turn::Up)),
        Command::Press(Press::Light(Turn::Down)),
        Command::Keyboard,
        Command::Keys,
        Command::Tray,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Command::Reload => "reload",
            Command::Toggle => "toggle",
            Command::Peek(true) => "peek on",
            Command::Peek(false) => "peek off",
            Command::Run => "run",
            Command::Clipboard => "clipboard",
            Command::Emoji => "emoji",
            Command::Ask => "ask",
            Command::Control => "control",
            Command::Quit => "quit",
            Command::Session(Action::Lock) => "session lock",
            Command::Session(Action::Sleep) => "session sleep",
            Command::Session(Action::Hibernate) => "session hibernate",
            Command::Session(Action::LogOut) => "session logout",
            Command::Session(Action::Restart) => "session restart",
            Command::Session(Action::Firmware) => "session firmware",
            Command::Session(Action::ShutDown) => "session shutdown",
            Command::Game => "game",
            Command::Wallpaper => "wallpaper",
            Command::Snip => "snip",
            Command::SnipEdit => "snip edit",
            Command::SnipSearch => "snip search",
            Command::Record => "record",
            Command::RecordSound => "record sound",
            Command::Ocr => "ocr",
            Command::OcrTranslate => "ocr translate",
            Command::Profile(None) => "profile next",
            Command::Profile(Some("power-saver")) => "profile power-saver",
            Command::Profile(Some("balanced")) => "profile balanced",
            Command::Profile(Some(_)) => "profile performance",
            Command::GameMode => "gamemode",
            Command::Flashbang => "flashbang",
            Command::Pomodoro(Go::Start) => "pomodoro start",
            Command::Pomodoro(Go::Stop) => "pomodoro stop",
            Command::Pomodoro(Go::Reset) => "pomodoro reset",
            Command::Stopwatch(Go::Start) => "stopwatch start",
            Command::Lap => "stopwatch lap",
            Command::Stopwatch(Go::Stop) => "stopwatch stop",
            Command::Stopwatch(Go::Reset) => "stopwatch reset",
            Command::Song => "song",
            Command::Lock => "lock",
            Command::Media(Do::Next) => "media next",
            Command::Media(Do::Previous) => "media previous",
            Command::Media(_) => "media play-pause",
            Command::Press(Press::Volume(Turn::Up)) => "volume up",
            Command::Press(Press::Volume(Turn::Down)) => "volume down",
            Command::Press(Press::Mute) => "volume mute",
            Command::Press(Press::MicMute) => "mic mute",
            Command::Press(Press::Light(Turn::Up)) => "light up",
            Command::Press(Press::Light(Turn::Down)) => "light down",
            Command::Keyboard => "keyboard",
            Command::Keys => "keys",
            Command::Tray => "tray",
        }
    }

    /// Every command's word, for a usage line.
    pub fn words() -> String {
        Command::ALL.iter().map(|c| c.as_str()).collect::<Vec<_>>().join("|")
    }
}

impl FromStr for Command {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let word = s.split_whitespace().collect::<Vec<_>>().join(" ");
        Command::ALL
            .iter()
            .copied()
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
            assert_eq!(c.as_str().parse::<Command>().unwrap(), *c);
        }
        assert_eq!(" toggle\n".parse::<Command>().unwrap(), Command::Toggle);
        assert_eq!("run".parse::<Command>().unwrap(), Command::Run);
        assert_eq!("record  sound".parse::<Command>().unwrap(), Command::RecordSound);
        assert_eq!("ocr".parse::<Command>().unwrap(), Command::Ocr);
        assert_eq!("media next".parse::<Command>().unwrap(), Command::Media(Do::Next));
        assert_eq!("light up".parse::<Command>().unwrap(), Command::Press(Press::Light(Turn::Up)));
        assert_eq!("mic mute".parse::<Command>().unwrap(), Command::Press(Press::MicMute));
        assert!("media".parse::<Command>().is_err());
        assert!("sound".parse::<Command>().is_err());
        assert!("hide".parse::<Command>().is_err());
        assert_eq!("pomodoro  stop\n".parse::<Command>().unwrap(), Command::Pomodoro(Go::Stop));
        assert_eq!("session hibernate".parse::<Command>().unwrap(), Command::Session(Action::Hibernate));
        assert!("session".parse::<Command>().is_err());
        assert!("pomodoro".parse::<Command>().is_err() && "profile turbo".parse::<Command>().is_err());
    }
}

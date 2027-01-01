//! The `hyprshellctl` wire protocol: one line in, one line out, over a Unix
//! socket next to Hyprland's own sockets.

use crate::clocks::{Clock, Do as Timed};
use crate::loudness::MEASURED;
use crate::media::Do;
use crate::osd::{Press, Turn};
use crate::session::Action;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::str::FromStr;
use std::time::Duration;

pub const SOCKET_NAME: &str = ".hyprshell.sock";

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Command {
    /// Re-read the config file and Hyprland options.
    Reload,
    /// Reload Hyprland's config, and put a new shell in the place of this one.
    Restart,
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
    /// What the quit menu does, at once and without asking.
    Session(Action),
    /// Open the system overlay on the focused monitor, or close it.
    Game,
    /// Open or close the wallpaper menu.
    Wallpaper,
    /// Another picture out of the folder in the config.
    WallpaperRandom,
    /// This image file as wallpaper. `hyprshellctl` makes the path whole.
    WallpaperPicture(PathBuf),
    /// Pick a part of the screen as a picture, or leave. Ends a recording.
    Snip,
    /// The same, and the picture opens in the other editor.
    SnipEdit,
    /// Pick a part of the screen and ask the assistant about it. Tab turns
    /// this and the search into each other.
    SnipAsk,
    /// Pick a part of the screen and search the web for what is in it.
    SnipSearch,
    /// Pick a part of the screen, and draw on it before it is saved.
    SnipDraw,
    /// Pick a part of the screen, and it stays there as a picture.
    SnipPin,
    /// Pick a part of a window, and take all that scrolls by in it.
    SnipScroll,
    /// Pick a part of the screen as a video, or leave. Ends a recording.
    Record,
    /// The same with sound.
    RecordSound,
    /// The same as a GIF.
    RecordGif,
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
    /// To a clock of the agenda, or to the one the bar shows.
    Timer(Option<Clock>, Timed),
    /// Find out what song is playing, or stop listening.
    Song,
    /// Lock the session: start `hyprshell lock`. `hyprshellctl` does that
    /// itself, so it also works while the shell does not run.
    Lock,
    /// Tell the player the bar shows. Also while the shell is hidden.
    Media(Do),
    /// The volume and light keys, for the focused monitor.
    Press(Press),
    /// So many dB(A) were measured at the ear just now, for the output in use.
    Loudness(u8),
    /// Caps lock was pressed: say whether it is on.
    Caps,
    /// Open the on-screen keyboard on the focused monitor, or close it.
    Keyboard,
    /// Print the keybinds Hyprland has, all or those with the words behind it.
    /// `hyprshellctl` asks Hyprland itself; the shell is not asked.
    Keys,
    /// Print what a tray would show. `hyprshellctl` reads it from the session
    /// bus itself and prints it; the shell is not asked.
    Tray,
    /// Print what works and what does not, see [`crate::health`]. With `full`
    /// every command is tried, in a Hyprland that nobody sees. The shell only
    /// says how it is.
    Healthcheck(bool),
}

impl Command {
    pub const ALL: &[Command] = &[
        Command::Reload,
        Command::Restart,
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
        Command::Session(Action::Kill),
        Command::Game,
        Command::Wallpaper,
        Command::WallpaperRandom,
        Command::WallpaperPicture(PathBuf::new()),
        Command::Snip,
        Command::SnipEdit,
        Command::SnipAsk,
        Command::SnipSearch,
        Command::SnipDraw,
        Command::SnipPin,
        Command::SnipScroll,
        Command::Record,
        Command::RecordSound,
        Command::RecordGif,
        Command::Ocr,
        Command::OcrTranslate,
        Command::Profile(None),
        Command::Profile(Some("power-saver")),
        Command::Profile(Some("balanced")),
        Command::Profile(Some("performance")),
        Command::GameMode,
        Command::Flashbang,
        Command::Timer(None, Timed::Toggle),
        Command::Timer(Some(Clock::Pomodoro), Timed::Start),
        Command::Timer(Some(Clock::Pomodoro), Timed::Stop),
        Command::Timer(Some(Clock::Pomodoro), Timed::Skip),
        Command::Timer(Some(Clock::Pomodoro), Timed::Reset),
        Command::Timer(Some(Clock::Stopwatch), Timed::Start),
        Command::Timer(Some(Clock::Stopwatch), Timed::Lap),
        Command::Timer(Some(Clock::Stopwatch), Timed::Stop),
        Command::Timer(Some(Clock::Stopwatch), Timed::Reset),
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
        Command::Loudness(74),
        Command::Caps,
        Command::Keyboard,
        Command::Keys,
        Command::Tray,
        Command::Healthcheck(false),
        Command::Healthcheck(true),
    ];

    /// The words of a command. A path is not in them, see [`Command::line`].
    pub fn as_str(&self) -> &'static str {
        match self {
            Command::Reload => "reload",
            Command::Restart => "restart",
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
            Command::Session(Action::Kill) => "session kill",
            Command::Game => "game",
            Command::Wallpaper => "wallpaper",
            Command::WallpaperRandom => "wallpaper random",
            Command::WallpaperPicture(_) => "wallpaper <file>",
            Command::Snip => "snip",
            Command::SnipEdit => "snip edit",
            Command::SnipAsk => "snip ask",
            Command::SnipSearch => "snip search",
            Command::SnipDraw => "snip draw",
            Command::SnipPin => "snip pin",
            Command::SnipScroll => "snip scroll",
            Command::Record => "record",
            Command::RecordSound => "record sound",
            Command::RecordGif => "record gif",
            Command::Ocr => "ocr",
            Command::OcrTranslate => "ocr translate",
            Command::Profile(None) => "profile next",
            Command::Profile(Some("power-saver")) => "profile power-saver",
            Command::Profile(Some("balanced")) => "profile balanced",
            Command::Profile(Some(_)) => "profile performance",
            Command::GameMode => "gamemode",
            Command::Flashbang => "flashbang",
            Command::Timer(Some(Clock::Pomodoro), Timed::Start) => "pomodoro start",
            Command::Timer(Some(Clock::Pomodoro), Timed::Stop) => "pomodoro stop",
            Command::Timer(Some(Clock::Pomodoro), Timed::Skip) => "pomodoro skip",
            Command::Timer(Some(Clock::Pomodoro), Timed::Reset) => "pomodoro reset",
            Command::Timer(Some(Clock::Stopwatch), Timed::Start) => "stopwatch start",
            Command::Timer(Some(Clock::Stopwatch), Timed::Lap) => "stopwatch lap",
            Command::Timer(Some(Clock::Stopwatch), Timed::Stop) => "stopwatch stop",
            Command::Timer(Some(Clock::Stopwatch), Timed::Reset) => "stopwatch reset",
            Command::Timer(..) => "timer",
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
            Command::Loudness(_) => "loudness <dB>",
            Command::Caps => "caps",
            Command::Keyboard => "keyboard",
            Command::Keys => "keys",
            Command::Tray => "tray",
            Command::Healthcheck(false) => "healthcheck",
            Command::Healthcheck(true) => "healthcheck full",
        }
    }

    /// What goes over the socket. An error for a path that does not fit on one
    /// line of text.
    pub fn line(&self) -> Result<String, String> {
        if let Command::Loudness(db) = self {
            return Ok(format!("loudness {db}"));
        }
        let Command::WallpaperPicture(path) = self else { return Ok(self.as_str().into()) };
        let text = path.to_str().filter(|p| !p.contains(['\n', '\r']));
        text.map(|p| format!("wallpaper {p}")).filter(|_| !path.as_os_str().is_empty()).ok_or_else(|| format!("{path:?} is not a name the shell can keep"))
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
        let known = Command::ALL.iter().find(|c| c.line().is_ok_and(|line| line == word)).cloned();
        // A path keeps its blanks.
        let file = || s.trim_start().strip_prefix("wallpaper ").map(|p| Command::WallpaperPicture(p.trim_end_matches('\n').into()));
        let loudness = || word.strip_prefix("loudness ")?.parse().ok().filter(|db| MEASURED.contains(db)).map(Command::Loudness);
        known
            .or_else(file)
            .or_else(loudness)
            .ok_or_else(|| format!("unknown command {word:?}; expected one of: {}", Command::words()))
    }
}

/// `$XDG_RUNTIME_DIR/hypr/$HYPRLAND_INSTANCE_SIGNATURE/.hyprshell.sock`.
pub fn socket_path() -> Result<PathBuf, crate::hypr::HyprError> {
    Ok(crate::hypr::instance_dir()?.join(SOCKET_NAME))
}

/// Send one line to the shell and read the one it answers. Neither may take
/// longer than `wait`: a shell that hangs still takes the connection.
pub fn send(line: &str, wait: Duration) -> Result<String, String> {
    let path = socket_path().map_err(|e| e.to_string())?;
    let mut stream = UnixStream::connect(&path).map_err(|e| format!("cannot connect to {}: {e} (is hyprshell running?)", path.display()))?;
    let mut reply = String::new();
    let mut talk = || {
        stream.set_read_timeout(Some(wait))?;
        stream.set_write_timeout(Some(wait))?;
        writeln!(stream, "{line}")?;
        BufReader::new(&stream).read_line(&mut reply)
    };
    match talk() {
        // It ended before it answered.
        Ok(0) => Err("the shell hung up without an answer".into()),
        Ok(_) => Ok(reply.trim_end().to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => Err(format!("the shell does not answer within {} s", wait.as_secs())),
        Err(e) => Err(e.to_string()),
    }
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
        for c in Command::ALL.iter().filter(|c| !matches!(c, Command::WallpaperPicture(_))) {
            assert_eq!(c.line().unwrap().parse::<Command>().unwrap(), *c);
        }
        let picture = Command::WallpaperPicture("/w/a  b random.png".into());
        assert_eq!(format!("{}\n", picture.line().unwrap()).parse::<Command>().unwrap(), picture);
        assert!(Command::WallpaperPicture("/w/a\nb".into()).line().is_err());
        assert_eq!("wallpaper random".parse::<Command>().unwrap(), Command::WallpaperRandom);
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
        assert_eq!("pomodoro  stop\n".parse::<Command>().unwrap(), Command::Timer(Some(Clock::Pomodoro), Timed::Stop));
        assert_eq!("timer".parse::<Command>().unwrap(), Command::Timer(None, Timed::Toggle));
        assert_eq!("session hibernate".parse::<Command>().unwrap(), Command::Session(Action::Hibernate));
        assert!("session".parse::<Command>().is_err());
        assert_eq!("loudness  74\n".parse::<Command>().unwrap(), Command::Loudness(74));
        assert!(["loudness", "loudness 39", "loudness 121", "loudness x"].iter().all(|no| no.parse::<Command>().is_err()));
        assert!("pomodoro".parse::<Command>().is_err() && "profile turbo".parse::<Command>().is_err());
    }
}

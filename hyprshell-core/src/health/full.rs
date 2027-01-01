//! `hyprshellctl healthcheck full`: a shell of its own in a Hyprland of its own,
//! and every command given to it.
//!
//! **Nobody sees it.** Hyprland cannot draw without a graphics card or another
//! compositor, so this one runs in the session as a window would. But every
//! output is off except a headless one: the window never gets a picture, and
//! without one a compositor does not put it on the screen.
//!
//! **It cannot reach the session.** [`start`] makes a folder with a runtime
//! folder, a bus, a home and a config of its own, and starts this program again
//! with an environment that names nothing else; that one, in [`check`], talks
//! to the shell. The shell is in a dry run besides, and the programs that would
//! change the machine are the stand-ins of [`FAKES`].
//!
//! **It leaves nothing.** All of it is one process group, whose leader waits for
//! this program to end, however it does, and then ends the others and removes
//! the folder.

use super::look::misses;
use super::{Lines, Report, Shell, Verdict};
use crate::agenda::{self, Agenda};
use crate::clocks::{Clock, Do as Timed};
use crate::config::{Config, write_key};
use crate::control::{Power, dry_run, session_allowed};
use crate::ctl::{self, Command};
use crate::media::Do;
use crate::osd::{Press, Turn};
use crate::session::Action;
use crate::snip::{Runner as _, System};
use crate::{hypr, sysbus};
use std::collections::HashMap;
use std::fs::{self, File};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt, symlink};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use zbus::Address;
use zbus::blocking::Connection;
use zbus::zvariant::{OwnedValue, Value};

/// Names the folder of the run, and says that this is the inner program.
const DIR: &str = "HYPRSHELL_HEALTHCHECK";
/// The headless output. Hyprland calls an output that is a window so, and a
/// shell in a dry run types and scrolls only where there is one.
const OUTPUT: &str = "WAYLAND-9";

/// Waits for its input to end, then ends the group and removes the folder.
const GUARD: &str = r#"trap '' INT TERM HUP; cat >/dev/null; kill -TERM 0; sleep 0.7; rm -rf -- "$1"; kill -KILL 0"#;

const HYPRLAND: &str = r#"hl.monitor({ output = "", disabled = true })
hl.monitor({ output = "WAYLAND-9", mode = "1920x1080@60", position = "0x0", scale = 1 })
hl.config({ xwayland = { enabled = false }, animations = { enabled = false }, misc = { disable_hyprland_logo = true }, ecosystem = { no_update_news = true, no_donation_nag = true } })
hl.bind("SUPER + F12", hl.dsp.exec_cmd("hyprshellctl run"), { description = "healthcheck" })
"#;

/// No folder of services: it must not start any of the user's.
const BUS: &str = r#"<busconfig><type>session</type><listen>unix:path=@/bus</listen><auth>EXTERNAL</auth>
<policy context="default"><allow send_destination="*"/><allow receive_sender="*"/><allow own="*"/></policy></busconfig>"#;

const CONFIG: &str = r#"[bar]
autohide = false
[flash]
on = false
always = true
[wallpaper]
folder = "@/walls"
[snip]
pictures = "@/shots"
videos = "@/videos"
search_host = "http://127.0.0.1:9/"
[song]
every_s = 1
timeout_s = 3
"#;

/// Every stand-in is this script under another name. It writes down what it was
/// asked, and answers as the program would.
const FAKE: &str = r#"#!/bin/sh
d=${0%/*}; d=${d%/*}; name=${0##*/}
echo "$name $*" >> "$d/calls"
for last; do :; done
case "$name $*" in
"pactl -f json info") echo '{"default_sink_name":"out","default_source_name":"in"}' ;;
"pactl -f json list") echo '{"sinks":[{"index":1,"name":"out","description":"out","mute":false,"volume":{"mono":{"value":32768}},"monitor_source":"out.monitor","properties":{}}],"sources":[{"index":2,"name":"in","description":"in","mute":false,"volume":{"mono":{"value":32768}},"monitor_source":"","properties":{}}],"sink_inputs":[],"source_outputs":[]}' ;;
"pactl -f json subscribe") echo '{"index":1,"event":"change","on":"server"}'; exec sleep 3600 ;;
"pactl get-default-s"*) echo out ;;
"ddcutil detect"*) printf 'Display 1\n   I2C bus:  /dev/i2c-9\n   DRM connector:           card0-WAYLAND-9\n' ;;
"ddcutil getvcp"*) echo 'VCP 10 C 50 100' ;;
"cliphist list") printf '1\ta copied line\n' ;;
"wl-copy "*) cat > "$d/copied" ;;
"tesseract --list-langs") printf 'List of languages:\neng\n' ;;
"tesseract "*) echo 'read off the screen' ;;
"trans "*) echo 'what it means' ;;
"curl "*) echo '{"files":[{"url":"https://example.invalid/picture.png"}]}' ;;
"parec "*) head -c 32000 /dev/zero > "$last"; exec sleep 60 ;;
"songrec "*) echo '{"track":{"title":"a song","subtitle":"a singer"}}' ;;
esac
"#;
const FAKES: [&str; 9] = ["pactl", "ddcutil", "cliphist", "wl-copy", "tesseract", "trans", "curl", "parec", "songrec"];
/// These run for real: they only touch the nested screen and the folder.
const REAL: [&str; 2] = ["setpriv", "ffmpeg"];

/// This is the program inside: everything it can name lies in the folder.
pub fn inside() -> bool {
    let within = |name: &str| std::env::var_os(DIR).zip(std::env::var_os(name)).is_some_and(|(dir, path)| Path::new(&path).starts_with(dir));
    within("XDG_RUNTIME_DIR") && within("HOME") && within("HYPRSHELL_CONFIG") && dry_run() && session_allowed()
}

fn wait(most: Duration, mut done: impl FnMut() -> bool) -> bool {
    let until = Instant::now() + most;
    loop {
        if done() {
            return true;
        }
        if Instant::now() >= until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
}

/// `hyprshell` as it lies beside this program, as it is installed; or the one
/// on `PATH`.
fn beside(name: &str) -> PathBuf {
    std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join(name))).filter(|p| p.is_file()).unwrap_or_else(|| name.into())
}

/// Makes the folder, starts what is in it and runs [`check`] there, which
/// prints the report. `false` when something failed.
pub fn start() -> Result<bool, String> {
    let host = std::env::var_os("WAYLAND_DISPLAY").zip(std::env::var_os("XDG_RUNTIME_DIR")).map(|(name, dir)| Path::new(&dir).join(name));
    let host = host.filter(|p| p.exists()).ok_or("the full check needs a Wayland session to hide in: WAYLAND_DISPLAY names none")?;
    if let Some(missing) = ["Hyprland", "dbus-daemon", "wtype", "sh"].iter().find(|p| !System.has(p)) {
        return Err(format!("the full check needs {missing}, which is not installed"));
    }
    // Short: the path of a socket has room for 107 letters.
    let dir = PathBuf::from(format!("/tmp/hc-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut guard = std::process::Command::new("sh")
        .args(["-c", GUARD, "sh"])
        .arg(&dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map_err(|e| {
            let _ = fs::remove_dir_all(&dir);
            format!("sh: {e}")
        })?;
    let result = within(&dir, &host, guard.id() as i32);
    drop(guard.stdin.take());
    let _ = guard.wait();
    result
}

fn within(dir: &Path, host: &Path, group: i32) -> Result<bool, String> {
    let io = |e: std::io::Error| e.to_string();
    let text = |template: &str| template.replace('@', &dir.display().to_string());
    // The folder of the bus must not be `run`, see `control::session_allowed`.
    for name in ["home", "rt", "fakes", "walls", "state", "cache", "config"] {
        fs::DirBuilder::new().mode(0o700).create(dir.join(name)).map_err(io)?;
    }
    fs::write(dir.join("hypr.lua"), HYPRLAND).map_err(io)?;
    fs::write(dir.join("bus.conf"), text(BUS)).map_err(io)?;
    fs::write(dir.join("config/hyprshell.toml"), text(CONFIG)).map_err(io)?;
    fs::write(dir.join("fake"), FAKE).map_err(io)?;
    fs::set_permissions(dir.join("fake"), fs::Permissions::from_mode(0o700)).map_err(io)?;
    for name in FAKES {
        symlink(dir.join("fake"), dir.join("fakes").join(name)).map_err(io)?;
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    for name in REAL {
        if let Some(real) = std::env::split_paths(&path).map(|p| p.join(name)).find(|p| p.is_file()) {
            symlink(real, dir.join("fakes").join(name)).map_err(io)?;
        }
    }
    for (name, color) in [("one.png", [90, 40, 160, 255]), ("two.png", [20, 120, 130, 255])] {
        image::RgbaImage::from_pixel(64, 36, image::Rgba(color)).save(dir.join("walls").join(name)).map_err(|e| e.to_string())?;
    }

    // `setpriv` starts the stand-ins by their name too.
    let path = std::env::join_paths(std::iter::once(dir.join("fakes")).chain(std::env::split_paths(&path))).map_err(|e| e.to_string())?;
    let bus = format!("unix:path={}", dir.join("bus").display());
    let run = |program: &Path, log: &str| -> Result<std::process::Command, String> {
        let log = File::options().create(true).append(true).open(dir.join(log)).map_err(io)?;
        let mut c = std::process::Command::new(program);
        c.env_clear()
            .envs(std::env::vars_os().filter(|(name, _)| ["LANG", "LC_ALL", "USER", "LOGNAME", "TZ"].iter().any(|n| name == n)))
            .env("PATH", &path)
            .env("HOME", dir.join("home"))
            .env("TMPDIR", dir)
            .env("XDG_RUNTIME_DIR", dir.join("rt"))
            .env("XDG_CONFIG_HOME", dir.join("config"))
            .env("XDG_DATA_HOME", dir.join("home"))
            .env("XDG_STATE_HOME", dir.join("state"))
            .env("XDG_CACHE_HOME", dir.join("cache"))
            .env("DBUS_SESSION_BUS_ADDRESS", &bus)
            .env("DBUS_SYSTEM_BUS_ADDRESS", &bus)
            .envs([("NO_AT_BRIDGE", "1"), ("NO_COLOR", "1")])
            .env("HYPRSHELL_DRY_RUN", "1")
            .env("HYPRSHELL_FAKES", dir.join("fakes"))
            .env("HYPRSHELL_CONFIG", dir.join("config/hyprshell.toml"))
            .env("HYPRSHELL_APPS_HOME", dir.join("apps"))
            .env(DIR, dir)
            .current_dir(dir)
            .stdin(Stdio::null())
            .stdout(log.try_clone().map_err(io)?)
            .stderr(log)
            .process_group(group);
        Ok(c)
    };
    let begin = |mut c: std::process::Command, name: &str| c.spawn().map_err(|e| format!("{name}: {e}"));

    let mut daemon = run("dbus-daemon".as_ref(), "bus.log")?;
    daemon.args(["--nofork", "--config-file"]).arg(dir.join("bus.conf"));
    let _bus = begin(daemon, "dbus-daemon")?;
    let mut hyprland = run("Hyprland".as_ref(), "hyprland.log")?;
    hyprland
        .arg("-c")
        .arg(dir.join("hypr.lua"))
        .env("WAYLAND_DISPLAY", host)
        // Neither the seat nor systemd's session is its business.
        .envs([("LIBSEAT_BACKEND", "none"), ("HYPRLAND_NO_SD_NOTIFY", "1"), ("HYPRLAND_NO_SD_VARS", "1"), ("HYPRLAND_NO_CRASHREPORTER", "1")]);
    let mut hyprland = begin(hyprland, "Hyprland")?;
    let one = |folder: &str, is: fn(&str) -> bool| fs::read_dir(dir.join(folder)).ok()?.filter_map(|e| e.ok()?.file_name().into_string().ok()).find(|name| is(name));
    let mut found = None;
    wait(Duration::from_secs(15), || {
        found = one("rt", |name| name.starts_with("wayland-") && !name.ends_with(".lock")).zip(one("rt/hypr", |_| true));
        found.is_some() && dir.join("bus").exists() || hyprland.try_wait().is_ok_and(|ended| ended.is_some())
    });
    let (display, signature) = found.ok_or_else(|| format!("the hidden Hyprland did not start: {}", last(&dir.join("hyprland.log"), 0, "")))?;

    let mut inner = run(&std::env::current_exe().map_err(io)?, "inner.log")?;
    inner.args(["healthcheck", "full"]).env("WAYLAND_DISPLAY", display).env("HYPRLAND_INSTANCE_SIGNATURE", signature).stdout(Stdio::inherit()).stderr(Stdio::inherit());
    Ok(begin(inner, "hyprshellctl")?.wait().map_err(io)?.success())
}

/// The last line of a log from this byte on that has `word`.
fn last(log: &Path, from: usize, word: &str) -> String {
    let text = String::from_utf8_lossy(&fs::read(log).unwrap_or_default()).into_owned();
    text.get(from..).unwrap_or_default().lines().rfind(|l| l.contains(word)).unwrap_or_default().to_string()
}

/// How long the shell may take to do what it was told.
const SOON: Duration = Duration::from_secs(5);

type Done = Result<String, String>;

/// The shell under test, and what it leaves behind.
struct Bench {
    dir: PathBuf,
    shell: Child,
    /// The length of the shell's log before the command.
    mark: usize,
    /// What the player on the bus was told.
    told: Arc<Mutex<Vec<&'static str>>>,
    bus: Connection,
}

impl Bench {
    fn new() -> Result<Self, String> {
        let dir = PathBuf::from(std::env::var_os(DIR).unwrap_or_default());
        let said = |e: hypr::HyprError| e.to_string();
        // Its socket comes a little later than its folder.
        wait(SOON, || hypr::monitors().is_ok());
        let made = hypr::request(&format!("output create headless {OUTPUT}")).map_err(said)?;
        let there = || hypr::monitors().is_ok_and(|all| all.iter().map(|m| m.name.as_str()).eq([OUTPUT]));
        if !wait(SOON, there) {
            return Err(format!("the hidden Hyprland has not one monitor, a headless one: {made}"));
        }
        let told = Arc::default();
        let bus = stand_ins(Arc::clone(&told)).map_err(|e| format!("the private bus: {e}"))?;
        let log = File::create(dir.join("shell.log")).map_err(|e| e.to_string())?;
        // In the group of the others, as whatever this program starts.
        let shell = std::process::Command::new(beside("hyprshell"))
            .stdin(Stdio::null())
            .stdout(log.try_clone().map_err(|e| e.to_string())?)
            .stderr(log)
            .spawn()
            .map_err(|e| format!("hyprshell is neither beside hyprshellctl nor on PATH: {e}"))?;
        Ok(Self { dir, shell, mark: 0, told, bus })
    }

    fn log(&self) -> PathBuf {
        self.dir.join("shell.log")
    }

    fn file(&self, name: &str) -> String {
        fs::read_to_string(self.dir.join(name)).unwrap_or_default()
    }

    fn agenda(&self) -> Agenda {
        Agenda::load(&agenda::path())
    }

    fn config(&self) -> Result<Config, String> {
        Config::load(&Config::default_path()).map_err(|e| e.to_string())
    }

    /// Give the shell a command and hear `ok`.
    fn send(&self, command: &Command) -> Result<(), String> {
        match ctl::send(&command.line()?, SOON)?.as_str() {
            "ok" => Ok(()),
            other => Err(other.into()),
        }
    }

    fn until(&self, what: &str, done: impl FnMut() -> bool) -> Result<(), String> {
        if wait(SOON, done) { Ok(()) } else { Err(format!("{what} within {} s", SOON.as_secs())) }
    }

    /// The shell wants this surface, or does not, and Hyprland has what it wants.
    fn shows(&self, role: &str, there: bool) -> Result<(), String> {
        let mut wrong = String::new();
        let done = wait(SOON, || {
            let looked = Shell::ask().and_then(|shell| Ok((hypr::layers().map_err(|e| e.to_string())?, shell)));
            wrong = match looked {
                Err(e) => e,
                Ok((_, shell)) if shell.surfaces.iter().any(|s| s.role == role) != there => format!("the shell {} it", if there { "does not want" } else { "still wants" }),
                Ok((layers, shell)) => misses(&shell, OUTPUT, &layers).unwrap_or_default(),
            };
            wrong.is_empty()
        });
        if done { Ok(()) } else { Err(format!("{role} was not {} within {} s: {wrong}", if there { "mapped" } else { "gone" }, SOON.as_secs())) }
    }

    fn logs(&self, words: &str) -> Result<(), String> {
        self.until(&format!("the shell did not log {words}"), || !last(&self.log(), self.mark, words).is_empty())
    }

    /// A stand-in was started with these words, one more time than `before`.
    fn calls(&self, words: &str, before: usize) -> Result<(), String> {
        self.until(&format!("{words} was not called"), || self.called(words) > before)
    }

    fn called(&self, words: &str) -> usize {
        self.file("calls").lines().filter(|l| l.contains(words)).count()
    }

    /// A key, in the nested Hyprland: this program knows no other.
    fn key(&self, key: &str) -> Result<(), String> {
        let status = std::process::Command::new("wtype").args(["-k", key]).stdin(Stdio::null()).status().map_err(|e| format!("wtype: {e}"))?;
        if status.success() { Ok(()) } else { Err("wtype could not press a key".into()) }
    }

    /// The files in a folder with something in them.
    fn made(&self, folder: &str, ending: &str) -> usize {
        let all = fs::read_dir(self.dir.join(folder)).into_iter().flatten().flatten();
        all.filter(|e| e.path().extension().is_some_and(|x| x == ending) && e.metadata().is_ok_and(|m| m.len() > 0)).count()
    }

    fn play(&mut self, command: &Command) -> Done {
        let effect = effect(command);
        match effect {
            Effect::Opens(role) => {
                self.send(command)?;
                self.shows(role, true)?;
                self.send(command)?;
                self.shows(role, false)?;
                if *command == Command::Clipboard && self.called("cliphist list") == 0 {
                    return Err("the history was not read".into());
                }
                Ok(format!("{role} opened, and closed again"))
            }
            Effect::Says => {
                self.send(command)?;
                self.shows("level", true)?;
                Ok("the level was shown".into())
            }
            Effect::Sets(words) => {
                let before = self.called(words);
                self.send(command)?;
                self.calls(words, before)?;
                self.shows("level", true)?;
                Ok(format!("{words} was called, and the level shown"))
            }
            Effect::Session(action) => {
                self.send(command)?;
                let argv = action.command(hypr::config_provider());
                self.logs(&format!("not started: {argv:?}"))?;
                Ok(format!("would start {}", argv.join(" ")))
            }
            Effect::Clock(clock, what) => self.clock(command, clock, what),
            Effect::Profile(name) => {
                let before = Power::read().ok_or("the stand-in for the profiles does not answer")?.profile;
                self.send(command)?;
                let right = |p: Power| name.map_or(p.profile != before, |name| p.profile == name);
                self.until("the profile did not change", || Power::read().is_some_and(right))?;
                Ok(format!("from {before} to {}", Power::read().map(|p| p.profile).unwrap_or_default()))
            }
            Effect::Player(call) => {
                self.send(command)?;
                self.until(&format!("the player was not told {call}"), || self.told.lock().is_ok_and(|told| told.last() == Some(&call)))?;
                Ok(format!("the player was told {call}"))
            }
            Effect::Snip(after) => self.snip(command, after),
            Effect::Own => self.own(command),
            Effect::None => Err("nobody wrote a check for it: see effect in health/full.rs".into()),
        }
    }

    fn clock(&self, command: &Command, clock: Option<Clock>, what: Timed) -> Done {
        let which = clock.unwrap_or_default();
        let running = |a: &Agenda| if which == Clock::Pomodoro { a.pomodoro.timer.running() } else { a.stopwatch.running() };
        let live = |a: &Agenda| if which == Clock::Pomodoro { a.pomodoro.live() } else { a.stopwatch.live() };
        // From where the command has something to do.
        let first = match what {
            Timed::Start | Timed::Toggle => Timed::Reset,
            Timed::Stop | Timed::Reset | Timed::Skip | Timed::Lap => Timed::Start,
        };
        self.send(&Command::Timer(Some(which), first))?;
        self.until("the clock was not made ready", || running(&self.agenda()) == (first == Timed::Start))?;
        let before = self.agenda();
        self.send(command)?;
        let right = |a: &Agenda| match what {
            Timed::Start | Timed::Toggle => running(a),
            Timed::Stop => !running(a) && live(a),
            Timed::Reset => !live(a),
            Timed::Skip | Timed::Lap => *a != before && live(a),
        };
        self.until("the clock did not follow", || right(&self.agenda()))?;
        Ok(format!("the {} followed", which.name()))
    }

    /// Open it, close it, open it and take the whole screen.
    fn snip(&self, command: &Command, after: After) -> Done {
        self.send(command)?;
        self.shows("snip", true)?;
        self.send(command)?;
        self.shows("snip", false)?;
        if let After::Nothing(why) = after {
            return Ok(format!("opened, and closed again; {why}"));
        }
        let (png, copies) = (self.made("shots", "png"), self.called("wl-copy"));
        self.send(command)?;
        self.shows("snip", true)?;
        // The keyboard comes to the surface a little after it is mapped.
        std::thread::sleep(Duration::from_millis(400));
        self.key("space")?;
        let done = match after {
            After::Nothing(_) => String::new(),
            After::Picture | After::Drawing => {
                if after == After::Drawing {
                    std::thread::sleep(Duration::from_millis(400));
                    self.key("Return")?;
                }
                self.until("no picture was saved", || self.made("shots", "png") > png)?;
                self.calls("wl-copy -t image/png", copies.min(self.called("wl-copy -t image/png").saturating_sub(1)))?;
                "a picture was saved and copied".into()
            }
            After::Editor => {
                self.logs("pinta")?;
                "a picture was saved, and would open in the editor".into()
            }
            After::Ask => {
                self.shows("side(left)", true)?;
                self.send(&Command::Ask)?;
                self.shows("side(left)", false)?;
                "ask came with the picture".into()
            }
            After::Search => {
                self.logs("example.invalid")?;
                "a stand-in took the picture, and the page would open".into()
            }
            After::Pin => {
                self.shows("pins", true)?;
                "the picture stays on the screen".into()
            }
            After::Copied(text) => {
                self.until("the text was not copied", || self.called("wl-copy") > copies && self.file("copied").trim() == text)?;
                "a stand-in read a text, and it was copied".into()
            }
            After::Video(ending) => {
                let before = self.made("videos", ending);
                self.shows("snipped", true)?;
                std::thread::sleep(Duration::from_millis(1500));
                self.send(command)?;
                self.until(&format!("no {ending} was saved"), || self.made("videos", ending) > before)?;
                format!("the hidden screen was recorded as {ending}")
            }
        };
        self.shows("snip", false)?;
        self.shows("snipped", false)?;
        Ok(done)
    }

    /// The commands that are like no other.
    fn own(&mut self, command: &Command) -> Done {
        match command {
            Command::Reload => {
                self.send(command)?;
                self.logs("hyprshellctl reload")?;
                Ok("the config was read again".into())
            }
            Command::Restart => {
                // It has to be older than a new one can be when it is asked.
                self.until("the shell is not one second old", || Shell::ask().is_ok_and(|s| s.up_ms > 1000))?;
                let before = Shell::ask()?;
                self.send(command)?;
                self.until("no new shell came", || Shell::ask().is_ok_and(|s| s.up_ms < before.up_ms))?;
                self.shows("bar", true)?;
                Ok("a new shell is in the place of the old one".into())
            }
            Command::Toggle => {
                self.send(command)?;
                self.shows("bar", false)?;
                if let Some(s) = Shell::ask()?.surfaces.first() {
                    return Err(format!("{} stays", s.role));
                }
                self.send(command)?;
                self.shows("bar", true)?;
                Ok("every surface went, and came back".into())
            }
            // These two belong together, in this order.
            Command::Peek(true) => {
                write_key(&Config::default_path(), "bar.autohide", "true").map_err(|e| e.to_string())?;
                self.shows("bar", false)?;
                self.send(command)?;
                self.shows("bar", true)?;
                Ok("the hidden bar came".into())
            }
            Command::Peek(false) => {
                self.send(command)?;
                self.shows("bar", false)?;
                write_key(&Config::default_path(), "bar.autohide", "false").map_err(|e| e.to_string())?;
                self.shows("bar", true)?;
                Ok("the bar went; the config was changed twice, and followed".into())
            }
            Command::WallpaperRandom | Command::WallpaperPicture(_) => {
                let shown = || self.config().ok().and_then(|c| c.wallpaper.show.path());
                let before = shown();
                let folder = self.dir.join("walls");
                match command {
                    Command::WallpaperRandom => self.send(command)?,
                    _ => {
                        let other = ["one.png", "two.png"].map(|name| folder.join(name)).into_iter().find(|p| Some(p) != before.as_ref());
                        self.send(&Command::WallpaperPicture(other.unwrap_or_default()))?;
                    }
                }
                self.until("the config names no other picture", || shown().is_some_and(|now| now.starts_with(&folder) && Some(&now) != before.as_ref()))?;
                self.shows("wall", true)?;
                Ok("another picture is the wallpaper, and in the config".into())
            }
            Command::GameMode => {
                let off = |yes: bool| self.until("Hyprland's effects did not follow", || hypr::effects_off().is_ok_and(|now| now == yes));
                self.send(command)?;
                off(true)?;
                self.send(command)?;
                off(false)?;
                Ok("Hyprland's effects went off, and on again".into())
            }
            Command::Song => {
                let before = self.called("songrec");
                self.send(command)?;
                self.calls("songrec", before)?;
                self.shows("toasts(false)", true)?;
                Ok("stand-ins listened and knew the song; a card said it".into())
            }
            // It has no stand-in for what it listens with.
            Command::Loudness(_) => {
                self.send(command)?;
                self.shows("toasts(false)", true)?;
                Ok("a card said that nothing could be measured".into())
            }
            Command::Lock => {
                let out = std::process::Command::new(beside("hyprshell")).arg("lock").stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
                let locked = hypr::request("locked").is_ok_and(|reply| reply.trim() == "true");
                match out.status.success() || locked {
                    true => Err("a dry run must not lock, and it did".into()),
                    false => Ok("the program starts, and refuses in a dry run".into()),
                }
            }
            Command::Keys => {
                let sheet = crate::keys::read().map_err(|e| e.to_string())?.filter("healthcheck").to_string();
                if sheet.contains("super + f12") { Ok("the hidden Hyprland's key is listed".into()) } else { Err("the hidden Hyprland's key is not listed".into()) }
            }
            Command::Tray => crate::tray::snapshot().map(|_| "the private bus was asked".into()).map_err(|e| e.to_string()),
            Command::Healthcheck(false) => {
                let shell = Shell::ask()?;
                if shell.pid == self.shell.id() && shell.notifications { Ok("the shell answers for itself".into()) } else { Err(format!("the shell's answer is not right: {}", shell.line())) }
            }
            Command::Healthcheck(true) => Ok("this is it".into()),
            other => Err(format!("nobody wrote a check for {}", other.as_str())),
        }
    }

    /// A card for a notification, which no command asks for.
    fn notification(&self) -> Done {
        let (name, path) = ("org.freedesktop.Notifications", "/org/freedesktop/Notifications");
        let body = ("healthcheck", 0u32, "", "healthcheck", "a card", [""; 0].as_slice(), HashMap::<&str, Value>::new(), 1500i32);
        self.bus.call_method(Some(name), path, Some(name), "Notify", &body).map_err(|e| e.to_string())?;
        self.shows("toasts(false)", true)?;
        self.shows("toasts(false)", false)?;
        Ok("a card came, and went after its time".into())
    }
}

/// What a command does that can be seen from outside.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Effect {
    /// This surface comes; the same command closes it.
    Opens(&'static str),
    /// The bulge over the bar says something.
    Says,
    /// The same, and a program was called with these words.
    Sets(&'static str),
    /// It ends in a program that a dry run only names.
    Session(Action),
    Clock(Option<Clock>, Timed),
    Profile(Option<&'static str>),
    Player(&'static str),
    Snip(After),
    /// See [`Bench::own`].
    Own,
    /// A pair of a clock and a word that is no command.
    None,
}

/// What comes of the whole screen, once it is picked.
#[derive(Clone, Copy, PartialEq, Debug)]
enum After {
    /// It is not picked, and why.
    Nothing(&'static str),
    Picture,
    Drawing,
    Editor,
    Ask,
    Search,
    Pin,
    Copied(&'static str),
    Video(&'static str),
}

/// How to see that a command works. No `_` on commands: a new one does not compile until it has its line.
fn effect(command: &Command) -> Effect {
    match command {
        Command::Reload | Command::Restart | Command::Toggle | Command::Peek(_) | Command::Healthcheck(_) => Effect::Own,
        Command::Run | Command::Clipboard | Command::Emoji => Effect::Opens("run"),
        Command::Ask => Effect::Opens("side(left)"),
        Command::Control => Effect::Opens("side(right)"),
        Command::Quit => Effect::Opens("quit"),
        Command::Session(action) => Effect::Session(*action),
        Command::Game => Effect::Opens("game"),
        Command::Wallpaper => Effect::Opens("walls"),
        Command::WallpaperRandom | Command::WallpaperPicture(_) => Effect::Own,
        Command::Snip => Effect::Snip(After::Picture),
        Command::SnipEdit => Effect::Snip(After::Editor),
        Command::SnipAsk => Effect::Snip(After::Ask),
        Command::SnipSearch => Effect::Snip(After::Search),
        Command::SnipDraw => Effect::Snip(After::Drawing),
        Command::SnipPin => Effect::Snip(After::Pin),
        Command::SnipScroll => Effect::Snip(After::Nothing("nothing scrolls here")),
        Command::Record => Effect::Snip(After::Video("mp4")),
        Command::RecordSound => Effect::Snip(After::Nothing("there is no sound here")),
        Command::RecordGif => Effect::Snip(After::Video("gif")),
        Command::Ocr => Effect::Snip(After::Copied("read off the screen")),
        Command::OcrTranslate => Effect::Snip(After::Copied("what it means")),
        Command::Profile(name) => Effect::Profile(*name),
        Command::GameMode => Effect::Own,
        Command::Flashbang => Effect::Opens("shade"),
        Command::Timer(None, Timed::Toggle) => Effect::Clock(None, Timed::Toggle),
        Command::Timer(Some(Clock::Pomodoro), what @ (Timed::Start | Timed::Stop | Timed::Skip | Timed::Reset)) => Effect::Clock(Some(Clock::Pomodoro), *what),
        Command::Timer(Some(Clock::Stopwatch), what @ (Timed::Start | Timed::Stop | Timed::Lap | Timed::Reset)) => Effect::Clock(Some(Clock::Stopwatch), *what),
        Command::Timer(..) => Effect::None,
        Command::Song | Command::Lock => Effect::Own,
        Command::Media(Do::PlayPause) => Effect::Player("PlayPause"),
        Command::Media(Do::Next) => Effect::Player("Next"),
        Command::Media(Do::Previous) => Effect::Player("Previous"),
        Command::Media(Do::Raise | Do::Seek(_)) => Effect::None,
        Command::Press(Press::Volume(Turn::Up | Turn::Down)) => Effect::Sets("pactl set-sink-volume"),
        Command::Press(Press::Mute) => Effect::Sets("pactl set-sink-mute"),
        Command::Press(Press::MicMute) => Effect::Sets("pactl set-source-mute"),
        Command::Press(Press::Light(Turn::Up | Turn::Down)) => Effect::Sets("ddcutil setvcp"),
        Command::Loudness(_) => Effect::Own,
        Command::Caps => Effect::Says,
        Command::Keyboard => Effect::Opens("osk"),
        Command::Keys | Command::Tray => Effect::Own,
    }
}

/// Every command, one after the other, in the hidden Hyprland.
pub fn check() -> Result<Report, String> {
    let mut bench = Bench::new()?;
    let mut lines = Lines::default();
    lines.is("start", bench.shows("bar", true).map(|()| "the shell came up"));
    if !lines.0.iter().any(|l| l.verdict == Verdict::Fail) {
        lines.is("notification", bench.notification());
        for (i, command) in Command::ALL.iter().enumerate() {
            if let Ok(Some(status)) = bench.shell.try_wait() {
                lines.fail("shell", format!("it ended ({status}); {} commands were not tried: {}", Command::ALL.len() - i, last(&bench.log(), 0, "")));
                break;
            }
            bench.mark = fs::metadata(bench.log()).map_or(0, |m| m.len() as usize);
            // Its own word on it helps more than that nothing happened.
            let done = bench.play(command).map_err(|why| match last(&bench.log(), bench.mark, "ERROR") {
                error if error.is_empty() => why,
                error => format!("{why}; the shell says: {error}"),
            });
            lines.is(command.as_str(), done);
        }
    } else {
        lines.fail("log", last(&bench.log(), 0, "ERROR"));
    }
    Ok(Report {
        groups: vec![("commands, in a hidden Hyprland", lines.0)],
        open: "whether it looks right, the real lock and your password, the permission card, snip scroll and record sound beyond their opening, and what real devices, players and services do: see healthcheck without full",
    })
}

/// A player and the power profiles, on the private bus.
fn stand_ins(told: Arc<Mutex<Vec<&'static str>>>) -> zbus::Result<Connection> {
    let bus = sysbus::builder(Address::session()?)?.0.method_timeout(SOON);
    bus.serve_at("/org/mpris/MediaPlayer2", Player(told))?
        .serve_at("/org/freedesktop/UPower/PowerProfiles", Profiles("balanced".into()))?
        .name("org.mpris.MediaPlayer2.healthcheck")?
        .name("org.freedesktop.UPower.PowerProfiles")?
        .build()
}

struct Player(Arc<Mutex<Vec<&'static str>>>);

impl Player {
    fn hear(&self, what: &'static str) {
        if let Ok(mut told) = self.0.lock() {
            told.push(what);
        }
    }
}

#[zbus::interface(name = "org.mpris.MediaPlayer2.Player")]
impl Player {
    fn play_pause(&self) {
        self.hear("PlayPause");
    }

    fn next(&self) {
        self.hear("Next");
    }

    fn previous(&self) {
        self.hear("Previous");
    }

    #[zbus(property)]
    fn playback_status(&self) -> &str {
        "Paused"
    }

    #[zbus(property)]
    fn can_control(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_play(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_pause(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        true
    }
}

struct Profiles(String);

#[zbus::interface(name = "org.freedesktop.UPower.PowerProfiles")]
impl Profiles {
    #[zbus(property)]
    fn active_profile(&self) -> &str {
        &self.0
    }

    #[zbus(property)]
    fn set_active_profile(&mut self, to: String) {
        self.0 = to;
    }

    #[zbus(property)]
    fn profiles(&self) -> Vec<HashMap<String, OwnedValue>> {
        ["power-saver", "balanced", "performance"].map(|name| HashMap::from([("Profile".into(), OwnedValue::from(zbus::zvariant::Str::from_static(name)))])).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A command of a new kind does not compile without its line in [`effect`];
    /// this finds a new pair of a clock and a word, and one that `own` forgot.
    #[test]
    fn every_command_has_a_check() {
        for command in Command::ALL {
            assert_ne!(effect(command), Effect::None, "{} has no check in healthcheck full", command.as_str());
        }
        let source = include_str!("full.rs");
        let own = source.split("fn own(").nth(1).unwrap().split("nobody wrote a check for").next().unwrap();
        for command in Command::ALL.iter().filter(|c| effect(c) == Effect::Own) {
            let kind = format!("{command:?}");
            let kind = kind.split('(').next().unwrap();
            assert!(own.contains(&format!("Command::{kind}")), "{kind} has no check of its own");
        }
    }

    #[test]
    fn only_the_program_inside_goes_on() {
        assert!(!inside(), "a test has the user's own session around it");
    }

    #[test]
    fn a_stand_in_writes_down_what_it_was_asked() {
        let dir = std::env::temp_dir().join(format!("hyprshell-fake-{}", std::process::id()));
        fs::create_dir_all(dir.join("fakes")).unwrap();
        fs::write(dir.join("fake"), FAKE).unwrap();
        let run = |name: &str, args: &[&str]| {
            let link = dir.join("fakes").join(name);
            let _ = symlink(dir.join("fake"), &link);
            // Through sh: another test's fork may still hold the new file open.
            let out = std::process::Command::new("sh").arg(&link).args(args).stdin(Stdio::null()).output().unwrap();
            String::from_utf8(out.stdout).unwrap()
        };
        assert_eq!(run("ddcutil", &["getvcp", "10"]), "VCP 10 C 50 100\n");
        assert_eq!(run("songrec", &["recognize"]).lines().count(), 1);
        let audio = run("pactl", &["-f", "json", "list"]);
        assert!(serde_json::from_str::<serde_json::Value>(&audio).is_ok());
        let calls = fs::read_to_string(dir.join("calls")).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(calls, "ddcutil getvcp 10\nsongrec recognize\npactl -f json list\n");
    }
}

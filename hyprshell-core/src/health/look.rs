//! What each surface needs, and whether it is there. Names of devices,
//! networks and places stay out of the report: it may be pasted somewhere.

use super::{Facts, Lines, Shell};
use crate::ask::{Ollama, Who};
use crate::config::{Config, cache_dir, home, state_dir};
use crate::control::{Audio, Night, Power, runner};
use crate::controls::Tile;
use crate::ctl::Command;
use crate::polkit::helper;
use crate::{hypr, sysbus};
use rustix::fs::{Access, access};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use zbus::Address;

type Look = fn(&Facts, &mut Lines);

/// Of what only the shell can tell.
const SILENT: &str = "the shell gave no answer, see the first line";

/// In the order of the report.
pub(super) const ALL: [(&str, Look); 18] = [
    ("shell", shell),
    ("surfaces", surfaces),
    ("hyprland and binds", hyprland),
    ("bar", bar),
    ("sound and song", sound),
    ("light", light),
    ("network and bluetooth", network),
    ("notifications", notifications),
    ("run", run),
    ("snip, record and ocr", snip),
    ("ask", ask),
    ("weather", weather),
    ("wallpaper and colors", wallpaper),
    ("agenda and battery", agenda),
    ("control menu", control),
    ("on-screen keyboard", keyboard),
    ("lock and quit", lock),
    ("permission", permission),
];

/// A program and what is lost without it.
type Program<'a> = (&'a str, &'a str);

impl Facts {
    fn has(&self, program: &str) -> bool {
        Path::new(program).is_absolute() && Path::new(program).is_file() || std::env::split_paths(&self.path).any(|dir| access(dir.join(program), Access::EXEC_OK).is_ok_and(|()| dir.join(program).is_file()))
    }

    /// Without the `needed` ones a command of the shell cannot do its work;
    /// without the others something small is missing.
    fn programs(&self, lines: &mut Lines, needed: &[Program], optional: &[Program]) {
        let (there, gone): (Vec<_>, Vec<_>) = needed.iter().map(|p| (p, true)).chain(optional.iter().map(|p| (p, false))).partition(|((name, _), _)| self.has(name));
        if !there.is_empty() {
            lines.ok("programs", there.iter().map(|((name, _), _)| *name).collect::<Vec<_>>().join(", "));
        }
        for ((name, lost), need) in gone {
            let says = format!("not installed: no {lost}");
            if need { lines.fail(*name, says) } else { lines.warn(*name, says) }
        }
    }
}

/// The program of a command line out of the config.
fn first(line: &str) -> String {
    crate::apps::exec::argv(line).ok().and_then(|argv| argv.into_iter().next()).unwrap_or_default()
}

fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

/// A folder can be written, or could be made. Makes nothing.
fn folder(lines: &mut Lines, name: &str, path: Option<PathBuf>) {
    let Some(path) = path else { return lines.fail(name, "no home folder to put it in") };
    let there = path.ancestors().find(|p| p.exists()).unwrap_or(&path);
    match access(there, Access::WRITE_OK | Access::EXEC_OK) {
        Ok(()) if !there.is_dir() => lines.fail(name, format!("{} is not a folder", there.display())),
        Ok(()) => lines.ok(name, format!("{} can be written", path.display())),
        Err(e) => lines.fail(name, format!("{} cannot be written: {e}", there.display())),
    }
}

/// The process that has a name on the session bus. Starts none.
fn owner(name: &str) -> Result<u32, String> {
    let ask = || -> zbus::Result<u32> {
        let conn = sysbus::builder(Address::session()?)?.0.method_timeout(Duration::from_secs(3)).build()?;
        let bus = "org.freedesktop.DBus";
        conn.call_method(Some(bus), "/org/freedesktop/DBus", Some(bus), "GetConnectionUnixProcessID", &(name,))?.body().deserialize()
    };
    ask().map_err(|e| match e {
        zbus::Error::MethodError(..) => "nobody has it".into(),
        e => format!("the session bus does not answer: {e}"),
    })
}

/// A name on the bus that the shell should have.
fn owned(facts: &Facts, lines: &mut Lines, what: &str, name: &str) {
    let Ok(shell) = &facts.shell else { return lines.fail(what, SILENT) };
    match owner(name) {
        Ok(pid) if pid == shell.pid => lines.ok(what, format!("the shell has {name}")),
        Ok(pid) => {
            let other = std::fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default();
            lines.fail(what, format!("{} (pid {pid}) has {name}: stop it, then hyprshellctl restart", other.trim()));
        }
        Err(e) => lines.fail(what, format!("{name}: {e}; hyprshellctl restart")),
    }
}

fn shell(facts: &Facts, lines: &mut Lines) {
    let running = match &facts.shell {
        Ok(running) => running,
        Err(why) => return lines.fail("running", why),
    };
    lines.ok("running", format!("pid {}, for {} min, its loop answers", running.pid, running.up_ms / 60_000));
    let own = env!("CARGO_PKG_VERSION");
    match running.version.as_str() {
        same if same == own => lines.ok("version", own),
        other => lines.fail("version", format!("the shell is {other}, this hyprshellctl {own}: hyprshellctl restart")),
    }
    // The version seldom changes, the file does with every install.
    if std::fs::read_link(format!("/proc/{}/exe", running.pid)).is_ok_and(|exe| exe.to_string_lossy().ends_with(" (deleted)")) {
        lines.warn("program file", "another one was installed since it started: hyprshellctl restart");
    }
    match &facts.problem {
        Some(problem) => lines.fail("config", format!("the shell keeps the last good one: {problem}")),
        None if !running.config_used => lines.fail("config", "the file is good, but the shell could not use it: hyprshellctl reload"),
        None => lines.ok("config", if facts.config.local.is_empty() { "valid, and used" } else { "valid, and used, with the local file over it" }),
    }
    folder(lines, "notes and lists", state_dir());
    folder(lines, "cache", cache_dir());
    facts.programs(lines, &[("hyprctl", "restart, night light and session"), ("timeout", "limit on other programs, so none is run"), ("sh", "command from run")], &[("xdg-open", "links and folders")]);
}

/// Hyprland is asked again while something still comes or goes.
fn surfaces(facts: &Facts, lines: &mut Lines) {
    let Ok(mut running) = facts.shell.clone() else { return lines.fail("mapped", SILENT) };
    let outputs = match hypr::monitors() {
        Ok(monitors) => monitors.into_iter().map(|m| m.name).collect::<Vec<_>>(),
        Err(e) => return lines.fail("mapped", e.to_string()),
    };
    if !running.visible {
        lines.warn("hidden", "the shell hides everything: hyprshellctl toggle");
    }
    let mut wrong = Vec::new();
    for _ in 0..5 {
        wrong = match hypr::layers() {
            Ok(layers) => outputs.iter().map(|output| misses(&running, output, &layers)).collect(),
            Err(e) => return lines.fail("mapped", e.to_string()),
        };
        if wrong.iter().all(Option::is_none) {
            break;
        }
        std::thread::sleep(Duration::from_millis(400));
        running = Shell::ask().unwrap_or(running);
    }
    for (output, wrong) in outputs.iter().zip(wrong) {
        let roles: Vec<&str> = running.surfaces.iter().filter(|s| s.output == *output).map(|s| s.role.as_str()).collect();
        lines.is(output.clone(), match wrong {
            Some(wrong) => Err(format!("{wrong}: hyprshellctl restart")),
            None => Ok(format!("mapped as they should be: {}", if roles.is_empty() { "none".into() } else { roles.join(", ") })),
        });
    }
}

/// What is wrong on this output. Hyprland knows a surface by its layer, not by
/// what it shows, so they are counted.
pub(super) fn misses(shell: &Shell, output: &str, layers: &[hypr::Layer]) -> Option<String> {
    if !shell.outputs.iter().any(|o| o == output) {
        return Some("the shell does not know this monitor".into());
    }
    let wrong = |level: u8| {
        let wanted: Vec<&str> = shell.surfaces.iter().filter(|s| s.output == output && s.level == level).map(|s| s.role.as_str()).collect();
        let there = layers.iter().filter(|l| l.monitor == output && l.level == level && l.pid == i64::from(shell.pid)).count();
        let name = ["background", "bottom", "top", "overlay"][usize::from(level.min(3))];
        (there != wanted.len()).then(|| format!("{there} on {name} in the place of {} ({})", wanted.len(), wanted.join(", ")))
    };
    let wrong: Vec<String> = (0..4).filter_map(wrong).collect();
    (!wrong.is_empty()).then(|| wrong.join("; "))
}

fn hyprland(_: &Facts, lines: &mut Lines) {
    lines.is("requests", hypr::monitors().map(|m| count(m.len(), "monitor")).map_err(|e| e.to_string()));
    lines.is("events", hypr::EventReader::connect().map(|_| "the socket takes a reader").map_err(|e| e.to_string()));
    let binds: Vec<(String, String)> = match crate::keys::read() {
        Ok(sheet) => sheet.groups.into_iter().flat_map(|g| g.binds).map(|b| (b.chord(), b.does)).collect(),
        Err(e) => return lines.fail("binds", e.to_string()),
    };
    let ours: Vec<_> = binds.iter().flat_map(|(chord, does)| calls(does).map(move |call| (chord, call))).collect();
    let bad: Vec<_> = ours.iter().filter(|(_, call)| !known(call)).collect();
    for (chord, call) in &bad {
        lines.fail(format!("bind {chord}"), format!("there is no command {call:?}: change it in Hyprland's config"));
    }
    match ours.len() - bad.len() {
        0 => lines.warn("binds", "no key calls hyprshellctl: see docs/binds.md"),
        good => lines.ok("binds", format!("{} for hyprshellctl, and every command exists", count(good, "key"))),
    }
}

/// What a bind says to `hyprshellctl`, for each time it calls it.
fn calls(does: &str) -> impl Iterator<Item = String> {
    does.split(['|', '&', ';']).filter_map(|part| {
        let mut words = part.split_whitespace().skip_while(|w| w.rsplit('/').next() != Some("hyprshellctl"));
        words.next()?;
        // Up to where its output goes.
        Some(words.take_while(|w| !w.contains('>')).map(|w| w.trim_matches(['"', '\''])).collect::<Vec<_>>().join(" "))
    })
}

fn known(call: &str) -> bool {
    // A variable has its value only in the shell that runs the bind.
    call.contains('$') || call.split(' ').next() == Some("keys") || call.parse::<Command>().is_ok()
}

fn bar(facts: &Facts, lines: &mut Lines) {
    // The shell hosts a tray only while something shows it.
    lines.is("tray", crate::tray::snapshot().map(|_| "the programs in it can be read").map_err(|e| e.to_string()));
    lines.is("player", crate::media::order::find(None).map(|p| if p.is_some() { "one can be read" } else { "none runs, the bus answers" }).map_err(|e| e.to_string()));
    facts.programs(lines, &[], &[("checkupdates", "count of updates (pacman-contrib)"), ("yay", "count of updates from the AUR"), ("nice", "count of updates"), ("kitty", "terminal for updates and for commands of run"), ("curl", "covers from the web")]);
}

fn sound(facts: &Facts, lines: &mut Lines) {
    match Audio::read(&*runner()) {
        Ok(a) if a.outputs.is_empty() => lines.fail("sound", "no output: is PipeWire running?"),
        Ok(a) => lines.ok("sound", format!("{}, {}", count(a.outputs.len(), "output"), count(a.inputs.len(), "input"))),
        Err(e) => lines.fail("sound", e.to_string()),
    }
    let recognize = first(&facts.config.song.recognize);
    facts.programs(lines, &[("pactl", "volume"), ("setpriv", "news of the volume, and no recording"), ("parec", "song"), (&recognize, "song")], &[("pw-record", "how loud it is at the ear")]);
}

fn light(facts: &Facts, lines: &mut Lines) {
    let outputs: Vec<String> = hypr::monitors().unwrap_or_default().into_iter().map(|m| m.name).collect();
    let found = crate::control::light::find(&*runner(), &outputs);
    for output in &outputs {
        match found.iter().any(|l| l.output == *output) {
            true => lines.ok(output.clone(), "its brightness can be read"),
            false => lines.warn(output.clone(), "its brightness cannot be read: turn on DDC/CI in the menu of the monitor itself"),
        }
    }
    match Night::read(&*runner()) {
        Some(_) => lines.ok("night light", "hyprsunset answers"),
        None => lines.fail("night light", "hyprsunset does not answer: start hyprsunset --identity, or open the control menu"),
    }
    facts.programs(lines, &[("hyprsunset", "night light and gamma")], &[("ddcutil", "brightness of external monitors")]);
    if outputs.iter().any(|o| o.starts_with("eDP-")) {
        facts.programs(lines, &[("brightnessctl", "brightness of the built-in screen")], &[]);
    }
}

fn network(_: &Facts, lines: &mut Lines) {
    let net = crate::net::NetReader::connect().map(|mut r| r.next());
    lines.is("network", match net {
        Ok(Some(Ok(net))) if net == Default::default() => Err("NetworkManager does not run, or knows no connection".to_string()),
        Ok(Some(Ok(net))) => Ok(format!("NetworkManager answers, {}, wifi adapter: {}", if net.online { "online" } else { "offline" }, if net.wifi.is_some() { "yes" } else { "no" })),
        Ok(Some(Err(e))) | Err(e) => Err(e.to_string()),
        Ok(None) => Err("the system bus hung up".into()),
    });
    match crate::bluetooth::BluetoothReader::connect().map(|mut r| r.next()) {
        Ok(Some(Ok(b))) => match b.adapter {
            Some(a) => lines.ok("bluetooth", if a.powered { "BlueZ answers, on" } else { "BlueZ answers, off" }),
            None => lines.warn("bluetooth", "no adapter, or bluetooth.service does not run"),
        },
        Ok(Some(Err(e))) | Err(e) => lines.fail("bluetooth", e.to_string()),
        Ok(None) => lines.fail("bluetooth", "the system bus hung up"),
    }
}

fn notifications(facts: &Facts, lines: &mut Lines) {
    owned(facts, lines, "server", "org.freedesktop.Notifications");
    if facts.shell.as_ref().is_ok_and(|s| !s.notifications) {
        lines.fail("cards", "the shell says it does not take notifications: hyprshellctl restart");
    }
}

fn run(facts: &Facts, lines: &mut Lines) {
    let apps = crate::apps::scan(&crate::apps::application_dirs(|name| std::env::var(name).ok()), &std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default());
    match apps.len() {
        0 => lines.fail("programs to start", "no .desktop file was found"),
        n => lines.ok("programs to start", format!("{n} found")),
    }
    // The pictures of the rows are letters of such a font.
    match std::process::Command::new("fc-list").args([":", "family"]).output() {
        Ok(out) if String::from_utf8_lossy(&out.stdout).contains("Nerd Font") => lines.ok("font", "a Nerd Font is installed; the design's own fonts are in the program"),
        Ok(_) => lines.fail("font", "no Nerd Font is installed: the icons are empty boxes; install ttf-nerd-fonts-symbols"),
        Err(_) => lines.warn("font", "fc-list is missing, so nobody knows whether a Nerd Font is there"),
    }
    facts.programs(lines, &[("cliphist", "clipboard history"), ("wl-copy", "clipboard")], &[("wtype", "paste into the window"), ("qalc", "units and currencies in sums")]);
}

fn snip(facts: &Facts, lines: &mut Lines) {
    let (snip, ocr) = (&facts.config.snip, &facts.config.ocr);
    folder(lines, "pictures", Some(home(&snip.pictures)));
    folder(lines, "videos", Some(home(&snip.videos)));
    let editors = [first(&snip.editor), first(&snip.other_editor)];
    let (translate, reader) = (first(&ocr.translate), first(&ocr.reader));
    let mut optional = vec![(editors[0].as_str(), "editor for snip"), (&editors[1], "editor for snip edit"), (&translate, "translation for ocr translate")];
    if !reader.is_empty() {
        optional.push((&reader, "reader for ocr translate"));
    }
    let mut needed = vec![("grim", "picture of the screen"), ("wl-copy", "clipboard"), ("tesseract", "text from the screen"), ("ffmpeg", "gif")];
    match snip.search_host.is_empty() {
        true => lines.warn("search", "off: snip.search_host is empty"),
        false => needed.push(("curl", "snip search")),
    }
    facts.programs(lines, &needed, &optional);
    if !facts.has("wf-recorder") && !facts.has("gpu-screen-recorder") {
        lines.fail("recorder", "neither gpu-screen-recorder nor wf-recorder is installed: no video");
    }
}

fn ask(facts: &Facts, lines: &mut Lines) {
    let ask = &facts.config.ask;
    folder(lines, "conversations", Some(home(&ask.chats)));
    match ask.backend {
        Who::Claude => facts.programs(lines, &[("claude", "answer")], &[]),
        // Another machine is somebody else's: only its owner's question goes there.
        Who::Ollama if !ask.local() => lines.warn("ollama", "on another machine, so it is not asked"),
        Who::Ollama => match (Ollama { url: ask.url.clone(), model: String::new(), temperature: None }).models() {
            Ok(all) if all.is_empty() => lines.fail("ollama", "it runs, but has no model: ollama pull one"),
            Ok(all) if !ask.model.is_empty() && !all.iter().any(|m| m.is(&ask.model)) => lines.fail("ollama", "it does not have the model of ask.model"),
            Ok(all) => lines.ok("ollama", format!("it answers, {}", count(all.len(), "model"))),
            Err(e) => lines.fail("ollama", e.to_string()),
        },
    }
}

/// Only what is there already: no request goes out.
fn weather(facts: &Facts, lines: &mut Lines) {
    let w = &facts.config.weather;
    if !w.on() {
        return lines.warn("weather", "off: weather.at has no place");
    }
    facts.programs(lines, &[("curl", "weather")], &[]);
    let path = crate::weather::path();
    let asked = path.as_ref().filter(|p| crate::weather::load(p, w).is_some()).and_then(|p| p.metadata().ok()?.modified().ok());
    match asked.and_then(|at| SystemTime::now().duration_since(at).ok()) {
        Some(age) if age < 3 * crate::weather::EVERY => lines.ok("last answer", format!("{} min old", age.as_secs() / 60)),
        Some(age) => lines.fail("last answer", format!("{} h old, it should come every hour: is there a network?", age.as_secs() / 3600)),
        None => lines.fail("last answer", "there is none for this place: is there a network?"),
    }
}

fn wallpaper(facts: &Facts, lines: &mut Lines) {
    let wall = &facts.config.wallpaper;
    match crate::pictures::list(&wall.folder()) {
        Ok(all) if all.is_empty() => lines.warn("folder", format!("no picture in {}: wallpaper random has nothing to take", wall.folder().display())),
        Ok(all) => lines.ok("folder", count(all.len(), "picture")),
        Err(e) => lines.warn("folder", format!("{}: {e}", wall.folder().display())),
    }
    let files: Vec<PathBuf> = wall.all().filter_map(|show| if let crate::wall::Show::File(path) = show { Some(home(path)) } else { None }).collect();
    for file in &files {
        lines.is("picture", crate::pictures::decode(file, (1, 1)).map(|_| format!("{} can be read", file.display())).map_err(|e| format!("{}: {e}", file.display())));
    }
    folder(lines, "config", Config::default_path().canonicalize().ok().and_then(|p| Some(p.parent()?.to_path_buf())).or_else(|| Config::default_path().parent().map(Path::to_path_buf)));
    let tell = first(&facts.config.colors.apply);
    let mut optional = vec![("magick", "avif as wallpaper"), ("hyprpicker", "color from the screen"), ("gsettings", "light and dark for gtk programs"), ("pkill", "new colors in open kittys"), ("gdbus", "new colors in open kde programs")];
    if !tell.is_empty() {
        optional.push((&tell, "colors.apply"));
    }
    facts.programs(lines, &[], &optional);
}

fn agenda(facts: &Facts, lines: &mut Lines) {
    // A tick list that cannot be saved is lost with the shell.
    folder(lines, "agenda", crate::agenda::path().parent().map(Path::to_path_buf));
    facts.programs(lines, &[], &[("ffplay", "sound of the timer and of warnings")]);
    match crate::battery::find() {
        Some(file) => lines.is("battery", crate::vitals::sysfs::read_battery(&file).map(|b| format!("{:.0} %{}", b.percent, if b.charging { ", charging" } else { "" })).ok_or("it cannot be read")),
        None => lines.ok("battery", "this machine has none"),
    }
}

fn control(facts: &Facts, lines: &mut Lines) {
    match Power::read() {
        Some(p) => lines.ok("power profile", format!("{}, of {}", Power::word(&p.profile), count(p.profiles().len(), "profile"))),
        // Its own program: there when the package is.
        None if facts.has("powerprofilesctl") => lines.warn("power profile", "power-profiles-daemon does not run, so profile and the game mode change none: sudo systemctl enable --now power-profiles-daemon"),
        None => lines.warn("power profile", "power-profiles-daemon is not installed, so profile and the game mode change none: sudo pacman -S power-profiles-daemon, then sudo systemctl enable --now power-profiles-daemon"),
    }
    let mut panels: Vec<Program> = Tile::ROWS.iter().flat_map(|row| *row).filter_map(|tile| Some((*tile.details()?.first()?, "window with all settings"))).collect();
    panels.dedup();
    facts.programs(lines, &[], &panels);
}

fn keyboard(facts: &Facts, lines: &mut Lines) {
    lines.is("layout", match hypr::keyboard() {
        Ok(Some(_)) => Ok("Hyprland says which"),
        Ok(None) => Err("Hyprland names no main keyboard".to_string()),
        Err(e) => Err(e.to_string()),
    });
    match (facts.config.keyboard.touch, crate::osk::touch::devices().len()) {
        (false, _) => lines.warn("by touch", "off: keyboard.touch"),
        (true, 0) => lines.ok("by touch", "no touchscreen that this user may read"),
        (true, n) => lines.ok("by touch", count(n, "touchscreen or switch")),
    }
}

/// PAM itself is never asked: three wrong answers lock the account.
fn lock(facts: &Facts, lines: &mut Lines) {
    let beside = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join("hyprshell"))).is_some_and(|p| p.is_file());
    match beside || facts.has("hyprshell") {
        true => lines.ok("lock", "hyprshellctl lock finds the program"),
        false => lines.fail("lock", "hyprshell is neither beside hyprshellctl nor on PATH"),
    }
    pam(lines, &facts.config.lock.pam);
    match crate::logind::Logind::ask() {
        Some((can, _)) => lines.ok("logind", format!("it answers, and allows {} of the ways out", can.len())),
        None => lines.fail("logind", "it does not answer: is systemd-logind running?"),
    }
    facts.programs(lines, &[("systemctl", "sleep, restart and shutdown"), ("kill", "session kill")], &[]);
}

/// The file with PAM's rules for a service. A missing one means `other`, which
/// lets nobody in.
fn pam(lines: &mut Lines, service: &str) {
    match ["/etc/pam.d", "/usr/lib/pam.d"].iter().map(|dir| Path::new(dir).join(service)).find(|p| p.is_file()) {
        Some(path) => lines.ok("pam", format!("{} is there", path.display())),
        None => lines.fail("pam", format!("no rules for {service}: no password would be right")),
    }
}

fn permission(facts: &Facts, lines: &mut Lines) {
    match facts.shell.as_ref().map(|s| s.polkit) {
        Ok(true) => lines.ok("agent", "the shell says polkit took it"),
        Ok(false) => lines.fail("agent", "polkit has another agent, or does not run: stop the other one, then hyprshellctl restart"),
        Err(_) => lines.fail("agent", SILENT),
    }
    // Looked for, never started.
    match [helper::SOCKET, helper::PROGRAM].into_iter().find(|p| Path::new(p).exists()) {
        Some(way) => lines.ok("helper", format!("{way} is there")),
        None => lines.fail("helper", "polkit's helper is missing: reinstall polkit"),
    }
    pam(lines, "polkit-1");
}

#[cfg(test)]
mod tests {
    use super::super::Surface;
    use super::*;

    fn facts(path: &Path) -> Facts {
        Facts { shell: Err("down".into()), config: Default::default(), problem: None, path: path.display().to_string() }
    }

    #[test]
    fn a_bind_that_calls_nothing_real_is_found() {
        let of = |does: &str| calls(does).map(|c| (known(&c), c)).collect::<Vec<_>>();
        assert_eq!(of("~/.cargo/bin/hyprshellctl run"), [(true, "run".into())]);
        assert_eq!(of("sleep 1; hyprshellctl 'snip' edit >/dev/null 2>&1 || notify-send no"), [(true, "snip edit".into())]);
        assert_eq!(of("hyprshellctl launcher && hyprshellctl keys super"), [(false, "launcher".into()), (true, "keys super".into())]);
        assert_eq!(of("hyprshellctl"), [(false, String::new())]);
        assert_eq!(of("hyprshellctl wallpaper $FILE"), [(true, "wallpaper $FILE".into())]);
        assert_eq!(of("kitty hyprshell"), []);
    }

    #[test]
    fn surfaces_are_counted_by_layer_and_process() {
        let surface = |role: &str, level| Surface { output: "DP-1".into(), role: role.into(), level };
        let shell = Shell { pid: 7, outputs: vec!["DP-1".into()], surfaces: vec![surface("bar", 2), surface("wall", 1)], ..Shell::default() };
        let layer = |level, pid| hypr::Layer { monitor: "DP-1".into(), level, pid, ..Default::default() };
        assert_eq!(misses(&shell, "DP-1", &[layer(2, 7), layer(1, 7), layer(3, 8)]), None);
        assert_eq!(misses(&shell, "DP-1", &[layer(1, 7), layer(2, 8)]).unwrap(), "0 on top in the place of 1 (bar)");
        assert!(misses(&shell, "DP-2", &[]).is_some());
    }

    #[test]
    fn a_missing_program_fails_only_when_it_is_needed() {
        let dir = std::env::temp_dir().join(format!("hyprshell-health-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::os::unix::fs::symlink("/usr/bin/true", dir.join("grim")).unwrap();
        let mut lines = Lines::default();
        facts(&dir).programs(&mut lines, &[("grim", "picture"), ("curl", "weather")], &[("pinta", "editor")]);
        std::fs::remove_dir_all(&dir).unwrap();
        let said: Vec<String> = lines.0.iter().map(|l| format!("{:?} {}: {}", l.verdict, l.name, l.says)).collect();
        assert_eq!(said, ["Ok programs: grim", "Fail curl: not installed: no weather", "Warn pinta: not installed: no editor"]);
    }

    #[test]
    fn a_folder_that_is_not_there_yet_is_not_made() {
        let new = std::env::temp_dir().join("hyprshell-health-none/a/b");
        let mut lines = Lines::default();
        folder(&mut lines, "new", Some(new.clone()));
        folder(&mut lines, "root", Some("/proc/x".into()));
        assert_eq!(lines.0.iter().map(|l| l.verdict).collect::<Vec<_>>(), [super::super::Verdict::Ok, super::super::Verdict::Fail]);
        assert!(!new.exists());
    }
}

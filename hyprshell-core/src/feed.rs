//! The feed on the wallpaper: what happens on the desktop, line by line, as
//! decoration. The lines are raw: Hyprland's events, what the shell does and
//! logs, and what a few programs write to the journal. They are in memory only.
//! The card `log` of the system overlay shows the same ones to be read: [`History`].
//!
//! What could show something private is cut before it gets here: the titles of
//! windows, the path in a command, the arguments of a program.

use crate::config::home;
use crate::hypr;
use crate::sysbus::Stop;
use crate::wall::Base;
use chrono::{DateTime, Local};
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// Logical pixels: the text, a line, and the room to the left and under it. The
/// bar is 32 high and comes up over the wallpaper.
pub const SIZE: f32 = 13.0;
pub const LINE: f32 = 17.0;
const LEFT: f32 = 16.0;
pub const UNDER: f32 = 32.0 + 12.0;
const WIDTH: f32 = 760.0;
/// Narrower than this it says nothing.
const NARROW: f32 = 160.0;
/// Of the height of the screen.
const SHARE: f32 = 1.0 / 4.0;
/// The oldest lines fade.
const FADE: usize = 6;
/// Enough for a quarter of a screen 3500 high.
const KEPT: usize = 64;
const LONG: usize = 200;
/// What the journal says again within this is no news: a service that fails
/// and starts over would fill the feed.
const AGAIN: Duration = Duration::from_secs(600);
/// Lines of the [`History`], and how many of the journal's it begins with. A
/// service that starts over every five seconds writes 3000 in an hour.
const REMEMBERED: usize = 2000;
const PAST: &str = "5000";

/// Who is heard in the journal. A list of whom to hear and not of whom to
/// leave out: `sudo` writes whole commands there.
const PROGRAMS: [&str; 13] = [
    "systemd",
    "systemd-logind",
    "bluetoothd",
    "wireplumber",
    "pipewire",
    "dbus-broker-launch",
    "rtkit-daemon",
    "xdg-desktop-portal-hyprland",
    "CROND",
    "crond",
    "cron",
    "anacron",
    "fcron",
];

/// Where the units of the user and of the system are.
const UNITS: [&[&str]; 2] = [
    &["~/.config/systemd/user", "~/.local/share/systemd/user", "/etc/systemd/user", "/run/systemd/user", "/usr/lib/systemd/user"],
    &["/etc/systemd/system", "/run/systemd/system", "/usr/lib/systemd/system"],
];

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Line {
    pub at: DateTime<Local>,
    /// `23:06:32`.
    pub time: Arc<str>,
    pub text: Arc<str>,
}

impl Line {
    fn new(at: DateTime<Local>, from: &str, text: &str) -> Self {
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let text: String = format!("{from} {text}").chars().filter(|c| !c.is_control()).take(LONG).collect();
        Self { at, time: at.format("%H:%M:%S").to_string().into(), text: text.into() }
    }
}

/// The last lines, the newest at the end.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Feed(VecDeque<Line>);

impl Feed {
    pub fn push(&mut self, lines: Vec<Line>) {
        self.0.extend(lines);
        self.0.drain(..self.0.len().saturating_sub(KEPT));
    }

    pub fn last(&self, rows: usize) -> Vec<Line> {
        self.0.range(self.0.len().saturating_sub(rows)..).cloned().collect()
    }
}

/// Everything that was said, by its time, for the card `log`. Nothing is left
/// out: what the journal says again within ten minutes is one line, with how
/// often it was said and the last time. Then it is a new one, so that what
/// comes from time to time shows when.
#[derive(Default)]
pub struct History(VecDeque<Entry>);

pub struct Entry {
    pub line: Line,
    pub times: u32,
    first: DateTime<Local>,
    /// Of a line of the journal: what it says without its numbers.
    words: Option<String>,
}

static HISTORY: Mutex<History> = Mutex::new(History(VecDeque::new()));

pub fn history() -> MutexGuard<'static, History> {
    HISTORY.lock().unwrap_or_else(PoisonError::into_inner)
}

impl History {
    pub fn entries(&self) -> &VecDeque<Entry> {
        &self.0
    }

    pub(crate) fn add(&mut self, line: Line, journal: bool) {
        let words = journal.then(|| wordless(&line.text));
        let same = |e: &Entry| e.words == words && (line.at - e.first).to_std().is_ok_and(|since| since < AGAIN);
        let before = words.as_ref().and_then(|_| self.0.iter().rposition(same)).and_then(|i| self.0.remove(i));
        let (times, first) = before.map_or((1, line.at), |e| (e.times + 1, e.first));
        self.insert(Entry { line, times, first, words });
        self.0.drain(..self.0.len().saturating_sub(REMEMBERED));
    }

    fn insert(&mut self, mut entry: Entry) {
        let i = self.0.partition_point(|e| e.line.at <= entry.line.at);
        // No two at one time: the card finds its place again by it.
        if let Some(before) = i.checked_sub(1).map(|i| self.0[i].line.at).filter(|at| *at == entry.line.at) {
            entry.line.at = before + Duration::from_nanos(1);
        }
        self.0.insert(i, entry);
    }
}

/// Follows the journal into the [`History`], from its past on, and calls `on`
/// after every line, until what this returns is dropped. What the shell and
/// Hyprland say is there only from when [`listen`] heard it.
pub fn remember(on: impl Fn() + Send + 'static) -> Option<Stop> {
    // It is read again from the past on.
    history().0.retain(|e| e.words.is_none());
    let stop = follow(PAST, move |line| {
        history().add(line, true);
        on();
    });
    stop.map_err(|e| tracing::warn!("log: journalctl: {e}")).ok()
}

/// How much is left of the line with this many newer ones under it.
pub fn strength(newer: usize, rows: usize) -> f32 {
    ((rows - newer.min(rows)) as f32 / (FADE + 1) as f32).min(1.0)
}

/// Where the feed is on this wallpaper, and how many lines it has: at the
/// bottom left, before the first sheet and under one that lies there. `None` where there is no room.
pub fn area(base: &Base, (w, h): (u32, u32)) -> Option<([f32; 4], usize)> {
    let (w, h) = (w as f32, h as f32);
    let bottom = h - UNDER;
    let (mut top, mut end) = (bottom - h * SHARE, w);
    match base.sheets() {
        Some(sheets) => {
            for [x, y, _, tall] in sheets.design().sheets.iter().map(|part| sheets.place(part.at, (w, h))) {
                if x < LEFT + NARROW {
                    top = top.max(y + tall + LINE);
                } else if y < bottom && y + tall > top {
                    end = end.min(x);
                }
            }
        }
        None if base.has_column() => end = (w - crate::wall::COLUMN) / 2.0,
        None => return None,
    }
    let rows = ((bottom - top) / LINE).floor();
    let high = rows * LINE;
    let wide = (end - 2.0 * LEFT).min(WIDTH);
    (wide >= NARROW && rows >= 1.0).then_some(([LEFT, bottom - high, wide, high], rows as usize))
}

type Out = Arc<dyn Fn(Line) + Send + Sync>;

static OUT: Mutex<Option<Out>> = Mutex::new(None);

fn out() -> MutexGuard<'static, Option<Out>> {
    OUT.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The shell did something. Costs nothing while no feed is in sight.
pub fn say(from: &str, text: &str) {
    if let Some(out) = &*out() {
        out(Line::new(Local::now(), from, text));
    }
}

/// The shell logged something. A path keeps its last part, and of a problem
/// only its subject is said: the rest may be a whole command.
pub fn logged(text: &str, problem: bool) {
    say("hyprshell", &bare(text, problem));
}

fn bare(text: &str, problem: bool) -> String {
    let text = if problem { text.split(": ").next().unwrap_or_default() } else { text };
    text.split_whitespace().map(|word| word.rsplit('/').find(|part| !part.is_empty()).unwrap_or(word)).collect::<Vec<_>>().join(" ")
}

/// Everything goes to `to`, from threads of their own, until what this returns
/// is dropped. Without `journal` only what the shell and Hyprland say.
pub fn listen(with_journal: bool, to: impl Fn(Line) + Send + Sync + 'static) -> Vec<Stop> {
    let journal_to: Out = Arc::new(to);
    let own_to = journal_to.clone();
    let to: Out = Arc::new(move |line: Line| {
        history().add(line.clone(), false);
        own_to(line);
    });
    *out() = Some(to.clone());
    let own = to.clone();
    // A feed that ends late must not silence the one after it.
    let mut stops = vec![Stop::new(move || drop(out().take_if(|now| Arc::ptr_eq(now, &own))))];
    // shortcut: a source that ends stays silent until the feed is started
    // again; connect anew if that is ever seen.
    match hyprland(to) {
        Ok(stop) => stops.push(stop),
        Err(e) => tracing::warn!("feed: hyprland: {e}"),
    }
    if with_journal {
        match journal(journal_to) {
            Ok(stop) => stops.push(stop),
            Err(e) => tracing::warn!("feed: journalctl: {e}"),
        }
    }
    stops
}

/// A connection of its own: the one of the shell drops what nothing reacts to.
fn hyprland(to: Out) -> std::io::Result<Stop> {
    let stream = UnixStream::connect(hypr::event_socket().map_err(std::io::Error::other)?)?;
    let end = stream.try_clone()?;
    std::thread::Builder::new().name("feed-hyprland".into()).spawn(move || {
        let mut last = String::new();
        for line in BufReader::new(stream).split(b'\n').map_while(Result::ok) {
            // A new title of the same window is no news.
            if let Some(text) = event(&String::from_utf8_lossy(&line)).filter(|text| *text != last) {
                to(Line::new(Local::now(), "hyprland", &text));
                last = text;
            }
        }
    })?;
    Ok(Stop::new(move || drop(end.shutdown(std::net::Shutdown::Both))))
}

/// `openwindow>>55e1c0,3,kitty,a title` to `openwindow 55e1c0,3,kitty`.
fn event(line: &str) -> Option<String> {
    let (name, data) = line.split_once(">>")?;
    let fields = match name {
        "windowtitle" | "windowtitlev2" | "activewindowv2" => return None,
        // Each of these is said again as `v2`.
        "workspace" | "focusedmon" | "createworkspace" | "destroyworkspace" | "moveworkspace" | "movewindow" | "monitoradded" | "monitorremoved"
        | "activespecial" | "screencast" => return None,
        "activewindow" => 1,
        "openwindow" => 3,
        // Each preview of a window in run is one.
        "screencastv2" if data.split(',').nth(1) == Some("window") => return None,
        // The third is the name of what is shared.
        "screencastv2" => 2,
        _ => usize::MAX,
    };
    let data: Vec<&str> = data.split(',').take(fields).collect();
    Some(format!("{name} {}", data.join(",")))
}

fn journal(to: Out) -> std::io::Result<Stop> {
    /// The first time it begins with what was there already.
    static BEGUN: AtomicBool = AtomicBool::new(false);
    let before = if BEGUN.swap(true, Ordering::Relaxed) { "0" } else { "20" };
    let mut said_at = HashMap::new();
    follow(before, move |line| {
        if news(&mut said_at, line.at, &line.text) {
            to(line);
        }
    })
}

/// The last lines of the journal, then each new one.
fn follow(before: &str, mut to: impl FnMut(Line) + Send + 'static) -> std::io::Result<Stop> {
    let mut command = Command::new("journalctl");
    command.args(["--follow", "--quiet", "--output=json", "--output-fields=MESSAGE,SYSLOG_IDENTIFIER,UNIT,USER_UNIT", "--lines", before]);
    command.args(PROGRAMS.iter().flat_map(|name| ["-t", name]));
    let mut child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
    let said = child.stdout.take().expect("stdout is piped");
    let end = Ended(child);
    std::thread::Builder::new().name("feed-journal".into()).spawn(move || {
        let units = UNITS.map(|all| all.iter().map(|folder| home(folder)).collect());
        BufReader::new(said).lines().map_while(Result::ok).filter_map(|line| entry(&line, &units)).for_each(&mut to);
    })?;
    Ok(Stop::new(move || drop(end)))
}

struct Ended(Child);

impl Drop for Ended {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Numbers do not count: a restart counts up.
fn wordless(text: &str) -> String {
    text.chars().filter(|c| !c.is_ascii_digit()).collect()
}

/// Whether this was not said lately.
fn news(said_at: &mut HashMap<String, DateTime<Local>>, at: DateTime<Local>, text: &str) -> bool {
    said_at.retain(|_, before| (at - *before).to_std().is_ok_and(|since| since < AGAIN));
    match said_at.entry(wordless(text)) {
        std::collections::hash_map::Entry::Occupied(_) => false,
        std::collections::hash_map::Entry::Vacant(new) => {
            new.insert(at);
            true
        }
    }
}

/// The timer that starts this service: the one of its name, or of its template.
// shortcut: a timer with another `Unit=` is not found; read the timers' files
// when one of those is missed.
fn timer<'a>(service: &'a str, folders: &[PathBuf]) -> Option<&'a str> {
    let name = service.strip_suffix(".service").filter(|name| !name.contains('/'))?;
    let template = name.split_once('@').map(|(template, _)| format!("{template}@.timer"));
    let files = [Some(format!("{name}.timer")), template];
    folders.iter().any(|folder| files.iter().flatten().any(|file| folder.join(file).is_file())).then_some(name)
}

/// What a cron says, with the program of a job and not its arguments, and
/// without what the job wrote.
fn cron(text: &str) -> String {
    // `A=1 /usr/bin/a --key secret` to `a`.
    let program = |command: &str| {
        let word = command.split_whitespace().find(|word| !word.contains('=')).unwrap_or_default();
        word.trim_matches(['"', '\'', ')']).rsplit('/').next().unwrap_or_default().to_string()
    };
    // `(root) CMD (a b)`; also CMDEND, and CMDOUT with a line of its output.
    if let Some((before, rest)) = text.split_once(" (").filter(|(before, _)| before.contains(") CMD")) {
        return if before.ends_with("CMDOUT") { before.into() } else { format!("{before} ({})", program(rest)) };
    }
    // fcron: `Job a b started for user root (pid 1)`.
    match text.strip_prefix("Job ").and_then(|job| [" started for user ", " completed"].iter().find_map(|end| Some(job.split_at(job.rfind(end)?)))) {
        Some((command, end)) => format!("Job {}{end}", program(command)),
        None => text.into(),
    }
}

/// One entry of the journal as json. A message that is not text is left out.
/// `units` are the folders of the user's units and of the system's.
fn entry(json: &str, units: &[Vec<PathBuf>; 2]) -> Option<Line> {
    let entry: serde_json::Value = serde_json::from_str(json).ok()?;
    let word = |key: &str| entry.get(key)?.as_str();
    let at = DateTime::from_timestamp_micros(word("__REALTIME_TIMESTAMP")?.parse().ok()?)?;
    let text = word("MESSAGE")?;
    // `systemd-run` calls its unit by the whole command.
    let text = match text.split_once("[systemd-run] ") {
        Some((before, command)) => format!("{before}{}", command.split_whitespace().next().unwrap_or_default()),
        None => text.lines().next()?.to_string(),
    };
    let from = word("SYSLOG_IDENTIFIER")?;
    let (from, text) = match from {
        "systemd" => {
            let by = ["USER_UNIT", "UNIT"].iter().zip(units).find_map(|(key, folders)| timer(word(key)?, folders));
            (by.map_or(from.into(), |name| format!("timer {name}")), text)
        }
        "CROND" | "crond" | "cron" | "anacron" | "fcron" => ("cron".into(), cron(&text)),
        _ => (from.into(), text),
    };
    Some(Line::new(at.with_timezone(&Local), &from, &text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sheets::Sheets;
    use crate::wall::Fit;

    #[test]
    fn an_event_keeps_no_title() {
        assert_eq!(event("openwindow>>55e1c0,3,kitty,my bank, page 2").unwrap(), "openwindow 55e1c0,3,kitty");
        assert_eq!(event("activewindow>>firefox,my bank").unwrap(), "activewindow firefox");
        assert_eq!(event("windowtitlev2>>55e1c0,my bank"), None);
        assert_eq!(event("workspacev2>>4,4").unwrap(), "workspacev2 4,4");
        assert_eq!(event("screencastv2>>1,window,my bank, page 2"), None);
        assert_eq!(event("screencastv2>>1,monitor,DP-2").unwrap(), "screencastv2 1,monitor");
        assert_eq!((event("workspace>>4"), event("no event")), (None, None));
    }

    #[test]
    fn a_logged_line_keeps_no_command_and_no_folder() {
        assert_eq!(bare("no cover: curl --url https://a.b/c: timed out", true), "no cover");
        assert_eq!(bare("config reloaded from /home/me/My things/h.toml", false), "config reloaded from My h.toml");
        assert_eq!(bare("65 apps, 60 with an icon", false), "65 apps, 60 with an icon");
    }

    #[test]
    fn an_entry_keeps_no_arguments() {
        let entry = |text: &str| entry(&serde_json::json!({ "__REALTIME_TIMESTAMP": "1798581992000000", "SYSLOG_IDENTIFIER": "systemd", "MESSAGE": text }).to_string(), &Default::default());
        assert_eq!(&*entry("Started [systemd-run] /usr/bin/a --key secret.").unwrap().text, "systemd Started /usr/bin/a");
        assert_eq!(&*entry("Started \u{1b}[1mkitty\nsecond").unwrap().text, "systemd Started [1mkitty");
        assert_eq!(super::entry(r#"{"MESSAGE":[1,2]}"#, &Default::default()), None);
        assert_eq!(super::entry("half", &Default::default()), None);
    }

    #[test]
    fn a_line_says_which_timer_or_cron_it_comes_from() {
        let dir = std::env::temp_dir().join(format!("hyprshell-units-{}", std::process::id()));
        let units = ["user", "system"].map(|name| vec![dir.join("none"), dir.join(name)]);
        for (folder, file) in [("user", "loop.timer"), ("user", "one@a.timer"), ("system", "all@.timer")] {
            std::fs::create_dir_all(dir.join(folder)).unwrap();
            std::fs::write(dir.join(folder).join(file), "").unwrap();
        }
        let said = |from: &str, key: &str, unit: &str, text: &str| {
            let json = serde_json::json!({ "__REALTIME_TIMESTAMP": "1798581992000000", "SYSLOG_IDENTIFIER": from, key: unit, "MESSAGE": text });
            entry(&json.to_string(), &units).unwrap()
        };
        let from = |key: &str, unit: &str| said("systemd", key, unit, "Starting it").text.strip_suffix(" Starting it").unwrap().to_string();
        assert_eq!(from("USER_UNIT", "loop.service"), "timer loop");
        assert_eq!(from("UNIT", "loop.service"), "systemd", "the user's timer starts no unit of the system");
        assert_eq!((from("USER_UNIT", "one@a.service"), from("USER_UNIT", "one@b.service")), ("timer one@a".into(), "systemd".into()));
        assert_eq!(from("UNIT", "all@b.service"), "timer all@b");
        for unit in ["other.service", "loop.timer", "loop", "../user/loop.service"] {
            assert_eq!(from("USER_UNIT", unit), "systemd", "{unit}");
        }
        let mut said_at = HashMap::new();
        let mut is_news = |line: Line| news(&mut said_at, line.at, &line.text);
        assert!(is_news(said("systemd", "USER_UNIT", "loop.service", "run 1")) && !is_news(said("systemd", "USER_UNIT", "loop.service", "run 2")));
        std::fs::remove_dir_all(&dir).unwrap();

        let cron = |from: &str, text: &str| said(from, "UNIT", "loop.service", text).text.to_string();
        assert_eq!(cron("CROND", "(root) CMD (/usr/bin/backup --key secret)"), "cron (root) CMD (backup)");
        assert_eq!(cron("cron", "(me) CMDEND (KEY=secret backup a)"), "cron (me) CMDEND (backup)");
        assert_eq!(cron("CROND", "(me) CMD (backup)"), "cron (me) CMD (backup)");
        assert_eq!(cron("CROND", "(me) CMDOUT (my secret)"), "cron (me) CMDOUT");
        assert_eq!(cron("fcron", "Job /usr/bin/backup --key secret started for user me (pid 7)"), "cron Job backup started for user me (pid 7)");
        assert_eq!(cron("anacron", "Job `cron.daily' started"), "cron Job `cron.daily' started");
        assert_eq!(cron("crond", "(CRON) INFO (running with inotify support)"), "cron (CRON) INFO (running with inotify support)");
    }

    #[test]
    fn a_service_that_fails_again_and_again_is_said_once_in_ten_minutes() {
        let mut said_at = HashMap::new();
        let mut at = |seconds, text: &str| news(&mut said_at, Local::now() + Duration::from_secs(seconds), text);
        assert!(at(0, "a.service: restart counter is at 9"));
        assert!(!at(5, "a.service: restart counter is at 10"));
        assert!(at(6, "b.service: restart counter is at 10"));
        assert!(at(700, "a.service: restart counter is at 99"));
    }

    #[test]
    fn it_takes_a_quarter_of_the_screen_at_most_and_ends_before_the_sheet() {
        let bases = [Sheets::Shelf, Sheets::Rails, Sheets::Pair, Sheets::Corner].map(Base::Sheets);
        for base in bases.iter().chain([&Base::Slate]) {
            for size in [(1920, 1080), (1536, 960), (2560, 1440)] {
                let ([x, y, w, h], rows) = area(base, size).unwrap_or_else(|| panic!("{base:?} {size:?}"));
                assert!(h <= size.1 as f32 / 4.0 && h == rows as f32 * LINE, "{base:?} {size:?}");
                assert!(y + h <= size.1 as f32 - 32.0 && x + w < size.0 as f32, "{base:?} {size:?}");
                let screen = (size.0 as f32, size.1 as f32);
                let sheets = base.sheets().map_or_else(|| vec![[(screen.0 - 320.0) / 2.0, 0.0, 320.0, screen.1]], |s| s.design().sheets.iter().map(|p| s.place(p.at, screen)).collect());
                for [sx, sy, sw, sh] in sheets {
                    assert!(x + w <= sx || x >= sx + sw || y + h <= sy || y >= sy + sh, "{base:?} {size:?}: over a sheet");
                }
            }
        }
        assert_eq!(area(&Base::Slate, (1920, 1080)), Some(([16.0, 781.0, 760.0, 255.0], 15)));
        assert_eq!(area(&bases[0], (1920, 1080)).unwrap().1, 8, "under the band");
        assert_eq!(area(&bases[0], (3440, 1440)).unwrap().1, 12);
        assert_eq!(area(&Base::Slate, (1280, 720)).unwrap().0[2], 448.0);
        assert_eq!((area(&Base::Swirl, (1920, 1080)), area(&Base::Bare, (1920, 1080))), (None, None));
        let picture = |fit| Base::Picture(crate::wall::Pic { path: "/a".into(), round: 0 }, fit);
        assert!(area(&picture(Fit::Column), (1920, 1080)).is_some() && area(&picture(Fit::Screen), (1920, 1080)).is_none());
    }

    #[test]
    fn the_newest_lines_stay_and_the_oldest_fade() {
        let mut feed = Feed::default();
        let line = |i: usize| Line { at: DateTime::default(), time: "".into(), text: i.to_string().into() };
        feed.push((0..100).map(line).collect());
        assert_eq!(feed.0.len(), KEPT);
        assert_eq!(feed.last(2), [line(98), line(99)]);
        assert_eq!([14, 13, 9, 8, 0].map(|newer| strength(newer, 15)), [1.0 / 7.0, 2.0 / 7.0, 6.0 / 7.0, 1.0, 1.0]);
    }

    #[test]
    fn the_history_is_by_time_and_counts_what_the_journal_says_again() {
        let start = Local::now();
        let line = |seconds, text: &str| Line::new(start + Duration::from_secs(seconds), "a", text);
        let mut all = History::default();
        // An event was heard before the journal is read from its past on.
        all.add(line(4, "event 1"), false);
        all.add(line(4, "event 2"), false);
        for (at, text) in [(0, "restart 1"), (0, "failed"), (5, "restart 2"), (5, "failed"), (400, "failed"), (700, "failed")] {
            all.add(line(at, text), true);
        }
        let said = |all: &History| all.0.iter().map(|e| (e.line.text.to_string(), e.times)).collect::<Vec<_>>();
        let want = [("a event 1", 1), ("a event 2", 1), ("a restart 2", 2), ("a failed", 3), ("a failed", 1)];
        assert_eq!(said(&all), want.map(|(text, times)| (text.to_string(), times)));
        assert!(all.0.iter().zip(all.0.iter().skip(1)).all(|(a, b)| a.line.at < b.line.at));

        (0..3000).for_each(|i| all.add(line(1000 + i, "event"), false));
        assert_eq!((all.0.len(), all.0[0].line.at), (REMEMBERED, line(2000, "").at), "the oldest go");
        all.add(line(1, "older than all"), true);
        assert_eq!((all.0.len(), all.0[0].line.at), (REMEMBERED, line(2000, "").at));
    }

    #[test]
    #[ignore = "reads this machine's journal; run by hand with --ignored --nocapture"]
    fn hears_the_journal() {
        let (tx, rx) = std::sync::mpsc::channel();
        let tx = Mutex::new(tx);
        let stop = journal(Arc::new(move |line| drop(tx.lock().unwrap().send(line)))).unwrap();
        println!("{:?}", rx.recv_timeout(Duration::from_secs(5)).expect("a line"));
        std::thread::sleep(Duration::from_secs(1));
        rx.try_iter().for_each(|line| println!("{line:?}"));
        drop(stop);
        assert!(rx.recv_timeout(Duration::from_secs(5)).is_err_and(|e| e == std::sync::mpsc::RecvTimeoutError::Disconnected), "its thread has ended");
    }

    #[test]
    fn nothing_is_said_when_nobody_listens() {
        let heard = Arc::new(Mutex::new(Vec::new()));
        say("hyprshell", "before");
        let to = heard.clone();
        *out() = Some(Arc::new(move |line| to.lock().unwrap().push(line)));
        say("hyprshellctl", "ask");
        *out() = None;
        say("hyprshell", "after");
        assert_eq!(heard.lock().unwrap().iter().map(|l| l.text.to_string()).collect::<Vec<_>>(), ["hyprshellctl ask"]);
    }
}

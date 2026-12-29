//! `hyprshellctl healthcheck`: is everything there that the shell needs, and
//! does it answer? It only reads, and it opens nothing. [`full`] is the other
//! half, which tries every command in a Hyprland of its own.
//!
//! The client asks nearly all of it, with the readers the shell has. What only
//! the shell can know it says in one line, see [`Shell`].

pub mod full;
mod look;

use crate::config::{Config, ConfigError};
use crate::ctl::{self, Command};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

/// How the running shell is, by its own word.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Shell {
    pub version: String,
    pub pid: u32,
    /// Since the start, and since the last restart.
    pub up_ms: u64,
    /// Where it looks for programs. A shell that Hyprland started may have
    /// another `PATH` than the terminal that asks.
    pub path: String,
    /// `hyprshellctl toggle` hides it.
    pub visible: bool,
    /// The file as it was read last could be used.
    pub config_used: bool,
    pub outputs: Vec<String>,
    /// Every surface that should be on the screen now.
    pub surfaces: Vec<Surface>,
    /// It has the notifications, and it is the polkit agent.
    pub notifications: bool,
    pub polkit: bool,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Surface {
    pub output: String,
    pub role: String,
    /// As in [`crate::hypr::Layer`].
    pub level: u8,
}

impl Shell {
    /// For the socket.
    pub fn line(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|e| ctl::reply_err(&e.to_string()))
    }

    /// Ask the running one.
    pub fn ask() -> Result<Self, String> {
        let reply = ctl::send(Command::Healthcheck(false).as_str(), Duration::from_secs(4))?;
        match reply.strip_prefix("err ") {
            Some(why) if why.starts_with("unknown command") => Err("it is older than this hyprshellctl and does not know healthcheck: hyprshellctl restart".into()),
            Some(why) => Err(why.into()),
            None => serde_json::from_str(&reply).map_err(|_| "its answer is of another version: hyprshellctl restart".into()),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    Ok,
    /// Something optional is missing, or switched off in the config.
    Warn,
    Fail,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Line {
    pub verdict: Verdict,
    pub name: String,
    /// What was found, or what is wrong and what to do.
    pub says: String,
}

/// What came of the checks, by surface.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Report {
    pub groups: Vec<(&'static str, Vec<Line>)>,
    /// What no machine can tell, in a line.
    pub open: &'static str,
}

impl Report {
    pub fn count(&self, verdict: Verdict) -> usize {
        self.groups.iter().flat_map(|(_, lines)| lines).filter(|l| l.verdict == verdict).count()
    }

    pub fn failed(&self) -> bool {
        self.count(Verdict::Fail) > 0
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (group, lines) in self.groups.iter().filter(|(_, lines)| !lines.is_empty()) {
            writeln!(f, "{group}")?;
            for l in lines {
                let word = match l.verdict {
                    Verdict::Ok => "ok",
                    Verdict::Warn => "warn",
                    Verdict::Fail => "FAIL",
                };
                // A line stays one, whatever a program said.
                writeln!(f, "  {word:4}  {}: {}", l.name, l.says.split_whitespace().collect::<Vec<_>>().join(" "))?;
            }
        }
        writeln!(f, "not checked: {}", self.open)?;
        writeln!(f, "{} ok, {} warn, {} failed", self.count(Verdict::Ok), self.count(Verdict::Warn), self.count(Verdict::Fail))
    }
}

/// The lines of one check.
#[derive(Default)]
struct Lines(Vec<Line>);

impl Lines {
    fn add(&mut self, verdict: Verdict, name: impl Into<String>, says: impl Into<String>) {
        self.0.push(Line { verdict, name: name.into(), says: says.into() });
    }

    fn ok(&mut self, name: impl Into<String>, says: impl Into<String>) {
        self.add(Verdict::Ok, name, says);
    }

    fn warn(&mut self, name: impl Into<String>, says: impl Into<String>) {
        self.add(Verdict::Warn, name, says);
    }

    fn fail(&mut self, name: impl Into<String>, says: impl Into<String>) {
        self.add(Verdict::Fail, name, says);
    }

    /// `Ok` is good, `Err` has failed.
    fn is(&mut self, name: impl Into<String>, result: Result<impl Into<String>, impl Into<String>>) {
        match result {
            Ok(says) => self.ok(name, says),
            Err(why) => self.fail(name, why),
        }
    }
}

/// What the checks go by.
struct Facts {
    shell: Result<Shell, String>,
    config: Config,
    /// What is wrong with the file.
    problem: Option<String>,
    /// Where programs are looked for: where the shell does it.
    path: String,
}

/// Longer than anything a check waits for by itself.
const PATIENCE: Duration = Duration::from_secs(10);

/// All checks at once, each on a thread of its own, so that one that hangs is
/// a line of the report and not its end.
pub fn check() -> Report {
    let (config, problem) = match Config::load(&Config::default_path()) {
        Ok(config) => (config, None),
        // Without a file the defaults hold.
        Err(ConfigError::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => (Config::default(), None),
        Err(e) => (Config::default(), Some(problem(&e))),
    };
    let shell = Shell::ask();
    let path = shell.as_ref().map(|s| s.path.clone()).ok().filter(|p| !p.is_empty()).or_else(|| std::env::var("PATH").ok()).unwrap_or_default();
    let facts = Arc::new(Facts { shell, config, problem, path });
    let running = look::ALL.map(|(group, look)| {
        let (done, lines) = mpsc::channel();
        let facts = facts.clone();
        std::thread::spawn(move || {
            let mut lines = Lines::default();
            look(&facts, &mut lines);
            let _ = done.send(lines.0);
        });
        (group, lines)
    });
    let until = Instant::now() + PATIENCE;
    let groups = running.map(|(group, lines)| {
        let late = |_| vec![Line { verdict: Verdict::Fail, name: "check".into(), says: format!("no answer within {} s, or it broke", PATIENCE.as_secs()) }];
        (group, lines.recv_timeout(until.saturating_duration_since(Instant::now())).unwrap_or_else(late))
    });
    Report { groups: groups.into(), open: "whether it looks and sounds right, your real password, the real lock, sleep and shutdown; healthcheck full tries the commands" }
}

/// Without what the file says there: it could be an address or a place.
fn problem(e: &ConfigError) -> String {
    match e {
        ConfigError::Parse { source, .. } => {
            let (at, why) = (source.to_string(), source.message());
            let why = match why.split_once(": ") {
                Some((kind, rest)) if kind.starts_with("invalid") => format!("{kind}{}", rest.rfind(", expected").map_or("", |i| &rest[i..])),
                _ => why.into(),
            };
            format!("{}: {why}", at.lines().next().unwrap_or_default())
        }
        ConfigError::Invalid { problems, .. } => problems.join("; "),
        e => e.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_counts_and_keeps_to_one_line_each() {
        let mut lines = Lines::default();
        lines.ok("socket", "answers");
        lines.warn("magick", "missing");
        let mut report = Report { groups: vec![("shell", lines.0), ("empty", Vec::new())], open: "looks" };
        assert_eq!(report.to_string(), "shell\n  ok    socket: answers\n  warn  magick: missing\nnot checked: looks\n1 ok, 1 warn, 0 failed\n");
        assert!(!report.failed());
        report.groups[1].1.push(Line { verdict: Verdict::Fail, name: "grim".into(), says: "two\n  lines".into() });
        assert!(report.failed() && report.to_string().contains("empty\n  FAIL  grim: two lines\n"));
    }

    #[test]
    fn the_shells_answer_is_one_line_and_comes_back() {
        let shell = Shell { version: "1".into(), surfaces: vec![Surface { output: "DP-1".into(), role: "bar".into(), level: 2 }], ..Shell::default() };
        assert!(!shell.line().contains('\n'));
        assert_eq!(serde_json::from_str::<Shell>(&shell.line()).unwrap(), shell);
    }

    #[test]
    fn a_broken_config_is_named_without_quoting_it() {
        let said = |text: &str| problem(&Config::parse(text).unwrap_err().of(std::path::Path::new("/c")));
        assert!(!said("[weather]\nat = [12.3456,\n").contains("12.3456"));
        assert_eq!(said("[weather]\nat = 12.3456\n"), "TOML parse error at line 2, column 6: invalid type, expected an array of length 2");
        assert!(said("[bar]\nhide = 1\n").contains("unknown field `hide`"));
    }
}

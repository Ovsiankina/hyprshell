//! What the quit menu and `hyprshellctl session` do to the session, each as
//! the command it runs, and what David's old shell warned of before. Nothing
//! here runs anything by itself: every command goes to whoever is given as
//! runner.
//!
//! **The windows' programs end first** ([`programs`], [`end`]) when the
//! session does. Hyprland's exit takes the display away from under them, and
//! systemd signals them and Hyprland in the same moment, because both are in
//! one session scope. A browser that loses its display that way crashes and
//! says so at the next start. SIGTERM lets each program put away what it has;
//! asking the windows to close would leave the session with only the last
//! window of a browser, and stop at every terminal that asks back.

use crate::agenda::own_note;
use crate::hypr::ConfigProvider;
use crate::notify::Note;
use crate::system::parse_stat;
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Lock,
    Sleep,
    LogOut,
    Restart,
    ShutDown,
    Hibernate,
    /// Restart into the settings of the machine itself.
    Firmware,
}

impl Action {
    /// In the order of the menu, the harmless one first. The menu's card has
    /// room for these five; the other two are commands only.
    pub const ALL: [Action; 5] = [Action::Lock, Action::Sleep, Action::LogOut, Action::Restart, Action::ShutDown];

    pub fn name(self) -> &'static str {
        match self {
            Action::Lock => "lock",
            Action::Sleep => "sleep",
            Action::LogOut => "log out",
            Action::Restart => "restart",
            Action::ShutDown => "shut down",
            Action::Hibernate => "hibernate",
            Action::Firmware => "restart to firmware",
        }
    }

    /// The fact that changes the decision.
    pub fn sub(self) -> &'static str {
        match self {
            Action::Lock => "everything keeps running",
            Action::Sleep | Action::Hibernate => "windows stay where they are",
            Action::LogOut | Action::Restart | Action::Firmware => "every window closes",
            Action::ShutDown => "unsaved work is lost",
        }
    }

    /// Every program ends with it.
    pub fn ends(self) -> bool {
        matches!(self, Action::LogOut | Action::Restart | Action::ShutDown | Action::Firmware)
    }

    /// Locking asks logind, so that whatever locker hypridle starts does it.
    /// Logging out ends the Hyprland the shell belongs to and no other.
    pub fn command(self, provider: ConfigProvider) -> &'static [&'static str] {
        match (self, provider) {
            (Action::Lock, _) => &["loginctl", "lock-session"],
            (Action::Sleep, _) => &["systemctl", "suspend"],
            (Action::LogOut, ConfigProvider::Lua) => &["hyprctl", "dispatch", "hl.dsp.exit()"],
            (Action::LogOut, ConfigProvider::Legacy) => &["hyprctl", "dispatch", "exit"],
            (Action::Restart, _) => &["systemctl", "reboot"],
            (Action::ShutDown, _) => &["systemctl", "poweroff"],
            (Action::Hibernate, _) => &["systemctl", "hibernate"],
            (Action::Firmware, _) => &["systemctl", "reboot", "--firmware-setup"],
        }
    }

    /// Hand the command to `runner`: `apps::exec::spawn` in the shell, a
    /// fake in every test.
    pub fn run<E>(self, provider: ConfigProvider, runner: impl FnOnce(&[String]) -> Result<(), E>) -> Result<(), E> {
        let argv: Vec<String> = self.command(provider).iter().map(|s| s.to_string()).collect();
        runner(&argv)
    }
}

/// The programs that have these windows, without those the shell itself runs
/// in: started from a terminal, it would end with it and do nothing more.
pub fn programs(windows: impl IntoIterator<Item = i32>, proc: &Path) -> Vec<i32> {
    let mut above = vec![std::process::id() as i32];
    while let Some(parent) = above.last().and_then(|pid| {
        let line = fs::read_to_string(proc.join(pid.to_string()).join("stat")).ok()?;
        parse_stat(&line).map(|s| s.parent)
    }) && parent > 1
        && !above.contains(&parent)
    {
        above.push(parent);
    }
    let mut pids: Vec<i32> = windows.into_iter().filter(|pid| *pid > 1 && !above.contains(pid)).collect();
    pids.sort_unstable();
    pids.dedup();
    pids
}

/// Ask these programs to end, and wait until they have, for `at_most` that
/// long. `false` when one is still there. Blocking.
pub fn end<E>(pids: &[i32], proc: &Path, at_most: Duration, runner: impl FnOnce(&[String]) -> Result<(), E>) -> Result<bool, E> {
    if pids.is_empty() {
        return Ok(true);
    }
    runner(&std::iter::once("kill".into()).chain(pids.iter().map(|p| p.to_string())).collect::<Vec<_>>())?;
    let start = Instant::now();
    while pids.iter().any(|pid| proc.join(pid.to_string()).exists()) {
        if start.elapsed() >= at_most {
            return Ok(false);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Ok(true)
}

/// What speaks against ending the session now.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Warning {
    PackageManager,
    Download,
}

impl Warning {
    pub fn text(self) -> &'static str {
        match self {
            Warning::PackageManager => "your package manager is running",
            Warning::Download => "a download may be in progress",
        }
    }
}

/// Looked for as Quickshell did: by the names of the programs that run,
/// pacman's lock, and half files in the downloads. Blocking.
pub fn warnings() -> Vec<Warning> {
    let downloads = std::env::home_dir().unwrap_or_default().join("Downloads");
    warnings_in(Path::new("/proc"), Path::new("/var/lib/pacman/db.lck"), &downloads)
}

fn warnings_in(proc: &Path, lock: &Path, downloads: &Path) -> Vec<Warning> {
    const MANAGERS: [&str; 12] = ["yay", "paru", "dnf", "zypper", "apt", "apx", "xbps", "snap", "apk", "yum", "epsi", "pikman"];
    const LOADERS: [&str; 4] = ["curl", "wget", "aria2c", "yt-dlp"];
    let list = |dir: &Path| fs::read_dir(dir).into_iter().flatten().flatten().collect::<Vec<_>>();
    let running: Vec<String> = list(proc)
        .iter()
        .filter(|e| e.file_name().as_encoded_bytes()[0].is_ascii_digit())
        .filter_map(|e| fs::read_to_string(e.path().join("comm")).ok())
        .collect();
    let runs = |names: &[&str]| running.iter().any(|r| names.contains(&r.trim_end()));
    let half = |e: &fs::DirEntry| e.path().extension().is_some_and(|x| x == "crdownload" || x == "part");
    let mut found = Vec::new();
    if runs(&MANAGERS) || lock.exists() {
        found.push(Warning::PackageManager);
    }
    if runs(&LOADERS) || list(downloads).iter().any(half) {
        found.push(Warning::Download);
    }
    found
}

/// The card that says it; the timer and its like have the ids above.
pub const WARNING: u32 = u32::MAX - 4;

/// It stays until the menu goes, and is not kept.
pub(crate) fn warning(warnings: &[Warning], now: SystemTime) -> Option<Note> {
    let (first, rest) = warnings.split_first()?;
    let body = rest.iter().map(|w| w.text()).collect::<Vec<_>>().join(", ");
    Some(Note { urgent: true, transient: true, ..own_note("session", WARNING, first.text().into(), body, now) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("hyprshell-session-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("proc")).unwrap();
        fs::create_dir_all(dir.join("down")).unwrap();
        dir
    }

    fn process(dir: &Path, pid: u32, parent: u32, comm: &str) {
        let at = dir.join("proc").join(pid.to_string());
        fs::create_dir_all(&at).unwrap();
        fs::write(at.join("comm"), format!("{comm}\n")).unwrap();
        fs::write(at.join("stat"), format!("{pid} ({comm}) S {parent}{}", " 0".repeat(48))).unwrap();
    }

    #[test]
    fn hibernate_and_firmware_are_commands_and_not_in_the_menu() {
        let line = |a: Action| a.command(ConfigProvider::Lua).join(" ");
        assert_eq!(line(Action::Hibernate), "systemctl hibernate");
        assert_eq!(line(Action::Firmware), "systemctl reboot --firmware-setup");
        assert!(!Action::ALL.contains(&Action::Hibernate) && !Action::ALL.contains(&Action::Firmware));
        let ends = [Action::LogOut, Action::Restart, Action::ShutDown, Action::Firmware];
        assert!(ends.iter().all(|a| a.ends()));
        assert!(![Action::Lock, Action::Sleep, Action::Hibernate].iter().any(|a| a.ends()));
    }

    #[test]
    fn the_terminal_the_shell_was_started_from_is_left_alone() {
        let dir = folder("above");
        let me = std::process::id();
        process(&dir, me, 4_000_001, "hyprshell");
        process(&dir, 4_000_001, 4_000_002, "zsh");
        process(&dir, 4_000_002, 1, "kitty (1) x");
        process(&dir, 4_000_003, 1, "zen");
        let windows = [4_000_003, 4_000_002, 4_000_003, 0, -1, 1, me as i32];
        assert_eq!(programs(windows, &dir.join("proc")), [4_000_003]);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_programs_are_told_once_and_waited_for() {
        let dir = folder("end");
        let proc = dir.join("proc");
        process(&dir, 71, 1, "zen");
        process(&dir, 72, 1, "kitty");
        let told = end(&[71, 72], &proc, Duration::from_secs(5), |argv| {
            assert_eq!(argv, ["kill", "71", "72"]);
            let proc = proc.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(50));
                fs::remove_dir_all(proc.join("71")).unwrap();
                fs::remove_dir_all(proc.join("72")).unwrap();
            });
            Ok::<_, ()>(())
        });
        assert_eq!(told, Ok(true));
        process(&dir, 73, 1, "stubborn");
        assert_eq!(end(&[73], &proc, Duration::from_millis(30), |_| Ok::<_, ()>(())), Ok(false));
        assert_eq!(end(&[73], &proc, Duration::from_secs(9), |_| Err("no kill")), Err("no kill"));
        assert_eq!(end::<()>(&[], &proc, Duration::ZERO, |_| panic!("nobody to tell")), Ok(true));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_real_program_ends_when_it_is_told() {
        let mut child = std::process::Command::new("sleep").arg("60").spawn().unwrap();
        let pid = child.id() as i32;
        let reaper = std::thread::spawn(move || child.wait().unwrap());
        let kill = |argv: &[String]| std::process::Command::new(&argv[0]).args(&argv[1..]).status().map(|_| ());
        assert!(end(&[pid], Path::new("/proc"), Duration::from_secs(5), kill).unwrap());
        assert!(!reaper.join().unwrap().success());
    }

    #[test]
    fn warnings_come_from_names_the_lock_and_half_files() {
        let dir = folder("warn");
        let look = || warnings_in(&dir.join("proc"), &dir.join("db.lck"), &dir.join("down"));
        process(&dir, 5, 1, "yayabc");
        fs::write(dir.join("down/party.txt"), "").unwrap();
        assert_eq!(look(), []);
        fs::write(dir.join("down/a.iso.part"), "").unwrap();
        assert_eq!(look(), [Warning::Download]);
        fs::write(dir.join("db.lck"), "").unwrap();
        assert_eq!(look(), [Warning::PackageManager, Warning::Download]);
        fs::remove_file(dir.join("db.lck")).unwrap();
        fs::remove_file(dir.join("down/a.iso.part")).unwrap();
        process(&dir, 6, 1, "yay");
        process(&dir, 7, 1, "yt-dlp");
        assert_eq!(look(), [Warning::PackageManager, Warning::Download]);
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(look(), []);
    }

    #[test]
    fn the_menu_reads_as_the_design_has_it() {
        let names: Vec<_> = Action::ALL.iter().map(|a| a.name()).collect();
        assert_eq!(names, ["lock", "sleep", "log out", "restart", "shut down"]);
        assert_eq!(Action::ShutDown.sub(), "unsaved work is lost");
        assert!(Action::ALL.iter().all(|a| a.sub() == a.sub().to_lowercase() && !a.sub().is_empty()));
    }

    #[test]
    fn an_action_reaches_the_runner_and_nothing_else() {
        let mut ran = Vec::new();
        for action in Action::ALL {
            action.run(ConfigProvider::Lua, |argv| Ok::<_, ()>(ran.push(argv.join(" ")))).unwrap();
        }
        assert_eq!(
            ran,
            ["loginctl lock-session", "systemctl suspend", "hyprctl dispatch hl.dsp.exit()", "systemctl reboot", "systemctl poweroff"]
        );
    }

    #[test]
    fn logging_out_is_written_for_the_hyprland_that_runs() {
        assert_eq!(Action::LogOut.command(ConfigProvider::Legacy), ["hyprctl", "dispatch", "exit"]);
        assert_eq!(Action::Sleep.command(ConfigProvider::Legacy), Action::Sleep.command(ConfigProvider::Lua));
    }

    #[test]
    fn a_runner_that_fails_says_so() {
        assert_eq!(Action::Lock.run(ConfigProvider::Lua, |_| Err("no loginctl")), Err("no loginctl"));
    }
}

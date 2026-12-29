//! What the quit menu and `hyprshellctl session` do to the session, each as
//! the command it runs, and what would stop halfway. Nothing here runs anything
//! by itself: every command goes to whoever is given as runner.
//!
//! **The windows' programs end first** ([`programs`], [`end`]) when the
//! session does. Hyprland's exit takes the display away from under them, and
//! systemd signals them and Hyprland in the same moment, because both are in
//! one session scope. A browser that loses its display that way crashes and
//! says so at the next start. SIGTERM lets each program put away what it has;
//! asking the windows to close would leave the session with only the last
//! window of a browser, and stop at every terminal that asks back.

use crate::hypr::ConfigProvider;
use crate::system::parse_stat;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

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
    /// Hyprland's exit and nothing before it: for when logging out hangs.
    Kill,
}

impl Action {
    /// In the order of the menu, the harmless one first.
    pub const ALL: [Action; 8] = [
        Action::Lock,
        Action::Sleep,
        Action::Hibernate,
        Action::LogOut,
        Action::Restart,
        Action::Firmware,
        Action::ShutDown,
        Action::Kill,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Action::Lock => "lock",
            Action::Sleep => "sleep",
            Action::Hibernate => "hibernate",
            Action::LogOut => "log out",
            Action::Restart => "restart",
            Action::Firmware => "firmware",
            Action::ShutDown => "shut down",
            Action::Kill => "kill hyprland",
        }
    }

    /// The fact that changes the decision.
    pub fn sub(self) -> &'static str {
        match self {
            Action::Lock => "everything keeps running",
            Action::Sleep => "windows stay where they are",
            Action::Hibernate => "off, windows come back",
            Action::LogOut | Action::Restart => "every window closes",
            Action::Firmware => "restarts into the bios setup",
            Action::ShutDown => "unsaved work is lost",
            // There is no room for more beside this name.
            Action::Kill => "at once",
        }
    }

    /// The programs are ended before it, and it may ask first.
    pub fn ends(self) -> bool {
        matches!(self, Action::LogOut | Action::Restart | Action::ShutDown | Action::Firmware)
    }

    /// Whoever wakes the machine must find it locked.
    pub fn locks_first(self) -> bool {
        matches!(self, Action::Sleep | Action::Hibernate)
    }

    /// The lock is this same program in a process of its own; by this path it
    /// is found also after an update has replaced the file.
    /// Logging out ends the Hyprland the shell belongs to and no other.
    pub fn command(self, provider: ConfigProvider) -> &'static [&'static str] {
        match (self, provider) {
            (Action::Lock, _) => &["/proc/self/exe", "lock"],
            (Action::Sleep, _) => &["systemctl", "suspend"],
            (Action::LogOut | Action::Kill, ConfigProvider::Lua) => &["hyprctl", "dispatch", "hl.dsp.exit()"],
            (Action::LogOut | Action::Kill, ConfigProvider::Legacy) => &["hyprctl", "dispatch", "exit"],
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

/// Start the lock unless the session is locked already, and wait until it is,
/// for `at_most` that long. `false` when it is still open. Blocking.
pub fn lock_first<E>(locked: impl Fn() -> bool, at_most: Duration, runner: impl FnOnce(&[String]) -> Result<(), E>) -> Result<bool, E> {
    if locked() {
        return Ok(true);
    }
    Action::Lock.run(ConfigProvider::default(), runner)?;
    let start = Instant::now();
    while !locked() {
        if start.elapsed() >= at_most {
            return Ok(false);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Ok(true)
}

/// Programs that would stop halfway if the session ended now, by name, as far
/// as the shell can tell by itself; [`crate::logind`] knows of others.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Running {
    pub package: Option<String>,
    pub download: Option<String>,
}

/// Looked for as Quickshell did, by the names of the programs that run,
/// pacman's lock, and half files in the downloads; without curl, which scripts
/// start all the time. Blocking.
pub fn running() -> Running {
    let downloads = std::env::home_dir().unwrap_or_default().join("Downloads");
    running_in(Path::new("/proc"), &pacman_lock(), &downloads)
}

/// There while pacman changes something. A dry run looks into its folder of
/// stand-ins, if it has one.
pub fn pacman_lock() -> PathBuf {
    match std::env::var_os("HYPRSHELL_FAKES").filter(|_| crate::control::dry_run()) {
        Some(fakes) => PathBuf::from(fakes).join("db.lck"),
        None => "/var/lib/pacman/db.lck".into(),
    }
}

fn running_in(proc: &Path, lock: &Path, downloads: &Path) -> Running {
    const MANAGERS: [&str; 12] = ["yay", "paru", "dnf", "zypper", "apt", "apx", "xbps", "snap", "apk", "yum", "epsi", "pikman"];
    const LOADERS: [&str; 3] = ["wget", "aria2c", "yt-dlp"];
    let list = |dir: &Path| fs::read_dir(dir).into_iter().flatten().flatten().collect::<Vec<_>>();
    let names: Vec<String> = list(proc)
        .iter()
        .filter(|e| e.file_name().as_encoded_bytes()[0].is_ascii_digit())
        .filter_map(|e| fs::read_to_string(e.path().join("comm")).ok())
        .collect();
    let runs = |which: &[&str]| names.iter().map(|name| name.trim_end()).find(|name| which.contains(name)).map(String::from);
    // One that nobody writes to any more was left behind.
    let half = |e: &fs::DirEntry| {
        let written = || e.metadata().and_then(|m| m.modified()).ok()?.elapsed().ok();
        e.path().extension().is_some_and(|x| x == "crdownload" || x == "part") && written().is_none_or(|ago| ago < Duration::from_secs(60))
    };
    Running {
        package: runs(&MANAGERS).or_else(|| lock.exists().then(|| "pacman".into())),
        download: runs(&LOADERS).or_else(|| list(downloads).iter().any(half).then(|| "download".into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;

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
    fn what_ends_every_program_asks_and_what_sleeps_locks_first() {
        let which = |of: fn(Action) -> bool| Action::ALL.into_iter().filter(|a| of(*a)).collect::<Vec<_>>();
        assert_eq!(which(Action::ends), [Action::LogOut, Action::Restart, Action::Firmware, Action::ShutDown]);
        assert_eq!(which(Action::locks_first), [Action::Sleep, Action::Hibernate]);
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
    fn what_runs_is_named_after_the_program() {
        let dir = folder("runs");
        let look = || running_in(&dir.join("proc"), &dir.join("db.lck"), &dir.join("down"));
        let runs = |package: Option<&str>, download: Option<&str>| Running { package: package.map(String::from), download: download.map(String::from) };
        process(&dir, 5, 1, "yayabc");
        // Scripts ask one thing with it and it is gone again.
        process(&dir, 8, 1, "curl");
        fs::write(dir.join("down/party.txt"), "").unwrap();
        assert_eq!(look(), runs(None, None));
        fs::write(dir.join("down/a.iso.part"), "").unwrap();
        assert_eq!(look(), runs(None, Some("download")));
        // Left behind by a download that failed some day.
        let old = SystemTime::now() - Duration::from_secs(3600);
        fs::File::options().write(true).open(dir.join("down/a.iso.part")).unwrap().set_modified(old).unwrap();
        assert_eq!(look(), runs(None, None));
        fs::write(dir.join("db.lck"), "").unwrap();
        assert_eq!(look(), runs(Some("pacman"), None));
        process(&dir, 6, 1, "yay");
        process(&dir, 7, 1, "yt-dlp");
        assert_eq!(look(), runs(Some("yay"), Some("yt-dlp")));
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(look(), runs(None, None));
    }

    #[test]
    fn the_menu_reads_as_the_design_has_it() {
        let menu: Vec<_> = Action::ALL.iter().map(|a| (a.name(), a.sub())).collect();
        assert_eq!(
            menu,
            [
                ("lock", "everything keeps running"),
                ("sleep", "windows stay where they are"),
                ("hibernate", "off, windows come back"),
                ("log out", "every window closes"),
                ("restart", "every window closes"),
                ("firmware", "restarts into the bios setup"),
                ("shut down", "unsaved work is lost"),
                ("kill hyprland", "at once"),
            ]
        );
    }

    #[test]
    fn an_action_reaches_the_runner_and_nothing_else() {
        let mut ran = Vec::new();
        for action in Action::ALL {
            action.run(ConfigProvider::Lua, |argv| Ok::<_, ()>(ran.push(argv.join(" ")))).unwrap();
        }
        assert_eq!(
            ran,
            [
                "/proc/self/exe lock",
                "systemctl suspend",
                "systemctl hibernate",
                "hyprctl dispatch hl.dsp.exit()",
                "systemctl reboot",
                "systemctl reboot --firmware-setup",
                "systemctl poweroff",
                "hyprctl dispatch hl.dsp.exit()"
            ]
        );
    }

    #[test]
    fn the_lock_is_this_same_program() {
        use std::os::unix::process::CommandExt;
        let program = Action::Lock.command(ConfigProvider::Lua)[0];
        let out = std::process::Command::new(program).args(["--list", "this_same_program"]).process_group(0).output().unwrap();
        assert!(String::from_utf8_lossy(&out.stdout).contains("the_lock_is_this_same_program"));
    }

    #[test]
    fn logging_out_is_written_for_the_hyprland_that_runs() {
        assert_eq!(Action::LogOut.command(ConfigProvider::Legacy), ["hyprctl", "dispatch", "exit"]);
        assert_eq!(Action::Sleep.command(ConfigProvider::Legacy), Action::Sleep.command(ConfigProvider::Lua));
    }

    #[test]
    fn the_lock_is_started_once_and_waited_for() {
        let (asked, ran) = (std::cell::Cell::new(0), std::cell::RefCell::new(Vec::new()));
        let run = |argv: &[String]| Ok::<_, &str>(ran.borrow_mut().push(argv.join(" ")));
        let after = |n: u32| {
            asked.set(0);
            let asked = &asked;
            move || {
                asked.set(asked.get() + 1);
                asked.get() > n
            }
        };
        assert_eq!(lock_first(after(0), Duration::from_secs(5), run), Ok(true));
        assert!(ran.borrow().is_empty(), "it was locked already");
        assert_eq!(lock_first(after(2), Duration::from_secs(5), run), Ok(true));
        assert_eq!(*ran.borrow(), ["/proc/self/exe lock"]);
        assert_eq!(lock_first(|| false, Duration::from_millis(30), run), Ok(false));
        assert_eq!(lock_first(|| false, Duration::from_secs(9), |_| Err("no lock")), Err("no lock"));
    }

    #[test]
    fn a_runner_that_fails_says_so() {
        assert_eq!(Action::Lock.run(ConfigProvider::Lua, |_| Err("no loginctl")), Err("no loginctl"));
    }
}

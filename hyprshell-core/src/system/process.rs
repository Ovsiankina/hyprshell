//! The process list from `/proc`: one `stat` per process and tick. Names,
//! arguments and users are read once and shared, so a tick copies no text.
//! Fields are in `man 5 proc_pid_stat`.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Running,
    Sleeping,
    /// Uninterruptible: on a disk, usually.
    Waiting,
    Stopped,
    /// Ended, and its parent has not looked yet.
    Zombie,
    /// A kernel thread with nothing to do.
    Idle,
    Unknown,
}

impl State {
    fn new(letter: char) -> State {
        match letter {
            'R' => State::Running,
            'S' => State::Sleeping,
            'D' => State::Waiting,
            'T' | 't' => State::Stopped,
            'Z' => State::Zombie,
            'I' => State::Idle,
            _ => State::Unknown,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            State::Running => "running",
            State::Sleeping => "sleeping",
            State::Waiting => "waiting",
            State::Stopped => "stopped",
            State::Zombie => "zombie",
            State::Idle => "idle",
            State::Unknown => "unknown",
        }
    }
}

/// One row, and the detail under the list when it is the selected one.
#[derive(Clone, PartialEq, Debug)]
pub struct Process {
    pub pid: i32,
    /// When it started, in clock ticks since boot. With the pid it names one
    /// process for good; a pid alone is used again.
    pub start: u64,
    pub name: Arc<str>,
    /// The arguments, without the program. Empty for a kernel thread.
    pub command: Arc<str>,
    pub user: Arc<str>,
    pub threads: u32,
    /// Resident, in bytes.
    pub memory: u64,
    /// Percent of the whole machine. `None` on the first sample.
    /// [`Table::cpu`](super::Table::cpu) gives the number to write.
    pub cpu: Option<f32>,
    /// 0 when it has none.
    pub parent: i32,
    pub nice: i32,
    pub state: State,
    /// Seconds since it started.
    pub age: u64,
}

/// What a row needs of `/proc/<pid>/stat`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Stat<'a> {
    /// The program's name, cut by the kernel at 15 bytes.
    pub comm: &'a str,
    pub state: char,
    pub parent: i32,
    /// User and system time of all its threads.
    pub ticks: u64,
    pub nice: i32,
    pub threads: u32,
    pub start: u64,
    pub pages: u64,
    /// Where its arguments are: another place after every `exec`. 0 for a
    /// process of someone else.
    pub arg_start: u64,
}

pub(crate) fn parse_stat(line: &str) -> Option<Stat<'_>> {
    // The name may hold anything, brackets too: it ends at the last one.
    let (open, close) = (line.find('(')?, line.rfind(')')?);
    let comm = line.get(open + 1..close)?;
    // The manual counts from 1, and 3 is the first field after the name.
    let mut fields = line[close + 1..].split_ascii_whitespace();
    let mut at = 3;
    let mut field = |n: usize| {
        let value = fields.nth(n - at);
        at = n + 1;
        value
    };
    Some(Stat {
        comm,
        state: field(3)?.chars().next()?,
        parent: field(4)?.parse().ok()?,
        ticks: field(14)?.parse::<u64>().ok()? + field(15)?.parse::<u64>().ok()?,
        nice: field(19)?.parse().ok()?,
        threads: field(20)?.parse().ok()?,
        start: field(22)?.parse().ok()?,
        pages: field(24)?.parse().ok()?,
        arg_start: field(48)?.parse().ok()?,
    })
}

/// The program's whole name and its arguments, from `comm` and `cmdline`.
fn name_and_command(comm: &str, cmdline: &[u8]) -> (String, String) {
    let text = String::from_utf8_lossy(cmdline);
    let text = text.trim_end_matches(['\0', ' ']);
    // Chromium and others write one string with spaces over their arguments.
    let (program, rest) = text.split_once(if text.contains('\0') { '\0' } else { ' ' }).unwrap_or((text, ""));
    let base = program.rsplit('/').next().unwrap_or(program);
    // `comm` is what the process calls itself, so it wins; the path only
    // completes it where the kernel cut it.
    let (name, command) = if base == comm || (comm.len() == 15 && base.starts_with(comm)) {
        (base, rest)
    } else {
        (comm, text)
    };
    (name.to_string(), command.replace(|c: char| c.is_control(), " "))
}

/// The counters a load needs, and which process they belong to.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Seen {
    start: u64,
    ticks: u64,
}

/// Percent of the machine since the last tick, in which all its threads
/// together had `total` clock ticks. A process that was not there spent all
/// its time since.
fn share(before: Option<&Seen>, now: &Seen, total: u64) -> Option<f32> {
    let before = before.filter(|b| b.start == now.start).map_or(0, |b| b.ticks);
    let spent = now.ticks.saturating_sub(before);
    (total > 0).then(|| (100.0 * spent as f64 / total as f64).min(100.0) as f32)
}

// shortcut: only /etc/passwd. Users from systemd-homed or ldap show their
// number; ask `getent` when someone has them.
pub(crate) fn parse_passwd(text: &str) -> HashMap<u32, Arc<str>> {
    let user = |line: &str| {
        let mut fields = line.split(':');
        let name = fields.next()?;
        Some((fields.nth(1)?.parse().ok()?, name.into()))
    };
    text.lines().filter_map(user).collect()
}

/// `/proc/<pid>/io`: bytes read from and written to storage since it started.
fn parse_io(text: &str) -> Option<(u64, u64)> {
    let get = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)?.trim().parse().ok());
    Some((get("read_bytes:")?, get("write_bytes:")?))
}

/// What is kept of a process between two ticks.
#[derive(Debug)]
struct Known {
    seen: Seen,
    arg_start: u64,
    comm: Box<str>,
    name: Arc<str>,
    command: Arc<str>,
}

/// More arguments than this are not shown, searched or read.
const CMDLINE_MAX: u64 = 1024;

#[derive(Debug)]
pub(super) struct Scanner {
    proc: PathBuf,
    users: HashMap<u32, Arc<str>>,
    known: HashMap<i32, Known>,
    page: u64,
    ticks_per_second: f64,
}

impl Scanner {
    pub fn new(root: &Path) -> Scanner {
        Scanner {
            proc: root.join("proc"),
            users: parse_passwd(&fs::read_to_string(root.join("etc/passwd")).unwrap_or_default()),
            known: HashMap::new(),
            page: rustix::param::page_size() as u64,
            ticks_per_second: rustix::param::clock_ticks_per_second() as f64,
        }
    }

    /// Every process, in no order. `total` is what the machine's threads had
    /// together since the last scan, in clock ticks.
    pub fn scan(&mut self, total: Option<u64>, uptime: Option<f64>) -> Vec<Process> {
        let mut known = HashMap::with_capacity(self.known.len() + 16);
        let mut processes = Vec::with_capacity(self.known.len() + 16);
        // One `stat` is about 350 bytes; `read_to_string` would ask for the
        // size of each file and then read it twice.
        let mut buffer = [0; 1024];
        for entry in fs::read_dir(&self.proc).into_iter().flatten().flatten() {
            let Some(pid) = entry.file_name().to_str().and_then(|n| n.parse::<i32>().ok()) else { continue };
            let dir = entry.path();
            // A process may end at any moment in here. Then it has no row.
            let Ok(length) = File::open(dir.join("stat")).and_then(|mut f| f.read(&mut buffer)) else { continue };
            let line = String::from_utf8_lossy(&buffer[..length]);
            let (Some(stat), Ok(meta)) = (parse_stat(&line), entry.metadata()) else { continue };

            let seen = Seen { start: stat.start, ticks: stat.ticks };
            let before = self.known.remove(&pid);
            let cpu = total.and_then(|total| share(before.as_ref().map(|k| &k.seen), &seen, total));
            let same = |k: &Known| (k.seen.start, k.arg_start, &*k.comm) == (stat.start, stat.arg_start, stat.comm);
            let now = match before.filter(same) {
                Some(k) => Known { seen, ..k },
                None => {
                    let mut cmdline = Vec::new();
                    let _ = File::open(dir.join("cmdline")).and_then(|f| f.take(CMDLINE_MAX).read_to_end(&mut cmdline));
                    let (name, command) = name_and_command(stat.comm, &cmdline);
                    Known { seen, arg_start: stat.arg_start, comm: stat.comm.into(), name: name.into(), command: command.into() }
                }
            };
            processes.push(Process {
                pid,
                start: stat.start,
                name: now.name.clone(),
                command: now.command.clone(),
                user: self.users.entry(meta.uid()).or_insert_with(|| meta.uid().to_string().into()).clone(),
                threads: stat.threads,
                memory: stat.pages * self.page,
                cpu,
                parent: stat.parent,
                nice: stat.nice,
                state: State::new(stat.state),
                age: uptime.map_or(0, |up| (up - stat.start as f64 / self.ticks_per_second).max(0.0) as u64),
            });
            known.insert(pid, now);
        }
        self.known = known;
        processes
    }

    /// Bytes read and written by one process. `None` for one of another user.
    pub fn io(&self, pid: i32) -> Option<(u64, u64)> {
        parse_io(&fs::read_to_string(self.proc.join(format!("{pid}/io"))).ok()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAT: &str = "190683 (cat) R 190658 190656 190656 0 -1 4194304 91 0 0 0 7 5 0 0 20 0 3 0 3007547 6488064 957 \
                       18446744073709551615 94178487635968 94178487662513 140722400064400 0 0 0 0 0 0 0 0 0 17 20 0 0 0 0 0 \
                       94178487679472 94178487681252 94178727370752 140722400067436 140722400067456 140722400067456 \
                       140722400071659 0\n";

    #[test]
    fn parses_a_stat_line() {
        let stat = parse_stat(CAT).unwrap();
        assert_eq!(
            stat,
            Stat {
                comm: "cat",
                state: 'R',
                parent: 190658,
                ticks: 12,
                nice: 0,
                threads: 3,
                start: 3007547,
                pages: 957,
                arg_start: 140722400067436
            }
        );
    }

    #[test]
    fn a_name_may_hold_brackets_and_spaces() {
        let line = CAT.replace("(cat)", "(a) R 1 (b)");
        assert_eq!(parse_stat(&line).unwrap().comm, "a) R 1 (b");
        assert_eq!(parse_stat(&line).unwrap().parent, 190658);
    }

    #[test]
    fn a_broken_stat_line_is_none() {
        for line in ["", "12", "12 (x", "12 (x) R 1 2 3", ") ("] {
            assert_eq!(parse_stat(line), None, "{line:?}");
        }
    }

    #[test]
    fn the_command_is_what_follows_the_program() {
        let named = |comm, cmdline: &[u8]| name_and_command(comm, cmdline);
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(named("cargo", b"/usr/bin/cargo\0run\0-p\0x\0"), pair("cargo", "run -p x"));
        // A comm is cut at 15 bytes; the path has the whole name.
        assert_eq!(named("xdg-desktop-por", b"/usr/lib/xdg-desktop-portal\0"), pair("xdg-desktop-portal", ""));
        // The program renamed itself: show what was started.
        assert_eq!(named("systemd", b"/sbin/init\0"), pair("systemd", "/sbin/init"));
        // Chromium writes its whole title into one argument.
        assert_eq!(named("electron", b"/opt/x/electron --type=gpu --y\0\0\0"), pair("electron", "--type=gpu --y"));
        // Kernel threads have none.
        assert_eq!(named("kworker/0:1", b""), pair("kworker/0:1", ""));
        // A line break in an argument would break the row.
        assert_eq!(named("sh", b"sh\0-c\0a\nb\0"), pair("sh", "-c a b"));
    }

    #[test]
    fn cpu_is_the_share_of_the_whole_machine() {
        let seen = |start, ticks| Seen { start, ticks };
        // 24 threads, one second: 2400 ticks, one thread fully busy.
        assert_eq!(share(Some(&seen(5, 100)), &seen(5, 200), 2400), Some(100.0 / 24.0));
        // Born since the last tick, or the pid is another process now.
        assert_eq!(share(None, &seen(5, 24), 2400), Some(1.0));
        assert_eq!(share(Some(&seen(4, 900)), &seen(5, 24), 2400), Some(1.0));
        // The kernel can hand back less than before; that is no load.
        assert_eq!(share(Some(&seen(5, 24)), &seen(5, 23), 2400), Some(0.0));
        assert_eq!(share(None, &seen(5, 24), 0), None);
    }

    #[test]
    fn user_names_come_from_passwd() {
        let users = parse_passwd("root:x:0:0::/root:/bin/bash\n# x\nbroken\nann:x:1000:1000::/home/ann:/bin/zsh\n");
        assert_eq!(users.len(), 2);
        assert_eq!(&*users[&1000], "ann");
    }

    #[test]
    fn storage_traffic_of_one_process() {
        let io = "rchar: 9\nwchar: 9\nsyscr: 1\nsyscw: 1\nread_bytes: 4096\nwrite_bytes: 8192\ncancelled_write_bytes: 0\n";
        assert_eq!(parse_io(io), Some((4096, 8192)));
        assert_eq!(parse_io(""), None);
    }
}

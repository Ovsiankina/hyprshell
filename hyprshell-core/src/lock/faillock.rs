//! What pam_faillock knows about the tries: its rules in
//! `/etc/security/faillock.conf` and its record of failures in
//! `/run/faillock/<user>`, which the user may read. PAM itself answers a wrong
//! password and a locked account with the same code; this tells them apart.
//! Read only, never written.

use super::auth::{Outcome, Verdict, verdict};
use std::path::{Path, PathBuf};

pub const CONF: &str = "/etc/security/faillock.conf";
const DIR: &str = "/run/faillock";
/// `struct tally_data`: 52 bytes of source, a reserved and a status `u16`, the
/// time as `u64`.
const RECORD: usize = 64;
const VALID: u16 = 0x1;

/// The three numbers of faillock.conf that decide a lock-out.
// shortcut: arguments given to pam_faillock.so in a file under /etc/pam.d are
// not read; read them when a machine sets `deny` there.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Rules {
    /// So many failures lock the account; 0 never does.
    pub deny: u32,
    /// Failures count together when they are this close, in seconds.
    pub fail_interval: u64,
    /// Seconds until the account opens again; 0 is never.
    pub unlock_time: u64,
}

impl Default for Rules {
    /// What pam_faillock does without a file.
    fn default() -> Self {
        Self { deny: 3, fail_interval: 900, unlock_time: 600 }
    }
}

impl Rules {
    pub fn parse(text: &str) -> Rules {
        let mut rules = Rules::default();
        for line in text.lines() {
            let Some((key, value)) = line.split('#').next().unwrap_or("").split_once('=') else { continue };
            let value = value.trim();
            let number = if value == "never" { Some(0) } else { value.parse::<u64>().ok() };
            match (key.trim(), number) {
                ("deny", Some(n)) => rules.deny = n.min(u64::from(u32::MAX)) as u32,
                ("fail_interval", Some(n)) => rules.fail_interval = n,
                ("unlock_time", Some(n)) => rules.unlock_time = n,
                _ => {}
            }
        }
        rules
    }
}

/// The failures on record, counted as pam_faillock's `check_tally` does.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Tally {
    /// Failures within `fail_interval` of the last one.
    pub failures: u32,
    /// When the last one was, in seconds since 1970.
    pub latest: u64,
}

impl Tally {
    pub fn parse(bytes: &[u8], rules: &Rules) -> Tally {
        let times: Vec<u64> = bytes
            .chunks_exact(RECORD)
            .filter(|r| u16::from_ne_bytes([r[54], r[55]]) & VALID != 0)
            .map(|r| u64::from_ne_bytes(r[56..64].try_into().expect("eight bytes")))
            .collect();
        let latest = times.iter().copied().max().unwrap_or(0);
        let failures = times.iter().filter(|t| latest - **t < rules.fail_interval).count() as u32;
        Tally { failures, latest }
    }
}

/// Where the record of `user` is. `dir` in the file moves it.
fn record_of(user: &str, conf: &str) -> PathBuf {
    let dir = conf
        .lines()
        .filter_map(|l| l.split('#').next()?.split_once('='))
        .filter(|(key, _)| key.trim() == "dir")
        .map(|(_, value)| value.trim().to_string())
        .next_back()
        .unwrap_or_else(|| DIR.to_string());
    Path::new(&dir).join(user)
}

/// The failures of one user, and the rules they are counted by.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Record {
    pub file: PathBuf,
    pub rules: Rules,
}

impl Record {
    pub fn of(user: &str) -> Record {
        let conf = std::fs::read_to_string(CONF).unwrap_or_default();
        Record { file: record_of(user, &conf), rules: Rules::parse(&conf) }
    }

    /// As it is now. A file that is not there or cannot be read counts as
    /// empty: the tries are then not known.
    pub fn tally(&self) -> Tally {
        std::fs::read(&self.file).map(|bytes| Tally::parse(&bytes, &self.rules)).unwrap_or_default()
    }

    /// The account takes no password at `now`, in seconds since 1970.
    pub fn blocks(&self, now: u64) -> bool {
        matches!(verdict(Outcome::AuthError, &self.rules, &self.tally(), now), Verdict::LockedOut { .. })
    }
}

/// The machine's rules and the user's record, as they are now.
pub fn read(user: &str) -> (Rules, Tally) {
    let record = Record::of(user);
    (record.rules, record.tally())
}

/// Tries before the account is locked, just after a wrong password; 0 when
/// that locked it. `None` when nobody knows.
pub fn left(user: &str) -> Option<u32> {
    let (rules, tally) = read(user);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    match verdict(Outcome::AuthError, &rules, &tally, now) {
        Verdict::Wrong { left } => left,
        _ => Some(0),
    }
}

//! NOT A LOCK. What stands in for PAM in a build with the feature
//! `lock-stand-in-that-protects-nothing`: one fixed word opens it. It exists
//! so that a bench can lock and unlock a nested compositor without ever
//! asking PAM, where three misses would lock the real account. `main` lets
//! such a build start only where the bench's marker names the compositor.

use hyprshell_core::lock::faillock::{Record, Rules};
use hyprshell_core::lock::{Authenticator, Password, Verdict};
use std::sync::Mutex;
use std::time::Duration;

/// The word that opens it.
const WORD: &str = "slate";
/// This one makes the check itself fail.
const BROKEN: &str = "broken";
/// As pam_faillock's `deny`.
const TRIES: u32 = 3;
/// How long the third miss locks. Short: somebody watches a bench.
const WAIT_S: u64 = 8;
/// A check takes time, so that the shiver can be seen.
const THINKS: Duration = Duration::from_millis(400);

/// Names a file in the format of faillock's.
const RECORD: &str = "HYPRSHELL_LOCK_RECORD";

#[derive(Default)]
pub struct StandIn {
    misses: Mutex<u32>,
}

impl Authenticator for StandIn {
    /// Never faillock's own: a file written for the bench, or none.
    fn record(&self) -> Option<Record> {
        Some(Record { file: std::env::var_os(RECORD)?.into(), rules: Rules::default() })
    }

    fn check(&self, password: Password) -> Verdict {
        std::thread::sleep(THINKS);
        let mut misses = self.misses.lock().unwrap_or_else(|e| e.into_inner());
        match password.expose() {
            WORD => {
                *misses = 0;
                Verdict::Right
            }
            BROKEN => Verdict::Failed,
            _ => {
                *misses += 1;
                match TRIES - *misses {
                    0 => {
                        *misses = 0;
                        Verdict::LockedOut { secs: Some(WAIT_S) }
                    }
                    left => Verdict::Wrong { left: Some(left) },
                }
            }
        }
    }
}

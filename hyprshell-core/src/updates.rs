//! Pending package updates for the bar: two counts, pacman and aur, never a
//! sum. `checkupdates` (pacman-contrib) and `yay -Qua` print one package per
//! line. Both fetch from the network, so the shell runs [`Updates::check`] on
//! a worker thread when [`next`] says: a moment after the start, then on a long
//! timer, and after pacman changed something.

use crate::control::stand_in;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// After the start of the shell, and after pacman's last change.
pub const SOON: Duration = Duration::from_secs(10);
/// When neither count came, as before the network is up.
const AGAIN: Duration = Duration::from_secs(300);

/// When to count next, from when it was last done and what came of it.
pub fn next(last: Option<(Instant, Updates)>, every: Duration, now: Instant) -> Instant {
    match last {
        None => now + SOON,
        Some((at, Updates { pacman: None, aur: None })) => at + every.min(AGAIN),
        Some((at, _)) => at + every,
    }
}

/// `None` means not known: the program is missing or it failed. Never shown
/// as zero.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Updates {
    pub pacman: Option<u32>,
    pub aur: Option<u32>,
}

/// What `wc -l` would say, without counting blank lines.
pub fn count_lines(output: &str) -> u32 {
    output.lines().filter(|l| !l.trim().is_empty()).count() as u32
}

/// `checkupdates`: 0 with a package per line, 2 with nothing to update, 1
/// when it could not fetch (pacman-contrib 1.13.1, read from the script).
pub fn pacman_count(code: Option<i32>, stdout: &str) -> Option<u32> {
    match code {
        Some(0) => Some(count_lines(stdout)),
        Some(2) => Some(0),
        _ => None,
    }
}

/// `yay -Qua`: 0 with a package per line. With nothing to update yay exits 1
/// and prints nothing, like `pacman -Qu`; a failure also exits 1 but says why
/// on stderr.
pub fn aur_count(code: Option<i32>, stdout: &str, stderr: &str) -> Option<u32> {
    match code {
        Some(0) => Some(count_lines(stdout)),
        Some(1) if stdout.trim().is_empty() && stderr.trim().is_empty() => Some(0),
        _ => None,
    }
}

/// What a finished command left: exit code, stdout, stderr. `None` when it
/// could not be started.
fn run(program: &str, args: &[&str]) -> Option<(Option<i32>, String, String)> {
    // `timeout` ends a download that hangs (exit 124, which counts as no
    // answer), so one dead network does not stop the counter for good. Nobody
    // waits for the number: everything else goes first.
    match Command::new("nice").args(["-n", "19", "timeout", "300", &stand_in(program)?]).args(args).stdin(Stdio::null()).output() {
        Ok(out) => Some((
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )),
        Err(e) => {
            tracing::debug!("cannot run {program}: {e}");
            None
        }
    }
}

/// What a click on the bar's cell opens, as in Quickshell: everything, or
/// with the other button what pacman has.
pub fn upgrade(everything: bool) -> Vec<String> {
    let line = if everything { "yay -Syu" } else { "sudo pacman -Syu" };
    ["kitty", "-1", "zsh", "-lc", line].map(String::from).to_vec()
}

impl Updates {
    /// Runs `checkupdates`, then `yay -Qua`, and waits for both: seconds, and
    /// network. Blocking; call it from a worker thread.
    pub fn check() -> Self {
        Self {
            pacman: run("checkupdates", &[]).and_then(|(code, out, _)| pacman_count(code, &out)),
            aur: run("yay", &["-Qua"]).and_then(|(code, out, err)| aur_count(code, &out, &err)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // First lines of what the two commands printed here on 2026-12-28 (yay
    // 13.1.1), package names replaced.
    const CHECKUPDATES: &str = "alpha 1.6.6-2 -> 1.6.6-3\nbeta 1:2024.10.16-4 -> 1:2026.11.11-1\ngamma 3.3.22-1 -> 3.3.23-1\n";
    const YAY: &str = "alpha-bin 2.2.1-1 -> 2.2.3-1 [1d8h]\nbeta-git 1:3.91.1-2 -> 1:3.91.1-3 [19h17m]\n";

    #[test]
    fn counts_one_package_per_line() {
        assert_eq!(count_lines(CHECKUPDATES), 3);
        assert_eq!(count_lines(YAY), 2);
        assert_eq!(count_lines(""), 0);
    }

    #[test]
    fn a_last_line_without_newline_counts_and_blank_lines_do_not() {
        assert_eq!(count_lines("alpha 1 -> 2\n\nbeta 1 -> 2"), 2);
    }

    #[test]
    fn checkupdates_counts_on_success() {
        assert_eq!(pacman_count(Some(0), CHECKUPDATES), Some(3));
    }

    #[test]
    fn checkupdates_exit_2_is_nothing_to_update() {
        assert_eq!(pacman_count(Some(2), ""), Some(0));
    }

    #[test]
    fn checkupdates_failure_is_unknown_not_zero() {
        assert_eq!(pacman_count(Some(1), ""), None);
        // Killed by a signal: no exit code.
        assert_eq!(pacman_count(None, CHECKUPDATES), None);
    }

    #[test]
    fn yay_counts_on_success() {
        assert_eq!(aur_count(Some(0), YAY, ""), Some(2));
    }

    #[test]
    fn yay_silent_exit_1_is_nothing_to_update() {
        assert_eq!(aur_count(Some(1), "", ""), Some(0));
    }

    #[test]
    fn yay_exit_1_with_a_message_is_unknown() {
        assert_eq!(aur_count(Some(1), "", " -> request failed: dial tcp: lookup failed\n"), None);
        assert_eq!(aur_count(None, "", ""), None);
    }

    #[test]
    fn it_counts_soon_after_the_start_and_then_once_a_period() {
        let (now, hour) = (Instant::now(), Duration::from_secs(3600));
        let known = Updates { pacman: Some(0), aur: None };
        assert_eq!(next(None, hour, now), now + SOON);
        // The bar shown again or a config read again does not count anew.
        assert_eq!(next(Some((now, known)), hour, now + SOON), now + hour);
        assert_eq!(next(Some((now, Updates::default())), hour, now), now + AGAIN, "the network was not up yet");
        assert_eq!(next(Some((now, Updates::default())), SOON, now), now + SOON);
    }

    #[test]
    fn a_missing_program_is_unknown() {
        // `timeout` reports 127 for it, and `nice` passes that on; neither counter reads that as a number.
        let (code, out, err) = run("hyprshell-test-no-such-program", &[]).unwrap();
        assert_eq!((pacman_count(code, &out), aur_count(code, &out, &err)), (None, None));
    }
}

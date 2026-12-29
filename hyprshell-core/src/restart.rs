//! The shell starting itself anew, in the place of the running one.

use crate::state::State;
use rustix::process::{Pid, WaitOptions, waitpid};
use std::os::unix::process::CommandExt;

impl State {
    /// What would be lost if the shell started anew now, in words for a card.
    pub fn restart_waits_for(&self) -> Option<&'static str> {
        let typed_in_run = self.run.as_ref().is_some_and(|r| r.open && !r.text.trim().is_empty() && r.text != self.run_last);
        let password = self.controls.menu.as_ref().is_some_and(|m| m.password_typed());
        [
            (self.auth_open(), "a program asks for your password"),
            (self.recording(), "a video is being recorded"),
            (self.snip.as_ref().is_some_and(|s| s.is_drawing()), "a picture is drawn on and not saved"),
            (self.snip.as_ref().is_some_and(|s| s.scrolling().is_some()), "a page is on its way into a picture"),
            (!self.pins.is_empty(), "a pinned picture is saved nowhere"),
            (self.ask.busy(), "an answer is being written in ask"),
            (!self.ask.proposals().is_empty(), "ask waits for your yes or no"),
            (self.ask.can_send(), "a question in ask is not sent yet"),
            (typed_in_run, "something is typed in run"),
            (!self.draft.trim().is_empty(), "a task is typed and not added"),
            (password, "a password is half typed"),
            (self.color.as_ref().is_some_and(|c| c.typing()), "a color is half typed"),
            // What it took is known to this process alone.
            (self.game_mode.on, "game mode is on, and only this shell can give back what it took"),
        ]
        .into_iter()
        .find_map(|(waits, why)| waits.then_some(why))
    }
}

/// The program this one was started as, looked up anew, with the same
/// arguments and environment and the same pid. Comes back only when it failed.
/// Not `/proc/self/exe`: that is the old file after an update.
pub fn anew() -> std::io::Error {
    let mut args = std::env::args_os();
    let program = args.next().unwrap_or_else(|| "hyprshell".into());
    std::process::Command::new(program).args(args).exec()
}

/// Whatever the shell before this one had started is still a child of this
/// process, and somebody has to wait for it. Call it on the first thread,
/// before it starts anything.
pub fn adopt() -> Vec<std::thread::JoinHandle<()>> {
    let children = std::fs::read_to_string("/proc/thread-self/children").unwrap_or_default();
    let pids = children.split_whitespace().filter_map(|pid| Pid::from_raw(pid.parse().ok()?));
    pids.map(|pid| {
        std::thread::spawn(move || {
            let _ = waitpid(Some(pid), WaitOptions::empty());
        })
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::ClockTime;
    use crate::config::Config;
    use crate::controls::Tile;

    fn state() -> State {
        let date = chrono::NaiveDate::from_ymd_opt(2026, 12, 28).unwrap();
        let mut s = State::new(Config::default(), ClockTime::hms(10, 9, 30), date);
        s.monitor_added("DP-2", (1920, 1080));
        s
    }

    #[test]
    fn what_is_half_done_keeps_the_shell_from_starting_anew() {
        let why = |change: fn(&mut State)| {
            let mut s = state();
            assert_eq!(s.restart_waits_for(), None);
            change(&mut s);
            s.restart_waits_for()
        };
        assert_eq!(why(|s| s.ask.field = "why".into()), Some("a question in ask is not sent yet"));
        assert_eq!(why(|s| s.draft = "milk".into()), Some("a task is typed and not added"));
        assert_eq!(why(|s| drop(s.press_tile(Tile::GameMode))).map(|w| &w[..15]), Some("game mode is on"));
        assert_eq!(
            why(|s| {
                s.ask.field = "why".into();
                let config = s.config.clone();
                s.ask.send(&[], &config);
            }),
            Some("an answer is being written in ask"),
        );
    }

    #[test]
    fn the_search_run_opens_with_is_nothing_half_typed() {
        let mut s = state();
        s.run_last = "kitty".into();
        s.open_run(&[crate::hypr::Monitor { name: "DP-2".into(), focused: true, ..Default::default() }], &[]);
        assert_eq!(s.restart_waits_for(), None);
        s.run.as_mut().unwrap().text = "kitty a".into();
        assert_eq!(s.restart_waits_for(), Some("something is typed in run"));
    }

    #[test]
    fn a_child_from_before_is_waited_for() {
        #[allow(clippy::zombie_processes)] // that is the point
        let pid = std::process::Command::new("true").spawn().unwrap().id();
        for waits in adopt() {
            waits.join().unwrap();
        }
        assert!(!std::path::Path::new(&format!("/proc/{pid}")).exists());
    }
}

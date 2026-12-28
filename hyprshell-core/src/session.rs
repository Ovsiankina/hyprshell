//! What the quit menu does to the session: the five things David's old
//! shell offered, each as the command it runs. Nothing here runs anything by
//! itself: `Action::run` hands the command to whoever is given as runner.

use crate::hypr::ConfigProvider;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Lock,
    Sleep,
    LogOut,
    Restart,
    ShutDown,
}

impl Action {
    /// In the order of the menu, the harmless one first.
    pub const ALL: [Action; 5] = [Action::Lock, Action::Sleep, Action::LogOut, Action::Restart, Action::ShutDown];

    pub fn name(self) -> &'static str {
        match self {
            Action::Lock => "lock",
            Action::Sleep => "sleep",
            Action::LogOut => "log out",
            Action::Restart => "restart",
            Action::ShutDown => "shut down",
        }
    }

    /// The fact that changes the decision.
    pub fn sub(self) -> &'static str {
        match self {
            Action::Lock => "everything keeps running",
            Action::Sleep => "windows stay where they are",
            Action::LogOut | Action::Restart => "every window closes",
            Action::ShutDown => "unsaved work is lost",
        }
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
        }
    }

    /// Hand the command to `runner`: `apps::exec::spawn` in the shell, a
    /// fake in every test.
    pub fn run<E>(self, provider: ConfigProvider, runner: impl FnOnce(&[String]) -> Result<(), E>) -> Result<(), E> {
        let argv: Vec<String> = self.command(provider).iter().map(|s| s.to_string()).collect();
        runner(&argv)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

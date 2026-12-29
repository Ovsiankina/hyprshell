//! What a test bench may do to the machine it runs on: read it. With
//! `HYPRSHELL_DRY_RUN` set the shell uses [`Dry`] in the place of
//! [`System`](super::System): a command that would change something is logged,
//! not run. `HYPRSHELL_FAKES` names a folder of stand-ins; a program that is
//! in it runs in the place of the real one, for reading and for writing.

use super::{RunError, Runner, System};
use std::path::PathBuf;
use std::sync::Arc;

pub fn dry_run() -> bool {
    std::env::var_os("HYPRSHELL_DRY_RUN").is_some()
}

/// The calls to the system bus have no stand-in here: a dry run makes them
/// only on a bus of its own.
pub fn bus_allowed() -> bool {
    !dry_run() || std::env::var_os("DBUS_SYSTEM_BUS_ADDRESS").is_some()
}

/// The same for the session bus. Its variable is set for everybody, so a dry
/// run looks at where it leads: never to the bus of the user's own session.
pub(crate) fn session_allowed() -> bool {
    !dry_run() || private(&std::env::var("DBUS_SESSION_BUS_ADDRESS").unwrap_or_default())
}

fn private(address: &str) -> bool {
    !address.is_empty() && !address.contains("/run/")
}

/// The machine, or in a dry run what may be done to it.
pub fn runner() -> Arc<dyn Runner> {
    if dry_run() { Arc::new(Dry::from_env()) } else { Arc::new(System) }
}

/// The program to start under this name: itself, or in a dry run its stand-in,
/// if it has one.
pub fn stand_in(program: &str) -> Option<String> {
    if dry_run() { Dry::from_env().fake(&[program]) } else { Some(program.into()) }
}

pub struct Dry {
    pub fakes: Option<PathBuf>,
}

impl Dry {
    pub fn from_env() -> Self {
        Self { fakes: std::env::var_os("HYPRSHELL_FAKES").map(PathBuf::from) }
    }

    pub(crate) fn fake(&self, argv: &[&str]) -> Option<String> {
        let path = self.fakes.as_ref()?.join(std::path::Path::new(argv.first()?).file_name()?);
        path.exists().then(|| path.to_string_lossy().into_owned())
    }
}

/// The commands of this module that change nothing.
fn reads(argv: &[&str]) -> bool {
    match argv {
        ["pactl", "-f", "json", "list" | "info"] => true,
        ["ddcutil", "detect" | "getvcp", ..] => true,
        ["brightnessctl", "--list", ..] | ["qalc", ..] => true,
        // A cover or the weather, from a stand-in.
        ["curl", .., url] => ["http://127.0.0.1:", "http://localhost:"].iter().any(|own| url.starts_with(own)),
        ["hyprctl", "hyprsunset", what @ ..] => {
            matches!(what, ["gamma"] | ["gamma", "max"] | ["temperature"] | ["identity", "get"])
        }
        _ => false,
    }
}

impl Runner for Dry {
    fn run(&self, argv: &[&str]) -> Result<String, RunError> {
        if let Some(fake) = self.fake(argv) {
            return System.run(&[&[fake.as_str()][..], &argv[1..]].concat());
        }
        if reads(argv) {
            return System.run(argv);
        }
        tracing::warn!("dry run, not run: {}", argv.join(" "));
        // What hyprsunset answers; the others say nothing.
        Ok("ok".into())
    }

    fn start(&self, argv: &[&str]) -> Result<(), RunError> {
        tracing::warn!("dry run, not started: {}", argv.join(" "));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control::{Node, Write, light::Via};

    #[test]
    fn a_dry_run_runs_no_command_that_changes_something() {
        for argv in [
            &["pactl", "-f", "json", "list"][..],
            &["ddcutil", "getvcp", "10", "--brief", "--bus", "9"],
            &["hyprctl", "hyprsunset", "gamma", "max"],
            &["curl", "--url", "http://127.0.0.1:8000/x"],
        ] {
            assert!(reads(argv), "{argv:?}");
        }
        for argv in [
            &["pactl", "set-sink-mute", "x", "1"][..],
            &["ddcutil", "setvcp", "10", "3"],
            &["brightnessctl", "--quiet", "set", "3"],
            &["hyprctl", "hyprsunset", "gamma", "80"],
            &["hyprctl", "hyprsunset", "identity"],
            &["hyprctl", "dispatch", "exit"],
            &["curl", "--url", "https://api.open-meteo.com/v1/forecast?latitude=1"],
            &["curl", "--url", "http://127.0.0.1.example.com/"],
        ] {
            assert!(!reads(argv), "{argv:?}");
        }
        // None of these programs exists under these names: running one fails.
        let dry = Dry { fakes: None };
        assert_eq!(dry.run(&["no-such-program", "x"]).as_deref(), Ok("ok"));
        assert!(Write::Light { via: Via::Ddc { bus: 99 }, raw: 1 }.apply(&dry).is_ok());
        assert!(Node::Output("nothing".into()).mute(&dry, true).is_ok());
    }

    #[test]
    fn the_session_bus_of_the_user_is_not_a_private_one() {
        assert!(private("unix:path=/tmp/dbus-6Dz1,guid=0"));
        for own in ["", "unix:path=/run/user/1000/bus", "unix:path=/run/user/1000/bus;unix:path=/tmp/x"] {
            assert!(!private(own), "{own:?}");
        }
    }

    #[test]
    fn a_stand_in_runs_in_the_place_of_the_program() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("hyprshell-fakes-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("ddcutil");
        std::fs::write(&path, "#!/bin/sh\necho \"fake $@\"\n").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        let dry = Dry { fakes: Some(dir.clone()) };
        let said = dry.run(&["ddcutil", "setvcp", "10"]);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(said.as_deref(), Ok("fake setvcp 10\n"));
        // Named by its path it is not the real one either.
        assert_eq!(dry.fake(&["/bin/sh"]), None);
    }
}

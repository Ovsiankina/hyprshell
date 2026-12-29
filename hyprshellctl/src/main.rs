//! `hyprshellctl <command>`: send one command to the running shell.

use hyprshell_core::ctl::{self, Command};
use hyprshell_core::health;
use std::io::Write;
use std::process::ExitCode;
use std::time::Duration;

/// The shell answers at once. One that does not in this time hangs.
const WAIT: Duration = Duration::from_secs(10);

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|word| word == Command::Keys.as_str()) {
        // Hyprland is asked from here: it works without the shell too.
        return print(hyprshell_core::keys::read().map(|sheet| sheet.filter(&args[1..].join(" ")).to_string()));
    }
    // Claude's tools: the `claude` program that answers in ask starts this one.
    if let [word, socket] = args.as_slice() && word == "tools" {
        return print(hyprshell_core::ask::carry(socket.as_ref()).map(|()| String::new()));
    }
    let mut command = match args.join(" ").parse::<Command>() {
        Ok(c) => c,
        Err(e) => return usage(&e),
    };
    if command == Command::Tray {
        // Read here: the shell hosts no tray until something shows one.
        return print(hyprshell_core::tray::snapshot());
    }
    if let Command::Healthcheck(full) = command {
        // The full one starts this program again, inside its hidden Hyprland.
        if full && !health::full::inside() {
            return match health::full::start() {
                Ok(true) => ExitCode::SUCCESS,
                Ok(false) => ExitCode::FAILURE,
                Err(e) => print(Err::<String, _>(e)),
            };
        }
        let report = if full { health::full::check() } else { Ok(health::check()) };
        let failed = report.as_ref().is_ok_and(|r| r.failed());
        let printed = print(report);
        return if failed { ExitCode::FAILURE } else { printed };
    }
    // The lock is a process of its own and does not need the shell: start
    // it from here, in place of this one, so that whoever waits for
    // `hyprshellctl lock` (hypridle) waits for the lock.
    if command == Command::Lock {
        use std::os::unix::process::CommandExt;
        let beside = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join("hyprshell"))).filter(|p| p.is_file());
        let error = std::process::Command::new(beside.unwrap_or_else(|| "hyprshell".into())).arg("lock").exec();
        eprintln!("hyprshellctl: cannot start hyprshell lock: {error}");
        return ExitCode::FAILURE;
    }
    if let Command::WallpaperPicture(path) = &mut command {
        // Looked at here, so that whoever typed it hears what is wrong.
        let whole = std::path::absolute(&path).map_err(|e| e.to_string());
        match whole.and_then(|whole| hyprshell_core::pictures::decode(&whole, (1, 1)).map(|_| whole)) {
            Ok(whole) => *path = whole,
            Err(e) => {
                eprintln!("hyprshellctl: {}: {e}", path.display());
                return ExitCode::FAILURE;
            }
        }
    }
    match command.line().and_then(|line| ctl::send(&line, WAIT)) {
        Ok(reply) if reply == ctl::reply_ok() => ExitCode::SUCCESS,
        Ok(reply) => {
            eprintln!("hyprshell: {reply}");
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("hyprshellctl: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Text on stdout. Whoever reads it may stop early, as `head` does.
fn print(text: Result<impl std::fmt::Display, impl std::fmt::Display>) -> ExitCode {
    match text {
        Ok(text) => {
            let _ = write!(std::io::stdout(), "{text}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("hyprshellctl: {e}");
            ExitCode::FAILURE
        }
    }
}

fn usage(problem: &str) -> ExitCode {
    eprintln!("hyprshellctl: {problem}");
    eprintln!("usage: hyprshellctl <{}>", Command::words());
    ExitCode::from(2)
}

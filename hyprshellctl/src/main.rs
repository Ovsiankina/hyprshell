//! `hyprshellctl <command>`: send one command to the running shell.

use hyprshell_core::ctl::{self, Command};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|word| word == Command::Keys.as_str()) {
        // Hyprland is asked from here: it works without the shell too.
        return print(hyprshell_core::keys::read().map(|sheet| sheet.filter(&args[1..].join(" ")).to_string()));
    }
    let command = match args.join(" ").parse::<Command>() {
        Ok(c) => c,
        Err(e) => return usage(&e),
    };
    if command == Command::Keyboard && !hyprshell_core::osk::shown() {
        return print(Err::<String, _>("the on-screen keyboard waits for its design: nothing draws its keys yet"));
    }
    if command == Command::Tray {
        // Read here: the shell hosts no tray until something shows one.
        return print(hyprshell_core::tray::snapshot());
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
    match send(command) {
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
fn print(text: Result<String, impl std::fmt::Display>) -> ExitCode {
    match text {
        Ok(text) => {
            let _ = std::io::stdout().write_all(text.as_bytes());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("hyprshellctl: {e}");
            ExitCode::FAILURE
        }
    }
}

fn send(command: Command) -> Result<String, String> {
    let path = ctl::socket_path().map_err(|e| e.to_string())?;
    let mut stream = UnixStream::connect(&path)
        .map_err(|e| format!("cannot connect to {}: {e} (is hyprshell running?)", path.display()))?;
    writeln!(stream, "{}", command.as_str()).map_err(|e| e.to_string())?;
    let mut reply = String::new();
    BufReader::new(stream).read_line(&mut reply).map_err(|e| e.to_string())?;
    Ok(reply.trim_end().to_string())
}

fn usage(problem: &str) -> ExitCode {
    eprintln!("hyprshellctl: {problem}");
    eprintln!("usage: hyprshellctl <{}>", Command::words());
    ExitCode::from(2)
}

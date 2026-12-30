//! The `Exec` key of a desktop entry, turned into an argv.
//!
//! Desktop Entry Specification 1.5, "The Exec key". Value escapes (`\s`, `\\`)
//! are already undone by the entry parser; this is the second level.

use super::App;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

#[derive(Clone, PartialEq, Eq, Debug, thiserror::Error)]
pub enum ExecError {
    #[error("the command line is empty")]
    Empty,
    #[error("a quote is never closed")]
    UnterminatedQuote,
}

/// Split an `Exec` line into arguments and drop every field code: the shell
/// launches an app with no file, and `%i`, `%c`, `%k` are dropped too.
///
/// Double quotes follow the spec. Single quotes and a bare backslash follow
/// the shell, as GLib does: files in the wild use them.
pub fn argv(exec: &str) -> Result<Vec<String>, ExecError> {
    let mut args = Vec::new();
    let mut arg = String::new();
    let mut quote = None;
    // An empty argument counts only when it was written as `""`, not when a
    // field code left it empty.
    let (mut quoted, mut code) = (false, false);
    let mut chars = exec.chars().peekable();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (None, ' ' | '\t') => {
                if !arg.is_empty() || (quoted && !code) {
                    args.push(std::mem::take(&mut arg));
                }
                (quoted, code) = (false, false);
            }
            (None, '"' | '\'') => (quote, quoted) = (Some(c), true),
            (Some(q), _) if c == q => quote = None,
            (_, '%') => match chars.next_if(|n| *n == '%' || n.is_ascii_alphabetic()) {
                Some('%') | None => arg.push('%'),
                Some(_) => code = true,
            },
            (Some('"'), '\\') => arg.push(chars.next_if(|n| matches!(n, '"' | '`' | '$' | '\\')).unwrap_or('\\')),
            (None, '\\') => arg.push(chars.next().unwrap_or('\\')),
            _ => arg.push(c),
        }
    }
    if quote.is_some() {
        return Err(ExecError::UnterminatedQuote);
    }
    if !arg.is_empty() || (quoted && !code) {
        args.push(arg);
    }
    if args.is_empty() { Err(ExecError::Empty) } else { Ok(args) }
}

#[derive(Debug, thiserror::Error)]
pub enum LaunchError {
    #[error(transparent)]
    Exec(#[from] ExecError),
    #[error("cannot start {program:?}: {source}")]
    Spawn {
        program: String,
        #[source]
        source: std::io::Error,
    },
}

/// The argv that starts `app`. An app that wants a terminal gets `terminal`
/// in front: an `Exec` style line that runs what follows it, such as
/// `kitty --`.
pub fn command_line(app: &App, terminal: &str) -> Result<Vec<String>, ExecError> {
    let own = argv(&app.exec)?;
    if !app.terminal {
        return Ok(own);
    }
    let mut line = argv(terminal)?;
    line.extend(own);
    Ok(line)
}

/// Start `app` so that it outlives the shell.
pub fn launch(app: &App, terminal: &str) -> Result<(), LaunchError> {
    spawn(&command_line(app, terminal)?)
}

/// The argv that runs what was typed with `sh -c`. `sudo` asks for a password,
/// so it gets `terminal`, which stays open on its output.
fn shell_line(text: &str, terminal: &str) -> Result<Vec<String>, ExecError> {
    if text.split_whitespace().next() != Some("sudo") {
        return Ok(vec!["sh".into(), "-c".into(), text.into()]);
    }
    terminal_line(text, terminal)
}

/// The argv that runs `text` in `terminal`, which stays open on its output.
fn terminal_line(text: &str, terminal: &str) -> Result<Vec<String>, ExecError> {
    let mut line = argv(terminal)?;
    line.extend(["sh".into(), "-c".into(), format!("{text}\nexec \"${{SHELL:-sh}}\"")]);
    Ok(line)
}

/// Run `text` in a terminal that stays open on its output.
pub fn run_in_terminal(text: &str, terminal: &str) -> Result<(), LaunchError> {
    spawn(&terminal_line(text, terminal)?)
}

/// Run what was typed so that it outlives the shell.
pub fn run_command(text: &str, terminal: &str) -> Result<(), LaunchError> {
    spawn(&shell_line(text, terminal)?)
}

/// Start `argv` with no terminal and in a process group of its own, so that
/// nothing sent to the shell reaches it and it lives on when the shell ends.
///
/// Everything the shell starts and lets go of starts here. In a dry run
/// nothing does: a bench must not lock or power off the machine it runs on,
/// or open a page in the user's browser.
pub fn spawn(argv: &[String]) -> Result<(), LaunchError> {
    let (program, args) = argv.split_first().ok_or(ExecError::Empty)?;
    if crate::control::dry_run() {
        tracing::warn!("dry run, not started: {argv:?}");
        return Ok(());
    }
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map_err(|source| LaunchError::Spawn { program: program.clone(), source })?;
    // Someone has to wait for it, or it stays a zombie until the shell ends.
    // The thread sleeps in `waitpid` for as long as the app runs.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_starts_with_its_own_argv() {
        let mpv = App { exec: "mpv --player-operation-mode=pseudo-gui -- %U".into(), ..Default::default() };
        assert_eq!(command_line(&mpv, "kitty --").unwrap(), ["mpv", "--player-operation-mode=pseudo-gui", "--"]);
    }

    #[test]
    fn a_terminal_app_starts_inside_the_terminal() {
        let vim = App { exec: "vim %F".into(), terminal: true, ..Default::default() };
        assert_eq!(command_line(&vim, "kitty --").unwrap(), ["kitty", "--", "vim"]);
        assert_eq!(command_line(&vim, r#"foot -T "a title""#).unwrap(), ["foot", "-T", "a title", "vim"]);
    }

    #[test]
    fn a_terminal_app_without_a_terminal_is_an_error() {
        let vim = App { exec: "vim".into(), terminal: true, ..Default::default() };
        assert_eq!(command_line(&vim, ""), Err(ExecError::Empty));
        assert_eq!(command_line(&App::default(), "kitty --"), Err(ExecError::Empty));
    }

    #[test]
    fn a_typed_command_runs_in_sh_and_sudo_in_a_terminal() {
        assert_eq!(shell_line("sudoku --easy | wc", "kitty --").unwrap(), ["sh", "-c", "sudoku --easy | wc"]);
        assert_eq!(shell_line("sudo pacman -Syu", "kitty --").unwrap(), ["kitty", "--", "sh", "-c", "sudo pacman -Syu\nexec \"${SHELL:-sh}\""]);
        assert_eq!(terminal_line("hyprshellctl healthcheck", "kitty --").unwrap(), ["kitty", "--", "sh", "-c", "hyprshellctl healthcheck\nexec \"${SHELL:-sh}\""]);
    }

    // Nothing is started here: both calls fail before a program runs.
    #[test]
    fn spawn_reports_what_cannot_start() {
        assert!(matches!(spawn(&[]), Err(LaunchError::Exec(ExecError::Empty))));
        let err = spawn(&["/nonexistent/hyprshell-test".into()]).unwrap_err();
        assert!(matches!(&err, LaunchError::Spawn { program, source }
            if program == "/nonexistent/hyprshell-test" && source.kind() == std::io::ErrorKind::NotFound));
        assert!(err.to_string().starts_with("cannot start \"/nonexistent/hyprshell-test\""));
    }

    #[test]
    fn a_typed_command_starts_in_a_process_group_of_its_own() {
        let out = std::env::temp_dir().join(format!("hyprshell-run-{}", std::process::id()));
        // Written elsewhere and moved, so that the file is whole when it is there.
        run_command(&format!("ps -o pid=,pgid= -p $$ > {0}.part; mv {0}.part {0}", out.display()), "").unwrap();
        let ids = (0..200).find_map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(10));
            std::fs::read_to_string(&out).ok()
        });
        let _ = std::fs::remove_file(&out);
        let ids: Vec<u32> = ids.expect("the command ran").split_whitespace().map(|n| n.parse().unwrap()).collect();
        assert_eq!(ids[0], ids[1], "it leads its own group");
    }

    /// Runs itself again with the variable set: setting it here would reach the
    /// tests beside this one.
    #[test]
    fn a_dry_run_starts_nothing() {
        const DIR: &str = "HYPRSHELL_TEST_DIR";
        let Some(dir) = std::env::var_os(DIR).map(std::path::PathBuf::from) else {
            let dir = std::env::temp_dir().join(format!("hyprshell-dry-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let done = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "apps::exec::tests::a_dry_run_starts_nothing"])
                .env(DIR, &dir)
                .env("HYPRSHELL_DRY_RUN", "1")
                .env_remove("HYPRSHELL_FAKES")
                .output()
                .unwrap();
            let there: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|f| f.unwrap().file_name()).collect();
            std::fs::remove_dir_all(&dir).unwrap();
            assert_eq!(there, Vec::<std::ffi::OsString>::new());
            assert!(done.status.success(), "{done:?}");
            return;
        };
        let touch = |name: &str| ["touch".to_string(), dir.join(name).display().to_string()];
        launch(&App { exec: touch("app").join(" "), ..Default::default() }, "").unwrap();
        run_command(&touch("command").join(" "), "").unwrap();
        let snip = crate::snip::runner();
        snip.launch(&touch("editor")).unwrap();
        snip.feed(&touch("clipboard"), b"").unwrap();
        let recorder = snip.start(&touch("recorder"));
        assert!(crate::apps::clip::list(snip).is_err(), "the user's clipboard history is not read");
        assert!(snip.read(&["pactl".into(), "--version".into()]).is_ok(), "reading is allowed");
        assert!(snip.read(&["echo".into(), "seen".into()]).is_err(), "but only what is known to change nothing");
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(recorder.is_err());
    }

    fn ok(exec: &str) -> Vec<String> {
        argv(exec).unwrap()
    }

    #[test]
    fn splits_on_blanks() {
        assert_eq!(ok("kitty"), ["kitty"]);
        assert_eq!(ok("  foo   bar\tbaz "), ["foo", "bar", "baz"]);
    }

    #[test]
    fn drops_field_codes() {
        // vim.desktop and mpv.desktop on this machine.
        assert_eq!(ok("vim %F"), ["vim"]);
        assert_eq!(ok("mpv --player-operation-mode=pseudo-gui -- %U"), ["mpv", "--player-operation-mode=pseudo-gui", "--"]);
        assert_eq!(ok("app %f %u %i %c %k end"), ["app", "end"]);
        // Deprecated and unknown codes go the same way.
        assert_eq!(ok("app %d %N %x"), ["app"]);
    }

    #[test]
    fn a_field_code_inside_an_argument_leaves_the_rest() {
        assert_eq!(ok("app --file=%f"), ["app", "--file="]);
    }

    #[test]
    fn a_doubled_percent_is_a_percent() {
        assert_eq!(ok("echo 100%% %%f"), ["echo", "100%", "%f"]);
        assert_eq!(ok("echo 5%"), ["echo", "5%"]);
    }

    #[test]
    fn double_quotes_keep_blanks_and_reserved_characters() {
        // cartes-geo-handler.desktop on this machine.
        assert_eq!(
            ok(r#"kde-geo-uri-handler --coordinate-template "https://cartes.app/?geo=<URI>" --fallback "https://cartes.app" %u"#),
            ["kde-geo-uri-handler", "--coordinate-template", "https://cartes.app/?geo=<URI>", "--fallback", "https://cartes.app"]
        );
        assert_eq!(ok(r#""my app" "two words""#), ["my app", "two words"]);
    }

    #[test]
    fn backslash_in_double_quotes_escapes_only_the_four_of_the_spec() {
        assert_eq!(ok(r#"app "a \"b\" \$HOME \\ \`x\` \n""#), ["app", r#"a "b" $HOME \ `x` \n"#]);
    }

    #[test]
    fn single_quotes_and_bare_backslashes_follow_the_shell_as_glib_does() {
        assert_eq!(ok(r#"sh -c 'echo "hi there" \n'"#), ["sh", "-c", r#"echo "hi there" \n"#]);
        assert_eq!(ok(r"app two\ words"), ["app", "two words"]);
    }

    #[test]
    fn quoted_parts_join_the_argument_they_touch() {
        assert_eq!(ok(r#"app --name="a b"c"#), ["app", "--name=a bc"]);
    }

    #[test]
    fn an_empty_quoted_argument_stays_but_a_quoted_field_code_goes() {
        assert_eq!(ok(r#"app "" end"#), ["app", "", "end"]);
        assert_eq!(ok(r#"app "%f" end"#), ["app", "end"]);
    }

    #[test]
    fn errors() {
        assert_eq!(argv(""), Err(ExecError::Empty));
        assert_eq!(argv("  %U "), Err(ExecError::Empty));
        assert_eq!(argv(r#"app "never closed"#), Err(ExecError::UnterminatedQuote));
        assert_eq!(argv("app 'never closed"), Err(ExecError::UnterminatedQuote));
    }
}

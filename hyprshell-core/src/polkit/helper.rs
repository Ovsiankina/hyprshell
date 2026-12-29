//! The conversation with `polkit-agent-helper-1`, which asks PAM as root, as
//! `libpolkit-agent` 128 has it (`polkitagentsession.c`,
//! `polkitagenthelper-pam.c`):
//!
//! - Where `/run/polkit/agent-helper.socket` is, systemd starts one helper
//!   for each connection, and the agent writes the user's name and then the
//!   cookie, a line each. The helper takes the process at the other end of
//!   the socket for the agent, so it is this process that connects. Where the
//!   socket is not, the helper is a setuid program: the name is its argument
//!   and the cookie its first line. This machine has the socket, and its
//!   helper is not setuid.
//! - The helper writes lines: `PAM_PROMPT_ECHO_OFF text`, `PAM_PROMPT_ECHO_ON
//!   text`, `PAM_ERROR_MSG text`, `PAM_TEXT_INFO text`, the text escaped as C
//!   does it; then `SUCCESS` or `FAILURE`, and it ends. After a prompt it
//!   reads one line. Anything else, or the end before a verdict, is a failure.

use crate::little::Secret;
use crate::sysbus::Stop;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Command, Stdio};

pub(crate) const SOCKET: &str = "/run/polkit/agent-helper.socket";
// shortcut: where Arch has it. Some systems keep it in /usr/libexec; look
// there too when the shell runs on one without the socket.
pub(crate) const PROGRAM: &str = "/usr/lib/polkit-1/polkit-agent-helper-1";
/// PAM's texts are a line or two. A helper that writes more is not one.
const MAX_LINE: u64 = 16 * 1024;

/// What the helper said.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Line {
    /// PAM wants an answer.
    Prompt { text: String, echo: bool },
    Error(String),
    Info(String),
    /// It has told polkit that the identity is proven.
    Success,
    /// A wrong answer, or a helper that could not do its work.
    Failure,
}

/// One line without its end; `None` for one the helper does not have.
pub fn parse(line: &[u8]) -> Option<Line> {
    let line = unescape(line);
    let text = |kind: &str| line.strip_prefix(kind).map(String::from);
    None.or_else(|| text("PAM_PROMPT_ECHO_OFF ").map(|text| Line::Prompt { text, echo: false }))
        .or_else(|| text("PAM_PROMPT_ECHO_ON ").map(|text| Line::Prompt { text, echo: true }))
        .or_else(|| text("PAM_ERROR_MSG ").map(Line::Error))
        .or_else(|| text("PAM_TEXT_INFO ").map(Line::Info))
        .or_else(|| line.starts_with("SUCCESS").then_some(Line::Success))
        .or_else(|| line.starts_with("FAILURE").then_some(Line::Failure))
}

/// glib's `g_strcompress`, the inverse of the `g_strescape` the helper uses:
/// every byte that is not printable ASCII came as `\n` and the like or as
/// three octal digits, also those of a letter with an accent.
fn unescape(line: &[u8]) -> String {
    let mut out = Vec::with_capacity(line.len());
    let mut bytes = line.iter().copied().peekable();
    while let Some(byte) = bytes.next() {
        if byte != b'\\' {
            out.push(byte);
            continue;
        }
        match bytes.next() {
            Some(b'b') => out.push(8),
            Some(b'f') => out.push(12),
            Some(b'n') => out.push(b'\n'),
            Some(b'r') => out.push(b'\r'),
            Some(b't') => out.push(b'\t'),
            Some(b'v') => out.push(11),
            Some(digit @ b'0'..=b'7') => {
                let mut value = u32::from(digit - b'0');
                for _ in 0..2 {
                    let Some(digit) = bytes.next_if(|b| (b'0'..=b'7').contains(b)) else { break };
                    value = value * 8 + u32::from(digit - b'0');
                }
                out.push(value as u8);
            }
            Some(other) => out.push(other),
            None => {}
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Where the helper is.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Way {
    pub socket: Option<PathBuf>,
    pub program: Option<PathBuf>,
}

impl Way {
    /// The machine's own; in a dry run only a stand-in named
    /// `polkit-agent-helper-1` in `HYPRSHELL_FAKES`, so that PAM is never
    /// asked from a test bench.
    pub fn from_env() -> Self {
        if crate::control::dry_run() {
            return Self { socket: None, program: crate::control::stand_in("polkit-agent-helper-1").map(PathBuf::from) };
        }
        Self { socket: Some(SOCKET.into()), program: Some(PROGRAM.into()) }
    }
}

/// The way to a running helper. Dropping it ends the helper.
pub struct Helper {
    to: Box<dyn Write + Send>,
    _end: Stop,
}

impl Helper {
    /// Start one for `user` and tell it the cookie. What it says comes out of
    /// [`Lines`], which blocks: read it on a thread of its own.
    pub fn start(way: &Way, user: &str, cookie: &Secret) -> io::Result<(Helper, Lines)> {
        if user.contains('\n') || cookie.0.contains('\n') {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "a name or a cookie of more than one line"));
        }
        let socket = way.socket.as_ref().filter(|path| path.exists()).map(UnixStream::connect);
        let (mut to, from, end): (Box<dyn Write + Send>, Box<dyn Read + Send>, Stop) = match (socket, &way.program) {
            (Some(Ok(stream)), _) => {
                let (mut to, from) = (stream.try_clone()?, stream.try_clone()?);
                to.write_all(format!("{user}\n").as_bytes())?;
                (Box::new(to), Box::new(from), Stop::new(move || drop(stream.shutdown(std::net::Shutdown::Both))))
            }
            (socket, Some(program)) => {
                if let Some(Err(e)) = socket {
                    tracing::warn!("polkit: {SOCKET}: {e}; starting {} instead", program.display());
                }
                let mut child =
                    Command::new(program).arg(user).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
                let (to, from) = (child.stdin.take().expect("a piped stdin"), child.stdout.take().expect("a piped stdout"));
                let end = Stop::new(move || {
                    let _ = child.kill();
                    let _ = child.wait();
                });
                (Box::new(to), Box::new(from), end)
            }
            (Some(Err(e)), None) => return Err(e),
            (None, None) => return Err(io::Error::new(io::ErrorKind::NotFound, "no polkit-agent-helper-1 to ask")),
        };
        to.write_all(cookie.0.as_bytes())?;
        to.write_all(b"\n")?;
        to.flush()?;
        Ok((Helper { to, _end: end }, Lines { from: BufReader::new(from), over: false }))
    }

    /// The answer to a prompt. It is written here and nowhere else, and
    /// overwritten when this returns.
    pub fn answer(&mut self, answer: Secret) -> io::Result<()> {
        self.to.write_all(answer.0.as_bytes())?;
        self.to.write_all(b"\n")?;
        self.to.flush()
    }
}

/// What the helper says, a line at a time, until its verdict. A helper that
/// ends without one, or says something else, has failed.
pub struct Lines {
    from: BufReader<Box<dyn Read + Send>>,
    over: bool,
}

impl Iterator for Lines {
    type Item = Line;

    fn next(&mut self) -> Option<Line> {
        if self.over {
            return None;
        }
        let mut line = Vec::new();
        let read = (&mut self.from).take(MAX_LINE).read_until(b'\n', &mut line);
        let said = match read {
            Ok(_) if line.last() == Some(&b'\n') => parse(&line[..line.len() - 1]),
            _ => None,
        };
        if said.is_none() {
            // Never the line itself: nobody knows what it is.
            tracing::debug!("polkit: the helper ended without a verdict");
        }
        let said = said.unwrap_or(Line::Failure);
        self.over = matches!(said, Line::Success | Line::Failure);
        Some(said)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::UnixListener;
    use std::sync::mpsc;

    fn prompt(text: &str, echo: bool) -> Option<Line> {
        Some(Line::Prompt { text: text.into(), echo })
    }

    #[test]
    fn every_line_of_the_helper_is_read() {
        assert_eq!(parse(b"PAM_PROMPT_ECHO_OFF Password: "), prompt("Password: ", false));
        assert_eq!(parse(b"PAM_PROMPT_ECHO_ON login:"), prompt("login:", true));
        // PAM may ask without a word; the helper still writes the space.
        assert_eq!(parse(b"PAM_PROMPT_ECHO_OFF "), prompt("", false));
        assert_eq!(parse(b"PAM_ERROR_MSG no such user"), Some(Line::Error("no such user".into())));
        assert_eq!(parse(b"PAM_TEXT_INFO Place your finger"), Some(Line::Info("Place your finger".into())));
        assert_eq!(parse(b"SUCCESS"), Some(Line::Success));
        assert_eq!(parse(b"FAILURE"), Some(Line::Failure));
        assert_eq!(parse(b"PAM_PROMPT_ECHO_OFF"), None);
        assert_eq!(parse(b"PAM_SOMETHING else"), None);
        assert_eq!(parse(b""), None);
    }

    #[test]
    fn escaped_text_is_what_pam_wrote() {
        // What g_strescape makes of `Mot de passe "é":` with a tab and a line end.
        let line = br#"PAM_PROMPT_ECHO_OFF Mot de passe \"\303\251\":\t\\\n"#;
        assert_eq!(parse(line), prompt("Mot de passe \"é\":\t\\\n", false));
        assert_eq!(unescape(br"\7x\101\b\f\r\v\q\"), "\u{7}xA\u{8}\u{c}\r\u{b}q");
    }

    /// A helper behind a socket, as systemd starts it: `play` gets each
    /// connection after the name and the cookie were read and sent on.
    pub(crate) fn socket_helper(
        name: &str,
        play: impl Fn(&mut BufReader<UnixStream>, &mut UnixStream) + Send + 'static,
    ) -> (Way, mpsc::Receiver<(String, String)>) {
        let dir = std::env::temp_dir().join(format!("hyprshell-polkit-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("agent-helper.socket");
        let listener = UnixListener::bind(&path).unwrap();
        let (seen, saw) = mpsc::channel();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut to = stream.unwrap();
                let mut from = BufReader::new(to.try_clone().unwrap());
                let (user, cookie) = (read_line(&mut from), read_line(&mut from));
                if seen.send((user, cookie)).is_err() {
                    return;
                }
                play(&mut from, &mut to);
            }
        });
        (Way { socket: Some(path), program: None }, saw)
    }

    pub(crate) fn read_line(from: &mut impl BufRead) -> String {
        let mut line = String::new();
        from.read_line(&mut line).unwrap();
        line.trim_end_matches('\n').into()
    }

    /// PAM with one password, `right`.
    pub(crate) fn one_password(from: &mut BufReader<UnixStream>, to: &mut UnixStream) {
        to.write_all(b"PAM_PROMPT_ECHO_OFF Password: \n").unwrap();
        let verdict = if read_line(from) == "right" { "SUCCESS\n" } else { "FAILURE\n" };
        let _ = to.write_all(verdict.as_bytes());
    }

    fn secret(text: &str) -> Secret {
        Secret(text.into())
    }

    #[test]
    fn over_the_socket_the_name_goes_first_then_the_cookie_then_the_answer() {
        let (way, saw) = socket_helper("socket", one_password);
        let (mut helper, mut lines) = Helper::start(&way, "ada", &secret("cookie-1")).unwrap();
        assert_eq!(saw.recv().unwrap(), ("ada".into(), "cookie-1".into()));
        assert_eq!(lines.next(), prompt("Password: ", false));
        helper.answer(secret("right")).unwrap();
        assert_eq!(lines.next(), Some(Line::Success));
        assert_eq!(lines.next(), None);

        let (mut helper, lines) = Helper::start(&way, "ada", &secret("cookie-1")).unwrap();
        helper.answer(secret("wrong")).unwrap();
        assert_eq!(lines.collect::<Vec<_>>(), [prompt("Password: ", false).unwrap(), Line::Failure]);
    }

    #[test]
    fn a_helper_that_dies_or_talks_nonsense_has_failed() {
        let (way, _saw) = socket_helper("dies", |_, to| to.write_all(b"PAM_TEXT_INFO one moment\n").unwrap());
        let (_helper, lines) = Helper::start(&way, "ada", &secret("c")).unwrap();
        assert_eq!(lines.collect::<Vec<_>>(), [Line::Info("one moment".into()), Line::Failure]);

        let (way, _saw) = socket_helper("nonsense", |_, to| to.write_all(b"hello\nSUCCESS\n").unwrap());
        let (_helper, lines) = Helper::start(&way, "ada", &secret("c")).unwrap();
        assert_eq!(lines.collect::<Vec<_>>(), [Line::Failure]);

        // A verdict without its line end is none.
        let (way, _saw) = socket_helper("cut", |_, to| to.write_all(b"SUCCESS").unwrap());
        let (_helper, lines) = Helper::start(&way, "ada", &secret("c")).unwrap();
        assert_eq!(lines.collect::<Vec<_>>(), [Line::Failure]);
    }

    #[test]
    fn dropping_the_way_to_a_helper_ends_it() {
        let (gone, went) = mpsc::channel();
        let (way, _saw) = socket_helper("hang", move |from, to| {
            to.write_all(b"PAM_PROMPT_ECHO_OFF Password: \n").unwrap();
            // The end of the stream, and not an answer.
            gone.send(read_line(from)).unwrap();
        });
        let (helper, mut lines) = Helper::start(&way, "ada", &secret("c")).unwrap();
        assert_eq!(lines.next(), prompt("Password: ", false));
        drop(helper);
        assert_eq!(went.recv().unwrap(), "");
        assert_eq!(lines.collect::<Vec<_>>(), [Line::Failure]);
    }

    /// A stand-in for the setuid program: it writes what it was given to
    /// `seen` beside itself.
    pub(crate) fn program_helper(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("hyprshell-polkit-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("polkit-agent-helper-1");
        let script = "#!/bin/sh\nread -r cookie\necho \"$1 $cookie\" > \"$(dirname \"$0\")/seen\"\n\
            echo 'PAM_PROMPT_ECHO_OFF Password: '\nread -r answer\n\
            if [ \"$answer\" = right ]; then echo SUCCESS; else echo FAILURE; fi\n";
        std::fs::write(&path, script).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    #[test]
    fn without_the_socket_the_program_gets_the_name_as_argument_and_the_cookie_as_its_first_line() {
        let program = program_helper("program");
        // A socket that is not there is not tried.
        let way = Way { socket: Some(program.with_file_name("no.socket")), program: Some(program.clone()) };
        let (mut helper, mut lines) = Helper::start(&way, "ada", &secret("cookie-2")).unwrap();
        assert_eq!(lines.next(), prompt("Password: ", false));
        assert_eq!(std::fs::read_to_string(program.with_file_name("seen")).unwrap(), "ada cookie-2\n");
        helper.answer(secret("right")).unwrap();
        assert_eq!(lines.collect::<Vec<_>>(), [Line::Success]);
    }

    #[test]
    fn no_helper_and_a_cookie_of_two_lines_are_errors() {
        let nowhere = Way { socket: None, program: None };
        assert_eq!(Helper::start(&nowhere, "ada", &secret("c")).err().unwrap().kind(), io::ErrorKind::NotFound);
        let (way, _saw) = socket_helper("lines", one_password);
        assert_eq!(Helper::start(&way, "ada", &secret("c\nd")).err().unwrap().kind(), io::ErrorKind::InvalidInput);
    }
}

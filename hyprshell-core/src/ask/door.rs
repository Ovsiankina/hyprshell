//! How Claude calls the shell's tools. The `claude` program starts
//! `hyprshellctl tools <socket>` as its tool server, which only carries lines
//! between it and the socket here; what they say (MCP, JSON-RPC one line
//! each) is answered in this file.
//!
//! Who gets in: nobody but that program. The socket is not the one
//! `hyprshellctl` commands go to. It lies in a folder only the user can
//! enter, is there only while a question runs, and the kernel says which
//! process is at the other end: one that `claude` did not start is hung up
//! on. What gets in can only wish. A wish goes the way of every other,
//! through the checks and the permit of `tools.rs`, and no line here says
//! yes to one, so a permit is still given on the panel alone.

use super::start::Stop;
use super::{Picture, Tool, claude, tools};
use serde_json::{Value, json};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

/// The server's name: Claude knows the tools as `mcp__desktop__read_file`.
pub(super) const NAME: &str = "desktop";
/// More than any call: a command has no more room in Linux either.
const MAX_LINE: u64 = 1 << 21;

/// What a tool gives.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Said {
    pub text: String,
    pub picture: Option<Picture>,
}

impl<T: Into<String>> From<T> for Said {
    fn from(text: T) -> Self {
        Self { text: text.into(), picture: None }
    }
}

/// Who waits for what a tool gives. Dropped without a word it hears that
/// nobody decided.
#[derive(Clone, Debug)]
pub struct Caller(Arc<Sender<Said>>);

impl Caller {
    pub(super) fn new() -> (Self, Receiver<Said>) {
        let (says, hears) = channel();
        (Self(Arc::new(says)), hears)
    }

    pub(super) fn tell(&self, said: impl Into<Said>) {
        // One that is gone was stopped.
        let _ = self.0.send(said.into());
    }
}

impl PartialEq for Caller {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Caller {}

/// Gets a call and who waits for it.
pub type OnCall = Arc<dyn Fn(Value, Caller) + Send + Sync>;

/// Open until it is dropped.
pub(super) struct Door {
    listener: UnixListener,
    pub(super) path: PathBuf,
}

impl Door {
    pub(super) fn open(folder: &Path) -> io::Result<Self> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = folder.join(format!("tools-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        // One that a crash left behind.
        let _ = std::fs::remove_file(&path);
        Ok(Self { listener: UnixListener::bind(&path)?, path })
    }

    /// Lets in what the program `stop` holds has started, on a thread that
    /// ends with the door.
    pub(super) fn serve(&self, stop: &Stop, offered: &[Tool], on: OnCall) -> io::Result<()> {
        let (listener, offered) = (self.listener.try_clone()?, tools::offer(offered));
        let Some(program) = stop.pid() else { return Ok(()) };
        std::thread::Builder::new().name("ask-tools".into()).spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { return };
                match peer(&stream) {
                    Some(pid) if comes_from(pid, program) => {
                        let _ = talk(&stream, &offered, &on);
                    }
                    pid => tracing::warn!("the assistant's tools: {pid:?} is not the assistant's, hung up"),
                }
            }
        })?;
        Ok(())
    }
}

impl Drop for Door {
    fn drop(&mut self) {
        let _ = rustix::net::shutdown(&self.listener, rustix::net::Shutdown::Both);
        let _ = std::fs::remove_file(&self.path);
    }
}

fn peer(stream: &UnixStream) -> Option<i32> {
    rustix::net::sockopt::socket_peercred(stream).ok().map(|c| c.pid.as_raw_nonzero().get())
}

/// It is that process, or was started by it. A process cannot choose its
/// parent, and one whose parent has ended belongs to nobody here.
fn comes_from(mut pid: i32, program: i32) -> bool {
    // The program, a wrapper around it and a shell are not that many.
    for _ in 0..8 {
        if pid == program {
            return true;
        }
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
        // A name in brackets, which may hold anything, then the state.
        let parent = stat.rsplit_once(')').and_then(|(_, rest)| rest.split_whitespace().nth(1)?.parse().ok());
        match parent {
            Some(parent) if parent > 1 => pid = parent,
            _ => return false,
        }
    }
    false
}

fn talk(stream: &UnixStream, offered: &Value, on: &OnCall) -> io::Result<()> {
    let mut lines = BufReader::new(stream);
    loop {
        let mut line = Vec::new();
        if lines.by_ref().take(MAX_LINE).read_until(b'\n', &mut line)? == 0 {
            return Ok(());
        }
        // Blocks for as long as the user thinks: one wish after the other.
        if let Some(reply) = answer(&line, offered, on) {
            writeln!(&*stream, "{reply}")?;
        }
    }
}

/// What one line gets. `None`: it wants nothing.
fn answer(line: &[u8], offered: &Value, on: &OnCall) -> Option<Value> {
    let asked: Value = serde_json::from_slice(line).ok()?;
    let id = asked.get("id")?;
    let given = &asked["params"];
    let result = match asked["method"].as_str()? {
        "initialize" => json!({
            "protocolVersion": given["protocolVersion"],
            "capabilities": { "tools": {} },
            "serverInfo": { "name": NAME, "version": env!("CARGO_PKG_VERSION") },
        }),
        "ping" => json!({}),
        "tools/list" => {
            let tool = |t: &Value| json!({ "name": t["function"]["name"], "description": t["function"]["description"], "inputSchema": t["function"]["parameters"] });
            json!({ "tools": offered.as_array().into_iter().flatten().map(tool).collect::<Vec<_>>() })
        }
        "tools/call" => {
            let (caller, hears) = Caller::new();
            on(json!({ "function": { "name": given["name"], "arguments": given["arguments"] } }), caller);
            let said = hears.recv().unwrap_or_else(|_| "error: nobody decided".into());
            let picture = said.picture.and_then(|p| claude::jpeg(&p).map_err(|e| tracing::warn!("ask: a picture for a tool: {e}")).ok());
            let picture = picture.map(|data| json!({ "type": "image", "data": data, "mimeType": "image/jpeg" }));
            json!({ "content": picture.into_iter().chain([json!({ "type": "text", "text": said.text })]).collect::<Vec<_>>() })
        }
        _ => return Some(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": "there is no such method" } })),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

/// `hyprshellctl tools <socket>`: lines in, lines out, until either side ends.
pub fn carry(socket: &Path) -> io::Result<()> {
    let stream = UnixStream::connect(socket)?;
    let mut up = stream.try_clone()?;
    std::thread::spawn(move || {
        let _ = io::copy(&mut io::stdin(), &mut up);
        let _ = up.shutdown(std::net::Shutdown::Both);
    });
    // Not through `Stdout`, which would keep a line back.
    io::copy(&mut &stream, &mut std::fs::File::from(rustix::io::dup(rustix::stdio::stdout())?)).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    fn on() -> (OnCall, Arc<Mutex<Vec<Value>>>) {
        let heard = Arc::new(Mutex::new(Vec::new()));
        let kept = heard.clone();
        let on: OnCall = Arc::new(move |call: Value, caller: Caller| {
            // The second one is never answered.
            if kept.lock().unwrap().is_empty() {
                caller.tell("hello");
            }
            kept.lock().unwrap().push(call);
        });
        (on, heard)
    }

    #[test]
    fn it_speaks_as_the_program_expects() {
        let (on, heard) = on();
        let offered = tools::offer(&[Tool::Files]);
        let say = |line: &str| answer(line.as_bytes(), &offered, &on);
        // As claude 2.1.358 sends them.
        let first = say(r#"{"jsonrpc":"2.0","id":"server-discover-probe-1","method":"server/discover","params":{}}"#).unwrap();
        assert_eq!((first["id"].as_str(), first["error"]["code"].as_i64()), (Some("server-discover-probe-1"), Some(-32601)));
        let hello = say(r#"{"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{}},"jsonrpc":"2.0","id":0}"#).unwrap();
        assert_eq!((hello["id"].as_i64(), hello["result"]["protocolVersion"].as_str()), (Some(0), Some("2025-11-25")));
        assert_eq!(say(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#), None);
        let list = say(r#"{"method":"tools/list","jsonrpc":"2.0","id":1}"#).unwrap();
        assert_eq!((list["result"]["tools"][0]["name"].as_str(), list["result"]["tools"][0]["inputSchema"]["type"].as_str()), (Some("read_file"), Some("object")));
        let call = r#"{"method":"tools/call","params":{"name":"read_file","arguments":{"path":"/x"}},"jsonrpc":"2.0","id":2}"#;
        assert_eq!(say(call).unwrap()["result"]["content"][0]["text"], "hello");
        assert_eq!(heard.lock().unwrap()[0], json!({ "function": { "name": "read_file", "arguments": { "path": "/x" } } }));
        assert_eq!(say(call).unwrap()["result"]["content"][0]["text"], "error: nobody decided");
        assert_eq!(say("no json"), None);
    }

    #[test]
    fn a_picture_goes_to_the_program_as_a_jpeg() {
        use crate::snip::Frame;
        use base64::Engine;
        let on: OnCall = Arc::new(|_, caller: Caller| {
            caller.tell(Said { text: "a screen".into(), picture: Some(Picture(Arc::new(Frame { width: 4, height: 2, rgb: vec![200; 24] }))) });
        });
        let call = r#"{"method":"tools/call","params":{"name":"see_screen","arguments":{}},"jsonrpc":"2.0","id":2}"#;
        let content = answer(call.as_bytes(), &json!([]), &on).unwrap()["result"]["content"].clone();
        assert_eq!((&content[0]["type"], &content[0]["mimeType"], &content[1]["text"]), (&json!("image"), &json!("image/jpeg"), &json!("a screen")));
        let jpeg = base64::engine::general_purpose::STANDARD.decode(content[0]["data"].as_str().unwrap()).unwrap();
        assert_eq!(image::load_from_memory(&jpeg).unwrap().width(), 4);
    }

    #[test]
    fn only_what_the_program_started_gets_in() {
        let dir = std::env::temp_dir().join(format!("hyprshell-door-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ping = |door: &Door| {
            let mut stream = UnixStream::connect(&door.path).unwrap();
            let _ = writeln!(stream, r#"{{"jsonrpc":"2.0","id":1,"method":"ping"}}"#);
            let mut line = String::new();
            let _ = BufReader::new(stream).read_line(&mut line);
            line
        };
        // The program is a sleep: this test, which started it, is not its child.
        let (on, _) = on();
        let stop = Stop::default();
        let out = super::super::start::start(&["sleep", "60"], None, "", &stop).unwrap();
        let door = Door::open(&dir).unwrap();
        door.serve(&stop, &[], on).unwrap();
        assert_eq!(ping(&door), "");
        assert_eq!(ping(&door), "", "and the door is still there for the right one");
        let path = door.path.clone();
        drop(door);
        assert!(!path.exists() && UnixStream::connect(&path).is_err());
        stop.now();
        stop.wait();
        drop(out);

        let me = std::process::id() as i32;
        assert!(comes_from(me, me) && !comes_from(me, i32::MAX) && !comes_from(1, me));
        let mut child = std::process::Command::new("sleep").arg("60").spawn().unwrap();
        assert!(comes_from(child.id() as i32, me));
        let _ = child.kill();
        let _ = child.wait();
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

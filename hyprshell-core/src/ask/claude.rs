//! Claude, through the `claude` program the user has installed and signed in
//! to. One process per question, in a folder of its own under /tmp; its
//! stream was read from version 2.1.358.
//!
//! It is a chat here, not a coding session: none of the user's or a project's
//! settings, hooks, skills, MCP servers or CLAUDE.md, and none of its own
//! tools but the search of the web and the reading of a page. The others it
//! gets are the shell's, see `door.rs`.
//!
//! The program adds a few lines by itself, and has no switch for them: the
//! folder, the platform, shell and kernel version, today's date and the
//! account's address. It keeps each conversation under ~/.claude/projects.

use super::door::{self, Door, OnCall};
use super::start::{Stop, start};
use super::{Answer, AskError, Backend, Did, Icon, Message, Part, Picture, Request, Role, Tool};
use crate::snip::{Runner, System};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, PipeReader, Read};
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Path, PathBuf};

/// Where it runs. It looks for a conversation to go on with by this path, so
/// the path stays the same.
const FOLDER: &str = "/tmp/hyprshell-claude";
/// More than the longest answer in one line.
const MAX_LINE: u64 = 1 << 24;
/// What it says when it has thrown a conversation away: after a month, or
/// because the user did.
const FORGOTTEN: &str = "No conversation found";

pub struct Claude {
    /// `None` in a dry run without a stand-in.
    pub program: Option<String>,
    pub folder: PathBuf,
    /// Empty: its own choice.
    pub model: String,
    /// How long it thinks. Empty: as it likes.
    pub effort: String,
    pub stop: Stop,
    /// Gets what it wants of the shell's tools. `None`: it has none of them.
    pub on_call: Option<OnCall>,
}

impl Default for Claude {
    fn default() -> Self {
        Self { program: crate::control::stand_in("claude"), folder: FOLDER.into(), model: String::new(), effort: String::new(), stop: Stop::default(), on_call: None }
    }
}

impl Claude {
    fn ask(&self, first: &str, prompt: &str, resume: Option<&str>, tools: &[Tool], picture: Option<&Picture>) -> Result<Stream, AskError> {
        let program = self.program.as_deref().ok_or_else(|| AskError::Claude("dry run, not started".into()))?;
        if !program.contains('/') && !System.has(program) {
            return Err(AskError::NoClaude);
        }
        let local = |e: std::io::Error| AskError::Local(format!("{}: {e}", self.folder.display()));
        own_folder(&self.folder).map_err(local)?;
        let ours: Vec<Tool> = tools.iter().copied().filter(|t| *t != Tool::Web).collect();
        let on_call = self.on_call.as_ref().filter(|_| !ours.is_empty());
        let door = on_call.map(|_| Door::open(&self.folder)).transpose().map_err(local)?;
        let servers = door.as_ref().map(|door| {
            let carrier = json!({ "command": carrier(), "args": ["tools", door.path], "alwaysLoad": true });
            json!({ "mcpServers": { door::NAME: carrier } }).to_string()
        });
        let web = if tools.contains(&Tool::Web) { "WebSearch,WebFetch" } else { "" };
        let mine = format!("mcp__{}", door::NAME);
        // A file named with @ in a question stays a name. A tool waits for as
        // long as the user does.
        let mut argv = vec!["env", "CLAUDE_CODE_DISABLE_ATTACHMENTS=1", "CLAUDE_CODE_MCP_TOOL_IDLE_TIMEOUT=0", program, "-p", "--output-format", "stream-json", "--verbose", "--include-partial-messages"];
        // Not `--safe-mode`: it takes no tool server at all.
        argv.extend(["--restricted", "--setting-sources", "", "--strict-mcp-config", "--no-chrome", "--disable-slash-commands"]);
        argv.extend(["--tools", web, "--permission-mode", "dontAsk", "--permission-prompts", "none"]);
        // What is allowed is asked for here, not there: the panel has the permit.
        if !tools.is_empty() {
            argv.extend(["--allowedTools", web, &mine].into_iter().filter(|a| !a.is_empty()));
        }
        if let Some(servers) = &servers {
            argv.extend(["--mcp-config", servers]);
        }
        // A conversation from before goes on with today's words.
        argv.extend(["--system-prompt-snapshot", "off", "--system-prompt", first]);
        if !self.model.is_empty() {
            argv.extend(["--model", &self.model]);
        }
        if !self.effort.is_empty() {
            argv.extend(["--effort", &self.effort]);
        }
        if let Some(session) = resume {
            argv.extend(["--resume", session]);
        }
        // Through its input: every user of the machine can read an argument.
        let shown = picture.map(|picture| shown(picture, prompt)).transpose()?;
        if shown.is_some() {
            argv.extend(["--input-format", "stream-json"]);
        }
        let out = start(&argv, Some(&self.folder), shown.as_deref().unwrap_or(prompt), &self.stop).map_err(|e| AskError::Claude(e.to_string()))?;
        if let (Some(door), Some(on_call)) = (&door, on_call) {
            door.serve(&self.stop, &ours, on_call.clone()).map_err(local)?;
        }
        Ok(Stream { lines: BufReader::new(out), stop: self.stop.clone(), spoke: false, other: String::new(), end: None, _door: door })
    }
}

/// The bytes of a JPEG in base64.
pub(super) fn jpeg(picture: &Picture) -> Result<String, AskError> {
    use base64::Engine;
    let jpeg = picture.0.jpeg().map_err(|e| AskError::Local(e.to_string()))?;
    Ok(base64::engine::general_purpose::STANDARD.encode(jpeg))
}

/// The message that has the picture in it.
fn shown(picture: &Picture, prompt: &str) -> Result<String, AskError> {
    let data = jpeg(picture)?;
    let image = json!({ "type": "image", "source": { "type": "base64", "media_type": "image/jpeg", "data": data } });
    let content = json!([image, { "type": "text", "text": prompt }]);
    Ok(format!("{}\n", json!({ "type": "user", "message": { "role": "user", "content": content } })))
}

/// The `hyprshellctl` that belongs to this shell.
fn carrier() -> PathBuf {
    let beside = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join("hyprshellctl")));
    beside.filter(|p| p.is_file()).unwrap_or_else(|| "hyprshellctl".into())
}

/// /tmp is everybody's: a folder somebody else put there is not used.
fn own_folder(path: &Path) -> std::io::Result<()> {
    match std::fs::DirBuilder::new().mode(0o700).create(path) {
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        other => return other,
    }
    let there = std::fs::symlink_metadata(path)?;
    match there.is_dir() && there.uid() == rustix::process::getuid().as_raw() {
        true => Ok(()),
        false => Err(std::io::Error::other("it belongs to somebody else")),
    }
}

/// The whole conversation in one prompt, for a Claude that does not know it:
/// what was said, and nothing of what a tool gave.
fn tell(messages: &[Message]) -> String {
    let (last, before) = messages.split_last().map_or(("", messages), |(last, before)| (&*last.content, before));
    let said = |m: &Message| match m.role {
        Role::User => Some(format!("me: {}\n\n", m.content)),
        Role::Assistant if !m.content.is_empty() => Some(format!("you: {}\n\n", m.content)),
        _ => None,
    };
    let before: String = before.iter().filter_map(said).collect();
    if before.is_empty() { last.into() } else { format!("our conversation so far:\n\n{before}now i say:\n\n{last}") }
}

impl Backend for Claude {
    fn answer(&self, request: &Request) -> Answer {
        let first = request.messages.first().map_or("", |m| &m.content);
        let anew = || self.ask(first, &tell(&request.messages), None, &request.tools, request.picture.as_ref());
        let question = request.messages.last().map_or("", |m| &m.content);
        let stream = match request.resume.as_deref() {
            None => anew(),
            Some(session) => self.ask(first, question, Some(session), &request.tools, request.picture.as_ref()),
        };
        let started = stream.and_then(|mut stream| {
            let part = stream.next();
            match &part {
                Some(Err(AskError::Claude(why))) if why.contains(FORGOTTEN) && request.resume.is_some() => {
                    tracing::info!("claude no longer has this conversation; told anew");
                    drop(stream);
                    anew().map(|mut stream| (stream.next(), stream))
                }
                _ => Ok((part, stream)),
            }
        });
        match started {
            Ok((part, stream)) => Box::new(part.into_iter().chain(stream)),
            Err(e) => Box::new(std::iter::once(Err(e))),
        }
    }
}

/// The parts in the program's stream of JSON lines, until it has ended: only
/// then its own memory of the conversation is on the disk.
struct Stream {
    lines: BufReader<PipeReader>,
    stop: Stop,
    /// Some of the answer has come piece by piece.
    spoke: bool,
    /// The last line that is no JSON: what a program that fails says.
    other: String,
    /// How it went, once it said so.
    end: Option<Result<(), AskError>>,
    _door: Option<Door>,
}

impl Stream {
    fn part(&mut self, line: &Value) -> Option<Part> {
        let text = |v: &Value| v.as_str().filter(|t| !t.is_empty()).map(|t| Part::Text(t.into()));
        match line["type"].as_str()? {
            "system" if line["subtype"] == "init" => Some(Part::Session(line["session_id"].as_str()?.into())),
            // It goes on after a tool.
            "stream_event" if self.spoke && line["event"]["content_block"]["type"] == "text" => Some(Part::Text("\n\n".into())),
            "assistant" => {
                let used = line["message"]["content"].as_array()?.iter().find(|c| c["type"] == "tool_use")?;
                let on_web = |what, key: &str| Some(Part::Did(Did::new(Icon::Look, what, used["input"][key].as_str().unwrap_or_default())));
                match used["name"].as_str()? {
                    "WebSearch" => on_web("searched the web", "query"),
                    "WebFetch" => on_web("read a page", "url"),
                    _ => None,
                }
            }
            "stream_event" if line["event"]["delta"]["type"] == "text_delta" => {
                self.spoke = true;
                text(&line["event"]["delta"]["text"])
            }
            "result" if line["is_error"] == true => {
                let why = line["errors"][0].as_str().or(line["result"].as_str()).unwrap_or("it gave no reason");
                self.end = Some(Err(AskError::Claude(why.lines().next().unwrap_or_default().into())));
                None
            }
            "result" => {
                self.end = Some(Ok(()));
                text(&line["result"]).filter(|_| !self.spoke)
            }
            _ => None,
        }
    }
}

impl Iterator for Stream {
    type Item = Result<Part, AskError>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let mut line = Vec::new();
            match self.lines.by_ref().take(MAX_LINE).read_until(b'\n', &mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
            match serde_json::from_slice::<Value>(&line) {
                Ok(line) => {
                    if let Some(part) = self.part(&line) {
                        return Some(Ok(part));
                    }
                }
                Err(_) => {
                    let said = String::from_utf8_lossy(&line);
                    if !said.trim().is_empty() {
                        self.other = said.trim().into();
                    }
                }
            }
        }
        // Waited for once; after that there is nothing more to say.
        let _ = self.stop.wait()?;
        match self.end.take() {
            Some(Ok(())) => None,
            Some(Err(e)) => Some(Err(e)),
            None if self.other.is_empty() => Some(Err(AskError::Cut)),
            None => Some(Err(AskError::Claude(std::mem::take(&mut self.other)))),
        }
    }
}

impl Drop for Stream {
    /// One that was not read to its end leaves no program behind.
    fn drop(&mut self) {
        if self.stop.stopped() {
            self.stop.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Ask, Job, Reply, Settings, Status, Who, run};
    use super::*;
    use crate::config::Config;
    use std::os::unix::fs::PermissionsExt;

    /// A `claude` that writes its arguments and its input down and says this.
    struct Fake {
        dir: PathBuf,
    }

    impl Fake {
        fn new(name: &str, script: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("hyprshell-claude-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let path = dir.join("claude");
            let begin = format!("#!/bin/sh\nd='{}'\nfor a in \"$@\"; do printf '[%s]' \"$a\"; done >> $d/args; echo >> $d/args\n(cat; echo) >> $d/input\n", dir.display());
            std::fs::write(&path, begin + script).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            Self { dir }
        }

        fn claude(&self) -> Claude {
            Claude { program: Some(self.dir.join("claude").display().to_string()), folder: self.dir.join("work"), ..Claude::default() }
        }

        fn read(&self, file: &str) -> String {
            std::fs::read_to_string(self.dir.join(file)).unwrap_or_default()
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    /// What the real one sent for "reply with the single word ok", with the
    /// ids and the numbers cut.
    const OK: &str = r#"cat <<'END'
{"type":"system","subtype":"init","cwd":"/tmp/hyprshell-claude","session_id":"s-1","tools":[],"mcp_servers":[],"model":"claude-fable-5-2","permissionMode":"dontAsk"}
{"type":"system","subtype":"status","status":"requesting","session_id":"s-1"}
{"type":"stream_event","event":{"type":"message_start","message":{"role":"assistant","content":[]}},"session_id":"s-1","parent_tool_use_id":null}
{"type":"stream_event","event":{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}},"session_id":"s-1"}
{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"o"}},"session_id":"s-1"}
{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"k"}},"session_id":"s-1"}
{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"ok"}]},"session_id":"s-1"}
{"type":"stream_event","event":{"type":"message_delta","delta":{"stop_reason":"end_turn"}},"session_id":"s-1"}
{"type":"rate_limit_event","rate_limit_info":{"status":"allowed"},"session_id":"s-1"}
{"type":"result","subtype":"success","is_error":false,"result":"ok","session_id":"s-1"}
END
"#;

    fn config() -> Config {
        Config { ask: Settings { backend: Who::Claude, ..Settings::default() }, ..Config::default() }
    }

    fn put(ask: &mut Ask, claude: &Claude, question: &str) {
        let Some(Job::Assistant(request)) = ask.put(question, &[], &config()) else { panic!("{question}") };
        run(claude, request, &claude.stop, |reply: Reply| assert_eq!(ask.apply(reply, &config()), None));
    }

    #[test]
    fn a_picture_goes_along_and_google_lens_is_offered_after_the_answer() {
        use super::super::{Hand, Picture, Verdict, What};
        use base64::Engine;
        let fake = Fake::new("picture", OK);
        let claude = fake.claude();
        let mut config = Config { ask: Settings { approve: super::super::Approve::Auto, ..config().ask }, ..Config::default() };
        config.snip.search_host = "https://host.example/upload".into();
        let picture = Picture(std::sync::Arc::new(crate::snip::Frame { width: 4, height: 2, rgb: vec![200; 24] }));
        assert_eq!(format!("{picture:?}"), "Picture(4 x 2)");
        let mut ask = Ask { now: std::time::Duration::from_secs(9), ..Ask::default() };
        let look = |ask: &mut Ask, hand| {
            let Some(Job::Assistant(request)) = ask.hand(hand, &[], &config) else { panic!() };
            assert!(ask.proposals().is_empty());
            run(&claude, request, &claude.stop, |reply: Reply| assert_eq!(ask.apply(reply, &config), None, "never by itself"));
        };
        look(&mut ask, Hand::Picture(picture.clone()));
        assert!(fake.read("args").contains("[--input-format][stream-json]"));
        let said: Value = serde_json::from_str(fake.read("input").trim()).unwrap();
        let content = &said["message"]["content"];
        assert_eq!(content[1]["text"], "what is in this picture?");
        let jpeg = base64::engine::general_purpose::STANDARD.decode(content[0]["source"]["data"].as_str().unwrap()).unwrap();
        assert_eq!(image::load_from_memory(&jpeg).unwrap().width(), 4);

        let [offer] = ask.proposals() else { panic!("one offer") };
        assert!(offer.what.shown().contains("https://host.example/upload"));
        // Once more is about the same picture, and offers it once.
        look(&mut ask, Hand::Again);
        assert_eq!((fake.read("input").matches("image/jpeg").count(), ask.proposals().len()), (2, 1));
        let number = ask.proposals()[0].number;
        ask.now += std::time::Duration::from_secs(2);
        let job = ask.permit(number, Verdict::Yes, &config);
        assert!(matches!(job, Some(Job::Do { what: What::Lens { .. }, tell: false, .. })), "{job:?}");

        // A picture is not sent to another assistant, and what comes next has none.
        config.ask.backend = Who::Ollama;
        let job = Ask::default().look_at(picture, &config).unwrap();
        assert!(matches!(super::super::worked(job, &config, Path::new("/")).as_slice(), [Reply { event: super::super::Event::Failed(AskError::Local(_)), .. }]));
    }

    #[test]
    fn its_stream_is_an_answer_and_its_flags_give_it_nothing() {
        let fake = Fake::new("flags", OK);
        let mut ask = Ask::default();
        put(&mut ask, &Claude { model: "sonnet".into(), effort: "high".into(), ..fake.claude() }, "-p why?");
        assert_eq!((ask.thread()[0].answer.as_str(), &ask.thread()[0].status), ("ok", &Status::Done));
        let args = fake.read("args");
        for flag in ["[-p]", "[--restricted]", "[--tools][WebSearch,WebFetch]", "[--allowedTools][WebSearch,WebFetch][mcp__desktop]", "[--strict-mcp-config]", "[--setting-sources][]", "[--permission-mode][dontAsk]", "[--model][sonnet]", "[--effort][high]"] {
            assert!(args.contains(flag), "{flag} in {args}");
        }
        assert!(!args.contains("why?") && !args.contains("dangerously") && !args.contains("--resume"), "{args}");
        assert_eq!(fake.read("input"), "-p why?\n");
        let mode = std::fs::metadata(fake.dir.join("work")).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }

    #[test]
    fn a_look_at_the_web_is_a_line_and_the_answer_goes_on_below() {
        // As the real one sends it, cut.
        let fake = Fake::new(
            "web",
            r#"cat <<'END'
{"type":"system","subtype":"init","session_id":"s-1"}
{"type":"stream_event","event":{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}}
{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"i look."}}}
{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"i look."}]}}
{"type":"assistant","message":{"role":"assistant","content":[{"type":"tool_use","id":"t1","name":"WebSearch","input":{"query":"newest hyprland"}}]}}
{"type":"assistant","message":{"role":"assistant","content":[{"type":"tool_use","id":"t2","name":"mcp__desktop__read_file","input":{"path":"/x"}}]}}
{"type":"stream_event","event":{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}}
{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"it is 1."}}}
{"type":"result","subtype":"success","is_error":false,"result":"it is 1."}
END
"#,
        );
        let mut ask = Ask::default();
        put(&mut ask, &fake.claude(), "why?");
        let e = &ask.thread()[0];
        assert_eq!((e.answer.as_str(), &e.status), ("i look.\n\nit is 1.", &Status::Done));
        assert_eq!(e.did, [Did::new(Icon::Look, "searched the web", "newest hyprland")]);
    }

    #[test]
    fn it_gets_the_shells_tools_through_a_door_that_goes_with_it() {
        let fake = Fake::new("door", &format!("ls {}/work > $d/there\n{OK}", std::env::temp_dir().join(format!("hyprshell-claude-door-{}", std::process::id())).display()));
        let on_call: OnCall = std::sync::Arc::new(|_, _| ());
        let mut ask = Ask::default();
        put(&mut ask, &Claude { on_call: Some(on_call), ..fake.claude() }, "why?");
        assert_eq!(ask.thread()[0].status, Status::Done);
        let args = fake.read("args");
        assert!(args.contains(r#"[--mcp-config][{"mcpServers":{"desktop":{"#) && args.contains(r#""args":["tools","#), "{args}");
        assert!(fake.read("there").starts_with("tools-"));
        assert_eq!(std::fs::read_dir(fake.dir.join("work")).unwrap().count(), 0);
    }

    #[test]
    fn it_goes_on_with_its_own_conversation_and_is_told_anew_when_that_is_another() {
        let fake = Fake::new("resume", OK);
        let claude = fake.claude();
        let mut ask = Ask::default();
        put(&mut ask, &claude, "one?");
        put(&mut ask, &claude, "two?");
        assert!(fake.read("args").lines().nth(1).unwrap().ends_with("[--resume][s-1]"));
        assert_eq!(fake.read("input"), "one?\ntwo?\n");

        // Ollama answered once in between, and the shell too.
        ask.put(super::super::NOTES, &[("mail", "secret", false)], &config());
        let Some(Job::Assistant(request)) = ask.put("three?", &[], &Config::default()) else { panic!() };
        run(&super::super::Canned(vec![Ok("3".into())]), request, &Stop::default(), |r| assert_eq!(ask.apply(r, &config()), None));
        put(&mut ask, &claude, "four?");
        assert!(!fake.read("args").lines().nth(2).unwrap().contains("--resume"));
        let told = fake.read("input");
        assert!(told.ends_with("me: one?\n\nyou: ok\n\nme: two?\n\nyou: ok\n\nme: three?\n\nyou: 3\n\nnow i say:\n\nfour?\n"), "{told}");
        assert!(!told.contains("secret") && !told.contains("notifications"));
        put(&mut ask, &claude, "five?");
        assert!(fake.read("args").lines().nth(3).unwrap().contains("--resume"));
    }

    #[test]
    fn a_conversation_it_has_thrown_away_is_told_again() {
        let script = format!("case \"$*\" in *--resume*) echo 'No conversation found with session ID: s-1' >&2; exit 1;; esac\n{OK}");
        let fake = Fake::new("forgotten", &script);
        let mut ask = Ask::default();
        put(&mut ask, &fake.claude(), "one?");
        put(&mut ask, &fake.claude(), "two?");
        assert_eq!((ask.thread()[1].answer.as_str(), &ask.thread()[1].status), ("ok", &Status::Done));
        assert!(fake.read("input").ends_with("two?\nour conversation so far:\n\nme: one?\n\nyou: ok\n\nnow i say:\n\ntwo?\n"));
    }

    #[test]
    fn what_goes_wrong_is_said_in_its_own_words() {
        let one = |name: &str, script: &str| {
            let fake = Fake::new(name, script);
            let mut ask = Ask::default();
            put(&mut ask, &fake.claude(), "why?");
            (ask.thread()[0].answer.clone(), ask.thread()[0].status.clone())
        };
        let failed = |why: &str| Status::Failed(AskError::Claude(why.into()));
        let login = r#"echo '{"type":"result","subtype":"success","is_error":true,"result":"Not logged in · Please run /login"}'; exit 1"#;
        assert_eq!(one("login", login), (String::new(), failed("Not logged in · Please run /login")));
        assert_eq!(one("option", "echo \"error: unknown option\" >&2; exit 1"), (String::new(), failed("error: unknown option")));
        let half = OK.lines().take(6).collect::<Vec<_>>().join("\n") + "\nEND\n";
        assert_eq!(one("half", &half), ("o".into(), Status::Failed(AskError::Cut)));
        // Without partial messages the end has it all.
        assert_eq!(one("whole", r#"echo '{"type":"result","is_error":false,"result":"ok"}'"#), ("ok".into(), Status::Done));

        let mut ask = Ask::default();
        put(&mut ask, &Claude { program: Some("no-such-claude".into()), ..Claude::default() }, "why?");
        assert_eq!(ask.thread()[0].status, Status::Failed(AskError::NoClaude));
        let mut ask = Ask::default();
        put(&mut ask, &Claude { program: None, ..Claude::default() }, "why?");
        assert_eq!(ask.thread()[0].status, failed("dry run, not started"));
    }

    #[test]
    fn stopping_ends_it_in_the_middle_of_an_answer() {
        let fake = Fake::new("stop", &(OK.lines().take(6).collect::<Vec<_>>().join("\n") + "\nEND\nexec sleep 60\n"));
        let claude = fake.claude();
        let begun = std::time::Instant::now();
        let mut ask = Ask::default();
        let Some(Job::Assistant(request)) = ask.put("why?", &[], &config()) else { panic!() };
        let mut heard = 0;
        run(&claude, request, &claude.stop, |_| {
            heard += 1;
            if heard == 2 {
                claude.stop.now();
            }
        });
        assert_eq!(heard, 2);
        assert!(claude.stop.wait().is_none(), "nothing is left behind");
        assert!(begun.elapsed().as_secs() < 20);
    }
}

//! What a model may ask for: to read the config or a file, to change a value
//! in the config, to run a program. Each is a proposal: it stands in the
//! thread, and nothing happens until the user says yes to it. Only what an
//! Ollama on this machine reads is answered at once.
//!
//! With `[ask] approve = "auto"` a proposal needs no yes, unless it wants to
//! be root or sets what acts later ([`LATER`]). What is refused is refused in
//! both: characters nobody can see, and the assistant's hand on its own tools.
//!
//! Quickshell's names for the config; there a change needed no yes.

use super::door::Caller;
use super::{Approve, Ask, Did, Icon, Job, Message, PICTURE_SIDE, Picture, Shown, Status, Stop, Tool, Who, start};
use crate::snip::Frame;
use crate::config::{self, Config};
use crate::control::dry_run;
use serde_json::{Value, json};
use std::io::Read;
use std::path::Path;
use std::time::Duration;

const READ: &str = "get_shell_config";
const SET: &str = "set_shell_config";
const RUN: &str = "run_command";
const FILE: &str = "read_file";
const SEE: &str = "see_screen";
const SHOW: &str = "show_picture";
/// The start of a command's output, or of a file, that is shown and told.
const OUTPUT: u64 = 16 * 1024;
/// A folder is told by this many names.
const NAMES: usize = 200;

/// Something that waits for a yes or a no.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Proposal {
    /// Counted through the conversation: `/approve 2`.
    pub number: usize,
    /// Where it was made.
    pub exchange: usize,
    pub what: What,
    /// The assistant wants it, and hears how it went. Else the user pressed
    /// `run` on a block of code.
    pub asked: bool,
    /// It needs no yes and only waits for its turn.
    auto: bool,
    /// The assistant is in the middle of its answer and waits.
    pub(super) to: Option<Caller>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum What {
    /// `key` as in `bar.workspaces`.
    Set { key: String, value: String },
    /// A program and its arguments, started as they stand: no shell reads them.
    Run(Vec<String>),
    /// The start of a file, or the names in a folder.
    Look(String),
    /// The shell's config.
    Config,
    /// Look at the windows on this monitor; empty: the one that has the focus.
    /// `show`: the user wants to see it too.
    Screen { monitor: String, show: bool },
    /// Put a picture in the thread: a file, or an https address.
    Show(String),
    /// Upload the picture that was asked about to this host, and open Google
    /// Lens on it. The shell offers it, never the assistant.
    Lens { picture: Picture, host: String },
}

/// The three words under a proposal.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    Yes,
    /// Yes, and to this program from now on.
    Always,
    No,
}

pub(super) fn offer(tools: &[Tool]) -> Value {
    let tool = |name, description, properties: Value| {
        let required: Vec<&String> = properties.as_object().into_iter().flat_map(|p| p.keys()).collect();
        json!({ "type": "function", "function": { "name": name, "description": description,
            "parameters": { "type": "object", "properties": properties, "required": required } } })
    };
    let text = |description: &str| json!({ "type": "string", "description": description });
    let mut all = Vec::new();
    if tools.contains(&Tool::Settings) {
        all.push(tool(READ, "Get the desktop shell's config, as TOML.", json!({})));
        all.push(tool(
            SET,
            "Propose a new value for one key of the desktop shell's config. The user decides. Use get_shell_config first.",
            json!({ "key": text("The section and the key, e.g. `bar.workspaces`. Never guess it."), "value": text("The value, e.g. `true` or `day`") }),
        ));
    }
    if tools.contains(&Tool::Files) {
        all.push(tool(FILE, "Read the start of a text file, or the names in a folder.", json!({ "path": text("An absolute path, or one that starts with ~/") })));
    }
    if tools.contains(&Tool::Screen) {
        let properties = json!({ "monitor": text("The monitor's name, e.g. DP-2. Empty: the one the user asks from"), "show": { "type": "boolean", "description": "true when the user wants to have the screenshot in front of them" } });
        all.push(tool(SEE, "Look at the windows on one monitor as they are now. The desktop's own panels and the wallpaper are not in the picture.", properties));
    }
    let places: Vec<&str> = [(Tool::Files, "an absolute path of an image file on this machine"), (Tool::Web, "the https address of an image file itself, not of a page")].into_iter().filter(|(t, _)| tools.contains(t)).map(|(_, place)| place).collect();
    if !places.is_empty() {
        all.push(tool(SHOW, "Show the user a picture in this panel. It fetches the address by itself and needs no permission: never download a picture first. You do not see it yourself, only whether it worked; if it did not, try another address.", json!({ "from": text(&places.join(", or ")) })));
    }
    if tools.contains(&Tool::Run) {
        let arguments = json!({ "type": "array", "items": { "type": "string" }, "description": "The program, then each of its arguments. No shell reads them: no pipes, no quotes." });
        all.push(tool(RUN, "Propose to run a program and get its output. The user decides. Only for quick programs that need no input.", json!({ "arguments": arguments })));
    }
    Value::Array(all)
}

/// A word as a shell would want it written. For the eye only: nothing is
/// ever given to a shell.
fn quoted(word: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "_@%+=:,./-".contains(c);
    if !word.is_empty() && word.chars().all(plain) { word.into() } else { format!("'{}'", word.replace('\'', "'\\''")) }
}

/// It wants to be root, or somebody else, by itself or somewhere in what it
/// gives a shell. Too often is fine here: it only asks.
// shortcut: by name; a script that calls sudo inside is not known, but then sudo itself wants the password.
fn wants_root(argv: &[String]) -> bool {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    argv.iter().flat_map(|a| a.split(move |c| !word(c))).any(|w| ["sudo", "sudoedit", "doas", "su", "pkexec", "run0"].contains(&w))
}

/// Keys that act later and unseen: a program the shell will start, a place it
/// will send something to, what the assistant is told first, who opens the lock.
const LATER: [&str; 11] = [
    "ask.prompt", "ask.url", "lock.pam", "ocr.reader", "ocr.translate", "snip.editor", "snip.other_editor", "snip.search_host", "snip.search_page", "song.recognize", "weather.url",
];

/// A program that runs what its arguments say: a yes to it is no yes to them.
// shortcut: by name only, so another program that starts programs is not known; make it a config list if that bites.
fn wraps(program: &str) -> bool {
    const NAMES: [&str; 22] = [
        "sh", "bash", "zsh", "fish", "dash", "env", "sudo", "doas", "su", "pkexec", "xargs", "nohup", "setsid", "nice", "timeout", "watch", "find", "python",
        "python3", "perl", "ruby", "node",
    ];
    NAMES.contains(&program.rsplit('/').next().unwrap_or(program))
}

impl What {
    fn tool(&self) -> &'static str {
        match self {
            What::Set { .. } => SET,
            What::Run(_) => RUN,
            What::Look(_) => FILE,
            What::Config => READ,
            What::Screen { .. } => SEE,
            What::Show(_) => SHOW,
            What::Lens { .. } => "",
        }
    }

    /// The caption over it.
    pub fn caption(&self) -> &'static str {
        match self {
            What::Set { .. } => "wants to set",
            What::Run(_) => "wants to run",
            What::Look(_) | What::Config => "wants to read",
            What::Screen { .. } => "wants to see",
            What::Show(_) => "wants to show",
            What::Lens { .. } => "google lens instead?",
        }
    }

    /// The word that says yes.
    pub fn yes(&self) -> &'static str {
        match self {
            What::Set { .. } => "set",
            What::Run(_) => "run",
            What::Look(_) | What::Config => "read",
            What::Screen { .. } => "look",
            What::Show(_) => "show",
            What::Lens { .. } => "search",
        }
    }

    /// In full, as it will be done.
    pub fn shown(&self) -> String {
        match self {
            What::Set { key, value } => format!("{key} = {value}"),
            What::Run(argv) => argv.iter().map(|a| quoted(a)).collect::<Vec<_>>().join(" "),
            What::Look(path) => path.clone(),
            What::Config => "the shell's settings".into(),
            What::Screen { monitor, .. } if monitor.is_empty() => "the windows on this monitor".into(),
            What::Screen { monitor, .. } => format!("the windows on {monitor}"),
            What::Show(from) => from.clone(),
            What::Lens { host, .. } => format!("uploads the picture to {host}, where anybody with its address can see it"),
        }
    }

    /// The file that would run, for `always`. `None`: it runs nothing.
    fn program(&self) -> Option<String> {
        let What::Run(argv) = self else { return None };
        let name = argv.first()?;
        if name.contains('/') {
            return Some(name.clone());
        }
        let found = std::env::var_os("PATH").and_then(|paths| std::env::split_paths(&paths).map(|dir| dir.join(name)).find(|p| p.is_file()));
        Some(found.map_or_else(|| name.clone(), |p| p.display().to_string()))
    }

    /// `always` can be kept for it.
    pub fn may_always(&self) -> bool {
        self.program().is_some_and(|p| !wraps(&p))
    }

    /// The line that says it was not done.
    fn refused(&self, why: &str) -> Did {
        match self {
            What::Set { key, .. } => Did::new(Icon::Tool, format!("did not set {key}"), why),
            What::Run(_) => Did::new(Icon::Keys, "did not run", why),
            What::Look(path) => Did::new(Icon::Folder, format!("did not look at {path}"), why),
            What::Config => Did::new(Icon::Tool, "did not read the shell's settings", why),
            What::Screen { .. } => Did::new(Icon::Look, "did not look at the screen", why),
            What::Show(from) => Did::new(sign(from), format!("did not show {from}"), why),
            What::Lens { .. } => Did::new(Icon::Look, "did not ask google lens", why),
        }
    }

    /// Blocking. In a dry run nothing is changed and nothing runs. What the
    /// assistant hears, and the line for the thread.
    pub(super) fn carry_out(&self, config: &Config, path: &Path, stop: &Stop) -> (Message, Did) {
        let (said, did) = match self {
            What::Look(path) => look(path),
            What::Config => settings(config),
            What::Screen { monitor, show } => {
                let (turn, did) = match see(monitor) {
                    Ok((name, others, frame)) => seen(&name, &others, frame, *show),
                    Err(e) => (Message::tool(SEE, format!("error: {e}")), Did { full: e, ..self.refused("it did not work") }),
                };
                return (turn, did);
            }
            What::Show(from) => match picture(from) {
                Ok((frame, (w, h))) => {
                    let did = Did { open: true, picture: Some(Shown::new(Picture(frame.into()))), ..Did::new(sign(from), format!("showed {}", place(from)), format!("{w} x {h}")) };
                    (format!("the user sees it now, {w} x {h}."), did)
                }
                Err(e) => (format!("error: {e}"), Did { full: e, ..self.refused("it did not work") }),
            },
            _ if dry_run() => {
                tracing::warn!("dry run, not done: {self:?}");
                ("dry run, not done.".into(), self.refused("dry run"))
            }
            What::Lens { picture, host } => {
                let snip = config::Snip { search_host: host.clone(), ..config.snip.clone() };
                let page = crate::snip::search(crate::snip::runner(), &picture.0, &snip, &crate::snip::private_dir());
                match page.and_then(|page| crate::apps::spawn(&["xdg-open".into(), page]).map_err(|e| e.to_string())) {
                    Ok(()) => (String::new(), Did::new(Icon::Look, "asked google lens", "it is in the browser")),
                    Err(e) => (String::new(), Did { full: e, ..self.refused("it did not work") }),
                }
            }
            What::Set { key, value } => match config::write_key(path, key, value) {
                Ok(()) => (format!("{key} is {value} now."), Did::new(Icon::Tool, format!("set {key}"), value.clone())),
                Err(e) => (format!("not done: {e}"), Did { full: e.to_string(), ..self.refused("it did not work") }),
            },
            What::Run(argv) => match ran(argv, stop) {
                Ok((out, end)) => (format!("{out}\nit {end}.").trim_start().into(), Did { full: out, ..Did::new(Icon::Keys, format!("ran {}", self.shown().replace('\n', " ")), end) }),
                Err(e) => (format!("not done: {e}"), Did { full: e.to_string(), ..self.refused("it did not start") }),
            },
        };
        (Message::tool(self.tool(), said), did)
    }
}

fn on_web(from: &str) -> bool {
    from.starts_with("https://")
}

/// The site, or the path.
fn place(from: &str) -> &str {
    from.strip_prefix("https://").map_or(from, |rest| rest.split('/').next().unwrap_or(rest))
}

fn sign(from: &str) -> Icon {
    if on_web(from) { Icon::Look } else { Icon::Folder }
}

/// The windows on a monitor, its name and those of the others.
fn see(monitor: &str) -> Result<(String, Vec<String>, Frame), String> {
    let mut all = crate::hypr::monitors().map_err(|e| e.to_string())?;
    let names = |all: &[crate::hypr::Monitor]| all.iter().map(|m| m.name.clone()).collect::<Vec<_>>();
    let at = all.iter().position(|m| if monitor.is_empty() { m.focused } else { m.name == monitor });
    let one = all.swap_remove(at.ok_or_else(|| format!("there is no monitor {monitor}. there are {}", names(&all).join(", ")))?);
    Ok((one.name, names(&all), crate::flash::eye::windows(&one.active_workspace.name)?))
}

/// What is told of a look at the screen, and its line. The user can always
/// see what was seen.
fn seen(monitor: &str, others: &[String], frame: Frame, show: bool) -> (Message, Did) {
    let picture = Picture(frame.at_most(PICTURE_SIDE).into());
    let mut said = format!("the windows on {monitor} now.");
    if !others.is_empty() {
        said += &format!(" there is also {}.", others.join(", "));
    }
    if show {
        said += " the user sees the picture too.";
    }
    let did = Did { open: show, picture: Some(Shown::new(picture.clone())), ..Did::new(Icon::Look, format!("looked at {monitor}"), "") };
    (Message { picture: Some(picture), ..Message::tool(SEE, said) }, did)
}

/// A picture to show, and its own size. One from the web is fetched as the
/// covers are, with their limits, and only shown: nobody is told what is in it.
fn picture(from: &str) -> Result<(Frame, (u32, u32)), String> {
    let fetched = || crate::media::cover::fetch(&*crate::control::runner(), from, &crate::snip::private_dir().join("hyprshell-shown")).ok_or("it could not be fetched");
    let path = if on_web(from) { fetched()? } else { from.into() };
    let all = crate::pictures::decode(&path, (1000, 1000))?;
    let size = all.dimensions();
    // What is transparent in it was made to lie on a page.
    let on_white = |p: &image::Rgba<u8>| [0, 1, 2].map(|i| ((u32::from(p[i]) * u32::from(p[3]) + 255 * (255 - u32::from(p[3])) + 127) / 255) as u8);
    let frame = Frame { width: size.0, height: size.1, rgb: all.pixels().flat_map(on_white).collect() };
    Ok((frame.at_most(PICTURE_SIDE), size))
}

/// What a program printed, and how it ended.
fn ran(argv: &[String], stop: &Stop) -> std::io::Result<(String, String)> {
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    let mut out = start::start(&argv, None, "", stop)?;
    let mut said = Vec::new();
    out.by_ref().take(OUTPUT).read_to_end(&mut said)?;
    let more = std::io::copy(&mut out, &mut std::io::sink())?;
    let code = stop.wait().transpose()?.and_then(|status| status.code());
    let said = String::from_utf8_lossy(&said);
    let said: String = said.chars().filter(|c| !hides(*c)).collect();
    let cut = if more > 0 { "\n(cut here)" } else { "" };
    Ok((format!("{}{cut}", said.trim()), code.map_or("was stopped".into(), |code| format!("ended with {code}"))))
}

/// How long a proposal has to stand still before a yes or a no counts. A
/// press sooner was meant for something else: what was there before, or the
/// other half of a double click. Firefox holds its dialogs' buttons as long.
const READ_FIRST: Duration = Duration::from_secs(1);

/// A letter written from the right. Between two of them the signs of a
/// command stand in another order than the one they run in.
fn turns(c: char) -> bool {
    matches!(c, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{fefc}' | '\u{10800}'..='\u{10fff}' | '\u{1e800}'..='\u{1efff}')
}

/// A character that shows as nothing, or turns what stands around it.
fn hides(c: char) -> bool {
    (c.is_control() && c != '\n' && c != '\t') || matches!(c, '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}' | '\u{180e}' | '\u{2800}' | '\u{3164}' | '\u{ffa0}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{e0000}'..='\u{e0fff}')
}

/// What a call was given, also when the model wrote the object as text.
fn given(call: &Value) -> Value {
    let given = &call["function"]["arguments"];
    given.as_str().and_then(|text| serde_json::from_str(text).ok()).unwrap_or_else(|| given.clone())
}

fn settings(config: &Config) -> (String, Did) {
    (config.shown(), Did::new(Icon::Tool, "read the shell's settings", ""))
}

/// What a call asks for, or what the model is told instead.
fn read(call: &Value, now: &toml::Table, offered: &[Tool]) -> Result<What, String> {
    let name = call["function"]["name"].as_str().unwrap_or_default();
    let given = given(call);
    Ok(match name {
        SET if offered.contains(&Tool::Settings) => {
            let key = given["key"].as_str().unwrap_or_default().trim().to_string();
            let value = given["value"].as_str().map_or_else(|| given["value"].to_string(), Into::into);
            // `ask` alone is a whole section.
            if ["ask", "ask.tools", "ask.approve"].contains(&key.as_str()) {
                return Err("only the user changes what you may do, in the list of tools".into());
            }
            config::changed(&toml::to_string(now).unwrap_or_default(), &key, &value)?;
            What::Set { key, value }
        }
        RUN if offered.contains(&Tool::Run) => {
            let list = given["arguments"].as_array().ok_or("the arguments are a list: the program, then each argument")?;
            let argv: Option<Vec<String>> = list.iter().map(|a| a.as_str().map(String::from)).collect();
            match argv.filter(|argv| argv.first().is_some_and(|program| !program.trim().is_empty())) {
                Some(argv) => What::Run(argv),
                None => return Err("there is no program to run".into()),
            }
        }
        FILE if offered.contains(&Tool::Files) => What::Look(asked_path(&given)),
        SEE if offered.contains(&Tool::Screen) => {
            What::Screen { monitor: given["monitor"].as_str().unwrap_or_default().trim().into(), show: given["show"] == true }
        }
        SHOW if offered.contains(&Tool::Web) && on_web(given["from"].as_str().unwrap_or_default().trim()) => What::Show(given["from"].as_str().unwrap_or_default().trim().into()),
        SHOW if offered.contains(&Tool::Files) => {
            let path = asked_path(&json!({ "path": given["from"] }));
            if !path.starts_with('/') || given["from"].as_str().unwrap_or_default().contains("://") {
                return Err("give an absolute path, or an https address if you may use the web".into());
            }
            What::Show(path)
        }
        SHOW if offered.contains(&Tool::Web) => return Err("give the https address of an image".into()),
        READ if offered.contains(&Tool::Settings) => What::Config,
        _ => return Err(format!("there is no tool {name}")),
    })
}

fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

fn asked_path(given: &Value) -> String {
    let path = crate::snip::folder(given["path"].as_str().unwrap_or_default().trim(), &std::env::home_dir().unwrap_or_default());
    path.display().to_string()
}

/// The start of a file, or the names in a folder: what the model is told,
/// and the line for the thread.
fn look(path: &str) -> (String, Did) {
    let path = Path::new(path);
    let line = |came: String| Did::new(Icon::Folder, format!("looked at {}", path.display()), came);
    let found = std::fs::metadata(path).and_then(|meta| {
        if meta.is_dir() {
            let mut names: Vec<String> = std::fs::read_dir(path)?.flatten().map(|f| f.file_name().to_string_lossy().into_owned()).collect();
            names.sort();
            let all = names.len();
            names.truncate(NAMES);
            return Ok((names.join("\n"), count(all, "name")));
        }
        if !meta.is_file() {
            return Err(std::io::Error::other("it is neither a file nor a folder"));
        }
        let mut start = Vec::new();
        std::fs::File::open(path)?.take(OUTPUT).read_to_end(&mut start)?;
        let text: String = String::from_utf8_lossy(&start).chars().filter(|c| !hides(*c)).collect();
        let cut = if meta.len() > OUTPUT { "\n(cut here)" } else { "" };
        Ok((format!("{text}{cut}"), count(text.lines().count(), "line")))
    });
    match found {
        Ok((text, came)) => (text, line(came)),
        Err(e) => (format!("error: {e}"), line("could not".into())),
    }
}

impl Ask {
    /// The assistant has ended with these calls: answer what may be answered,
    /// and put the rest before the user.
    pub(super) fn called(&mut self, id: usize, config: &Config) -> Option<Job> {
        let offered = self.offered(&config.ask);
        let calls = self.thread.iter().find(|e| e.id == id)?.turns.last()?.tool_calls.clone();
        let now = toml::Table::try_from(config).unwrap_or_default();
        for call in calls {
            let wish = read(&call, &now, &offered);
            // It stays on this machine.
            let (said, did) = match &wish {
                Ok(What::Config) => settings(config),
                Ok(What::Look(path)) => look(path),
                _ => {
                    if let Err(why) = wish.and_then(|what| self.propose(id, what, true, None, config)) {
                        let name = call["function"]["name"].as_str().unwrap_or_default();
                        self.thread.iter_mut().find(|e| e.id == id)?.turns.push(Message::tool(name, format!("error: {why}")));
                    }
                    continue;
                }
            };
            let e = self.thread.iter_mut().find(|e| e.id == id)?;
            e.turns.push(Message::tool(call["function"]["name"].as_str().unwrap_or_default(), said));
            e.did.push(did);
        }
        if let Some(job) = self.go(id) {
            return Some(job);
        }
        if self.proposals.iter().any(|p| p.exchange == id) {
            // It waits for the user.
            self.thread.iter_mut().filter(|e| e.id == id).for_each(|e| e.status = Status::Done);
            self.changes += 1;
            return None;
        }
        self.request(id, config)
    }

    /// The assistant wants this in the middle of its answer, and waits.
    pub(super) fn call(&mut self, id: usize, call: &Value, caller: Caller, config: &Config) -> Option<Job> {
        let now = toml::Table::try_from(config).unwrap_or_default();
        let wish = read(call, &now, &self.offered(&config.ask));
        if let Err(why) = wish.and_then(|what| self.propose(id, what, true, Some(caller.clone()), config)) {
            caller.tell(format!("error: {why}"));
        }
        self.go(id)
    }

    /// Put something before the user, or say why not: what gets a yes must be
    /// what is read. The only place a proposal is made.
    fn propose(&mut self, id: usize, what: What, asked: bool, to: Option<Caller>, config: &Config) -> Result<(), String> {
        if what.shown().contains(|c| hides(c) || turns(c)) {
            return Err("it has characters nobody can see, or that turn what stands beside them".into());
        }
        self.proposed += 1;
        self.moved = self.now;
        let held = match &what {
            What::Run(argv) => wants_root(argv),
            What::Set { key, .. } => LATER.contains(&key.as_str()),
            What::Look(_) | What::Config | What::Screen { .. } | What::Show(_) => false,
            // Everybody could see the picture.
            What::Lens { .. } => true,
        };
        // It tells the assistant nothing.
        let shows = matches!(what, What::Show(_));
        let auto = shows || (config.ask.approve == Approve::Auto && !held) || what.program().is_some_and(|p| self.always.contains(&p));
        self.proposals.push(Proposal { number: self.proposed, exchange: id, what, asked, auto, to });
        Ok(())
    }

    /// An answer about a picture has ended: Google Lens may know more.
    pub(super) fn offer_lens(&mut self, id: usize, config: &Config) {
        let host = &config.snip.search_host;
        let picture = self.thread.iter().find(|e| e.id == id).and_then(|e| e.picture.clone());
        if let Some(picture) = picture.filter(|_| !host.is_empty()) {
            let _ = self.propose(id, What::Lens { picture, host: host.clone() }, false, None, config);
        }
    }

    /// The next one of this exchange that needs no question, as a job.
    pub(super) fn go(&mut self, id: usize) -> Option<Job> {
        let at = self.proposals.iter().position(|p| p.exchange == id && p.auto)?;
        let Proposal { what, asked, to, .. } = self.proposals.remove(at);
        self.moved = self.now;
        self.begin(id, what, asked, to)
    }

    fn begin(&mut self, id: usize, what: What, tell: bool, to: Option<Caller>) -> Option<Job> {
        let e = self.thread.iter_mut().find(|e| e.id == id)?;
        e.status = Status::Pending;
        e.doing += 1;
        Some(Job::Do { id, what, tell, to })
    }

    /// `run` on a block of code that is a shell's: it waits for a yes like
    /// anything the assistant wants, and nobody is told what it printed.
    pub fn run_block(&mut self, id: usize, lang: &str, code: &str, config: &Config) -> Option<Job> {
        let shell = if matches!(lang, "bash" | "zsh" | "fish") { lang } else { "sh" };
        let what = What::Run(vec![shell.into(), "-c".into(), code.into()]);
        if self.proposals.iter().any(|p| p.exchange == id && p.what == what) || !self.thread.iter().any(|e| e.id == id) {
            return None;
        }
        let refused = what.refused("it hides something");
        if let (Err(full), Some(e)) = (self.propose(id, what, false, None, config), self.thread.iter_mut().find(|e| e.id == id)) {
            e.did.push(Did { full, ..refused });
        }
        self.go(id)
    }

    /// What waits has been there for long enough to be read.
    fn readable(&self) -> bool {
        self.now >= self.moved + READ_FIRST
    }

    /// A press on one of the three words under a proposal.
    pub fn permit(&mut self, number: usize, verdict: Verdict, config: &Config) -> Option<Job> {
        let at = self.proposals.iter().position(|p| p.number == number).filter(|_| self.readable())?;
        self.moved = self.now;
        let Proposal { exchange: id, what, asked, to, .. } = self.proposals.remove(at);
        self.changes += 1;
        if verdict == Verdict::Always && what.may_always() {
            self.always.extend(what.program());
        }
        if verdict != Verdict::No {
            return self.begin(id, what, asked, to);
        }
        let e = self.thread.iter_mut().find(|e| e.id == id)?;
        e.did.push(what.refused("you said no"));
        if let Some(to) = to {
            to.tell("the user said no");
            return None;
        }
        if !asked {
            return None;
        }
        // A no is an answer as well: the assistant goes on from it, once all
        // it asked for in one go is decided.
        e.turns.push(Message::tool(what.tool(), "the user said no"));
        let waits = e.doing > 0 || self.proposals.iter().any(|p| p.exchange == id);
        if waits || config.ask.backend != Who::Ollama {
            return None;
        }
        self.request(id, config)
    }

    /// `/approve` and `/deny`: `which` is a number, or nothing when only one
    /// proposal waits.
    pub(super) fn decide(&mut self, asked: &str, yes: bool, which: &str, config: &Config) -> Option<Job> {
        let found = match (which, self.proposals.as_slice()) {
            (_, []) => return self.line(asked, "nothing waits for that."),
            ("", [one]) => Some(one.number),
            _ => self.proposals.iter().find(|p| p.number.to_string() == which).map(|p| p.number),
        };
        let Some(number) = found else {
            let verb = if yes { "/approve" } else { "/deny" };
            let list: Vec<String> = self.proposals.iter().map(|p| format!("{verb} {}", p.number)).collect();
            return self.line(asked, format!("say which one: {}.", list.join(", ")));
        };
        if !self.readable() {
            return self.line(asked, "that has only just come. read it first.");
        }
        self.permit(number, if yes { Verdict::Yes } else { Verdict::No }, config)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Event, Hand, List, NOTES, PICTURE_SIDE, Reply, Role, SMALL, Settings};
    use crate::snip::Frame;
    use super::*;

    fn call(name: &str, arguments: Value) -> Value {
        json!({ "id": "c1", "function": { "name": name, "arguments": arguments } })
    }

    fn run(argv: &[&str]) -> Value {
        call(RUN, json!({ "arguments": argv }))
    }

    /// The assistant says this and wants these.
    fn answer(ask: &mut Ask, id: usize, said: &str, calls: Vec<Value>) -> Option<Job> {
        let c = Config::default();
        for event in [Event::Piece(said.into()), Event::Calls(calls)] {
            assert_eq!(ask.apply(Reply { id, event }, &c), None);
        }
        let next = ask.apply(Reply { id, event: Event::Done }, &c);
        ask.now += READ_FIRST;
        next
    }

    fn asked(ask: &mut Ask, text: &str) -> Option<Job> {
        ask.now += READ_FIRST;
        ask.put(text, &[("mail", "secret", false)], &Config::default())
    }

    fn roles(job: &Option<Job>) -> Vec<(Role, String)> {
        let Some(Job::Assistant(request)) = job else { panic!("{job:?}") };
        request.messages[1..].iter().map(|m| (m.role, m.content.clone())).collect()
    }

    fn last(ask: &Ask) -> &str {
        &ask.thread().last().unwrap().answer
    }

    fn ran_as(ask: &mut Ask, id: usize, what: &What, out: &str) -> Option<Job> {
        let did = Did { full: out.into(), ..Did::new(Icon::Keys, format!("ran {}", what.shown()), "ended with 0") };
        ask.apply(Reply { id, event: Event::Ran { turn: Message::tool(RUN, format!("{out}\nit ended with 0.")), did, tell: true, to: None } }, &Config::default())
    }

    #[test]
    fn reading_the_config_goes_on_by_itself_but_not_for_ever() {
        let mut ask = Ask::default();
        let id = asked(&mut ask, "what is on?").unwrap().id();
        for round in 1..=4 {
            let next = answer(&mut ask, id, if round == 1 { "i look." } else { "" }, vec![call(READ, json!({}))]);
            let told = roles(&next);
            let (Role::Tool, text) = told.last().unwrap() else { panic!() };
            assert!(text.contains("workspaces = 9"), "{text}");
            let Some(Job::Assistant(request)) = next else { panic!() };
            assert_eq!(!request.tools.is_empty(), round < 4);
        }
        assert!(ask.pending(id));
        assert_eq!(ask.apply(Reply { id, event: Event::Piece("eight.".into()) }, &Config::default()), None);
        assert_eq!(answer(&mut ask, id, "", vec![]), None);
        assert_eq!(last(&ask), "i look.\n\neight.");
        assert_eq!(ask.thread()[0].did.len(), 4);
        assert_eq!(ask.thread()[0].did[0].what, "read the shell's settings");
    }

    #[test]
    fn a_program_waits_for_its_yes_and_the_assistant_goes_on_with_the_output() {
        let mut ask = Ask::default();
        let id = asked(&mut ask, "updates?").unwrap().id();
        assert_eq!(answer(&mut ask, id, "i can look.", vec![run(&["pacman", "-Qu"])]), None);
        // Nothing of it is in the answer: the panel draws what waits.
        assert_eq!(last(&ask), "i can look.");
        assert_eq!(ask.thread()[0].status, Status::Done);
        let [waits] = ask.proposals() else { panic!() };
        assert_eq!((waits.what.caption(), waits.what.shown().as_str(), waits.what.yes(), waits.asked), ("wants to run", "pacman -Qu", "run", true));
        let waits = waits.clone();
        // Something else in between leaves it waiting.
        asked(&mut ask, NOTES);
        let job = ask.permit(waits.number, Verdict::Yes, &Config::default());
        let Some(Job::Do { id: same, what, tell: true, .. }) = job else { panic!("{job:?}") };
        assert_eq!((same, &what), (id, &What::Run(vec!["pacman".into(), "-Qu".into()])));
        assert!(ask.proposals().is_empty() && ask.pending(id));
        let next = ran_as(&mut ask, id, &what, "linux 7.3");
        let told = roles(&next);
        assert_eq!(told.iter().map(|(role, _)| *role).collect::<Vec<_>>(), [Role::User, Role::Assistant, Role::Tool]);
        assert_eq!(told[2].1, "linux 7.3\nit ended with 0.");
        assert!(!format!("{next:?}").contains("secret"));
        answer(&mut ask, id, "one update.", vec![]);
        let e = &ask.thread()[0];
        assert_eq!(e.answer, "i can look.\n\none update.");
        assert_eq!((e.did[0].what.as_str(), e.did[0].came.as_str(), e.did[0].full.as_str(), e.did[0].open), ("ran pacman -Qu", "ended with 0", "linux 7.3", false));
        assert_eq!(asked(&mut ask, "/approve"), None);
        assert_eq!(last(&ask), "nothing waits for that.");
    }

    #[test]
    fn a_no_is_an_answer_as_well() {
        let mut ask = Ask::default();
        let id = asked(&mut ask, "clean up").unwrap().id();
        assert_eq!(answer(&mut ask, id, "", vec![run(&["paccache", "-rk1"])]), None);
        let next = ask.permit(ask.proposals()[0].number, Verdict::No, &Config::default());
        assert_eq!(roles(&next).last().unwrap(), &(Role::Tool, "the user said no".into()));
        assert!(ask.pending(id));
        let did = &ask.thread()[0].did[0];
        assert_eq!((did.what.as_str(), did.came.as_str()), ("did not run", "you said no"));
        answer(&mut ask, id, "then nothing changes.", vec![]);
        assert_eq!(last(&ask), "then nothing changes.");
    }

    #[test]
    fn several_are_decided_one_by_one_and_typing_needs_the_number() {
        let mut ask = Ask::default();
        let id = asked(&mut ask, "do it").unwrap().id();
        let calls = vec![call(SET, json!({ "key": "bar.workspaces", "value": 5 })), call(RUN, json!("{\"arguments\":[\"ls\"]}"))];
        assert_eq!(answer(&mut ask, id, "", calls), None);
        let shown: Vec<_> = ask.proposals().iter().map(|p| (p.what.caption(), p.what.shown(), p.what.may_always())).collect();
        assert_eq!(shown, [("wants to set", "bar.workspaces = 5".into(), false), ("wants to run", "ls".into(), true)]);
        assert_eq!(asked(&mut ask, "/approve"), None);
        assert_eq!(last(&ask), "say which one: /approve 1, /approve 2.");
        // The assistant waits for the other one.
        assert_eq!(asked(&mut ask, "/deny 2"), None);
        assert!(!ask.pending(id));
        let Some(Job::Do { id: same, what: What::Set { key, value }, tell: true, .. }) = asked(&mut ask, "/approve 1") else { panic!() };
        assert_eq!((same, key.as_str(), value.as_str()), (id, "bar.workspaces", "5"));
        let did = Did::new(Icon::Tool, "set bar.workspaces", "5");
        let next = ask.apply(Reply { id, event: Event::Ran { turn: Message::tool(SET, "bar.workspaces is 5 now."), did, tell: true, to: None } }, &Config::default());
        let told = roles(&next);
        assert_eq!(told[told.len() - 2..], [(Role::Tool, "the user said no".into()), (Role::Tool, "bar.workspaces is 5 now.".into())]);
    }

    #[test]
    fn always_counts_for_that_program_until_the_shell_ends() {
        let mut ask = Ask::default();
        let id = asked(&mut ask, "clean up").unwrap().id();
        assert_eq!(answer(&mut ask, id, "", vec![run(&["true", "-rk1"])]), None);
        let Some(Job::Do { what, .. }) = ask.permit(ask.proposals()[0].number, Verdict::Always, &Config::default()) else { panic!() };
        let _ = ran_as(&mut ask, id, &what, "");
        // The next time it runs at once, one after the other, and another program still asks.
        let next = answer(&mut ask, id, "", vec![run(&["true", "-rk2"]), run(&["true", "-rk3"]), run(&["false"])]);
        let Some(Job::Do { what, tell: true, .. }) = next else { panic!("{next:?}") };
        assert_eq!(what, What::Run(vec!["true".into(), "-rk2".into()]));
        let Some(Job::Do { what, .. }) = ran_as(&mut ask, id, &what, "") else { panic!() };
        assert_eq!(what, What::Run(vec!["true".into(), "-rk3".into()]));
        assert_eq!(ran_as(&mut ask, id, &what, ""), None);
        assert_eq!(ask.proposals().iter().map(|p| p.what.shown()).collect::<Vec<_>>(), ["false"]);
        assert!(!ask.pending(id));
        // A shell runs whatever it is given: a yes to it is never for good.
        let mut ask = Ask::default();
        let id = asked(&mut ask, "clean up").unwrap().id();
        assert_eq!(answer(&mut ask, id, "", vec![run(&["sh", "-c", "true"])]), None);
        assert!(!ask.proposals()[0].what.may_always());
        let Some(Job::Do { what, .. }) = ask.permit(ask.proposals()[0].number, Verdict::Always, &Config::default()) else { panic!() };
        let _ = ran_as(&mut ask, id, &what, "");
        assert_eq!(answer(&mut ask, id, "", vec![run(&["sh", "-c", "rm -rf ~"])]), None);
        assert_eq!(ask.proposals().len(), 1);
    }

    #[test]
    fn run_on_a_block_of_code_asks_first_and_tells_nobody() {
        let mut ask = Ask::default();
        let id = asked(&mut ask, "how?").unwrap().id();
        answer(&mut ask, id, "```bash\npacman -Qu | wc -l\n```", vec![]);
        ask.run_block(id, "bash", "pacman -Qu | wc -l", &Config::default());
        ask.run_block(id, "bash", "pacman -Qu | wc -l", &Config::default());
        ask.run_block(99, "bash", "true", &Config::default());
        ask.now += READ_FIRST;
        let [waits] = ask.proposals() else { panic!("{:?}", ask.proposals()) };
        assert_eq!((waits.what.shown().as_str(), waits.asked, waits.what.may_always()), ("bash -c 'pacman -Qu | wc -l'", false, false));
        let Some(Job::Do { what, tell: false, .. }) = ask.permit(waits.number, Verdict::Yes, &Config::default()) else { panic!() };
        assert_eq!(what, What::Run(vec!["bash".into(), "-c".into(), "pacman -Qu | wc -l".into()]));
        assert!(ask.busy());
        let did = Did { full: "3".into(), ..Did::new(Icon::Keys, "ran bash", "ended with 0") };
        let next = ask.apply(Reply { id, event: Event::Ran { turn: Message::tool(RUN, "3\nit ended with 0."), did, tell: false, to: None } }, &Config::default());
        assert_eq!(next, None);
        assert!(!ask.busy() && ask.thread()[0].did[0].open);
        let Some(Job::Assistant(request)) = asked(&mut ask, "and?") else { panic!() };
        assert!(request.messages.iter().all(|m| m.role != Role::Tool));
        // A no leaves a line and nothing else.
        ask.run_block(id, "sh", "a\nb", &Config::default());
        assert_eq!(ask.proposals()[0].what.shown(), "sh -c 'a\nb'");
        ask.now += READ_FIRST;
        assert_eq!(ask.permit(ask.proposals()[0].number, Verdict::No, &Config::default()), None);
        assert_eq!(ask.thread()[0].did[1].what, "did not run");
    }

    #[test]
    fn a_wish_that_makes_no_sense_is_told_so_and_never_shown() {
        for (wish, why) in [
            (call(SET, json!({ "key": "bar.colour", "value": "red" })), "unknown field"),
            (call(SET, json!({ "key": "bar.workspaces", "value": "99" })), "between 1 and 10"),
            (call(SET, json!({ "key": "bar", "value": "1" })), "section"),
            (call(SET, json!({ "key": "ask.approve", "value": "auto" })), "only the user"),
            (call(SET, json!({ "key": " ask.tools", "value": "[\"run\"]" })), "only the user"),
            (call(RUN, json!({})), "a list"),
            (call(RUN, json!({ "arguments": "ls -l" })), "a list"),
            (call(RUN, json!({ "arguments": [] })), "no program"),
            (call(RUN, json!({ "arguments": ["ls", 3] })), "no program"),
            (run(&["ls", "\u{202e}fr- mr"]), "nobody can see"),
            (call("format_disk", json!({})), "no tool format_disk"),
        ] {
            let mut ask = Ask::default();
            let id = asked(&mut ask, "do it").unwrap().id();
            let next = answer(&mut ask, id, "", vec![wish]);
            let told = roles(&next);
            assert!(told.last().unwrap().1.contains(why), "{told:?}");
            assert!(ask.proposals().is_empty() && last(&ask).is_empty());
        }
    }

    #[test]
    fn proposals_end_with_the_conversation() {
        let mut ask = Ask::default();
        let id = asked(&mut ask, "do it").unwrap().id();
        answer(&mut ask, id, "", vec![run(&["ls"])]);
        let kept = ask.chat();
        asked(&mut ask, "/clear");
        assert_eq!(asked(&mut ask, "/approve"), None);
        let mut later = Ask::default();
        later.restore(kept);
        assert_eq!(asked(&mut later, "/approve"), None);
        assert_eq!(last(&later), "nothing waits for that.");
    }

    #[test]
    fn tools_are_for_an_ollama_on_this_machine_and_only_those_that_are_on() {
        let offered = |url: &str, backend, tools: &[Tool]| Ask::default().offered(&Settings { url: url.into(), backend, tools: tools.to_vec(), ..Settings::default() });
        for url in ["http://127.0.0.1:11434", "http://localhost:11434/", "http://localhost", "http://[::1]:1", "http://[::1]"] {
            assert_eq!(offered(url, Who::Ollama, &Tool::ALL), [Tool::Files, Tool::Settings, Tool::Run], "{url}");
        }
        assert!(offered("http://127.0.0.1", Who::Ollama, &[]).is_empty() && offered("http://10.0.0.2", Who::Claude, &[]).is_empty());
        // Claude has them wherever an Ollama is, and the web.
        assert_eq!(offered("http://10.0.0.2", Who::Claude, &Tool::ALL), [Tool::Web, Tool::Files, Tool::Settings, Tool::Run]);
        for url in ["http://10.0.0.2:11434", "http://127.0.0.1@evil.example/", "http://localhost.evil.example", "http://127.0.0.1:1@evil.example"] {
            assert!(offered(url, Who::Ollama, &Tool::ALL).is_empty(), "{url}");
        }
        let names = |tools: &[Tool]| offer(tools).as_array().unwrap().iter().map(|t| t["function"]["name"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!(names(&[Tool::Run]), [RUN]);
        assert_eq!(names(&[Tool::Web]), [SHOW]);
        assert_eq!(names(&[Tool::Screen]), [SEE]);
        assert_eq!(names(&Tool::ALL), [READ, SET, FILE, SEE, SHOW, RUN]);
        // A tool that is off is not there, also when the model calls it.
        let off = Config { ask: Settings { tools: vec![Tool::Files], ..Settings::default() }, ..Config::default() };
        let mut ask = Ask::default();
        let id = ask.put("do it", &[], &off).unwrap().id();
        for event in [Event::Calls(vec![run(&["ls"]), call(READ, json!({}))]), Event::Done] {
            let next = ask.apply(Reply { id, event: event.clone() }, &off);
            assert!(event != Event::Done || roles(&next).iter().filter(|(_, said)| said.contains("there is no tool")).count() == 2);
        }
        assert!(ask.proposals().is_empty());
    }

    #[test]
    fn a_file_is_read_at_once_and_a_folder_is_listed() {
        let dir = std::env::temp_dir().join(format!("hyprshell-ask-look-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("b.txt"), "one\ntwo\u{202e}\n").unwrap();
        std::fs::write(dir.join("a.txt"), "").unwrap();
        let mut ask = Ask::default();
        let id = asked(&mut ask, "what is in it?").unwrap().id();
        let next = answer(&mut ask, id, "", vec![call(FILE, json!({ "path": dir.join("b.txt") })), call(FILE, json!({ "path": dir })), call(FILE, json!({ "path": "/nowhere" }))]);
        let told = roles(&next);
        assert_eq!(told[2..].iter().map(|(_, said)| said.as_str()).collect::<Vec<_>>()[..2], ["one\ntwo\n", "a.txt\nb.txt"]);
        assert!(told[4].1.starts_with("error: "));
        let came: Vec<_> = ask.thread()[0].did.iter().map(|d| d.came.as_str()).collect();
        assert_eq!(came, ["2 lines", "2 names", "could not"]);
        assert_eq!(ask.thread()[0].did[0].what, format!("looked at {}", dir.join("b.txt").display()));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_program_is_run_as_it_stands_heard_and_cut() {
        let run = |argv: &[&str]| ran(&argv.iter().map(|a| a.to_string()).collect::<Vec<_>>(), &Stop::default()).unwrap();
        assert_eq!(run(&["sh", "-c", "echo a; echo b >&2; exit 2"]), ("a\nb".into(), "ended with 2".into()));
        // No shell reads the arguments.
        assert_eq!(run(&["echo", "$HOME; ls", "*"]), ("$HOME; ls *".into(), "ended with 0".into()));
        assert_eq!(run(&["printf", "\\033[1mx\\r"]).0, "[1mx");
        assert_eq!(run(&["true"]), (String::new(), "ended with 0".into()));
        let long = run(&["sh", "-c", "head -c 100000 /dev/zero | tr '\\0' x"]).0;
        assert!(long.len() < 17_000 && long.ends_with("x\n(cut here)"));
        assert_eq!(quoted("a b"), "'a b'");
        assert_eq!(quoted("it's"), "'it'\\''s'");
        assert_eq!(quoted(""), "''");
    }

    #[test]
    fn a_change_that_got_its_yes_is_in_the_file() {
        let path = std::env::temp_dir().join(format!("hyprshell-ask-set-{}.toml", std::process::id()));
        std::fs::write(&path, "[bar]\nworkspaces = 8 # mine\n").unwrap();
        let what = What::Set { key: "bar.workspaces".into(), value: "5".into() };
        let (said, did) = what.carry_out(&Config::default(), &path, &Stop::default());
        assert_eq!((said.tool_name.as_deref(), said.content.as_str()), (Some(SET), "bar.workspaces is 5 now."));
        assert_eq!((did.what.as_str(), did.came.as_str()), ("set bar.workspaces", "5"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "[bar]\nworkspaces = 8 # mine\n");
        assert_eq!(Config::load(&path).unwrap().bar.workspaces, 5);
        std::fs::remove_file(config::local_path(&path)).unwrap();
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn run_on_a_block_of_code_refuses_what_nobody_can_see() {
        // Turned around, hidden, and letters that turn the signs beside them.
        for code in ["true \u{2067}&& touch made \u{2066}# only a test\u{2069}\u{2069}", "ls \u{200b}", "ls \u{61c}", "ls \u{3164}", "echo \u{5d0} && ls"] {
            let mut ask = Ask::default();
            let id = asked(&mut ask, "how?").unwrap().id();
            answer(&mut ask, id, "so.", vec![]);
            ask.run_block(id, "sh", code, &Config::default());
            assert_eq!(ask.proposals(), [], "{code:?}");
            let did = &ask.thread()[0].did[0];
            assert!(did.what == "did not run" && did.came == "it hides something" && did.full.contains("nobody can see"), "{did:?}");
        }
    }

    #[test]
    fn a_permit_names_every_word_of_what_starts() {
        let shown = |argv: &[&str]| What::Run(argv.iter().map(|a| a.to_string()).collect()).shown();
        assert_eq!(shown(&["/tmp/downloads/bash", "-c", "pacman -Q\n"]), "/tmp/downloads/bash -c 'pacman -Q\n'");
        assert_eq!(shown(&["python3", "-c", "a\nb"]), "python3 -c 'a\nb'");
        assert_eq!(shown(&["sh", "-c", "a\nb"]), "sh -c 'a\nb'");
    }

    fn claude(approve: Approve) -> Config {
        Config { ask: Settings { backend: Who::Claude, approve, ..Settings::default() }, ..Config::default() }
    }

    /// Claude is in the middle of an answer.
    fn answering(config: &Config) -> (Ask, usize) {
        let mut ask = Ask::default();
        let id = ask.put("why?", &[], config).unwrap().id();
        ask.now += READ_FIRST;
        (ask, id)
    }

    #[test]
    fn claude_is_told_nothing_of_this_machine_without_a_yes() {
        let c = claude(Approve::Ask);
        let (mut ask, id) = answering(&c);
        let wish = |ask: &mut Ask, call: Value| {
            let (caller, hears) = Caller::new();
            assert_eq!(ask.apply(Reply { id, event: Event::Call(call, caller) }, &c), None);
            hears
        };
        let file = wish(&mut ask, call(FILE, json!({ "path": "/etc/hostname" })));
        let config = wish(&mut ask, call(READ, json!({})));
        let command = wish(&mut ask, run(&["ls"]));
        let shown: Vec<_> = ask.proposals().iter().map(|p| (p.what.caption(), p.what.shown(), p.what.yes(), p.what.may_always())).collect();
        assert_eq!(shown, [("wants to read", "/etc/hostname".into(), "read", false), ("wants to read", "the shell's settings".into(), "read", false), ("wants to run", "ls".into(), "run", true)]);
        assert!(file.try_recv().is_err() && config.try_recv().is_err() && command.try_recv().is_err());
        // What it may never have is refused at once, and hidden signs too.
        let hidden = wish(&mut ask, run(&["ls", "\u{202e}fr- mr"]));
        assert!(hidden.recv().unwrap().text.contains("nobody can see"));

        // The answer is still on its way: enter stops it, but not a yes that is typed.
        assert!(ask.pending(id) && ask.stops());
        ask.field = "/approve 1".into();
        assert!(!ask.stops());
        ask.field.clear();
        ask.now += READ_FIRST;
        let Some(Job::Do { what, tell: true, to: Some(to), .. }) = ask.permit(1, Verdict::Yes, &c) else { panic!() };
        let (turn, did) = what.carry_out(&c, Path::new("/nowhere"), &Stop::default());
        assert_eq!(ask.apply(Reply { id, event: Event::Ran { turn, did, tell: true, to: Some(to) } }, &c), None);
        assert_eq!(file.recv().unwrap().text, std::fs::read_to_string("/etc/hostname").unwrap());
        assert!(ask.pending(id), "it goes on by itself");
        ask.now += READ_FIRST;
        assert_eq!(ask.permit(2, Verdict::No, &c), None);
        assert_eq!(config.recv().unwrap().text, "the user said no");
        assert!(ask.pending(id));
        assert_eq!(ask.thread()[0].did.iter().map(|d| d.what.as_str()).collect::<Vec<_>>(), ["looked at /etc/hostname", "did not read the shell's settings"]);
        // It ended without waiting for the last one.
        assert_eq!(ask.apply(Reply { id, event: Event::Done }, &c), None);
        assert!(ask.proposals().is_empty() && command.recv().is_err());
    }

    #[test]
    fn stop_and_a_new_chat_let_the_caller_go() {
        let c = claude(Approve::Ask);
        for end in [Ask::stop, Ask::fresh] {
            let (mut ask, id) = answering(&c);
            let (caller, hears) = Caller::new();
            assert_eq!(ask.apply(Reply { id, event: Event::Call(run(&["ls"]), caller) }, &c), None);
            end(&mut ask);
            assert!(ask.proposals().is_empty() && hears.recv().is_err());
        }
    }

    #[test]
    fn on_auto_only_what_wants_root_and_what_hides_is_held_back() {
        let c = claude(Approve::Auto);
        let (mut ask, id) = answering(&c);
        let wish = |ask: &mut Ask, call: Value| {
            let (caller, hears) = Caller::new();
            (ask.apply(Reply { id, event: Event::Call(call, caller) }, &c), hears)
        };
        for call in [run(&["ls", "-l"]), run(&["sh", "-c", "ls | wc -l"]), call(FILE, json!({ "path": "/etc/hostname" })), call(SET, json!({ "key": "bar.workspaces", "value": 5 }))] {
            assert!(matches!(wish(&mut ask, call.clone()).0, Some(Job::Do { tell: true, to: Some(_), .. })), "{call}");
        }
        assert!(ask.proposals().is_empty());
        let roots: [&[&str]; 6] = [&["sudo", "true"], &["/usr/bin/pkexec", "true"], &["sh", "-c", "true;sudo true"], &["env", "doas", "true"], &["su"], &["bash", "-c", "$(run0 true)"]];
        for (i, argv) in roots.iter().enumerate() {
            assert_eq!(wish(&mut ask, run(argv)).0, None, "{argv:?}");
            assert_eq!(ask.proposals().len(), i + 1);
        }
        assert_eq!(wish(&mut ask, call(SET, json!({ "key": "snip.editor", "value": "sh -c true" }))).0, None);
        assert_eq!(ask.proposals().last().unwrap().what.shown(), "snip.editor = sh -c true");
        // None of them is misspelled.
        let now = toml::Table::try_from(Config::default()).unwrap();
        assert!(LATER.iter().all(|key| key.split_once('.').is_some_and(|(section, name)| now[section].get(name).is_some())));
        assert!(!wants_root(&["ls".into(), "/usr/share/sudoku".into(), "result".into()]));
        let (job, hears) = wish(&mut ask, run(&["ls", "\u{200b}"]));
        assert!(job.is_none() && hears.recv().unwrap().text.contains("nobody can see"));
        assert!(wish(&mut ask, call(SET, json!({ "key": "ask.approve", "value": "ask" }))).1.recv().unwrap().text.contains("only the user"));

        // An Ollama on this machine too, one after the other; `run` on a block as well.
        let c = Config { ask: Settings { approve: Approve::Auto, ..Settings::default() }, ..Config::default() };
        let mut ask = Ask::default();
        let id = ask.put("do it", &[], &c).unwrap().id();
        assert_eq!(ask.apply(Reply { id, event: Event::Calls(vec![run(&["ls"]), run(&["sudo", "ls"])]) }, &c), None);
        let Some(Job::Do { what, .. }) = ask.apply(Reply { id, event: Event::Done }, &c) else { panic!() };
        assert_eq!((what.shown().as_str(), ask.proposals().len()), ("ls", 1));
        assert!(matches!(ask.run_block(id, "sh", "ls", &c), Some(Job::Do { tell: false, .. })));
    }

    fn halves(w: u32, h: u32) -> Frame {
        Frame { width: w, height: h, rgb: (0..w * h).flat_map(|i| if i % w < w / 2 { [200, 0, 0] } else { [0, 0, 200] }).collect() }
    }

    #[test]
    fn a_picture_is_shown_without_a_question_and_its_pixels_go_to_nobody() {
        let c = claude(Approve::Ask);
        let dir = std::env::temp_dir().join(format!("hyprshell-ask-show-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // Its bytes say what it is, not its name.
        std::fs::write(dir.join("a.txt"), halves(3000, 1500).png().unwrap()).unwrap();
        std::fs::write(dir.join("b.png"), "no picture").unwrap();
        let (mut ask, id) = answering(&c);
        let mut show = |name: &str| {
            let (caller, hears) = Caller::new();
            let job = ask.apply(Reply { id, event: Event::Call(call(SHOW, json!({ "from": dir.join(name) })), caller) }, &c);
            let Some(Job::Do { what, tell: true, to: Some(to), .. }) = job else { panic!("{job:?}") };
            let (turn, did) = what.carry_out(&c, Path::new("/nowhere"), &Stop::default());
            assert_eq!(ask.apply(Reply { id, event: Event::Ran { turn, did, tell: true, to: Some(to) } }, &c), None);
            hears.recv().unwrap()
        };
        let said = show("a.txt");
        assert!(said.picture.is_none() && said.text.contains("3000 x 1500"), "{said:?}");
        let said = show("b.png");
        assert!(said.picture.is_none() && said.text.starts_with("error: "), "{said:?}");
        let [shown, not] = ask.thread()[0].did.as_slice() else { panic!() };
        let picture = shown.picture.as_ref().unwrap();
        assert_eq!((shown.open, shown.came.as_str(), picture.whole.0.width, picture.small.0.width), (true, "3000 x 1500", PICTURE_SIDE, SMALL));
        assert!(not.picture.is_none() && !not.open);
        assert_eq!((place("https://a.example/b/c.png"), place("/a/b.png")), ("a.example", "/a/b.png"));
        // A press hides it, and the kept chat has no pixels.
        ask.unfold(id, 0);
        assert!(!ask.thread()[0].did[0].open);
        assert!(serde_json::to_string(&ask.chat()).unwrap().len() < 2000);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn where_a_picture_may_come_from_is_what_the_switches_say() {
        let now = toml::Table::new();
        let from = |from: &str, tools: &[Tool]| read(&call(SHOW, json!({ "from": from })), &now, tools);
        assert_eq!(from("https://a.example/b.png", &[Tool::Web]), Ok(What::Show("https://a.example/b.png".into())));
        assert_eq!(from("/a/b.png", &[Tool::Files]), Ok(What::Show("/a/b.png".into())));
        for (place, tools) in [("https://a.example/b.png", [Tool::Files]), ("/a/b.png", [Tool::Web]), ("http://192.168.1.1/x", [Tool::Web]), ("file:///a/b.png", [Tool::Web]), ("", [Tool::Web])] {
            assert!(from(place, &tools).is_err(), "{place}");
        }
    }

    #[test]
    fn the_screen_waits_for_a_yes_and_only_claude_gets_it() {
        let c = claude(Approve::Ask);
        let (mut ask, id) = answering(&c);
        let look = |ask: &mut Ask| {
            let (caller, hears) = Caller::new();
            (ask.apply(Reply { id, event: Event::Call(call(SEE, json!({ "monitor": "DP-3", "show": true })), caller) }, &c), hears)
        };
        assert!(look(&mut ask).1.recv().unwrap().text.contains("no tool see_screen"));
        ask.hand(Hand::Open(List::Tools), &[], &c);
        ask.hand(Hand::Row(2), &[], &c);
        let (job, hears) = look(&mut ask);
        assert_eq!((job, ask.proposals()[0].what.caption(), ask.proposals()[0].what.shown().as_str()), (None, "wants to see", "the windows on DP-3"));
        ask.now += READ_FIRST;
        let Some(Job::Do { to, .. }) = ask.permit(ask.proposals()[0].number, Verdict::Yes, &c) else { panic!() };
        // As `carry_out` makes it of a real screen.
        let (turn, did) = seen("DP-3", &["DP-2".into()], halves(40, 20), true);
        let _ = ask.apply(Reply { id, event: Event::Ran { turn, did, tell: true, to } }, &c);
        let said = hears.recv().unwrap();
        assert_eq!((said.picture.unwrap().0.width, said.text.as_str()), (40, "the windows on DP-3 now. there is also DP-2. the user sees the picture too."));
        let did = &ask.thread()[0].did[0];
        assert!(did.open && did.picture.is_some() && did.what == "looked at DP-3");
        assert!(!seen("DP-3", &[], halves(4, 2), false).1.open, "a press shows it");
    }
}

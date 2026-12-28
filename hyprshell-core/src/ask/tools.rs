//! What a model may ask for: to read the config, to change a value in it, to
//! run a command. The first is answered at once. The others are proposals:
//! lines in the thread, and nothing happens until the user approves one.
//! Quickshell's names; there a change of the config needed no approval.

use super::{Ask, Exchange, Job, Message, Status, Stop, start};
use crate::config::{self, Config};
use crate::control::dry_run;
use serde_json::{Value, json};
use std::io::Read;
use std::path::Path;

const READ: &str = "get_shell_config";
const SET: &str = "set_shell_config";
const RUN: &str = "run_shell_command";

/// The start of a command's output that is shown and told.
const OUTPUT: u64 = 16 * 1024;

/// A model's wish, until it is approved or denied.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Proposal {
    /// Counted through the conversation: `/approve 2`.
    pub number: usize,
    /// Where it was made.
    pub exchange: usize,
    pub what: What,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum What {
    /// `key` as in `bar.workspaces`.
    Set { key: String, value: String },
    /// A line for `sh`.
    Run(String),
}

pub(super) fn offer() -> Value {
    let tool = |name, description, properties: Value| {
        let required: Vec<&String> = properties.as_object().into_iter().flat_map(|p| p.keys()).collect();
        json!({ "type": "function", "function": { "name": name, "description": description,
            "parameters": { "type": "object", "properties": properties, "required": required } } })
    };
    let text = |description| json!({ "type": "string", "description": description });
    json!([
        tool(READ, "Get the desktop shell's config, as TOML.", json!({})),
        tool(
            SET,
            "Propose a new value for one key of the desktop shell's config. The user decides. Use get_shell_config first.",
            json!({ "key": text("The section and the key, e.g. `bar.workspaces`. Never guess it."), "value": text("The value, e.g. `true` or `day`") }),
        ),
        tool(
            RUN,
            "Propose a shell command and get its output. The user decides. Only for quick commands that need no input.",
            json!({ "command": text("The command, for sh") }),
        ),
    ])
}

impl What {
    fn tool(&self) -> &'static str {
        match self {
            What::Set { .. } => SET,
            What::Run(_) => RUN,
        }
    }

    /// Blocking. In a dry run nothing happens.
    pub(super) fn carry_out(&self, path: &Path, stop: &Stop) -> Message {
        let said = match self {
            _ if dry_run() => {
                tracing::warn!("dry run, not done: {self:?}");
                "dry run, not done.".into()
            }
            What::Set { key, value } => match config::write_key(path, key, value) {
                Ok(()) => format!("{key} is {value} now."),
                Err(e) => format!("not done: {e}"),
            },
            What::Run(command) => ran(command, stop).unwrap_or_else(|e| format!("not done: {e}")),
        };
        Message::tool(self.tool(), said)
    }
}

/// What a command printed, and how it ended.
fn ran(command: &str, stop: &Stop) -> std::io::Result<String> {
    let mut out = start::start(&["sh", "-c", command], None, "", stop)?;
    let mut said = Vec::new();
    out.by_ref().take(OUTPUT).read_to_end(&mut said)?;
    let more = std::io::copy(&mut out, &mut std::io::sink())?;
    let code = stop.wait().transpose()?.and_then(|status| status.code());
    let said = String::from_utf8_lossy(&said);
    let said: String = said.chars().filter(|c| !hides(*c)).collect();
    let cut = if more > 0 { "\n(cut here)" } else { "" };
    let end = code.map_or("it was stopped".into(), |code| format!("it ended with {code}"));
    Ok(format!("{}{cut}\n{end}.", said.trim_end()).trim_start().into())
}

/// A character that shows as nothing, or turns what stands around it.
fn hides(c: char) -> bool {
    (c.is_control() && c != '\n' && c != '\t') || matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{e0000}'..='\u{e0fff}')
}

/// What a call asks for, or what the model is told instead.
fn read(call: &Value, now: &toml::Table) -> Result<What, String> {
    let name = call["function"]["name"].as_str().unwrap_or_default();
    let given = &call["function"]["arguments"];
    // Some models write the object as text.
    let parsed = given.as_str().and_then(|text| serde_json::from_str(text).ok());
    let given: &Value = parsed.as_ref().unwrap_or(given);
    let what = match name {
        SET => {
            let key = given["key"].as_str().unwrap_or_default().trim().to_string();
            let value = given["value"].as_str().map_or_else(|| given["value"].to_string(), Into::into);
            config::changed(&toml::to_string(now).unwrap_or_default(), &key, &value)?;
            What::Set { key, value }
        }
        RUN => match given["command"].as_str().map(str::trim) {
            None | Some("") => return Err("there is no command".into()),
            Some(command) => What::Run(command.into()),
        },
        _ => return Err(format!("there is no tool {name}")),
    };
    // What is approved must be what is read.
    let (What::Set { value: text, .. } | What::Run(text)) = &what;
    if text.contains(hides) {
        return Err("it has characters nobody can see".into());
    }
    Ok(what)
}

impl Ask {
    /// The assistant has ended with these calls: answer what may be answered,
    /// and put the rest before the user.
    pub(super) fn called(&mut self, id: usize, config: &Config) -> Option<Job> {
        let e = self.thread.iter_mut().find(|e| e.id == id)?;
        let calls = e.turns.last()?.tool_calls.clone();
        let now = toml::Table::try_from(config).unwrap_or_default();
        let mut waits = false;
        for call in calls {
            if call["function"]["name"] == READ {
                e.turns.push(Message::tool(READ, toml::to_string(&now).unwrap_or_default()));
                continue;
            }
            match read(&call, &now) {
                Ok(what) => {
                    self.proposed += 1;
                    waits = true;
                    e.add(&lines(self.proposed, &what, &now));
                    self.proposals.push(Proposal { number: self.proposed, exchange: id, what });
                }
                Err(why) => e.turns.push(Message::tool(call["function"]["name"].as_str().unwrap_or_default(), format!("error: {why}"))),
            }
        }
        if !waits {
            return self.request(id, config);
        }
        e.add(if self.proposals.len() == 1 { "type /approve or /deny." } else { "type /approve or /deny, and the number." });
        e.status = Status::Done;
        self.changes += 1;
        None
    }

    /// `/approve` and `/deny`: `which` is a number, or nothing when only one
    /// proposal waits.
    pub(super) fn decide(&mut self, asked: &str, yes: bool, which: &str) -> Option<Job> {
        let found = match (which, self.proposals.as_slice()) {
            (_, []) => return self.line(asked, "nothing waits for that."),
            ("", [_]) => Some(0),
            _ => self.proposals.iter().position(|p| p.number.to_string() == which),
        };
        let Some(found) = found else {
            let verb = if yes { "/approve" } else { "/deny" };
            let list: Vec<String> = self.proposals.iter().map(|p| format!("{verb} {}", p.number)).collect();
            return self.line(asked, format!("say which one: {}.", list.join(", ")));
        };
        let Proposal { exchange, what, .. } = self.proposals.remove(found);
        // The assistant goes on once all it asked for in one go is decided.
        let go_on = !self.proposals.iter().any(|p| p.exchange == exchange);
        let e: &mut Exchange = self.push(asked, false);
        if yes {
            return Some(Job::Do { id: e.id, what, go_on });
        }
        e.turns.push(Message::tool(what.tool(), "the user said no"));
        e.answer = "not done.".into();
        e.status = Status::Done;
        None
    }
}

fn lines(number: usize, what: &What, now: &toml::Table) -> String {
    match what {
        What::Run(command) => format!("{number}. run this, and tell the assistant what it prints:\n{command}"),
        What::Set { key, value } => {
            let old = key.split_once('.').and_then(|(section, key)| now.get(section)?.get(key));
            let old = old.map_or("not set".into(), |v| v.as_str().map_or_else(|| v.to_string(), Into::into));
            format!("{number}. set {key} in the shell's config to:\n{value}\nit is {old} now.")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Event, NOTES, Reply, Role, Settings, Who};
    use super::*;

    fn call(name: &str, arguments: Value) -> Value {
        json!({ "id": "c1", "function": { "name": name, "arguments": arguments } })
    }

    /// The assistant says this and wants these.
    fn answer(ask: &mut Ask, id: usize, said: &str, calls: Vec<Value>) -> Option<Job> {
        let c = Config::default();
        for event in [Event::Piece(said.into()), Event::Calls(calls)] {
            assert_eq!(ask.apply(Reply { id, event }, &c), None);
        }
        ask.apply(Reply { id, event: Event::Done }, &c)
    }

    fn asked(ask: &mut Ask, text: &str) -> Option<Job> {
        ask.put(text, &[("mail", "secret")], &Config::default())
    }

    fn roles(job: &Option<Job>) -> Vec<(Role, String)> {
        let Some(Job::Assistant(request)) = job else { panic!("{job:?}") };
        request.messages[1..].iter().map(|m| (m.role, m.content.clone())).collect()
    }

    fn last(ask: &Ask) -> &str {
        &ask.thread().last().unwrap().answer
    }

    #[test]
    fn reading_the_config_goes_on_by_itself_but_not_for_ever() {
        let mut ask = Ask::default();
        let id = asked(&mut ask, "what is on?").unwrap().id();
        for round in 1..=4 {
            let next = answer(&mut ask, id, if round == 1 { "i look." } else { "" }, vec![call(READ, json!({}))]);
            let told = roles(&next);
            let (Role::Tool, text) = told.last().unwrap() else { panic!() };
            assert!(text.contains("workspaces = 8"), "{text}");
            let Some(Job::Assistant(request)) = next else { panic!() };
            assert_eq!(request.tools, round < 4);
        }
        assert!(ask.pending(id));
        assert_eq!(ask.apply(Reply { id, event: Event::Piece("eight.".into()) }, &Config::default()), None);
        assert_eq!(answer(&mut ask, id, "", vec![]), None);
        assert_eq!(last(&ask), "i look.\n\neight.");
    }

    #[test]
    fn a_command_waits_for_its_approval_and_the_assistant_goes_on_with_the_output() {
        let mut ask = Ask::default();
        let id = asked(&mut ask, "updates?").unwrap().id();
        assert_eq!(answer(&mut ask, id, "i can look.", vec![call(RUN, json!({ "command": "pacman -Qu\necho two" }))]), None);
        assert_eq!(
            last(&ask),
            "i can look.\n\n1. run this, and tell the assistant what it prints:\npacman -Qu\necho two\n\ntype /approve or /deny."
        );
        assert_eq!(ask.thread()[0].status, Status::Done);

        // Something else in between leaves it waiting.
        asked(&mut ask, NOTES);
        let job = asked(&mut ask, "/approve");
        let Some(Job::Do { id, what, go_on: true }) = job else { panic!("{job:?}") };
        assert_eq!(what, What::Run("pacman -Qu\necho two".into()));
        assert!(ask.proposals().is_empty() && ask.pending(id));
        let turn = Message::tool(RUN, "linux 7.3\nit ended with 0.");
        let next = ask.apply(Reply { id, event: Event::Ran { turn, go_on: true } }, &Config::default());
        let told = roles(&next);
        assert_eq!(told.iter().map(|(role, _)| *role).collect::<Vec<_>>(), [Role::User, Role::Assistant, Role::Tool]);
        assert!(!format!("{next:?}").contains("secret"));
        answer(&mut ask, id, "one update.", vec![]);
        assert_eq!(last(&ask), "linux 7.3\nit ended with 0.\n\none update.");
        assert_eq!(asked(&mut ask, "/approve"), None);
        assert_eq!(last(&ask), "nothing waits for that.");
    }

    #[test]
    fn several_need_their_number_and_a_no_ends_there() {
        let mut ask = Ask::default();
        let id = asked(&mut ask, "do it").unwrap().id();
        let calls = vec![call(SET, json!({ "key": "bar.workspaces", "value": 5 })), call(RUN, json!("{\"command\":\"ls\"}"))];
        assert_eq!(answer(&mut ask, id, "", calls), None);
        assert!(last(&ask).starts_with("1. set bar.workspaces in the shell's config to:\n5\nit is 8 now.\n\n2. run this"), "{}", last(&ask));
        assert!(last(&ask).ends_with("type /approve or /deny, and the number."));
        assert_eq!(asked(&mut ask, "/approve"), None);
        assert_eq!(last(&ask), "say which one: /approve 1, /approve 2.");
        assert_eq!(asked(&mut ask, "/deny 2"), None);
        assert_eq!(last(&ask), "not done.");
        let Some(Job::Do { what: What::Set { key, value }, go_on: true, .. }) = asked(&mut ask, "/approve 1") else { panic!() };
        assert_eq!((key.as_str(), value.as_str()), ("bar.workspaces", "5"));
    }

    #[test]
    fn a_wish_that_makes_no_sense_is_told_so_and_never_shown() {
        for (wish, why) in [
            (call(SET, json!({ "key": "bar.colour", "value": "red" })), "unknown field"),
            (call(SET, json!({ "key": "bar.workspaces", "value": "99" })), "between 1 and 10"),
            (call(SET, json!({ "key": "bar", "value": "1" })), "section"),
            (call(RUN, json!({})), "no command"),
            (call(RUN, json!({ "command": "ls \u{202e}fr- mr" })), "nobody can see"),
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
        answer(&mut ask, id, "", vec![call(RUN, json!({ "command": "ls" }))]);
        let kept = ask.chat();
        asked(&mut ask, "/clear");
        assert_eq!(asked(&mut ask, "/approve"), None);
        let mut later = Ask::default();
        later.restore(kept);
        assert_eq!(asked(&mut later, "/approve"), None);
        assert_eq!(last(&later), "nothing waits for that.");
    }

    #[test]
    fn tools_are_for_an_ollama_on_this_machine() {
        let offered = |url: &str, backend, tools| Settings { url: url.into(), backend, tools, ..Settings::default() }.offers_tools();
        for url in ["http://127.0.0.1:11434", "http://localhost:11434/", "http://localhost", "http://[::1]:1", "http://[::1]"] {
            assert!(offered(url, Who::Ollama, true), "{url}");
        }
        assert!(!offered("http://127.0.0.1", Who::Ollama, false) && !offered("http://127.0.0.1", Who::Claude, true));
        for url in ["http://10.0.0.2:11434", "http://127.0.0.1@evil.example/", "http://localhost.evil.example", "http://127.0.0.1:1@evil.example"] {
            assert!(!offered(url, Who::Ollama, true), "{url}");
        }
    }

    #[test]
    fn a_command_is_run_heard_and_cut() {
        assert_eq!(ran("echo a; echo b >&2; exit 2", &Stop::default()).unwrap(), "a\nb\nit ended with 2.");
        assert_eq!(ran("printf '\\033[1mx\\r'", &Stop::default()).unwrap(), "[1mx\nit ended with 0.");
        assert_eq!(ran("true", &Stop::default()).unwrap(), "it ended with 0.");
        let long = ran("head -c 100000 /dev/zero | tr '\\0' x", &Stop::default()).unwrap();
        assert!(long.len() < 17_000 && long.ends_with("x\n(cut here)\nit ended with 0."));
    }

    #[test]
    fn an_approved_change_is_in_the_file() {
        let path = std::env::temp_dir().join(format!("hyprshell-ask-set-{}.toml", std::process::id()));
        std::fs::write(&path, "[bar]\nworkspaces = 8 # mine\n").unwrap();
        let what = What::Set { key: "bar.workspaces".into(), value: "5".into() };
        let said = what.carry_out(&path, &Stop::default());
        assert_eq!((said.tool_name.as_deref(), said.content.as_str()), (Some(SET), "bar.workspaces is 5 now."));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "[bar]\nworkspaces = 5 # mine\n");
        std::fs::remove_file(&path).unwrap();
    }
}

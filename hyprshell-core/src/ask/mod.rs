//! The assistant behind the ask panel: the conversation ([`Ask`], plain data),
//! what may be typed instead of a question ([`COMMANDS`]) and who answers
//! ([`Backend`]: [`Ollama`], [`Claude`], or [`Canned`] for tests).
//!
//! Wiring, for the shell:
//! - Keep one [`Ask`] in the state, not in the panel: closing the panel drops
//!   nothing, and an answer that arrives while it is closed is there when it
//!   opens again.
//! - Typing writes `ask.field`; [`Ask::can_send`] says whether `send` shows.
//!   Enter and the button call [`Ask::send`], a picked question calls
//!   [`Ask::put`]. Both return the [`Job`] to do, or `None`.
//! - Do it with [`work`] on a thread of its own, one per job, since it blocks
//!   for as long as the answer takes. [`Reply`] is the only type that crosses
//!   into the loop; hand it to [`Ask::apply`], which may return the next job.
//!   Never do it on iced's executor.
//! - Every job gets a [`Stop`]. Call it as soon as [`Ask::pending`] no longer
//!   knows the job's exchange: `/clear` ends a running answer that way.
//! - Draw [`Ask::thread`] in order: the question, then `loading` in dots while
//!   [`Exchange::loading`], else the answer, and after a [`Status::Failed`]
//!   its error as one line. The antenna shows while the thread is empty.
//! - [`Ask::changes`] moves when [`Ask::chat`] should be written again.
//!
//! What leaves the shell: a fixed instruction (or the file `[ask] prompt`
//! names), the questions and the earlier answers, to the backend only. No
//! window title, notification or sensor value: what needs those is answered by
//! the shell and marked [`Exchange::private`]. An Ollama on this machine may
//! also read the config, and gets the output of a command the user approved.
//! Claude is told neither, also when the backend is changed halfway.

mod chats;
mod claude;
mod ollama;
mod start;
mod tools;

pub use chats::Chat;
pub use claude::Claude;
pub use ollama::{DEFAULT_URL, Ollama};
pub use start::Stop;
pub use tools::{Proposal, What};

use crate::config::{self, Config};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;
use std::time::Duration;

const INSTRUCTION: &str = "you answer inside a narrow panel of a hyprland desktop on linux. be brief. \
    write plain text without markdown, in lowercase except where case matters.";

/// The config's `[ask]`.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub backend: Who,
    pub url: String,
    /// Ollama's. Empty: the first one it lists.
    pub model: String,
    /// Empty: the one the `claude` program would take.
    pub claude_model: String,
    /// Ollama may read the config, and propose changes and commands.
    pub tools: bool,
    /// Ollama's. `None`: what the model comes with.
    pub temperature: Option<f32>,
    /// A text file in the place of [`INSTRUCTION`]. Empty: none.
    pub prompt: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            backend: Who::Ollama,
            url: DEFAULT_URL.into(),
            model: String::new(),
            claude_model: String::new(),
            tools: true,
            temperature: None,
            prompt: String::new(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Who {
    #[default]
    Ollama,
    /// The `claude` program the user has installed, with their own account.
    Claude,
}

impl Who {
    pub fn name(self) -> &'static str {
        match self {
            Who::Ollama => "ollama",
            Who::Claude => "claude",
        }
    }
}

impl Settings {
    /// Every problem, for [`Config::validate`].
    pub fn problems(&self) -> Vec<String> {
        let mut p = Vec::new();
        if self.url.strip_prefix("http://").is_none_or(str::is_empty) {
            p.push(format!("ask.url must be an http:// address, got {}", self.url));
        }
        // It becomes an argument: it must not read as an option.
        if self.claude_model.starts_with('-') || self.claude_model.contains(char::is_whitespace) {
            p.push(format!("ask.claude_model must be a model's name such as sonnet, got {:?}", self.claude_model));
        }
        if let Some(t) = self.temperature.filter(|t| !(0.0..=2.0).contains(t)) {
            p.push(format!("ask.temperature must be between 0 and 2, got {t}"));
        }
        p
    }

    /// The model that was chosen for the one who answers; empty: none was.
    pub fn chosen(&self) -> &str {
        match self.backend {
            Who::Ollama => &self.model,
            Who::Claude => &self.claude_model,
        }
    }

    /// Ollama is on this machine: what a tool reads does not leave it.
    fn local(&self) -> bool {
        let host = self.url.strip_prefix("http://").and_then(|u| u.split('/').next()).unwrap_or_default();
        // `http://127.0.0.1@elsewhere/` goes elsewhere.
        let host = host.rsplit_once(':').filter(|(_, port)| port.bytes().all(|b| b.is_ascii_digit())).map_or(host, |(host, _)| host);
        host == "localhost" || host == "[::1]" || host.parse::<std::net::Ipv4Addr>().is_ok_and(|ip| ip.is_loopback())
    }

    fn offers_tools(&self) -> bool {
        self.backend == Who::Ollama && self.tools && self.local()
    }
}

/// Why there is no answer, or only a part of one. Each prints as one line.
#[derive(Clone, PartialEq, Eq, Debug, thiserror::Error, Serialize, Deserialize)]
pub enum AskError {
    #[error("no assistant answers at {0}")]
    NoServer(String),
    #[error("the assistant's address must start with http://, not {0}")]
    BadUrl(String),
    #[error("ollama has no model installed")]
    NoModel,
    /// In the server's own words.
    #[error("ollama: {0}")]
    Server(String),
    #[error("the claude program is not installed")]
    NoClaude,
    /// In the program's own words.
    #[error("claude: {0}")]
    Claude(String),
    #[error("the answer broke off")]
    Cut,
    #[error("the assistant sent something unreadable")]
    BadReply,
    #[error("the assistant said nothing")]
    Empty,
    /// A file or a command, in the system's words.
    #[error("{0}")]
    Local(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    System,
    User,
    Assistant,
    /// What came of a tool the assistant called.
    Tool,
}

/// As Ollama takes and sends them.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Message {
    pub role: Role,
    pub content: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_calls: Vec<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_name: Option<String>,
}

impl Message {
    fn new(role: Role, content: impl Into<String>) -> Self {
        Self { role, content: content.into(), tool_calls: Vec::new(), tool_name: None }
    }

    fn tool(name: impl Into<String>, result: impl Into<String>) -> Self {
        Self { tool_name: Some(name.into()), ..Self::new(Role::Tool, result) }
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Status {
    Pending,
    Done,
    Failed(AskError),
}

/// A question and what has arrived of its answer.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Exchange {
    pub id: usize,
    pub question: String,
    pub answer: String,
    pub status: Status,
    /// Answered by the shell. The assistant is never told of it.
    pub private: bool,
    /// What the assistant is told of it later: the question, its own words,
    /// what its tools gave.
    turns: Vec<Message>,
}

/// One question to run, see [`run`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Request {
    /// The exchange the replies belong to.
    pub id: usize,
    pub messages: Vec<Message>,
    pub tools: bool,
    /// The conversation that Claude remembers itself, when it is this one.
    pub resume: Option<String>,
    /// The exchanges in `messages`, without this one.
    told: Vec<usize>,
}

/// A conversation Claude keeps, and the exchanges in it. Another list than the
/// thread's means that it went another way: it is then told anew.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Session {
    id: String,
    told: Vec<usize>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Reply {
    pub id: usize,
    pub event: Event,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    Piece(String),
    /// Claude goes on with this one the next time.
    Session(Session),
    /// The tools an answer ends with.
    Calls(Vec<Value>),
    /// An approved proposal was carried out, as `turn` tells the assistant.
    Ran { turn: Message, go_on: bool },
    /// The models there are, and the one that was asked for.
    Models(Vec<String>, String),
    Chats(Vec<String>),
    Loaded(Chat),
    /// The config file says this now.
    Kept(Settings),
    Done,
    Failed(AskError),
}

/// What has to be done for an exchange. Its replies come back as [`Reply`]s.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Job {
    /// [`run`] it with the backend.
    Assistant(Request),
    /// Measure and say [`fan`].
    Fan(usize),
    /// List Ollama's models; one that is named is chosen if it is there.
    Models(usize, String),
    /// Put a value in the config file, then say this.
    Keep { id: usize, key: &'static str, value: String, said: String },
    /// What the user approved.
    Do { id: usize, what: What, go_on: bool },
    Chats(usize),
    Save { id: usize, name: String, chat: Chat },
    Load { id: usize, name: String },
}

impl Job {
    /// The exchange it is for.
    pub fn id(&self) -> usize {
        match self {
            Job::Assistant(request) => request.id,
            Job::Fan(id) | Job::Models(id, _) | Job::Chats(id) => *id,
            Job::Keep { id, .. } | Job::Do { id, .. } | Job::Save { id, .. } | Job::Load { id, .. } => *id,
        }
    }
}

pub const FAN: &str = "why is the fan loud?";
pub const NOTES: &str = "summarise my notifications";
pub const FLOAT: &str = "how do i float a window?";
/// The questions to pick from. The first two need sensor values and
/// notifications: the shell answers those itself, picked or typed.
pub const QUESTIONS: [&str; 3] = [FAN, NOTES, FLOAT];

/// Typed instead of a question, with what each does. Quickshell's names,
/// `backend`, `approve` and `deny` aside.
pub const COMMANDS: [(&str, &str); 10] = [
    ("/clear", "start over"),
    ("/backend", "who answers: ollama or claude"),
    ("/model", "list the models, or choose one"),
    ("/save", "keep this conversation under a name"),
    ("/load", "list the kept conversations, or go back to one"),
    ("/approve", "do what the assistant proposes"),
    ("/deny", "do not"),
    ("/tool", "functions or none: what ollama may propose"),
    ("/temp", "how freely ollama answers, 0 to 2"),
    ("/prompt", "a file with what the assistant is told first"),
];

/// The word that undoes a choice of model or prompt.
const DEFAULT: &str = "default";
/// An answer may read this often before it has to do without tools.
const ROUNDS: usize = 4;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Ask {
    /// What stands in the field.
    pub field: String,
    thread: Vec<Exchange>,
    /// The id of the next exchange. None is ever used again, so that a late
    /// reply finds no other place.
    next: usize,
    proposals: Vec<Proposal>,
    /// How many there were: the number of the last one.
    proposed: usize,
    session: Option<Session>,
    models: Vec<String>,
    chats: Vec<String>,
    changes: u64,
}

impl Exchange {
    /// Nothing to show of the answer yet.
    pub fn loading(&self) -> bool {
        self.status == Status::Pending && self.answer.is_empty()
    }

    /// More of the assistant's words.
    fn hear(&mut self, text: &str) {
        let same = self.private || self.turns.last().is_some_and(|m| m.role == Role::Assistant && m.tool_calls.is_empty());
        let text = if same && !self.answer.is_empty() { text } else { text.trim_start() };
        if text.is_empty() {
            return;
        }
        if !same && !self.answer.is_empty() {
            self.answer.push_str("\n\n");
        }
        self.answer.push_str(text);
        match self.turns.last_mut().filter(|_| same) {
            _ if self.private => {}
            Some(turn) => turn.content.push_str(text),
            None => self.turns.push(Message::new(Role::Assistant, text)),
        }
    }

    /// A line of the shell's own under what is there.
    fn add(&mut self, line: &str) {
        if !self.answer.is_empty() {
            self.answer.push_str("\n\n");
        }
        self.answer.push_str(line);
    }
}

impl Ask {
    pub fn thread(&self) -> &[Exchange] {
        &self.thread
    }

    /// What waits for `/approve` or `/deny`, oldest first.
    pub fn proposals(&self) -> &[Proposal] {
        &self.proposals
    }

    /// Ollama's models, as last listed.
    pub fn models(&self) -> &[String] {
        &self.models
    }

    /// The names of the kept conversations, as last listed.
    pub fn chats(&self) -> &[String] {
        &self.chats
    }

    pub fn can_send(&self) -> bool {
        !self.field.trim().is_empty()
    }

    /// Something is still to come for this exchange.
    pub fn pending(&self, id: usize) -> bool {
        self.thread.iter().any(|e| e.id == id && e.status == Status::Pending)
    }

    /// Moves with every question and every answer that ended.
    pub fn changes(&self) -> u64 {
        self.changes
    }

    /// The commands that begin like the field, while it holds no more than one.
    pub fn commands(&self) -> Vec<(&'static str, &'static str)> {
        let typed = self.field.as_str();
        COMMANDS.into_iter().filter(|(name, _)| typed.starts_with('/') && name.starts_with(typed)).collect()
    }

    /// Tab: write out the command as far as it is clear.
    pub fn complete(&mut self) {
        let found = self.commands();
        let Some((first, _)) = found.first() else { return };
        let same = |i: &usize| found.iter().all(|(name, _)| name.as_bytes().get(*i) == first.as_bytes().get(*i));
        let shared = (0..first.len()).take_while(same).count();
        self.field = first[..shared].to_string();
        if found.len() == 1 {
            self.field.push(' ');
        }
    }

    /// Ask what stands in the field and empty it.
    pub fn send(&mut self, notes: &[(&str, &str)], config: &Config) -> Option<Job> {
        let question = std::mem::take(&mut self.field);
        self.put(&question, notes, config)
    }

    fn push(&mut self, question: &str, private: bool) -> &mut Exchange {
        let id = self.next;
        self.next += 1;
        self.changes += 1;
        self.thread.push(Exchange { id, question: question.into(), answer: String::new(), status: Status::Pending, private, turns: Vec::new() });
        self.thread.last_mut().expect("just pushed")
    }

    /// The shell answers this at once.
    fn line(&mut self, asked: &str, said: impl Into<String>) -> Option<Job> {
        let e = self.push(asked, true);
        e.answer = said.into();
        e.status = Status::Done;
        None
    }

    /// The shell answers this when a job is done.
    fn wait(&mut self, asked: &str) -> usize {
        self.push(asked, true).id
    }

    /// Ask the assistant. Allowed while an earlier answer is still on its way;
    /// that exchange is then not part of what the assistant is told.
    fn say(&mut self, question: &str, config: &Config) -> Option<Job> {
        let e = self.push(question, false);
        e.turns.push(Message::new(Role::User, question));
        let id = e.id;
        self.request(id, config)
    }

    /// Everything up to this exchange, for the assistant to go on from.
    fn request(&mut self, id: usize, config: &Config) -> Option<Job> {
        let at = self.thread.iter().position(|e| e.id == id)?;
        let told = self.thread[..at].iter().filter(|e| e.status == Status::Done && !e.private);
        let told: Vec<usize> = told.map(|e| e.id).collect();
        let turns = self.thread[..=at].iter().filter(|e| told.contains(&e.id) || e.id == id).flat_map(|e| &e.turns);
        let messages = std::iter::once(Message::new(Role::System, INSTRUCTION)).chain(turns.cloned()).collect();
        let rounds = self.thread[at].turns.iter().filter(|m| m.role == Role::Assistant).count();
        // Taken: until Claude names it again nobody knows what is in it.
        let resume = match config.ask.backend {
            Who::Claude => self.session.take().filter(|s| s.told == told).map(|s| s.id),
            Who::Ollama => None,
        };
        Some(Job::Assistant(Request { id, messages, tools: config.ask.offers_tools() && rounds < ROUNDS, resume, told }))
    }

    /// Ask the shell or the assistant, or do what a `/command` says. `notes`
    /// is the app and the title of every notification that waits.
    pub fn put(&mut self, question: &str, notes: &[(&str, &str)], config: &Config) -> Option<Job> {
        match question.trim() {
            "" => None,
            FAN => Some(Job::Fan(self.wait(FAN))),
            NOTES => {
                let said = match notes {
                    [] => "nothing is waiting.".into(),
                    _ => {
                        let list: Vec<String> = notes.iter().map(|(app, title)| format!("{app}: {title}")).collect();
                        format!("{} waiting. {}.", notes.len(), list.join(". "))
                    }
                };
                self.line(NOTES, said)
            }
            asked if asked.starts_with('/') => self.command(asked, config),
            asked => self.say(asked, config),
        }
    }

    fn command(&mut self, asked: &str, config: &Config) -> Option<Job> {
        let (name, rest) = asked.split_once(char::is_whitespace).unwrap_or((asked, ""));
        let rest = rest.trim();
        let settings = &config.ask;
        // Quickshell's word for "what is it now".
        let rest = if rest == "get" && ["/model", "/tool", "/temp", "/prompt", "/backend"].contains(&name) { "" } else { rest };
        let keep = |ask: &mut Self, key, value: &str, said: String| Some(Job::Keep { id: ask.wait(asked), key, value: value.into(), said });
        let chosen = if rest == DEFAULT { "" } else { rest };
        match (name, rest) {
            ("/clear", _) => {
                self.changes += 1;
                self.thread.clear();
                self.proposals.clear();
                self.session = None;
                None
            }
            ("/backend", "") => self.line(asked, format!("{} answers. choose with /backend ollama or /backend claude.", settings.backend.name())),
            ("/backend", "ollama") => keep(self, "ask.backend", rest, "ollama answers from now on.".into()),
            ("/backend", "claude") => {
                keep(self, "ask.backend", rest, "claude answers from now on. what you write here goes to anthropic, through your own account.".into())
            }
            ("/backend", _) => self.line(asked, format!("there is no {rest}. there are ollama and claude.")),
            ("/model", _) if settings.backend == Who::Claude => match rest {
                "" => {
                    let now = if settings.claude_model.is_empty() { "the program's own choice" } else { &settings.claude_model };
                    self.line(asked, format!("claude, {now}. it takes fable, opus, sonnet, a model's full name, or {DEFAULT}."))
                }
                _ if (Settings { claude_model: chosen.into(), ..Settings::default() }).problems().is_empty() => {
                    keep(self, "ask.claude_model", chosen, format!("claude answers with {rest} from now on."))
                }
                _ => self.line(asked, format!("{rest} is no model's name.")),
            },
            ("/model", DEFAULT) => keep(self, "ask.model", "", "the first model ollama lists answers from now on.".into()),
            ("/model", _) => Some(Job::Models(self.wait(asked), rest.into())),
            ("/tool", "functions") => keep(self, "ask.tools", "true", "ollama may read the config, and propose changes and commands.".into()),
            ("/tool", "none") => keep(self, "ask.tools", "false", "ollama only talks from now on.".into()),
            ("/tool", _) => {
                let now = match (settings.tools, settings.local(), settings.backend) {
                    (_, _, Who::Claude) => "none, since claude only talks here",
                    (true, false, _) => "none, since this ollama is on another machine",
                    (true, ..) => "functions",
                    (false, ..) => "none",
                };
                self.line(asked, format!("tools: {now}. choose with /tool functions or /tool none."))
            }
            ("/temp", "") => {
                let now = settings.temperature.map_or("the model's own".into(), |t| t.to_string());
                self.line(asked, format!("temperature: {now}. it goes from 0 to 2, and only ollama takes it."))
            }
            ("/temp", _) => match rest.parse::<f32>() {
                Ok(t) if (0.0..=2.0).contains(&t) => keep(self, "ask.temperature", &format!("{t:?}"), format!("temperature: {t}.")),
                _ => self.line(asked, "the temperature goes from 0 to 2."),
            },
            ("/prompt", "") => {
                let now = if settings.prompt.is_empty() { INSTRUCTION } else { &settings.prompt };
                self.line(asked, format!("the assistant is told first: {now}"))
            }
            ("/prompt", _) => keep(self, "ask.prompt", chosen, format!("the assistant is told first: {}", if chosen.is_empty() { INSTRUCTION } else { chosen })),
            ("/load", "") => Some(Job::Chats(self.wait(asked))),
            ("/save", "") => self.line(asked, "name it: /save sheep farm"),
            ("/save" | "/load", _) if !chats::name_fits(rest) => self.line(asked, "a name has no slash and no dot in front, and at most 100 letters."),
            ("/save", _) => {
                // Without Claude's own memory of it: that goes on, this stands.
                let chat = Chat { session: None, ..self.chat() };
                Some(Job::Save { id: self.wait(asked), name: rest.into(), chat })
            }
            ("/load", _) => Some(Job::Load { id: self.wait(asked), name: rest.into() }),
            ("/approve" | "/deny", _) => self.decide(asked, name == "/approve", rest),
            _ => {
                let list: Vec<String> = COMMANDS.iter().map(|(name, does)| format!("{name}: {does}")).collect();
                self.line(asked, format!("there is no {name}. there are:\n{}", list.join("\n")))
            }
        }
    }

    /// The thread, to be kept in a file.
    pub fn chat(&self) -> Chat {
        Chat { thread: self.thread.clone(), session: self.session.clone() }
    }

    /// The conversation from before the restart, over what was asked meanwhile.
    pub fn restore(&mut self, chat: Chat) {
        let since = std::mem::take(&mut self.thread);
        self.adopt(chat);
        if !since.is_empty() {
            self.session = None;
            self.thread.extend(since);
            self.changes += 1;
        }
    }

    /// Its exchanges get ids of their own here.
    fn adopt(&mut self, chat: Chat) {
        let ids: Vec<usize> = chat.thread.iter().map(|e| e.id).collect();
        let new = |old: usize| ids.iter().position(|id| *id == old).map(|i| i + self.next);
        self.session = chat.session.and_then(|s| Some(Session { told: s.told.iter().map(|id| new(*id)).collect::<Option<_>>()?, ..s }));
        self.thread = chat.thread;
        for (i, e) in self.thread.iter_mut().enumerate() {
            e.id = self.next + i;
            if e.status == Status::Pending {
                e.status = Status::Failed(AskError::Cut);
            }
        }
        self.next += self.thread.len();
        self.proposals.clear();
    }

    /// What came for an exchange. The job it returns is the next one to do.
    #[must_use = "the answer stops here unless it is done"]
    pub fn apply(&mut self, reply: Reply, config: &Config) -> Option<Job> {
        let id = reply.id;
        let e = self.thread.iter_mut().find(|e| e.id == id && e.status == Status::Pending)?;
        match reply.event {
            Event::Piece(text) => {
                e.hear(&text);
                return None;
            }
            Event::Session(session) => self.session = Some(session),
            Event::Calls(calls) => {
                match e.turns.last_mut().filter(|m| m.role == Role::Assistant && m.tool_calls.is_empty()) {
                    Some(turn) => turn.tool_calls = calls,
                    None => e.turns.push(Message { tool_calls: calls, ..Message::new(Role::Assistant, "") }),
                }
                return None;
            }
            Event::Ran { turn, go_on } => {
                e.add(&turn.content);
                e.turns.push(turn);
                // Claude did not ask for it and is not told.
                if go_on && config.ask.backend == Who::Ollama {
                    return self.request(id, config);
                }
                e.status = Status::Done;
            }
            Event::Models(models, want) => {
                self.models = models;
                let (said, job) = chosen_model(&self.models, &want, &config.ask.model, id);
                if job.is_some() {
                    return job;
                }
                e.answer = said;
                e.status = Status::Done;
            }
            Event::Chats(names) => {
                e.answer = match names.as_slice() {
                    [] => "no conversation is kept. keep one with /save and a name.".into(),
                    _ => format!("kept:\n{}", names.join("\n")),
                };
                e.status = Status::Done;
                self.chats = names;
            }
            Event::Loaded(chat) => self.adopt(chat),
            // The state's config has it already.
            Event::Kept(_) => return None,
            Event::Done if e.turns.last().is_some_and(|m| !m.tool_calls.is_empty()) => return self.called(id, config),
            Event::Done if e.answer.is_empty() => e.status = Status::Failed(AskError::Empty),
            Event::Done => e.status = Status::Done,
            Event::Failed(error) => e.status = Status::Failed(error),
        }
        self.changes += 1;
        None
    }
}

/// What `/model` says to Ollama's list, or how the named one is kept.
fn chosen_model(models: &[String], want: &str, now: &str, id: usize) -> (String, Option<Job>) {
    let bare = |name: &str| name.to_lowercase().trim_end_matches(":latest").to_string();
    let list = models.join("\n");
    if models.is_empty() {
        return (AskError::NoModel.to_string(), None);
    }
    if want.is_empty() {
        let now = if now.is_empty() { &models[0] } else { now };
        return (format!("{now} answers. ollama has:\n{list}"), None);
    }
    match models.iter().find(|m| bare(m) == bare(want)) {
        Some(m) => (String::new(), Some(Job::Keep { id, key: "ask.model", value: m.clone(), said: format!("{m} answers from now on.") })),
        None => (format!("there is no {want}. ollama has:\n{list}"), None),
    }
}

/// Why the fan is loud, from what was measured. Loads in percent of the
/// whole machine.
pub fn fan(cpu: Option<f32>, degrees: Option<f32>, busiest: Option<(&str, f32)>) -> String {
    let mut said = match (cpu, degrees) {
        (Some(cpu), Some(degrees)) => format!("cpu is at {cpu:.0}% and {degrees:.0} °C."),
        (Some(cpu), None) => format!("cpu is at {cpu:.0}%."),
        (None, Some(degrees)) => format!("the cpu is at {degrees:.0} °C."),
        (None, None) => String::new(),
    };
    if let Some((name, load)) = busiest {
        said += &format!(" the busiest process is {name} with {load:.0}%.");
    }
    said += match degrees {
        Some(d) if d > 70.0 && busiest.is_some() => " that is warm enough for the fan to ramp up. closing it would help first.",
        Some(d) if d > 70.0 => " that is warm enough for the fan to ramp up.",
        Some(_) => " that is a normal range, so the fan should settle on its own.",
        None => " it has no temperature sensor to read.",
    };
    said
}

/// A part of an answer.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Part {
    Text(String),
    /// The conversation's name at the backend, which remembers it.
    Session(String),
    /// The tools it wants, once and last.
    Calls(Vec<Value>),
}

/// The parts of one answer as they arrive. The end means the answer is
/// whole; an error is the last item.
pub type Answer = Box<dyn Iterator<Item = Result<Part, AskError>>>;

/// Who answers. Both the call and the iterator may block.
pub trait Backend {
    fn answer(&self, request: &Request) -> Answer;
}

/// Blocks until the answer is whole, has failed or is no longer wanted;
/// `emit` gets every step.
pub fn run(backend: &dyn Backend, request: Request, stop: &Stop, mut emit: impl FnMut(Reply)) {
    let id = request.id;
    for part in backend.answer(&request) {
        // Leaving drops the connection, which ends the work at the other end.
        if stop.stopped() {
            return;
        }
        let event = match part {
            Ok(Part::Text(text)) => Event::Piece(text),
            Ok(Part::Session(name)) => Event::Session(Session { id: name, told: request.told.iter().copied().chain([id]).collect() }),
            Ok(Part::Calls(calls)) => Event::Calls(calls),
            Err(error) => return emit(Reply { id, event: Event::Failed(error) }),
        };
        emit(Reply { id, event });
    }
    emit(Reply { id, event: Event::Done });
}

/// Do a job, on the calling thread. `path` is the config file. Blocking.
pub fn work(job: Job, config: &Config, path: &Path, stop: &Stop, mut emit: impl FnMut(Reply)) {
    let id = job.id();
    let settings = &config.ask;
    let ollama = || Ollama { url: settings.url.clone(), model: settings.model.clone(), temperature: settings.temperature };
    let done = match job {
        Job::Assistant(mut request) => match told_first(settings) {
            Err(e) => Err(e),
            Ok(first) => {
                if let Some(first) = first {
                    request.messages[0].content = first;
                }
                return match settings.backend {
                    Who::Ollama => run(&ollama(), request, stop, emit),
                    Who::Claude => run(&Claude { model: settings.claude_model.clone(), stop: stop.clone(), ..Claude::default() }, request, stop, emit),
                };
            }
        },
        Job::Fan(_) => {
            let mut sampler = crate::system::Sampler::new();
            // Loads need two samples.
            sampler.sample(None);
            std::thread::sleep(Duration::from_millis(700));
            let sample = sampler.sample(None);
            let load = |p: &crate::system::Process| p.cpu.unwrap_or(0.0);
            let busiest = sample.processes.iter().max_by(|a, b| load(a).total_cmp(&load(b))).map(|p| (&*p.name, load(p)));
            let cpu = &sample.machine.cpu;
            Ok(vec![Event::Piece(fan(cpu.load, cpu.temperature, busiest)), Event::Done])
        }
        Job::Models(_, want) => ollama().models().map(|models| vec![Event::Models(models, want)]),
        Job::Keep { key, value, said, .. } => {
            let kept = config::write_key(path, key, &value).and_then(|()| Config::load(path));
            kept.map(|c| vec![Event::Kept(c.ask), Event::Piece(said), Event::Done]).map_err(|e| AskError::Local(e.to_string()))
        }
        Job::Do { what, go_on, .. } => Ok(vec![Event::Ran { turn: what.carry_out(path, stop), go_on }]),
        Job::Chats(_) => Ok(vec![Event::Chats(chats::list())]),
        Job::Save { name, chat, .. } => chats::keep(&name, &chat).map(|()| vec![Event::Piece(format!("kept as {name}.")), Event::Done]),
        Job::Load { name, .. } => chats::take(&name).map(|chat| vec![Event::Loaded(chat)]),
    };
    for event in done.unwrap_or_else(|e| vec![Event::Failed(e)]) {
        emit(Reply { id, event });
    }
}

/// What the file `[ask] prompt` says, if it names one.
fn told_first(settings: &Settings) -> Result<Option<String>, AskError> {
    if settings.prompt.is_empty() {
        return Ok(None);
    }
    let path = crate::snip::folder(&settings.prompt, &std::env::home_dir().unwrap_or_default());
    let text = std::fs::read_to_string(&path).map_err(|e| AskError::Local(format!("{}: {e}", path.display())))?;
    Ok(Some(text.trim().to_string()))
}

/// Gives these pieces to every question. Never a stand-in for an assistant
/// that does not answer: that is [`AskError::NoServer`].
pub struct Canned(pub Vec<Result<String, AskError>>);

impl Backend for Canned {
    fn answer(&self, _: &Request) -> Answer {
        Box::new(self.0.clone().into_iter().map(|text| text.map(Part::Text)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(text: &str) -> Ask {
        Ask { field: text.into(), ..Ask::default() }
    }

    fn piece(id: usize, text: &str) -> Reply {
        Reply { id, event: Event::Piece(text.into()) }
    }

    fn say(ask: &mut Ask, question: &str) -> Request {
        let Some(Job::Assistant(request)) = put(ask, question) else { panic!() };
        request
    }

    fn done(id: usize) -> Reply {
        Reply { id, event: Event::Done }
    }

    // The conversation.

    #[test]
    fn send_shows_with_the_first_letter_and_not_for_spaces() {
        assert!(!typed("").can_send());
        assert!(!typed("  ").can_send());
        assert!(typed("w").can_send());
    }

    #[test]
    fn sending_empties_the_field_and_the_answer_is_loading() {
        let mut ask = typed("  why? ");
        let Some(Job::Assistant(request)) = ask.send(&[], &Config::default()) else { panic!() };
        assert_eq!(ask.field, "");
        assert_eq!(ask.thread().len(), 1);
        assert_eq!(ask.thread()[0].question, "why?");
        assert!(ask.thread()[0].loading());
        assert_eq!(request.messages.last(), Some(&Message::new(Role::User, "why?")));
    }

    #[test]
    fn nothing_to_send_is_no_request() {
        let mut ask = typed(" ");
        assert_eq!(ask.send(&[], &Config::default()), None);
        assert_eq!(put(&mut ask, "  "), None);
        assert!(ask.thread().is_empty());
    }

    #[test]
    fn a_picked_question_leaves_the_field_alone() {
        let mut ask = typed("half a thou");
        assert!(put(&mut ask, FLOAT).is_some());
        assert_eq!(ask.field, "half a thou");
    }

    #[test]
    fn an_answer_grows_piece_by_piece() {
        let mut ask = Ask::default();
        let id = say(&mut ask, "why?").id;
        // Some models open with blank lines; the place still says loading.
        let _ = ask.apply(piece(id, "\n\n"), &Config::default());
        assert!(ask.thread()[0].loading());
        let _ = ask.apply(piece(id, " be"), &Config::default());
        assert!(!ask.thread()[0].loading());
        let _ = ask.apply(piece(id, "cause"), &Config::default());
        assert_eq!((ask.thread()[0].answer.as_str(), &ask.thread()[0].status), ("because", &Status::Pending));
        let _ = ask.apply(done(id), &Config::default());
        assert_eq!(ask.thread()[0].status, Status::Done);
    }

    #[test]
    fn a_failure_keeps_what_had_arrived_and_later_replies_change_nothing() {
        let mut ask = Ask::default();
        let id = say(&mut ask, "why?").id;
        let _ = ask.apply(piece(id, "bec"), &Config::default());
        let _ = ask.apply(Reply { id, event: Event::Failed(AskError::Cut) }, &Config::default());
        let _ = ask.apply(piece(id, "ause"), &Config::default());
        let _ = ask.apply(done(id), &Config::default());
        let _ = ask.apply(piece(7, "nobody asked"), &Config::default());
        assert_eq!(ask.thread()[0].answer, "bec");
        assert_eq!(ask.thread()[0].status, Status::Failed(AskError::Cut));
    }

    #[test]
    fn an_answer_that_ends_empty_is_a_failure() {
        let mut ask = Ask::default();
        let id = say(&mut ask, "why?").id;
        let _ = ask.apply(done(id), &Config::default());
        assert_eq!(ask.thread()[0].status, Status::Failed(AskError::Empty));
        assert!(!ask.thread()[0].loading());
    }

    #[test]
    fn two_pending_answers_do_not_mix() {
        let mut ask = Ask::default();
        let first = say(&mut ask, "one?").id;
        let second = say(&mut ask, "two?").id;
        let _ = ask.apply(piece(second, "2"), &Config::default());
        let _ = ask.apply(piece(first, "1"), &Config::default());
        assert_eq!(ask.thread().iter().map(|e| e.answer.as_str()).collect::<Vec<_>>(), ["1", "2"]);
    }

    #[test]
    fn a_request_carries_the_finished_exchanges_only() {
        let mut ask = Ask::default();
        let ok = say(&mut ask, "one?").id;
        let _ = ask.apply(piece(ok, "1"), &Config::default());
        let _ = ask.apply(done(ok), &Config::default());
        let bad = say(&mut ask, "two?").id;
        let _ = ask.apply(Reply { id: bad, event: Event::Failed(AskError::Cut) }, &Config::default());
        say(&mut ask, "three?");
        let sent = say(&mut ask, "four?").messages;
        assert_eq!(sent[0].role, Role::System);
        assert_eq!(
            sent[1..].iter().map(|m| (m.role, m.content.as_str())).collect::<Vec<_>>(),
            [(Role::User, "one?"), (Role::Assistant, "1"), (Role::User, "four?")]
        );
    }

    // What the shell answers by itself.

    fn put(ask: &mut Ask, question: &str) -> Option<Job> {
        ask.put(question, &[("discord", "test"), ("mail", "hello")], &Config::default())
    }

    #[test]
    fn the_notifications_are_summed_up_here_and_told_to_nobody() {
        let mut ask = Ask::default();
        assert_eq!(put(&mut ask, " summarise my notifications "), None);
        assert_eq!(ask.thread()[0].answer, "2 waiting. discord: test. mail: hello.");
        assert_eq!(ask.thread()[0].status, Status::Done);
        ask.put(NOTES, &[], &Config::default());
        assert_eq!(ask.thread()[1].answer, "nothing is waiting.");

        let Some(Job::Assistant(request)) = put(&mut ask, "why?") else { panic!() };
        assert_eq!(request.messages.len(), 2, "the instruction and the question, nothing of the notifications");
    }

    #[test]
    fn the_fan_is_measured_and_the_answer_stays_here() {
        let mut ask = Ask::default();
        assert_eq!(put(&mut ask, FAN), Some(Job::Fan(0)));
        assert!(ask.thread()[0].loading());
        let _ = ask.apply(piece(0, "cpu is at 9%."), &Config::default());
        let _ = ask.apply(done(0), &Config::default());
        let Some(Job::Assistant(request)) = put(&mut ask, FLOAT) else { panic!() };
        assert_eq!(request.messages.len(), 2);
    }

    #[test]
    fn the_fan_answer_says_only_what_was_measured() {
        assert_eq!(
            fan(Some(36.4), Some(58.2), Some(("firefox", 12.0))),
            "cpu is at 36% and 58 °C. the busiest process is firefox with 12%. that is a normal range, so the fan should settle on its own."
        );
        assert_eq!(
            fan(Some(93.0), Some(81.0), Some(("rustc", 80.6))),
            "cpu is at 93% and 81 °C. the busiest process is rustc with 81%. that is warm enough for the fan to ramp up. closing it would help first."
        );
        assert_eq!(fan(Some(36.0), None, None), "cpu is at 36%. it has no temperature sensor to read.");
    }

    #[test]
    fn clear_starts_over_and_a_late_answer_finds_no_place() {
        let mut ask = Ask::default();
        let Some(Job::Assistant(old)) = put(&mut ask, "one?") else { panic!() };
        assert_eq!(put(&mut ask, "/clear"), None);
        assert!(ask.thread().is_empty());
        let Some(Job::Assistant(new)) = put(&mut ask, "two?") else { panic!() };
        let _ = ask.apply(piece(old.id, "1"), &Config::default());
        let _ = ask.apply(piece(new.id, "2"), &Config::default());
        assert_eq!(ask.thread()[0].answer, "2");
    }

    // Running a request.

    fn answer(backend: &dyn Backend) -> Exchange {
        let mut ask = Ask::default();
        let request = say(&mut ask, "why?");
        run(backend, request, &Stop::default(), |reply| assert_eq!(ask.apply(reply, &Config::default()), None));
        ask.thread()[0].clone()
    }

    #[test]
    fn a_canned_answer_runs_to_its_end() {
        let e = answer(&Canned(vec![Ok("be".into()), Ok("cause".into())]));
        assert_eq!((e.answer.as_str(), e.status), ("because", Status::Done));
    }

    #[test]
    fn a_canned_failure_ends_the_answer() {
        let e = answer(&Canned(vec![Ok("be".into()), Err(AskError::Cut), Ok("cause".into())]));
        assert_eq!((e.answer.as_str(), e.status), ("be", Status::Failed(AskError::Cut)));
    }

    // What is typed instead of a question.

    fn typed_to(ask: &mut Ask, text: &str, config: &Config) -> String {
        assert_eq!(ask.put(text, &[], config), None, "{text}");
        ask.thread().last().unwrap().answer.clone()
    }

    fn claude() -> Config {
        Config { ask: Settings { backend: Who::Claude, ..Settings::default() }, ..Config::default() }
    }

    fn kept(ask: &mut Ask, text: &str, config: &Config) -> (&'static str, String) {
        let Some(Job::Keep { key, value, .. }) = ask.put(text, &[], config) else { panic!("{text}") };
        (key, value)
    }

    #[test]
    fn choices_go_to_the_config_and_a_word_alone_says_what_it_is_now() {
        let (mut ask, ollama) = (Ask::default(), Config::default());
        assert_eq!(typed_to(&mut ask, "/backend", &ollama), "ollama answers. choose with /backend ollama or /backend claude.");
        assert_eq!(kept(&mut ask, "/backend claude", &ollama), ("ask.backend", "claude".into()));
        assert_eq!(typed_to(&mut ask, "/backend gemini", &ollama), "there is no gemini. there are ollama and claude.");
        assert!(typed_to(&mut ask, "/model", &claude()).starts_with("claude, the program's own choice."));
        assert_eq!(kept(&mut ask, "/model opus", &claude()), ("ask.claude_model", "opus".into()));
        assert_eq!(kept(&mut ask, "/model default", &claude()), ("ask.claude_model", "".into()));
        assert_eq!(typed_to(&mut ask, "/model --resume", &claude()), "--resume is no model's name.");
        assert_eq!(kept(&mut ask, "/tool none", &ollama), ("ask.tools", "false".into()));
        assert_eq!(typed_to(&mut ask, "/tool get", &ollama), "tools: functions. choose with /tool functions or /tool none.");
        assert_eq!(kept(&mut ask, "/temp 1", &ollama), ("ask.temperature", "1.0".into()));
        assert_eq!(typed_to(&mut ask, "/temp nan", &ollama), "the temperature goes from 0 to 2.");
        assert_eq!(kept(&mut ask, "/prompt ~/my prompt.md", &ollama), ("ask.prompt", "~/my prompt.md".into()));
        assert!(typed_to(&mut ask, "/key", &ollama).starts_with("there is no /key. there are:\n/clear: start over\n"));
        // None of it is told.
        let Some(Job::Assistant(request)) = put(&mut ask, "why?") else { panic!() };
        assert_eq!(request.messages.len(), 2);
    }

    #[test]
    fn a_model_is_chosen_from_what_ollama_has() {
        let c = Config::default();
        let has = || vec!["qwen3:4b".to_string(), "Llama3.2:latest".to_string()];
        let mut ask = Ask::default();
        for (typed, said) in [
            ("/model", "qwen3:4b answers. ollama has:\nqwen3:4b\nLlama3.2:latest"),
            ("/model mistral", "there is no mistral. ollama has:\nqwen3:4b\nLlama3.2:latest"),
        ] {
            let Some(Job::Models(id, want)) = ask.put(typed, &[], &c) else { panic!() };
            assert_eq!(ask.apply(Reply { id, event: Event::Models(has(), want) }, &c), None);
            assert_eq!(ask.thread().last().unwrap().answer, said);
        }
        let Some(Job::Models(id, want)) = ask.put("/model llama3.2", &[], &c) else { panic!() };
        let Some(Job::Keep { id: same, key: "ask.model", value, said }) = ask.apply(Reply { id, event: Event::Models(has(), want) }, &c) else { panic!() };
        assert_eq!((same, value.as_str()), (id, "Llama3.2:latest"));
        assert!(ask.pending(id));
        for event in [Event::Kept(c.ask.clone()), Event::Piece(said), Event::Done] {
            assert_eq!(ask.apply(Reply { id, event }, &c), None);
        }
        assert_eq!(ask.thread().last().unwrap().answer, "Llama3.2:latest answers from now on.");
        assert_eq!(ask.models(), has());
    }

    #[test]
    fn a_choice_is_written_and_comes_back_at_once() {
        let path = std::env::temp_dir().join(format!("hyprshell-ask-keep-{}.toml", std::process::id()));
        std::fs::write(&path, "[ask]\nbackend = \"ollama\" # who\n").unwrap();
        let (mut ask, mut config) = (Ask::default(), Config::default());
        let job = ask.put("/backend claude", &[], &config).unwrap();
        work(job, &config.clone(), &path, &Stop::default(), |reply| {
            if let Event::Kept(settings) = &reply.event {
                config.ask = settings.clone();
            }
            assert_eq!(ask.apply(reply, &config), None);
        });
        assert_eq!(config.ask.backend, Who::Claude);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "[ask]\nbackend = \"claude\" # who\n");
        assert!(ask.thread()[0].answer.contains("goes to anthropic"));

        std::fs::write(&path, "[ask\n").unwrap();
        let job = ask.put("/backend ollama", &[], &config).unwrap();
        work(job, &config, &path, &Stop::default(), |reply| assert_eq!(ask.apply(reply, &config), None));
        assert!(matches!(ask.thread()[1].status, Status::Failed(AskError::Local(_))));
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn a_prompt_of_the_user_is_told_first() {
        let path = std::env::temp_dir().join(format!("hyprshell-ask-prompt-{}.md", std::process::id()));
        std::fs::write(&path, "be a pirate.\n").unwrap();
        let with = |prompt: &std::path::Path| told_first(&Settings { prompt: prompt.display().to_string(), ..Settings::default() });
        assert_eq!(with(&path), Ok(Some("be a pirate.".into())));
        std::fs::remove_file(&path).unwrap();
        assert!(matches!(with(&path), Err(AskError::Local(_))));
        assert_eq!(told_first(&Settings::default()), Ok(None));
    }

    #[test]
    fn tab_writes_a_command_out_as_far_as_it_is_clear() {
        for (field, whole, fits) in [("/m", "/model ", 1), ("/", "/", 10), ("/l", "/load ", 1), ("/x", "/x", 0), ("why", "why", 0), ("", "", 0), ("/model qw", "/model qw", 0)] {
            let mut ask = typed(field);
            assert_eq!(ask.commands().len(), fits, "{field}");
            ask.complete();
            assert_eq!(ask.field, whole);
        }
    }

    #[test]
    fn every_question_and_every_end_is_a_change() {
        let mut ask = Ask::default();
        let id = say(&mut ask, "why?").id;
        let asked = ask.changes();
        assert!(asked > 0);
        let _ = ask.apply(piece(id, "because"), &Config::default());
        assert_eq!(ask.changes(), asked, "not every piece is written");
        let _ = ask.apply(done(id), &Config::default());
        assert!(ask.changes() > asked);
        let ended = ask.changes();
        put(&mut ask, "/clear");
        assert!(ask.changes() > ended);
    }
}

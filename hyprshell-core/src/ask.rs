//! The assistant behind the ask panel: the conversation ([`Ask`], plain data)
//! and who answers ([`Backend`]: [`Ollama`], or [`Canned`] for tests and for
//! building the panel on a machine without an assistant).
//!
//! Wiring, for the shell:
//! - Keep one [`Ask`] in the state, not in the panel: closing the panel drops
//!   nothing, and an answer that arrives while it is closed is there when it
//!   opens again.
//! - Typing writes `ask.field`; [`Ask::can_send`] says whether `send` shows.
//!   Enter and the button call [`Ask::send`], a picked question calls
//!   [`Ask::put`]. Both return the [`Job`] to run, or `None`.
//! - Run it on a thread of its own, one per question, since it blocks for as
//!   long as the answer takes:
//!   `std::thread::spawn(move || ask::run(&ollama, request, |reply| ..send..))`.
//!   [`Reply`] is the only type that crosses into the loop; hand it to
//!   [`Ask::apply`]. Never run it on iced's executor.
//! - Draw [`Ask::thread`] in order: the question, then `loading` in dots while
//!   [`Exchange::loading`], else the answer, and after a [`Status::Failed`]
//!   its error as one line. The antenna shows while the thread is empty.
//!
//! What leaves the shell: a fixed instruction, the questions and the earlier
//! answers, to `url` only. No window title, notification or sensor value: what
//! needs those is answered by the shell and marked [`Exchange::private`].

use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Read};

pub const DEFAULT_URL: &str = "http://127.0.0.1:11434";

const INSTRUCTION: &str = "you answer inside a narrow panel of a hyprland desktop on linux. be brief. \
    write plain text without markdown, in lowercase except where case matters.";

/// Why there is no answer, or only a part of one. Each prints as one line.
#[derive(Clone, PartialEq, Eq, Debug, thiserror::Error)]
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
    #[error("the answer broke off")]
    Cut,
    #[error("the assistant sent something unreadable")]
    BadReply,
    #[error("the assistant said nothing")]
    Empty,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    System,
    User,
    Assistant,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Message {
    pub role: Role,
    pub content: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Status {
    Pending,
    Done,
    Failed(AskError),
}

/// A question and what has arrived of its answer.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Exchange {
    pub question: String,
    pub answer: String,
    pub status: Status,
    /// Answered by the shell. The assistant is never told of it.
    pub private: bool,
}

/// One question to run, see [`run`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Request {
    /// The exchange the replies belong to.
    pub id: usize,
    pub messages: Vec<Message>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Reply {
    pub id: usize,
    pub event: Event,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Event {
    Piece(String),
    Done,
    Failed(AskError),
}

/// What has to run for an answer. Its replies come back as [`Reply`]s.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Job {
    /// [`run`] it with the backend.
    Assistant(Request),
    /// Measure, write [`fan`] and send it for this exchange.
    Fan(usize),
}

pub const FAN: &str = "why is the fan loud?";
pub const NOTES: &str = "summarise my notifications";
pub const FLOAT: &str = "how do i float a window?";
/// The questions to pick from. The first two need sensor values and
/// notifications: the shell answers those itself, picked or typed.
pub const QUESTIONS: [&str; 3] = [FAN, NOTES, FLOAT];
/// Typed instead of a question, it starts the conversation over.
pub const CLEAR: &str = "/clear";

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Ask {
    /// What stands in the field.
    pub field: String,
    thread: Vec<Exchange>,
    /// How many exchanges were cleared: the id of the first one there is.
    first: usize,
}

impl Exchange {
    /// Nothing to show of the answer yet.
    pub fn loading(&self) -> bool {
        self.status == Status::Pending && self.answer.is_empty()
    }
}

impl Ask {
    pub fn thread(&self) -> &[Exchange] {
        &self.thread
    }

    pub fn can_send(&self) -> bool {
        !self.field.trim().is_empty()
    }

    /// Ask what stands in the field and empty it.
    pub fn send(&mut self, notes: &[(&str, &str)]) -> Option<Job> {
        let question = std::mem::take(&mut self.field);
        self.put(&question, notes)
    }

    /// Ask the assistant. Allowed while an earlier answer is still on its way;
    /// that exchange is then not part of what the assistant is told.
    fn say(&mut self, question: &str) -> Option<Request> {
        let question = question.trim();
        if question.is_empty() {
            return None;
        }
        let message = |role, content: &str| Message { role, content: content.into() };
        let mut messages = vec![message(Role::System, INSTRUCTION)];
        for e in self.thread.iter().filter(|e| e.status == Status::Done && !e.private) {
            messages.push(message(Role::User, &e.question));
            messages.push(message(Role::Assistant, &e.answer));
        }
        messages.push(message(Role::User, question));
        self.thread.push(Exchange { question: question.into(), answer: String::new(), status: Status::Pending, private: false });
        Some(Request { id: self.first + self.thread.len() - 1, messages })
    }

    /// Ask the shell or the assistant. `notes` is the app and the title of
    /// every notification that waits.
    pub fn put(&mut self, question: &str, notes: &[(&str, &str)]) -> Option<Job> {
        match question.trim() {
            CLEAR => {
                self.first += self.thread.len();
                self.thread.clear();
                None
            }
            asked @ (FAN | NOTES) => {
                let id = self.say(asked)?.id;
                let e = self.thread.last_mut()?;
                e.private = true;
                if asked == FAN {
                    return Some(Job::Fan(id));
                }
                e.status = Status::Done;
                e.answer = match notes {
                    [] => "nothing is waiting.".into(),
                    _ => {
                        let list: Vec<String> = notes.iter().map(|(app, title)| format!("{app}: {title}")).collect();
                        format!("{} waiting. {}.", notes.len(), list.join(". "))
                    }
                };
                None
            }
            asked => self.say(asked).map(Job::Assistant),
        }
    }

    pub fn apply(&mut self, reply: Reply) {
        let Some(e) = reply.id.checked_sub(self.first).and_then(|i| self.thread.get_mut(i)).filter(|e| e.status == Status::Pending) else { return };
        match reply.event {
            Event::Piece(text) if e.answer.is_empty() => e.answer.push_str(text.trim_start()),
            Event::Piece(text) => e.answer.push_str(&text),
            Event::Done if e.answer.is_empty() => e.status = Status::Failed(AskError::Empty),
            Event::Done => e.status = Status::Done,
            Event::Failed(error) => e.status = Status::Failed(error),
        }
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

/// The pieces of one answer as they arrive. The end means the answer is
/// whole; an error is the last item.
pub type Answer = Box<dyn Iterator<Item = Result<String, AskError>>>;

/// Who answers. Both the call and the iterator may block.
pub trait Backend {
    fn answer(&self, messages: &[Message]) -> Answer;
}

/// Blocks until the answer is whole or has failed; `emit` gets every step.
pub fn run(backend: &dyn Backend, request: Request, mut emit: impl FnMut(Reply)) {
    let id = request.id;
    for item in backend.answer(&request.messages) {
        match item {
            Ok(text) => emit(Reply { id, event: Event::Piece(text) }),
            Err(error) => return emit(Reply { id, event: Event::Failed(error) }),
        }
    }
    emit(Reply { id, event: Event::Done });
}

/// Gives these pieces to every question. Never a stand-in for an assistant
/// that does not answer: that is [`AskError::NoServer`].
pub struct Canned(pub Vec<Result<String, AskError>>);

impl Backend for Canned {
    fn answer(&self, _: &[Message]) -> Answer {
        Box::new(self.0.clone().into_iter())
    }
}

/// A local Ollama, or one at an address the user set.
///
/// minreq is the client: blocking, no dependency of its own, streams the body
/// and undoes the chunked encoding, which is the part not worth writing here.
// shortcut: no tls, so no https address; turn on minreq's `https-rustls` when
// somebody has an Ollama behind one.
///
/// It is also the config's `[ask]`.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Ollama {
    pub url: String,
    /// Empty: the first one `/api/tags` lists.
    pub model: String,
}

impl Default for Ollama {
    fn default() -> Self {
        Self { url: DEFAULT_URL.into(), model: String::new() }
    }
}

/// The whole answer, loading the model included. Only there so that a server
/// that hangs does not leave the panel at `loading` for good.
const ANSWER_TIMEOUT: u64 = 15 * 60;
const TAGS_TIMEOUT: u64 = 10;
/// More than any line or list Ollama sends; bounds what a wrong server can.
const MAX_REPLY: u64 = 1 << 20;

#[derive(Deserialize)]
struct Tags {
    models: Vec<Tag>,
}

#[derive(Deserialize)]
struct Tag {
    name: String,
}

impl Ollama {
    /// The models installed there, in Ollama's order. Blocking.
    pub fn models(&self) -> Result<Vec<String>, AskError> {
        let reply = self.request(minreq::Method::Get, "/api/tags", None, TAGS_TIMEOUT)?;
        let tags: Tags = serde_json::from_reader(reply.take(MAX_REPLY)).map_err(|_| AskError::BadReply)?;
        Ok(tags.models.into_iter().map(|m| m.name).collect())
    }

    fn chat(&self, messages: &[Message]) -> Result<Pieces<minreq::ResponseLazy>, AskError> {
        let model = match self.model.as_str() {
            "" => self.models()?.into_iter().next().ok_or(AskError::NoModel)?,
            name => name.to_string(),
        };
        let body = serde_json::json!({ "model": model, "messages": messages, "stream": true });
        Ok(Pieces::new(self.request(minreq::Method::Post, "/api/chat", Some(body.to_string()), ANSWER_TIMEOUT)?))
    }

    fn request(&self, method: minreq::Method, path: &str, body: Option<String>, timeout: u64) -> Result<minreq::ResponseLazy, AskError> {
        // A redirect could carry the conversation to an address nobody set.
        let mut request = minreq::Request::new(method, format!("{}{path}", self.url.trim_end_matches('/')))
            .with_timeout(timeout)
            .with_follow_redirects(false);
        if let Some(body) = body {
            request = request.with_header("Content-Type", "application/json").with_body(body);
        }
        let reply = request.send_lazy().map_err(|e| {
            tracing::debug!("ollama at {}: {e}", self.url);
            match e {
                minreq::Error::HttpsFeatureNotEnabled | minreq::Error::InvalidProtocol => AskError::BadUrl(self.url.clone()),
                _ => AskError::NoServer(self.url.clone()),
            }
        })?;
        if reply.status_code == 200 {
            return Ok(reply);
        }
        let status = reply.status_code;
        let said = serde_json::from_reader(reply.take(MAX_REPLY)).ok().and_then(|line: Line| line.error);
        Err(AskError::Server(said.unwrap_or_else(|| format!("status {status}"))))
    }
}

impl Backend for Ollama {
    fn answer(&self, messages: &[Message]) -> Answer {
        match self.chat(messages) {
            Ok(pieces) => Box::new(pieces),
            Err(e) => Box::new(std::iter::once(Err(e))),
        }
    }
}

/// One line of the `/api/chat` stream. A model that thinks sends that in a
/// field of its own, which is left out: the panel says `loading` meanwhile.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Line {
    message: Content,
    done: bool,
    error: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Content {
    content: String,
}

/// The pieces in a stream of [`Line`]s.
struct Pieces<R> {
    reader: BufReader<R>,
    over: bool,
}

impl<R: Read> Pieces<R> {
    fn new(reader: R) -> Self {
        Self { reader: BufReader::new(reader), over: false }
    }

    fn line(&mut self) -> Result<Line, AskError> {
        let mut line = Vec::new();
        self.reader.by_ref().take(MAX_REPLY).read_until(b'\n', &mut line).map_err(|e| {
            tracing::debug!("ollama's answer broke off: {e}");
            AskError::Cut
        })?;
        let whole = line.ends_with(b"\n");
        if whole && line.trim_ascii().is_empty() {
            return Ok(Line::default());
        }
        serde_json::from_slice(&line).map_err(|_| match whole || line.len() as u64 == MAX_REPLY {
            true => AskError::BadReply,
            false => AskError::Cut,
        })
    }
}

impl<R: Read> Iterator for Pieces<R> {
    type Item = Result<String, AskError>;

    fn next(&mut self) -> Option<Self::Item> {
        while !self.over {
            let line = self.line().and_then(|l| l.error.clone().map_or(Ok(l), |e| Err(AskError::Server(e))));
            self.over = line.as_ref().map_or(true, |l| l.done);
            match line {
                Ok(l) if l.message.content.is_empty() => {}
                other => return Some(other.map(|l| l.message.content)),
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpListener;
    use std::thread::JoinHandle;

    fn typed(text: &str) -> Ask {
        Ask { field: text.into(), ..Ask::default() }
    }

    fn piece(id: usize, text: &str) -> Reply {
        Reply { id, event: Event::Piece(text.into()) }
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
        let Some(Job::Assistant(request)) = ask.send(&[]) else { panic!() };
        assert_eq!(ask.field, "");
        assert_eq!(ask.thread().len(), 1);
        assert_eq!(ask.thread()[0].question, "why?");
        assert!(ask.thread()[0].loading());
        assert_eq!(request.messages.last(), Some(&Message { role: Role::User, content: "why?".into() }));
    }

    #[test]
    fn nothing_to_send_is_no_request() {
        let mut ask = typed(" ");
        assert_eq!(ask.send(&[]), None);
        assert_eq!(ask.say("  "), None);
        assert!(ask.thread().is_empty());
    }

    #[test]
    fn a_picked_question_leaves_the_field_alone() {
        let mut ask = typed("half a thou");
        assert!(ask.say("how do i float a window?").is_some());
        assert_eq!(ask.field, "half a thou");
    }

    #[test]
    fn an_answer_grows_piece_by_piece() {
        let mut ask = Ask::default();
        let id = ask.say("why?").unwrap().id;
        // Some models open with blank lines; the place still says loading.
        ask.apply(piece(id, "\n\n"));
        assert!(ask.thread()[0].loading());
        ask.apply(piece(id, " be"));
        assert!(!ask.thread()[0].loading());
        ask.apply(piece(id, "cause"));
        assert_eq!((ask.thread()[0].answer.as_str(), &ask.thread()[0].status), ("because", &Status::Pending));
        ask.apply(done(id));
        assert_eq!(ask.thread()[0].status, Status::Done);
    }

    #[test]
    fn a_failure_keeps_what_had_arrived_and_later_replies_change_nothing() {
        let mut ask = Ask::default();
        let id = ask.say("why?").unwrap().id;
        ask.apply(piece(id, "bec"));
        ask.apply(Reply { id, event: Event::Failed(AskError::Cut) });
        ask.apply(piece(id, "ause"));
        ask.apply(done(id));
        ask.apply(piece(7, "nobody asked"));
        assert_eq!(ask.thread()[0].answer, "bec");
        assert_eq!(ask.thread()[0].status, Status::Failed(AskError::Cut));
    }

    #[test]
    fn an_answer_that_ends_empty_is_a_failure() {
        let mut ask = Ask::default();
        let id = ask.say("why?").unwrap().id;
        ask.apply(done(id));
        assert_eq!(ask.thread()[0].status, Status::Failed(AskError::Empty));
        assert!(!ask.thread()[0].loading());
    }

    #[test]
    fn two_pending_answers_do_not_mix() {
        let mut ask = Ask::default();
        let first = ask.say("one?").unwrap().id;
        let second = ask.say("two?").unwrap().id;
        ask.apply(piece(second, "2"));
        ask.apply(piece(first, "1"));
        assert_eq!(ask.thread().iter().map(|e| e.answer.as_str()).collect::<Vec<_>>(), ["1", "2"]);
    }

    #[test]
    fn a_request_carries_the_finished_exchanges_only() {
        let mut ask = Ask::default();
        let ok = ask.say("one?").unwrap().id;
        ask.apply(piece(ok, "1"));
        ask.apply(done(ok));
        let bad = ask.say("two?").unwrap().id;
        ask.apply(Reply { id: bad, event: Event::Failed(AskError::Cut) });
        ask.say("three?").unwrap();
        let sent = ask.say("four?").unwrap().messages;
        assert_eq!(sent[0].role, Role::System);
        assert_eq!(
            sent[1..].iter().map(|m| (m.role, m.content.as_str())).collect::<Vec<_>>(),
            [(Role::User, "one?"), (Role::Assistant, "1"), (Role::User, "four?")]
        );
    }

    // What the shell answers by itself.

    fn put(ask: &mut Ask, question: &str) -> Option<Job> {
        ask.put(question, &[("discord", "test"), ("mail", "hello")])
    }

    #[test]
    fn the_notifications_are_summed_up_here_and_told_to_nobody() {
        let mut ask = Ask::default();
        assert_eq!(put(&mut ask, " summarise my notifications "), None);
        assert_eq!(ask.thread()[0].answer, "2 waiting. discord: test. mail: hello.");
        assert_eq!(ask.thread()[0].status, Status::Done);
        ask.put(NOTES, &[]);
        assert_eq!(ask.thread()[1].answer, "nothing is waiting.");

        let Some(Job::Assistant(request)) = put(&mut ask, "why?") else { panic!() };
        assert_eq!(request.messages.len(), 2, "the instruction and the question, nothing of the notifications");
    }

    #[test]
    fn the_fan_is_measured_and_the_answer_stays_here() {
        let mut ask = Ask::default();
        assert_eq!(put(&mut ask, FAN), Some(Job::Fan(0)));
        assert!(ask.thread()[0].loading());
        ask.apply(piece(0, "cpu is at 9%."));
        ask.apply(done(0));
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
        ask.apply(piece(old.id, "1"));
        ask.apply(piece(new.id, "2"));
        assert_eq!(ask.thread()[0].answer, "2");
    }

    // Running a request.

    fn answer(backend: &dyn Backend) -> Exchange {
        let mut ask = Ask::default();
        let request = ask.say("why?").unwrap();
        run(backend, request, |reply| ask.apply(reply));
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

    // The stream parser. Lines as in Ollama's docs/api.md, chat streaming.

    const FIRST: &str = r#"{"model":"llama3.2","created_at":"2023-08-04T08:52:19.385406455-07:00","message":{"role":"assistant","content":"The é","images":null},"done":false}"#;
    const THINKING: &str = r#"{"model":"qwen3","message":{"role":"assistant","content":"","thinking":"hm"},"done":false}"#;
    const LAST: &str = r#"{"model":"llama3.2","created_at":"2023-08-04T19:22:45.499127Z","message":{"role":"assistant","content":""},"done":true,"total_duration":4883583458,"eval_count":282}"#;

    /// Hands over its chunks one `read` at a time, as a socket does.
    struct Chunks(Vec<Vec<u8>>);

    impl Read for Chunks {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            if self.0.is_empty() {
                return Ok(0);
            }
            let chunk = self.0.remove(0);
            buf[..chunk.len()].copy_from_slice(&chunk);
            Ok(chunk.len())
        }
    }

    fn pieces(chunks: Vec<Vec<u8>>) -> Vec<Result<String, AskError>> {
        Pieces::new(Chunks(chunks)).collect()
    }

    #[test]
    fn a_chunk_may_end_anywhere_in_a_line() {
        let stream = format!("{FIRST}\n{THINKING}\n{LAST}\n").into_bytes();
        // Every split, the middle of the two bytes of `é` included.
        for at in 1..stream.len() {
            let (a, b) = stream.split_at(at);
            assert_eq!(pieces(vec![a.into(), b.into()]), [Ok("The é".into())], "split at {at}");
        }
    }

    #[test]
    fn several_lines_in_one_chunk_are_several_pieces() {
        let stream = format!("{FIRST}\n\n{FIRST}\n{LAST}");
        assert_eq!(pieces(vec![stream.into()]), [Ok("The é".into()), Ok("The é".into())]);
    }

    #[test]
    fn a_stream_that_ends_before_done_is_cut() {
        assert_eq!(pieces(vec![]), [Err(AskError::Cut)]);
        assert_eq!(pieces(vec![format!("{FIRST}\n").into()]), [Ok("The é".into()), Err(AskError::Cut)]);
        assert_eq!(pieces(vec![format!("{FIRST}\n{}", &LAST[..40]).into()]), [Ok("The é".into()), Err(AskError::Cut)]);
    }

    #[test]
    fn an_error_line_ends_the_stream() {
        let stream = format!("{FIRST}\n{{\"error\":\"out of memory\"}}\n{LAST}\n");
        assert_eq!(pieces(vec![stream.into()]), [Ok("The é".into()), Err(AskError::Server("out of memory".into()))]);
    }

    #[test]
    fn a_line_that_is_not_json_is_a_bad_reply() {
        assert_eq!(pieces(vec![b"<html>\n".to_vec()]), [Err(AskError::BadReply)]);
    }

    #[test]
    fn an_endless_line_is_a_bad_reply() {
        let endless = std::io::repeat(b'x');
        assert_eq!(Pieces::new(endless).collect::<Vec<_>>(), [Err(AskError::BadReply)]);
    }

    // The client, against a server on a loopback port of the test's own.

    /// Answers one connection per reply, then stops. Joins to the requests.
    fn serve(replies: Vec<String>) -> (String, JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            replies
                .iter()
                .map(|reply| {
                    let (mut socket, _) = listener.accept().unwrap();
                    let mut reader = BufReader::new(socket.try_clone().unwrap());
                    let mut request = String::new();
                    while !request.ends_with("\r\n\r\n") {
                        assert_ne!(reader.read_line(&mut request).unwrap(), 0);
                    }
                    let length = request
                        .lines()
                        .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:")?.trim().parse().ok())
                        .unwrap_or(0);
                    let mut body = vec![0; length];
                    reader.read_exact(&mut body).unwrap();
                    socket.write_all(reply.as_bytes()).unwrap();
                    request + std::str::from_utf8(&body).unwrap()
                })
                .collect()
        });
        (url, server)
    }

    fn json(status: &str, body: &str) -> String {
        format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len())
    }

    fn chunked(chunks: &[&str]) -> String {
        let body: String = chunks.iter().map(|c| format!("{:x}\r\n{c}\r\n", c.len())).collect();
        format!("HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nTransfer-Encoding: chunked\r\n\r\n{body}")
    }

    #[test]
    fn ollama_streams_an_answer_from_the_named_model() {
        let (url, server) = serve(vec![chunked(&[&FIRST[..50], &FIRST[50..], "\n", LAST, "\n", ""])]);
        // A slash at the end of the url is not doubled.
        let e = answer(&Ollama { url: url + "/", model: "llama3.2".into() });
        assert_eq!((e.answer.as_str(), e.status), ("The é", Status::Done));
        let requests = server.join().unwrap();
        assert!(requests[0].starts_with("POST /api/chat HTTP/1.1\r\n"), "{}", requests[0]);
        let body: serde_json::Value = serde_json::from_str(requests[0].split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!((&body["model"], &body["stream"]), (&"llama3.2".into(), &true.into()));
        assert_eq!(body["messages"][1], serde_json::json!({ "role": "user", "content": "why?" }));
    }

    #[test]
    fn a_piece_is_there_before_the_next_one_is_sent() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let (go, wait) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let stream = chunked(&[FIRST, "\n", LAST, "\n", ""]);
            let (now, later) = stream.split_at(stream.find(LAST).unwrap());
            socket.write_all(now.as_bytes()).unwrap();
            // Only sent on once the first piece was seen.
            if wait.recv_timeout(std::time::Duration::from_secs(5)).is_ok() {
                socket.write_all(later.as_bytes()).unwrap();
            }
        });
        let mut ask = Ask::default();
        let request = ask.say("why?").unwrap();
        run(&Ollama { url, model: "x".into() }, request, |reply| {
            go.send(()).ok();
            ask.apply(reply);
        });
        assert_eq!(ask.thread()[0].status, Status::Done);
    }

    #[test]
    fn without_a_model_the_first_one_listed_answers() {
        let tags = r#"{"models":[{"name":"qwen3:4b","size":1},{"name":"llama3.2:latest"}]}"#;
        let (url, server) = serve(vec![json("200 OK", tags), chunked(&[FIRST, "\n", LAST, "\n", ""])]);
        assert_eq!(answer(&Ollama { url, model: String::new() }).status, Status::Done);
        let requests = server.join().unwrap();
        assert!(requests[0].starts_with("GET /api/tags "));
        assert!(requests[1].contains(r#""model":"qwen3:4b""#));
    }

    #[test]
    fn no_model_installed_is_its_own_error() {
        let (url, _server) = serve(vec![json("200 OK", r#"{"models":[]}"#)]);
        assert_eq!(answer(&Ollama { url, model: String::new() }).status, Status::Failed(AskError::NoModel));
    }

    #[test]
    fn a_refused_request_says_what_the_server_said() {
        let (url, _server) = serve(vec![json("404 Not Found", r#"{"error":"model 'x' not found"}"#)]);
        let e = answer(&Ollama { url, model: "x".into() });
        assert_eq!(e.status, Status::Failed(AskError::Server("model 'x' not found".into())));
    }

    #[test]
    fn a_redirect_is_not_followed() {
        let (url, _server) = serve(vec!["HTTP/1.1 307 Temporary Redirect\r\nLocation: http://127.0.0.1:1/\r\nContent-Length: 0\r\n\r\n".into()]);
        let e = answer(&Ollama { url, model: "x".into() });
        assert_eq!(e.status, Status::Failed(AskError::Server("status 307".into())));
    }

    #[test]
    fn a_server_that_hangs_up_leaves_a_cut_answer() {
        let (url, _server) = serve(vec![chunked(&[FIRST, "\n"])]);
        let e = answer(&Ollama { url, model: "x".into() });
        assert_eq!((e.answer.as_str(), e.status), ("The é", Status::Failed(AskError::Cut)));
    }

    #[test]
    fn no_server_is_an_error_that_fits_on_one_line() {
        // Bound and dropped: nobody listens there.
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let url = format!("http://127.0.0.1:{port}");
        for model in ["", "x"] {
            let e = answer(&Ollama { url: url.clone(), model: model.into() });
            assert_eq!(e.status, Status::Failed(AskError::NoServer(url.clone())));
        }
        assert_eq!(AskError::NoServer(url.clone()).to_string(), format!("no assistant answers at {url}"));
    }

    #[test]
    fn a_url_that_is_not_plain_http_is_refused() {
        for url in ["https://127.0.0.1:1", "127.0.0.1:1"] {
            let e = answer(&Ollama { url: url.into(), model: "x".into() });
            assert_eq!(e.status, Status::Failed(AskError::BadUrl(url.into())));
        }
    }
}

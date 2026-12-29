//! A local Ollama. Its `/api/chat` streams one JSON line per piece.

use super::{Answer, AskError, Backend, Message, Part, Request, Role, local};
use serde::Deserialize;
use serde_json::Value;
use std::io::{BufRead, BufReader, Read};

pub const DEFAULT_URL: &str = "http://127.0.0.1:11434";

/// A local Ollama, or one at an address the user set.
///
/// minreq is the client: blocking, no dependency of its own, streams the body
/// and undoes the chunked encoding, which is the part not worth writing here.
// shortcut: no tls, so no https address; turn on minreq's `https-rustls` when
// somebody has an Ollama behind one.
#[derive(Clone, PartialEq, Debug)]
pub struct Ollama {
    pub url: String,
    /// Empty: the first one `/api/tags` lists that runs there.
    pub model: String,
    pub temperature: Option<f32>,
}

/// The whole answer, loading the model included. Only there so that a server
/// that hangs does not leave the panel at `loading` for good.
const ANSWER_TIMEOUT: u64 = 15 * 60;
const TAGS_TIMEOUT: u64 = 10;
/// More than any line or list Ollama sends; bounds what a wrong server can.
const MAX_REPLY: u64 = 1 << 20;

#[derive(Deserialize)]
struct Tags {
    models: Vec<Installed>,
}

/// A model as an Ollama lists it. Some only have their name there and run at
/// ollama.com, or wherever `remote_host` says.
#[derive(Clone, PartialEq, Eq, Debug, Default, Deserialize)]
pub struct Installed {
    pub name: String,
    #[serde(default)]
    remote_host: String,
    #[serde(default)]
    remote_model: String,
}

impl From<&str> for Installed {
    fn from(name: &str) -> Self {
        Self { name: name.into(), ..Self::default() }
    }
}

impl Installed {
    /// It runs on another machine than the Ollama that lists it.
    pub fn away(&self) -> bool {
        let name = self.name.to_lowercase();
        !self.remote_host.is_empty() || !self.remote_model.is_empty() || name.ends_with(":cloud") || name.ends_with("-cloud")
    }

    /// `latest` is what a name without a tag means.
    pub fn is(&self, name: &str) -> bool {
        let bare = |name: &str| name.to_lowercase().trim_end_matches(":latest").to_string();
        bare(&self.name) == bare(name)
    }
}

/// What was said, without what a tool was asked and gave.
fn told(messages: &[Message]) -> Vec<Message> {
    let said = messages.iter().filter(|m| m.role != Role::Tool).map(|m| Message { tool_calls: Vec::new(), ..m.clone() });
    said.filter(|m| m.role != Role::Assistant || !m.content.is_empty()).collect()
}

impl Ollama {
    /// The models installed there, in Ollama's order. Blocking.
    pub fn models(&self) -> Result<Vec<Installed>, AskError> {
        let reply = self.request(minreq::Method::Get, "/api/tags", None, TAGS_TIMEOUT)?;
        let tags: Tags = serde_json::from_reader(reply.take(MAX_REPLY)).map_err(|_| AskError::BadReply)?;
        Ok(tags.models)
    }

    fn chat(&self, request: &Request) -> Result<Pieces<minreq::ResponseLazy>, AskError> {
        let model = match self.model.as_str() {
            "" => self.models()?.into_iter().find(|m| !m.away()).ok_or(AskError::NoModel)?.name,
            name => name.to_string(),
        };
        // What a tool reads stays on this machine: a model that is not known
        // to run here gets no tool, nothing a tool gave another one, and
        // nothing it asks for all the same.
        let private = !request.tools.is_empty() || request.messages.iter().any(|m| m.role == Role::Tool || !m.tool_calls.is_empty());
        let here = private && local(&self.url) && (self.model.is_empty() || self.models().is_ok_and(|all| all.iter().any(|m| m.is(&model) && !m.away())));
        let tools = if here { request.tools.as_slice() } else { &[] };
        let messages = if here { request.messages.clone() } else { told(&request.messages) };
        let mut body = serde_json::json!({ "model": model, "messages": messages, "stream": true });
        if let Some(temperature) = self.temperature {
            body["options"] = serde_json::json!({ "temperature": temperature });
        }
        let post = |body: &Value| self.request(minreq::Method::Post, "/api/chat", Some(body.to_string()), ANSWER_TIMEOUT);
        if !tools.is_empty() {
            body["tools"] = super::tools::offer(tools);
        }
        let reply = match post(&body) {
            // It then answers as a plain chat. Not asked for beforehand: that
            // would be one more request for every question.
            Err(AskError::Server(why)) if !tools.is_empty() && why.contains("does not support tools") => {
                body["tools"] = serde_json::json!([]);
                post(&body)
            }
            reply => reply,
        };
        Ok(Pieces { deaf: !here, ..Pieces::new(reply?) })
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
    fn answer(&self, request: &Request) -> Answer {
        match self.chat(request) {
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
    tool_calls: Vec<Value>,
}

/// The pieces in a stream of [`Line`]s.
struct Pieces<R> {
    reader: BufReader<R>,
    over: bool,
    /// The tools it has asked for so far.
    calls: Vec<Value>,
    /// It has none to ask for.
    deaf: bool,
}

impl<R: Read> Pieces<R> {
    fn new(reader: R) -> Self {
        Self { reader: BufReader::new(reader), over: false, calls: Vec::new(), deaf: false }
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
    type Item = Result<Part, AskError>;

    fn next(&mut self) -> Option<Self::Item> {
        while !self.over {
            let line = self.line().and_then(|l| l.error.clone().map_or(Ok(l), |e| Err(AskError::Server(e))));
            self.over = line.as_ref().map_or(true, |l| l.done);
            match line {
                Ok(l) => {
                    if !self.deaf {
                        self.calls.extend(l.message.tool_calls);
                    }
                    if !l.message.content.is_empty() {
                        return Some(Ok(Part::Text(l.message.content)));
                    }
                }
                Err(e) => {
                    self.calls.clear();
                    return Some(Err(e));
                }
            }
        }
        let calls = std::mem::take(&mut self.calls);
        (!calls.is_empty()).then_some(Ok(Part::Calls(calls)))
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::*;
    use std::io::Write;
    use std::net::TcpListener;
    use std::thread::JoinHandle;

    fn ask_why(ask: &mut Ask) -> Request {
        let Some(Job::Assistant(request)) = ask.put("why?", &[], &Config::default()) else { panic!() };
        Request { tools: Vec::new(), ..request }
    }

    fn answer(backend: &dyn Backend) -> Exchange {
        let mut ask = Ask::default();
        let request = ask_why(&mut ask);
        run(backend, request, &Stop::default(), |reply| assert_eq!(ask.apply(reply, &Config::default()), None));
        ask.thread()[0].clone()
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
        let text = |part| match part {
            Part::Text(text) => text,
            other => panic!("{other:?}"),
        };
        Pieces::new(Chunks(chunks)).map(|p| p.map(text)).collect()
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
        let e = answer(&Ollama { url: url + "/", model: "llama3.2".into(), temperature: None });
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
        let request = ask_why(&mut ask);
        run(&Ollama { url, model: "x".into(), temperature: None }, request, &Stop::default(), |reply| {
            go.send(()).ok();
            assert_eq!(ask.apply(reply, &Config::default()), None);
        });
        assert_eq!(ask.thread()[0].status, Status::Done);
    }

    #[test]
    fn without_a_model_the_first_one_listed_answers() {
        let tags = r#"{"models":[{"name":"qwen3:4b","size":1},{"name":"llama3.2:latest"}]}"#;
        let (url, server) = serve(vec![json("200 OK", tags), chunked(&[FIRST, "\n", LAST, "\n", ""])]);
        assert_eq!(answer(&Ollama { url, model: String::new(), temperature: None }).status, Status::Done);
        let requests = server.join().unwrap();
        assert!(requests[0].starts_with("GET /api/tags "));
        assert!(requests[1].contains(r#""model":"qwen3:4b""#));
    }

    #[test]
    fn no_model_installed_is_its_own_error() {
        let (url, _server) = serve(vec![json("200 OK", r#"{"models":[]}"#)]);
        assert_eq!(answer(&Ollama { url, model: String::new(), temperature: None }).status, Status::Failed(AskError::NoModel));
    }

    #[test]
    fn a_refused_request_says_what_the_server_said() {
        let (url, _server) = serve(vec![json("404 Not Found", r#"{"error":"model 'x' not found"}"#)]);
        let e = answer(&Ollama { url, model: "x".into(), temperature: None });
        assert_eq!(e.status, Status::Failed(AskError::Server("model 'x' not found".into())));
    }

    #[test]
    fn a_redirect_is_not_followed() {
        let (url, _server) = serve(vec!["HTTP/1.1 307 Temporary Redirect\r\nLocation: http://127.0.0.1:1/\r\nContent-Length: 0\r\n\r\n".into()]);
        let e = answer(&Ollama { url, model: "x".into(), temperature: None });
        assert_eq!(e.status, Status::Failed(AskError::Server("status 307".into())));
    }

    #[test]
    fn a_server_that_hangs_up_leaves_a_cut_answer() {
        let (url, _server) = serve(vec![chunked(&[FIRST, "\n"])]);
        let e = answer(&Ollama { url, model: "x".into(), temperature: None });
        assert_eq!((e.answer.as_str(), e.status), ("The é", Status::Failed(AskError::Cut)));
    }

    #[test]
    fn no_server_is_an_error_that_fits_on_one_line() {
        // Bound and dropped: nobody listens there.
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let url = format!("http://127.0.0.1:{port}");
        for model in ["", "x"] {
            let e = answer(&Ollama { url: url.clone(), model: model.into(), temperature: None });
            assert_eq!(e.status, Status::Failed(AskError::NoServer(url.clone())));
        }
        assert_eq!(AskError::NoServer(url.clone()).to_string(), format!("no assistant answers at {url}"));
    }

    #[test]
    fn a_url_that_is_not_plain_http_is_refused() {
        for url in ["https://127.0.0.1:1", "127.0.0.1:1"] {
            let e = answer(&Ollama { url: url.into(), model: "x".into(), temperature: None });
            assert_eq!(e.status, Status::Failed(AskError::BadUrl(url.into())));
        }
    }

    // Tools. A call as in Ollama's docs/api.md, chat streaming with tools.

    const CALL: &str = r#"{"model":"llama3.2","message":{"role":"assistant","content":"","tool_calls":[{"function":{"name":"get_shell_config","arguments":{}}}]},"done":false}"#;

    fn body(request: &str) -> serde_json::Value {
        serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap()
    }

    #[test]
    fn a_model_that_calls_gets_the_answer_and_goes_on() {
        let has = json("200 OK", r#"{"models":[{"name":"x:latest"}]}"#);
        let (url, server) = serve(vec![has.clone(), calls(), has, says()]);
        let config = Config { ask: Settings { url, model: "x".into(), temperature: Some(0.5), ..Settings::default() }, ..Config::default() };
        let mut ask = Ask::default();
        let mut job = ask.put("why?", &[], &config);
        while let Some(now) = job.take() {
            work(now, &config, std::path::Path::new("/nowhere"), &Stop::default(), |reply| {
                if let Some(next) = ask.apply(reply, &config) {
                    job = Some(next);
                }
            });
        }
        assert_eq!((ask.thread()[0].answer.as_str(), &ask.thread()[0].status), ("The é", &Status::Done));
        let requests = server.join().unwrap();
        let (first, second) = (body(&requests[1]), body(&requests[3]));
        assert_eq!(first["tools"].as_array().unwrap().len(), 4);
        assert_eq!(first["options"]["temperature"], 0.5);
        assert_eq!(second["messages"][2]["tool_calls"][0]["function"]["name"], "get_shell_config");
        assert_eq!((&second["messages"][3]["role"], &second["messages"][3]["tool_name"]), (&"tool".into(), &"get_shell_config".into()));
    }

    #[test]
    fn a_model_without_tools_still_answers() {
        let no = json("400 Bad Request", r#"{"error":"registry.ollama.ai/library/x:latest does not support tools"}"#);
        let (url, server) = serve(vec![json("200 OK", r#"{"models":[{"name":"x"}]}"#), no, says()]);
        let (mut ask, config) = (Ask::default(), with(&url, "x"));
        put(&mut ask, "why?", &config, &config);
        assert_eq!((ask.thread()[0].answer.as_str(), &ask.thread()[0].status), ("The é", &Status::Done));
        let requests = server.join().unwrap();
        assert_eq!(body(&requests[2])["tools"], serde_json::json!([]));
        assert!(body(&requests[2]).get("options").is_none());
    }

    #[test]
    fn stopping_hangs_up() {
        let (url, _server) = serve(vec![chunked(&[FIRST, "\n", FIRST, "\n", FIRST, "\n", LAST, "\n", ""])]);
        let request = ask_why(&mut Ask::default());
        let (stop, mut heard) = (Stop::default(), 0);
        run(&Ollama { url, model: "x".into(), temperature: None }, request, &stop, |_| {
            heard += 1;
            stop.now();
        });
        assert_eq!(heard, 1);
    }

    // Models that run elsewhere, though the Ollama on this machine lists them.

    /// Answers by path for as long as it is asked: this list of models, and
    /// the chats one after the other. What it was sent is in the second.
    fn stand_in(host: &str, tags: &str, chats: Vec<String>) -> (String, std::sync::Arc<std::sync::Mutex<Vec<serde_json::Value>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{host}:{}", listener.local_addr().unwrap().port());
        let heard = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let (tags, sent, mut chats) = (json("200 OK", tags), heard.clone(), chats.into_iter());
        std::thread::spawn(move || {
            for socket in listener.incoming() {
                let mut socket = socket.unwrap();
                let mut reader = BufReader::new(socket.try_clone().unwrap());
                let (mut first, mut line, mut length) = (String::new(), String::new(), 0);
                reader.read_line(&mut first).unwrap();
                while line != "\r\n" {
                    line.clear();
                    reader.read_line(&mut line).unwrap();
                    length = line.to_ascii_lowercase().strip_prefix("content-length:").map_or(length, |n| n.trim().parse().unwrap());
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                let reply = match first.contains("/api/tags") {
                    true => tags.clone(),
                    false => {
                        sent.lock().unwrap().push(serde_json::from_slice(&body).unwrap());
                        chats.next().unwrap()
                    }
                };
                socket.write_all(reply.as_bytes()).unwrap();
            }
        });
        (url, heard)
    }

    const TAGS: &str = r#"{"models":[
        {"name":"kimi-k3.1-pro:cloud","remote_model":"kimi-k3.1-pro","remote_host":"https://ollama.com:443","size":384},
        {"name":"renamed:latest","remote_model":"kimi-k3.1-pro","remote_host":"https://ollama.com:443","size":384},
        {"name":"qwen3:4b","size":1}]}"#;

    fn calls() -> String {
        chunked(&[CALL, "\n", LAST, "\n", ""])
    }

    fn says() -> String {
        chunked(&[FIRST, "\n", LAST, "\n", ""])
    }

    fn with(url: &str, model: &str) -> Config {
        Config { ask: Settings { url: url.into(), model: model.into(), ..Settings::default() }, ..Config::default() }
    }

    /// To the end, `then` being the config from the first reply on.
    fn put(ask: &mut Ask, question: &str, config: &Config, then: &Config) {
        let (mut job, mut config) = (ask.put(question, &[], config), config);
        while let Some(now) = job.take() {
            let mut came = Vec::new();
            work(now, config, std::path::Path::new("/nowhere"), &Stop::default(), |reply| came.push(reply));
            config = then;
            for reply in came {
                job = ask.apply(reply, config).or(job);
            }
        }
    }

    fn tools(body: &serde_json::Value) -> usize {
        body["tools"].as_array().map_or(0, Vec::len)
    }

    #[test]
    fn a_model_that_runs_elsewhere_gets_no_tools_and_what_it_calls_is_not_done() {
        // Named in the config, by whatever name; and one nobody can say anything about.
        for (model, tags) in [("kimi-k3.1-pro:cloud", TAGS), ("renamed", TAGS), ("gone", TAGS), ("qwen3:4b", "<html>")] {
            let (url, heard) = stand_in("127.0.0.1", tags, vec![calls(), says()]);
            let (mut ask, config) = (Ask::default(), with(&url, model));
            put(&mut ask, "why?", &config, &config);
            let heard = heard.lock().unwrap();
            assert_eq!((heard.len(), tools(&heard[0])), (1, 0), "{model}");
            assert!(ask.thread()[0].did.is_empty(), "{model}: {:?}", ask.thread()[0].did);
        }
    }

    #[test]
    fn a_model_that_runs_elsewhere_is_never_the_default() {
        let (url, heard) = stand_in("127.0.0.1", TAGS, vec![says()]);
        let config = with(&url, "");
        put(&mut Ask::default(), "why?", &config, &config);
        let asked = heard.lock().unwrap()[0].clone();
        assert_eq!((asked["model"].as_str(), tools(&asked)), (Some("qwen3:4b"), 4));
        let (url, heard) = stand_in("127.0.0.1", r#"{"models":[{"name":"gpt-oss:120b-cloud"}]}"#, vec![says()]);
        let (mut ask, config) = (Ask::default(), with(&url, ""));
        put(&mut ask, "why?", &config, &config);
        assert_eq!(ask.thread()[0].status, Status::Failed(AskError::NoModel));
        assert!(heard.lock().unwrap().is_empty());
    }

    #[test]
    fn what_a_tool_gave_stays_here_when_the_next_model_runs_elsewhere() {
        let (url, heard) = stand_in("127.0.0.1", TAGS, vec![calls(), says(), says()]);
        let (here, there) = (with(&url, "qwen3:4b"), with(&url, "renamed"));
        let mut ask = Ask::default();
        put(&mut ask, "one?", &here, &here);
        put(&mut ask, "two?", &there, &there);
        // Chosen while the one here was still at it.
        let (url, late) = stand_in("127.0.0.1", TAGS, vec![calls(), says()]);
        put(&mut Ask::default(), "one?", &with(&url, "qwen3:4b"), &with(&url, "renamed"));
        // And an Ollama that is not on this machine at all, as far as the address says.
        let (url, far) = stand_in("0.0.0.0", TAGS, vec![says()]);
        let far_one = with(&url, "qwen3:4b");
        put(&mut ask, "three?", &far_one, &far_one);
        for heard in [heard, late, far] {
            let heard = heard.lock().unwrap();
            let last = heard.last().unwrap();
            let text = last.to_string();
            assert!(!text.contains("workspaces") && !text.contains("get_shell_config"), "{text}");
            assert!(text.contains("one?") && tools(last) == 0);
        }
    }
}

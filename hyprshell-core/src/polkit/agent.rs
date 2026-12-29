//! The agent on the system bus: `org.freedesktop.PolicyKit1.AuthenticationAgent`
//! for the logind session of the shell. One thread reads the calls of polkit
//! and blocks until one comes; a helper that talks has one more. Nothing is
//! polled.
//!
//! The calls are answered by hand and not by zbus's object server: polkit
//! waits for the answer to `BeginAuthentication` for as long as the user
//! takes, and the answer is made where the state is, in the shell's loop.

use super::helper::{Helper, Line, Way};
use super::{Identity, Order, Outcome, Request};
use crate::little::Secret;
use crate::lock::faillock;
use crate::sysbus::{PROPERTIES, Stop, builder, hang_up};
use std::collections::HashMap;
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;
use zbus::blocking::{Connection, MessageIterator};
use zbus::message::Type;
use zbus::zvariant::{OwnedValue, Value};
use zbus::{Address, Message};

const DBUS: &str = "org.freedesktop.DBus";
const DBUS_PATH: &str = "/org/freedesktop/DBus";
const AUTHORITY: &str = "org.freedesktop.PolicyKit1";
const AUTHORITY_PATH: &str = "/org/freedesktop/PolicyKit1/Authority";
const AUTHORITY_IFACE: &str = "org.freedesktop.PolicyKit1.Authority";
const AGENT: &str = "org.freedesktop.PolicyKit1.AuthenticationAgent";
const PATH: &str = "/org/hyprshell/PolicyKit1/AuthenticationAgent";
/// polkit reads this one as "the user dismissed it".
const CANCELLED: &str = "org.freedesktop.PolicyKit1.Error.Cancelled";
const FAILED: &str = "org.freedesktop.PolicyKit1.Error.Failed";

#[derive(Debug, thiserror::Error)]
pub enum AgentError {
    /// The real authority is never told about a test bench.
    #[error("a dry run registers only on a system bus of its own")]
    Dry,
    #[error("logind names no session for this process")]
    Session,
    /// Also when another agent has the session: polkit's own words say so.
    #[error("{0}")]
    Bus(#[from] zbus::Error),
    #[error("{0}")]
    Thread(#[from] std::io::Error),
}

/// What polkit or a helper said. Give it to `State::polkit_take`.
#[derive(Clone, Debug)]
pub enum Event {
    Begin(Request),
    /// polkit took the request with this cookie back.
    Withdrawn(Secret),
    /// A line of the helper that was started with this round.
    Said(u32, Line),
    /// What pam_faillock leaves this helper's user, just before its `FAILURE`.
    Left(u32, u32),
}

/// Blocks until polkit or a helper says something. Ends when the [`Door`]
/// has gone.
pub struct Events(mpsc::Receiver<Event>);

impl Iterator for Events {
    type Item = Event;

    fn next(&mut self) -> Option<Event> {
        self.0.recv().ok()
    }
}

/// The calls polkit waits for an answer to, by cookie.
type Pending = Arc<Mutex<HashMap<String, Message>>>;

/// The agent, while one of these lives: it carries out what the state
/// orders. When the last goes, every request that waits is dismissed and
/// the agent unregisters. polkit also forgets an agent whose connection
/// ends, so a shell that is killed leaves none behind.
#[derive(Clone)]
pub struct Door(Arc<Mutex<Inner>>);

impl std::fmt::Debug for Door {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Door")
    }
}

struct Inner {
    conn: Connection,
    session: String,
    way: Way,
    pending: Pending,
    events: mpsc::Sender<Event>,
    helper: Option<Helper>,
    /// Ends the thread that reads the bus. Dropped after `drop` ran, so the
    /// last answers still go out.
    _stop: Stop,
}

impl Door {
    /// Register with polkit. Blocking, for a few round trips on the system
    /// bus. Fails when another agent has the session.
    pub fn open() -> Result<(Door, Events), AgentError> {
        if !crate::control::bus_allowed() {
            return Err(AgentError::Dry);
        }
        let (builder, socket) = builder(Address::system()?)?;
        // polkit may have to be started first.
        let conn = builder.method_timeout(Duration::from_secs(10)).build()?;
        let session = session(&conn).ok_or(AgentError::Session)?;
        Self::over(conn, socket, session, Way::from_env())
    }

    fn over(conn: Connection, socket: Option<UnixStream>, session: String, way: Way) -> Result<(Door, Events), AgentError> {
        // Listen before registering, so that no call is missed.
        let messages = MessageIterator::from(&conn);
        let rule = format!("type='signal',sender='{DBUS}',member='NameOwnerChanged',arg0='{AUTHORITY}'");
        conn.call_method(Some(DBUS), DBUS_PATH, Some(DBUS), "AddMatch", &(rule,))?;
        register(&conn, &session)?;
        let pending = Pending::default();
        let (events, receiver) = mpsc::channel();
        let stop = hang_up(&conn, &socket);
        let reader = Reader { conn: conn.clone(), session: session.clone(), pending: pending.clone(), events: events.clone() };
        std::thread::Builder::new().name("polkit".into()).spawn(move || reader.serve(messages))?;
        let inner = Inner { conn, session, way, pending, events, helper: None, _stop: stop };
        Ok((Door(Arc::new(Mutex::new(inner))), Events(receiver)))
    }

    /// The session this agent answers for.
    pub fn session(&self) -> String {
        self.0.lock().expect("the door's lock").session.clone()
    }

    /// Carry out what [`super::Polkit`] ordered. An answer is written to the
    /// helper here, at once: it is a line into a socket.
    pub fn obey(&self, orders: Vec<Order>) {
        let mut inner = self.0.lock().expect("the door's lock");
        for order in orders {
            match order {
                Order::Converse { round, user, cookie } => inner.converse(round, &user, &cookie),
                Order::Answer(answer) => {
                    // A helper that is gone says so itself, as a failure.
                    if let Some(Err(e)) = inner.helper.as_mut().map(|h| h.answer(answer)) {
                        tracing::debug!("polkit: the helper took no answer: {e}");
                    }
                }
                Order::Hang => inner.helper = None,
                Order::Reply { cookie, how } => inner.reply(&cookie.0, how),
            }
        }
    }
}

impl Inner {
    fn converse(&mut self, round: u32, user: &str, cookie: &Secret) {
        self.helper = None;
        let events = self.events.clone();
        let lines = Helper::start(&self.way, user, cookie).and_then(|(helper, lines)| {
            let said = events.clone();
            let user = user.to_string();
            // It ends with the helper, and the helper with `self.helper`.
            std::thread::Builder::new().name("polkit-helper".into()).spawn(move || {
                for line in lines {
                    if let (Line::Failure, Some(left)) = (&line, faillock::left(&user)) {
                        let _ = said.send(Event::Left(round, left));
                    }
                    if said.send(Event::Said(round, line)).is_err() {
                        return;
                    }
                }
            })?;
            Ok(helper)
        });
        match lines {
            Ok(helper) => self.helper = Some(helper),
            Err(e) => {
                tracing::warn!("polkit: no helper: {e}");
                let _ = events.send(Event::Said(round, Line::Failure));
            }
        }
    }

    fn reply(&mut self, cookie: &str, how: Outcome) {
        let Some(call) = self.pending.lock().expect("the pending calls' lock").remove(cookie) else { return };
        answer(&self.conn, &call, how);
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        self.helper = None;
        let waiting: Vec<Message> = self.pending.lock().expect("the pending calls' lock").drain().map(|(_, call)| call).collect();
        for call in waiting {
            answer(&self.conn, &call, Outcome::Cancelled);
        }
        let unregistered =
            self.conn.call_method(Some(AUTHORITY), AUTHORITY_PATH, Some(AUTHORITY_IFACE), "UnregisterAuthenticationAgent", &(subject(&self.session), PATH));
        if let Err(e) = unregistered {
            tracing::debug!("polkit: not unregistered: {e}");
        }
    }
}

fn answer(conn: &Connection, call: &Message, how: Outcome) {
    let header = call.header();
    let sent = match how {
        Outcome::Done => conn.reply(&header, &()),
        Outcome::Cancelled => conn.reply_error(&header, CANCELLED, &("dismissed",)),
        Outcome::Failed => conn.reply_error(&header, FAILED, &("not authorized",)),
    };
    if let Err(e) = sent {
        tracing::warn!("polkit: cannot answer: {e}");
    }
}

/// The session logind has for this process, or for its user's display when
/// the shell was started by the user's systemd: polkit looks it up the same
/// way and refuses any other.
fn session(conn: &Connection) -> Option<String> {
    let auto = "/org/freedesktop/login1/session/auto";
    let asked = conn.call_method(Some("org.freedesktop.login1"), auto, Some(PROPERTIES), "Get", &("org.freedesktop.login1.Session", "Id"));
    let id = asked.ok().and_then(|reply| reply.body().deserialize::<OwnedValue>().ok()).and_then(|id| String::try_from(id).ok());
    // A bus without logind is a test bench's.
    id.or_else(|| std::env::var("XDG_SESSION_ID").ok()).filter(|id| !id.is_empty())
}

fn subject(session: &str) -> (&'static str, HashMap<&'static str, Value<'_>>) {
    ("unix-session", HashMap::from([("session-id", Value::from(session))]))
}

fn register(conn: &Connection, session: &str) -> zbus::Result<()> {
    // The language of the messages, looked up as libpolkit-agent does.
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|name| std::env::var(name).ok().filter(|l| !l.is_empty()));
    let locale = locale.unwrap_or_else(|| "en_US.UTF-8".into());
    conn.call_method(Some(AUTHORITY), AUTHORITY_PATH, Some(AUTHORITY_IFACE), "RegisterAuthenticationAgent", &(subject(session), locale, PATH))?;
    Ok(())
}

/// The arguments of `BeginAuthentication`.
type Begin = (String, String, String, HashMap<String, String>, String, Vec<(String, HashMap<String, OwnedValue>)>);

/// polkit lists users and groups; like its own agents, this one asks users
/// only, and only those it has a name for.
fn request(call: Begin, users: &HashMap<u32, Arc<str>>, me: u32, stat: impl Fn(u32) -> Option<(String, u32)>) -> Request {
    let (action, message, _icon, details, cookie, identities) = call;
    let user = |(kind, details): &(String, HashMap<String, OwnedValue>)| {
        let uid = details.get("uid").filter(|_| kind == "unix-user")?.downcast_ref::<u32>().ok()?;
        Some(Identity { uid, name: users.get(&uid)?.to_string() })
    };
    let identities: Vec<Identity> = identities.iter().filter_map(user).collect();
    let first = identities.iter().position(|i| i.uid == me).unwrap_or(0);
    // The only thing polkit 128 says about who asks.
    let program = details.get("polkit.subject-pid").and_then(|pid| pid.parse().ok()).and_then(&stat);
    // The first process of all starts everything: it is nobody's name.
    let parent = program.as_ref().filter(|(_, parent)| *parent > 1).and_then(|(_, parent)| stat(*parent)).map(|(name, _)| name);
    Request { cookie: Secret(cookie), action, message, program: program.map(|(name, _)| name), parent, identities, first }
}

/// From `/proc/<pid>/stat`: `77 (a name) S 12 ...`. The name may hold brackets
/// and spaces itself, so it ends at the last one.
fn name_and_parent(stat: &str) -> Option<(String, u32)> {
    let (start, rest) = stat.rsplit_once(") ")?;
    let (_, name) = start.split_once('(')?;
    Some((name.into(), rest.split(' ').nth(1)?.parse().ok()?))
}

struct Reader {
    conn: Connection,
    session: String,
    pending: Pending,
    events: mpsc::Sender<Event>,
}

impl Reader {
    fn serve(self, messages: MessageIterator) {
        for msg in messages {
            let Ok(msg) = msg else { return };
            let header = msg.header();
            let member = header.member().map(|m| m.as_str()).unwrap_or_default();
            let ours = header.path().is_some_and(|p| p.as_str() == PATH) && header.interface().is_none_or(|i| i.as_str() == AGENT);
            let refuse = |name: &str, why: &str| drop(self.conn.reply_error(&header, name, &(why,)));
            match (header.message_type(), member) {
                (Type::Signal, "NameOwnerChanged") if header.sender().is_some_and(|s| s.as_str() == DBUS) => self.came_back(&msg),
                (Type::MethodCall, "BeginAuthentication") if ours => {
                    let Ok(call) = msg.body().deserialize::<Begin>() else {
                        refuse(FAILED, "not the arguments of BeginAuthentication");
                        continue;
                    };
                    let users = crate::system::process::parse_passwd(&std::fs::read_to_string("/etc/passwd").unwrap_or_default());
                    let stat = |pid: u32| name_and_parent(&std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?);
                    let request = request(call, &users, rustix::process::getuid().as_raw(), stat);
                    if request.identities.is_empty() {
                        refuse(FAILED, "no user among the identities");
                        continue;
                    }
                    let mut pending = self.pending.lock().expect("the pending calls' lock");
                    if pending.contains_key(&request.cookie.0) {
                        refuse(FAILED, "this cookie is asked for already");
                        continue;
                    }
                    tracing::debug!("polkit: asked for {}", request.action);
                    pending.insert(request.cookie.0.clone(), msg.clone());
                    drop(pending);
                    if self.events.send(Event::Begin(request)).is_err() {
                        return;
                    }
                }
                (Type::MethodCall, "CancelAuthentication") if ours => {
                    let cookie = msg.body().deserialize::<(String,)>().map(|(cookie,)| cookie).unwrap_or_default();
                    if !self.pending.lock().expect("the pending calls' lock").contains_key(&cookie) {
                        refuse(FAILED, "no request waits with this cookie");
                    } else if self.conn.reply(&header, &()).is_err() || self.events.send(Event::Withdrawn(Secret(cookie))).is_err() {
                        return;
                    }
                }
                // Or the caller waits for nothing until its own patience ends.
                (Type::MethodCall, _) => refuse("org.freedesktop.DBus.Error.UnknownMethod", "an authentication agent and nothing else"),
                _ => {}
            }
        }
    }

    /// polkit was started anew and knows no agent any more.
    fn came_back(&self, msg: &Message) {
        let Ok((_, _, new)) = msg.body().deserialize::<(String, String, String)>() else { return };
        if !new.is_empty() {
            match register(&self.conn, &self.session) {
                Ok(()) => tracing::info!("polkit came back: registered again"),
                Err(e) => tracing::warn!("polkit came back, and the agent is not registered: {e}"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::helper::tests::{one_password, read_line, socket_helper};
    use super::super::{Hand, Polkit};
    use super::*;
    use crate::sysbus::tests::PrivateBus;
    use std::io::Write;
    use std::thread::JoinHandle;
    use zbus::message::Header;

    const WAIT: Duration = Duration::from_secs(5);

    /// polkit's side of it, on a bus of its own: it keeps one agent and
    /// writes down what it was told.
    struct Authority {
        agent: Mutex<Option<String>>,
        log: mpsc::Sender<String>,
    }

    #[zbus::interface(name = "org.freedesktop.PolicyKit1.Authority")]
    impl Authority {
        fn register_authentication_agent(
            &self,
            #[zbus(header)] header: Header<'_>,
            subject: (String, HashMap<String, OwnedValue>),
            _locale: &str,
            object_path: &str,
        ) -> zbus::fdo::Result<()> {
            let mut agent = self.agent.lock().unwrap();
            if agent.is_some() {
                return Err(zbus::fdo::Error::Failed("An authentication agent already exists for the given subject".into()));
            }
            *agent = header.sender().map(|s| s.to_string());
            let session = subject.1.get("session-id").and_then(|v| v.downcast_ref::<String>().ok()).unwrap_or_default();
            let _ = self.log.send(format!("register {} {session} {object_path}", subject.0));
            Ok(())
        }

        fn unregister_authentication_agent(&self, subject: (String, HashMap<String, OwnedValue>), object_path: &str) {
            *self.agent.lock().unwrap() = None;
            let _ = self.log.send(format!("unregister {} {object_path}", subject.0));
        }
    }

    struct Bench {
        bus: PrivateBus,
        polkit: Connection,
        log: mpsc::Receiver<String>,
    }

    impl Bench {
        fn start() -> Self {
            let bus = PrivateBus::start();
            let (log, said) = mpsc::channel();
            let polkit = bus.connect();
            polkit.object_server().at(AUTHORITY_PATH, Authority { agent: Mutex::new(None), log }).unwrap();
            polkit.request_name(AUTHORITY).unwrap();
            Self { bus, polkit, log: said }
        }

        fn agent(&self, way: Way) -> Result<(Door, Events), AgentError> {
            // As `open` does it, with the socket to hang up with.
            let (builder, socket) = builder(self.bus.address()).unwrap();
            Door::over(builder.method_timeout(Duration::from_secs(2)).build().unwrap(), socket, "c2".into(), way)
        }

        fn said(&self) -> String {
            self.log.recv_timeout(WAIT).expect("a word of the authority")
        }

        fn name(door: &Door) -> String {
            door.0.lock().unwrap().conn.unique_name().unwrap().to_string()
        }

        /// `BeginAuthentication` for root, as polkit calls it: the thread
        /// ends with the answer, `Ok` or the name of the error.
        fn begin(&self, door: &Door, cookie: &'static str) -> JoinHandle<Result<(), String>> {
            let (polkit, agent) = (self.polkit.clone(), Self::name(door));
            std::thread::spawn(move || {
                let details = HashMap::from([("polkit.subject-pid", std::process::id().to_string())]);
                let root = ("unix-user", HashMap::from([("uid", Value::from(0u32))]));
                let args = ("org.example.act", "Authentication is needed.", "", details, cookie, vec![root]);
                polkit.call_method(Some(agent.as_str()), PATH, Some(AGENT), "BeginAuthentication", &args).map(drop).map_err(error_name)
            })
        }

        fn cancel(&self, door: &Door, cookie: &str) -> Result<(), String> {
            let agent = Self::name(door);
            self.polkit.call_method(Some(agent.as_str()), PATH, Some(AGENT), "CancelAuthentication", &(cookie,)).map(drop).map_err(error_name)
        }
    }

    fn error_name(e: zbus::Error) -> String {
        match e {
            zbus::Error::MethodError(name, _, _) => name.to_string(),
            other => other.to_string(),
        }
    }

    /// What the shell does: every event to the state, every order to the
    /// door, until the state is as wanted.
    fn run(door: &Door, events: &Events, state: &mut Polkit, until: impl Fn(&Polkit) -> bool) {
        while !until(state) {
            let event = events.0.recv_timeout(WAIT).expect("an event");
            door.obey(state.take(event));
        }
    }

    fn asked(state: &Polkit) -> bool {
        state.asks()
    }

    fn gone(state: &Polkit) -> bool {
        state.view().is_none()
    }

    fn answer(door: &Door, state: &mut Polkit, text: &str) {
        door.obey(state.hand(Hand::Text(Secret(text.into()))));
        door.obey(state.hand(Hand::Submit));
    }

    #[test]
    fn it_registers_for_its_session_and_unregisters_when_it_goes() {
        let bench = Bench::start();
        let (door, mut events) = bench.agent(Way { socket: None, program: None }).unwrap();
        assert_eq!(bench.said(), format!("register unix-session c2 {PATH}"));
        assert_eq!(door.session(), "c2");
        // Only one per session, and polkit's own words say why.
        let second = bench.agent(Way { socket: None, program: None }).err().unwrap().to_string();
        assert!(second.contains("already exists"), "{second}");
        drop(door);
        assert_eq!(bench.said(), format!("unregister unix-session {PATH}"));
        assert!(events.next().is_none());
    }

    #[test]
    fn the_right_password_ends_the_call_without_an_error() {
        let bench = Bench::start();
        let (way, saw) = socket_helper("agent-right", one_password);
        let (door, events) = bench.agent(way).unwrap();
        let call = bench.begin(&door, "cookie-1");
        let mut state = Polkit::default();
        run(&door, &events, &mut state, asked);
        let view = state.view().unwrap();
        assert_eq!((view.want.as_str(), view.action.as_str(), view.user.as_str()), ("authentication is needed", "org.example.act", "root"));
        // This test's own process asked, by the name the kernel has for it.
        assert_eq!(view.from, format!("from {}", std::fs::read_to_string("/proc/self/comm").unwrap().trim().to_lowercase()));
        answer(&door, &mut state, "right");
        run(&door, &events, &mut state, gone);
        assert_eq!(call.join().unwrap(), Ok(()));
        assert_eq!(saw.recv().unwrap(), ("root".into(), "cookie-1".into()));
    }

    #[test]
    fn a_wrong_password_asks_again_with_the_same_cookie() {
        let bench = Bench::start();
        let (way, saw) = socket_helper("agent-wrong", one_password);
        let (door, events) = bench.agent(way).unwrap();
        let call = bench.begin(&door, "cookie-1");
        let mut state = Polkit::default();
        run(&door, &events, &mut state, asked);
        answer(&door, &mut state, "wrong");
        run(&door, &events, &mut state, |s| asked(s) && !s.view().unwrap().warn.is_empty());
        assert_eq!(state.view().unwrap().warn, "wrong password, 2 tries left");
        assert!(!call.is_finished());
        answer(&door, &mut state, "right");
        run(&door, &events, &mut state, gone);
        assert_eq!(call.join().unwrap(), Ok(()));
        assert_eq!(saw.iter().take(2).collect::<Vec<_>>(), [("root".into(), "cookie-1".into()), ("root".into(), "cookie-1".into())]);
    }

    #[test]
    fn cancel_is_a_dismissal_and_hangs_up_on_the_helper() {
        let bench = Bench::start();
        let (hung, up) = mpsc::channel();
        let (way, _saw) = socket_helper("agent-cancel", move |from, to| {
            to.write_all(b"PAM_PROMPT_ECHO_OFF Password: \n").unwrap();
            hung.send(read_line(from)).unwrap();
        });
        let (door, events) = bench.agent(way).unwrap();
        let call = bench.begin(&door, "cookie-1");
        let mut state = Polkit::default();
        run(&door, &events, &mut state, asked);
        door.obey(state.hand(Hand::Text(Secret("half".into()))));
        door.obey(state.hand(Hand::Cancel));
        assert_eq!(call.join().unwrap(), Err(CANCELLED.into()));
        // The helper saw the end, and nothing of what was typed.
        assert_eq!(up.recv_timeout(WAIT).unwrap(), "");
    }

    #[test]
    fn polkit_takes_a_request_back() {
        let bench = Bench::start();
        let (way, _saw) = socket_helper("agent-back", one_password);
        let (door, events) = bench.agent(way).unwrap();
        let call = bench.begin(&door, "cookie-1");
        let mut state = Polkit::default();
        run(&door, &events, &mut state, asked);
        assert_eq!(bench.cancel(&door, "nobody"), Err(FAILED.into()));
        assert_eq!(bench.cancel(&door, "cookie-1"), Ok(()));
        run(&door, &events, &mut state, gone);
        assert_eq!(call.join().unwrap(), Err(CANCELLED.into()));
    }

    #[test]
    fn a_helper_that_dies_or_is_not_there_fails_the_request() {
        let bench = Bench::start();
        let (way, _saw) = socket_helper("agent-dies", |_, _| {});
        let (door, events) = bench.agent(way).unwrap();
        let call = bench.begin(&door, "cookie-1");
        let mut state = Polkit::default();
        run(&door, &events, &mut state, |s| s.view().is_some());
        run(&door, &events, &mut state, gone);
        assert_eq!(call.join().unwrap(), Err(FAILED.into()));
        drop(door);

        // Dead after the answer: that counts as a wrong one, and is asked again.
        let bench = Bench::start();
        let (way, _saw) = socket_helper("agent-dies-late", |from, to| {
            to.write_all(b"PAM_PROMPT_ECHO_OFF Password: \n").unwrap();
            read_line(from);
        });
        let (door, events) = bench.agent(way).unwrap();
        let call = bench.begin(&door, "cookie-1");
        run(&door, &events, &mut state, asked);
        answer(&door, &mut state, "any");
        run(&door, &events, &mut state, |s| asked(s) && s.view().unwrap().warn == "wrong password, 2 tries left");
        door.obey(state.hand(Hand::Cancel));
        assert_eq!(call.join().unwrap(), Err(CANCELLED.into()));
        drop(door);

        let bench = Bench::start();
        let (door, events) = bench.agent(Way { socket: None, program: None }).unwrap();
        let call = bench.begin(&door, "cookie-1");
        run(&door, &events, &mut state, |s| s.view().is_some());
        run(&door, &events, &mut state, gone);
        assert_eq!(call.join().unwrap(), Err(FAILED.into()));
    }

    #[test]
    fn requests_wait_in_line_and_a_cookie_is_asked_once() {
        let bench = Bench::start();
        let (way, saw) = socket_helper("agent-line", one_password);
        let (door, events) = bench.agent(way).unwrap();
        let first = bench.begin(&door, "cookie-1");
        let mut state = Polkit::default();
        run(&door, &events, &mut state, asked);
        let second = bench.begin(&door, "cookie-2");
        run(&door, &events, &mut state, |s| s.view().unwrap().waiting == 1);
        assert_eq!(bench.begin(&door, "cookie-2").join().unwrap(), Err(FAILED.into()));
        // Only the first has a helper.
        assert_eq!(saw.recv_timeout(WAIT).unwrap().1, "cookie-1");
        assert!(saw.try_recv().is_err());
        answer(&door, &mut state, "right");
        run(&door, &events, &mut state, |s| asked(s) && s.view().unwrap().waiting == 0);
        assert_eq!(first.join().unwrap(), Ok(()));
        assert_eq!(saw.recv_timeout(WAIT).unwrap().1, "cookie-2");
        // The agent goes while one waits: polkit hears a dismissal.
        drop(door);
        assert_eq!(second.join().unwrap(), Err(CANCELLED.into()));
    }

    #[test]
    fn another_call_gets_an_error_and_not_silence() {
        let bench = Bench::start();
        let (door, _events) = bench.agent(Way { socket: None, program: None }).unwrap();
        let agent = Bench::name(&door);
        let ping = bench.polkit.call_method(Some(agent.as_str()), PATH, Some(AGENT), "Dance", &());
        assert_eq!(ping.map(drop).map_err(error_name), Err("org.freedesktop.DBus.Error.UnknownMethod".into()));
        let begin = bench.polkit.call_method(Some(agent.as_str()), PATH, Some(AGENT), "BeginAuthentication", &("too", "few"));
        assert_eq!(begin.map(drop).map_err(error_name), Err(FAILED.into()));
    }

    #[test]
    fn it_registers_again_when_polkit_comes_back() {
        let bench = Bench::start();
        let (_door, _events) = bench.agent(Way { socket: None, program: None }).unwrap();
        assert!(bench.said().starts_with("register"));
        // A new polkit knows nobody.
        bench.polkit.release_name(AUTHORITY).unwrap();
        *bench.polkit.object_server().interface::<_, Authority>(AUTHORITY_PATH).unwrap().get().agent.lock().unwrap() = None;
        bench.polkit.request_name(AUTHORITY).unwrap();
        assert_eq!(bench.said(), format!("register unix-session c2 {PATH}"));
    }

    #[test]
    fn a_request_names_the_users_it_can_ask_and_starts_with_this_one() {
        let users = HashMap::from([(0, Arc::from("root")), (1000, Arc::from("ada"))]);
        let uid = |kind: &str, uid: u32| (kind.to_string(), HashMap::from([("uid".to_string(), OwnedValue::from(uid))]));
        let gid = ("unix-group".to_string(), HashMap::from([("gid".to_string(), OwnedValue::from(10u32))]));
        // A group, a user nobody knows here, and a user that is called a group.
        let identities = vec![gid, uid("unix-user", 0), uid("unix-user", 4242), uid("unix-user", 1000), uid("unix-group", 1000)];
        let details = HashMap::from([("polkit.subject-pid".to_string(), "77".to_string()), ("polkit.caller-pid".to_string(), "1".to_string())]);
        let call = ("org.example.act".into(), "Do it?".into(), "drive-harddisk".into(), details, "cookie".into(), identities);
        let stat = |pid: u32| name_and_parent(match pid {
            77 => "77 (gparted (gui)) S 12 77 77",
            12 => "12 (sway) S 1 12 12",
            _ => return None,
        });
        let r = request(call, &users, 1000, stat);
        let names: Vec<_> = r.identities.iter().map(|i| (i.uid, i.name.as_str())).collect();
        assert_eq!((names, r.first), (vec![(0, "root"), (1000, "ada")], 1));
        assert_eq!((r.program.as_deref(), r.parent.as_deref(), r.cookie), (Some("gparted (gui)"), Some("sway"), Secret("cookie".into())));
        // One that the first process of all started has no parent to name.
        let details = HashMap::from([("polkit.subject-pid".to_string(), "12".to_string())]);
        let call = (String::new(), String::new(), String::new(), details, String::new(), vec![uid("unix-user", 0)]);
        assert_eq!(request(call, &users, 1000, stat).parent, None);
        // Somebody else's session, or nobody known: the first, or none.
        let call = (String::new(), String::new(), String::new(), HashMap::new(), String::new(), vec![uid("unix-user", 0)]);
        assert_eq!(request(call, &users, 1000, |_| None).first, 0);
        let call = (String::new(), String::new(), String::new(), HashMap::new(), String::new(), vec![uid("unix-user", 7)]);
        assert!(request(call, &users, 1000, |_| None).identities.is_empty());
    }
}

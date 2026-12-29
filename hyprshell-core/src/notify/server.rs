//! `org.freedesktop.Notifications` on the session bus, version 1.2 of the
//! notification spec. zbus answers the calls on a thread of its own; what the
//! shell needs of them comes out of [`Events`].

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use chrono::{DateTime, Local};
use zbus::blocking::Connection;
use zbus::blocking::connection::Builder;
use zbus::fdo::RequestNameFlags;
use zbus::zvariant::Value;

use super::{Action, CardText, DEFAULT_ACTION, Note, Signal, clean};

const NAME: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";

// Longer than any card shows, short enough that no program can fill a list.
const MAX_APP: usize = 40;
const MAX_TITLE: usize = 120;
const MAX_BODY: usize = 500;
const MAX_LABEL: usize = 40;
const MAX_KEY: usize = 256;
const MAX_ACTIONS: usize = 8;

/// The last id given out. Per process and not per [`Server`], so the notes
/// of an earlier connection keep theirs to themselves.
static LAST_ID: AtomicU32 = AtomicU32::new(0);

/// An id for a note of the shell's own, which comes from no program.
pub fn next_id() -> u32 {
    LAST_ID.fetch_add(1, Ordering::Relaxed) + 1
}

#[derive(Debug, thiserror::Error)]
pub enum NotifyError {
    /// Another program shows the notifications of this session.
    #[error("another notification daemon is running")]
    Taken,
    /// A test bench never shows the notifications of the user's session.
    #[error("a dry run asks only on a session bus of its own")]
    Dry,
    #[error("session d-bus: {0}")]
    Bus(#[from] zbus::Error),
}

/// What a program asked for.
#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    /// New, or a new text for the note with the same id.
    Arrived(Note),
    /// Take this one back.
    Close(u32),
}

/// The arguments of `Notify`, without the id.
struct Call<'a> {
    app: &'a str,
    icon: &'a str,
    title: &'a str,
    body: &'a str,
    actions: Vec<&'a str>,
    hints: HashMap<&'a str, Value<'a>>,
    timeout: i32,
}

impl Call<'_> {
    fn hint_str(&self, name: &str) -> Option<&str> {
        self.hints.get(name).and_then(|v| v.downcast_ref().ok())
    }

    fn note(&self, id: u32, time: DateTime<Local>) -> Note {
        let mut app = clean::text(self.app, MAX_APP);
        if app.is_empty() {
            app = clean::text(self.hint_str("desktop-entry").unwrap_or_default(), MAX_APP);
        }
        let mut title = clean::text(self.title, MAX_TITLE);
        let mut body = clean::text(self.body, MAX_BODY);
        if title.is_empty() {
            // The title is what a click opens, so a note always has one.
            title = clean::text(self.body, MAX_TITLE);
            body.clear();
        }
        let actions = self.actions.as_chunks::<2>().0.iter().filter(|pair| pair[0].len() <= MAX_KEY).filter_map(|pair| {
            let label = clean::text(pair[1], MAX_LABEL);
            (pair[0] == DEFAULT_ACTION || !label.is_empty()).then(|| Action { key: pair[0].into(), label })
        });
        Note {
            id,
            app,
            time,
            title,
            body,
            // A byte in the spec; some programs send an int.
            urgent: match self.hints.get("urgency") {
                Some(Value::U8(n)) => *n == 2,
                Some(Value::I32(n)) => *n == 2,
                Some(Value::U32(n)) => *n == 2,
                _ => false,
            },
            actions: actions.take(MAX_ACTIONS).collect(),
            resident: matches!(self.hints.get("resident"), Some(Value::Bool(true))),
            transient: matches!(self.hints.get("transient"), Some(Value::Bool(true)) | Some(Value::U8(1..)) | Some(Value::I32(1..))),
            timeout: u64::try_from(self.timeout).ok().map(Duration::from_millis),
            icon: self.hint_str("image-path").and_then(clean::icon).or_else(|| clean::icon(self.icon)),
            alarm: None,
            card: CardText::default(),
        }
    }
}

struct Daemon {
    events: mpsc::Sender<Event>,
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl Daemon {
    #[allow(clippy::too_many_arguments)] // The spec's signature.
    fn notify(
        &self,
        app_name: &str,
        replaces_id: u32,
        app_icon: &str,
        summary: &str,
        body: &str,
        actions: Vec<&str>,
        hints: HashMap<&str, Value<'_>>,
        expire_timeout: i32,
    ) -> u32 {
        // An id from before the shell started may since belong to another note.
        let known = (1..=LAST_ID.load(Ordering::Relaxed)).contains(&replaces_id);
        let id = if known { replaces_id } else { next_id() };
        let call = Call { app: app_name, icon: app_icon, title: summary, body, actions, hints, timeout: expire_timeout };
        let _ = self.events.send(Event::Arrived(call.note(id, Local::now())));
        id
    }

    /// Always succeeds: whether the note still exists is known in the shell's
    /// loop, not here.
    fn close_notification(&self, id: u32) {
        let _ = self.events.send(Event::Close(id));
    }

    fn get_capabilities(&self) -> Vec<&'static str> {
        vec!["actions", "body", "persistence"]
    }

    fn get_server_information(&self) -> (&'static str, &'static str, &'static str, &'static str) {
        ("hyprshell", "hyprshell", env!("CARGO_PKG_VERSION"), "1.2")
    }
}

/// Owns the name while it lives. Dropping it gives the name back and ends
/// its [`Events`].
#[derive(Debug)]
pub struct Server {
    conn: Connection,
}

/// Blocks until a program asks for something; nothing is polled.
// shortcut: does not end when the bus itself dies, which ends the session
// anyway; watch the connection if the shell ever outlives its bus.
#[derive(Debug)]
pub struct Events(mpsc::Receiver<Event>);

impl Iterator for Events {
    type Item = Event;

    fn next(&mut self) -> Option<Event> {
        self.0.recv().ok()
    }
}

impl Server {
    /// Blocking, for a few round trips on the session bus.
    pub fn start() -> Result<(Server, Events), NotifyError> {
        if !crate::control::session_allowed() {
            return Err(NotifyError::Dry);
        }
        Self::on(crate::sysbus::builder(zbus::Address::session()?)?.0)
    }

    fn on(bus: Builder<'_>) -> Result<(Server, Events), NotifyError> {
        let (sender, events) = mpsc::channel();
        // The object is there before the name, so no call can miss it.
        let conn = bus.serve_at(PATH, Daemon { events: sender })?.build()?;
        // Never `request_name`: that one asks to replace the owner. Without
        // these flags the bus says no, and nobody can take the name from us.
        match conn.request_name_with_flags(NAME, RequestNameFlags::DoNotQueue.into()) {
            Ok(_) => Ok((Server { conn }, Events(events))),
            Err(zbus::Error::NameTaken) => Err(NotifyError::Taken),
            Err(e) => Err(e.into()),
        }
    }

    /// Tell the senders what became of their notes.
    pub fn emit(&self, signals: &[Signal]) {
        for signal in signals {
            let sent = match signal {
                Signal::Action { id, key } => {
                    self.conn.emit_signal(None::<&str>, PATH, NAME, "ActionInvoked", &(id, key))
                }
                Signal::Closed { id, reason } => {
                    self.conn.emit_signal(None::<&str>, PATH, NAME, "NotificationClosed", &(id, *reason as u32))
                }
            };
            if let Err(e) = sent {
                tracing::warn!("cannot answer a notification: {e}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notify::{DEFAULT_ACTION, Icon, Notes, Reason};
    use std::io::{BufRead, BufReader};
    use std::process::{Child, Command, Stdio};

    fn hints<const N: usize>(list: [(&'static str, Value<'static>); N]) -> HashMap<&'static str, Value<'static>> {
        HashMap::from(list)
    }

    fn call(hints: HashMap<&'static str, Value<'static>>) -> Call<'static> {
        Call { app: "kitty", icon: "", title: "t", body: "b", actions: vec![], hints, timeout: -1 }
    }

    #[test]
    fn a_plain_call_becomes_a_note() {
        let time = Local::now();
        let note = Call { title: " <b>done</b>\n", body: "a &amp; b", ..call(hints([])) }.note(7, time);
        assert_eq!((note.id, note.app.as_str(), note.title.as_str(), note.body.as_str()), (7, "kitty", "done", "a & b"));
        assert_eq!((note.time, note.urgent, note.resident, note.timeout, note.icon), (time, false, false, None, None));
    }

    #[test]
    fn only_critical_is_urgent_whatever_number_type_carries_it() {
        let urgent = |v: Value<'static>| call(hints([("urgency", v)])).note(1, Local::now()).urgent;
        assert!(urgent(Value::U8(2)));
        assert!(urgent(Value::I32(2)));
        assert!(urgent(Value::U32(2)));
        assert!(!urgent(Value::U8(1)));
        assert!(!urgent(Value::from("critical")));
    }

    #[test]
    fn actions_come_in_pairs_and_unusable_ones_are_dropped() {
        let long = "k".repeat(300);
        let actions = vec!["default", "", "open", "open <b>folder</b>", "blank", " ", &long, "x", "odd"];
        let note = Call { actions, ..call(hints([])) }.note(1, Local::now());
        let keys: Vec<_> = note.actions.iter().map(|a| a.key.as_str()).collect();
        assert_eq!(keys, [DEFAULT_ACTION, "open"]);
        assert_eq!(note.buttons().next().unwrap().label, "open folder");
        let many = Call { actions: ["k", "l"].repeat(50), ..call(hints([])) }.note(1, Local::now());
        assert_eq!(many.actions.len(), MAX_ACTIONS);
    }

    #[test]
    fn timeouts_of_the_spec() {
        let timeout = |timeout| Call { timeout, ..call(hints([])) }.note(1, Local::now()).timeout;
        assert_eq!(timeout(-1), None);
        assert_eq!(timeout(0), Some(Duration::ZERO));
        assert_eq!(timeout(2500), Some(Duration::from_millis(2500)));
    }

    #[test]
    fn a_nameless_program_goes_by_its_desktop_entry_and_a_missing_title_by_the_body() {
        let entry = hints([("desktop-entry", Value::from("org.kde.dolphin")), ("resident", Value::from(true))]);
        let note = Call { app: "", title: "", ..call(entry) }.note(1, Local::now());
        assert_eq!((note.app.as_str(), note.title.as_str(), note.body.as_str()), ("org.kde.dolphin", "b", ""));
        assert!(note.resident && !note.transient);
        assert!(call(hints([("transient", Value::from(true))])).note(1, Local::now()).transient);
    }

    #[test]
    fn the_image_path_wins_over_the_app_icon_and_a_remote_one_is_skipped() {
        let icon = |path: &'static str| {
            Call { icon: "kitty", ..call(hints([("image-path", Value::from(path))])) }.note(1, Local::now()).icon
        };
        assert_eq!(icon("/tmp/a.png"), Some(Icon::Path("/tmp/a.png".into())));
        assert_eq!(icon("https://x.test/a.png"), Some(Icon::Name("kitty".into())));
    }

    /// A bus of its own, so no test can reach the desktop's.
    struct Bus {
        daemon: Child,
        address: String,
    }

    impl Bus {
        fn start() -> Self {
            let mut daemon = Command::new("dbus-daemon")
                .args(["--session", "--nofork", "--print-address=1"])
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let mut address = String::new();
            BufReader::new(daemon.stdout.take().unwrap()).read_line(&mut address).unwrap();
            Self { daemon, address: address.trim().into() }
        }

        fn server(&self) -> Result<(Server, Events), NotifyError> {
            Server::on(Builder::address(self.address.as_str())?)
        }

        fn command(&self, program: &str, args: &[&str]) -> Command {
            // A failed test must not leave one waiting for good.
            let mut c = Command::new("timeout");
            c.args(["10", program]).args(args).env("DBUS_SESSION_BUS_ADDRESS", &self.address).stdout(Stdio::piped());
            c
        }

        fn output(&self, program: &str, args: &[&str]) -> String {
            let out = self.command(program, args).output().unwrap();
            assert!(out.status.success(), "{program} {args:?}");
            String::from_utf8(out.stdout).unwrap().trim().into()
        }
    }

    impl Drop for Bus {
        fn drop(&mut self) {
            let _ = self.daemon.kill();
            let _ = self.daemon.wait();
        }
    }

    fn arrived(events: &mut Events) -> Note {
        match events.next() {
            Some(Event::Arrived(note)) => note,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    #[ignore = "starts dbus-daemon and notify-send, on a bus of its own"]
    fn a_taken_name_is_its_own_error_and_is_never_taken_over() {
        let bus = Bus::start();
        let first = bus.server().unwrap();
        assert!(matches!(bus.server(), Err(NotifyError::Taken)));
        // The first one still answers, and leaving frees the name for a retry.
        assert!(bus.output("gdbus", &GET_SERVER_INFORMATION).contains("hyprshell"));
        drop(first);
        // The bus notices the closed connection a moment later.
        let again = (0..100).find_map(|_| bus.server().ok().or_else(|| {
            std::thread::sleep(Duration::from_millis(10));
            None
        }));
        assert!(again.is_some());
    }

    const GET_SERVER_INFORMATION: [&str; 8] = [
        "call",
        "--session",
        "--dest",
        NAME,
        "--object-path",
        PATH,
        "--method",
        "org.freedesktop.Notifications.GetServerInformation",
    ];

    #[test]
    #[ignore = "starts dbus-daemon and notify-send, on a bus of its own"]
    fn notify_send_is_heard_and_answered() {
        let bus = Bus::start();
        let (server, mut events) = bus.server().unwrap();
        let now = Duration::ZERO;
        let mut notes = Notes::default();
        // The event can be here before notify-send has read its id, and it
        // ignores signals until then. No user clicks that fast.
        let settle = || std::thread::sleep(Duration::from_millis(200));

        let id = bus.output("notify-send", &["-p", "-a", "kitty", "-t", "2500", "build", "<b>0</b> errors"]);
        let note = arrived(&mut events);
        println!("{note:?}");
        assert_eq!((note.app.as_str(), note.title.as_str(), note.body.as_str()), ("kitty", "build", "0 errors"));
        assert_eq!((note.id.to_string(), note.timeout), (id.clone(), Some(Duration::from_millis(2500))));
        notes.arrive(note, now);

        assert_eq!(bus.output("notify-send", &["-p", "-r", &id, "again"]), id);
        assert_eq!(arrived(&mut events).id.to_string(), id);
        // An id this shell never gave out gets a new one.
        assert_ne!(bus.output("notify-send", &["-p", "-r", "2000000000", "x"]), "2000000000");
        arrived(&mut events);

        // This one waits until it is told what happened.
        let waiting = bus
            .command("notify-send", &["-u", "critical", "-A", "snooze=snooze", "dentist"])
            .spawn()
            .unwrap();
        let note = arrived(&mut events);
        println!("{note:?}");
        assert!(note.urgent);
        let id = note.id;
        notes.arrive(note, now);
        settle();
        server.emit(&notes.act(id, "snooze", now));
        let out = waiting.wait_with_output().unwrap();
        println!("notify-send printed {:?}", String::from_utf8_lossy(&out.stdout));
        assert_eq!(out.stdout, b"snooze\n");
        // It closes its own note then, which is gone here already.
        assert_eq!(events.next(), Some(Event::Close(id)));
        assert_eq!(notes.withdraw(id, now), []);

        // And one that is only closed.
        let mut waiting = bus.command("notify-send", &["-w", "bye"]).spawn().unwrap();
        let id = arrived(&mut events).id;
        settle();
        server.emit(&[Signal::Closed { id, reason: Reason::Dismissed }]);
        assert!(waiting.wait().unwrap().success());

        let close = ["call", "--session", "--dest", NAME, "--object-path", PATH, "--method"];
        let method = "org.freedesktop.Notifications.CloseNotification";
        bus.output("gdbus", &[&close[..], &[method, "3"]].concat());
        assert_eq!(events.next(), Some(Event::Close(3)));
        let method = "org.freedesktop.Notifications.GetCapabilities";
        assert_eq!(bus.output("gdbus", &[&close[..], &[method]].concat()), "(['actions', 'body', 'persistence'],)");

        drop(server);
        assert_eq!(events.next(), None);
    }
}

//! What logind says before the session ends: what this machine can do, and
//! which programs hold a lock against its shutdown. Only questions: what the
//! quit menu does goes through [`crate::session`].

use crate::session::Action;
use crate::sysbus::{self, Stop};
use std::os::unix::net::UnixStream;
use std::time::Duration;
use zbus::Address;
use zbus::blocking::{Connection, MessageIterator};

const LOGIN: &str = "org.freedesktop.login1";
const PATH: &str = "/org/freedesktop/login1";
const MANAGER: &str = "org.freedesktop.login1.Manager";
/// The number of locks is a property that tells when it changes.
const CHANGED: &str = "type='signal',sender='org.freedesktop.login1',path='/org/freedesktop/login1',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged'";
/// The menu waits for the first answer before it opens.
const PATIENCE: Duration = Duration::from_millis(500);

/// What, who, why, mode, and the user and the process that hold it.
type Inhibitor = (String, String, String, String, u32, u32);

/// A connection to logind. As an iterator it gives the programs that block
/// the shutdown, now and again whenever that may have changed; it blocks in
/// between.
pub struct Logind {
    conn: Connection,
    changes: MessageIterator,
    stop: Option<Stop>,
    first: bool,
    _socket: Option<UnixStream>,
}

impl Logind {
    pub fn connect() -> zbus::Result<Self> {
        Self::over(Address::system()?)
    }

    fn over(address: Address) -> zbus::Result<Self> {
        let (builder, socket) = sysbus::builder(address)?;
        let conn = builder.method_timeout(PATIENCE).build()?;
        let stop = sysbus::hang_up(&conn, &socket);
        let changes = MessageIterator::for_match_rule(CHANGED, &conn, Some(16))?;
        Ok(Self { conn, changes, stop: Some(stop), first: true, _socket: socket })
    }

    /// Ends the connection, from any thread. Without this it ends when it is
    /// dropped.
    pub fn stop(&mut self) -> Option<Stop> {
        self.stop.take()
    }

    /// What the menu can offer here.
    pub fn can(&self) -> Vec<Action> {
        can(|method| self.conn.call_method(Some(LOGIN), PATH, Some(MANAGER), method, &()).ok()?.body().deserialize().ok())
    }

    pub fn blockers(&self) -> zbus::Result<Vec<String>> {
        let reply = self.conn.call_method(Some(LOGIN), PATH, Some(MANAGER), "ListInhibitors", &())?;
        Ok(blockers(&reply.body().deserialize::<Vec<Inhibitor>>()?))
    }
}

impl Iterator for Logind {
    type Item = zbus::Result<Vec<String>>;

    fn next(&mut self) -> Option<Self::Item> {
        if !std::mem::take(&mut self.first) && let Err(e) = self.changes.next()? {
            return Some(Err(e));
        }
        Some(self.blockers())
    }
}

/// `na` is a machine that cannot, `no` a user who may not. Everything else can
/// be tried, a password or a lock in the way included.
fn can(ask: impl Fn(&str) -> Option<String>) -> Vec<Action> {
    let offered = |action: &Action| {
        let method = match action {
            Action::Lock | Action::LogOut => return true,
            Action::Sleep => "CanSuspend",
            Action::Hibernate => "CanHibernate",
            Action::Restart => "CanReboot",
            Action::Firmware => "CanRebootToFirmwareSetup",
            Action::ShutDown => "CanPowerOff",
        };
        !matches!(ask(method).as_deref(), Some("na" | "no"))
    };
    Action::ALL.into_iter().filter(offered).collect()
}

/// By the name of the program. A `delay` lock only puts something away first,
/// and gets the time for it.
fn blockers(locks: &[Inhibitor]) -> Vec<String> {
    let blocks = |(what, who, _, mode, ..): &&Inhibitor| what.split(':').any(|w| w == "shutdown") && mode.starts_with("block") && !who.trim().is_empty();
    locks.iter().filter(blocks).map(|(_, who, ..)| who.trim().to_lowercase()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Action::*;
    use crate::sysbus::testing::Bus;
    use std::sync::{Arc, Mutex};

    #[test]
    fn what_logind_says_no_to_is_left_out() {
        let said = |method: &str| {
            Some(match method {
                "CanHibernate" => "na",
                "CanRebootToFirmwareSetup" => "no",
                "CanPowerOff" => "challenge",
                "CanReboot" => "inhibitor-blocked",
                _ => "yes",
            }.to_string())
        };
        assert_eq!(can(said), [Lock, Sleep, LogOut, Restart, ShutDown]);
        // Without an answer nothing is known, and nothing is left out.
        assert_eq!(can(|_| None), Action::ALL);
    }

    fn lock(what: &str, who: &str, mode: &str) -> Inhibitor {
        (what.into(), who.into(), "why it is so".into(), mode.into(), 1000, 7)
    }

    #[test]
    fn only_those_that_block_the_shutdown_are_named_by_program() {
        let locks = [
            lock("sleep", "NetworkManager", "delay"),
            lock("shutdown", "Herdr", "delay"),
            lock("sleep:idle", "mpv", "block"),
            lock("shutdown:sleep", "Pika Backup", "block"),
            lock("idle:shutdown", "packagekitd", "block-weak"),
            lock("shutdown", " ", "block"),
        ];
        assert_eq!(blockers(&locks), ["pika backup", "packagekitd"]);
    }

    type Locks = Arc<Mutex<Vec<Inhibitor>>>;
    struct Manager(Locks);

    #[zbus::interface(name = "org.freedesktop.login1.Manager")]
    impl Manager {
        fn list_inhibitors(&self) -> Vec<Inhibitor> {
            self.0.lock().unwrap().clone()
        }
        fn can_hibernate(&self) -> &str {
            "na"
        }
    }

    #[test]
    #[ignore = "starts a dbus-daemon"]
    fn it_follows_a_logind_and_ends_when_told() {
        let bus = Bus::start();
        let address = || -> Address { bus.address.parse().unwrap() };
        let locks = Locks::default();
        let server = zbus::blocking::connection::Builder::address(address()).unwrap();
        let server = server.name(LOGIN).unwrap().serve_at(PATH, Manager(locks.clone())).unwrap().build().unwrap();
        let mut logind = Logind::over(address()).unwrap();
        // The stand-in has none of the other questions: unknown, so they stay.
        assert_eq!(logind.can(), [Lock, Sleep, LogOut, Restart, Firmware, ShutDown]);
        let stop = logind.stop().unwrap();
        assert_eq!(logind.next().unwrap().unwrap(), Vec::<String>::new());
        locks.lock().unwrap().push(lock("shutdown", "Backup", "block"));
        let changed = (MANAGER, std::collections::HashMap::from([("NCurrentInhibitors", zbus::zvariant::Value::from(1u64))]), Vec::<&str>::new());
        server.emit_signal(None::<&str>, PATH, sysbus::PROPERTIES, "PropertiesChanged", &changed).unwrap();
        assert_eq!(logind.next().unwrap().unwrap(), ["backup"]);
        let waits = std::thread::spawn(move || logind.next().is_none_or(|r| r.is_err()));
        std::thread::sleep(std::time::Duration::from_millis(50));
        drop(stop);
        assert!(waits.join().unwrap());
    }
}

//! What [`crate::net`] and [`crate::bluetooth`] share: the objects a service
//! on the system D-Bus manages, kept current from its signals; the calls that
//! act on them; and what a row of a little menu and the button above it show.
//!
//! NetworkManager and BlueZ both serve `org.freedesktop.DBus.ObjectManager`:
//! one call reads everything, then signals carry every change. Nothing is
//! polled.

use std::collections::{BTreeMap, HashMap};
use std::time::Duration;
use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixStream};
use zbus::address::transport::{Transport, UnixSocket};
use zbus::{Address, Message};
use zbus::blocking::connection::Builder;
use zbus::blocking::{Connection, MessageIterator};
use zbus::zvariant::{Array, ObjectPath, OwnedObjectPath, OwnedValue, Structure, Value};

const DBUS: &str = "org.freedesktop.DBus";
const DBUS_PATH: &str = "/org/freedesktop/DBus";
const OBJECT_MANAGER: &str = "org.freedesktop.DBus.ObjectManager";
pub(crate) const PROPERTIES: &str = "org.freedesktop.DBus.Properties";

/// Connect here, not in zbus, and keep the socket to hang up with: zbus does
/// both on a thread of the `blocking` crate, which then never ends and wakes
/// twice a second (`blocking` 1.7).
pub(crate) fn builder(address: Address) -> zbus::Result<(Builder<'static>, Option<UnixStream>)> {
    let stream = match address.transport() {
        Transport::Unix(unix) => match unix.path() {
            UnixSocket::File(path) => UnixStream::connect(path)?,
            UnixSocket::Abstract(name) => UnixStream::connect_addr(&SocketAddr::from_abstract_name(name.as_encoded_bytes())?)?,
            _ => return Ok((Builder::address(address)?, None)),
        },
        _ => return Ok((Builder::address(address)?, None)),
    };
    let socket = stream.try_clone()?;
    Ok((Builder::async_io_unix_stream(stream), Some(socket)))
}

/// Ends whatever reads from this connection, also when it blocks.
pub(crate) fn hang_up(conn: &Connection, socket: &Option<UnixStream>) -> Stop {
    let conn = conn.clone();
    match socket.as_ref().and_then(|s| s.try_clone().ok()) {
        Some(socket) => Stop::new(move || drop(socket.shutdown(std::net::Shutdown::Both))),
        None => Stop::new(move || drop(conn.close())),
    }
}

/// A reader blocks until something changes, so its thread cannot see that
/// nobody listens any more. Dropping this wakes it, and it ends.
pub struct Stop(Option<Box<dyn FnOnce() + Send>>);

impl Stop {
    pub(crate) fn new(stop: impl FnOnce() + Send + 'static) -> Self {
        Self(Some(Box::new(stop)))
    }
}

impl Drop for Stop {
    fn drop(&mut self) {
        if let Some(stop) = self.0.take() {
            stop();
        }
    }
}

/// A button of the control panel.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Button {
    /// Filled with the accent.
    pub on: bool,
    /// The second line.
    pub line: String,
}

/// A row of a little menu, for a network or a device. It opens to one action,
/// `disconnect` when `connected` and else `connect`, and to `forget` when
/// `known`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Row {
    /// Names the row in an action. Never shown.
    pub id: String,
    pub name: String,
    /// The second line; empty when there is nothing to say.
    pub line: String,
    pub connected: bool,
    /// Connecting. The line is then in the quiet style.
    pub busy: bool,
    pub known: bool,
    pub join: Join,
    /// Wifi strength, 0 to 4. `None` for everything else.
    pub bars: Option<u8>,
}

/// What `connect` needs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Join {
    Now,
    /// A password typed first.
    Password,
    /// More than a password (802.1x, wep): no `connect` action.
    No,
}

#[derive(Debug, thiserror::Error)]
#[error("system d-bus: {0}")]
pub struct BusError(#[from] zbus::Error);

/// One method call, as plain data, so that which calls an action makes can be
/// tested without a bus.
#[derive(PartialEq)]
pub struct Call {
    pub(crate) service: &'static str,
    pub(crate) path: String,
    pub(crate) interface: &'static str,
    pub(crate) method: &'static str,
    pub(crate) args: Option<Structure<'static>>,
}

/// Without the arguments: one of them can be a password.
impl std::fmt::Debug for Call {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{} on {}", self.interface, self.method, self.path)
    }
}

impl Call {
    /// Set a property.
    pub(crate) fn set(service: &'static str, path: &str, interface: &'static str, name: &'static str, to: impl Into<Value<'static>>) -> Call {
        let args = Some(Structure::from((interface, name, to.into())));
        Call { service, path: path.into(), interface: PROPERTIES, method: "Set", args }
    }
}

/// An object path from a string that came from the bus as one.
pub(crate) fn object(path: &str) -> ObjectPath<'static> {
    ObjectPath::try_from(path.to_string()).expect("an object path from the bus")
}

/// Runs calls. Keep one for the life of the shell and clone it into the
/// blocking pool: BlueZ ends a discovery when the connection that asked for
/// it goes away.
#[derive(Clone, Debug)]
pub struct SystemBus(Connection);

impl SystemBus {
    pub fn connect() -> Result<Self, BusError> {
        // Pairing waits for a person at the other device.
        Ok(Self(builder(Address::system()?)?.0.method_timeout(Duration::from_secs(90)).build()?))
    }

    /// One call and its answer. A service that can be started is.
    pub(crate) fn ask<R>(&self, service: &str, path: &str, interface: &str, method: &str, args: &(impl serde::Serialize + zbus::zvariant::DynamicType)) -> Result<R, BusError>
    where
        R: serde::de::DeserializeOwned + zbus::zvariant::Type,
    {
        Ok(self.0.call_method(Some(service), path, Some(interface), method, args)?.body().deserialize()?)
    }

    /// Blocks until every call is answered; the first that fails is the last
    /// one made.
    pub fn run(&self, calls: &[Call]) -> Result<(), BusError> {
        for c in calls {
            let (service, path, interface) = (Some(c.service), c.path.as_str(), Some(c.interface));
            match &c.args {
                Some(args) => self.0.call_method(service, path, interface, c.method, args)?,
                None => self.0.call_method(service, path, interface, c.method, &())?,
            };
        }
        Ok(())
    }
}

#[cfg(test)]
impl From<Connection> for SystemBus {
    fn from(conn: Connection) -> Self {
        Self(conn)
    }
}

pub(crate) type Props = HashMap<String, OwnedValue>;
type Interfaces = HashMap<String, Props>;

/// Every object of a service: path, interface, property.
#[derive(Debug, Default)]
pub(crate) struct Objects(BTreeMap<String, Interfaces>);

impl Objects {
    pub fn get<'a, T: TryFrom<&'a Value<'static>>>(&'a self, path: &str, interface: &str, name: &str) -> Option<T> {
        let value: &Value<'static> = self.0.get(path)?.get(interface)?.get(name)?;
        T::try_from(value).ok()
    }

    /// An object path property. `/` is how both services write "none".
    pub fn link(&self, path: &str, interface: &str, name: &str) -> Option<&str> {
        self.get::<&ObjectPath>(path, interface, name).map(ObjectPath::as_str).filter(|p| *p != "/")
    }

    pub fn links(&self, path: &str, interface: &str, name: &str) -> Vec<&str> {
        let list = self.get::<&Array>(path, interface, name).map(|a| a.inner()).unwrap_or_default();
        list.iter().filter_map(|v| <&ObjectPath>::try_from(v).ok()).map(ObjectPath::as_str).collect()
    }

    pub fn props(&self, path: &str, interface: &str) -> Option<&Props> {
        self.0.get(path)?.get(interface)
    }

    /// The paths of the objects that have an interface, in order.
    pub fn with(&self, interface: &str) -> impl Iterator<Item = &str> {
        self.0.iter().filter(move |(_, i)| i.contains_key(interface)).map(|(path, _)| path.as_str())
    }

    /// Take in a signal. Signals that change no object are ignored.
    fn apply(&mut self, msg: &Message) -> Option<()> {
        let header = msg.header();
        let body = msg.body();
        match (header.interface()?.as_str(), header.member()?.as_str()) {
            (OBJECT_MANAGER, "InterfacesAdded") => {
                let (path, added): (OwnedObjectPath, Interfaces) = body.deserialize().ok()?;
                self.0.entry(path.to_string()).or_default().extend(added);
            }
            (OBJECT_MANAGER, "InterfacesRemoved") => {
                let (path, removed): (OwnedObjectPath, Vec<String>) = body.deserialize().ok()?;
                let interfaces = self.0.get_mut(path.as_str())?;
                interfaces.retain(|name, _| !removed.contains(name));
                if interfaces.is_empty() {
                    self.0.remove(path.as_str());
                }
            }
            (PROPERTIES, "PropertiesChanged") => {
                let (interface, changed, invalidated): (String, Props, Vec<String>) = body.deserialize().ok()?;
                let props = self.0.get_mut(header.path()?.as_str())?.get_mut(&interface)?;
                props.extend(changed);
                props.retain(|name, _| !invalidated.contains(name));
            }
            _ => return None,
        }
        Some(())
    }
}

/// The objects of one service, following it through restarts.
pub(crate) struct Follower {
    conn: Connection,
    socket: Option<UnixStream>,
    messages: MessageIterator,
    service: &'static str,
    /// Where its object manager is, or its one object.
    root: &'static str,
    one: bool,
    /// The unique name (`:1.42`) of the running service.
    owner: Option<String>,
    pub objects: Objects,
}

impl Follower {
    /// Ends the reader that follows, from any thread.
    pub fn stop(&self) -> Stop {
        hang_up(&self.conn, &self.socket)
    }

    pub fn connect(service: &'static str, root: &'static str) -> Result<Self, BusError> {
        // A service that does not answer must not hang the reader for good.
        // The queue holds what arrives during a call; a full one would keep
        // the reply out.
        let (builder, socket) = builder(Address::system()?)?;
        let conn = builder.method_timeout(Duration::from_secs(5)).max_queued(1024).build()?;
        Ok(Self { socket, ..Self::over(conn, service, root)? })
    }

    pub fn over(conn: Connection, service: &'static str, root: &'static str) -> Result<Self, BusError> {
        Self::follow(conn, None, service, root, false)
    }

    /// A service with one object and no object manager, whose interface has
    /// the name of the service.
    pub fn one(conn: Connection, socket: Option<UnixStream>, service: &'static str, path: &'static str) -> Result<Self, BusError> {
        Self::follow(conn, socket, service, path, true)
    }

    fn follow(conn: Connection, socket: Option<UnixStream>, service: &'static str, root: &'static str, one: bool) -> Result<Self, BusError> {
        // One stream for both rules keeps the order. Subscribe before
        // reading, so a change in between is not missed.
        let messages = MessageIterator::from(&conn);
        for rule in [
            format!("type='signal',sender='{service}'"),
            format!("type='signal',sender='{DBUS}',member='NameOwnerChanged',arg0='{service}'"),
        ] {
            conn.call_method(Some(DBUS), DBUS_PATH, Some(DBUS), "AddMatch", &(rule,))?;
        }
        let mut follower = Self { conn, socket, messages, service, root, one, owner: None, objects: Objects::default() };
        follower.load()?;
        Ok(follower)
    }

    /// Read everything. A service that does not run has no objects; it is
    /// never started from here.
    fn load(&mut self) -> Result<(), BusError> {
        self.objects.0.clear();
        let reply = self.conn.call_method(Some(DBUS), DBUS_PATH, Some(DBUS), "GetNameOwner", &(self.service,));
        self.owner = reply.ok().and_then(|r| r.body().deserialize().ok());
        if self.owner.is_none() {
            return Ok(());
        }
        if self.one {
            let props: Props = self.conn.call_method(self.owner.as_deref(), self.root, Some(PROPERTIES), "GetAll", &(self.service,))?.body().deserialize()?;
            self.objects.0 = BTreeMap::from([(self.root.into(), HashMap::from([(self.service.into(), props)]))]);
            return Ok(());
        }
        let all: HashMap<OwnedObjectPath, Interfaces> = self.call(self.root, OBJECT_MANAGER, "GetManagedObjects")?;
        self.objects.0 = all.into_iter().map(|(path, i)| (path.to_string(), i)).collect();
        Ok(())
    }

    /// Call a method without arguments on the running service.
    pub fn call<R>(&self, path: &str, interface: &str, method: &str) -> Result<R, BusError>
    where
        R: serde::de::DeserializeOwned + zbus::zvariant::Type,
    {
        let reply = self.conn.call_method(self.owner.as_deref(), path, Some(interface), method, &())?;
        Ok(reply.body().deserialize()?)
    }

    /// Wait for the next signal of the service and take it in. `None` when
    /// the bus closed the connection.
    pub fn step(&mut self) -> Option<Result<Message, BusError>> {
        loop {
            let msg = match self.messages.next()? {
                Ok(msg) => msg,
                Err(e) => return Some(Err(e.into())),
            };
            let header = msg.header();
            let sender = header.sender().map(|s| s.as_str());
            if sender == Some(DBUS) && header.member().is_some_and(|m| m == "NameOwnerChanged") {
                let name = msg.body().deserialize::<(String, String, String)>().map(|(name, ..)| name);
                if name.is_ok_and(|n| n == self.service) {
                    return Some(self.load().map(|()| msg.clone()));
                }
            } else if sender.is_some() && sender == self.owner.as_deref() && msg.message_type() == zbus::message::Type::Signal {
                self.objects.apply(&msg);
                return Some(Ok(msg.clone()));
            }
        }
    }
}

/// For tests that need a bus: one of their own, so none can reach the
/// desktop's.
#[cfg(test)]
pub(crate) mod testing {
    use std::io::{BufRead, BufReader};
    use std::process::{Child, Command, Stdio};

    pub(crate) struct Bus {
        daemon: Child,
        pub(crate) address: String,
    }

    impl Bus {
        pub(crate) fn start() -> Self {
            let args = ["--session", "--nofork", "--print-address=1"];
            let mut daemon = Command::new("dbus-daemon").args(args).stdout(Stdio::piped()).spawn().unwrap();
            let mut address = String::new();
            BufReader::new(daemon.stdout.take().unwrap()).read_line(&mut address).unwrap();
            Self { daemon, address: address.trim().into() }
        }
    }

    impl Drop for Bus {
        fn drop(&mut self) {
            let _ = self.daemon.kill();
            let _ = self.daemon.wait();
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn props(list: &[(&str, Value<'static>)]) -> Props {
        list.iter().map(|(k, v)| (k.to_string(), OwnedValue::try_from(v.try_clone().unwrap()).unwrap())).collect()
    }

    pub fn path(p: &str) -> Value<'static> {
        Value::from(object(p))
    }

    pub fn paths(list: &[&str]) -> Value<'static> {
        Value::from(list.iter().map(|p| object(p)).collect::<Vec<_>>())
    }

    impl Objects {
        /// Add an interface, or change some of its properties.
        pub fn put(&mut self, path: &str, interface: &str, list: &[(&str, Value<'static>)]) {
            self.0.entry(path.into()).or_default().entry(interface.into()).or_default().extend(props(list));
        }

        pub fn drop_object(&mut self, path: &str) {
            self.0.remove(path);
        }
    }

    pub fn signal<B: serde::Serialize + zbus::zvariant::DynamicType>(
        path: &str,
        interface: &str,
        member: &str,
        body: &B,
    ) -> Message {
        Message::signal(path, interface, member).unwrap().sender(":1.42").unwrap().build(body).unwrap()
    }

    const DEVICE: &str = "org.bluez.Device1";
    const BATTERY: &str = "org.bluez.Battery1";

    #[test]
    fn an_added_object_can_be_read_and_an_added_interface_joins_it() {
        let mut o = Objects::default();
        let added = |interface: &str, p: Props| {
            let body = (object("/a"), HashMap::from([(interface.to_string(), p)]));
            signal("/", OBJECT_MANAGER, "InterfacesAdded", &body)
        };
        o.apply(&added(DEVICE, props(&[("Connected", true.into())])));
        o.apply(&added(BATTERY, props(&[("Percentage", 70u8.into())])));
        assert_eq!(o.get::<bool>("/a", DEVICE, "Connected"), Some(true));
        assert_eq!(o.get::<u8>("/a", BATTERY, "Percentage"), Some(70));
        assert_eq!(o.get::<bool>("/a", BATTERY, "Percentage"), None);
        assert_eq!(o.with(BATTERY).collect::<Vec<_>>(), ["/a"]);
    }

    #[test]
    fn removed_interfaces_leave_and_the_last_takes_the_object() {
        let mut o = Objects::default();
        o.put("/a", DEVICE, &[]);
        o.put("/a", BATTERY, &[]);
        let removed = |i: &str| signal("/", OBJECT_MANAGER, "InterfacesRemoved", &(object("/a"), vec![i]));
        o.apply(&removed(BATTERY));
        assert_eq!((o.with(DEVICE).count(), o.with(BATTERY).count()), (1, 0));
        o.apply(&removed(DEVICE));
        assert!(o.0.is_empty());
    }

    #[test]
    fn changed_properties_merge_and_invalidated_ones_are_unknown() {
        let mut o = Objects::default();
        o.put("/a", DEVICE, &[("Connected", false.into()), ("Paired", true.into()), ("RSSI", (-40i16).into())]);
        let body = (DEVICE, props(&[("Connected", true.into())]), vec!["RSSI"]);
        o.apply(&signal("/a", PROPERTIES, "PropertiesChanged", &body));
        assert_eq!(o.get::<bool>("/a", DEVICE, "Connected"), Some(true));
        assert_eq!(o.get::<bool>("/a", DEVICE, "Paired"), Some(true));
        assert_eq!(o.get::<i16>("/a", DEVICE, "RSSI"), None);
        // An object nobody announced is not made up from a change.
        o.apply(&signal("/b", PROPERTIES, "PropertiesChanged", &body));
        assert_eq!(o.with(DEVICE).count(), 1);
    }

    #[test]
    fn links_are_read_and_the_root_means_none() {
        let mut o = Objects::default();
        o.put("/a", DEVICE, &[("Adapter", path("/hci0")), ("Player", path("/")), ("All", paths(&["/x", "/y"]))]);
        assert_eq!(o.link("/a", DEVICE, "Adapter"), Some("/hci0"));
        assert_eq!(o.link("/a", DEVICE, "Player"), None);
        assert_eq!(o.links("/a", DEVICE, "All"), ["/x", "/y"]);
        assert!(o.links("/a", DEVICE, "None").is_empty());
    }

    #[test]
    fn a_printed_call_does_not_show_its_arguments() {
        let call = Call { service: "a.b", path: "/p".into(), interface: "a.b.C", method: "M", args: Some(("secret",).into()) };
        assert_eq!(format!("{call:?}"), "a.b.C.M on /p");
    }

    /// A bus of its own, so nothing on this machine sees the made-up service.
    pub struct PrivateBus {
        daemon: std::process::Child,
        address: String,
    }

    impl PrivateBus {
        pub fn start() -> Self {
            use std::io::BufRead;
            use std::process::{Command, Stdio};
            let mut daemon = Command::new("dbus-daemon")
                .args(["--session", "--nofork", "--print-address"])
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let mut address = String::new();
            std::io::BufReader::new(daemon.stdout.take().unwrap()).read_line(&mut address).unwrap();
            Self { daemon, address: address.trim().into() }
        }

        pub fn address(&self) -> Address {
            self.address.parse().unwrap()
        }

        pub fn connect(&self) -> Connection {
            builder(self.address.parse().unwrap()).unwrap().0.method_timeout(Duration::from_secs(2)).build().unwrap()
        }

        pub fn actions(&self) -> SystemBus {
            SystemBus(self.connect())
        }
    }

    impl Drop for PrivateBus {
        fn drop(&mut self) {
            let _ = self.daemon.kill();
            let _ = self.daemon.wait();
        }
    }
}

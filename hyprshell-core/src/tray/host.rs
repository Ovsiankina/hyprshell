//! The tray's end of the session D-Bus. A program with an icon registers it
//! with whoever owns `org.kde.StatusNotifierWatcher`, and a host reads the
//! list there. Another shell may own that name: then this one is a host
//! beside it. The name is asked for and never taken, so the shell is the
//! watcher itself only when the name is free, or once its owner has left.
//!
//! Iterate a [`Host`] on a thread of its own: first the [`Orders`], then the
//! tray whenever it changed. It sleeps in between; nothing is polled.

use super::{Item, Menu, Order, Row, Tray, describe, menu, str_of};
use crate::sysbus::{PROPERTIES, Stop, builder, hang_up};
use std::collections::HashMap;
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;
use zbus::blocking::connection::Builder;
use zbus::blocking::{Connection, MessageIterator};
use zbus::names::BusName;
use zbus::zvariant::{DynamicType, ObjectPath, OwnedValue, Type, Value};
use zbus::{Address, Message};

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const WATCHER_PATH: &str = "/StatusNotifierWatcher";
const ITEM: &str = "org.kde.StatusNotifierItem";
/// Where an item is when it registered with a bus name alone.
const ITEM_PATH: &str = "/StatusNotifierItem";
const MENU: &str = "com.canonical.dbusmenu";
const DBUS: &str = "org.freedesktop.DBus";
const DBUS_PATH: &str = "/org/freedesktop/DBus";

/// The signals the host wakes for.
const RULES: [&str; 4] = [
    "type='signal',sender='org.freedesktop.DBus',interface='org.freedesktop.DBus',member='NameOwnerChanged'",
    "type='signal',interface='org.kde.StatusNotifierWatcher'",
    "type='signal',interface='org.kde.StatusNotifierItem'",
    "type='signal',interface='com.canonical.dbusmenu'",
];

/// More icons than a bar has room for.
const MAX_ITEMS: usize = 64;
// shortcut: a program that does not answer holds the host this long, and
// every icon's news with it; give each item a thread if one ever does.
const TIMEOUT: Duration = Duration::from_secs(2);
/// What programs expect for one notch of a wheel, as Qt counts it.
const NOTCH: i32 = 120;

#[derive(Debug, thiserror::Error)]
#[error("session d-bus: {0}")]
pub struct TrayError(#[from] zbus::Error);

/// What a [`Host`] hands over.
#[derive(Clone, Debug)]
pub enum Update {
    /// Once, first: the way to tell the host something.
    Ready(Orders),
    Now(Tray),
}

/// Sends an [`Order`] to the host's thread. After the host has ended an
/// order goes nowhere.
#[derive(Clone, Debug)]
pub struct Orders(mpsc::Sender<Event>);

impl Orders {
    pub fn send(&self, order: Order) {
        let _ = self.0.send(Event::Order(order));
    }
}

#[derive(Debug)]
enum Event {
    /// Anything that came in on the connection.
    Bus(Message),
    /// A program registered an item with the shell's own watcher: what it
    /// said, and who it is.
    Register(String, String),
    Order(Order),
    /// The connection is closed.
    End,
}

/// The watcher, served all along and called only while the shell owns the
/// name.
struct Watcher {
    listed: Arc<Mutex<Vec<String>>>,
    events: mpsc::Sender<Event>,
}

#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl Watcher {
    fn register_status_notifier_item(&self, service: &str, #[zbus(header)] header: zbus::message::Header<'_>) {
        let sender = header.sender().map(|s| s.to_string()).unwrap_or_default();
        let _ = self.events.send(Event::Register(service.into(), sender));
    }

    /// The shell is the host, and there already.
    fn register_status_notifier_host(&self, _service: &str) {}

    // Hosts follow the two signals; no `PropertiesChanged` is sent.
    #[zbus(property(emits_changed_signal = "false"))]
    fn registered_status_notifier_items(&self) -> Vec<String> {
        self.listed.lock().unwrap().clone()
    }

    #[zbus(property(emits_changed_signal = "const"))]
    fn is_status_notifier_host_registered(&self) -> bool {
        true
    }

    #[zbus(property(emits_changed_signal = "const"))]
    fn protocol_version(&self) -> i32 {
        0
    }
}

struct Entry {
    item: Item,
    /// False until it answered once: it is not shown before.
    read: bool,
    /// What it registered as: a name of its own, or its connection.
    service: String,
    /// The connection behind the service; its signals name that one.
    owner: String,
    path: String,
    menu: Option<String>,
    /// Its own folder of icons, for those of its menu.
    dir: String,
}

pub struct Host {
    conn: Connection,
    socket: Option<UnixStream>,
    events: mpsc::Receiver<Event>,
    /// Until handed over as the first update.
    orders: Option<Orders>,
    me: String,
    /// The connection that owns the watcher's name; empty when none does.
    watcher: String,
    /// Orders that act on a program are only logged.
    dry: bool,
    theme: String,
    entries: Vec<Entry>,
    /// The keys of `entries`, for the watcher's property.
    listed: Arc<Mutex<Vec<String>>>,
    menu: Option<Menu>,
    /// The keys of the items that said they changed, and whether the open
    /// menu did: read once, when nothing else waits.
    stale: Vec<String>,
    stale_menu: bool,
    reported: Option<Tray>,
}

/// The service and the object path of an item. `entry` is what a watcher
/// lists (`:1.44/org/ayatana/NotificationItem/steam`) or what a program
/// registered with: a bus name, or the path alone on its own connection.
fn address(entry: &str, sender: &str) -> (String, String) {
    match entry.find('/') {
        Some(0) => (sender.to_string(), entry.to_string()),
        Some(at) => (entry[..at].to_string(), entry[at..].to_string()),
        None => (entry.to_string(), ITEM_PATH.to_string()),
    }
}

impl Host {
    /// Blocking, for a few round trips on the session bus. Registers as a
    /// host: only call it while something shows the icons.
    pub fn connect() -> Result<Host, TrayError> {
        Self::at(Address::session()?, !crate::control::dry::session_allowed())
    }

    fn at(address: Address, dry: bool) -> Result<Host, TrayError> {
        let (bus, socket) = builder(address)?;
        let mut host = Self::open(bus, dry, true)?;
        host.socket = socket;
        host.register()?;
        Ok(host)
    }

    /// Dropping it ends the host, also one that blocks.
    pub fn stop(&self) -> Stop {
        hang_up(&self.conn, &self.socket)
    }

    fn open(bus: Builder<'_>, dry: bool, serve: bool) -> Result<Host, TrayError> {
        let (sender, events) = mpsc::channel();
        let listed = Arc::new(Mutex::new(Vec::new()));
        let mut bus = bus.method_timeout(TIMEOUT);
        if serve {
            // The object is there before the name, so no call can miss it.
            bus = bus.serve_at(WATCHER_PATH, Watcher { listed: listed.clone(), events: sender.clone() })?;
        }
        let conn = bus.build()?;
        Ok(Host {
            me: conn.unique_name().map(|name| name.to_string()).unwrap_or_default(),
            conn,
            socket: None,
            events,
            orders: Some(Orders(sender)),
            watcher: String::new(),
            dry,
            theme: freedesktop_icons::default_theme_gtk().unwrap_or_else(|| "hicolor".into()),
            entries: Vec::new(),
            listed,
            menu: None,
            stale: Vec::new(),
            stale_menu: false,
            reported: None,
        })
    }

    fn register(&mut self) -> Result<(), TrayError> {
        // Everything that comes in goes through one queue, with the calls to
        // the watcher and the orders: each is dealt with in its turn. Before
        // the rules and the names, so that nothing is missed.
        let messages = MessageIterator::from(&self.conn);
        let Some(Orders(sender)) = self.orders.clone() else { return Ok(()) };
        std::thread::Builder::new()
            .name("tray-bus".into())
            .spawn(move || {
                // Ends when the connection does; an order still wakes the host after that, so say it.
                for message in messages.map_while(Result::ok) {
                    if sender.send(Event::Bus(message)).is_err() {
                        return;
                    }
                }
                let _ = sender.send(Event::End);
            })
            .map_err(|e| TrayError(e.into()))?;
        for rule in RULES {
            self.call::<_, ()>(DBUS, DBUS_PATH, DBUS, "AddMatch", &(rule,))?;
        }
        // Flags 0: an owner keeps the name, and the bus hands it to the shell
        // when that owner leaves. Said to the bus itself: zbus has no empty
        // set of flags to pass, and its default one replaces an owner.
        self.call::<_, u32>(DBUS, DBUS_PATH, DBUS, "RequestName", &(WATCHER, 0u32))?;
        // 4: or not at all. Only a second shell would have it.
        if let Err(e) = self.call::<_, u32>(DBUS, DBUS_PATH, DBUS, "RequestName", &(self.host_name().as_str(), 4u32)) {
            tracing::debug!("the tray host has no name of its own: {e}");
        }
        let owner = self.owner(WATCHER).unwrap_or_default();
        self.watched_by(&owner);
        Ok(())
    }

    fn host_name(&self) -> String {
        format!("org.kde.StatusNotifierHost-{}", std::process::id())
    }

    fn watching(&self) -> bool {
        !self.me.is_empty() && self.watcher == self.me
    }

    /// The watcher's name has this owner now.
    fn watched_by(&mut self, owner: &str) {
        self.watcher = owner.to_string();
        if self.watching() {
            // Programs registered with the last watcher do so again here;
            // those the host knows stay meanwhile.
            self.signal("StatusNotifierHostRegistered", &());
        } else if !owner.is_empty() {
            let host = self.host_name();
            // By its connection: a call to the name could start a program
            // that the bus knows how to start.
            if let Err(e) = self.call::<_, ()>(owner, WATCHER_PATH, WATCHER, "RegisterStatusNotifierHost", &(host.as_str(),)) {
                tracing::debug!("the tray's watcher takes no host: {e}");
            }
            self.list();
        }
    }

    /// Add every item the watcher knows.
    fn list(&mut self) {
        let watcher = self.watcher.clone();
        match self.call::<_, OwnedValue>(&watcher, WATCHER_PATH, PROPERTIES, "Get", &(WATCHER, "RegisteredStatusNotifierItems")) {
            Ok(items) => Vec::<String>::try_from(items).unwrap_or_default().iter().for_each(|entry| self.add(entry, "")),
            Err(e) => tracing::debug!("cannot read the tray's items: {e}"),
        }
    }

    fn call<B, R>(&self, destination: &str, path: &str, interface: &str, method: &str, body: &B) -> Result<R, TrayError>
    where
        B: serde::Serialize + DynamicType,
        R: serde::de::DeserializeOwned + Type,
    {
        let reply = self.conn.call_method(Some(destination), path, Some(interface), method, body)?;
        Ok(reply.body().deserialize()?)
    }

    /// A signal of the watcher.
    fn signal<B: serde::Serialize + DynamicType>(&self, name: &str, body: &B) {
        if let Err(e) = self.conn.emit_signal(None::<&str>, WATCHER_PATH, WATCHER, name, body) {
            tracing::debug!("cannot say {name}: {e}");
        }
    }

    /// The connection that owns a name. Asking never starts a program.
    fn owner(&self, name: &str) -> Option<String> {
        self.call(DBUS, DBUS_PATH, DBUS, "GetNameOwner", &(name,)).ok()
    }

    fn entry(&self, key: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.item.key == key)
    }

    fn add(&mut self, entry: &str, sender: &str) {
        let (service, path) = address(entry, sender);
        let key = format!("{service}{path}");
        let valid = BusName::try_from(service.as_str()).is_ok() && ObjectPath::try_from(path.as_str()).is_ok();
        // A program registers again with every new watcher.
        if !valid || self.entries.len() >= MAX_ITEMS || self.entry(&key).is_some() {
            return;
        }
        let owner = match service.starts_with(':') {
            true => service.clone(),
            false => match self.owner(&service) {
                Some(owner) => owner,
                None => return,
            },
        };
        let item = Item { key: key.clone(), ..Item::default() };
        self.entries.push(Entry { item, read: false, service, owner, path, menu: None, dir: String::new() });
        self.listed.lock().unwrap().push(key.clone());
        self.fetch(&key);
        if self.watching() {
            self.signal("StatusNotifierItemRegistered", &(key.as_str(),));
        }
    }

    fn remove(&mut self, gone: impl Fn(&Entry) -> bool) {
        let (gone, stay): (Vec<Entry>, Vec<Entry>) = std::mem::take(&mut self.entries).into_iter().partition(|entry| gone(entry));
        self.entries = stay;
        for Entry { item: Item { key, .. }, .. } in gone {
            self.listed.lock().unwrap().retain(|k| *k != key);
            if self.menu.as_ref().is_some_and(|menu| menu.item == key) {
                self.menu = None;
            }
            if self.watching() {
                self.signal("StatusNotifierItemUnregistered", &(key.as_str(),));
            }
        }
    }

    /// Read an item whole. Its signals say what changed, not to what.
    fn fetch(&mut self, key: &str) {
        let Some(at) = self.entries.iter().position(|e| e.item.key == key) else { return };
        let entry = &self.entries[at];
        match self.call::<_, HashMap<String, OwnedValue>>(&entry.owner, &entry.path, PROPERTIES, "GetAll", &(ITEM,)) {
            Ok(props) => {
                let (item, menu) = Item::read(key, &props, &self.theme);
                let dir = str_of(props.get("IconThemePath").map(|v| &**v)).to_string();
                if menu.is_none() && self.menu.as_ref().is_some_and(|open| open.item == key) {
                    self.menu = None;
                }
                let entry = &mut self.entries[at];
                (entry.item, entry.menu, entry.dir, entry.read) = (item, menu, dir, true);
            }
            // Its next signal reads it again.
            Err(e) => tracing::debug!("cannot read the tray item {key}: {e}"),
        }
    }

    fn hear(&mut self, message: &Message) {
        let header = message.header();
        if header.message_type() != zbus::message::Type::Signal {
            return;
        }
        let (Some(interface), Some(member)) = (header.interface(), header.member()) else { return };
        let sender = header.sender().map(|s| s.as_str()).unwrap_or_default();
        let path = header.path().map(|p| p.as_str()).unwrap_or_default();
        let body = message.body();
        let from_watcher = !self.watching() && sender == self.watcher;
        match (interface.as_str(), member.as_str()) {
            (DBUS, "NameOwnerChanged") if sender == DBUS => {
                let Ok((name, _, new)) = body.deserialize::<(String, String, String)>() else { return };
                if name == WATCHER {
                    self.watched_by(&new);
                } else if new.is_empty() {
                    // Its connection closed, or it gave up the name it registered as.
                    self.remove(|e| e.service == name || e.owner == name);
                } else {
                    self.entries.iter_mut().filter(|e| e.service == name).for_each(|e| e.owner = new.clone());
                }
            }
            (WATCHER, "StatusNotifierItemRegistered") if from_watcher => {
                if let Ok((entry,)) = body.deserialize::<(String,)>() {
                    self.add(&entry, "");
                }
            }
            (WATCHER, "StatusNotifierItemUnregistered") if from_watcher => {
                if let Ok((entry,)) = body.deserialize::<(String,)>() {
                    let (service, path) = address(&entry, "");
                    self.remove(|e| e.service == service && e.path == path);
                }
            }
            (ITEM, _) => {
                let known = self.entries.iter().find(|e| e.owner == sender && e.path == path);
                if let Some(key) = known.map(|e| e.item.key.clone()).filter(|key| !self.stale.contains(key)) {
                    self.stale.push(key);
                }
            }
            (MENU, "LayoutUpdated" | "ItemsPropertiesUpdated") => {
                let open = self.menu.as_ref().and_then(|menu| self.entry(&menu.item));
                self.stale_menu |= open.is_some_and(|e| e.owner == sender && e.menu.as_deref() == Some(path));
            }
            _ => {}
        }
    }

    /// Open the menu of an item. `ask` first tells the program that it is
    /// about to show: some fill it only then.
    fn show(&mut self, key: &str, ask: bool) {
        let Some((owner, path)) = self.entry(key).and_then(|e| Some((&e.owner, e.menu.as_ref()?))) else { return };
        if ask {
            // Whether it changed does not matter: it is read next.
            let _ = self.call::<_, bool>(owner, path, MENU, "AboutToShow", &(0,));
        }
        self.menu = Some(Menu { item: key.into(), ..Menu::default() });
        self.load();
    }

    /// Read the rows of the open menu, all levels at once.
    fn load(&mut self) {
        type Layout = (u32, (i32, HashMap<String, OwnedValue>, Vec<OwnedValue>));
        let open = self.menu.as_ref().and_then(|menu| self.entry(&menu.item));
        let Some((entry, path)) = open.and_then(|e| Some((e, e.menu.as_ref()?))) else {
            self.menu = None;
            return;
        };
        match self.call::<_, Layout>(&entry.owner, path, MENU, "GetLayout", &(0, -1, Vec::<&str>::new())) {
            Ok((_, (_, _, children))) => {
                let rows = menu::rows(children.iter().map(|child| &**child), &entry.dir, &self.theme);
                self.menu.as_mut().expect("it is open").renew(rows);
            }
            Err(e) => {
                tracing::debug!("cannot read the menu of {}: {e}", entry.item.id);
                self.menu = None;
            }
        }
    }

    /// Call a method of an item. False when the item has no such method.
    fn tell<B: serde::Serialize + DynamicType>(&self, key: &str, method: &str, body: &B) -> bool {
        let Some(entry) = self.entry(key) else { return true };
        if self.dry {
            tracing::info!("dry run: would call {method} on the tray item {}", entry.item.id);
            return true;
        }
        match self.call::<_, ()>(&entry.owner, &entry.path, ITEM, method, body) {
            Ok(()) => true,
            Err(e) => {
                tracing::debug!("{method} on the tray item {}: {e}", entry.item.id);
                !matches!(e, TrayError(zbus::Error::MethodError(..)))
            }
        }
    }

    fn obey(&mut self, order: Order) {
        match order {
            Order::Activate { key, x, y } => {
                // An item of libappindicator has no `Activate`: its menu is all it is.
                if !self.tell(&key, "Activate", &(x, y)) {
                    self.show(&key, true);
                }
            }
            Order::Secondary { key, x, y } => drop(self.tell(&key, "SecondaryActivate", &(x, y))),
            Order::Context { key, x, y } => match self.entry(&key).is_some_and(|e| e.menu.is_some()) {
                true => self.show(&key, true),
                false => drop(self.tell(&key, "ContextMenu", &(x, y))),
            },
            Order::Scroll { key, delta, horizontal } => {
                let way = if horizontal { "horizontal" } else { "vertical" };
                // Qt counts a turn away from the hand as positive.
                self.tell(&key, "Scroll", &(delta.saturating_mul(-NOTCH), way));
            }
            Order::Under(row) => self.under(row),
            Order::Back => drop(self.menu.as_mut().and_then(|menu| menu.path.pop())),
            Order::Click(row) => self.click(row),
            Order::Close => self.menu = None,
        }
    }

    /// The open menu's row with this id, if a hand can pick it: whether it
    /// has a submenu, and the rows it lies under.
    fn pick(&self, row: i32) -> Option<(bool, Vec<i32>)> {
        let (found, path) = self.menu.as_ref()?.find(row)?;
        found.enabled.then(|| (!found.rows.is_empty(), path))
    }

    fn under(&mut self, row: i32) {
        let Some((true, mut path)) = self.pick(row) else { return };
        path.push(row);
        let Some(menu) = &mut self.menu else { return };
        menu.path = path;
        let key = menu.item.clone();
        let Some((owner, at)) = self.entry(&key).and_then(|e| Some((&e.owner, e.menu.as_ref()?))) else { return };
        if self.call::<_, bool>(owner, at, MENU, "AboutToShow", &(row,)).unwrap_or(false) {
            self.load();
        }
    }

    fn click(&mut self, row: i32) {
        let Some((submenu, _)) = self.pick(row) else { return };
        if submenu {
            return self.under(row);
        }
        let open = self.menu.take().and_then(|menu| self.entry(&menu.item));
        let Some((entry, path)) = open.and_then(|e| Some((e, e.menu.as_ref()?))) else { return };
        if self.dry {
            tracing::info!("dry run: would pick row {row} of the menu of the tray item {}", entry.item.id);
        } else if let Err(e) = self.call::<_, ()>(&entry.owner, path, MENU, "Event", &(row, "clicked", Value::I32(0), 0u32)) {
            tracing::debug!("the menu of {} takes no click: {e}", entry.item.id);
        }
    }

    fn tray(&self) -> Tray {
        Tray { items: self.entries.iter().filter(|e| e.read).map(|e| e.item.clone()).collect(), menu: self.menu.clone() }
    }
}

impl Iterator for Host {
    type Item = Result<Update, TrayError>;

    /// Ends when the bus closes the connection.
    fn next(&mut self) -> Option<Self::Item> {
        if let Some(orders) = self.orders.take() {
            return Some(Ok(Update::Ready(orders)));
        }
        loop {
            let event = match self.events.try_recv() {
                Ok(event) => event,
                Err(mpsc::TryRecvError::Disconnected) => return None,
                Err(mpsc::TryRecvError::Empty) => {
                    // A program says several things at once about one icon.
                    std::mem::take(&mut self.stale).iter().for_each(|key| self.fetch(key));
                    if std::mem::take(&mut self.stale_menu) {
                        self.load();
                    }
                    let now = self.tray();
                    if self.reported.as_ref() != Some(&now) {
                        self.reported = Some(now.clone());
                        return Some(Ok(Update::Now(now)));
                    }
                    self.events.recv().ok()?
                }
            };
            match event {
                Event::Bus(message) => self.hear(&message),
                Event::Register(entry, sender) => self.add(&entry, &sender),
                Event::Order(order) => self.obey(order),
                Event::End => return None,
            }
        }
    }
}

impl Drop for Host {
    /// The thread that reads the connection ends with it.
    fn drop(&mut self) {
        drop(self.stop());
    }
}

/// What a tray would show now, with every menu, as text. It only reads: no
/// name is asked for, no host registered, and no item told anything.
pub fn snapshot() -> Result<String, TrayError> {
    look(builder(Address::session()?)?.0)
}

fn look(bus: Builder<'_>) -> Result<String, TrayError> {
    let mut host = Host::open(bus, true, false)?;
    let Some(watcher) = host.owner(WATCHER) else {
        return Ok("no tray: nothing owns org.kde.StatusNotifierWatcher\n".into());
    };
    host.watcher = watcher;
    host.list();
    let keys: Vec<String> = host.entries.iter().filter(|e| e.read).map(|e| e.item.key.clone()).collect();
    let items: Vec<(Item, Vec<Row>)> = keys
        .iter()
        .filter_map(|key| {
            host.show(key, false);
            Some((host.entry(key)?.item.clone(), host.menu.take().map(|menu| menu.rows).unwrap_or_default()))
        })
        .collect();
    Ok(describe(&items))
}

#[cfg(test)]
mod tests {
    use super::super::menu::tests::{node, picture, plain};
    use super::super::{Button, Icon, Pixels, Status, Tooltip};
    use super::*;
    use crate::sysbus::testing::Bus;
    use std::sync::atomic::{AtomicBool, Ordering};
    use zbus::zvariant::OwnedObjectPath;

    #[test]
    fn an_item_is_named_by_its_service_and_its_path() {
        let split = |entry, sender| {
            let (service, path) = address(entry, sender);
            format!("{service} {path}")
        };
        // What Quickshell's watcher lists for an item of libappindicator.
        assert_eq!(split(":1.44/org/ayatana/NotificationItem/steam", ""), ":1.44 /org/ayatana/NotificationItem/steam");
        assert_eq!(split("org.kde.StatusNotifierItem-812-1", ":1.9"), "org.kde.StatusNotifierItem-812-1 /StatusNotifierItem");
        assert_eq!(split("/org/ayatana/NotificationItem/steam", ":1.44"), ":1.44 /org/ayatana/NotificationItem/steam");
        assert_eq!(split(":1.9", ""), ":1.9 /StatusNotifierItem");
    }

    const NAME: &str = "org.kde.StatusNotifierItem-1-1";
    const BARE: &str = "/org/ayatana/NotificationItem/bare";
    const BARE_MENU: &str = "/org/ayatana/NotificationItem/bare/Menu";
    type Pixmap = (i32, i32, Vec<u8>);

    /// A program with an icon as pixels, a tooltip and a menu three levels
    /// deep. It says what it was asked to do.
    #[derive(Clone)]
    struct StandIn {
        calls: mpsc::Sender<String>,
        attention: Arc<AtomicBool>,
        /// The menu has one more row.
        grown: Arc<AtomicBool>,
    }

    #[zbus::interface(name = "org.kde.StatusNotifierItem")]
    impl StandIn {
        #[zbus(property)]
        fn id(&self) -> String {
            "stand-in".into()
        }

        #[zbus(property)]
        fn title(&self) -> String {
            "Stand In".into()
        }

        #[zbus(property)]
        fn status(&self) -> String {
            if self.attention.load(Ordering::Relaxed) { "NeedsAttention" } else { "Active" }.into()
        }

        #[zbus(property)]
        fn icon_pixmap(&self) -> Vec<Pixmap> {
            vec![(2, 1, vec![255, 10, 20, 30, 0, 40, 50, 60])]
        }

        #[zbus(property)]
        fn tool_tip(&self) -> (String, Vec<Pixmap>, String, String) {
            (String::new(), vec![], "Stand In".into(), "<b>2</b> things".into())
        }

        #[zbus(property)]
        fn menu(&self) -> OwnedObjectPath {
            ObjectPath::try_from("/MenuBar").unwrap().into()
        }

        #[zbus(property)]
        fn item_is_menu(&self) -> bool {
            false
        }

        fn activate(&self, x: i32, y: i32) {
            let _ = self.calls.send(format!("activate {x} {y}"));
        }

        fn secondary_activate(&self, x: i32, y: i32) {
            let _ = self.calls.send(format!("secondary {x} {y}"));
        }

        fn scroll(&self, delta: i32, orientation: &str) {
            let _ = self.calls.send(format!("scroll {delta} {orientation}"));
        }
    }

    struct StandInMenu(StandIn);

    #[zbus::interface(name = "com.canonical.dbusmenu")]
    impl StandInMenu {
        fn get_layout(&self, _parent: i32, _depth: i32, _names: Vec<String>) -> (u32, (i32, HashMap<String, Value<'static>>, Vec<Value<'static>>)) {
            let mut children = vec![
                node(1, [("label", Value::from("_Show")), ("icon-data", Value::from(picture()))], vec![]),
                node(2, [("label", Value::from("Muted")), ("toggle-type", Value::from("checkmark")), ("toggle-state", Value::from(1))], vec![]),
                node(3, [("label", Value::from("hidden")), ("visible", Value::from(false))], vec![]),
                node(4, [("type", Value::from("separator"))], vec![]),
                node(
                    6,
                    [("label", Value::from("More")), ("children-display", Value::from("submenu"))],
                    vec![node(7, [("label", Value::from("Deeper"))], vec![plain(8, "Deepest")]), plain(9, "Beside")],
                ),
            ];
            if self.0.grown.load(Ordering::Relaxed) {
                children.push(plain(10, "New"));
            }
            (1, (0, HashMap::new(), children))
        }

        fn about_to_show(&self, id: i32) -> bool {
            let _ = self.0.calls.send(format!("about to show {id}"));
            false
        }

        fn event(&self, id: i32, event_id: &str, _data: Value<'_>, _timestamp: u32) {
            let _ = self.0.calls.send(format!("event {id} {event_id}"));
        }
    }

    /// As libappindicator makes them: at a path of its own, an icon by name
    /// in a folder of its own, a menu, and no method to activate it.
    struct Bare {
        dir: String,
    }

    #[zbus::interface(name = "org.kde.StatusNotifierItem")]
    impl Bare {
        #[zbus(property)]
        fn id(&self) -> String {
            "bare".into()
        }

        #[zbus(property)]
        fn icon_name(&self) -> String {
            "bare-tray".into()
        }

        #[zbus(property)]
        fn icon_theme_path(&self) -> String {
            self.dir.clone()
        }

        #[zbus(property)]
        fn menu(&self) -> OwnedObjectPath {
            ObjectPath::try_from(BARE_MENU).unwrap().into()
        }
    }

    /// The folder of the bare item's icon.
    fn icons() -> std::path::PathBuf {
        // One folder for every run: the same file each time.
        let dir = std::env::temp_dir().join("hyprshell-tray-stand-in");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("bare-tray.png"), picture()).unwrap();
        dir
    }

    /// Both stand-ins on one connection, not yet registered.
    fn stand_in(address: &str) -> (Connection, mpsc::Receiver<String>, StandIn) {
        let (calls, heard) = mpsc::channel();
        let item = StandIn { calls, attention: Arc::default(), grown: Arc::default() };
        let serve = Builder::address(address).unwrap();
        let serve = serve.serve_at(ITEM_PATH, item.clone()).unwrap().serve_at("/MenuBar", StandInMenu(item.clone())).unwrap();
        let bare = Bare { dir: icons().to_str().unwrap().into() };
        let serve = serve.serve_at(BARE, bare).unwrap().serve_at(BARE_MENU, StandInMenu(item.clone())).unwrap();
        let conn = serve.name(NAME).unwrap().build().unwrap();
        (conn, heard, item)
    }

    /// As a program does when it starts, and again when a new watcher comes.
    fn register(conn: &Connection) {
        for item in [NAME, BARE] {
            conn.call_method(Some(WATCHER), WATCHER_PATH, Some(WATCHER), "RegisterStatusNotifierItem", &(item,)).unwrap();
        }
    }

    fn keys(conn: &Connection) -> (String, String) {
        (format!("{NAME}{ITEM_PATH}"), format!("{}{BARE}", conn.unique_name().unwrap()))
    }

    /// A host on its thread, as the shell runs it.
    struct Running {
        updates: mpsc::Receiver<Update>,
        orders: Orders,
        /// The connection's own name on the bus.
        name: String,
        stop: Stop,
    }

    fn host(bus: &Bus, dry: bool) -> Running {
        host_at(&bus.address, dry)
    }

    fn host_at(address: &str, dry: bool) -> Running {
        let host = Host::at(address.parse().unwrap(), dry).unwrap();
        let (name, stop) = (host.me.clone(), host.stop());
        let (sender, updates) = mpsc::channel();
        std::thread::spawn(move || host.map_while(Result::ok).try_for_each(|update| sender.send(update)));
        let Ok(Update::Ready(orders)) = updates.recv_timeout(WAIT) else { panic!("no orders") };
        Running { updates, orders, name, stop }
    }

    const WAIT: Duration = Duration::from_secs(5);

    impl Running {
        /// The first tray for which this holds.
        fn until(&self, holds: impl Fn(&Tray) -> bool) -> Tray {
            loop {
                match self.updates.recv_timeout(WAIT) {
                    Ok(Update::Now(tray)) if holds(&tray) => return tray,
                    Ok(_) => {}
                    Err(e) => panic!("the tray never got there: {e}"),
                }
            }
        }
    }

    fn labels(rows: &[Row]) -> Vec<&str> {
        rows.iter().map(|r| if r.separator { "-" } else { r.label.as_str() }).collect()
    }

    fn owner(conn: &Connection, name: &str) -> Option<String> {
        let reply = conn.call_method(Some(DBUS), DBUS_PATH, Some(DBUS), "GetNameOwner", &(name,)).ok()?;
        reply.body().deserialize().ok()
    }

    fn listed(conn: &Connection) -> Vec<String> {
        let reply = conn.call_method(Some(WATCHER), WATCHER_PATH, Some(PROPERTIES), "Get", &(WATCHER, "RegisteredStatusNotifierItems"));
        Vec::try_from(reply.unwrap().body().deserialize::<OwnedValue>().unwrap()).unwrap()
    }

    #[test]
    #[ignore = "starts dbus-daemon, on a bus of its own"]
    fn a_stand_in_is_hosted_read_and_obeyed() {
        let bus = Bus::start();
        let host = host(&bus, false);
        assert_eq!(host.until(|_| true), Tray::default());
        let (conn, heard, item) = stand_in(&bus.address);
        let said = || heard.recv_timeout(WAIT).unwrap();
        register(&conn);
        let (key, bare_key) = keys(&conn);

        let tray = host.until(|tray| tray.items.len() == 2);
        let first = &tray.items[0];
        assert_eq!((first.key.as_str(), first.id.as_str(), first.title.as_str(), first.status), (key.as_str(), "stand-in", "Stand In", Status::Active));
        assert_eq!(first.icon, Some(Icon::from(Pixels { width: 2, height: 1, rgba: vec![10, 20, 30, 255, 40, 50, 60, 0] })));
        assert_eq!(first.tooltip, Tooltip { title: "Stand In".into(), text: "2 things".into() });
        assert_eq!((first.has_menu, first.menu_only, first.attention.is_some(), first.overlay.is_some()), (true, false, false, false));
        let bare = tray.items[1].clone();
        assert_eq!((bare.key.as_str(), bare.id.as_str(), bare.has_menu), (bare_key.as_str(), "bare", true));
        assert_eq!(bare.icon, Some(Icon::File(icons().join("bare-tray.png"))));
        assert_eq!(listed(&conn), [key.clone(), bare_key.clone()], "the shell is the watcher here");

        host.orders.send(first.press(Button::Left, 3, 4));
        assert_eq!(said(), "activate 3 4");
        host.orders.send(first.press(Button::Middle, 5, 6));
        assert_eq!(said(), "secondary 5 6");
        host.orders.send(Order::Scroll { key: key.clone(), delta: 1, horizontal: false });
        assert_eq!(said(), "scroll -120 vertical");
        host.orders.send(Order::Scroll { key: key.clone(), delta: -2, horizontal: true });
        assert_eq!(said(), "scroll 240 horizontal");

        // The menu: three levels, the hidden row and the separator at the end left out.
        host.orders.send(first.press(Button::Right, 0, 0));
        let menu = host.until(|tray| tray.menu.is_some()).menu.unwrap();
        assert_eq!(said(), "about to show 0");
        assert_eq!((menu.item.as_str(), labels(&menu.rows)), (key.as_str(), vec!["Show", "Muted", "-", "More"]));
        assert!(matches!(menu.rows[0].icon, Some(Icon::Pixels(_))));
        assert_eq!(menu.rows[1].toggle.map(|t| (t.radio, t.on)), Some((false, Some(true))));
        assert_eq!(labels(&menu.rows[3].rows[0].rows), ["Deepest"]);

        host.orders.send(Order::Under(6));
        assert_eq!(labels(host.until(|tray| tray.menu.as_ref().is_some_and(|m| m.path == [6])).menu.unwrap().shown()), ["Deeper", "Beside"]);
        assert_eq!(said(), "about to show 6");
        // A click on a row with a submenu opens it.
        host.orders.send(Order::Click(7));
        assert_eq!(labels(host.until(|tray| tray.menu.as_ref().is_some_and(|m| m.path == [6, 7])).menu.unwrap().shown()), ["Deepest"]);
        assert_eq!(said(), "about to show 7");
        host.orders.send(Order::Back);
        host.until(|tray| tray.menu.as_ref().is_some_and(|m| m.path == [6]));

        // The program changes its menu while it is open.
        item.grown.store(true, Ordering::Relaxed);
        conn.emit_signal(None::<&str>, "/MenuBar", MENU, "LayoutUpdated", &(2u32, 0)).unwrap();
        let menu = host.until(|tray| tray.menu.as_ref().is_some_and(|m| m.rows.len() == 5)).menu.unwrap();
        assert_eq!((labels(&menu.rows), &menu.path[..]), (vec!["Show", "Muted", "-", "More", "New"], &[6][..]));

        host.orders.send(Order::Click(9));
        assert_eq!(said(), "event 9 clicked");
        host.until(|tray| tray.menu.is_none());

        // The bare one cannot be activated: its menu opens.
        host.orders.send(bare.press(Button::Left, 0, 0));
        let menu = host.until(|tray| tray.menu.is_some()).menu.unwrap();
        assert_eq!((menu.item.as_str(), said().as_str()), (bare_key.as_str(), "about to show 0"));
        host.orders.send(Order::Close);
        host.until(|tray| tray.menu.is_none());

        item.attention.store(true, Ordering::Relaxed);
        conn.emit_signal(None::<&str>, ITEM_PATH, ITEM, "NewStatus", &("NeedsAttention",)).unwrap();
        host.until(|tray| tray.items[0].status == Status::NeedsAttention);

        // It gives up its name: that icon goes, the other stays until the program does.
        conn.release_name(NAME).unwrap();
        assert_eq!(host.until(|tray| tray.items.len() == 1).items[0].key, bare_key);
        assert_eq!(listed(&conn), [bare_key]);
        drop(conn);
        host.until(|tray| tray.items.is_empty());
    }

    #[test]
    #[ignore = "starts dbus-daemon, on a bus of its own"]
    fn the_watchers_name_is_asked_for_and_never_taken() {
        let bus = Bus::start();
        let first = host(&bus, false);
        let (conn, _heard, _item) = stand_in(&bus.address);
        register(&conn);
        first.until(|tray| tray.items.len() == 2);

        // A second shell: the first keeps the name, the second reads its list.
        let second = host(&bus, false);
        assert_eq!(second.until(|tray| tray.items.len() == 2).items[0].id, "stand-in");
        assert_eq!(owner(&conn, WATCHER).as_deref(), Some(first.name.as_str()));

        // The first leaves: the bus hands the name on, and the icons stay.
        drop(first.stop);
        let inherited = (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(10));
            owner(&conn, WATCHER).as_deref() == Some(second.name.as_str())
        });
        assert!(inherited);
        // The program registers again, as they do: nothing is there twice.
        register(&conn);
        let (key, bare_key) = keys(&conn);
        assert_eq!(listed(&conn), [key, bare_key.clone()]);
        conn.release_name(NAME).unwrap();
        assert_eq!(second.until(|tray| tray.items.len() == 1).items[0].key, bare_key);
    }

    #[test]
    #[ignore = "starts dbus-daemon, on a bus of its own"]
    fn a_dry_run_reads_and_tells_no_program_anything() {
        let bus = Bus::start();
        let host = host(&bus, true);
        let (conn, heard, _item) = stand_in(&bus.address);
        register(&conn);
        let item = host.until(|tray| tray.items.len() == 2).items[0].clone();
        host.orders.send(item.press(Button::Left, 1, 1));
        host.orders.send(item.press(Button::Middle, 1, 1));
        host.orders.send(Order::Scroll { key: item.key.clone(), delta: 1, horizontal: false });
        host.orders.send(item.press(Button::Right, 1, 1));
        host.until(|tray| tray.menu.is_some());
        host.orders.send(Order::Click(1));
        host.until(|tray| tray.menu.is_none());
        assert_eq!(heard.try_iter().collect::<Vec<_>>(), ["about to show 0"]);
    }

    #[test]
    #[ignore = "starts dbus-daemon, on a bus of its own"]
    fn the_snapshot_is_the_items_and_their_menus_as_text() {
        let bus = Bus::start();
        let text = || look(Builder::address(bus.address.as_str()).unwrap()).unwrap();
        assert_eq!(text(), "no tray: nothing owns org.kde.StatusNotifierWatcher\n");
        let host = host(&bus, false);
        let (conn, heard, _item) = stand_in(&bus.address);
        register(&conn);
        host.until(|tray| tray.items.len() == 2);
        let menu = "  Show (icon)\n  [x] Muted\n  ---\n  More\n    Deeper\n      Deepest\n    Beside\n";
        let expected = format!(
            "2 items\nstand-in \"Stand In\" active, icon 2x1 pixels, says \"2 things\", a menu\n{menu}bare \"bare\" active, icon {}, a menu\n{menu}",
            icons().join("bare-tray.png").display()
        );
        assert_eq!(text(), expected);
        // It told the program nothing, and left no host behind.
        assert_eq!(heard.try_iter().count(), 0);
        let queued: Vec<String> =
            conn.call_method(Some(DBUS), DBUS_PATH, Some(DBUS), "ListQueuedOwners", &(WATCHER,)).unwrap().body().deserialize().unwrap();
        assert_eq!(queued, [host.name.clone()]);
    }

    /// Not a test: a host that acts for real, for a real program on the
    /// bench's own bus. `HYPRSHELL_TEST_BUS=<address> HYPRSHELL_TEST_ITEM=<id>`
    /// presses that item, prints it and its menu, turns the wheel one notch
    /// and picks the row labelled `HYPRSHELL_TEST_PICK`.
    #[test]
    #[ignore = "acts on the tray item named in HYPRSHELL_TEST_ITEM, on the bus named in HYPRSHELL_TEST_BUS"]
    fn a_host_for_the_bench() {
        let (Ok(address), Ok(id)) = (std::env::var("HYPRSHELL_TEST_BUS"), std::env::var("HYPRSHELL_TEST_ITEM")) else { return };
        let host = host_at(&address, false);
        let item = host.until(|tray| tray.items.iter().any(|i| i.id == id)).items.into_iter().find(|i| i.id == id).unwrap();
        println!("{item:?}");
        host.orders.send(item.press(Button::Left, 0, 0));
        let menu = host.until(|tray| tray.menu.is_some()).menu.unwrap();
        let mut text = String::new();
        menu::describe(&menu.rows, 0, &mut text);
        println!("{text}");
        host.orders.send(Order::Scroll { key: item.key.clone(), delta: 1, horizontal: false });
        fn all(rows: &[Row]) -> Vec<&Row> {
            rows.iter().flat_map(|row| [vec![row], all(&row.rows)].concat()).collect()
        }
        if let Some(row) = std::env::var("HYPRSHELL_TEST_PICK").ok().and_then(|pick| all(&menu.rows).into_iter().find(|r| r.label == pick)) {
            host.orders.send(Order::Click(row.id));
            host.until(|tray| tray.menu.is_none());
        }
        std::thread::sleep(Duration::from_millis(500));
    }

    /// Not a test: the stand-in for a shell on the bench.
    /// `HYPRSHELL_TEST_BUS=<address> cargo test -p hyprshell-core a_stand_in_for_the_bench -- --ignored`
    /// keeps it for `HYPRSHELL_TEST_SECONDS` (60), registering with whatever watcher comes.
    /// With `HYPRSHELL_TEST_WATCH` it brings a host of its own, as the watcher.
    #[test]
    #[ignore = "serves a tray item on the bus named in HYPRSHELL_TEST_BUS"]
    fn a_stand_in_for_the_bench() {
        let Ok(address) = std::env::var("HYPRSHELL_TEST_BUS") else { return };
        let seconds = std::env::var("HYPRSHELL_TEST_SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(60);
        let _host = std::env::var_os("HYPRSHELL_TEST_WATCH").map(|_| host_at(&address, false));
        let (conn, heard, _item) = stand_in(&address);
        let mut watcher = None;
        for _ in 0..seconds * 5 {
            let now = owner(&conn, WATCHER);
            if now.is_some() && now != watcher {
                register(&conn);
            }
            watcher = now;
            heard.try_iter().for_each(|call| println!("stand-in: {call}"));
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

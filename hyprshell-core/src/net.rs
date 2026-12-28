//! Internet for the control panel's button and its little menu:
//! NetworkManager on the system D-Bus. [`Net`] is plain data; [`NetReader`]
//! is the thin blocking layer.
//!
//! How to wire it:
//!
//! - Iterate a [`NetReader`] on its own plain thread, like `MediaReader`: the
//!   first item is the state at connect, then one per change. A [`Net`]
//!   crosses into the loop; keep the last one. When the reader fails, send
//!   `Net::default()` and connect again.
//! - Draw the button from [`Net::button`] and the little menu from
//!   [`Net::rows`]. NetworkManager says itself when it is connecting, so
//!   there is nothing to remember here.
//! - On an action, ask [`Net::calls`] for its calls and hand them to
//!   [`SystemBus::run`](crate::sysbus::SystemBus::run) on the blocking pool.
//!   An empty list means there is nothing to do. NetworkManager answers a
//!   connect at once; how it ends arrives through the reader.
//!   - A click on the button: [`Net::toggle`], wifi on or off.
//!   - The little menu opens, or `scan` is pressed: `Scan`. NetworkManager
//!     refuses a second scan within a few seconds: log it, show nothing. A
//!     scan ends by itself; nothing has to be stopped when the menu closes.
//!   - `connect` on a row whose `join` is `Password`: ask for it, then
//!     `ConnectWith`. On a row whose `join` is `No`: offer no `connect`.

use crate::sysbus::{BusError, Button, Call, Follower, Join, Objects, Row, Stop, object};
use std::collections::{BTreeMap, HashMap};
use zbus::zvariant::{Array, OwnedValue, Structure, Value};

const SERVICE: &str = "org.freedesktop.NetworkManager";
const ROOT: &str = "/org/freedesktop/NetworkManager";
const DEVICE: &str = "org.freedesktop.NetworkManager.Device";
const WIRED: &str = "org.freedesktop.NetworkManager.Device.Wired";
const WIRELESS: &str = "org.freedesktop.NetworkManager.Device.Wireless";
const ACCESS_POINT: &str = "org.freedesktop.NetworkManager.AccessPoint";
const ACTIVE: &str = "org.freedesktop.NetworkManager.Connection.Active";
const SETTINGS: &str = "org.freedesktop.NetworkManager.Settings.Connection";

/// The default means NetworkManager does not run.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Net {
    /// `None` without a wifi adapter.
    pub wifi: Option<Wifi>,
    /// Network cards with a cable in them.
    pub wired: Vec<Wired>,
    /// What wifi sees, in the order the little menu shows it: connected,
    /// known, found, each strongest first.
    pub networks: Vec<Network>,
    /// Connected through something, also when it is neither of the above.
    pub online: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Wifi {
    path: String,
    pub on: bool,
    /// The name of the network it is connected to.
    pub connected: Option<String>,
    /// The way out goes through wifi, not through a cable.
    pub primary: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Link {
    Idle,
    Connecting,
    Connected,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Wired {
    path: String,
    /// `eno1`.
    pub interface: String,
    pub link: Link,
    /// Mb/s, when the card says.
    pub speed: Option<u32>,
}

/// Every access point of one name, shown as one.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Network {
    pub name: String,
    /// Strength of the strongest access point, 0 to 4.
    pub bars: u8,
    pub link: Link,
    pub security: Security,
    access_point: String,
    /// The saved connections with this name, the one to use first. Not empty
    /// means the network is known.
    profiles: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Security {
    Open,
    /// wpa2.
    Psk,
    /// wpa3 alone.
    Sae,
    /// 802.1x or wep: needs more than a password.
    Other,
}

#[derive(Clone, PartialEq, Eq)]
pub enum Action {
    Wifi(bool),
    Scan,
    /// Takes a row's id, as do the three below.
    Connect(String),
    ConnectWith { id: String, password: String },
    Disconnect(String),
    /// Deletes the saved connections with this name, and their passwords.
    Forget(String),
}

/// Without the password.
impl std::fmt::Debug for Action {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Action::Wifi(on) => write!(f, "Wifi({on})"),
            Action::Scan => write!(f, "Scan"),
            Action::Connect(id) => write!(f, "Connect({id:?})"),
            Action::ConnectWith { id, .. } => write!(f, "ConnectWith({id:?})"),
            Action::Disconnect(id) => write!(f, "Disconnect({id:?})"),
            Action::Forget(id) => write!(f, "Forget({id:?})"),
        }
    }
}

/// A saved wifi connection.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Profile {
    ssid: String,
    /// When it was last connected, in unix seconds; 0 for never.
    used: u64,
}

impl Profile {
    /// From the answer to `GetSettings`. `None` for what is not a wifi
    /// network to join: other kinds, and a hotspot of this machine.
    fn parse(settings: &HashMap<String, HashMap<String, OwnedValue>>) -> Option<Self> {
        let wifi = settings.get("802-11-wireless")?;
        let text = |value: &OwnedValue| <&str>::try_from(&**value).ok().map(String::from);
        if text(settings.get("connection")?.get("type")?)? != "802-11-wireless" {
            return None;
        }
        if wifi.get("mode").and_then(text).is_some_and(|mode| mode != "infrastructure") {
            return None;
        }
        let used = settings["connection"].get("timestamp").and_then(|t| u64::try_from(&**t).ok()).unwrap_or(0);
        Some(Self { ssid: ssid(<&Array>::try_from(&**wifi.get("ssid")?).ok()?), used })
    }
}

impl Net {
    pub(crate) fn read(objects: &Objects, profiles: &BTreeMap<String, Option<Profile>>) -> Self {
        let state = |path: &str| objects.get::<u32>(path, DEVICE, "State").unwrap_or(0);
        let link = |path: &str| match state(path) {
            100 => Link::Connected,
            40..=90 => Link::Connecting,
            _ => Link::Idle,
        };
        let wired = objects
            .with(WIRED)
            // 20 is a card without a cable, 10 one that is left alone.
            .filter(|path| state(path) > 20)
            .map(|path| Wired {
                path: path.into(),
                interface: objects.get::<&str>(path, DEVICE, "Interface").unwrap_or_default().into(),
                link: link(path),
                speed: objects.get(path, WIRED, "Speed").filter(|speed| *speed > 0),
            })
            .collect();
        let flag = |name: &str| objects.get::<bool>(ROOT, SERVICE, name).unwrap_or(false);
        // shortcut: the first wifi adapter only, merge their networks when someone has two
        let radio = objects.with(WIRELESS).next();
        // The name comes from the saved connection: it does not blink while
        // the adapter moves from one access point to the next.
        let joined = radio
            .and_then(|path| objects.link(path, DEVICE, "ActiveConnection"))
            .and_then(|active| objects.link(active, ACTIVE, "Connection"))
            .and_then(|saved| profiles.get(saved)?.as_ref())
            .map(|profile| profile.ssid.as_str());
        let wifi = radio.map(|path| Wifi {
            path: path.into(),
            on: flag("WirelessEnabled") && flag("WirelessHardwareEnabled"),
            connected: joined.filter(|_| link(path) == Link::Connected).map(String::from),
            primary: objects.get(ROOT, SERVICE, "PrimaryConnectionType") == Some("802-11-wireless"),
        });
        let networks = match (radio, &wifi) {
            (Some(path), Some(Wifi { on: true, .. })) => networks(objects, profiles, path, joined, link(path)),
            _ => Vec::new(),
        };
        // 60 and 70: there is a way out of this machine.
        let online = objects.get::<u32>(ROOT, SERVICE, "State").is_some_and(|state| state >= 60);
        Self { wifi, wired, networks, online }
    }

    pub fn button(&self) -> Button {
        let wired = self.wired.iter().any(|w| w.link == Link::Connected);
        let wifi = self.wifi.as_ref();
        let line = match wifi.and_then(|w| w.connected.as_ref().map(|name| (name, w.primary))) {
            Some((name, primary)) if primary || !wired => name,
            _ if wired => "wired",
            _ if self.online => "online",
            _ if wifi.is_some_and(|w| !w.on) => "off",
            _ => "offline",
        };
        // Filled shows what a click changes.
        Button { on: wifi.map_or(wired || self.online, |w| w.on), line: line.into() }
    }

    /// The rows of the little menu, cables first.
    pub fn rows(&self) -> Vec<Row> {
        let row = |id: String, name: String, link: Link| Row {
            id,
            name,
            line: if link == Link::Connecting { "connecting".into() } else { String::new() },
            connected: link == Link::Connected,
            busy: link == Link::Connecting,
            known: false,
            join: Join::Now,
            bars: None,
        };
        let wired = self.wired.iter().map(|w| {
            let name = match self.wired.len() {
                1 => "wired connection".into(),
                _ => format!("wired connection {}", w.interface),
            };
            let mut row = row(w.path.clone(), name, w.link);
            if row.connected {
                row.line = w.speed.map_or("connected".into(), |speed| format!("connected, {}", rate(speed)));
            }
            row
        });
        let networks = self.networks.iter().map(|n| {
            let mut row = row(n.id(), n.name.clone(), n.link);
            row.known = !n.profiles.is_empty();
            row.bars = Some(n.bars);
            row.join = match n.security {
                _ if row.known => Join::Now,
                Security::Open => Join::Now,
                Security::Psk | Security::Sae => Join::Password,
                Security::Other => Join::No,
            };
            if !row.busy {
                row.line = match row.join {
                    _ if row.connected => "connected",
                    _ if row.known => "saved",
                    Join::Now => "open",
                    Join::Password => "needs a password",
                    Join::No => "needs more than a password",
                }
                .into();
            }
            row
        });
        wired.chain(networks).collect()
    }

    /// The network in use has no password.
    pub fn open(&self) -> bool {
        self.networks.iter().any(|n| n.link == Link::Connected && n.security == Security::Open)
    }

    /// What a click on the button does; `None` without a wifi adapter.
    pub fn toggle(&self) -> Option<Action> {
        self.wifi.as_ref().map(|w| Action::Wifi(!w.on))
    }

    /// The calls that carry out an action, in order. Empty when there is
    /// nothing to do, the network is gone, or it needs a password first.
    pub fn calls(&self, action: &Action) -> Vec<Call> {
        let call = |path: &str, interface, method, args| Call { service: SERVICE, path: path.into(), interface, method, args };
        let disconnect = |device: &str| call(device, DEVICE, "Disconnect", None);
        // Without a saved connection NetworkManager takes the best for the
        // device, without an access point the best of the network.
        let activate = |saved: &str, device: &str| {
            let args = (object(saved), object(device), object("/"));
            call(ROOT, SERVICE, "ActivateConnection", Some(args.into()))
        };
        if let Action::Connect(id) | Action::Disconnect(id) = action
            && let Some(w) = self.wired.iter().find(|w| w.path == *id)
        {
            return match (action, w.link) {
                (Action::Connect(_), Link::Idle) => vec![activate("/", &w.path)],
                (Action::Disconnect(_), Link::Connected | Link::Connecting) => vec![disconnect(&w.path)],
                _ => Vec::new(),
            };
        }
        let Some(wifi) = &self.wifi else { return Vec::new() };
        let network = |id: &String| self.networks.iter().find(|n| n.id() == *id);
        let add = |n: &Network, password: Option<&str>| {
            let args = (new_connection(n.security, password), object(&wifi.path), object(&n.access_point));
            call(ROOT, SERVICE, "AddAndActivateConnection", Some(Structure::from(args)))
        };
        let one = match action {
            Action::Wifi(on) => Some(Call::set(SERVICE, ROOT, SERVICE, "WirelessEnabled", *on)),
            Action::Scan => wifi.on.then(|| {
                let options = HashMap::<String, Value<'static>>::new();
                call(&wifi.path, WIRELESS, "RequestScan", Some(Structure::from((options,))))
            }),
            Action::Connect(id) => network(id).and_then(|n| match (n.profiles.first(), n.security) {
                (Some(saved), _) => Some(activate(saved, &wifi.path)),
                (None, Security::Open) => Some(add(n, None)),
                _ => None,
            }),
            Action::ConnectWith { id, password } => network(id)
                .filter(|n| matches!(n.security, Security::Psk | Security::Sae))
                .map(|n| add(n, Some(password))),
            Action::Disconnect(id) => network(id).filter(|n| n.link != Link::Idle).map(|_| disconnect(&wifi.path)),
            Action::Forget(id) => {
                let saved = network(id).map(|n| n.profiles.as_slice()).unwrap_or_default();
                return saved.iter().map(|path| call(path, SETTINGS, "Delete", None)).collect();
            }
        };
        one.into_iter().collect()
    }
}

impl Network {
    /// Cannot be the path of a card.
    fn id(&self) -> String {
        format!("wifi:{}", self.name)
    }
}

/// What the wifi adapter `radio` sees. `joined` is the network it works on.
fn networks(
    objects: &Objects,
    profiles: &BTreeMap<String, Option<Profile>>,
    radio: &str,
    joined: Option<&str>,
    link: Link,
) -> Vec<Network> {
    let mut strongest: BTreeMap<String, (u8, &str)> = BTreeMap::new();
    for ap in objects.links(radio, WIRELESS, "AccessPoints") {
        let name = objects.get::<&Array>(ap, ACCESS_POINT, "Ssid").map(ssid).unwrap_or_default();
        // A hidden network, or one whose object has not arrived yet.
        if name.is_empty() {
            continue;
        }
        let strength = objects.get::<u8>(ap, ACCESS_POINT, "Strength").unwrap_or(0);
        let best = strongest.entry(name).or_insert((strength, ap));
        if strength > best.0 {
            *best = (strength, ap);
        }
    }
    let fits = objects.links(radio, DEVICE, "AvailableConnections");
    let mut networks: Vec<Network> = strongest
        .into_iter()
        .map(|(name, (strength, ap))| {
            let mut saved: Vec<(&String, u64)> = profiles
                .iter()
                .filter_map(|(path, p)| p.as_ref().filter(|p| p.ssid == name).map(|p| (path, p.used)))
                .collect();
            saved.sort_by_key(|(path, used)| std::cmp::Reverse((fits.contains(&path.as_str()), *used)));
            Network {
                bars: bars(strength),
                link: if joined == Some(name.as_str()) { link } else { Link::Idle },
                security: security(objects, ap),
                access_point: ap.into(),
                profiles: saved.into_iter().map(|(path, _)| path.clone()).collect(),
                name,
            }
        })
        .collect();
    // Stable: equals stay in the order of their names.
    networks.sort_by_key(|n| (n.link == Link::Idle, n.profiles.is_empty(), std::cmp::Reverse(n.bars)));
    networks
}

/// The steps of nm-applet's icon. Coarse on purpose: a strength in percent
/// changes with every breath and would redraw the menu each time.
fn bars(strength: u8) -> u8 {
    match strength {
        81.. => 4,
        56.. => 3,
        31.. => 2,
        6.. => 1,
        _ => 0,
    }
}

/// From `NM80211ApFlags` and `NM80211ApSecurityFlags`.
fn security(objects: &Objects, ap: &str) -> Security {
    let flags = |name: &str| objects.get::<u32>(ap, ACCESS_POINT, name).unwrap_or(0);
    let keys = flags("WpaFlags") | flags("RsnFlags");
    let has = |bits: u32| keys & bits != 0;
    if has(0x100) {
        Security::Psk
    } else if has(0x400) {
        Security::Sae
    } else if has(0x200 | 0x2000) {
        Security::Other
    } else if has(0x800 | 0x1000) || flags("Flags") & 1 == 0 {
        // Encrypted without a password (owe), or not at all.
        Security::Open
    } else {
        Security::Other
    }
}

/// What NetworkManager cannot fill in by itself for a new connection: from
/// the access point it takes the name and the rest.
fn new_connection(security: Security, password: Option<&str>) -> HashMap<String, HashMap<String, Value<'static>>> {
    let Some(password) = password else { return HashMap::new() };
    let keys = if security == Security::Sae { "sae" } else { "wpa-psk" };
    let wpa = HashMap::from([
        ("key-mgmt".to_string(), Value::from(keys)),
        ("psk".to_string(), Value::from(password.to_string())),
    ]);
    HashMap::from([("802-11-wireless-security".to_string(), wpa)])
}

/// A network name is bytes, by convention utf-8.
fn ssid(bytes: &Array) -> String {
    let bytes: Vec<u8> = bytes.iter().filter_map(|b| u8::try_from(b).ok()).collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// `1 Gb/s`, `2.5 Gb/s`, `100 Mb/s`.
fn rate(speed: u32) -> String {
    if speed < 1000 { format!("{speed} Mb/s") } else { format!("{} Gb/s", f64::from(speed) / 1000.0) }
}

/// Blocking reader of the state of the network. The first item is the state
/// at connect, then one item per change. It sleeps in between.
pub struct NetReader {
    follower: Follower,
    /// Every saved connection by path; `None` for those that are not wifi.
    /// Their settings are no properties, so they are asked for one by one.
    profiles: BTreeMap<String, Option<Profile>>,
    reported: Option<Net>,
}

impl NetReader {
    pub fn connect() -> Result<Self, BusError> {
        Ok(Self::over(Follower::connect(SERVICE, "/org/freedesktop")?))
    }

    /// Drop it to end the reader.
    pub fn stop(&self) -> Stop {
        self.follower.stop()
    }

    fn over(follower: Follower) -> Self {
        Self { follower, profiles: BTreeMap::new(), reported: None }
    }

    /// Ask for the settings of the connections that are new or have changed.
    fn load_profiles(&mut self) {
        let saved: Vec<String> = self.follower.objects.with(SETTINGS).map(String::from).collect();
        self.profiles.retain(|path, _| saved.contains(path));
        for path in saved {
            if !self.profiles.contains_key(&path) {
                let settings = self.follower.call(&path, SETTINGS, "GetSettings");
                if let Err(e) = &settings {
                    tracing::debug!("cannot read the connection {path}: {e}");
                }
                self.profiles.insert(path, settings.ok().and_then(|s| Profile::parse(&s)));
            }
        }
    }
}

impl Iterator for NetReader {
    type Item = Result<Net, BusError>;

    /// Ends when the bus closes the connection.
    fn next(&mut self) -> Option<Self::Item> {
        loop {
            self.load_profiles();
            let now = Net::read(&self.follower.objects, &self.profiles);
            if self.reported.as_ref() != Some(&now) {
                self.reported = Some(now.clone());
                return Some(Ok(now));
            }
            match self.follower.step()? {
                Ok(msg) => {
                    let header = msg.header();
                    if header.interface().is_some_and(|i| i == SETTINGS) && header.member().is_some_and(|m| m == "Updated") {
                        self.profiles.remove(header.path().map(|p| p.as_str()).unwrap_or_default());
                    }
                }
                Err(e) => return Some(Err(e)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysbus::tests::{PrivateBus, path, paths, props, signal};
    use std::sync::{Arc, Mutex};
    use zbus::zvariant::OwnedObjectPath;

    const CARD: &str = "/org/freedesktop/NetworkManager/Devices/2";
    const RADIO: &str = "/org/freedesktop/NetworkManager/Devices/3";

    fn ap(n: u8) -> String {
        format!("{ROOT}/AccessPoint/{n}")
    }

    fn saved(n: u8) -> String {
        format!("{ROOT}/Settings/{n}")
    }

    const OPEN: (u32, u32) = (0, 0);
    /// Privacy; pairwise and group ccmp, psk.
    const WPA2: (u32, u32) = (1, 0x188);

    /// A machine under test: a radio and a card without a cable.
    struct Machine {
        o: Objects,
        profiles: BTreeMap<String, Option<Profile>>,
    }

    impl Machine {
        fn new() -> Self {
            let mut o = Objects::default();
            let on: &[(&str, Value)] =
                &[("WirelessEnabled", true.into()), ("WirelessHardwareEnabled", true.into()), ("State", 20u32.into())];
            o.put(ROOT, SERVICE, on);
            o.put(CARD, DEVICE, &[("Interface", "eno1".into()), ("State", 20u32.into())]);
            o.put(CARD, WIRED, &[("Speed", 0u32.into())]);
            o.put(RADIO, DEVICE, &[("Interface", "wlan0".into()), ("State", 30u32.into())]);
            o.put(RADIO, WIRELESS, &[("AccessPoints", paths(&[]))]);
            Self { o, profiles: BTreeMap::new() }
        }

        fn cable(mut self) -> Self {
            self.o.put(CARD, DEVICE, &[("State", 100u32.into())]);
            self.o.put(CARD, WIRED, &[("Speed", 1000u32.into())]);
            self.o.put(ROOT, SERVICE, &[("State", 70u32.into()), ("PrimaryConnectionType", "802-3-ethernet".into())]);
            self
        }

        fn sees(mut self, n: u8, ssid: &str, strength: u8, (flags, rsn): (u32, u32)) -> Self {
            let list: &[(&str, Value)] = &[
                ("Ssid", ssid.as_bytes().to_vec().into()),
                ("Strength", strength.into()),
                ("Flags", flags.into()),
                ("WpaFlags", 0u32.into()),
                ("RsnFlags", rsn.into()),
            ];
            self.o.put(&ap(n), ACCESS_POINT, list);
            let all: Vec<String> = self.o.with(ACCESS_POINT).map(String::from).collect();
            let all: Vec<&str> = all.iter().map(String::as_str).collect();
            self.o.put(RADIO, WIRELESS, &[("AccessPoints", paths(&all))]);
            self
        }

        fn knows(mut self, n: u8, ssid: &str, used: u64) -> Self {
            self.profiles.insert(saved(n), Some(Profile { ssid: ssid.into(), used }));
            self
        }

        /// The radio works on saved connection `n`, in device state `state`.
        fn joins(mut self, n: u8, state: u32) -> Self {
            let active = format!("{ROOT}/ActiveConnection/1");
            self.o.put(&active, ACTIVE, &[("Connection", path(&saved(n)))]);
            self.o.put(RADIO, DEVICE, &[("State", state.into()), ("ActiveConnection", path(&active))]);
            self
        }

        fn wifi(mut self, on: bool) -> Self {
            self.o.put(ROOT, SERVICE, &[("WirelessEnabled", on.into())]);
            self
        }

        fn net(&self) -> Net {
            Net::read(&self.o, &self.profiles)
        }

        fn button(&self) -> (bool, String) {
            let b = self.net().button();
            (b.on, b.line)
        }

        fn rows(&self) -> Vec<(String, String)> {
            self.net().rows().into_iter().map(|r| (r.name, r.line)).collect()
        }

        fn id(&self, name: &str) -> String {
            self.net().rows().into_iter().find(|r| r.name == name).unwrap().id
        }

        fn calls(&self, action: Action) -> Vec<String> {
            let args = |c: &Call| c.args.as_ref().map(|a| format!(" {a}")).unwrap_or_default();
            self.net().calls(&action).iter().map(|c| format!("{c:?}{}", args(c))).collect()
        }
    }

    fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }

    #[test]
    fn the_button_says_how_the_machine_is_connected() {
        assert_eq!(Net::default().button(), Button { on: false, line: "offline".into() });
        assert_eq!(Machine::new().button(), (true, "offline".into()));
        assert_eq!(Machine::new().wifi(false).button(), (false, "off".into()));
        assert_eq!(Machine::new().knows(1, "home", 1).joins(1, 50).button(), (true, "offline".into()));
        assert_eq!(Machine::new().knows(1, "home", 1).joins(1, 100).button(), (true, "home".into()));
        // Both: the cable, unless the way out is wifi.
        let mut both = Machine::new().knows(1, "home", 1).joins(1, 100).cable();
        assert_eq!(both.button(), (true, "wired".into()));
        both.o.put(ROOT, SERVICE, &[("PrimaryConnectionType", "802-11-wireless".into())]);
        assert_eq!(both.button(), (true, "home".into()));
        // Filled means wifi is on, because that is what a click changes.
        assert_eq!(Machine::new().cable().wifi(false).button(), (false, "wired".into()));
    }

    #[test]
    fn without_wifi_the_button_is_filled_while_connected_and_does_nothing() {
        let mut m = Machine::new().cable();
        m.o.drop_object(RADIO);
        assert_eq!(m.button(), (true, "wired".into()));
        assert_eq!(m.net().toggle(), None);
        m.o.drop_object(CARD);
        // A phone's modem, say.
        assert_eq!(m.button(), (true, "online".into()));
    }

    #[test]
    fn rows_are_cable_then_connected_known_found_by_strength() {
        let m = Machine::new()
            .cable()
            .sees(1, "weak known", 20, WPA2)
            .sees(2, "strong known", 90, WPA2)
            .sees(3, "upstairs", 60, WPA2)
            .sees(4, "cafe", 85, OPEN)
            .sees(5, "mine", 10, WPA2)
            .sees(6, "", 99, WPA2)
            .knows(1, "weak known", 1)
            .knows(2, "strong known", 1)
            .knows(3, "mine", 1)
            .knows(4, "far away", 1)
            .joins(3, 100);
        let want = [
            ("wired connection", "connected, 1 Gb/s"),
            ("mine", "connected"),
            ("strong known", "saved"),
            ("weak known", "saved"),
            ("cafe", "open"),
            ("upstairs", "needs a password"),
        ];
        assert_eq!(m.rows(), pairs(&want));
        let bars: Vec<_> = m.net().rows().iter().map(|r| r.bars).collect();
        assert_eq!(bars, [None, Some(1), Some(4), Some(1), Some(4), Some(3)]);
    }

    #[test]
    fn a_card_shows_with_a_cable_in_it_and_says_which_when_there_are_two() {
        assert!(Machine::new().rows().is_empty());
        let mut m = Machine::new().cable();
        m.o.put(CARD, DEVICE, &[("State", 30u32.into())]);
        assert_eq!(m.rows(), pairs(&[("wired connection", "")]));
        m.o.put(CARD, DEVICE, &[("State", 70u32.into())]);
        assert_eq!(m.rows(), pairs(&[("wired connection", "connecting")]));
        m.o.put(CARD, DEVICE, &[("State", 100u32.into())]);
        m.o.put(CARD, WIRED, &[("Speed", 2500u32.into())]);
        m.o.put("/x/Devices/9", DEVICE, &[("Interface", "enp3".into()), ("State", 100u32.into())]);
        m.o.put("/x/Devices/9", WIRED, &[("Speed", 100u32.into())]);
        let want = [("wired connection eno1", "connected, 2.5 Gb/s"), ("wired connection enp3", "connected, 100 Mb/s")];
        assert_eq!(m.rows(), pairs(&want));
    }

    #[test]
    fn access_points_of_one_name_are_one_row_with_the_strongest() {
        let m = Machine::new().sees(1, "home", 30, WPA2).sees(2, "home", 81, WPA2).sees(3, "home", 50, WPA2);
        let rows = m.net().rows();
        assert_eq!((rows.len(), rows[0].bars), (1, Some(4)));
    }

    #[test]
    fn a_row_says_what_it_opens_to() {
        let enterprise = (1, 0x288);
        let wep = (1, 0);
        // Opportunistic encryption asks for nothing.
        let owe = (1, 0x888);
        let m = Machine::new()
            .sees(1, "home", 90, WPA2)
            .sees(2, "psk", 80, WPA2)
            .sees(3, "work", 70, enterprise)
            .sees(4, "old", 60, wep)
            .sees(5, "owe", 50, owe)
            .knows(1, "home", 1)
            .joins(1, 60);
        let rows: Vec<_> = m.net().rows().into_iter().map(|r| (r.name, r.known, r.busy, r.join)).collect();
        let row = |n: &str, known, busy, join| (n.to_string(), known, busy, join);
        let want = [
            row("home", true, true, Join::Now),
            // Three bars each, so by name.
            row("old", false, false, Join::No),
            row("psk", false, false, Join::Password),
            row("work", false, false, Join::No),
            row("owe", false, false, Join::Now),
        ];
        assert_eq!(rows, want);
        assert_eq!(m.rows()[0].1, "connecting");
        assert_eq!(m.rows()[1].1, "needs more than a password");
    }

    #[test]
    fn wifi_that_is_off_has_no_networks() {
        assert!(Machine::new().sees(1, "home", 90, WPA2).wifi(false).rows().is_empty());
    }

    #[test]
    fn a_saved_connection_is_read_from_its_settings() {
        let settings = |kind: &'static str, mode: &'static str| {
            HashMap::from([
                ("connection".to_string(), props(&[("type", kind.into()), ("timestamp", 42u64.into())])),
                ("802-11-wireless".to_string(), props(&[("ssid", b"home".to_vec().into()), ("mode", mode.into())])),
            ])
        };
        let home = Some(Profile { ssid: "home".into(), used: 42 });
        assert_eq!(Profile::parse(&settings("802-11-wireless", "infrastructure")), home);
        assert_eq!(Profile::parse(&settings("802-11-wireless", "ap")), None);
        assert_eq!(Profile::parse(&settings("802-3-ethernet", "infrastructure")), None);
        // Both are left out when they have their default.
        let mut bare = settings("802-11-wireless", "infrastructure");
        bare.get_mut("connection").unwrap().remove("timestamp");
        bare.get_mut("802-11-wireless").unwrap().remove("mode");
        assert_eq!(Profile::parse(&bare), Some(Profile { ssid: "home".into(), used: 0 }));
        assert_eq!(Profile::parse(&HashMap::new()), None);
    }

    #[test]
    fn wifi_power_and_scan() {
        let m = Machine::new();
        assert_eq!(m.net().toggle(), Some(Action::Wifi(false)));
        let set = m.calls(Action::Wifi(false));
        assert_eq!(set, [format!("org.freedesktop.DBus.Properties.Set on {ROOT} (\"{SERVICE}\", \"WirelessEnabled\", <false>)")]);
        let scan = m.net().calls(&Action::Scan);
        assert_eq!(format!("{scan:?}"), format!("[{WIRELESS}.RequestScan on {RADIO}]"));
        assert_eq!(scan[0].args.as_ref().unwrap().signature().to_string(), "(a{sv})");
        assert!(Machine::new().wifi(false).calls(Action::Scan).is_empty());
        assert!(Net::default().calls(&Action::Scan).is_empty());
    }

    #[test]
    fn a_known_network_is_joined_through_the_saved_connection_used_last() {
        let m = Machine::new().sees(1, "home", 90, WPA2).knows(1, "home", 5).knows(2, "home", 9).knows(3, "home", 0);
        let id = m.id("home");
        let calls = m.net().calls(&Action::Connect(id.clone()));
        assert_eq!(calls.len(), 1);
        assert_eq!((calls[0].path.as_str(), calls[0].method), (ROOT, "ActivateConnection"));
        assert_eq!(calls[0].args, Some((object(&saved(2)), object(RADIO), object("/")).into()));
        // Forgetting leaves none of them.
        let forget = m.net().calls(&Action::Forget(id));
        let mut gone: Vec<_> = forget.iter().map(|c| (c.path.clone(), c.interface, c.method)).collect();
        gone.sort();
        assert_eq!(gone, [1, 2, 3].map(|n| (saved(n), SETTINGS, "Delete")));
    }

    #[test]
    fn a_connection_that_fits_the_adapter_wins_over_one_used_later() {
        let mut m = Machine::new().sees(1, "home", 90, WPA2).knows(1, "home", 5).knows(2, "home", 9);
        m.o.put(RADIO, DEVICE, &[("AvailableConnections", paths(&[&saved(1)]))]);
        let calls = m.net().calls(&Action::Connect(m.id("home")));
        assert_eq!(calls[0].args, Some((object(&saved(1)), object(RADIO), object("/")).into()));
    }

    #[test]
    fn an_unknown_network_is_added_open_or_with_its_password() {
        let sae = (1, 0x488);
        let m = Machine::new().sees(1, "cafe", 90, OPEN).sees(2, "up", 80, WPA2).sees(3, "new", 70, sae);
        let open = m.net().calls(&Action::Connect(m.id("cafe")));
        assert_eq!((open.len(), open[0].method), (1, "AddAndActivateConnection"));
        assert_eq!(open[0].args.as_ref().unwrap().signature().to_string(), "(a{sa{sv}}oo)");
        assert_eq!(open[0].args.as_ref().unwrap().fields()[1..], [Value::from(object(RADIO)), object(&ap(1)).into()]);
        // Without a password nothing is sent.
        assert!(m.calls(Action::Connect(m.id("up"))).is_empty());
        let with = |name: &str| m.calls(Action::ConnectWith { id: m.id(name), password: "secret pass".into() }).join("\n");
        assert!(with("up").contains("\"psk\": <\"secret pass\">") && with("up").contains("\"key-mgmt\": <\"wpa-psk\">"));
        assert!(with("new").contains("\"key-mgmt\": <\"sae\">"));
        let action = Action::ConnectWith { id: m.id("up"), password: "secret pass".into() };
        assert!(!format!("{action:?} {:?}", m.net().calls(&action)).contains("secret"));
    }

    #[test]
    fn disconnecting_frees_the_device_and_a_cable_can_be_joined_again() {
        let mut m = Machine::new().cable().sees(1, "home", 90, WPA2).knows(1, "home", 1).joins(1, 100);
        assert_eq!(m.calls(Action::Disconnect(m.id("home"))), [format!("{DEVICE}.Disconnect on {RADIO}")]);
        let cable = m.id("wired connection");
        assert_eq!(m.calls(Action::Disconnect(cable.clone())), [format!("{DEVICE}.Disconnect on {CARD}")]);
        m.o.put(CARD, DEVICE, &[("State", 30u32.into())]);
        let calls = m.net().calls(&Action::Connect(cable.clone()));
        assert_eq!(calls[0].args, Some((object("/"), object(CARD), object("/")).into()));
        // A cable is never forgotten, and nothing is not connected twice.
        assert!(m.calls(Action::Forget(cable.clone())).is_empty());
        assert!(m.calls(Action::Disconnect(cable)).is_empty());
        assert!(m.calls(Action::Connect("gone".into())).is_empty());
    }

    struct FakeRoot;

    #[zbus::interface(name = "org.freedesktop.DBus.ObjectManager")]
    impl FakeRoot {
        fn get_managed_objects(&self) -> HashMap<OwnedObjectPath, HashMap<String, HashMap<String, OwnedValue>>> {
            let one = |interface: &str, list: &[(&str, Value<'static>)]| (interface.to_string(), props(list));
            HashMap::from([
                (object(ROOT).into(), HashMap::from([one(SERVICE, &[("WirelessEnabled", true.into()), ("WirelessHardwareEnabled", true.into())])])),
                (
                    object(RADIO).into(),
                    HashMap::from([
                        one(DEVICE, &[("State", 30u32.into())]),
                        one(WIRELESS, &[("AccessPoints", paths(&[&ap(1)]))]),
                    ]),
                ),
                (
                    object(&ap(1)).into(),
                    HashMap::from([one(ACCESS_POINT, &[("Ssid", b"home".to_vec().into()), ("Strength", 90u8.into())])]),
                ),
                (object(&saved(1)).into(), HashMap::from([one(SETTINGS, &[])])),
            ])
        }
    }

    /// A saved connection whose name can change.
    struct FakeSaved(Arc<Mutex<&'static str>>);

    #[zbus::interface(name = "org.freedesktop.NetworkManager.Settings.Connection")]
    impl FakeSaved {
        fn get_settings(&self) -> HashMap<String, HashMap<String, OwnedValue>> {
            let ssid = self.0.lock().unwrap().as_bytes().to_vec();
            HashMap::from([
                ("connection".to_string(), props(&[("type", "802-11-wireless".into())])),
                ("802-11-wireless".to_string(), props(&[("ssid", ssid.into())])),
            ])
        }
    }

    type Asked = Arc<Mutex<Vec<String>>>;

    struct FakeManager(Asked);

    #[zbus::interface(name = "org.freedesktop.NetworkManager")]
    impl FakeManager {
        #[zbus(property)]
        fn wireless_enabled(&self) -> bool {
            true
        }

        #[zbus(property)]
        fn set_wireless_enabled(&mut self, on: bool) {
            self.0.lock().unwrap().push(format!("wifi {on}"));
        }

        fn activate_connection(&self, saved: OwnedObjectPath, device: OwnedObjectPath, at: OwnedObjectPath) -> OwnedObjectPath {
            self.0.lock().unwrap().push(format!("activate {saved} {device} {at}"));
            object("/active").into()
        }

        fn add_and_activate_connection(
            &self,
            settings: HashMap<String, HashMap<String, OwnedValue>>,
            _device: OwnedObjectPath,
            at: OwnedObjectPath,
        ) -> (OwnedObjectPath, OwnedObjectPath) {
            self.0.lock().unwrap().push(format!("add {} {at}", settings.len()));
            (object("/saved").into(), object("/active").into())
        }
    }

    struct FakeRadio(Asked);

    #[zbus::interface(name = "org.freedesktop.NetworkManager.Device.Wireless")]
    impl FakeRadio {
        fn request_scan(&self, options: HashMap<String, OwnedValue>) {
            self.0.lock().unwrap().push(format!("scan {}", options.len()));
        }
    }

    /// The whole way round, against a made-up NetworkManager: the calls have
    /// the types it takes, and its signals change what is shown.
    #[test]
    #[ignore = "starts a private dbus-daemon; run by hand with --ignored"]
    fn follows_and_drives_a_fake_network_manager() {
        let bus = PrivateBus::start();
        let (name, asked) = (Arc::new(Mutex::new("home")), Asked::default());
        let nm = bus.connect();
        nm.object_server().at("/org/freedesktop", FakeRoot).unwrap();
        nm.object_server().at(saved(1), FakeSaved(name.clone())).unwrap();
        nm.object_server().at(ROOT, FakeManager(asked.clone())).unwrap();
        nm.object_server().at(RADIO, FakeRadio(asked.clone())).unwrap();
        nm.request_name(SERVICE).unwrap();

        let mut reader = NetReader::over(Follower::over(bus.connect(), SERVICE, "/org/freedesktop").unwrap());
        let known = reader.next().unwrap().unwrap();
        let row = known.rows().remove(0);
        assert_eq!((row.name.as_str(), row.line.as_str()), ("home", "saved"));

        // The saved connection becomes one for another network.
        *name.lock().unwrap() = "elsewhere";
        nm.send(&signal(&saved(1), SETTINGS, "Updated", &())).unwrap();
        let unknown = reader.next().unwrap().unwrap();
        assert_eq!(unknown.rows()[0].line, "open");

        let actions = bus.actions();
        let id = row.id.clone();
        for calls in [
            known.calls(&Action::Wifi(false)),
            known.calls(&Action::Scan),
            known.calls(&Action::Connect(id.clone())),
            unknown.calls(&Action::Connect(id)),
        ] {
            assert_eq!(calls.len(), 1);
            actions.run(&calls).unwrap();
        }
        let want = [
            "wifi false".to_string(),
            "scan 0".into(),
            format!("activate {} {RADIO} /", saved(1)),
            format!("add 0 {}", ap(1)),
        ];
        assert_eq!(*asked.lock().unwrap(), want);
    }
}

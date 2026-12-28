//! Bluetooth for the control panel's button and its little menu: BlueZ on the
//! system D-Bus. [`Bluetooth`] is plain data; [`BluetoothReader`] is the thin
//! blocking layer.
//!
//! How to wire it:
//!
//! - Iterate a [`BluetoothReader`] on its own plain thread, like `MediaReader`:
//!   the first item is the state at connect, then one per change. A
//!   [`Bluetooth`] crosses into the loop; keep the last one. When the reader
//!   fails, send `Bluetooth::default()` and connect again.
//! - Draw the button from [`Bluetooth::button`] and the little menu from
//!   [`Bluetooth::rows`]. BlueZ does not say that it is connecting, so the
//!   shell keeps the set of row ids it has a `connect` under way for and
//!   passes it to `rows`.
//! - On an action, ask [`Bluetooth::calls`] for its calls and hand them to
//!   [`SystemBus::run`](crate::sysbus::SystemBus::run) on the blocking pool:
//!   a connect takes seconds, a pairing up to a minute. Take the id out of
//!   the set when it returns, whether it failed or not. An empty list means
//!   there is nothing to do.
//!   - A click on the button: [`Bluetooth::toggle`].
//!   - The little menu opens, `scan` is pressed, or `powered` turns true
//!     while it is open: `Discover(true)`. BlueZ answers `InProgress` when
//!     this shell is discovering already: not an error.
//!   - It closes, in whatever way: `Discover(false)`. Keep one `SystemBus`
//!     for all of this. BlueZ ties a discovery to the connection that began
//!     it, so only that one can end it, and a shell that dies ends it too.

use crate::sysbus::{BusError, Button, Call, Follower, Join, Objects, Row, Stop, object};
use std::collections::BTreeSet;

const SERVICE: &str = "org.bluez";
const ADAPTER: &str = "org.bluez.Adapter1";
const DEVICE: &str = "org.bluez.Device1";
const BATTERY: &str = "org.bluez.Battery1";

/// The default means no adapter, or no BlueZ.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Bluetooth {
    pub adapter: Option<Adapter>,
    /// In the order the little menu shows them: connected, paired, found.
    pub devices: Vec<Device>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Adapter {
    path: String,
    pub powered: bool,
    /// Also true when another program is looking for devices.
    pub discovering: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Device {
    path: String,
    pub name: String,
    /// `headphones`, `keyboard`: what BlueZ took the device for.
    pub kind: Option<&'static str>,
    pub paired: bool,
    pub connected: bool,
    /// Percent.
    pub battery: Option<u8>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Action {
    Power(bool),
    Discover(bool),
    /// Pairs first when the device is not paired, and turns bluetooth on when
    /// it is off. Takes a row's id, as do the two below.
    Connect(String),
    Disconnect(String),
    Forget(String),
}

impl Bluetooth {
    #[cfg(test)]
    pub(crate) fn with_adapter(powered: bool) -> Self {
        Self { adapter: Some(Adapter { path: String::new(), powered, discovering: false }), devices: Vec::new() }
    }

    pub(crate) fn read(objects: &Objects) -> Self {
        // shortcut: the first adapter only, take the powered one when someone has two
        let Some(hci) = objects.with(ADAPTER).next() else { return Self::default() };
        let is = |path: &str, interface: &str, name: &str| objects.get::<bool>(path, interface, name).unwrap_or(false);
        let mut devices: Vec<Device> = objects
            .with(DEVICE)
            .filter(|path| objects.link(path, DEVICE, "Adapter") == Some(hci))
            .filter_map(|path| {
                let (paired, connected) = (is(path, DEVICE, "Paired"), is(path, DEVICE, "Connected"));
                // The alias of a device that gave no name is its address. The
                // street is full of those: only one in use is shown.
                let named = objects.get::<&str>(path, DEVICE, "Name");
                let name = objects.get::<&str>(path, DEVICE, "Alias").or(named)?;
                (named.is_some() || paired || connected).then(|| Device {
                    path: path.into(),
                    name: name.into(),
                    kind: objects.get(path, DEVICE, "Icon").and_then(kind),
                    paired,
                    connected,
                    battery: objects.get(path, BATTERY, "Percentage"),
                })
            })
            .collect();
        devices.sort_by_cached_key(|d| (!d.connected, !d.paired, d.name.to_lowercase(), d.path.clone()));
        let adapter = Adapter {
            path: hci.into(),
            powered: is(hci, ADAPTER, "Powered"),
            discovering: is(hci, ADAPTER, "Discovering"),
        };
        Self { adapter: Some(adapter), devices }
    }

    pub fn button(&self) -> Button {
        let on = self.adapter.as_ref().is_some_and(|a| a.powered);
        let connected: Vec<&Device> = self.devices.iter().filter(|d| d.connected).collect();
        let line = match (&self.adapter, connected.as_slice()) {
            (None, _) => "no adapter".into(),
            _ if !on => "off".into(),
            (_, []) => "on".into(),
            (_, [one]) => one.name.split_whitespace().next().unwrap_or("on").into(),
            (_, many) => format!("{} devices", many.len()),
        };
        Button { on, line }
    }

    /// The rows of the little menu. `busy` holds the ids of the rows the
    /// shell is connecting.
    pub fn rows(&self, busy: &BTreeSet<String>) -> Vec<Row> {
        let row = |d: &Device| {
            let busy = !d.connected && busy.contains(&d.path);
            let line = match d.battery {
                _ if busy => "connecting".into(),
                Some(percent) if d.connected => format!("connected, {percent}%"),
                _ if d.connected => "connected".into(),
                _ if d.paired => "paired".into(),
                _ => d.kind.unwrap_or_default().into(),
            };
            Row {
                id: d.path.clone(),
                name: d.name.clone(),
                line,
                connected: d.connected,
                busy,
                known: d.paired,
                join: Join::Now,
                bars: None,
            }
        };
        self.devices.iter().map(row).collect()
    }

    /// What a click on the button does; `None` without an adapter.
    pub fn toggle(&self) -> Option<Action> {
        self.adapter.as_ref().map(|a| Action::Power(!a.powered))
    }

    /// The calls that carry out an action, in order. Empty when there is
    /// nothing to do or the device is gone.
    pub fn calls(&self, action: &Action) -> Vec<Call> {
        let Some(adapter) = &self.adapter else { return Vec::new() };
        let call = |path: &str, interface, method| Call {
            service: SERVICE,
            path: path.into(),
            interface,
            method,
            args: None,
        };
        let power = |on| Call::set(SERVICE, &adapter.path, ADAPTER, "Powered", on);
        let device = |id: &String| self.devices.iter().find(|d| d.path == *id);
        match action {
            Action::Power(on) => vec![power(*on)],
            // BlueZ refuses both while it is off, and has stopped by itself.
            Action::Discover(_) if !adapter.powered => Vec::new(),
            Action::Discover(true) => vec![call(&adapter.path, ADAPTER, "StartDiscovery")],
            Action::Discover(false) => vec![call(&adapter.path, ADAPTER, "StopDiscovery")],
            Action::Connect(id) => {
                let Some(d) = device(id) else { return Vec::new() };
                let mut calls = Vec::new();
                if !adapter.powered {
                    calls.push(power(true));
                }
                if !d.paired {
                    // shortcut: no pairing agent, so a device that asks for a code is refused; register an org.bluez.Agent1 when one does
                    calls.push(call(&d.path, DEVICE, "Pair"));
                    // Lets it connect by itself from now on.
                    calls.push(Call::set(SERVICE, &d.path, DEVICE, "Trusted", true));
                }
                calls.push(call(&d.path, DEVICE, "Connect"));
                calls
            }
            Action::Disconnect(id) => device(id).map(|d| call(&d.path, DEVICE, "Disconnect")).into_iter().collect(),
            Action::Forget(id) => {
                let args = |d: &Device| Some((object(&d.path),).into());
                let remove = |d| Call { args: args(d), ..call(&adapter.path, ADAPTER, "RemoveDevice") };
                device(id).map(remove).into_iter().collect()
            }
        }
    }
}

/// A word for the icon name BlueZ gives a device; `None` for the rest.
fn kind(icon: &str) -> Option<&'static str> {
    Some(match icon {
        "audio-headphones" => "headphones",
        "audio-headset" => "headset",
        "audio-card" => "speaker",
        "camera-photo" | "camera-video" => "camera",
        "computer" => "computer",
        "input-gaming" => "controller",
        "input-keyboard" => "keyboard",
        "input-mouse" => "mouse",
        "input-tablet" => "tablet",
        "multimedia-player" => "player",
        "phone" => "phone",
        "printer" => "printer",
        "scanner" => "scanner",
        "video-display" => "display",
        _ => return None,
    })
}

/// Blocking reader of the state of bluetooth. The first item is the state at
/// connect, then one item per change. It sleeps in between.
pub struct BluetoothReader {
    follower: Follower,
    reported: Option<Bluetooth>,
}

impl BluetoothReader {
    pub fn connect() -> Result<Self, BusError> {
        Ok(Self { follower: Follower::connect(SERVICE, "/")?, reported: None })
    }

    /// Drop it to end the reader.
    pub fn stop(&self) -> Stop {
        self.follower.stop()
    }
}

impl Iterator for BluetoothReader {
    type Item = Result<Bluetooth, BusError>;

    /// Ends when the bus closes the connection.
    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let now = Bluetooth::read(&self.follower.objects);
            if self.reported.as_ref() != Some(&now) {
                self.reported = Some(now.clone());
                return Some(Ok(now));
            }
            if let Err(e) = self.follower.step()? {
                return Some(Err(e));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysbus::tests::{PrivateBus, path, props};
    use std::collections::HashMap;
    use zbus::zvariant::{OwnedObjectPath, Value};

    const HCI: &str = "/org/bluez/hci0";

    fn dev(n: u8) -> String {
        format!("{HCI}/dev_{n}")
    }

    fn adapter(powered: bool) -> Objects {
        let mut o = Objects::default();
        o.put(HCI, ADAPTER, &[("Powered", powered.into()), ("Discovering", false.into())]);
        o
    }

    fn device(o: &mut Objects, n: u8, name: &'static str, paired: bool, connected: bool) {
        let list: &[(&str, Value)] = &[
            ("Adapter", path(HCI)),
            ("Name", name.into()),
            ("Alias", name.into()),
            ("Paired", paired.into()),
            ("Connected", connected.into()),
        ];
        o.put(&dev(n), DEVICE, list);
    }

    fn line(o: &Objects) -> (bool, String) {
        let b = Bluetooth::read(o).button();
        (b.on, b.line)
    }

    fn summary(o: &Objects, busy: &[u8]) -> Vec<(String, String)> {
        let busy = busy.iter().map(|n| dev(*n)).collect();
        Bluetooth::read(o).rows(&busy).into_iter().map(|r| (r.name, r.line)).collect()
    }

    fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }

    #[test]
    fn the_button_says_what_is_connected() {
        assert_eq!(line(&Objects::default()), (false, "no adapter".into()));
        let mut o = adapter(false);
        device(&mut o, 1, "Pad One", true, false);
        assert_eq!(line(&o), (false, "off".into()));
        o.put(HCI, ADAPTER, &[("Powered", true.into())]);
        assert_eq!(line(&o), (true, "on".into()));
        // The first word of the name, as in the prototype.
        device(&mut o, 1, "Pad One", true, true);
        assert_eq!(line(&o), (true, "Pad".into()));
        device(&mut o, 2, "Ear", true, true);
        assert_eq!(line(&o), (true, "2 devices".into()));
    }

    #[test]
    fn rows_are_connected_then_paired_then_found() {
        let mut o = adapter(true);
        device(&mut o, 1, "found", false, false);
        device(&mut o, 2, "b paired", true, false);
        device(&mut o, 3, "A paired", true, false);
        device(&mut o, 4, "pad", true, true);
        o.put(&dev(4), BATTERY, &[("Percentage", 70u8.into())]);
        o.put(&dev(1), DEVICE, &[("Icon", "audio-headphones".into())]);
        let want = [("pad", "connected, 70%"), ("A paired", "paired"), ("b paired", "paired"), ("found", "headphones")];
        assert_eq!(summary(&o, &[]), pairs(&want));
        assert_eq!(summary(&o, &[2])[2].1, "connecting");
    }

    #[test]
    fn a_row_says_what_it_opens_to() {
        let mut o = adapter(true);
        device(&mut o, 1, "pad", true, true);
        device(&mut o, 2, "tv", false, false);
        // Connected already: what is under way is over.
        let rows = Bluetooth::read(&o).rows(&BTreeSet::from([dev(1), dev(2)]));
        let flags: Vec<_> = rows.iter().map(|r| (r.id.clone(), r.connected, r.known, r.busy)).collect();
        assert_eq!(flags, [(dev(1), true, true, false), (dev(2), false, false, true)]);
        assert!(rows.iter().all(|r| r.join == Join::Now && r.bars.is_none()));
    }

    #[test]
    fn a_found_device_without_a_name_is_left_out() {
        let mut o = adapter(true);
        // BlueZ makes an alias of the address when there is no name.
        o.put(&dev(1), DEVICE, &[("Adapter", path(HCI)), ("Alias", "11-22-33-44-55-66".into()), ("Paired", false.into())]);
        assert!(summary(&o, &[]).is_empty());
        o.put(&dev(1), DEVICE, &[("Paired", true.into())]);
        assert_eq!(summary(&o, &[]), pairs(&[("11-22-33-44-55-66", "paired")]));
    }

    #[test]
    fn devices_of_another_adapter_are_left_out() {
        let mut o = adapter(true);
        o.put("/org/bluez/hci1", ADAPTER, &[("Powered", false.into())]);
        device(&mut o, 1, "pad", true, true);
        o.put(&dev(1), DEVICE, &[("Adapter", path("/org/bluez/hci1"))]);
        assert!(summary(&o, &[]).is_empty());
    }

    /// Method and path of every call.
    fn calls(o: &Objects, action: Action) -> Vec<String> {
        let args = |c: &Call| c.args.as_ref().map(|a| format!(" {a}")).unwrap_or_default();
        Bluetooth::read(o).calls(&action).iter().map(|c| format!("{c:?}{}", args(c))).collect()
    }

    #[test]
    fn power_and_discovery() {
        let (on, off) = (adapter(true), adapter(false));
        let set = |v: bool| {
            format!("org.freedesktop.DBus.Properties.Set on {HCI} (\"{ADAPTER}\", \"Powered\", <{v}>)")
        };
        assert_eq!(Bluetooth::read(&on).toggle(), Some(Action::Power(false)));
        assert_eq!(Bluetooth::default().toggle(), None);
        assert_eq!(calls(&on, Action::Power(false)), [set(false)]);
        assert_eq!(calls(&off, Action::Power(true)), [set(true)]);
        assert_eq!(calls(&on, Action::Discover(true)), [format!("{ADAPTER}.StartDiscovery on {HCI}")]);
        assert_eq!(calls(&on, Action::Discover(false)), [format!("{ADAPTER}.StopDiscovery on {HCI}")]);
        // BlueZ refuses both while it is off, and has stopped by itself.
        assert!(calls(&off, Action::Discover(true)).is_empty());
        assert!(calls(&off, Action::Discover(false)).is_empty());
        assert!(calls(&Objects::default(), Action::Power(true)).is_empty());
    }

    #[test]
    fn connecting_pairs_and_powers_on_first_when_needed() {
        let mut o = adapter(true);
        device(&mut o, 1, "pad", true, false);
        device(&mut o, 2, "tv", false, false);
        let d = |n: u8, method: &str| format!("{DEVICE}.{method} on {}", dev(n));
        assert_eq!(calls(&o, Action::Connect(dev(1))), [d(1, "Connect")]);
        let trust = format!("org.freedesktop.DBus.Properties.Set on {} (\"{DEVICE}\", \"Trusted\", <true>)", dev(2));
        assert_eq!(calls(&o, Action::Connect(dev(2))), [d(2, "Pair"), trust, d(2, "Connect")]);
        o.put(HCI, ADAPTER, &[("Powered", false.into())]);
        let off = calls(&o, Action::Connect(dev(1)));
        assert_eq!((off.len(), &off[1]), (2, &d(1, "Connect")));
        assert!(off[0].contains("\"Powered\", <true>"));
    }

    #[test]
    fn disconnect_forget_and_a_device_that_is_gone() {
        let mut o = adapter(true);
        device(&mut o, 1, "pad", true, true);
        assert_eq!(calls(&o, Action::Disconnect(dev(1))), [format!("{DEVICE}.Disconnect on {}", dev(1))]);
        let forget = calls(&o, Action::Forget(dev(1)));
        assert_eq!(forget.len(), 1);
        assert!(forget[0].starts_with(&format!("{ADAPTER}.RemoveDevice on {HCI} ")) && forget[0].contains(&dev(1)));
        o.drop_object(&dev(1));
        for gone in [Action::Connect(dev(1)), Action::Disconnect(dev(1)), Action::Forget(dev(1))] {
            assert!(calls(&o, gone).is_empty());
        }
    }

    struct FakeRoot;

    #[zbus::interface(name = "org.freedesktop.DBus.ObjectManager")]
    impl FakeRoot {
        fn get_managed_objects(
            &self,
        ) -> HashMap<OwnedObjectPath, HashMap<String, HashMap<String, zbus::zvariant::OwnedValue>>> {
            let adapter = HashMap::from([(ADAPTER.to_string(), props(&[("Powered", true.into())]))]);
            let list = props(&[("Adapter", path(HCI)), ("Name", "pad".into()), ("Paired", true.into())]);
            let device = HashMap::from([(DEVICE.to_string(), list)]);
            HashMap::from([(object(HCI).into(), adapter), (object(&dev(1)).into(), device)])
        }
    }

    struct FakeDevice;

    #[zbus::interface(name = "org.bluez.Device1")]
    impl FakeDevice {
        #[zbus(property)]
        fn connected(&self) -> bool {
            true
        }

        /// Says so the way BlueZ does.
        async fn connect(&self, #[zbus(signal_emitter)] emitter: zbus::object_server::SignalEmitter<'_>) {
            self.connected_changed(&emitter).await.unwrap();
        }
    }

    struct FakeAdapter;

    #[zbus::interface(name = "org.bluez.Adapter1")]
    impl FakeAdapter {
        async fn remove_device(
            &self,
            device: OwnedObjectPath,
            #[zbus(connection)] conn: &zbus::Connection,
        ) {
            let body = (device, vec![DEVICE]);
            conn.emit_signal(None::<&str>, "/", "org.freedesktop.DBus.ObjectManager", "InterfacesRemoved", &body)
                .await
                .unwrap();
        }
    }

    /// The whole way round, against a made-up BlueZ: read, act, hear of it,
    /// and follow the service when it stops and starts.
    #[test]
    #[ignore = "starts a private dbus-daemon; run by hand with --ignored"]
    fn follows_and_drives_a_fake_bluez() {
        let bus = PrivateBus::start();
        let follower = Follower::over(bus.connect(), SERVICE, "/").unwrap();
        let mut reader = BluetoothReader { follower, reported: None };
        let mut next = || reader.next().unwrap().unwrap();
        assert_eq!(next(), Bluetooth::default());

        let bluez = bus.connect();
        bluez.object_server().at("/", FakeRoot).unwrap();
        bluez.object_server().at(HCI, FakeAdapter).unwrap();
        bluez.object_server().at(dev(1), FakeDevice).unwrap();
        bluez.request_name(SERVICE).unwrap();
        let start = next();
        assert_eq!(start.button().line, "on");

        let actions = bus.actions();
        actions.run(&start.calls(&Action::Connect(dev(1)))).unwrap();
        let connected = next();
        assert_eq!(connected.button().line, "pad");
        actions.run(&connected.calls(&Action::Forget(dev(1)))).unwrap();
        assert!(next().devices.is_empty());
        // The fake has no such method: the error comes back.
        assert!(actions.run(&start.calls(&Action::Disconnect(dev(1)))).is_err());

        bluez.release_name(SERVICE).unwrap();
        assert_eq!(next(), Bluetooth::default());

        // Dropped on another thread, it wakes a reader that waits.
        let stop = reader.stop();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(50));
            drop(stop);
        });
        assert!(!reader.next().is_some_and(|item| item.is_ok()));
    }
}

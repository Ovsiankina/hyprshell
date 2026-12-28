//! The power profile: power-profiles-daemon on the system bus. It is read when
//! the control menu opens and after a write.
// shortcut: a change made elsewhere shows at the next opening; follow
// `PropertiesChanged` if something else ever changes it.

use crate::sysbus::{BusError, Call, PROPERTIES, Props, SystemBus};
use zbus::zvariant::{Array, Dict, Value};

const SERVICE: &str = "org.freedesktop.UPower.PowerProfiles";
const PATH: &str = "/org/freedesktop/UPower/PowerProfiles";
const BALANCED: &str = "balanced";

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Power {
    pub profile: String,
    /// What this machine has, from saving to fast.
    all: Vec<String>,
}

impl Power {
    /// `None` when nobody serves it. Blocking.
    pub fn read() -> Option<Self> {
        let read = SystemBus::connect().and_then(|bus| Self::over(&bus));
        read.map_err(|e| tracing::debug!("power profile: {e}")).ok()?
    }

    fn over(bus: &SystemBus) -> Result<Option<Self>, BusError> {
        let props: Props = bus.ask(SERVICE, PATH, PROPERTIES, "GetAll", &(SERVICE,))?;
        Ok(Self::of(&props))
    }

    fn of(props: &Props) -> Option<Self> {
        let profile = <&str>::try_from(&**props.get("ActiveProfile")?).ok()?.to_string();
        let list = <&Array>::try_from(&**props.get("Profiles")?).ok()?;
        let name = |entry: &Value| {
            let entry = <&Dict>::try_from(entry).ok()?;
            entry.get::<&str, &str>(&"Profile").ok()?.map(String::from)
        };
        Some(Self { profile, all: list.iter().filter_map(name).collect() })
    }

    pub fn balanced(&self) -> bool {
        self.profile == BALANCED
    }

    /// The call that turns to this profile, or to the next one, round and
    /// round. `Ok(None)` when there is nothing to change.
    fn to(&self, name: Option<&str>) -> Result<Option<Call>, String> {
        let to = match name {
            Some(name) => self.all.iter().find(|p| *p == name).ok_or_else(|| format!("this machine has no {name}"))?,
            None => {
                let at = self.all.iter().position(|p| *p == self.profile).map_or(0, |at| at + 1);
                self.all.get(at % self.all.len().max(1)).ok_or("this machine has no profiles")?
            }
        };
        Ok((*to != self.profile).then(|| Call::set(SERVICE, PATH, SERVICE, "ActiveProfile", to.clone())))
    }

    /// Turn to this profile, or to the next one, and say what holds then. A
    /// dry run only logs the call. Blocking.
    pub fn turn(name: Option<&str>) -> Result<Self, String> {
        let bus = SystemBus::connect().map_err(|e| e.to_string())?;
        Self::turn_over(&bus, name, super::bus_allowed())
    }

    fn turn_over(bus: &SystemBus, name: Option<&str>, allowed: bool) -> Result<Self, String> {
        let missing = "power-profiles-daemon does not run";
        let read = || Self::over(bus).map_err(|e| tracing::debug!("power profile: {e}")).ok().flatten().ok_or(missing);
        let now = read()?;
        match now.to(name)? {
            None => return Ok(now),
            Some(call) if !allowed => {
                tracing::warn!("dry run, not called: {call:?}");
                return Ok(now);
            }
            Some(call) => bus.run(&[call]).map_err(|e| e.to_string())?,
        }
        Ok(read()?)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::os::unix::net::UnixStream;
    use zbus::blocking::{MessageIterator, connection::Builder};

    pub fn power(profile: &str) -> Power {
        Power { profile: profile.into(), all: ["power-saver", "balanced", "performance"].map(String::from).into() }
    }

    /// A stand-in for the daemon at the other end of a socket pair. It ends
    /// with the connection and says which profiles were asked for.
    fn daemon(theirs: UnixStream) -> Vec<String> {
        let guid = zbus::Guid::generate();
        let conn = Builder::async_io_unix_stream(theirs).server(guid).unwrap().p2p().build().unwrap();
        let mut active = "performance".to_string();
        let mut asked = Vec::new();
        for call in MessageIterator::from(&conn) {
            let Ok(call) = call else { break };
            if call.header().member().unwrap() == "Set" {
                let (interface, name, value): (String, String, zbus::zvariant::OwnedValue) = call.body().deserialize().unwrap();
                assert_eq!((interface.as_str(), name.as_str()), (SERVICE, "ActiveProfile"));
                active = value.try_into().unwrap();
                asked.push(active.clone());
                conn.reply(&call.header(), &()).unwrap();
                continue;
            }
            let entry = |name: &'static str| HashMap::from([("Driver", Value::from("cpu")), ("Profile", Value::from(name))]);
            let all = vec![entry("power-saver"), entry("balanced"), entry("performance")];
            let props = HashMap::from([("ActiveProfile", Value::from(active.clone())), ("Profiles", Value::from(all))]);
            conn.reply(&call.header(), &props).unwrap();
        }
        asked
    }

    #[test]
    fn it_turns_to_the_next_profile_or_to_a_named_one() {
        let (ours, theirs) = UnixStream::pair().unwrap();
        let daemon = std::thread::spawn(move || daemon(theirs));
        let bus = SystemBus::from(Builder::async_io_unix_stream(ours).p2p().build().unwrap());
        let turn = |name, allowed| Power::turn_over(&bus, name, allowed);
        assert_eq!(turn(None, false), Ok(power("performance")), "a dry run changes nothing");
        assert_eq!(turn(None, true), Ok(power("power-saver")));
        assert_eq!(turn(None, true), Ok(power("balanced")));
        assert_eq!(turn(Some("balanced"), true), Ok(power("balanced")));
        assert_eq!(turn(Some("turbo"), true), Err("this machine has no turbo".into()));
        drop(bus);
        assert_eq!(daemon.join().unwrap(), ["power-saver", "balanced"]);
    }

    #[test]
    fn a_machine_without_profiles_says_so() {
        assert!(Power { profile: BALANCED.into(), all: vec![BALANCED.into()] }.to(None).unwrap().is_none());
        assert!(Power { profile: "odd".into(), all: Vec::new() }.to(None).is_err());
    }
}

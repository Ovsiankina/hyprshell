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

    /// As the button says it.
    pub fn name(&self) -> &str {
        if self.profile == "power-saver" { "saver" } else { &self.profile }
    }

    pub fn balanced(&self) -> bool {
        self.profile == BALANCED
    }

    /// The call that turns to the next profile, round and round.
    pub fn next(&self) -> Option<Call> {
        let at = self.all.iter().position(|p| *p == self.profile)?;
        let next = self.all[(at + 1) % self.all.len()].clone();
        (next != self.profile).then(|| Call::set(SERVICE, PATH, SERVICE, "ActiveProfile", next))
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

    /// A stand-in for the daemon at the other end of a socket pair.
    #[test]
    fn it_reads_the_profiles_and_turns_to_the_next() {
        let (ours, theirs) = UnixStream::pair().unwrap();
        let daemon = std::thread::spawn(move || {
            let guid = zbus::Guid::generate();
            let conn = Builder::async_io_unix_stream(theirs).server(guid).unwrap().p2p().build().unwrap();
            let mut calls = MessageIterator::from(&conn);
            let ask = calls.next().unwrap().unwrap();
            let entry = |name: &'static str| HashMap::from([("Driver", Value::from("cpu")), ("Profile", Value::from(name))]);
            let all = vec![entry("power-saver"), entry("balanced"), entry("performance")];
            let props = HashMap::from([("ActiveProfile", Value::from("performance")), ("Profiles", Value::from(all))]);
            conn.reply(&ask.header(), &props).unwrap();
            let set = calls.next().unwrap().unwrap();
            conn.reply(&set.header(), &()).unwrap();
            let (interface, name, value): (String, String, zbus::zvariant::OwnedValue) = set.body().deserialize().unwrap();
            (interface, name, String::try_from(value).unwrap())
        });
        let bus = SystemBus::from(Builder::async_io_unix_stream(ours).p2p().build().unwrap());
        let read = Power::over(&bus).unwrap().unwrap();
        assert_eq!(read, power("performance"));
        bus.run(&[read.next().unwrap()]).unwrap();
        let (interface, name, value) = daemon.join().unwrap();
        assert_eq!((interface.as_str(), name.as_str(), value.as_str()), (SERVICE, "ActiveProfile", "power-saver"));
    }

    #[test]
    fn one_profile_has_no_next() {
        assert_eq!(Power { profile: BALANCED.into(), all: vec![BALANCED.into()] }.next(), None);
        assert_eq!(Power { profile: "odd".into(), ..power("") }.next(), None);
        assert_eq!((power("power-saver").name(), power("balanced").balanced()), ("saver", true));
    }
}

//! The power profile: power-profiles-daemon on the system bus, and how long
//! the battery would last in each.

use crate::sysbus::{self, BusError, Call, Follower, PROPERTIES, Props, Stop, SystemBus};
use crate::vitals::sysfs::Battery;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;
use zbus::Address;
use zbus::zvariant::{Array, Dict, Value};

const SERVICE: &str = "org.freedesktop.UPower.PowerProfiles";
const PATH: &str = "/org/freedesktop/UPower/PowerProfiles";
pub const SAVER: &str = "power-saver";
pub const PERFORMANCE: &str = "performance";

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

    /// What the design calls a profile.
    pub fn word(profile: &str) -> String {
        if profile == SAVER { "saver".into() } else { profile.replace('-', " ") }
    }

    pub fn profiles(&self) -> &[String] {
        &self.all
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

/// The profile now, and again after every change, also one made elsewhere.
/// `None` while nobody serves it.
pub struct PowerReader(Follower, bool);

impl PowerReader {
    pub fn connect() -> Result<Self, BusError> {
        let (builder, socket) = sysbus::builder(Address::system()?)?;
        let conn = builder.method_timeout(Duration::from_secs(5)).max_queued(64).build()?;
        Ok(Self(Follower::one(conn, socket, SERVICE, PATH)?, true))
    }

    pub fn stop(&self) -> Stop {
        self.0.stop()
    }
}

impl Iterator for PowerReader {
    type Item = Result<Option<Power>, BusError>;

    fn next(&mut self) -> Option<Self::Item> {
        if !std::mem::take(&mut self.1) && let Err(e) = self.0.step()? {
            return Some(Err(e));
        }
        Some(Ok(self.0.objects.props(PATH, SERVICE).and_then(Power::of)))
    }
}

/// What this machine draws from its battery in each profile, in watts.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Drain {
    watts: BTreeMap<String, f32>,
    /// As in the file.
    kept: BTreeMap<String, f32>,
}

impl Drain {
    /// `None` when there is no place for it.
    pub fn path() -> Option<PathBuf> {
        Some(crate::config::state_dir()?.join("power.json"))
    }

    /// Empty when the file is missing or broken. Blocking.
    pub fn load(path: &std::path::Path) -> Self {
        let watts: BTreeMap<String, f32> = std::fs::read_to_string(path).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
        Self { kept: watts.clone(), watts }
    }

    /// One more reading. A slow average: about the last ten count.
    pub(crate) fn learn(&mut self, profile: &str, watts: f32) {
        // A driver that says nothing says zero.
        if watts < 0.1 {
            return;
        }
        let average = self.watts.entry(profile.into()).or_insert(watts);
        *average += (watts - *average) * 0.1;
    }

    /// The new text of the file once it is worth writing: a number is new, or
    /// moved by a twentieth.
    pub fn news(&mut self) -> Option<String> {
        let near = |(name, now): (&String, &f32)| self.kept.get(name).is_some_and(|was| (now - was).abs() < was * 0.05);
        if self.watts.iter().all(near) {
            return None;
        }
        self.kept = self.watts.clone();
        serde_json::to_string(&self.kept).ok()
    }

    /// `about 2 h 5 min`, if this machine has run in this profile before and
    /// is running down now.
    /// `now` is whether this profile is on: what it draws needs no memory.
    pub(crate) fn lasts(&self, profile: &str, now: bool, battery: Option<&Battery>) -> Option<String> {
        Some(format!("about {}", crate::system::text::duration(self.minutes(profile, now, battery)? * 60)))
    }

    pub(crate) fn minutes(&self, profile: &str, now: bool, battery: Option<&Battery>) -> Option<u64> {
        let battery = battery.filter(|b| b.status.as_deref() == Some("discharging"))?;
        let watts = battery.watts?;
        let draws = self.watts.get(profile).copied().or(now.then_some(watts))?;
        Some((battery.hours? * f64::from(watts / draws) * 60.0).round() as u64)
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
    fn a_time_comes_from_what_this_machine_drew_before() {
        let battery = |status: &str| Battery { percent: 50.0, charging: false, name: None, status: Some(status.into()), watts: Some(10.0), hours: Some(2.0), health: None };
        let mut d = Drain::default();
        assert_eq!((d.news(), d.lasts(SAVER, false, Some(&battery("discharging")))), (None, None), "no number, no line");
        d.learn(SAVER, 8.0);
        d.learn(PERFORMANCE, 40.0);
        d.learn(PERFORMANCE, 0.0);
        assert_eq!(d.lasts(SAVER, false, Some(&battery("discharging"))).as_deref(), Some("about 2 h 30 min"));
        assert_eq!(d.lasts(PERFORMANCE, false, Some(&battery("discharging"))).as_deref(), Some("about 30 min"));
        assert_eq!(d.lasts(SAVER, false, Some(&battery("charging"))), None);
        assert_eq!(d.lasts("balanced", false, Some(&battery("discharging"))), None);
        assert!(d.lasts("balanced", true, Some(&battery("discharging"))).is_some());
        assert_eq!(d.news().as_deref(), Some(r#"{"performance":40.0,"power-saver":8.0}"#));
        d.learn(SAVER, 9.0);
        assert_eq!(d.news(), None, "a hundredth is not worth a write");
        (0..20).for_each(|_| d.learn(SAVER, 12.0));
        assert!(d.news().is_some());
    }

    #[test]
    fn a_machine_without_profiles_says_so() {
        assert!(Power { profile: "balanced".into(), all: vec!["balanced".into()] }.to(None).unwrap().is_none());
        assert!(Power { profile: "odd".into(), all: Vec::new() }.to(None).is_err());
    }
}

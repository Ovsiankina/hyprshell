//! What Quickshell said and did about the battery: low, critical, full, a
//! sound at the plug, and to sleep before it is empty. The values and the
//! moments are Quickshell's; the cards are the shell's own notes.
//!
//! Nothing here runs on a machine without a battery ([`find`]). On one with
//! a battery UPower says when something changed, and then the kernel's own
//! file is read.

use crate::agenda::own_note;
use crate::notify::Note;
use crate::sysbus::{self, Stop};
use crate::vitals::sysfs::{self, Battery};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use zbus::Address;
use zbus::blocking::MessageIterator;

/// A new card takes the place of the last one.
pub const NOTE: u32 = u32::MAX - 5;

/// When to say something, in percent; 0 is never.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Warn {
    pub low: u32,
    pub critical: u32,
    /// The machine goes to sleep.
    pub suspend: u32,
    /// Charged enough.
    pub full: u32,
    /// With each of them, and at the plug.
    pub sound: bool,
    /// The saver profile takes over by itself; 0 leaves the profile alone.
    pub saver_below: u32,
}

impl Default for Warn {
    fn default() -> Self {
        Self { low: 25, critical: 15, suspend: 5, full: 85, sound: true, saver_below: 20 }
    }
}

/// What a new reading leads to.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Said {
    pub note: Option<Note>,
    /// The card about a low battery has no point any more.
    pub withdraw: bool,
    pub sound: Option<Vec<String>>,
    pub suspend: bool,
}

/// What was true at the last reading: only what has become true is said.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Watch(Option<Was>);

#[derive(Clone, Copy, PartialEq, Debug)]
struct Was {
    plugged: bool,
    low: bool,
    critical: bool,
    suspend: bool,
    full: bool,
}

impl Watch {
    pub fn read(&mut self, battery: &Battery, warn: &Warn, now: SystemTime) -> Said {
        let empty = battery.status.as_deref() == Some("discharging");
        let below = |percent: u32| empty && percent > 0 && battery.percent <= percent as f32;
        let is = Was {
            plugged: !empty,
            low: below(warn.low),
            critical: below(warn.critical),
            suspend: below(warn.suspend),
            full: battery.charging && warn.full > 0 && battery.percent >= warn.full as f32,
        };
        let first = self.0.is_none();
        let was = self.0.replace(is).unwrap_or(Was { plugged: is.plugged, low: false, critical: false, suspend: false, full: false });
        let note = |title: &str, body: &str, urgent| Note { urgent, critical: is.critical, transient: true, ..own_note("battery", NOTE, title.into(), body.into(), now) };
        let sleeps = match warn.suspend {
            0 => String::new(),
            percent => format!("the machine sleeps at {percent}%"),
        };
        let (note, sound) = if is.critical && !was.critical {
            (Some(note("very low battery", &sleeps, true)), Some("suspend-error"))
        } else if is.low && !was.low {
            (Some(note("low battery", "plug in the charger", true)), Some("dialog-warning"))
        } else if is.full && !was.full {
            (Some(note("battery charged", "unplug the charger", false)), Some("complete"))
        } else if is.plugged != was.plugged {
            (None, Some(if is.plugged { "power-plug" } else { "power-unplug" }))
        } else {
            (None, None)
        };
        Said {
            withdraw: note.is_none() && is.plugged != was.plugged,
            note,
            sound: sound.filter(|_| warn.sound).map(play),
            // Not a machine that has just been turned on.
            suspend: is.suspend && !was.suspend && !first,
        }
    }
}

/// As Quickshell plays it.
fn play(name: &str) -> Vec<String> {
    ["ffplay", "-nodisp", "-autoexit"].map(String::from).into_iter().chain([format!("/usr/share/sounds/freedesktop/stereo/{name}.oga")]).collect()
}

/// The machine's battery. A dry run looks into its folder of stand-ins first,
/// for `power_supply/BAT0/uevent`.
pub fn find() -> Option<PathBuf> {
    let fakes = std::env::var_os("HYPRSHELL_FAKES").filter(|_| crate::control::dry_run());
    let fake = fakes.map(|dir| PathBuf::from(dir).join("power_supply")).filter(|dir| dir.is_dir());
    sysfs::find_battery(&fake.unwrap_or_else(|| Path::new("/").join(sysfs::POWER_SUPPLY)))
}

/// The battery now, and again whenever UPower says that it changed. Blocks
/// between two of them.
pub struct BatteryReader {
    file: PathBuf,
    changes: MessageIterator,
    stop: Option<Stop>,
    first: bool,
}

/// Of all batteries together, so it changes when the first one does.
const CHANGED: &str = "type='signal',path='/org/freedesktop/UPower/devices/DisplayDevice',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged'";

impl BatteryReader {
    pub fn connect(file: PathBuf) -> zbus::Result<Self> {
        let (builder, socket) = sysbus::builder(Address::system()?)?;
        let conn = builder.method_timeout(Duration::from_secs(5)).build()?;
        let stop = sysbus::hang_up(&conn, &socket);
        let changes = MessageIterator::for_match_rule(CHANGED, &conn, Some(16))?;
        // It is started by whoever asks it something.
        let up = conn.call_method(Some("org.freedesktop.UPower"), "/org/freedesktop/UPower", Some("org.freedesktop.UPower"), "GetDisplayDevice", &());
        if let Err(e) = up {
            tracing::warn!("battery: no UPower, so nobody warns when it is low: {e}");
        }
        Ok(Self { file, changes, stop: Some(stop), first: true })
    }

    /// Ends the reader, from any thread.
    pub fn stop(&mut self) -> Option<Stop> {
        self.stop.take()
    }
}

impl Iterator for BatteryReader {
    type Item = zbus::Result<Battery>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if !std::mem::take(&mut self.first) && let Err(e) = self.changes.next()? {
                return Some(Err(e));
            }
            // Taken out while it changes: the next change may read again.
            if let Some(battery) = sysfs::read_battery(&self.file) {
                return Some(Ok(battery));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `uevent` file as the kernel writes it, read back.
    fn battery(dir: &Path, percent: u32, status: &str) -> Battery {
        let supply = dir.join("BAT0");
        std::fs::create_dir_all(&supply).unwrap();
        let text = format!("DEVTYPE=power_supply\nPOWER_SUPPLY_NAME=BAT0\nPOWER_SUPPLY_TYPE=Battery\nPOWER_SUPPLY_STATUS={status}\nPOWER_SUPPLY_CAPACITY={percent}\n");
        std::fs::write(supply.join("uevent"), text).unwrap();
        sysfs::read_battery(&sysfs::find_battery(dir).unwrap()).unwrap()
    }

    /// Title, sound, whether it sleeps, whether the card goes.
    fn run(readings: &[(u32, &str)], warn: Warn, name: &str) -> Vec<(String, String, bool, bool)> {
        let dir = std::env::temp_dir().join(format!("hyprshell-battery-{name}-{}", std::process::id()));
        let mut watch = Watch::default();
        let all = readings.iter().map(|(percent, status)| {
            let said = watch.read(&battery(&dir, *percent, status), &warn, SystemTime::UNIX_EPOCH);
            let file = said.sound.map(|argv| argv[3].rsplit('/').next().unwrap().replace(".oga", ""));
            (said.note.map(|n| n.title).unwrap_or_default(), file.unwrap_or_default(), said.suspend, said.withdraw)
        });
        let all = all.collect();
        std::fs::remove_dir_all(&dir).unwrap();
        all
    }

    fn said(title: &str, sound: &str) -> (String, String, bool, bool) {
        (title.into(), sound.into(), false, false)
    }

    #[test]
    fn each_threshold_is_said_once_on_the_way_down() {
        let down = [(26, "Discharging"), (25, "Discharging"), (24, "Discharging"), (15, "Discharging"), (6, "Discharging"), (5, "Discharging"), (4, "Discharging")];
        let nothing = said("", "");
        let sleeps = (String::new(), String::new(), true, false);
        assert_eq!(
            run(&down, Warn::default(), "down"),
            [nothing.clone(), said("low battery", "dialog-warning"), nothing.clone(), said("very low battery", "suspend-error"), nothing.clone(), sleeps, nothing]
        );
    }

    #[test]
    fn the_plug_has_a_sound_takes_the_warning_away_and_arms_it_again() {
        let plugged = [(20, "Discharging"), (20, "Charging"), (84, "Charging"), (85, "Charging"), (86, "Not charging"), (86, "Discharging"), (25, "Discharging")];
        assert_eq!(
            run(&plugged, Warn::default(), "plug"),
            [
                said("low battery", "dialog-warning"),
                (String::new(), "power-plug".into(), false, true),
                said("", ""),
                said("battery charged", "complete"),
                said("", ""),
                (String::new(), "power-unplug".into(), false, true),
                said("low battery", "dialog-warning"),
            ]
        );
    }

    #[test]
    fn a_machine_that_was_just_turned_on_is_warned_and_not_put_to_sleep() {
        assert_eq!(run(&[(3, "Discharging"), (3, "Discharging")], Warn::default(), "start"), [said("very low battery", "suspend-error"), said("", "")]);
    }

    #[test]
    fn zero_is_never_and_without_sound_it_is_quiet() {
        let off = Warn { low: 0, critical: 0, suspend: 0, full: 0, sound: false, saver_below: 0 };
        assert!(run(&[(90, "Discharging"), (1, "Discharging"), (99, "Charging")], off, "off").iter().all(|s| s.0.is_empty() && s.1.is_empty() && !s.2));
    }

    #[test]
    fn the_cards_are_urgent_and_not_kept() {
        let low = Battery { percent: 10.0, charging: false, name: None, status: Some("discharging".into()), watts: None, hours: None, health: None };
        let note = Watch::default().read(&low, &Warn::default(), SystemTime::UNIX_EPOCH).note.unwrap();
        assert!(note.urgent && note.critical && note.transient && note.id == NOTE);
        let low = Battery { percent: 20.0, ..low };
        assert!(!Watch::default().read(&low, &Warn::default(), SystemTime::UNIX_EPOCH).note.unwrap().critical, "the first warning is not red");
        assert_eq!(note.body, "the machine sleeps at 5%");
    }
}

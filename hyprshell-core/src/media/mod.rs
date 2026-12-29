//! What is playing: every MPRIS player on the session D-Bus, and the one that
//! counts, which the bar shows. Parsing and the choice are pure;
//! [`MediaReader`] is the thin blocking layer over zbus, [`order`] what a hand
//! asks of a player, [`cover`] its picture.
//!
//! The position of a track is a model: a player says where it is when asked,
//! and from there it runs by its rate. It is asked again when it starts,
//! stops, changes the track or the rate, and it says so itself when somebody
//! seeks. Nothing asks once a second.

pub mod cover;
pub mod order;
pub mod view;

pub use cover::Cover;
pub use order::Do;
pub use view::{Art, ArtOf, Deck, MusicView, PlayerView};

use crate::sysbus::{Stop, builder, hang_up};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use zbus::Address;
use zbus::blocking::{Connection, MessageIterator};
use zbus::zvariant::{OwnedValue, Value};

const PREFIX: &str = "org.mpris.MediaPlayer2.";
const ROOT_INTERFACE: &str = "org.mpris.MediaPlayer2";
const PLAYER_INTERFACE: &str = "org.mpris.MediaPlayer2.Player";
const PATH: &str = "/org/mpris/MediaPlayer2";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const DBUS: &str = "org.freedesktop.DBus";
const DBUS_PATH: &str = "/org/freedesktop/DBus";
/// A player that does not answer must not hang the reader for good.
const TIMEOUT: Duration = Duration::from_secs(2);

/// Answers to calls land in the same queue as the signals, and a full queue
/// holds up the next answer.
const QUEUE: usize = 1024;

/// The signals the reader wakes for. The first is two in one: argument 0 is
/// a player's bus name in `NameOwnerChanged` and one of the two interfaces in
/// `PropertiesChanged`.
const RULES: [&str; 2] = [
    "type='signal',arg0namespace='org.mpris.MediaPlayer2'",
    "type='signal',interface='org.mpris.MediaPlayer2.Player',member='Seeked'",
];

/// playerctld repeats whichever player was active last under its own name;
/// counting it would show that player twice.
fn is_player(bus_name: &str) -> bool {
    bus_name.starts_with(PREFIX) && bus_name != "org.mpris.MediaPlayer2.playerctld"
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Playback {
    Playing,
    Paused,
    /// Also what a player that reports no status, or an unknown one, counts as.
    #[default]
    Stopped,
}

/// What a player says it can do.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Ability {
    /// Without it, none of the others but `Raise` counts.
    Control,
    Play,
    Pause,
    Next,
    Previous,
    Seek,
    Raise,
}

const ABILITIES: [(&str, Ability); 7] = [
    ("CanControl", Ability::Control),
    ("CanPlay", Ability::Play),
    ("CanPause", Ability::Pause),
    ("CanGoNext", Ability::Next),
    ("CanGoPrevious", Ability::Previous),
    ("CanSeek", Ability::Seek),
    ("CanRaise", Ability::Raise),
];

/// One player. `None` fields are ones it did not give.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Media {
    /// Its bus name: names it in an order, never shown.
    pub key: String,
    /// `firefox` for `org.mpris.MediaPlayer2.firefox.instance_1_31`.
    pub player: String,
    /// What it calls itself: `Mozilla Firefox`.
    pub identity: Option<String>,
    pub status: Playback,
    pub title: Option<String>,
    /// Several artists are joined with `, `.
    pub artist: Option<String>,
    pub album: Option<String>,
    /// `None` for a stream too.
    pub length: Option<Duration>,
    pub cover: Option<Cover>,
    /// The track's own name, for a seek.
    id: Option<String>,
    abilities: BTreeSet<Ability>,
    /// 1 is the usual speed.
    rate: Option<f64>,
    /// Where the track was, and when.
    known: Option<(Duration, Instant)>,
}

impl Media {
    /// Where the track is at `now`.
    pub fn position(&self, now: Instant) -> Option<Duration> {
        let (at, since) = self.known?;
        let ran = match self.status {
            Playback::Playing => now.saturating_duration_since(since).as_secs_f64() * self.speed(),
            _ => 0.0,
        };
        let at = Duration::try_from_secs_f64((at.as_secs_f64() + ran).max(0.0)).unwrap_or(at);
        Some(self.length.map_or(at, |length| at.min(length)))
    }

    fn speed(&self) -> f64 {
        self.rate.filter(|r| r.is_finite() && *r != 0.0).unwrap_or(1.0)
    }

    /// How long until the position is on another second. `None` while it stands.
    pub fn next_second(&self, now: Instant) -> Option<Duration> {
        let at = self.position(now)?;
        if self.status != Playback::Playing || self.speed() < 0.0 || self.length.is_some_and(|length| at >= length) {
            return None;
        }
        let left = 1.0 - f64::from(at.subsec_nanos()) / 1e9;
        // A little later than the edge, not a little before it.
        Some(Duration::try_from_secs_f64(left / self.speed()).ok()? + Duration::from_millis(1))
    }
}

/// The properties of one `GetAll` reply or `PropertiesChanged` signal that
/// the shell uses. A field is `None` when the map did not carry it.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Changes {
    pub status: Option<Playback>,
    /// `Metadata` always arrives whole, so it replaces all of it.
    pub track: Option<Track>,
    pub rate: Option<f64>,
    pub position: Option<Duration>,
    pub abilities: Vec<(Ability, bool)>,
    pub identity: Option<String>,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Track {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub length: Option<Duration>,
    pub cover: Option<Cover>,
    pub id: Option<String>,
}

/// The short name of a player from its bus name; `None` for a name that is
/// not an MPRIS player.
pub fn player_name(bus_name: &str) -> Option<&str> {
    bus_name.strip_prefix(PREFIX)?.split('.').next().filter(|s| !s.is_empty())
}

/// A string, an object path, or a list of strings joined with `, `. `None`
/// when it is empty or something else.
fn text(value: &Value) -> Option<String> {
    let s = match value {
        Value::Value(inner) => return text(inner),
        Value::Str(s) => s.trim().to_string(),
        Value::ObjectPath(path) => path.to_string(),
        Value::Array(list) => list.iter().filter_map(text).collect::<Vec<_>>().join(", "),
        _ => return None,
    };
    (!s.is_empty()).then_some(s)
}

/// Microseconds, in whatever number a player puts them.
fn micros(value: &Value) -> Option<Duration> {
    let us = match value {
        Value::Value(inner) => return micros(inner),
        Value::I64(n) => u64::try_from(*n).ok()?,
        Value::U64(n) => *n,
        Value::I32(n) => u64::try_from(*n).ok()?,
        Value::U32(n) => u64::from(*n),
        Value::F64(n) if *n >= 0.0 => *n as u64,
        _ => return None,
    };
    // Some say `i64::MAX` for a stream.
    (us < i64::MAX as u64 / 2).then(|| Duration::from_micros(us))
}

/// Pick what the shell uses out of an `a{sv}` of either interface.
pub fn parse_properties(props: &HashMap<String, OwnedValue>) -> Changes {
    let status = props.get("PlaybackStatus").and_then(|v| match &**v {
        Value::Str(s) => Some(match s.as_str() {
            "Playing" => Playback::Playing,
            "Paused" => Playback::Paused,
            _ => Playback::Stopped,
        }),
        _ => None,
    });
    let track = props.get("Metadata").and_then(|v| match &**v {
        Value::Dict(metadata) => {
            let value = |name: &str| metadata.iter().find(|(k, _)| matches!(k, Value::Str(k) if k.as_str() == name)).map(|(_, v)| v);
            let field = |name: &str| value(name).and_then(text);
            Some(Track {
                title: field("xesam:title"),
                artist: field("xesam:artist"),
                album: field("xesam:album"),
                length: value("mpris:length").and_then(micros).filter(|l| !l.is_zero()),
                cover: field("mpris:artUrl").and_then(|url| Cover::read(&url)),
                id: field("mpris:trackid").filter(|id| id != "/org/mpris/MediaPlayer2/TrackList/NoTrack"),
            })
        }
        _ => None,
    });
    let abilities = ABILITIES.iter().filter_map(|(name, ability)| match props.get(*name).map(|v| &**v) {
        Some(Value::Bool(can)) => Some((*ability, *can)),
        _ => None,
    });
    Changes {
        status,
        track,
        rate: props.get("Rate").and_then(|v| if let Value::F64(rate) = **v { Some(rate) } else { None }),
        position: props.get("Position").and_then(|v| micros(v)),
        abilities: abilities.collect(),
        identity: props.get("Identity").and_then(|v| text(v)),
    }
}

/// Every player, and which one counts.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Playing {
    /// By bus name.
    pub players: Vec<Media>,
    current: Option<usize>,
}

impl Playing {
    /// The player the bar shows and an order without a name is for. A playing
    /// player wins, then a paused one; among equals, the most recently changed.
    pub fn current(&self) -> Option<&Media> {
        self.players.get(self.current?)
    }

    /// The player with this key; without one, the current.
    pub fn find(&self, key: Option<&str>) -> Option<&Media> {
        match key {
            Some(key) => self.players.iter().find(|m| m.key == key),
            None => self.current(),
        }
    }

    /// The players without the ones that play what another one plays: a
    /// browser shows up twice when an extension speaks for it. The current one
    /// stands for the others, so that the bar and a list agree; else the first
    /// with a cover.
    pub fn listed<'a>(&'a self, now: Instant) -> Vec<&'a Media> {
        let mut groups: Vec<Vec<&'a Media>> = Vec::new();
        for media in &self.players {
            match groups.iter_mut().find(|group| same(group[0], media, now)) {
                Some(group) => group.push(media),
                None => groups.push(vec![media]),
            }
        }
        let current = self.current().map(|m| &m.key);
        let best = |group: Vec<&'a Media>| {
            let one = group.iter().find(|m| current == Some(&m.key)).or_else(|| group.iter().find(|m| m.cover.is_some()));
            *one.unwrap_or(&group[0])
        };
        groups.into_iter().map(best).collect()
    }
}

/// Two players of one track: the title of one holds the other's, or one has no
/// title and both are at the same place. Two lengths that differ are two tracks.
fn same(a: &Media, b: &Media, now: Instant) -> bool {
    let close = |a: Option<Duration>, b: Option<Duration>| Some(a?.abs_diff(b?) <= Duration::from_secs(2));
    let length = close(a.length, b.length);
    match (&a.title, &b.title) {
        (Some(x), Some(y)) => (x.contains(y.as_str()) || y.contains(x.as_str())) && length != Some(false),
        _ => length == Some(true) && close(a.position(now), b.position(now)) == Some(true),
    }
}

/// Every player on the bus as it was heard of, by bus name.
#[derive(Clone, Debug, Default)]
pub struct Players {
    players: BTreeMap<String, Player>,
    /// Counts changes, so "most recently changed" needs no clock.
    changes: u64,
    /// What `take_change` returned last.
    reported: Option<Playing>,
}

#[derive(Clone, Debug, Default)]
struct Player {
    media: Media,
    changed: u64,
}

impl Players {
    /// Merge what a player reported; a player not seen before is added.
    /// Only a change of status, title or artist makes it the most recent.
    /// True when it has to be asked where it is now.
    pub fn apply(&mut self, bus_name: &str, changes: Changes) -> bool {
        self.apply_at(bus_name, changes, Instant::now())
    }

    fn apply_at(&mut self, bus_name: &str, changes: Changes, now: Instant) -> bool {
        let new = !self.players.contains_key(bus_name);
        let player = self.players.entry(bus_name.to_string()).or_default();
        let media = &mut player.media;
        if new {
            media.key = bus_name.into();
            media.player = player_name(bus_name).unwrap_or(bus_name).into();
        }
        let status = changes.status.is_some_and(|s| s != media.status);
        let track = changes.track.as_ref().is_some_and(|t| (&t.title, &t.artist) != (&media.title, &media.artist));
        let other = track || changes.track.as_ref().is_some_and(|t| t.id != media.id);
        let moved = status || other || changes.rate.is_some_and(|r| Some(r) != media.rate);
        if moved {
            // As far as it came until now, should it not say.
            media.known = media.position(now).filter(|_| !other).map(|at| (at, now));
        }
        if let Some(at) = changes.position {
            media.known = Some((at, now));
        }
        media.status = changes.status.unwrap_or(media.status);
        media.rate = changes.rate.or(media.rate);
        media.identity = changes.identity.or(media.identity.take());
        if let Some(track) = changes.track {
            (media.title, media.artist, media.album) = (track.title, track.artist, track.album);
            (media.length, media.cover, media.id) = (track.length, track.cover, track.id);
        }
        for (ability, can) in changes.abilities {
            if can { media.abilities.insert(ability) } else { media.abilities.remove(&ability) };
        }
        if new || status || track {
            self.changes += 1;
            player.changed = self.changes;
        }
        moved && changes.position.is_none()
    }

    pub fn remove(&mut self, bus_name: &str) {
        self.players.remove(bus_name);
    }

    /// Among equals it wins, until another one changes.
    fn prefer(&mut self, bus_name: &str) {
        if let Some(player) = self.players.get_mut(bus_name) {
            self.changes += 1;
            player.changed = self.changes;
        }
    }

    /// What is playing if it is not what the last call returned, so a caller
    /// reports only changes. The first call always returns a value.
    pub fn take_change(&mut self) -> Option<Playing> {
        let now = self.playing();
        if self.reported.as_ref() == Some(&now) {
            return None;
        }
        self.reported = Some(now.clone());
        Some(now)
    }

    pub fn playing(&self) -> Playing {
        let rank = |s| match s {
            Playback::Playing => 2,
            Playback::Paused => 1,
            Playback::Stopped => 0,
        };
        let plasma = self.players.keys().any(|name| name.starts_with("org.mpris.MediaPlayer2.plasma-browser-integration"));
        let real: Vec<&Player> = self.players.iter().filter(|(name, _)| !doubled(name, plasma)).map(|(_, p)| p).collect();
        let current = real.iter().enumerate().max_by_key(|(_, p)| (rank(p.media.status), p.changed)).map(|(i, _)| i);
        Playing { players: real.into_iter().map(|p| p.media.clone()).collect(), current }
    }
}

/// Another name on the bus speaks for the same player: Plasma's extension for
/// the browser it is in, and an mpd bridge for mpd.
fn doubled(bus_name: &str, plasma: bool) -> bool {
    match bus_name.strip_prefix(PREFIX) {
        Some(name) => plasma && (name.starts_with("firefox") || name.starts_with("chromium")) || name.ends_with(".mpd"),
        None => false,
    }
}

/// A signal the reader acts on.
#[derive(Clone, PartialEq, Debug)]
#[allow(clippy::large_enum_variant)] // Made one at a time and used at once.
enum Signal {
    /// `NameOwnerChanged` for a player's bus name. `owner` is the unique
    /// name (`:1.42`) that took it, `None` when the player left.
    Owner { name: String, owner: Option<String> },
    /// `PropertiesChanged` of either interface, or `Seeked`. Signals carry
    /// the unique name of their sender, never the bus name.
    Properties {
        sender: String,
        changes: Changes,
        /// The player named something the shell uses without its value.
        refetch: bool,
    },
}

impl Signal {
    fn decode(msg: &zbus::Message) -> Option<Signal> {
        let header = msg.header();
        let body = msg.body();
        let sender = || header.sender().map(|s| s.to_string()).unwrap_or_default();
        match (header.interface()?.as_str(), header.member()?.as_str()) {
            (DBUS, "NameOwnerChanged") => {
                let (name, _old, new): (String, String, String) = body.deserialize().ok()?;
                is_player(&name).then(|| Signal::Owner { name, owner: (!new.is_empty()).then_some(new) })
            }
            (PROPERTIES, "PropertiesChanged") => {
                let (interface, changed, invalidated): (String, HashMap<String, OwnedValue>, Vec<String>) =
                    body.deserialize().ok()?;
                let used = |p: &String| {
                    ["PlaybackStatus", "Metadata", "Rate", "Identity"].contains(&p.as_str()) || ABILITIES.iter().any(|(name, _)| name == p)
                };
                (interface == PLAYER_INTERFACE || interface == ROOT_INTERFACE).then(|| Signal::Properties {
                    sender: sender(),
                    changes: parse_properties(&changed),
                    refetch: invalidated.iter().any(used),
                })
            }
            (PLAYER_INTERFACE, "Seeked") => {
                let position = Duration::from_micros(u64::try_from(body.deserialize::<i64>().ok()?).ok()?);
                Some(Signal::Properties {
                    sender: sender(),
                    changes: Changes { position: Some(position), ..Changes::default() },
                    refetch: false,
                })
            }
            _ => None,
        }
    }
}

/// Which player the bar shows, beside Hyprland's sockets. The lock is a
/// process of its own, and of two players that both play, or both rest, it
/// cannot see which one changed last.
fn note() -> Option<PathBuf> {
    Some(crate::hypr::instance_dir().ok()?.join(".hyprshell.player"))
}

pub fn remember(player: &str) {
    let Some(path) = note() else { return };
    if let Err(e) = std::fs::write(&path, player) {
        tracing::warn!("{}: {e}", path.display());
    }
}

/// The one that was remembered last in this session of Hyprland.
pub fn remembered() -> Option<String> {
    std::fs::read_to_string(note()?).ok()
}

#[derive(Debug, thiserror::Error)]
#[error("session d-bus: {0}")]
pub struct MediaError(#[from] zbus::Error);

/// Blocking reader of what is playing. Iterate it on its own plain thread:
/// the first item is the state at connect, then one item per change of a
/// player. It sleeps in between; nothing is polled.
pub struct MediaReader {
    conn: Connection,
    socket: Option<UnixStream>,
    messages: MessageIterator,
    players: Players,
    /// Unique name (`:1.42`) to the player's bus name.
    owners: HashMap<String, String>,
}

impl MediaReader {
    pub fn connect() -> Result<Self, MediaError> {
        let (builder, socket) = builder(Address::session()?)?;
        Ok(Self { socket, ..Self::over(builder.method_timeout(TIMEOUT).max_queued(QUEUE).build()?)? })
    }

    /// Begins with the player the bar shows: see [`remember`].
    pub fn preferring(mut self, last: Option<&str>) -> Self {
        if let Some(last) = last {
            self.players.prefer(last);
        }
        self
    }

    /// Dropping it ends the reader, also one that blocks.
    pub fn stop(&self) -> Stop {
        hang_up(&self.conn, &self.socket)
    }

    fn over(conn: Connection) -> Result<Self, MediaError> {
        // Subscribe before listing, so a player that starts in between is
        // not missed.
        let messages = MessageIterator::from(&conn);
        let mut reader = Self { conn, socket: None, messages, players: Players::default(), owners: HashMap::new() };
        for rule in RULES {
            reader.call::<_, ()>(DBUS, DBUS_PATH, DBUS, "AddMatch", &(rule,))?;
        }
        // ListNames holds running names only. Never call a name that is not
        // in it: that would start an activatable service such as playerctld.
        let names: Vec<String> = reader.call(DBUS, DBUS_PATH, DBUS, "ListNames", &())?;
        for name in names.iter().filter(|n| is_player(n)) {
            match reader.call::<_, String>(DBUS, DBUS_PATH, DBUS, "GetNameOwner", &(name.as_str(),)) {
                Ok(owner) => reader.add(name, owner),
                Err(e) => tracing::debug!("{name} left while listing players: {e}"),
            }
        }
        Ok(reader)
    }

    fn call<B, R>(&self, destination: &str, path: &str, interface: &str, method: &str, body: &B) -> Result<R, MediaError>
    where
        B: serde::Serialize + zbus::zvariant::DynamicType,
        R: serde::de::DeserializeOwned + zbus::zvariant::Type,
    {
        let reply = self.conn.call_method(Some(destination), path, Some(interface), method, body)?;
        Ok(reply.body().deserialize()?)
    }

    /// Remember who owns the name and read the player's state once.
    fn add(&mut self, name: &str, owner: String) {
        // A name that moved to another connection leaves its old owner.
        self.owners.retain(|_, n| n != name);
        self.owners.insert(owner, name.to_string());
        self.fetch(name);
    }

    fn fetch(&mut self, name: &str) {
        // One that does not answer to the first would only wait again; its
        // next PropertiesChanged adds it.
        if self.read(name, PLAYER_INTERFACE) {
            self.read(name, ROOT_INTERFACE);
        }
    }

    fn read(&mut self, name: &str, interface: &str) -> bool {
        match self.call::<_, HashMap<String, OwnedValue>>(name, PATH, PROPERTIES, "GetAll", &(interface,)) {
            Ok(props) => {
                self.players.apply(name, parse_properties(&props));
                true
            }
            Err(e) => {
                tracing::debug!("cannot read the properties of {name}: {e}");
                false
            }
        }
    }

    fn handle(&mut self, signal: Signal) {
        match signal {
            Signal::Owner { name, owner: Some(owner) } => self.add(&name, owner),
            Signal::Owner { name, owner: None } => {
                self.players.remove(&name);
                self.owners.retain(|_, n| *n != name);
            }
            Signal::Properties { sender, changes, refetch } => {
                let Some(name) = self.owners.get(&sender).cloned() else { return };
                if refetch {
                    self.fetch(&name);
                } else if self.players.apply(&name, changes) {
                    // No signal carries the position but `Seeked`. All of it,
                    // because not every player says what it can do now.
                    self.read(&name, PLAYER_INTERFACE);
                }
            }
        }
    }
}

impl Iterator for MediaReader {
    type Item = Result<Playing, MediaError>;

    /// Ends when the bus closes the connection.
    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let Some(now) = self.players.take_change() {
                return Some(Ok(now));
            }
            match self.messages.next()? {
                Ok(msg) => {
                    if let Some(signal) = Signal::decode(&msg) {
                        self.handle(signal);
                    }
                }
                Err(e) => return Some(Err(e.into())),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::zvariant::{ObjectPath, Str};

    const S: Duration = Duration::from_secs(1);

    /// One `{"type": .., "data": ..}` of `busctl --json=short` as the value
    /// zbus hands over for it.
    fn value(v: &serde_json::Value) -> Value<'static> {
        let data = &v["data"];
        let string = |d: &serde_json::Value| d.as_str().unwrap().to_string();
        match v["type"].as_str().unwrap() {
            "s" => Value::from(string(data)),
            "o" => Value::from(ObjectPath::try_from(string(data)).unwrap()),
            "as" => Value::from(data.as_array().unwrap().iter().map(string).collect::<Vec<_>>()),
            "x" => Value::from(data.as_i64().unwrap()),
            "d" => Value::from(data.as_f64().unwrap()),
            "b" => Value::from(data.as_bool().unwrap()),
            "a{sv}" => {
                let map: HashMap<Str<'static>, Value<'static>> =
                    data.as_object().unwrap().iter().map(|(k, v)| (Str::from(k.clone()), value(v))).collect();
                Value::from(map)
            }
            other => panic!("fixture type {other} is not handled"),
        }
    }

    /// The reply to `busctl --user --json=short call <player>
    /// /org/mpris/MediaPlayer2 org.freedesktop.DBus.Properties GetAll s
    /// org.mpris.MediaPlayer2.Player`.
    fn props(json: &str) -> HashMap<String, OwnedValue> {
        let reply: serde_json::Value = serde_json::from_str(json).unwrap();
        reply["data"][0]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), OwnedValue::try_from(value(v)).unwrap()))
            .collect()
    }

    /// A browser with a paused video, captured here on 2026-12-28. Title and
    /// url replaced. Its artist is one empty string.
    const FIREFOX_PAUSED: &str = include_str!("../../fixtures/mpris/firefox-paused.json");
    /// The same reply edited by hand: playing, two artists.
    const TWO_ARTISTS: &str = include_str!("../../fixtures/mpris/playing-two-artists.json");
    /// What a `PropertiesChanged` carries when only the status changes.
    const STATUS_ONLY: &str = r#"{"type":"a{sv}","data":[{"PlaybackStatus":{"type":"s","data":"Playing"}}]}"#;

    fn track(title: &str) -> Option<Track> {
        Some(Track { title: Some(title.into()), artist: None, ..Track::default() })
    }

    fn change(status: Playback, title: &str) -> Changes {
        Changes { status: Some(status), track: track(title), ..Changes::default() }
    }

    const A: &str = "org.mpris.MediaPlayer2.firefox.instance_1_31";
    const B: &str = "org.mpris.MediaPlayer2.mpv";

    #[test]
    fn player_name_is_the_part_after_the_prefix() {
        assert_eq!(player_name(A), Some("firefox"));
        assert_eq!(player_name(B), Some("mpv"));
        assert_eq!(player_name("org.freedesktop.Notifications"), None);
        assert_eq!(player_name("org.mpris.MediaPlayer2."), None);
    }

    #[test]
    fn parses_a_real_reply_and_an_empty_artist_is_none() {
        let read = parse_properties(&props(FIREFOX_PAUSED));
        let track = Track {
            title: Some("recording".into()),
            length: Some(11 * S),
            id: Some("/org/mpris/MediaPlayer2/firefox".into()),
            ..Track::default()
        };
        assert_eq!((read.status, read.track, read.position), (Some(Playback::Paused), Some(track), Some(5 * S)));
        assert!(read.abilities.contains(&(Ability::Seek, true)) && read.abilities.contains(&(Ability::Next, false)));
    }

    #[test]
    fn joins_several_artists() {
        let track = parse_properties(&props(TWO_ARTISTS)).track.unwrap();
        assert_eq!((track.title.as_deref(), track.artist.as_deref()), (Some("a song"), Some("one, two")));
    }

    #[test]
    fn a_signal_with_only_the_status_leaves_the_track_alone() {
        assert_eq!(parse_properties(&props(STATUS_ONLY)), Changes { status: Some(Playback::Playing), ..Changes::default() });
    }

    #[test]
    fn a_track_is_read_whatever_types_a_player_sends() {
        let json = r#"{"type":"a{sv}","data":[{"Metadata":{"type":"a{sv}","data":{
            "xesam:title":{"type":"s","data":"  a song \n"},"xesam:artist":{"type":"s","data":"one"},
            "xesam:album":{"type":"s","data":"an album"},"mpris:length":{"type":"d","data":2000000.0},
            "mpris:trackid":{"type":"s","data":"spotify:track:1"},"mpris:artUrl":{"type":"s","data":"https://x/a"}}}}]}"#;
        let track = Track {
            title: Some("a song".into()),
            artist: Some("one".into()),
            album: Some("an album".into()),
            length: Some(2 * S),
            cover: Some(Cover::Remote("https://x/a".into())),
            id: Some("spotify:track:1".into()),
        };
        assert_eq!(parse_properties(&props(json)), Changes { track: Some(track), ..Changes::default() });
        // A stream: some send nothing, some zero, some the largest number.
        for length in ["0", "-1", "9223372036854775807"] {
            let json = format!(r#"{{"type":"a{{sv}}","data":[{{"Metadata":{{"type":"a{{sv}}","data":{{"mpris:length":{{"type":"x","data":{length}}}}}}}}}]}}"#);
            assert_eq!(parse_properties(&props(&json)).track, Some(Track::default()), "{length}");
        }
    }

    #[test]
    fn wrong_types_and_unknown_status_do_not_panic() {
        let json = r#"{"type":"a{sv}","data":[{"PlaybackStatus":{"type":"s","data":"Buffering"},
            "Metadata":{"type":"x","data":3},"Volume":{"type":"d","data":1.0},"Rate":{"type":"s","data":"fast"}}]}"#;
        assert_eq!(parse_properties(&props(json)), Changes { status: Some(Playback::Stopped), ..Changes::default() });
        assert_eq!(parse_properties(&HashMap::new()), Changes::default());
    }

    fn name_owner_changed(name: &str, old: &str, new: &str) -> zbus::Message {
        zbus::Message::signal("/org/freedesktop/DBus", "org.freedesktop.DBus", "NameOwnerChanged")
            .unwrap()
            .sender("org.freedesktop.DBus")
            .unwrap()
            .build(&(name, old, new))
            .unwrap()
    }

    fn properties_changed(interface: &str, changed: &str, invalidated: &[&str]) -> zbus::Message {
        zbus::Message::signal("/org/mpris/MediaPlayer2", "org.freedesktop.DBus.Properties", "PropertiesChanged")
            .unwrap()
            .sender(":1.42")
            .unwrap()
            .build(&(interface, props(changed), invalidated))
            .unwrap()
    }

    #[test]
    fn decodes_a_player_arriving_and_leaving() {
        assert_eq!(
            Signal::decode(&name_owner_changed(B, "", ":1.42")),
            Some(Signal::Owner { name: B.into(), owner: Some(":1.42".into()) })
        );
        assert_eq!(
            Signal::decode(&name_owner_changed(B, ":1.42", "")),
            Some(Signal::Owner { name: B.into(), owner: None })
        );
    }

    #[test]
    fn ignores_names_that_are_not_players() {
        assert_eq!(Signal::decode(&name_owner_changed("org.freedesktop.Notifications", "", ":1.42")), None);
        assert_eq!(Signal::decode(&name_owner_changed("org.mpris.MediaPlayer2.playerctld", "", ":1.42")), None);
    }

    #[test]
    fn decodes_changed_properties_with_their_sender() {
        assert_eq!(
            Signal::decode(&properties_changed("org.mpris.MediaPlayer2.Player", STATUS_ONLY, &[])),
            Some(Signal::Properties {
                sender: ":1.42".into(),
                changes: Changes { status: Some(Playback::Playing), ..Changes::default() },
                refetch: false,
            })
        );
    }

    #[test]
    fn an_invalidated_status_or_metadata_asks_for_a_refetch() {
        let empty = r#"{"type":"a{sv}","data":[{}]}"#;
        let refetch = |invalidated: &[&str]| match Signal::decode(&properties_changed(
            "org.mpris.MediaPlayer2.Player",
            empty,
            invalidated,
        )) {
            Some(Signal::Properties { refetch, .. }) => refetch,
            other => panic!("{other:?}"),
        };
        assert!(refetch(&["Metadata"]));
        assert!(refetch(&["Volume", "PlaybackStatus"]));
        assert!(!refetch(&["Volume"]));
    }

    #[test]
    fn what_a_player_calls_itself_and_a_seek_are_heard_and_others_are_not() {
        assert!(matches!(
            Signal::decode(&properties_changed("org.mpris.MediaPlayer2", r#"{"type":"a{sv}","data":[{"Identity":{"type":"s","data":"x"}}]}"#, &[])),
            Some(Signal::Properties { changes, .. }) if changes.identity.as_deref() == Some("x")
        ));
        assert_eq!(Signal::decode(&properties_changed("org.mpris.MediaPlayer2.TrackList", STATUS_ONLY, &[])), None);
        let seeked = |to: i64| {
            let signal = zbus::Message::signal("/org/mpris/MediaPlayer2", "org.mpris.MediaPlayer2.Player", "Seeked").unwrap();
            Signal::decode(&signal.sender(":1.42").unwrap().build(&(to,)).unwrap())
        };
        let changes = Changes { position: Some(5 * S), ..Changes::default() };
        assert_eq!(seeked(5_000_000), Some(Signal::Properties { sender: ":1.42".into(), changes, refetch: false }));
        assert_eq!(seeked(-1), None);
    }

    #[test]
    fn a_change_is_reported_once() {
        let mut p = Players::default();
        // The first value is reported even with no player, so the shell
        // knows where it stands.
        assert_eq!(p.take_change(), Some(Playing::default()));
        assert_eq!(p.take_change(), None);
        p.apply(A, change(Playback::Paused, "a"));
        assert_eq!(p.take_change().unwrap().current().unwrap().title.as_deref(), Some("a"));
        p.apply(A, Changes::default());
        p.apply(A, change(Playback::Paused, "a"));
        assert_eq!(p.take_change(), None);
        p.apply(B, change(Playback::Playing, "b"));
        assert_eq!(p.take_change().unwrap().current().unwrap().player, "mpv");
        // One in the background changes: the list does, not who counts.
        p.apply(A, change(Playback::Paused, "a2"));
        let now = p.take_change().unwrap();
        assert_eq!((now.players.len(), now.current().unwrap().player.as_str()), (2, "mpv"));
        assert_eq!(now.find(Some(A)).unwrap().title.as_deref(), Some("a2"));
        assert_eq!(now.find(None), now.current());
        p.remove(B);
        p.remove(A);
        assert_eq!(p.take_change(), Some(Playing::default()));
    }

    #[test]
    fn of_two_equals_the_one_that_was_shown_before_wins_until_the_other_changes() {
        let mut p = Players::default();
        p.apply(A, change(Playback::Paused, "a"));
        p.apply(B, change(Playback::Paused, "b"));
        let title = |p: &Players| p.playing().current().unwrap().title.clone().unwrap();
        assert_eq!(title(&p), "b");
        p.prefer(A);
        p.prefer("org.mpris.MediaPlayer2.gone");
        assert_eq!(title(&p), "a");
        p.apply(B, change(Playback::Playing, "b"));
        assert_eq!(title(&p), "b");
    }

    #[test]
    fn a_position_runs_by_its_rate_and_stands_while_paused() {
        let t = Instant::now();
        let mut p = Players::default();
        let is = |p: &Players, at| p.playing().players[0].position(t + at);
        let track = Track { title: Some("a".into()), length: Some(100 * S), ..Track::default() };
        let start = Changes { status: Some(Playback::Playing), track: Some(track), position: Some(10 * S), ..Changes::default() };
        assert!(!p.apply_at(A, start, t), "it said where it is");
        assert_eq!(is(&p, 5 * S), Some(15 * S));
        // Twice the speed from here on. It has to be asked, and until it
        // answers it is where it had come to.
        assert!(p.apply_at(A, Changes { rate: Some(2.0), ..Changes::default() }, t + 5 * S));
        assert_eq!(is(&p, 10 * S), Some(25 * S));
        assert!(p.apply_at(A, parse_properties(&props(r#"{"type":"a{sv}","data":[{"PlaybackStatus":{"type":"s","data":"Paused"}}]}"#)), t + 10 * S));
        assert_eq!(is(&p, 50 * S), Some(25 * S));
        assert_eq!(p.playing().players[0].next_second(t + 50 * S), None);
        // A seek says it by itself; the end of the track is the end.
        assert!(!p.apply_at(A, Changes { position: Some(90 * S), ..Changes::default() }, t + 60 * S));
        p.apply_at(A, Changes { status: Some(Playback::Playing), ..Changes::default() }, t + 60 * S);
        assert_eq!(is(&p, 62 * S), Some(94 * S));
        assert_eq!(p.playing().players[0].next_second(t + 60 * S + S / 4), Some(S / 4 + S / 1000));
        assert_eq!((is(&p, 90 * S), p.playing().players[0].next_second(t + 90 * S)), (Some(100 * S), None));
        // Another track: the place in the last one says nothing.
        assert!(p.apply_at(A, change(Playback::Playing, "b"), t + 90 * S));
        assert_eq!(is(&p, 90 * S), None);
    }

    #[test]
    fn a_rate_that_makes_no_sense_is_the_usual_one() {
        // Firefox says 0 at times.
        for rate in [0.0, f64::NAN, f64::INFINITY] {
            let t = Instant::now();
            let m = Media { status: Playback::Playing, rate: Some(rate), known: Some((S, t)), ..Media::default() };
            assert_eq!(m.position(t + S), Some(2 * S));
        }
        let t = Instant::now();
        let back = Media { status: Playback::Playing, rate: Some(-4.0), known: Some((S, t)), ..Media::default() };
        assert_eq!((back.position(t + S), back.next_second(t)), (Some(Duration::ZERO), None));
    }

    #[test]
    fn a_player_that_speaks_for_another_one_hides_it() {
        let mut p = Players::default();
        p.apply(A, change(Playback::Playing, "a"));
        p.apply("org.mpris.MediaPlayer2.mpd", change(Playback::Paused, "m"));
        p.apply("org.mpris.MediaPlayer2.bridge.mpd", change(Playback::Playing, "m"));
        let names = |p: &Players| p.playing().players.iter().map(|m| m.player.clone()).collect::<Vec<_>>();
        assert_eq!(names(&p), ["firefox", "mpd"]);
        let plasma = "org.mpris.MediaPlayer2.plasma-browser-integration";
        p.apply(plasma, change(Playback::Paused, "a"));
        assert_eq!(names(&p), ["mpd", "plasma-browser-integration"]);
        assert_eq!(p.playing().current().unwrap().key, plasma);
    }

    #[test]
    fn one_track_in_two_players_is_listed_once() {
        let t = Instant::now();
        let m = |title: Option<&str>, length: Option<u32>, at: u32, cover: bool| Media {
            title: title.map(str::to_string),
            length: length.map(|l| l * S),
            known: Some((at * S, t)),
            cover: cover.then(|| Cover::File("/x".into())),
            ..Media::default()
        };
        let listed = |players: Vec<Media>| {
            let covers: Vec<bool> = Playing { players, current: None }.listed(t).iter().map(|m| m.cover.is_some()).collect();
            covers
        };
        // The one with a cover stands for both.
        assert_eq!(listed(vec![m(Some("song"), Some(100), 0, false), m(Some("song - site"), Some(101), 50, true)]), [true]);
        assert_eq!(listed(vec![m(Some("go"), Some(100), 0, false), m(Some("good"), Some(200), 0, true)]), [false, true]);
        assert_eq!(listed(vec![m(None, Some(100), 7, false), m(Some("x"), Some(100), 8, true)]), [true]);
        assert_eq!(listed(vec![m(None, None, 0, false), m(None, None, 0, false)]).len(), 2);
        // The current one is never hidden behind another.
        let mut players = vec![m(Some("a"), None, 0, false), m(Some("a"), None, 0, true)];
        players[0].key = "one".into();
        assert_eq!(Playing { players, current: Some(0) }.listed(t)[0].key, "one");
    }

    /// The path a player takes that was there before the shell: ListNames,
    /// GetNameOwner, GetAll. Prints what it found; compare with `busctl`.
    #[test]
    #[ignore = "reads this machine's session bus; run by hand with --ignored --nocapture"]
    fn reads_the_players_on_the_session_bus() {
        let mut reader = MediaReader::connect().unwrap();
        println!("{:?}", reader.next().unwrap().unwrap());
    }

    /// A player as far as the shell asks one, on a bus of the test's own. It
    /// does what it is told and says so as a real one does.
    struct Fake {
        playing: bool,
        track: i64,
        at: i64,
        told: std::sync::mpsc::Sender<String>,
        asked: std::sync::Arc<std::sync::atomic::AtomicU32>,
    }

    struct FakeRoot(std::sync::mpsc::Sender<String>);

    #[zbus::interface(name = "org.mpris.MediaPlayer2")]
    impl FakeRoot {
        fn raise(&self) {
            let _ = self.0.send("raise".into());
        }

        #[zbus(property)]
        fn identity(&self) -> &str {
            "Stand-in"
        }

        #[zbus(property)]
        fn can_raise(&self) -> bool {
            true
        }
    }

    impl Fake {
        fn track(&self) -> String {
            format!("/track/{}", self.track)
        }
    }

    #[zbus::interface(name = "org.mpris.MediaPlayer2.Player")]
    impl Fake {
        async fn play_pause(&mut self, #[zbus(signal_emitter)] to: zbus::object_server::SignalEmitter<'_>) {
            self.playing = !self.playing;
            let _ = self.told.send("play-pause".into());
            self.playback_status_changed(&to).await.unwrap();
        }

        async fn next(&mut self, #[zbus(signal_emitter)] to: zbus::object_server::SignalEmitter<'_>) {
            (self.track, self.at) = (self.track + 1, 0);
            let _ = self.told.send("next".into());
            self.metadata_changed(&to).await.unwrap();
        }

        async fn previous(&mut self, #[zbus(signal_emitter)] to: zbus::object_server::SignalEmitter<'_>) {
            (self.track, self.at) = (self.track - 1, 0);
            let _ = self.told.send("previous".into());
            self.metadata_changed(&to).await.unwrap();
        }

        async fn set_position(&mut self, id: ObjectPath<'_>, at: i64, #[zbus(signal_emitter)] to: zbus::object_server::SignalEmitter<'_>) {
            let _ = self.told.send(format!("{id} to {at}"));
            self.at = at;
            Self::seeked(&to, at).await.unwrap();
        }

        #[zbus(signal)]
        async fn seeked(to: &zbus::object_server::SignalEmitter<'_>, at: i64) -> zbus::Result<()>;

        #[zbus(property)]
        fn playback_status(&self) -> &str {
            if self.playing { "Playing" } else { "Paused" }
        }

        #[zbus(property)]
        fn metadata(&self) -> HashMap<String, Value<'static>> {
            let cover = std::env::var("HYPRSHELL_TEST_COVER").ok().map(|url| ("mpris:artUrl".to_string(), Value::from(url)));
            let track = [
                ("mpris:trackid".into(), Value::from(ObjectPath::try_from(self.track()).unwrap())),
                ("xesam:title".into(), Value::from(format!("song {}", self.track))),
                ("xesam:artist".into(), Value::from(vec!["one", "two"])),
                ("mpris:length".into(), Value::from(200_000_000i64)),
            ];
            track.into_iter().chain(cover).collect()
        }

        #[zbus(property(emits_changed_signal = "false"))]
        fn position(&self) -> i64 {
            self.asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            self.at
        }

        #[zbus(property)]
        fn can_control(&self) -> bool {
            true
        }

        #[zbus(property)]
        fn can_pause(&self) -> bool {
            true
        }

        #[zbus(property)]
        fn can_go_next(&self) -> bool {
            true
        }

        #[zbus(property)]
        fn can_go_previous(&self) -> bool {
            self.track > 1
        }

        #[zbus(property)]
        fn can_seek(&self) -> bool {
            true
        }
    }

    type Stand = (Connection, std::sync::mpsc::Receiver<String>, std::sync::Arc<std::sync::atomic::AtomicU32>);

    fn stand_in(address: &str, name: &str, playing: bool) -> Stand {
        let (told, orders) = std::sync::mpsc::channel();
        let asked = std::sync::Arc::default();
        let fake = Fake { playing, track: 1, at: 30_000_000, told: told.clone(), asked: std::sync::Arc::clone(&asked) };
        let bus = builder(address.parse().unwrap()).unwrap().0;
        let bus = bus.serve_at(PATH, FakeRoot(told)).unwrap().serve_at(PATH, fake).unwrap();
        let conn = bus.name(format!("{PREFIX}{name}")).unwrap().build().unwrap();
        (conn, orders, asked)
    }

    /// The whole way there and back, on a bus of its own so nothing on the
    /// desktop sees the made-up player.
    #[test]
    #[ignore = "starts a private dbus-daemon; run by hand with --ignored"]
    fn follows_and_tells_a_player_on_a_private_bus() {
        use std::sync::atomic::Ordering::SeqCst;
        let bus = crate::sysbus::testing::Bus::start();
        let open = || builder(bus.address.parse().unwrap()).unwrap().0.method_timeout(TIMEOUT).max_queued(QUEUE).build().unwrap();
        let mut reader = MediaReader::over(open()).unwrap();
        let mut next = || reader.next().unwrap().unwrap();
        assert_eq!(next(), Playing::default());

        let (player, orders, asked) = stand_in(&bus.address, "fake", false);
        // Its two interfaces are one item.
        let seen = next();
        let media = seen.current().unwrap().clone();
        assert_eq!((media.identity.as_deref(), media.title.as_deref()), (Some("Stand-in"), Some("song 1")));
        assert_eq!((media.artist.as_deref(), media.length), (Some("one, two"), Some(200 * S)));
        assert_eq!(media.position(Instant::now()), Some(30 * S));
        assert!(media.can(Do::Next) && media.can(Do::Raise) && !media.can(Do::Previous));
        assert_eq!(asked.load(SeqCst), 1);

        let tell = |media: &Media, what| {
            let call = order::call(media, what, Instant::now()).unwrap();
            order::send(bus.address.parse().unwrap(), media, call).unwrap();
        };
        tell(&media, Do::PlayPause);
        assert_eq!(orders.recv().unwrap(), "play-pause");
        let media = next().current().unwrap().clone();
        assert_eq!(media.status, Playback::Playing);
        assert_eq!(asked.load(SeqCst), 2, "asked again when it started");
        let at = media.position(Instant::now() + 2 * S).unwrap();
        assert!(at >= 32 * S && at < 33 * S, "{at:?}");

        tell(&media, Do::Seek(100 * S));
        assert_eq!(orders.recv().unwrap(), "/track/1 to 100000000");
        let media = next().current().unwrap().clone();
        assert!(media.position(Instant::now()).unwrap() >= 100 * S);
        assert_eq!(asked.load(SeqCst), 2, "a seek says where it is by itself");

        tell(&media, Do::Next);
        tell(&media, Do::Raise);
        assert_eq!((orders.recv().unwrap(), orders.recv().unwrap()), ("next".into(), "raise".into()));
        let media = next().current().unwrap().clone();
        assert_eq!(media.title.as_deref(), Some("song 2"));
        assert!(media.can(Do::Previous), "read with the position; the player does not signal it");
        assert!(media.position(Instant::now()).unwrap() < 5 * S);

        drop(player);
        assert_eq!(next(), Playing::default());
    }

    /// For a shell on a bench: `HYPRSHELL_TEST_BUS=<address of a private bus>`,
    /// two players for a minute; prints what they are told. Their cover is
    /// `HYPRSHELL_TEST_COVER`.
    #[test]
    #[ignore = "for a bench: needs HYPRSHELL_TEST_BUS"]
    fn players_for_the_bench() {
        let address = std::env::var("HYPRSHELL_TEST_BUS").expect("the address of a private bus");
        let (_one, one, asked) = stand_in(&address, "one", true);
        let (_two, two, _) = stand_in(&address, "two", false);
        let end = Instant::now() + 60 * S;
        while Instant::now() < end {
            for (name, orders) in [("one", &one), ("two", &two)] {
                while let Ok(told) = orders.try_recv() {
                    println!("{name}: {told} (asked for its position {asked:?} times)");
                }
            }
            std::thread::sleep(S / 20);
        }
    }

    #[test]
    fn no_player_is_none() {
        assert!(Players::default().playing().current().is_none());
    }

    fn current(p: &Players) -> Media {
        p.playing().current().unwrap().clone()
    }

    #[test]
    fn a_player_that_said_nothing_is_stopped_and_untitled() {
        let mut p = Players::default();
        p.apply(B, Changes::default());
        assert_eq!(current(&p), Media { key: B.into(), player: "mpv".into(), ..Media::default() });
    }

    #[test]
    fn the_playing_one_wins_over_a_more_recent_paused_one() {
        let mut p = Players::default();
        p.apply(A, change(Playback::Playing, "a"));
        p.apply(B, change(Playback::Paused, "b"));
        assert_eq!(current(&p).player, "firefox");
    }

    #[test]
    fn a_paused_one_wins_over_a_more_recent_stopped_one() {
        let mut p = Players::default();
        p.apply(A, change(Playback::Paused, "a"));
        p.apply(B, Changes::default());
        assert_eq!(current(&p).player, "firefox");
    }

    #[test]
    fn among_equals_the_most_recently_changed_wins() {
        let mut p = Players::default();
        p.apply(B, change(Playback::Paused, "b"));
        p.apply(A, change(Playback::Paused, "a"));
        assert_eq!(current(&p).player, "firefox");
        p.apply(B, Changes { track: track("b2"), ..Changes::default() });
        assert_eq!(current(&p).title.as_deref(), Some("b2"));
        p.apply(A, change(Playback::Playing, "a"));
        p.apply(B, change(Playback::Playing, "b2"));
        assert_eq!(current(&p).player, "mpv");
    }

    #[test]
    fn a_signal_that_changes_nothing_shown_does_not_make_a_player_recent() {
        let mut p = Players::default();
        p.apply(A, change(Playback::Paused, "a"));
        p.apply(B, change(Playback::Paused, "b"));
        // A volume change, or the same values again.
        p.apply(A, Changes::default());
        p.apply(A, change(Playback::Paused, "a"));
        assert_eq!(current(&p).player, "mpv");
    }

    #[test]
    fn a_status_change_keeps_the_track() {
        let mut p = Players::default();
        p.apply(A, change(Playback::Paused, "a"));
        p.apply(A, parse_properties(&props(STATUS_ONLY)));
        let now = current(&p);
        assert_eq!((now.status, now.title.as_deref()), (Playback::Playing, Some("a")));
    }

    #[test]
    fn removing_a_player_falls_back_to_the_next() {
        let mut p = Players::default();
        p.apply(A, change(Playback::Paused, "a"));
        p.apply(B, change(Playback::Playing, "b"));
        p.remove(B);
        assert_eq!(current(&p).player, "firefox");
        p.remove(A);
        p.remove(A);
        assert!(p.playing().current().is_none());
    }
}

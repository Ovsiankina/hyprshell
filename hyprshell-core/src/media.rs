//! What is playing, for the bar's media cell: MPRIS players on the session
//! D-Bus. Parsing and the choice of player are pure; [`MediaReader`] is the
//! thin blocking layer over zbus.

use crate::sysbus::{Stop, builder, hang_up};
use std::collections::{BTreeMap, HashMap};
use std::os::unix::net::UnixStream;
use std::time::Duration;
use zbus::{Address, MatchRule};
use zbus::blocking::{Connection, MessageIterator};
use zbus::zvariant::{OwnedValue, Value};

const PREFIX: &str = "org.mpris.MediaPlayer2.";
const PLAYER_INTERFACE: &str = "org.mpris.MediaPlayer2.Player";
const PATH: &str = "/org/mpris/MediaPlayer2";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const DBUS: &str = "org.freedesktop.DBus";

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

/// The player the bar shows. `None` fields are ones the player did not give.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Media {
    /// `firefox` for `org.mpris.MediaPlayer2.firefox.instance_1_31`.
    pub player: String,
    pub status: Playback,
    pub title: Option<String>,
    /// Several artists are joined with `, `.
    pub artist: Option<String>,
}

/// The properties of one `GetAll` reply or `PropertiesChanged` signal that
/// the shell uses. A field is `None` when the map did not carry it.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Changes {
    pub status: Option<Playback>,
    /// `Metadata` always arrives whole, so it replaces title and artist both.
    pub track: Option<Track>,
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Track {
    pub title: Option<String>,
    pub artist: Option<String>,
}

/// The short name of a player from its bus name; `None` for a name that is
/// not an MPRIS player.
pub fn player_name(bus_name: &str) -> Option<&str> {
    bus_name.strip_prefix(PREFIX)?.split('.').next().filter(|s| !s.is_empty())
}

/// A string, or a list of strings joined with `, `. `None` when it is empty
/// or something else.
fn text(value: &Value) -> Option<String> {
    let s = match value {
        Value::Value(inner) => return text(inner),
        Value::Str(s) => s.trim().to_string(),
        Value::Array(list) => list.iter().filter_map(text).collect::<Vec<_>>().join(", "),
        _ => return None,
    };
    (!s.is_empty()).then_some(s)
}

/// Pick `PlaybackStatus` and `Metadata` out of an `a{sv}` of the interface
/// `org.mpris.MediaPlayer2.Player`.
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
            let field = |name: &str| {
                let (_, v) = metadata.iter().find(|(k, _)| matches!(k, Value::Str(k) if k.as_str() == name))?;
                text(v)
            };
            Some(Track { title: field("xesam:title"), artist: field("xesam:artist") })
        }
        _ => None,
    });
    Changes { status, track }
}

/// Every player on the bus, by bus name, and which one counts.
#[derive(Clone, Debug, Default)]
pub struct Players {
    players: BTreeMap<String, Player>,
    /// Counts changes, so "most recently changed" needs no clock.
    changes: u64,
    /// What `take_change` returned last.
    reported: Option<Option<Media>>,
}

#[derive(Clone, Debug, Default)]
struct Player {
    status: Playback,
    track: Track,
    changed: u64,
}

impl Players {
    /// Merge what a player reported; a player not seen before is added.
    /// Only a change of status, title or artist makes it the most recent.
    pub fn apply(&mut self, bus_name: &str, changes: Changes) {
        let new = !self.players.contains_key(bus_name);
        let player = self.players.entry(bus_name.to_string()).or_default();
        let changed = changes.status.is_some_and(|s| s != player.status)
            || changes.track.as_ref().is_some_and(|t| *t != player.track);
        if let Some(status) = changes.status {
            player.status = status;
        }
        if let Some(track) = changes.track {
            player.track = track;
        }
        if new || changed {
            self.changes += 1;
            player.changed = self.changes;
        }
    }

    pub fn remove(&mut self, bus_name: &str) {
        self.players.remove(bus_name);
    }

    /// The current player if it is not what the last call returned, so a
    /// caller reports only changes. The first call always returns a value.
    pub fn take_change(&mut self) -> Option<Option<Media>> {
        let now = self.current();
        if self.reported.as_ref() == Some(&now) {
            return None;
        }
        self.reported = Some(now.clone());
        Some(now)
    }

    /// A playing player wins, then a paused one; among equals, the most
    /// recently changed.
    pub fn current(&self) -> Option<Media> {
        let rank = |s| match s {
            Playback::Playing => 2,
            Playback::Paused => 1,
            Playback::Stopped => 0,
        };
        let (name, p) = self.players.iter().max_by_key(|(_, p)| (rank(p.status), p.changed))?;
        Some(Media {
            player: player_name(name).unwrap_or(name).to_string(),
            status: p.status,
            title: p.track.title.clone(),
            artist: p.track.artist.clone(),
        })
    }
}

/// A signal the reader acts on.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Signal {
    /// `NameOwnerChanged` for a player's bus name. `owner` is the unique
    /// name (`:1.42`) that took it, `None` when the player left.
    Owner { name: String, owner: Option<String> },
    /// `PropertiesChanged` of the player interface. Signals carry the unique
    /// name of their sender, never the bus name.
    Properties {
        sender: String,
        changes: Changes,
        /// The player named status or metadata without their value.
        refetch: bool,
    },
}

impl Signal {
    fn decode(msg: &zbus::Message) -> Option<Signal> {
        let header = msg.header();
        let body = msg.body();
        match (header.interface()?.as_str(), header.member()?.as_str()) {
            (DBUS, "NameOwnerChanged") => {
                let (name, _old, new): (String, String, String) = body.deserialize().ok()?;
                is_player(&name).then(|| Signal::Owner { name, owner: (!new.is_empty()).then_some(new) })
            }
            (PROPERTIES, "PropertiesChanged") => {
                let (interface, changed, invalidated): (String, HashMap<String, OwnedValue>, Vec<String>) =
                    body.deserialize().ok()?;
                (interface == PLAYER_INTERFACE).then(|| Signal::Properties {
                    sender: header.sender().map(|s| s.to_string()).unwrap_or_default(),
                    changes: parse_properties(&changed),
                    refetch: invalidated.iter().any(|p| p == "PlaybackStatus" || p == "Metadata"),
                })
            }
            _ => None,
        }
    }
}

#[derive(Debug, thiserror::Error)]
#[error("session d-bus: {0}")]
pub struct MediaError(#[from] zbus::Error);

/// Blocking reader of what is playing. Iterate it on its own plain thread:
/// the first item is the state at connect (`None`: no player), then one item
/// per change of the player shown, its status, title or artist. It sleeps in
/// between; nothing is polled.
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
        // A player that does not answer must not hang the reader for good.
        let (builder, socket) = builder(Address::session()?)?;
        Ok(Self { socket, ..Self::over(builder.method_timeout(Duration::from_secs(2)).build()?)? })
    }

    /// Dropping it ends the reader, also one that blocks.
    pub fn stop(&self) -> Stop {
        hang_up(&self.conn, &self.socket)
    }

    fn over(conn: Connection) -> Result<Self, MediaError> {
        // One rule for both signals: arg 0 is a player's bus name in
        // NameOwnerChanged and the player interface in PropertiesChanged.
        // Subscribe before listing, so a player that starts in between is
        // not missed.
        let rule = MatchRule::builder().msg_type(zbus::message::Type::Signal).arg0ns("org.mpris.MediaPlayer2")?.build();
        let messages = MessageIterator::for_match_rule(rule, &conn, None)?;
        let mut reader = Self { conn, socket: None, messages, players: Players::default(), owners: HashMap::new() };
        // ListNames holds running names only. Never call a name that is not
        // in it: that would start an activatable service such as playerctld.
        let names: Vec<String> = reader.call(DBUS, "/org/freedesktop/DBus", DBUS, "ListNames", &())?;
        for name in names.iter().filter(|n| is_player(n)) {
            match reader.call::<_, String>(DBUS, "/org/freedesktop/DBus", DBUS, "GetNameOwner", &(name.as_str(),)) {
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
        match self.call::<_, HashMap<String, OwnedValue>>(name, PATH, PROPERTIES, "GetAll", &(PLAYER_INTERFACE,)) {
            Ok(props) => self.players.apply(name, parse_properties(&props)),
            // Its next PropertiesChanged adds it.
            Err(e) => tracing::debug!("cannot read the properties of {name}: {e}"),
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
                } else {
                    self.players.apply(&name, changes);
                }
            }
        }
    }
}

impl Iterator for MediaReader {
    type Item = Result<Option<Media>, MediaError>;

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
    const FIREFOX_PAUSED: &str = include_str!("../fixtures/mpris/firefox-paused.json");
    /// The same reply edited by hand: playing, two artists.
    const TWO_ARTISTS: &str = include_str!("../fixtures/mpris/playing-two-artists.json");
    /// What a `PropertiesChanged` carries when only the status changes.
    const STATUS_ONLY: &str = r#"{"type":"a{sv}","data":[{"PlaybackStatus":{"type":"s","data":"Playing"}}]}"#;

    fn track(title: &str) -> Option<Track> {
        Some(Track { title: Some(title.into()), artist: None })
    }

    fn change(status: Playback, title: &str) -> Changes {
        Changes { status: Some(status), track: track(title) }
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
        assert_eq!(
            parse_properties(&props(FIREFOX_PAUSED)),
            Changes { status: Some(Playback::Paused), track: track("recording") }
        );
    }

    #[test]
    fn joins_several_artists() {
        assert_eq!(
            parse_properties(&props(TWO_ARTISTS)),
            Changes {
                status: Some(Playback::Playing),
                track: Some(Track { title: Some("a song".into()), artist: Some("one, two".into()) }),
            }
        );
    }

    #[test]
    fn a_signal_with_only_the_status_leaves_the_track_alone() {
        assert_eq!(parse_properties(&props(STATUS_ONLY)), Changes { status: Some(Playback::Playing), track: None });
    }

    #[test]
    fn an_artist_sent_as_a_plain_string_is_accepted() {
        let json = r#"{"type":"a{sv}","data":[{"Metadata":{"type":"a{sv}","data":{
            "xesam:title":{"type":"s","data":"  a song \n"},"xesam:artist":{"type":"s","data":"one"}}}}]}"#;
        assert_eq!(
            parse_properties(&props(json)),
            Changes { status: None, track: Some(Track { title: Some("a song".into()), artist: Some("one".into()) }) }
        );
    }

    #[test]
    fn wrong_types_and_unknown_status_do_not_panic() {
        let json = r#"{"type":"a{sv}","data":[{"PlaybackStatus":{"type":"s","data":"Buffering"},
            "Metadata":{"type":"x","data":3},"Volume":{"type":"d","data":1.0}}]}"#;
        assert_eq!(parse_properties(&props(json)), Changes { status: Some(Playback::Stopped), track: None });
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
                changes: Changes { status: Some(Playback::Playing), track: None },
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
    fn ignores_other_interfaces_and_other_signals() {
        assert_eq!(Signal::decode(&properties_changed("org.mpris.MediaPlayer2", STATUS_ONLY, &[])), None);
        let seeked = zbus::Message::signal("/org/mpris/MediaPlayer2", "org.mpris.MediaPlayer2.Player", "Seeked")
            .unwrap()
            .sender(":1.42")
            .unwrap()
            .build(&(5_000_000i64,))
            .unwrap();
        assert_eq!(Signal::decode(&seeked), None);
    }

    #[test]
    fn a_change_is_reported_once() {
        let mut p = Players::default();
        // The first value is reported even with no player, so the shell
        // knows where it stands.
        assert_eq!(p.take_change(), Some(None));
        assert_eq!(p.take_change(), None);
        p.apply(A, change(Playback::Paused, "a"));
        assert_eq!(p.take_change().unwrap().unwrap().title.as_deref(), Some("a"));
        p.apply(A, Changes::default());
        p.apply(A, change(Playback::Paused, "a"));
        assert_eq!(p.take_change(), None);
        // A paused player in the background changes: still not what is shown.
        p.apply(B, change(Playback::Playing, "b"));
        assert!(p.take_change().is_some());
        p.apply(A, change(Playback::Paused, "a2"));
        assert_eq!(p.take_change(), None);
        p.remove(A);
        assert_eq!(p.take_change(), None);
        p.remove(B);
        assert_eq!(p.take_change(), Some(None));
    }

    /// The path a player takes that was there before the shell: ListNames,
    /// GetNameOwner, GetAll. Prints what it found; compare with `busctl`.
    #[test]
    #[ignore = "reads this machine's session bus; run by hand with --ignored --nocapture"]
    fn reads_the_players_on_the_session_bus() {
        let mut reader = MediaReader::connect().unwrap();
        println!("{:?}", reader.next().unwrap().unwrap());
    }

    struct Daemon(std::process::Child);

    impl Drop for Daemon {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    /// The signal path, on a bus of its own so nothing on the desktop sees
    /// the made-up player.
    #[test]
    #[ignore = "starts a private dbus-daemon; run by hand with --ignored"]
    fn follows_a_player_on_a_private_bus() {
        use std::io::BufRead;
        use std::process::{Command, Stdio};

        let mut daemon = Daemon(
            Command::new("dbus-daemon")
                .args(["--session", "--nofork", "--print-address"])
                .stdout(Stdio::piped())
                .spawn()
                .unwrap(),
        );
        let mut address = String::new();
        std::io::BufReader::new(daemon.0.stdout.take().unwrap()).read_line(&mut address).unwrap();
        let connect =
            || builder(address.trim().parse().unwrap()).unwrap().0.method_timeout(Duration::from_millis(300)).build().unwrap();

        let mut reader = MediaReader::over(connect()).unwrap();
        assert_eq!(reader.next().unwrap().unwrap(), None);

        // The player owns a name but serves no object, so GetAll fails and
        // only its signals describe it.
        let player = connect();
        player.request_name("org.mpris.MediaPlayer2.fake").unwrap();
        let emit = |json: &str| {
            let body = (PLAYER_INTERFACE, props(json), Vec::<String>::new());
            player.emit_signal(None::<&str>, PATH, PROPERTIES, "PropertiesChanged", &body).unwrap();
        };
        emit(TWO_ARTISTS);
        let playing = Media {
            player: "fake".into(),
            status: Playback::Playing,
            title: Some("a song".into()),
            artist: Some("one, two".into()),
        };
        assert_eq!(reader.next().unwrap().unwrap(), Some(playing.clone()));

        // The same again and a volume change are not reported; the pause is.
        emit(TWO_ARTISTS);
        emit(r#"{"type":"a{sv}","data":[{"Volume":{"type":"d","data":0.5}}]}"#);
        emit(r#"{"type":"a{sv}","data":[{"PlaybackStatus":{"type":"s","data":"Paused"}}]}"#);
        assert_eq!(reader.next().unwrap().unwrap(), Some(Media { status: Playback::Paused, ..playing }));

        drop(player);
        assert_eq!(reader.next().unwrap().unwrap(), None);
    }

    #[test]
    fn no_player_is_none() {
        assert_eq!(Players::default().current(), None);
    }

    #[test]
    fn a_new_player_is_shown_with_what_it_gave() {
        let mut p = Players::default();
        p.apply(A, parse_properties(&props(FIREFOX_PAUSED)));
        assert_eq!(
            p.current(),
            Some(Media { player: "firefox".into(), status: Playback::Paused, title: Some("recording".into()), artist: None })
        );
    }

    #[test]
    fn a_player_that_said_nothing_is_stopped_and_untitled() {
        let mut p = Players::default();
        p.apply(B, Changes::default());
        assert_eq!(p.current(), Some(Media { player: "mpv".into(), status: Playback::Stopped, title: None, artist: None }));
    }

    #[test]
    fn the_playing_one_wins_over_a_more_recent_paused_one() {
        let mut p = Players::default();
        p.apply(A, change(Playback::Playing, "a"));
        p.apply(B, change(Playback::Paused, "b"));
        assert_eq!(p.current().unwrap().player, "firefox");
    }

    #[test]
    fn a_paused_one_wins_over_a_more_recent_stopped_one() {
        let mut p = Players::default();
        p.apply(A, change(Playback::Paused, "a"));
        p.apply(B, Changes::default());
        assert_eq!(p.current().unwrap().player, "firefox");
    }

    #[test]
    fn among_equals_the_most_recently_changed_wins() {
        let mut p = Players::default();
        p.apply(B, change(Playback::Paused, "b"));
        p.apply(A, change(Playback::Paused, "a"));
        assert_eq!(p.current().unwrap().player, "firefox");
        p.apply(B, Changes { status: None, track: track("b2") });
        assert_eq!(p.current().unwrap().title.as_deref(), Some("b2"));
        p.apply(A, change(Playback::Playing, "a"));
        p.apply(B, change(Playback::Playing, "b2"));
        assert_eq!(p.current().unwrap().player, "mpv");
    }

    #[test]
    fn a_signal_that_changes_nothing_shown_does_not_make_a_player_recent() {
        let mut p = Players::default();
        p.apply(A, change(Playback::Paused, "a"));
        p.apply(B, change(Playback::Paused, "b"));
        // A volume change, or the same values again.
        p.apply(A, Changes::default());
        p.apply(A, change(Playback::Paused, "a"));
        assert_eq!(p.current().unwrap().player, "mpv");
    }

    #[test]
    fn a_status_change_keeps_the_track() {
        let mut p = Players::default();
        p.apply(A, change(Playback::Paused, "a"));
        p.apply(A, parse_properties(&props(STATUS_ONLY)));
        let now = p.current().unwrap();
        assert_eq!((now.status, now.title.as_deref()), (Playback::Playing, Some("a")));
    }

    #[test]
    fn removing_a_player_falls_back_to_the_next() {
        let mut p = Players::default();
        p.apply(A, change(Playback::Paused, "a"));
        p.apply(B, change(Playback::Playing, "b"));
        p.remove(B);
        assert_eq!(p.current().unwrap().player, "firefox");
        p.remove(A);
        p.remove(A);
        assert_eq!(p.current(), None);
    }
}

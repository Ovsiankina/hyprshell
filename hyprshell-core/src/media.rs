//! What is playing, for the bar's media cell: MPRIS players on the session
//! D-Bus. Parsing and the choice of player are pure; [`MediaReader`] is the
//! thin blocking layer over zbus.

use std::collections::{BTreeMap, HashMap};
use zbus::zvariant::{OwnedValue, Value};

const PREFIX: &str = "org.mpris.MediaPlayer2.";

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

    /// A playing player wins; among equals, the most recently changed.
    pub fn current(&self) -> Option<Media> {
        let (name, p) = self.players.iter().max_by_key(|(_, p)| (p.status == Playback::Playing, p.changed))?;
        Some(Media {
            player: player_name(name).unwrap_or(name).to_string(),
            status: p.status,
            title: p.track.title.clone(),
            artist: p.track.artist.clone(),
        })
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

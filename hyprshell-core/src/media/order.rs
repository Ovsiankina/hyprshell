//! What a hand asks of a player: a click on the bar's cell, a key through
//! `hyprshellctl media`, later the popup.

use super::{Ability, Media, MediaError, MediaReader, PATH, PLAYER_INTERFACE, ROOT_INTERFACE};
use crate::control::dry;
use crate::sysbus::builder;
use std::time::{Duration, Instant};
use zbus::Address;
use zbus::zvariant::{ObjectPath, Structure};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Do {
    PlayPause,
    Next,
    Previous,
    /// To this moment of the track.
    Seek(Duration),
    /// Show the player's window.
    Raise,
}

/// One call, without the player's name.
#[derive(PartialEq, Debug)]
pub(super) struct Call {
    interface: &'static str,
    method: &'static str,
    args: Option<Structure<'static>>,
}

/// `None` when the player says that it cannot.
pub(super) fn call(media: &Media, what: Do, now: Instant) -> Option<Call> {
    if !media.can(what) {
        return None;
    }
    let player = |method, args| Some(Call { interface: PLAYER_INTERFACE, method, args });
    match what {
        Do::PlayPause => player("PlayPause", None),
        Do::Next => player("Next", None),
        Do::Previous => player("Previous", None),
        Do::Raise => Some(Call { interface: ROOT_INTERFACE, method: "Raise", args: None }),
        Do::Seek(to) => {
            let to = media.length.map_or(to, |length| to.min(length));
            // The id says which track is meant, so a seek that comes late does
            // not move the next one. Without one, only a step can be asked for.
            match media.id.as_deref().and_then(|id| ObjectPath::try_from(id.to_string()).ok()) {
                Some(id) => player("SetPosition", Some(Structure::from((id, to.as_micros() as i64)))),
                None => {
                    let by = to.as_micros() as i64 - media.position(now)?.as_micros() as i64;
                    player("Seek", Some(Structure::from((by,))))
                }
            }
        }
    }
}

/// Blocks until the player has answered. In a dry run a player on the user's
/// own bus is told nothing.
pub fn tell(media: &Media, what: Do) -> Result<(), MediaError> {
    let Some(call) = call(media, what, Instant::now()) else {
        tracing::info!("media: {} takes no {what:?} now", media.player);
        return Ok(());
    };
    if !dry::session_allowed() {
        tracing::warn!("dry run, {} is not told: {}", media.player, call.method);
        return Ok(());
    }
    send(Address::session()?, media, call)
}

pub(super) fn send(address: Address, media: &Media, call: Call) -> Result<(), MediaError> {
    let conn = builder(address)?.0.method_timeout(super::TIMEOUT).build()?;
    let (to, interface) = (Some(media.key.as_str()), Some(call.interface));
    match &call.args {
        Some(args) => conn.call_method(to, PATH, interface, call.method, args)?,
        None => conn.call_method(to, PATH, interface, call.method, &())?,
    };
    Ok(())
}

/// The player an order without a name is for, read afresh: for a key pressed
/// while the shell is hidden and follows nothing. `last` is the one it was
/// when the shell last looked, and wins over an equal.
pub fn find(last: Option<&str>) -> Result<Option<Media>, MediaError> {
    let mut reader = MediaReader::connect()?;
    if let Some(last) = last {
        reader.players.prefer(last);
    }
    Ok(reader.players.playing().current().cloned())
}

impl Media {
    pub fn can(&self, what: Do) -> bool {
        let has = |ability| self.abilities.contains(&ability);
        match what {
            Do::Raise => has(Ability::Raise),
            _ if !has(Ability::Control) => false,
            Do::PlayPause => has(Ability::Play) || has(Ability::Pause),
            Do::Next => has(Ability::Next),
            Do::Previous => has(Ability::Previous),
            Do::Seek(_) => has(Ability::Seek),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::Playback;

    const S: Duration = Duration::from_secs(1);

    #[test]
    fn a_player_is_asked_only_for_what_it_can() {
        use Ability::*;
        let now = Instant::now();
        let with = |abilities: &[Ability]| Media { abilities: abilities.iter().copied().collect(), ..Media::default() };
        let method = |media: &Media, what| call(media, what, now).map(|c| c.method);

        let all = with(&[Control, Play, Pause, Next, Previous, Seek, Raise]);
        assert_eq!(method(&all, Do::PlayPause), Some("PlayPause"));
        assert_eq!(method(&all, Do::Next), Some("Next"));
        assert_eq!(method(&all, Do::Previous), Some("Previous"));
        assert_eq!(call(&all, Do::Raise, now).unwrap().interface, "org.mpris.MediaPlayer2");

        let radio = with(&[Control, Pause]);
        assert_eq!(method(&radio, Do::PlayPause), Some("PlayPause"));
        for what in [Do::Next, Do::Previous, Do::Seek(S), Do::Raise] {
            assert_eq!(method(&radio, what), None);
        }
        // Without control nothing else counts.
        assert_eq!(method(&with(&[Play, Next]), Do::Next), None);
        assert_eq!(method(&Media::default(), Do::PlayPause), None);
    }

    #[test]
    fn a_seek_names_the_track_or_is_a_step() {
        let now = Instant::now();
        let media = Media {
            status: Playback::Paused,
            abilities: [Ability::Control, Ability::Seek].into(),
            length: Some(100 * S),
            known: Some((30 * S, now)),
            ..Media::default()
        };
        let step = call(&media, Do::Seek(10 * S), now).unwrap();
        assert_eq!((step.method, step.args), ("Seek", Some(Structure::from((-20_000_000i64,)))));

        let named = Media { id: Some("/track/1".into()), ..media.clone() };
        let set = call(&named, Do::Seek(500 * S), now).unwrap();
        let args = Structure::from((ObjectPath::try_from("/track/1").unwrap(), 100_000_000i64));
        assert_eq!((set.method, set.args), ("SetPosition", Some(args)));

        // Some players give a name that is no path; and nobody knows where it is.
        let bad = Media { id: Some("spotify:track:1".into()), known: None, ..media };
        assert_eq!(call(&bad, Do::Seek(S), now), None);
    }
}

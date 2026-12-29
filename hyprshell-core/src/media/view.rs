//! What a list of players would show. Nothing draws it yet: the popup waits
//! for its design, so [`shown`] is false, `ViewModel::media` is `None`, no
//! cover is fetched and no timer runs for a position.
//!
//! To wire a surface: make [`shown`] return "it is open"; draw
//! `ViewModel::media`; send `Message::MediaDo(Some(player.key), Do::…)`. The
//! shell then wakes once per second of a running track, and fetches what
//! [`MediaView::wanted`] names.

use super::{Cover, Do, Media, Playback, Playing};
use crate::state::State;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Clone, PartialEq, Debug)]
pub struct MediaView {
    /// By bus name, so none changes its place when another one plays. Empty
    /// when no program can be told anything.
    pub players: Vec<PlayerView>,
    /// Covers on the web that nobody has asked for yet.
    pub wanted: Vec<String>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct PlayerView {
    /// Names it in an order. Never shown.
    pub key: String,
    /// `Mozilla Firefox`, or `firefox` when it does not say.
    pub name: String,
    pub status: Playback,
    /// The one the bar's cell shows and the keys are for.
    pub current: bool,
    /// Without what stands in brackets in front of it. `None`: untitled.
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    /// `1:23` or `1:02:03`. `None` for a player that does not say.
    pub position: Option<String>,
    /// `None` for a stream too.
    pub length: Option<String>,
    /// How much of it is over, 0 to 1, in whole seconds like `position`: so
    /// the view changes once a second and not with every message. `None`
    /// without a length.
    pub part: Option<f32>,
    /// The length itself: a slider at `x` asks for `Do::Seek(length * x)`.
    pub whole: Option<Duration>,
    /// A picture on this disk, png or jpeg by its content, not by its name.
    pub cover: Option<PathBuf>,
    pub can_play_pause: bool,
    pub can_next: bool,
    pub can_previous: bool,
    pub can_seek: bool,
    pub can_raise: bool,
}

impl PlayerView {
    /// One player as a view shows it at `now`, with the picture found for it.
    pub fn of(m: &Media, now: Instant, current: bool, cover: Option<PathBuf>) -> PlayerView {
        let position = m.position(now);
        PlayerView {
            key: m.key.clone(),
            name: m.identity.clone().unwrap_or_else(|| m.player.clone()),
            status: m.status,
            current,
            title: m.title.as_deref().map(clean).filter(|t| !t.is_empty()).map(str::to_string),
            artist: m.artist.clone(),
            album: m.album.clone(),
            position: position.map(face),
            length: m.length.map(face),
            part: position.zip(m.length).map(|(at, length)| (at.as_secs() as f32 / length.as_secs_f32()).min(1.0)),
            whole: m.length,
            cover,
            can_play_pause: m.can(Do::PlayPause),
            can_next: m.can(Do::Next),
            can_previous: m.can(Do::Previous),
            can_seek: m.can(Do::Seek(Duration::ZERO)),
            can_raise: m.can(Do::Raise),
        }
    }
}

/// Whether something on screen shows the players.
pub(crate) fn shown(_state: &State) -> bool {
    false
}

impl State {
    /// What the players say now. A cover nobody has any more is forgotten.
    pub fn set_media(&mut self, media: Playing) {
        self.media = media;
        let players = &self.media.players;
        self.covers.retain(|url, _| players.iter().any(|m| matches!(&m.cover, Some(Cover::Remote(u)) if u == url)));
    }

    fn media_now(&self) -> Instant {
        self.epoch + self.now
    }

    pub fn media_view(&self) -> MediaView {
        let now = self.media_now();
        let current = self.media.current().map(|m| &m.key);
        let listed = self.media.listed(now);
        let wanted = listed.iter().filter_map(|m| match &m.cover {
            Some(Cover::Remote(url)) if !self.covers.contains_key(url) => Some(url.clone()),
            _ => None,
        });
        let mut wanted: Vec<String> = wanted.collect();
        wanted.sort();
        wanted.dedup();
        let players = listed.into_iter().map(|m| self.player_view(m, now, current == Some(&m.key))).collect();
        MediaView { players, wanted }
    }

    fn player_view(&self, m: &Media, now: Instant, current: bool) -> PlayerView {
        let cover = match &m.cover {
            Some(Cover::File(path)) => Some(path.clone()),
            Some(Cover::Remote(url)) => self.covers.get(url).cloned().flatten(),
            None => None,
        };
        PlayerView::of(m, now, current, cover)
    }

    /// When a position is on another second, in shell time.
    pub(crate) fn media_next(&self) -> Option<Duration> {
        let now = self.media_now();
        self.media.players.iter().filter_map(|m| m.next_second(now)).min().map(|left| self.now + left)
    }
}

/// `[Official Video] a song` is `a song`, as in Quickshell.
fn clean(title: &str) -> &str {
    let mut rest = title.trim();
    for (open, close) in [('(', ')'), ('[', ']'), ('{', '}'), ('【', '】'), ('《', '》'), ('「', '」'), ('『', '』')] {
        if let Some((_, after)) = rest.strip_prefix(open).and_then(|inside| inside.split_once(close)) {
            rest = after.trim();
        }
    }
    // A title that is all brackets is one.
    if rest.is_empty() { title.trim() } else { rest }
}

fn face(time: Duration) -> String {
    let s = time.as_secs();
    let (h, m, s) = (s / 3600, s % 3600 / 60, s % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::ClockTime;
    use crate::config::Config;
    use crate::media::Ability;

    const S: Duration = Duration::from_secs(1);

    fn state(players: Vec<Media>) -> State {
        let mut state = State::new(Config::default(), ClockTime::default(), chrono::NaiveDate::default());
        state.set_media(Playing { current: (!players.is_empty()).then_some(0), players });
        state
    }

    #[test]
    fn a_player_is_shown_with_its_time_and_what_it_can() {
        let mut s = state(Vec::new());
        assert_eq!(s.media_view(), MediaView { players: vec![], wanted: vec![] });
        assert_eq!(s.media_next(), None);

        s.set_media(Playing {
            current: Some(0),
            players: vec![Media {
                key: "k".into(),
                player: "mpv".into(),
                status: Playback::Playing,
                title: Some("[Official] a song".into()),
                length: Some(3700 * S),
                abilities: [Ability::Control, Ability::Seek].into(),
                known: Some((82 * S, s.epoch)),
                ..Media::default()
            }],
        });
        s.advance(Duration::from_millis(1250));
        let view = s.media_view().players.remove(0);
        assert_eq!((view.name.as_str(), view.title.as_deref(), view.current), ("mpv", Some("a song"), true));
        assert_eq!((view.position.as_deref(), view.length.as_deref()), (Some("1:23"), Some("1:01:40")));
        assert!((view.part.unwrap() - 83.0 / 3700.0).abs() < 1e-6);
        assert_eq!((view.can_seek, view.can_next, view.can_play_pause), (true, false, false));
        let same = s.media_view();
        s.advance(Duration::from_millis(1990));
        assert_eq!(s.media_view(), same, "another view would be another frame");
        s.advance(Duration::from_millis(1250));
        // Awake again on the next second, just past it.
        assert_eq!(s.media_next(), Some(Duration::from_millis(2001)));
        s.advance(Duration::from_millis(2001));
        assert_eq!(s.media_view().players[0].position.as_deref(), Some("1:24"));
    }

    #[test]
    fn a_cover_on_the_web_is_wanted_until_it_was_asked_for() {
        let with = |url: &str| Media { cover: Some(Cover::Remote(url.into())), title: Some(url.into()), ..Media::default() };
        let mut s = state(vec![with("http://x/1"), with("http://x/2")]);
        assert_eq!(s.media_view().wanted, ["http://x/1", "http://x/2"]);
        s.covers.insert("http://x/1".into(), Some("/run/1".into()));
        s.covers.insert("http://x/2".into(), None);
        let view = s.media_view();
        assert!(view.wanted.is_empty());
        assert_eq!(view.players.iter().map(|p| p.cover.clone()).collect::<Vec<_>>(), [Some("/run/1".into()), None]);
        s.set_media(Playing::default());
        assert!(s.covers.is_empty());
    }

    #[test]
    fn nothing_is_shown_yet_so_nothing_is_fetched_or_counted() {
        let playing = Media { status: Playback::Playing, known: Some((S, Instant::now())), ..Media::default() };
        let s = state(vec![playing]);
        assert!(s.media_next().is_some());
        assert_eq!(s.view_model().media, None);
    }

    #[test]
    fn what_stands_in_brackets_in_front_is_no_title() {
        assert_eq!(clean(" (live) [HD] a song (remix)"), "a song (remix)");
        assert_eq!(clean("【東方】 a song"), "a song");
        assert_eq!(clean("(open"), "(open");
        assert_eq!(clean("[untitled]"), "[untitled]");
    }
}

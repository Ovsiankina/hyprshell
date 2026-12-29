//! What the readout above the media cell shows: one player, the bar's own
//! until a hand asks for another. The shell wakes once per second of its
//! track only while that readout is open.

use super::{Cover, Do, Media, Playback, Playing};
use crate::config::SwirlMode;
use crate::readout::{Hand, Shows};
use crate::state::State;
use crate::view::{PAINT_PERIOD, PAINT_SPEED};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// For so long a hand on the line counts for more than what the player says.
const HAND: Duration = Duration::from_secs(1);
/// One notch of the wheel, as part of the track.
const NOTCH: f32 = 0.02;

/// What a hand did with the open readout. Forgotten when it closes.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Deck {
    /// Another player than the bar's.
    player: Option<String>,
    /// One order at a time: the player gets the last place the hand named.
    busy: bool,
    next: Option<Duration>,
    /// Where the hand put the line, and until when that counts.
    hand: Option<(Duration, Duration)>,
}

impl Deck {
    pub(crate) fn held(&self) -> Option<Duration> {
        self.hand.map(|(_, until)| until)
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct MusicView {
    pub player: PlayerView,
    /// There are other players to show.
    pub more: bool,
    /// The moment of the paint that stands for a missing cover: another for
    /// every title, and it runs with the track. `None` with a cover.
    pub paint: Option<f32>,
    /// The paint moves.
    pub(crate) moves: bool,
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
    /// How much of it is over, 0 to 1, in whole seconds like `position`.
    /// `None` without a length.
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
            part: position.zip(m.length).map(|(at, length)| part(at, length)),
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

/// A cover's file and the track it is of: some players write every cover into
/// the same file.
pub type ArtOf = (PathBuf, Option<String>);

/// The small cover in the bar. The shell has its pixels.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Art {
    asked: Option<ArtOf>,
    /// The last one that was made: it stays until the next is there.
    pub shown: Option<ArtOf>,
}

impl State {
    /// The file of a player's cover, once it is on this machine.
    pub(crate) fn cover_file(&self, m: &Media) -> Option<PathBuf> {
        match m.cover.as_ref()? {
            Cover::File(path) => Some(path.clone()),
            Cover::Remote(url) => self.covers.get(url).cloned().flatten(),
        }
    }

    /// The small cover to make for the bar, once for each track.
    pub fn next_art(&mut self) -> Option<ArtOf> {
        let of = self.playing().and_then(|m| Some((self.cover_file(m)?, m.title.clone())));
        if of == self.art.asked {
            return None;
        }
        if of.is_none() {
            self.art.shown = None;
        }
        self.art.asked = of.clone();
        of
    }

    /// It is made, or cannot be. False for one that comes too late.
    pub fn art_came(&mut self, of: ArtOf, made: bool) -> bool {
        let wanted = self.art.asked.as_ref() == Some(&of);
        if wanted {
            self.art.shown = made.then_some(of);
        }
        wanted
    }

    /// What the players say now. A cover nobody has any more is forgotten.
    pub fn set_media(&mut self, media: Playing) {
        self.media = media;
        let players = &self.media.players;
        self.covers.retain(|url, _| players.iter().any(|m| matches!(&m.cover, Some(Cover::Remote(u)) if u == url)));
        self.settle_readout();
        self.settle_cd();
    }

    fn media_now(&self) -> Instant {
        self.epoch + self.now
    }

    /// The player of the bar's cell. One without a title has nothing to show.
    pub fn playing(&self) -> Option<&Media> {
        self.media.current().filter(|m| m.title.is_some())
    }

    fn deck(&self) -> Option<&Deck> {
        match &self.readout.as_ref()?.shows {
            Shows::Music(deck) => Some(deck),
            _ => None,
        }
    }

    fn deck_mut(&mut self) -> Option<&mut Deck> {
        match &mut self.readout.as_mut()?.shows {
            Shows::Music(deck) => Some(deck),
            _ => None,
        }
    }

    /// The players a hand can go through, by bus name.
    fn listed(&self) -> Vec<&Media> {
        self.media.listed(self.media_now()).into_iter().filter(|m| m.title.is_some()).collect()
    }

    /// The player in the open readout.
    fn on_deck(&self) -> Option<&Media> {
        let chosen = self.deck()?.player.as_deref();
        self.media.players.iter().find(|m| chosen == Some(m.key.as_str()) && m.title.is_some()).or_else(|| self.playing())
    }

    /// Where its track is: where a hand put it a moment ago, or what it says.
    fn deck_position(&self) -> Option<Duration> {
        let held = self.deck()?.hand.filter(|(_, until)| self.now < *until);
        held.map(|(at, _)| at).or_else(|| self.on_deck()?.position(self.media_now()))
    }

    pub(crate) fn deck_hand(&mut self, hand: Hand) -> Option<(String, Do)> {
        let player = self.on_deck()?.clone();
        let seek = |to: Duration| Some((player.key.clone(), Do::Seek(to)));
        let to = match hand {
            Hand::Do(what) => {
                self.deck_mut()?.hand = None;
                return Some((player.key, what));
            }
            Hand::Another => {
                let listed = self.listed();
                let at = listed.iter().position(|m| m.key == player.key).map_or(0, |at| (at + 1) % listed.len());
                let next = listed.get(at).map(|m| m.key.clone());
                *self.deck_mut()? = Deck { player: next, ..Deck::default() };
                return None;
            }
            Hand::Told => {
                let deck = self.deck_mut()?;
                deck.busy = deck.next.is_some();
                return seek(deck.next.take()?);
            }
            Hand::Slide(part) => player.length?.mul_f32(part.clamp(0.0, 1.0)),
            Hand::Step(steps) => {
                let (at, length) = (self.deck_position()?, player.length?);
                Duration::from_secs_f32((at.as_secs_f32() + steps * NOTCH * length.as_secs_f32()).clamp(0.0, length.as_secs_f32()))
            }
            Hand::Over(_) => return None,
        };
        if !player.can(Do::Seek(to)) {
            return None;
        }
        let until = self.now + HAND;
        let deck = self.deck_mut()?;
        deck.hand = Some((to, until));
        if std::mem::replace(&mut deck.busy, true) {
            deck.next = Some(to);
            return None;
        }
        seek(to)
    }

    pub(crate) fn music_view(&self) -> Option<MusicView> {
        let m = self.on_deck()?;
        let cover = self.cover_file(m);
        let mut player = PlayerView::of(m, self.media_now(), self.playing().is_some_and(|c| c.key == m.key), cover);
        let position = self.deck_position();
        player.position = position.map(face);
        player.part = position.zip(m.length).map(|(at, length)| part(at, length));
        let still = self.swirl_mode() == SwirlMode::Still;
        let paint = player.cover.is_none().then(|| {
            let mut seed = DefaultHasher::new();
            player.title.hash(&mut seed);
            let at = if still { 0.0 } else { position.unwrap_or_default().as_secs_f64() * PAINT_SPEED % PAINT_PERIOD };
            (at + (seed.finish() % 1000) as f64) as f32
        });
        let moves = paint.is_some() && m.status == Playback::Playing && !still;
        Some(MusicView { player, more: self.listed().len() > 1, paint, moves })
    }

    /// A cover on the web that nobody asked for yet: of the open readout, or of
    /// the bar's player, whose picture the lock shows and never fetches.
    pub(crate) fn cover_wanted(&self) -> Option<String> {
        self.on_deck().into_iter().chain(self.playing()).find_map(|m| match &m.cover {
            Some(Cover::Remote(url)) if !self.covers.contains_key(url) => Some(url.clone()),
            _ => None,
        })
    }

    /// When the open readout is on another second, in shell time.
    pub(crate) fn media_next(&self) -> Option<Duration> {
        let second = self.on_deck()?.next_second(self.media_now()).map(|left| self.now + left);
        let held = self.deck()?.held().filter(|until| *until > self.now);
        second.into_iter().chain(held).min()
    }
}

/// In whole seconds, as the position is written: so a view changes once a
/// second and not with every message.
fn part(at: Duration, length: Duration) -> f32 {
    (at.as_secs() as f32 / length.as_secs_f32()).min(1.0)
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
pub(crate) mod tests {
    use super::*;
    use crate::clock::ClockTime;
    use crate::config::Config;
    use crate::media::Ability;
    use crate::readout::{Cell, Touch};
    use crate::view::Shown;

    const S: Duration = Duration::from_secs(1);

    /// The first of them is the bar's.
    pub fn playing(players: Vec<Media>) -> Playing {
        Playing { current: (!players.is_empty()).then_some(0), players }
    }

    pub fn song(key: &str, title: &str) -> Media {
        Media {
            key: key.into(),
            player: "mpv".into(),
            title: Some(title.into()),
            length: Some(100 * S),
            abilities: [Ability::Control, Ability::Seek, Ability::Next].into(),
            ..Media::default()
        }
    }

    /// The readout is open, unless there is nothing to show.
    fn open(players: Vec<Media>) -> State {
        let config = Config::parse("[swirl]\nmode = \"panel\"").unwrap();
        let mut state = State::new(config, ClockTime::default(), chrono::NaiveDate::default());
        state.monitor_added("H1", (1920, 1080));
        state.set_media(playing(players));
        state.touch_cell("H1", Cell::Music, Touch::Enter, 0.0);
        state
    }

    fn shown(s: &State) -> MusicView {
        match s.view_model().readout.expect("a readout").shows {
            Shown::Music(m) => m,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_player_is_shown_with_its_time_and_what_it_can() {
        let mut s = open(Vec::new());
        assert!(s.view_model().readout.is_none(), "nothing plays");
        let long = |s: &State| Media {
            status: Playback::Playing,
            length: Some(3700 * S),
            abilities: [Ability::Control, Ability::Seek].into(),
            known: Some((82 * S, s.epoch)),
            ..song("k", "[Official] a song")
        };
        s.set_media(playing(vec![long(&s)]));
        assert_eq!(s.view_model().wake, None, "closed, no position is counted");
        s.touch_cell("H1", Cell::Music, Touch::Enter, 0.0);
        s.advance(Duration::from_millis(1250));
        let view = shown(&s).player;
        assert_eq!((view.name.as_str(), view.title.as_deref(), view.current), ("mpv", Some("a song"), true));
        assert_eq!((view.position.as_deref(), view.length.as_deref()), (Some("1:23"), Some("1:01:40")));
        assert!((view.part.unwrap() - 83.0 / 3700.0).abs() < 1e-6);
        assert_eq!((view.can_seek, view.can_next, view.can_play_pause), (true, false, false));
        s.advance(Duration::from_millis(1990));
        assert_eq!(shown(&s).player, view, "another view would be another frame");
        s.advance(Duration::from_millis(1250));
        // Awake again on the next second, just past it.
        assert_eq!(s.view_model().wake, Some(Duration::from_millis(2001)));
        s.advance(Duration::from_millis(2001));
        assert_eq!(shown(&s).player.position.as_deref(), Some("1:24"));
    }

    #[test]
    fn the_bars_small_cover_is_made_once_a_track_and_stays_until_the_next() {
        let with = |title: &str, cover: Option<Cover>| playing(vec![Media { cover, ..song("1", title) }]);
        let file = || Some(Cover::File("/c".into()));
        let of = |title: &str| Some((PathBuf::from("/c"), Some(title.to_string())));
        let mut s = open(vec![]);
        let art = |s: &State| s.art.shown.clone();
        s.set_media(with("a", file()));
        assert_eq!((s.next_art(), s.next_art(), art(&s)), (of("a"), None, None));
        assert!(s.art_came(of("a").unwrap(), true));
        assert_eq!(art(&s), of("a"));
        s.set_media(with("b", file()));
        assert_eq!((s.next_art(), art(&s)), (of("b"), of("a")), "the same file may be another picture");
        assert!(!s.art_came(of("a").unwrap(), true), "too late");
        assert!(s.art_came(of("b").unwrap(), false));
        assert_eq!(art(&s), None, "no picture");

        s.set_media(with("c", Some(Cover::Remote("http://x/c".into()))));
        assert_eq!(s.next_art(), None, "not fetched yet");
        s.covers.insert("http://x/c".into(), Some("/c".into()));
        assert_eq!(s.next_art(), of("c"));
        s.art_came(of("c").unwrap(), true);
        s.set_media(with("d", None));
        assert_eq!((s.next_art(), art(&s)), (None, None));
    }

    #[test]
    fn the_cover_of_the_bars_player_is_wanted_once_and_another_while_it_is_shown() {
        let with = |key: &str| Media { cover: Some(Cover::Remote(format!("http://x/{key}"))), ..song(key, key) };
        let mut s = open(vec![with("1"), with("2")]);
        assert_eq!(s.view_model().cover.as_deref(), Some("http://x/1"), "not the one nobody looks at");
        s.touch_cell("H1", Cell::Music, Touch::Leave, 0.0);
        s.advance(S);
        assert_eq!(s.view_model().cover.as_deref(), Some("http://x/1"), "the lock wants it when nothing is open");
        s.touch_cell("H1", Cell::Music, Touch::Enter, 0.0);
        s.covers.insert("http://x/1".into(), None);
        assert_eq!((s.view_model().cover, shown(&s).player.cover, shown(&s).paint.is_some()), (None, None, true), "it did not come");
        s.covers.insert("http://x/1".into(), Some("/run/1".into()));
        assert_eq!((shown(&s).player.cover, shown(&s).paint), (Some("/run/1".into()), None));
        assert_eq!(s.view_model().cover, None);
        s.readout_hand(Hand::Another);
        assert_eq!(s.view_model().cover.as_deref(), Some("http://x/2"));
        s.set_media(Playing::default());
        assert!(s.covers.is_empty());
        assert!(s.view_model().readout.is_none(), "it goes with the last player");
    }

    #[test]
    fn without_a_cover_every_title_has_its_paint_and_it_runs_with_the_track() {
        let mut a = song("a", "a song");
        a.known = Some((10 * S, Instant::now()));
        let mut s = open(vec![a.clone(), song("b", "another")]);
        let one = shown(&s).paint.unwrap();
        s.advance(5 * S);
        assert_eq!(shown(&s).paint, Some(one), "paused");
        s.readout_hand(Hand::Another);
        assert_ne!(shown(&s).paint, Some(one));
        s.readout_hand(Hand::Another);
        assert_eq!(shown(&s).paint, Some(one), "the same for the same title");
        a.status = Playback::Playing;
        s.set_media(playing(vec![a]));
        let now = shown(&s);
        s.advance(6 * S);
        assert!(now.moves && shown(&s).paint > now.paint);
        s.set_config(Ok(Config::parse("[swirl]\nmode = \"still\"").unwrap()));
        let still = shown(&s);
        s.advance(7 * S);
        assert!(!still.moves && shown(&s).paint == still.paint);
    }

    #[test]
    fn a_hand_goes_through_the_players_and_each_order_is_for_the_one_shown() {
        let untitled = Media { title: None, length: None, ..song("u", "") };
        let mut s = open(vec![song("a", "one"), untitled, song("z", "two")]);
        assert!(shown(&s).more);
        assert_eq!(s.readout_hand(Hand::Do(Do::Next)), Some(("a".into(), Do::Next)));
        assert_eq!(s.readout_hand(Hand::Another), None);
        assert_eq!((shown(&s).player.key.as_str(), shown(&s).player.current), ("z", false));
        assert_eq!(s.readout_hand(Hand::Do(Do::PlayPause)), Some(("z".into(), Do::PlayPause)));
        s.readout_hand(Hand::Another);
        assert_eq!(shown(&s).player.key, "a");
        s.readout_hand(Hand::Another);
        s.set_media(playing(vec![song("a", "one")]));
        assert_eq!((shown(&s).player.key.as_str(), shown(&s).more), ("a", false), "the other one has gone");
    }

    #[test]
    fn a_hand_on_the_line_counts_for_a_second_and_gives_one_order_at_a_time() {
        let mut s = open(vec![song("a", "one")]);
        let seek = |s: u64| Some(("a".to_string(), Do::Seek(Duration::from_secs(s))));
        let line = |s: &State| (shown(s).player.part, shown(s).player.position);
        assert_eq!(s.readout_hand(Hand::Slide(0.5)), seek(50));
        assert_eq!(line(&s), (Some(0.5), Some("0:50".into())));
        assert_eq!((s.readout_hand(Hand::Slide(0.6)), s.readout_hand(Hand::Slide(1.7))), (None, None), "the first is on its way");
        assert_eq!((s.readout_hand(Hand::Told), s.readout_hand(Hand::Told)), (seek(100), None), "then the last");
        assert_eq!(s.readout_hand(Hand::Step(-2.0)), seek(96), "from where the hand was");
        assert_eq!(s.view_model().wake, Some(S), "to look again");
        s.advance(S);
        assert_eq!(line(&s), (None, None), "what the player says: nothing");
        assert_eq!(s.readout_hand(Hand::Step(1.0)), None);
        // One that cannot, or whose track has no end.
        for media in [Media { abilities: [Ability::Control].into(), ..song("a", "one") }, Media { length: None, ..song("a", "one") }] {
            assert_eq!(open(vec![media]).readout_hand(Hand::Slide(0.5)), None);
        }
    }

    #[test]
    fn what_stands_in_brackets_in_front_is_no_title() {
        assert_eq!(clean(" (live) [HD] a song (remix)"), "a song (remix)");
        assert_eq!(clean("【東方】 a song"), "a song");
        assert_eq!(clean("(open"), "(open");
        assert_eq!(clean("[untitled]"), "[untitled]");
    }
}

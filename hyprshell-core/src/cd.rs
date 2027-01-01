//! The player in the wallpaper: while there is a track, the largest paint
//! parts, and in the gap a case holds the cover, cut round, that turns while
//! the music plays (`docs/design/specs/cd.md`). An arm lies on it, and leaves
//! in a pause. It takes no clicks. The lock has the same one in its column.

use crate::config::{Motion, SwirlMode};
use crate::media::Playback;
use crate::motion::{EASE, Pace, SLOW, Tween};
use crate::sheets::{Box4, Sheets};
use crate::sound::{self, Glitch, Levels, SILENT, Zones};
use crate::state::State;
use crate::theme::size::BAR_HEIGHT;
use crate::wall::Base;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Duration;

/// Seconds for one turn. A real one takes a fifth of a second.
const TURN: f64 = 9.0;
/// How long a track has to be the one before its disc is fetched: who skips
/// through several gets one change, at the end.
const SETTLED: Duration = Duration::from_millis(1200);
/// The cover's diameter, in parts of the case.
pub const COVER: f32 = 0.868;
/// Plate between the case and the paint.
const GAP: f32 = 12.0;
/// The case, as wide as slate's paint and of that size on every wallpaper; how
/// far its middle is above slate's floor, and the most it takes of a low screen.
pub const CASE: f32 = 296.0;
const ABOVE: f32 = 280.0;
const MOST: f32 = 0.4;

/// Where the arm comes from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Exit {
    Floor,
    Right,
}

/// The case in a design of 1920 x 1080: its middle and its arm.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Spot {
    pub middle: [f32; 2],
    pub exit: Exit,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Place {
    /// x and y of the case, and its side.
    pub at: [f32; 2],
    pub side: f32,
    pub exit: Exit,
}

/// Where the case is on this wallpaper; `None` where there is no paint in a
/// window to part.
pub fn place(base: &Base, (w, h): (f32, f32)) -> Option<Place> {
    let most = CASE.min(h * MOST);
    let ([x, y], side, exit) = match base {
        Base::Slate => ([w / 2.0, h - ABOVE * most / CASE], most, Exit::Floor),
        Base::Sheets(sheets) => {
            let (middle, paint, exit) = sheets.cd((w, h));
            (middle, most.min(paint), exit)
        }
        Base::Bare | Base::Swirl | Base::Picture(..) => return None,
    };
    let side = side.round();
    // Never under the bar.
    let y = (y - side / 2.0).min(h - BAR_HEIGHT - GAP - side);
    Some(Place { at: [(x - side / 2.0).round(), y.round()], side, exit })
}

impl Sheets {
    /// The middle, how narrow the paint is there, and the arm. As the clock and
    /// the windows: from the right edge, and from the floor where the window
    /// stands on it.
    fn cd(self, size: (f32, f32)) -> ([f32; 2], f32, Exit) {
        let (spot, k) = (self.design().cd, self.scale(size));
        let [x, y] = spot.middle;
        let window = self.design().paint[1].at;
        let y = if window[1] + window[3] == 1080.0 { size.1 - (1080.0 - y) * k } else { y * k };
        ([size.0 - (1920.0 - x) * k, y], window[2].min(window[3]) * k, spot.exit)
    }
}

/// A piece of a window: where it is, how round its corners are, from 0 to 1,
/// and what is covered of it.
pub type Piece = (Box4, [f32; 4], [f32; 4]);

/// The window in two around the case. `open` is 0 for whole and 1 for all of
/// the gap.
pub fn part(window: Box4, round: [bool; 4], inset: [f32; 4], place: Option<(Place, f32)>) -> Vec<Piece> {
    let [x, y, w, h] = window;
    let round = round.map(|r| f32::from(u8::from(r)));
    let Some((place, open)) = place.filter(|(_, open)| *open > 0.0) else { return vec![(window, round, inset)] };
    let lies = w > h;
    let (from, long, middle) = if lies { (x, w, place.at[0]) } else { (y, h, place.at[1]) };
    let middle = middle + place.side / 2.0 - from;
    let half = open * (place.side / 2.0 + GAP);
    let (first, second) = ((middle - half).round().clamp(0.0, long), (middle + half).round().clamp(0.0, long));
    let [top_left, top_right, bottom_right, bottom_left] = round;
    let [top, right, bottom, left] = inset;
    let rest = |covered: f32, before: f32| (covered - before).max(0.0);
    let pieces = if lies {
        [
            ([x, y, first, h], [top_left, open, open, bottom_left], [top, rest(right, w - first), bottom, left]),
            ([x + second, y, w - second, h], [open, top_right, bottom_right, open], [top, right, bottom, rest(left, second)]),
        ]
    } else {
        [
            ([x, y, w, first], [top_left, top_right, open, open], [top, right, rest(bottom, h - first), left]),
            ([x, y + second, w, h - second], [open, open, bottom_right, bottom_left], [rest(top, second), right, bottom, left]),
        ]
    };
    pieces.into_iter().filter(|([.., w, h], ..)| *w > 0.0 && *h > 0.0).collect()
}

/// A cover cut round for the largest case, as it is asked for and kept.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Disc {
    /// `None`: the track has no cover, or not yet.
    pub file: Option<PathBuf>,
    /// Of the track: some players write every cover into one file.
    pub title: Option<String>,
    /// Its diameter in pixels.
    pub size: u32,
}

#[derive(Clone, PartialEq, Debug)]
pub struct CdView {
    /// How far the paint has parted, and how far the arm is away.
    pub open: f32,
    pub arm: f32,
    /// The arm has the disc with it.
    pub carried: bool,
    /// How far the pointer over it has made the arm clear, from 0 to 1.
    pub peek: f32,
    /// Of a turn, from 0 to 1.
    pub turn: f32,
    /// The cover on it. `None`: a bare disc.
    pub disc: Option<Disc>,
    /// What the screen on the arm shows.
    pub levels: Levels,
    pub zones: Zones,
    pub glitch: Option<Glitch>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Cd {
    open: Tween,
    arm: Tween,
    turn: f64,
    /// What was heard last, and the time of the screen in seconds.
    levels: Levels,
    clock: f64,
    /// The one that was asked for last, and the one that is there.
    asked: Option<Disc>,
    here: Option<Disc>,
    change: Option<Change>,
    peek: Tween,
    pace: Pace,
}

/// The arm takes the disc out and comes back with this one: how far away it
/// is on the way out, and on the way back.
#[derive(Clone, PartialEq, Debug)]
struct Change {
    disc: Disc,
    out: Tween,
    back: Tween,
}

impl Change {
    fn away(&self, now: Duration) -> f32 {
        self.out.value(now).min(self.back.value(now))
    }
}

/// Of one track: its cover came later, or another size is needed.
fn same(a: &Disc, b: &Disc) -> bool {
    a.title == b.title && (a.file == b.file || a.file.is_none() || b.file.is_none())
}

impl Default for Cd {
    fn default() -> Self {
        Self { open: Tween::still(0.0), arm: Tween::still(1.0), turn: 0.0, levels: SILENT, clock: 0.0, asked: None, here: None, change: None, peek: Tween::still(0.0), pace: Pace::DESIGN }
    }
}

impl Cd {
    pub fn running(&self, now: Duration) -> bool {
        self.open.running(now) || self.arm.running(now) || self.peek.running(now) || self.change.as_ref().is_some_and(|c| c.back.running(now))
    }

    /// How far the arm is away.
    fn away(&self, now: Duration) -> f32 {
        self.change.as_ref().map_or(0.0, |c| c.away(now)).max(self.arm.value(now))
    }

    /// The pointer came over the case, or left it: the arm lets the cover be seen.
    pub fn peek(&mut self, on: bool, now: Duration) {
        self.peek.retarget(if on { 1.0 } else { 0.0 }, now, 0, self.pace.control(120), EASE);
    }

    /// A change that is over leaves its disc here.
    fn finish(&mut self, now: Duration) {
        if let Some(change) = self.change.take_if(|c| !c.back.running(now)) {
            (self.here, self.turn) = (Some(change.disc), 0.0);
        }
    }

    /// The arm comes when the paint has made room, and leaves before it closes.
    fn head(&mut self, there: bool, plays: bool, now: Duration, pace: Pace) {
        let open = if there { 1.0 } else { 0.0 };
        if self.open.target() != open {
            self.open.retarget(open, now, if there { 0 } else { pace.decor(160) }, pace.decor(560), SLOW);
        }
        let arm = if there && plays { 0.0 } else { 1.0 };
        if self.arm.target() != arm {
            let wait = if plays && self.open.value(now) < 0.5 { pace.decor(380) } else { 0 };
            // In a pause it first brings the disc that it went for.
            let brings = self.change.as_ref().filter(|_| there && !plays).map_or(0, |c| c.back.left(now).as_millis() as u64);
            self.arm.retarget(arm, now, wait + brings, pace.decor(480), EASE);
        }
    }

    /// After every change of the players: whether there is a track, whether it
    /// plays.
    pub fn settle(&mut self, status: Option<Playback>, mode: SwirlMode, motion: &Motion, now: Duration) {
        self.finish(now);
        // Not as soon as there is no track: some players have none for a moment
        // between two, and the disc stays for that. Nobody says that the pointer
        // left a case that is gone.
        if self.open.target() == 0.0 && !self.open.running(now) {
            (self.here, self.change, self.peek) = (None, None, Tween::still(0.0));
        }
        let status = status.filter(|status| *status != Playback::Stopped);
        if status != Some(Playback::Playing) {
            self.levels = SILENT;
        }
        self.pace = match mode {
            // A window that changes its size keeps a texture for each in
            // `screen`, and `still` moves nothing.
            SwirlMode::Screen | SwirlMode::Still => Pace { decor: 0.0, ..motion.pace() },
            SwirlMode::Panel => motion.pace(),
        };
        self.head(status.is_some(), status == Some(Playback::Playing), now, self.pace);
    }

    /// While the music plays. Nothing turns before the arm lies on it.
    pub fn step(&mut self, seconds: f64, levels: Levels, now: Duration) {
        self.finish(now);
        self.levels = levels;
        self.clock += seconds;
        if self.away(now) <= 0.0 {
            self.turn = (self.turn + seconds / TURN).fract();
        }
    }

    pub fn view(&self, now: Duration) -> Option<CdView> {
        let open = self.open.value(now);
        let change = self.change.as_ref();
        let (turn, disc) = match change.filter(|c| c.out.value(now) >= 1.0) {
            Some(c) => (0.0, Some(c.disc.clone())),
            None => (self.turn as f32, self.here.clone()),
        };
        (open > 0.0).then(|| CdView { open, arm: self.away(now), carried: change.is_some_and(|c| c.away(now) > 0.0), peek: self.peek.value(now), turn, disc, levels: self.levels, zones: Zones::default(), glitch: sound::glitch(self.clock) })
    }

    /// The disc it should have, `None` without a track: given back when it has
    /// to be made, once for each, and how long to wait before that.
    pub fn want(&mut self, disc: Option<Disc>) -> Option<(Disc, Duration)> {
        if disc == self.asked {
            return None;
        }
        self.asked = disc.clone();
        let disc = disc?;
        let wait = if self.here.as_ref().is_some_and(|here| !same(here, &disc)) { SETTLED } else { Duration::ZERO };
        Some((disc, wait))
    }

    /// It was made, or has no cover. One that nobody waits for is dropped.
    /// The arm goes for the disc of another track; in a pause, when it is not
    /// there, the disc is just another one.
    pub fn came(&mut self, disc: Disc, good: bool, now: Duration) -> bool {
        if self.asked.as_ref() != Some(&disc) {
            return false;
        }
        self.finish(now);
        let disc = if good { disc } else { Disc { file: None, ..disc } };
        let other = self.here.as_ref().is_some_and(|here| !same(here, &disc));
        if let Some(change) = &mut self.change {
            change.disc = disc;
        } else if other && self.arm.target() == 0.0 && self.open.value(now) > 0.0 {
            let (wait, way) = (self.arm.left(now).as_millis() as u64, self.pace.decor(480));
            let (mut out, mut back) = (Tween::still(0.0), Tween::still(1.0));
            out.retarget(1.0, now, wait, way, EASE);
            back.retarget(0.0, now, wait + way, way, EASE);
            self.change = Some(Change { disc, out, back });
        } else {
            if other {
                self.turn = 0.0;
            }
            self.here = Some(disc);
        }
        good
    }

    /// Whether this one is on it, or on its way.
    pub fn holds(&self, disc: &Disc) -> bool {
        self.here.as_ref() == Some(disc) || self.change.as_ref().is_some_and(|c| c.disc == *disc)
    }
}

impl State {
    pub(crate) fn settle_cd(&mut self) {
        let status = self.playing().map(|m| m.status);
        self.cd.settle(status, self.swirl_mode(), &self.config.motion, self.now);
    }

    pub(crate) fn cd_plays(&self) -> bool {
        self.dots_move() && self.playing().is_some_and(|m| m.status == Playback::Playing)
    }

    /// The disc turns with the paint, for as long.
    pub(crate) fn step_cd(&mut self, seconds: f64) {
        if self.visible && self.cd_plays() {
            self.cd.step(seconds, sound::levels(), self.now);
        }
    }

    pub(crate) fn cd_view(&self) -> Option<CdView> {
        let output = self.controls.audio.here().and_then(|audio| audio.output());
        let zones = output.map_or_else(Zones::default, |o| Zones::at(if o.muted { 0.0 } else { o.volume }));
        self.cd.view(self.now).map(|cd| CdView { zones, ..cd })
    }

    /// The cover that has to be cut now, once for each. One on the web is
    /// fetched for the lock; until it is there the disc is bare.
    pub fn next_disc(&mut self) -> Option<(Disc, Duration)> {
        let of = self.playing().map(|m| (self.cover_file(m), m.title.clone()));
        let pace = self.config.motion.pace();
        let sizes: BTreeSet<u32> = self
            .scenes
            .iter()
            .filter_map(|(name, scene)| {
                let size = self.monitors.get(name)?.size;
                let place = place(&scene.at(self.now, pace).0, (size.0 as f32, size.1 as f32))?;
                let scale = self.pixels(name).map_or(1.0, |(w, _)| w as f32 / size.0 as f32);
                Some((place.side * COVER * scale).round() as u32)
            })
            .collect();
        let want = of.zip(sizes.last().copied()).map(|((file, title), size)| Disc { file, title, size });
        self.cd.want(want)
    }

    /// Only the case under the pointer shows its cover.
    pub fn peek_cd(&mut self, output: String, on: bool) {
        self.cd.peek(on, self.now);
        self.peeked = Some(output);
    }

    pub fn disc_came(&mut self, disc: Disc, good: bool) -> bool {
        self.cd.came(disc, good, self.now)
    }
}

/// What does not turn, under the cover, over it, and the arm: SVGs in parts of
/// the case, 100 a side. Each has one color and is to be drawn in it: iced
/// darkens the soft edges of an SVG that brings its own.
pub mod draw {
    use super::Exit;
    use crate::color::Rgba;
    use crate::theme::Palette;

    pub type Layer = (Rgba, String);

    fn svg(wide: f32, high: f32, unit: f32, body: &str) -> String {
        format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" viewBox="0 0 {wide} {high}" fill="none">{body}</svg>"#, wide * unit, high * unit)
    }

    /// The case. While the disc is out, its place and the pin are seen. `unit`
    /// is a hundredth of its side.
    pub fn case(p: &Palette, unit: f32) -> [Layer; 2] {
        let draw = |color, body: &str| (color, svg(100.0, 100.0, unit, body));
        [
            draw(p.plate, r#"<rect width="100" height="100" rx="8" fill="red"/>"#),
            draw(p.ink, r#"<rect x=".6" y=".6" width="98.8" height="98.8" rx="7.4" stroke="red" stroke-width="1.2"/><circle cx="50" cy="50" r="46.4" stroke="red" stroke-width=".8"/><circle cx="50" cy="50" r="7" stroke="red" stroke-width="1.2"/>"#),
        ]
    }

    /// The bare disc.
    pub fn disc(p: &Palette, unit: f32) -> [Layer; 2] {
        let draw = |color, body: &str| (color, svg(100.0, 100.0, unit, body));
        [
            draw(p.well, r#"<circle cx="50" cy="50" r="47.5" fill="red"/>"#),
            draw(p.on_well, r#"<circle cx="50" cy="50" r="44.5" stroke="red" stroke-width="2.6"/>"#),
        ]
    }

    const RINGS: &str = r#"<circle cx="50" cy="50" r="13.3" stroke="red" stroke-width="1.2"/><circle cx="50" cy="50" r="9.8" stroke="red" stroke-width="2"/>"#;

    /// Shade that stands still on the disc, and its hole.
    pub fn hub(p: &Palette, unit: f32) -> [Layer; 3] {
        let draw = |color, body: &str| (color, svg(100.0, 100.0, unit, body));
        [
            draw(
                Rgba::new(0.0, 0.0, 0.0, 1.0),
                r#"<path d="M50 50L79.500 21.500A41 41 0 0 1 90.500 44Z" fill="red" opacity=".12"/><path d="M50 50L20.500 78.500A41 41 0 0 1 9.500 56Z" fill="red" opacity=".07"/>"#,
            ),
            draw(p.well, r#"<circle cx="50" cy="50" r="13.3" fill="red"/>"#),
            draw(p.on_well, RINGS),
        ]
    }

    /// The screen on the straight part of the arm, in the same parts: x, y,
    /// width and height. It is as long as the arm lets it be (David), and not
    /// there on one that is too short.
    pub fn screen(exit: Exit, (wide, high): (f32, f32)) -> Option<[f32; 4]> {
        // To the right it begins where the paint does.
        let (from, long) = match exit {
            Exit::Right => (102.5, wide),
            Exit::Floor => (95.0, high),
        };
        let along = long - 6.0 - from;
        (along >= 12.0).then_some(match exit {
            Exit::Right => [from, 87.2, along, 10.5],
            Exit::Floor => [87.2, from, 10.5, along],
        })
    }

    /// The arm, as long as it has to be from the case's corner to where it
    /// comes from, and so far `away`, from 0 to 1. It is moved in here: iced
    /// makes a widget smaller that would reach over the edge.
    ///
    /// It is drawn as it goes to the right. To the floor it is the same one
    /// with x and y changed over, so it is straight there too.
    pub fn arm(p: &Palette, unit: f32, exit: Exit, (wide, high): (f32, f32), away: f32) -> [Layer; 4] {
        let (long, turn) = match exit {
            Exit::Right => (wide, "1 0 0 1 0 0"),
            Exit::Floor => (high, "0 1 1 0 0 0"),
        };
        let draw = |color, body: &str| (color, svg(wide, high, unit, &format!(r#"<g transform="matrix({turn}) translate({} 0)" stroke-linecap="round">{body}</g>"#, away * long)));
        // The head has the rings in its middle: its three flat sides are 18 from (50, 50).
        let arm = format!("M67.800 57L66.600 44Q66.200 40.700 64.500 39L58 32.500C53.500 28 46.500 28 42 32.500L32.500 42C28 46.500 28 53.500 32.500 58L42 67.500Q42.900 68.400 44.200 68.800L54.300 72 83.700 101.400H{0}V83.500H92.400Z", long + 2.0);
        let (chain, dots) = ("M63.800 66.800L77.300 81.300", "M63.800 66.800h.01M70.500 74h.01M77.300 81.300h.01");
        [
            draw(
                p.plate,
                r#"<path d="M65.500 43L75 41.500 75.300 47.500 100.600 73V84.500H92L67 58ZM39 76L42.500 76.500 44.600 78.600 66 100.600H84L54.500 71 40.500 66Z" fill="red"/><circle cx="70.500" cy="40" r="4.600" fill="red"/><circle cx="40" cy="71.600" r="4.600" fill="red"/>"#,
            ),
            draw(p.well, &format!(r#"<path d="{arm}" fill="red"/><circle cx="70.500" cy="40" r="2.100" fill="red"/><circle cx="40" cy="71.600" r="2.100" fill="red"/>"#)),
            draw(p.on_well, &format!(r#"<path d="{arm}" stroke="red" stroke-width="1.200" stroke-linejoin="round"/>{RINGS}<path d="{chain}" stroke="red" stroke-width="4.400"/><path d="{dots}" stroke="red" stroke-width="6.800"/>"#)),
            draw(p.well, &format!(r#"<path d="{chain}" stroke="red" stroke-width="2.400"/><path d="{dots}" stroke="red" stroke-width="4.800"/>"#)),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::ClockTime;
    use crate::config::Config;
    use crate::media::{Cover, Media};
    use crate::wall::COLUMN;
    use crate::media::view::tests::{playing, song};

    const SIZES: [(f32, f32); 5] = [(1920.0, 1080.0), (1920.0, 1200.0), (2560.0, 1440.0), (3440.0, 1440.0), (1366.0, 768.0)];

    #[test]
    fn the_case_is_on_every_screen_and_over_the_largest_paint() {
        for size in SIZES {
            for base in [Base::Slate].into_iter().chain(Sheets::ALL.map(Base::Sheets)) {
                let place = place(&base, size).unwrap();
                let [x, y] = place.at;
                assert!(x >= 0.0 && y >= 0.0 && x + place.side <= size.0 && y + place.side <= size.1 - 40.0, "{base:?} on {size:?}: {place:?}");
                if let Base::Sheets(sheets) = base {
                    let [wx, wy, w, h] = sheets.place(sheets.design().paint[1].at, size);
                    let (cx, cy) = (x + place.side / 2.0, y + place.side / 2.0);
                    assert!(cx > wx && cx < wx + w && cy > wy && cy < wy + h, "{base:?} on {size:?}");
                    assert!(place.side <= w.min(h) + 1.0, "no wider than the paint: {base:?} on {size:?}");
                }
            }
        }
        assert_eq!(place(&Base::Swirl, SIZES[0]), None);
        let slate = place(&Base::Slate, (2560.0, 1440.0)).unwrap();
        assert_eq!((slate.at, slate.side), ([1132.0, 1012.0], 296.0));
        assert_eq!(slate.side, COLUMN - 24.0, "as wide as the paint");
        for sheets in Sheets::ALL {
            assert_eq!(place(&Base::Sheets(sheets), (3440.0, 1440.0)).unwrap().side, slate.side, "{sheets:?}");
        }
    }

    #[test]
    fn a_window_parts_around_the_case_and_closes_without_a_seam() {
        let place = Place { at: [0.0, 300.0], side: 100.0, exit: Exit::Floor };
        let window = [10.0, 100.0, 80.0, 900.0];
        let whole = part(window, [true, true, false, false], [0.0; 4], Some((place, 0.0)));
        assert_eq!(whole, [(window, [1.0, 1.0, 0.0, 0.0], [0.0; 4])]);
        let two = part(window, [true, true, false, false], [300.0, 0.0, 0.0, 0.0], Some((place, 1.0)));
        assert_eq!(two[0], ([10.0, 100.0, 80.0, 188.0], [1.0; 4], [300.0, 0.0, 0.0, 0.0]));
        assert_eq!(two[1], ([10.0, 412.0, 80.0, 588.0], [1.0, 1.0, 0.0, 0.0], [0.0; 4]));
        let lying = part([0.0, 0.0, 900.0, 80.0], [false; 4], [0.0; 4], Some((Place { at: [400.0, 0.0], ..place }, 1.0)));
        assert_eq!((lying[0].0, lying[1].0), ([0.0, 0.0, 388.0, 80.0], [512.0, 0.0, 388.0, 80.0]));
    }

    #[test]
    fn the_screen_is_on_the_arm_and_as_long_as_it() {
        assert_eq!(draw::screen(Exit::Right, (300.0, 103.0)), Some([102.5, 87.2, 191.5, 10.5]));
        assert_eq!(draw::screen(Exit::Floor, (103.0, 143.0)), Some([87.2, 95.0, 10.5, 42.0]));
        assert_eq!(draw::screen(Exit::Floor, (103.0, 110.0)), None);
    }

    #[test]
    fn the_sound_is_heard_while_the_music_plays_where_somebody_sees_it() {
        let mut s = state();
        assert_eq!(s.view_model().sound, None);
        s.set_media(playing(vec![track(Playback::Playing)]));
        s.now += Duration::from_secs(20);
        let vm = s.view_model();
        assert!(vm.sound.is_some() && vm.sound == vm.paint);
        s.cd.step(0.1, [9; sound::BANDS], s.now);
        assert_eq!(s.view_model().walls["DP-2"].cd.as_ref().unwrap().levels[0], 9);
        s.set_fullscreen_monitors(&["DP-2".to_string()]);
        let vm = s.view_model();
        assert_eq!((vm.sound, vm.walls["DP-2"].cd.as_ref().unwrap().levels), (None, SILENT));
        s.set_fullscreen_monitors(&[]);
        s.game_mode.on = true;
        assert_eq!(s.view_model().sound, None);
        s.game_mode.on = false;
        s.set_media(playing(vec![track(Playback::Paused)]));
        let vm = s.view_model();
        assert_eq!((vm.sound, vm.walls["DP-2"].cd.as_ref().unwrap().levels), (None, SILENT));
    }

    #[test]
    fn the_screen_is_redder_at_a_higher_volume_and_green_when_muted() {
        use crate::control::{Audio, Channel, Node};
        use crate::controls::Known;
        let mut s = state();
        s.set_media(playing(vec![track(Playback::Playing)]));
        s.now += Duration::from_secs(20);
        let mut zones = |volume, muted| {
            let channel = |node| Channel { node, label: "x".into(), volume, muted };
            s.controls.audio = Known::Here(Audio::of(channel(Node::Output("a".into())), channel(Node::Input("b".into()))));
            s.view_model().walls["DP-2"].cd.as_ref().unwrap().zones
        };
        assert_eq!((zones(1.0, false), zones(1.0, true)), (Zones::at(1.0), Zones::at(0.0)));
        s.controls.audio = Known::Waiting;
        assert_eq!(s.view_model().walls["DP-2"].cd.as_ref().unwrap().zones, Zones::default());
    }

    fn state() -> State {
        let mut s = State::new(Config::default(), ClockTime::hms(10, 0, 0), chrono::NaiveDate::from_ymd_opt(2026, 12, 30).unwrap());
        s.monitor_added("DP-2", (2560, 1440));
        s
    }

    fn track(status: Playback) -> Media {
        let mut track = song("a", "one");
        (track.status, track.cover) = (status, Some(Cover::File("/a.png".into())));
        track
    }

    #[test]
    fn it_comes_with_a_track_turns_while_it_plays_and_goes_with_the_player() {
        let mut s = state();
        assert!(s.cd_view().is_none());
        s.set_media(playing(vec![track(Playback::Playing)]));
        assert!(s.cd.running(s.now));
        s.now += Duration::from_secs(20);
        s.step_cd(TURN / 4.0);
        let view = s.cd_view().unwrap();
        assert_eq!((view.open, view.arm, view.turn), (1.0, 0.0, 0.25));

        s.set_media(playing(vec![track(Playback::Paused)]));
        s.now += Duration::from_secs(20);
        s.step_cd(TURN / 4.0);
        let view = s.cd_view().unwrap();
        assert_eq!((view.open, view.arm, view.turn), (1.0, 1.0, 0.25), "it stops where it is, the arm leaves");

        s.set_media(playing(vec![track(Playback::Playing)]));
        s.now += Duration::from_millis(200);
        s.step_cd(TURN / 4.0);
        let view = s.cd_view().unwrap();
        assert!(view.arm > 0.0 && view.turn == 0.25, "it waits for the arm");
        s.now += Duration::from_secs(1);
        s.step_cd(TURN / 4.0);
        assert_eq!(s.cd_view().unwrap().turn, 0.5);

        s.set_media(playing(vec![]));
        s.now += Duration::from_secs(20);
        assert!(s.cd_view().is_none() && !s.cd.running(s.now));
    }

    #[test]
    fn a_cover_is_cut_once_for_a_track_and_as_large_as_it_is_shown() {
        let mut s = state();
        s.set_media(playing(vec![track(Playback::Playing)]));
        let (disc, wait) = s.next_disc().unwrap();
        assert_eq!((disc.size, wait, s.next_disc()), (257, Duration::ZERO, None));
        assert!(s.disc_came(disc, true));
        let mut other = track(Playback::Playing);
        other.title = Some("two".into());
        s.set_media(playing(vec![other]));
        assert_eq!(s.next_disc().unwrap().0.title.as_deref(), Some("two"), "the same file, another picture");
        s.set_media(playing(vec![]));
        assert_eq!(s.next_disc(), None);
        assert!(s.cd.here.is_some(), "until the paint has closed");
        s.now += Duration::from_secs(20);
        s.set_media(playing(vec![track(Playback::Playing)]));
        assert_eq!((s.next_disc().unwrap().1, &s.cd.here), (Duration::ZERO, &None));
    }

    #[test]
    fn only_the_cover_of_the_track_that_is_on_lies_on_it() {
        let mut s = state();
        let disc = Disc { file: Some("/a.png".into()), title: None, size: 300 };
        (s.cd.asked, s.cd.here) = (Some(disc.clone()), None);
        assert!(s.disc_came(disc.clone(), true) && s.cd.here == Some(disc.clone()));
        assert!(!s.disc_came(Disc { size: 200, ..disc.clone() }, true), "of another screen");
        assert!(!s.disc_came(disc, false) && s.cd.here.as_ref().is_some_and(|d| d.file.is_none()), "no picture: a bare disc");
    }

    fn next(s: &mut State, title: &str) -> (Disc, Duration) {
        let mut track = track(Playback::Playing);
        (track.title, track.cover) = (Some(title.into()), Some(Cover::File(format!("/{title}.png").into())));
        s.set_media(playing(vec![track]));
        s.next_disc().unwrap()
    }

    fn title(s: &State) -> Option<String> {
        s.cd_view().unwrap().disc.unwrap().title
    }

    #[test]
    fn the_arm_takes_the_disc_out_and_comes_back_with_that_of_the_next_track() {
        let mut s = state();
        let (one, _) = next(&mut s, "one");
        assert!(s.disc_came(one, true));
        s.now += Duration::from_secs(20);
        s.step_cd(TURN / 4.0);

        // Skipped, with nothing between two: only the last one is fetched, and
        // the old disc turns on.
        s.set_media(playing(vec![]));
        assert_eq!(s.next_disc(), None);
        let (two, wait) = next(&mut s, "two");
        assert_eq!(wait, SETTLED);
        let (three, _) = next(&mut s, "three");
        assert!(!s.disc_came(two, true));
        s.step_cd(TURN / 4.0);
        assert_eq!((title(&s).as_deref(), s.cd_view().unwrap().turn), (Some("one"), 0.5));

        assert!(s.disc_came(three.clone(), true) && s.cd.holds(&three));
        s.now += Duration::from_millis(200);
        s.step_cd(TURN / 4.0);
        let out = s.cd_view().unwrap();
        assert!(out.carried && out.arm > 0.0 && out.arm < 1.0 && out.turn == 0.5, "{out:?}");
        assert_eq!(title(&s).as_deref(), Some("one"));
        s.now += Duration::from_millis(400);
        let back = s.cd_view().unwrap();
        assert!(back.carried && back.arm > 0.0 && back.arm < 1.0 && s.cd.running(s.now), "{back:?}");
        assert_eq!(title(&s).as_deref(), Some("three"));
        s.now += Duration::from_millis(400);
        let there = s.cd_view().unwrap();
        assert_eq!((there.carried, there.arm, there.turn, s.cd.running(s.now)), (false, 0.0, 0.0, false));
        s.step_cd(TURN / 4.0);
        assert_eq!((title(&s).as_deref(), s.cd_view().unwrap().turn), (Some("three"), 0.25));
    }

    #[test]
    fn a_pause_in_a_change_waits_until_the_disc_is_there() {
        let mut s = state();
        let (one, _) = next(&mut s, "one");
        s.disc_came(one, true);
        s.now += Duration::from_secs(20);
        let (two, _) = next(&mut s, "two");
        s.disc_came(two.clone(), true);
        s.now += Duration::from_millis(300);
        let mut paused = track(Playback::Paused);
        (paused.title, paused.cover) = (two.title.clone(), two.file.clone().map(Cover::File));
        s.set_media(playing(vec![paused.clone()]));
        assert!(s.cd_view().unwrap().carried);
        s.now += Duration::from_millis(800);
        let view = s.cd_view().unwrap();
        assert!(!view.carried && view.arm > 0.0 && view.arm < 1.0, "it leaves without the disc: {view:?}");
        s.now += Duration::from_secs(1);
        assert_eq!((title(&s).as_deref(), s.cd_view().unwrap().arm), (Some("two"), 1.0));
        // The arm is not there: the disc is another one without it.
        paused.title = Some("three".into());
        s.set_media(playing(vec![paused]));
        let (three, _) = s.next_disc().unwrap();
        s.disc_came(three, true);
        assert_eq!((title(&s).as_deref(), s.cd_view().unwrap().carried), (Some("three"), false));
    }

    #[test]
    fn the_arm_is_clear_under_the_pointer_on_that_monitor_alone() {
        let mut s = state();
        s.monitor_added("DP-3", (3440, 1440));
        next(&mut s, "one");
        s.now += Duration::from_secs(20);
        s.peek_cd("DP-3".into(), true);
        s.now += Duration::from_secs(1);
        let peek = |s: &State, name: &str| s.view_model().walls[name].cd.as_ref().unwrap().peek;
        assert_eq!((peek(&s, "DP-3"), peek(&s, "DP-2")), (1.0, 0.0));
        s.peek_cd("DP-3".into(), false);
        s.now += Duration::from_secs(1);
        assert_eq!(peek(&s, "DP-3"), 0.0);
    }

    #[test]
    fn a_cover_that_comes_late_is_no_other_disc() {
        let mut s = state();
        let mut bare = track(Playback::Playing);
        bare.cover = None;
        s.set_media(playing(vec![bare]));
        let (disc, _) = s.next_disc().unwrap();
        assert!(disc.file.is_none() && !s.disc_came(disc, false));
        s.now += Duration::from_secs(20);
        s.set_media(playing(vec![track(Playback::Playing)]));
        let (disc, wait) = s.next_disc().unwrap();
        assert_eq!(wait, Duration::ZERO);
        s.disc_came(disc.clone(), true);
        assert!(s.cd.change.is_none() && s.cd.here == Some(disc));
    }
}

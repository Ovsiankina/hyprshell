//! The wallpaper: what each output shows, and how the next one arrives. The
//! choice is in the config, `slate`, one of [`Sheets`], `swirl` or an image file,
//! for every output or for one by its name.
//!
//! A picture is wanted ([`Want`]), decoded by the shell off the loop, and only
//! then does it arrive ([`State::picture_ready`]), in slats over whatever is
//! there. So a [`Scene`] is a whole wallpaper and the pictures on their way
//! over it. [`State::hang`] is the one place that changes a scene, and forgets
//! the pictures nothing shows any more; the shell then frees them.

use crate::color::Rgba;
use crate::config::{Colors, SwirlMode, home};
use crate::hypr::Layer;
use crate::inks::Inks;
use crate::dots::FIELD;
use crate::living::{self, DESIGN, Drawn, Field};
use crate::motion::{EASE, Pace, SLOW, Tween};
use crate::sheets::Sheets;
use crate::state::State;
use chrono::{DateTime, DurationRound, Local, TimeDelta};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// How wide the column of slate is.
pub const COLUMN: f32 = 320.0;

/// One wallpaper, as the config names it.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum Show {
    /// One swirl column with the date in its notch, a ghost clock and the
    /// dot field, on plain ground.
    #[default]
    Slate,
    /// The parts of slate in other places.
    Sheets(Sheets),
    /// The swirl fills the screen.
    Swirl,
    /// An image file, written with `/` or `~/` at its start.
    File(String),
}

impl TryFrom<String> for Show {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        if let Some(sheets) = Sheets::ALL.into_iter().find(|s| s.key() == text) {
            return Ok(Show::Sheets(sheets));
        }
        match text.as_str() {
            "slate" => Ok(Show::Slate),
            "swirl" => Ok(Show::Swirl),
            path if path.starts_with('/') || path.starts_with("~/") => Ok(Show::File(text)),
            _ => Err(format!("a wallpaper is slate, shelf, rails, pair, corner, swirl or a file that starts with / or ~/, got {text:?}")),
        }
    }
}

impl From<Show> for String {
    fn from(show: Show) -> String {
        show.to_string()
    }
}

impl fmt::Display for Show {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Show::Slate => "slate",
            Show::Sheets(sheets) => sheets.key(),
            Show::Swirl => "swirl",
            Show::File(path) => path,
        })
    }
}

/// The outputs whose wallpaper lies under another one: Hyprland draws the
/// surfaces of a layer in the order they were mapped, and another shell may
/// map its wallpaper after ours. Something smaller than the screen may stay.
pub fn covered(layers: &[Layer], own_pid: i64) -> Vec<String> {
    let bottom: Vec<_> = layers.iter().filter(|l| l.level == 1).collect();
    let ours = bottom.iter().enumerate().filter(|(_, l)| l.pid == own_pid);
    let over = |at: usize, own: &Layer| {
        bottom[at + 1..].iter().any(|l| (&l.monitor, l.x, l.y, l.w, l.h) == (&own.monitor, own.x, own.y, own.w, own.h))
    };
    ours.filter(|(at, own)| over(*at, own)).map(|(_, own)| own.monitor.clone()).collect()
}

impl Show {
    pub fn path(&self) -> Option<PathBuf> {
        match self {
            Show::File(path) => Some(home(path)),
            _ => None,
        }
    }

    /// `night city` for `~/walls/Night-city.jpg`.
    pub fn name(&self) -> String {
        match self {
            Show::File(path) => {
                let stem = Path::new(path).file_stem().unwrap_or_default().to_string_lossy();
                stem.to_lowercase().split(['-', '_', ' ']).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
            }
            show => show.to_string(),
        }
    }

    /// Two spellings of one file are the same wallpaper.
    pub fn same(&self, other: &Show) -> bool {
        self == other || self.path().is_some_and(|path| other.path() == Some(path))
    }
}

/// Where a picture goes.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Fit {
    /// It fills the screen, and nothing lies over it.
    #[default]
    Screen,
    /// It takes the place of the paint in the slate column.
    Column,
}

/// When another picture of the folder comes by itself.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Change {
    #[default]
    Never,
    Hour,
    Day,
    /// Once for each session of Hyprland.
    Login,
}

impl Fit {
    pub const ALL: [Fit; 2] = [Fit::Screen, Fit::Column];

    pub const fn key(self) -> &'static str {
        match self {
            Fit::Screen => "screen",
            Fit::Column => "column",
        }
    }
}

impl Change {
    pub const ALL: [Change; 4] = [Change::Never, Change::Hour, Change::Day, Change::Login];

    pub const fn key(self) -> &'static str {
        match self {
            Change::Never => "never",
            Change::Hour => "hour",
            Change::Day => "day",
            Change::Login => "login",
        }
    }
}

/// One reading of an image file: another one when it is to be read again.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Pic {
    pub path: PathBuf,
    pub round: u32,
}

/// A picture to decode, once, for outputs of these sizes in pixels.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Want {
    pub pic: Pic,
    pub sizes: BTreeSet<(u32, u32)>,
}

/// What was decoded: the shell has the pixels.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Ready {
    sizes: BTreeSet<(u32, u32)>,
    inks: Inks,
}

/// A wallpaper that covers the output.
#[derive(Clone, PartialEq, Debug, Default)]
pub enum Base {
    /// Nothing yet: plain ground.
    #[default]
    Bare,
    Slate,
    Sheets(Sheets),
    Swirl,
    Picture(Pic, Fit),
}

impl Base {
    /// The paint is in sight.
    pub fn paints(&self) -> bool {
        matches!(self, Base::Slate | Base::Sheets(_) | Base::Swirl)
    }

    /// The date, the dots and the ghost clock are there.
    pub fn has_date(&self) -> bool {
        self.has_column() || self.sheets().is_some()
    }

    pub fn sheets(&self) -> Option<Sheets> {
        match self {
            Base::Sheets(sheets) => Some(*sheets),
            _ => None,
        }
    }

    /// The column of slate, with the date in its notch.
    pub fn has_column(&self) -> bool {
        matches!(self, Base::Slate | Base::Picture(_, Fit::Column))
    }
}

/// A picture on its way, and how far: milliseconds of the design.
#[derive(Clone, PartialEq, Debug)]
pub struct Coming {
    pub pic: Pic,
    pub fit: Fit,
    pub ms: f32,
}

/// The slats of an arriving picture: about this wide, each this long on its
/// way, the last one this long after the first.
pub const SLAT: f32 = 64.0;
pub const SLAT_MS: f32 = 380.0;
pub const SLATS_MS: f32 = 420.0;
/// The lower window of the column starts this long after the upper one.
pub const LATE_MS: f32 = 120.0;

const fn arrival_ms(fit: Fit) -> f32 {
    SLATS_MS
        + SLAT_MS
        + match fit {
            Fit::Screen => 0.0,
            Fit::Column => LATE_MS,
        }
}

/// What one output shows.
#[derive(Clone, PartialEq, Debug)]
pub struct Scene {
    base: Base,
    /// The oldest first: a second choice lies over the first one.
    coming: Vec<(Pic, Fit, Duration)>,
    /// The slow parts of slate and of swirl.
    arrival: Arrival<Tween>,
}

impl Scene {
    fn new() -> Self {
        Self { base: Base::Bare, coming: Vec::new(), arrival: Arrival::still() }
    }

    /// Now, with what has arrived in its place.
    pub fn at(&self, now: Duration, pace: Pace) -> (Base, Vec<Coming>) {
        let ms = |since: Duration| match pace.decor > 0.0 {
            true => now.saturating_sub(since).as_secs_f32() * 1000.0 / pace.decor,
            false => f32::INFINITY,
        };
        let all = self.coming.iter().map(|(pic, fit, since)| Coming { pic: pic.clone(), fit: *fit, ms: ms(*since) });
        let mut all: Vec<Coming> = all.collect();
        let whole = all.iter().rposition(|c| c.ms >= arrival_ms(c.fit)).map(|i| all.drain(..=i).next_back());
        let base = whole.flatten().map_or_else(|| self.base.clone(), |c| Base::Picture(c.pic, c.fit));
        (base, all)
    }

    pub fn arrival(&self, now: Duration) -> Arrival<f32> {
        self.arrival.at(now)
    }

    /// `false` once a frame showed the end of it, see [`Scene::settle`].
    pub fn running(&self, now: Duration) -> bool {
        !self.coming.is_empty() || (self.base.paints() && self.arrival.running(now))
    }

    fn settle(&mut self, now: Duration, pace: Pace) {
        let (base, left) = self.at(now, pace);
        self.coming.drain(..self.coming.len() - left.len());
        self.base = base;
    }

    /// What it will be when nothing is on its way.
    fn end(&self) -> Base {
        self.coming.last().map_or_else(|| self.base.clone(), |(pic, fit, _)| Base::Picture(pic.clone(), *fit))
    }

    fn holds(&self, pic: &Pic) -> bool {
        matches!(&self.base, Base::Picture(p, _) if p == pic) || self.coming.iter().any(|(p, ..)| p == pic)
    }

    fn go(&mut self, to: Base, now: Duration, pace: Pace) {
        match to {
            Base::Picture(pic, fit) => {
                // The column is there at once, and the picture comes into it.
                let hidden = !self.base.has_column() || self.coming.iter().any(|(_, fit, _)| *fit == Fit::Screen);
                if fit == Fit::Column && hidden {
                    *self = Self { base: Base::Slate, ..Self::new() };
                }
                self.coming.push((pic, fit, now));
                self.settle(now, pace);
            }
            base => *self = Self { base, coming: Vec::new(), arrival: Arrival::playing(now, pace) },
        }
    }
}

/// The user's own inks and accent, as the config has them.
pub(crate) type Own = (Option<[Rgba; 4]>, Option<Rgba>);

impl State {
    /// The dots of the wallpapers move. Never in game mode, whatever belongs
    /// to it, and not with a still paint or without decoration in motion.
    pub(crate) fn dots_move(&self) -> bool {
        self.config.dots_live() && !self.game_mode.on
    }

    /// The fields somebody can see go on.
    pub(crate) fn step_fields(&mut self, seconds: f64) {
        if !self.visible || !self.dots_move() {
            return;
        }
        let pace = self.config.motion.pace();
        for (name, scene) in &self.scenes {
            let base = scene.at(self.now, pace).0;
            if self.monitors.get(name).is_some_and(|m| !m.fullscreen) && base.has_date() {
                let rows = base.sheets().map_or(&FIELD[..], |s| s.design().rows);
                self.fields.entry((name.clone(), base.sheets())).or_insert_with(|| Field::new(rows, living::seed())).step(seconds);
            }
        }
    }

    pub(crate) fn dots(&self, output: &str, base: &Base) -> Arc<Drawn> {
        match self.fields.get(&(output.into(), base.sheets())).filter(|_| self.config.dots_live()) {
            Some(field) => field.drawn(),
            None => base.sheets().map_or_else(|| DESIGN.clone(), Sheets::still),
        }
    }

    /// What the config wants on this output.
    pub fn wall(&self, output: &str) -> &Show {
        self.config.wallpaper.on.get(output).unwrap_or(&self.config.wallpaper.show)
    }

    fn pic(&self, path: PathBuf) -> Pic {
        Pic { round: self.rounds.get(&path).copied().unwrap_or(0), path }
    }

    /// The same as something to show: a picture that cannot be read is slate.
    fn look(&self, output: &str) -> Base {
        match self.wall(output) {
            Show::Slate => Base::Slate,
            Show::Sheets(sheets) => Base::Sheets(*sheets),
            Show::Swirl => Base::Swirl,
            Show::File(path) => Some(self.pic(home(path))).filter(|pic| !self.unread.contains(pic)).map_or(Base::Slate, |pic| Base::Picture(pic, self.config.wallpaper.fit)),
        }
    }

    /// Give every output what it is to show, as far as it is ready, and forget
    /// what none of them shows or waits for.
    pub(crate) fn hang(&mut self) {
        let (now, pace) = (self.now, self.config.motion.pace());
        let still = self.swirl_mode() == SwirlMode::Still;
        let (visible, monitors) = (self.visible, &self.monitors);
        self.scenes.retain(|name, _| visible && monitors.contains_key(name));
        let names: Vec<_> = self.monitors.keys().filter(|_| visible).cloned().collect();
        let mut arrived = None;
        for name in names {
            let (look, pixels) = (self.look(&name), self.pixels(&name));
            let scene = self.scenes.entry(name).or_insert_with(Scene::new);
            scene.settle(now, pace);
            if scene.end() == look {
                continue;
            }
            if let Base::Picture(pic, _) = &look {
                if !self.ready.get(pic).is_some_and(|r| pixels.is_some_and(|size| r.sizes.contains(&size))) {
                    continue;
                }
                // After a start the colors in the file are already its own.
                if scene.base != Base::Bare || self.config.colors.swirl.is_none() {
                    arrived = Some(pic.clone());
                }
            }
            let at_once = still && look.sheets().is_some();
            scene.go(look, now, pace);
            if at_once {
                scene.arrival = Arrival::still();
            }
        }
        let looks: Vec<_> = self.monitors.keys().map(|name| self.look(name)).collect();
        let scenes = &self.scenes;
        self.ready.retain(|pic, _| scenes.values().any(|s| s.holds(pic)) || visible && looks.iter().any(|l| matches!(l, Base::Picture(p, _) if p == pic)));
        if !self.config.colors.from_picture {
            self.own_inks = None;
        } else if let Some(pic) = arrived {
            self.take_inks(&pic);
        } else if !looks.is_empty() && !looks.iter().any(|l| matches!(l, Base::Picture(..))) {
            self.give_inks_back();
        }
    }

    /// The shell still needs the pixels of this one.
    pub fn picture_held(&self, pic: &Pic) -> bool {
        self.ready.contains_key(pic)
    }

    /// Empty while no picture is to be seen.
    pub fn pictures_wanted(&self) -> Vec<Want> {
        let mut wants: Vec<Want> = Vec::new();
        for name in self.monitors.keys().filter(|_| self.visible) {
            let (Base::Picture(pic, _), Some(size)) = (self.look(name), self.pixels(name)) else { continue };
            match wants.iter_mut().find(|w| w.pic == pic) {
                Some(want) => drop(want.sizes.insert(size)),
                None => wants.push(Want { pic, sizes: [size].into() }),
            }
        }
        wants
    }

    /// The shell has decoded it: it arrives.
    pub fn picture_ready(&mut self, want: Want, inks: Inks) {
        self.ready.insert(want.pic, Ready { sizes: want.sizes, inks });
        self.hang();
    }

    /// What was wanted could not be read: the slate wallpaper takes its place.
    pub fn picture_unreadable(&mut self, pic: Pic) {
        self.unread.insert(pic);
        self.hang();
    }

    /// This from now on, on one output or on all of them. The config file has
    /// to follow.
    pub fn choose(&mut self, show: Show, output: Option<&str>) {
        if let Some(path) = show.path().filter(|path| self.unread.iter().any(|p| p.path == *path)) {
            self.read_again(path);
        }
        let wall = &mut self.config.wallpaper;
        match output {
            Some(output) => drop(wall.on.insert(output.into(), show)),
            None => {
                wall.show = show;
                wall.on.clear();
            }
        }
        self.hang();
    }

    /// The file may be another one under the same name.
    pub fn read_again(&mut self, path: PathBuf) {
        *self.rounds.entry(path).or_default() += 1;
    }

    pub fn read_all_again(&mut self) {
        for path in self.config.wallpaper.all().filter_map(Show::path).collect::<BTreeSet<_>>() {
            self.read_again(path);
        }
    }

    /// An output's own pixels, as it is turned. Known once Hyprland answered.
    pub fn pixels(&self, output: &str) -> Option<(u32, u32)> {
        let m = self.hypr_monitors.iter().find(|m| m.name == output)?;
        let turned = m.transform % 2 == 1;
        Some(if turned { (m.height, m.width) } else { (m.width, m.height) }).filter(|(w, h)| *w > 0 && *h > 0)
    }

    /// Let the paint and the accent follow the picture, the one on `output`
    /// first, or give the user's own colors back. The config file has to
    /// follow. For the color menu too: `None` for any output.
    pub fn colors_from_picture(&mut self, on: bool, output: Option<&str>) {
        self.config.colors.from_picture = on;
        if !on {
            self.give_inks_back();
            return;
        }
        let of = |name: &str| match self.look(name) {
            Base::Picture(pic, _) if self.ready.contains_key(&pic) => Some(pic),
            _ => None,
        };
        if let Some(pic) = output.and_then(of).or_else(|| self.monitors.keys().find_map(|name| of(name))) {
            self.take_inks(&pic);
        }
    }

    /// There is a picture to take the colors of.
    pub fn picture_shows(&self) -> bool {
        self.monitors.keys().any(|name| matches!(self.look(name), Base::Picture(pic, _) if self.ready.contains_key(&pic)))
    }

    fn take_inks(&mut self, pic: &Pic) {
        let Some(inks) = self.ready.get(pic).map(|r| r.inks) else { return };
        let colors = &mut self.config.colors;
        if self.own_inks.is_none() {
            self.own_inks = Some((colors.swirl, colors.accent));
            // Only a preset survives a restart. It does nothing when they are
            // one already, or the design's.
            colors.save_preset();
        }
        self.recolor_from(Some(inks.swirl), Some(inks.accent));
    }

    fn give_inks_back(&mut self) {
        if let Some((swirl, accent)) = self.own_inks.take() {
            self.recolor_from(swirl, accent);
        }
    }

    fn recolor_from(&mut self, swirl: Option<[Rgba; 4]>, accent: Option<Rgba>) {
        let new = Colors { swirl, accent, ..self.config.colors.clone() };
        if new != self.config.colors {
            self.recolor(|c| *c = new);
            self.look_news = true;
        }
    }

    /// The colors or the wallpaper changed by themselves: the config file has
    /// to follow. It says so once.
    pub fn look_news(&mut self) -> bool {
        std::mem::take(&mut self.look_news)
    }

    /// What the last change left behind, and the session of Hyprland.
    pub fn restore_change(&mut self, mark: Option<String>, session: String) {
        (self.change_mark, self.session) = (mark, session);
    }

    fn local(&self) -> DateTime<Local> {
        self.unix.into()
    }

    /// The hour, day or session it is, by the word of the config. A picture
    /// stays for one of them.
    fn period(&self) -> Option<String> {
        Some(match self.config.wallpaper.change {
            Change::Never => return None,
            Change::Hour => self.local().format("%F %H").to_string(),
            Change::Day => self.local().format("%F").to_string(),
            Change::Login => self.session.clone(),
        })
    }

    /// Which wallpapers a change replaces: `None` is the one of all outputs.
    fn changing(&self) -> impl Iterator<Item = (Option<String>, PathBuf)> {
        let wall = &self.config.wallpaper;
        let own = wall.on.iter().map(|(output, show)| (Some(output.clone()), show));
        std::iter::once((None, &wall.show)).chain(own).filter_map(|(output, show)| Some((output, show.path()?)))
    }

    /// When another picture is to come: long ago when it is overdue. `None`
    /// while nothing could change, so that no timer runs.
    pub fn change_at(&self) -> Option<SystemTime> {
        let period = self.period().filter(|_| self.visible && self.changing().next().is_some())?;
        if self.change_mark.as_ref().is_some_and(|mark| *mark != period) {
            return Some(SystemTime::UNIX_EPOCH);
        }
        let hour = TimeDelta::hours(1);
        let now = self.local();
        match self.config.wallpaper.change {
            Change::Hour => Some((now.duration_trunc(hour).ok()? + hour).into()),
            // Midnight may not be there on the day the clocks change.
            Change::Day => {
                let midnight = now.date_naive().succ_opt()?.and_time(chrono::NaiveTime::MIN);
                (0..3).find_map(|h| (midnight + TimeDelta::hours(h)).and_local_timezone(Local).earliest()).map(Into::into)
            }
            Change::Never | Change::Login => None,
        }
    }

    /// It may be time: what has to change, once for each period.
    pub fn change_due(&mut self) -> Vec<(Option<String>, PathBuf)> {
        if self.change_at().is_none_or(|at| at > self.unix) {
            return Vec::new();
        }
        self.change_mark = self.period();
        self.changing().collect()
    }

    /// What to remember of it over a restart. Without one the count starts now.
    pub fn change_mark(&mut self) -> Option<&str> {
        if self.change_mark.is_none() {
            self.change_mark = self.period();
        }
        self.change_mark.as_deref()
    }

    /// Change this often from now on.
    pub(crate) fn set_change(&mut self, change: Change) {
        self.config.wallpaper.change = change;
        self.change_mark = self.period();
    }

    /// Own colors that a picture's replaced before this start are not known.
    pub(crate) fn own_inks_at_start(config: &crate::config::Config) -> Option<Own> {
        (config.colors.from_picture && config.wallpaper.all().any(|show| show.path().is_some())).then_some((None, None))
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Arrival<T> {
    /// The column, falling from above, and every other sheet.
    pub column: T,
    /// Its swirl above the date, opening downward.
    pub top: T,
    /// Its swirl below the date, opening upward, and all paint of [`Sheets`].
    pub bottom: T,
    /// The swirl that fills the screen, opening upward.
    pub full: T,
    /// The inner corner and the date of [`Sheets`], fading in.
    pub inner: T,
    pub date: T,
}

impl Arrival<Tween> {
    /// Every part home.
    pub const fn still() -> Self {
        let home = Tween::still(0.0);
        Arrival { column: home, top: home, bottom: home, full: home, inner: home, date: home }
    }

    /// Every part away, on its way home.
    pub fn playing(now: Duration, pace: Pace) -> Self {
        let d = |ms| pace.decor(ms);
        let away = Tween::still(1.0);
        let mut a = Arrival { column: away, top: away, bottom: away, full: away, inner: away, date: away };
        a.column.retarget(0.0, now, 0, d(480), SLOW);
        a.top.retarget(0.0, now, d(400), d(520), SLOW);
        a.bottom.retarget(0.0, now, d(400), d(700), SLOW);
        a.full.retarget(0.0, now, 0, d(800), SLOW);
        a.inner.retarget(0.0, now, d(440), d(120), EASE);
        a.date.retarget(0.0, now, d(460), d(320), EASE);
        a
    }

    pub fn running(&self, now: Duration) -> bool {
        [self.column, self.top, self.bottom, self.full, self.inner, self.date].iter().any(|t| t.running(now))
    }

    pub fn at(&self, now: Duration) -> Arrival<f32> {
        let at = |t: Tween| t.value(now);
        Arrival { column: at(self.column), top: at(self.top), bottom: at(self.bottom), full: at(self.full), inner: at(self.inner), date: at(self.date) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::ClockTime;
    use crate::config::Config;
    use crate::view::WallView;

    fn state(config: &str) -> State {
        let mut s = State::new(Config::parse(config).unwrap(), ClockTime::hms(10, 9, 0), chrono::NaiveDate::from_ymd_opt(2026, 12, 28).unwrap());
        s.now = Duration::from_secs(5);
        for (name, width, transform) in [("DP-2", 2560, 0), ("DP-3", 3440, 1)] {
            s.hypr_monitors.push(crate::hypr::Monitor { name: name.into(), width, height: 1440, transform, ..Default::default() });
            s.monitor_added(name, (width, 1440));
        }
        s
    }

    #[test]
    fn another_wallpaper_over_ours_is_noticed_and_a_small_surface_is_not() {
        let layer = |monitor: &str, level, pid, w| Layer { monitor: monitor.into(), level, pid, w, h: 1440, ..Default::default() };
        let (ours, theirs) = (layer("DP-3", 1, 7, 3440), layer("DP-3", 1, 9, 3440));
        let (small, other) = (layer("DP-3", 1, 9, 300), layer("DP-2", 1, 9, 2560));
        assert_eq!(covered(&[theirs.clone(), ours.clone(), small, other], 7), [""; 0]);
        assert_eq!(covered(&[ours.clone(), theirs], 7), ["DP-3"]);
        assert_eq!(covered(&[ours, layer("DP-3", 2, 9, 3440)], 7), [""; 0], "above the windows");
    }

    const PICTURE: &str = "[wallpaper]\nshow = \"/x/a.png\"\n";

    fn file(path: &str) -> Show {
        Show::File(path.into())
    }

    fn inks(seed: u8) -> Inks {
        let c = |n| Rgba::from_rgba8(seed, n, 200, 255);
        Inks { swirl: [c(1), c(2), c(3), c(4)], accent: c(5) }
    }

    /// The shell decodes everything that is wanted.
    fn decode(s: &mut State) {
        for (i, want) in s.pictures_wanted().into_iter().enumerate() {
            if !s.picture_held(&want.pic) {
                s.picture_ready(want, inks(10 + i as u8));
            }
        }
    }

    fn wall(s: &State, name: &str) -> WallView {
        s.view_model().walls[name].clone()
    }

    /// The file names of what an output shows, the whole one first.
    fn files(w: &WallView) -> Vec<String> {
        let base = match &w.base {
            Base::Picture(pic, _) => pic.path.display().to_string(),
            base => format!("{base:?}"),
        };
        std::iter::once(base).chain(w.coming.iter().map(|c| c.pic.path.display().to_string())).collect()
    }

    fn after(s: &mut State, ms: u64) {
        s.advance(s.now + Duration::from_millis(ms));
    }

    #[test]
    fn a_wallpaper_is_named_as_in_the_config() {
        for (text, name) in [("slate", "slate"), ("shelf", "shelf"), ("swirl", "swirl"), ("~/w/Night_city-2.JPG", "night city 2"), ("/w/.png", ".png")] {
            let show = Show::try_from(text.to_string()).unwrap();
            assert_eq!((show.to_string().as_str(), show.name().as_str()), (text, name));
        }
        assert!(Show::try_from("w/a.png".to_string()).is_err());
        let home = std::env::home_dir().unwrap();
        assert!(file("~/a.png").same(&file(&home.join("a.png").display().to_string())));
        assert!(!file("~/a.png").same(&Show::Slate));
    }

    #[test]
    fn a_picture_is_wanted_once_per_file_in_the_pixels_of_every_output() {
        let mut s = state(PICTURE);
        let want = s.pictures_wanted();
        assert_eq!(want.len(), 1);
        assert_eq!((want[0].pic.path.to_str(), want[0].sizes.iter().copied().collect::<Vec<_>>()), (Some("/x/a.png"), vec![(1440, 3440), (2560, 1440)]));
        s.choose(file("/x/a.png"), None);
        assert_eq!(s.pictures_wanted(), want);
        s.read_again("/x/a.png".into());
        assert_ne!(s.pictures_wanted(), want);
        // The shell's own file coming back changes nothing.
        let now = s.pictures_wanted();
        s.set_config(Ok(s.config.clone()));
        assert_eq!(s.pictures_wanted(), now);
        s.choose(Show::Swirl, Some("DP-2"));
        assert_eq!(s.pictures_wanted()[0].sizes, [(1440, 3440)].into());
        s.toggle();
        assert_eq!(s.pictures_wanted(), []);
    }

    #[test]
    fn the_old_one_stays_until_the_new_one_is_decoded_and_covers_it() {
        let mut s = state(PICTURE);
        assert_eq!(files(&wall(&s, "DP-2")), ["Bare"]);
        decode(&mut s);
        after(&mut s, 900);
        assert_eq!(files(&wall(&s, "DP-2")), ["/x/a.png"]);
        let old = s.pictures_wanted()[0].pic.clone();
        s.choose(file("/x/b.png"), None);
        after(&mut s, 400);
        assert_eq!(files(&wall(&s, "DP-2")), ["/x/a.png"], "nothing moves before the pixels are there");
        assert!(!s.view_model().motion);
        decode(&mut s);
        after(&mut s, 700);
        let w = wall(&s, "DP-2");
        assert_eq!((files(&w), w.coming[0].ms.round()), (vec!["/x/a.png".into(), "/x/b.png".into()], 700.0));
        assert!(s.picture_held(&old) && s.view_model().motion);
        after(&mut s, 101);
        assert_eq!(files(&wall(&s, "DP-2")), ["/x/b.png"]);
        assert!(!s.picture_held(&old), "and its pixels can go");
        assert!(!s.view_model().motion);
    }

    #[test]
    fn a_second_choice_starts_over_what_is_on_screen() {
        let mut s = state(PICTURE);
        decode(&mut s);
        after(&mut s, 900);
        for (path, ms) in [("/x/b.png", 300), ("/x/c.png", 100)] {
            s.choose(file(path), None);
            decode(&mut s);
            after(&mut s, ms);
        }
        assert_eq!(files(&wall(&s, "DP-2")), ["/x/a.png", "/x/b.png", "/x/c.png"]);
        after(&mut s, 500);
        assert_eq!(files(&wall(&s, "DP-2")), ["/x/b.png", "/x/c.png"]);
        // Without motion it is there at once.
        s.config.motion.decor_ms = 0;
        s.choose(file("/x/d.png"), None);
        decode(&mut s);
        assert_eq!(files(&wall(&s, "DP-2")), ["/x/d.png"]);
        assert!(!s.view_model().motion);
    }

    #[test]
    fn a_picture_in_the_column_keeps_the_date_the_dots_and_the_clock() {
        let mut s = state("[wallpaper]\nshow = \"swirl\"\nfit = \"column\"\n");
        s.choose(file("/x/a.png"), None);
        assert_eq!(files(&wall(&s, "DP-2")), ["Swirl"]);
        decode(&mut s);
        let w = wall(&s, "DP-2");
        assert_eq!((files(&w), w.arrival.column, w.date.as_str()), (vec!["Slate".into(), "/x/a.png".into()], 0.0, "28 december"));
        after(&mut s, 919);
        assert_eq!(wall(&s, "DP-2").coming.len(), 1, "its lower window starts later");
        after(&mut s, 2);
        let vm = s.view_model();
        let w = &vm.walls["DP-2"];
        assert_eq!((w.base.has_column(), w.base.paints(), w.date.as_str()), (true, false, "28 december"));
        assert!(vm.tick && !vm.motion);
        // To the whole screen: over the column, without decoding it again.
        s.config.wallpaper.fit = Fit::Screen;
        s.hang();
        after(&mut s, 100);
        assert_eq!(files(&wall(&s, "DP-2")), ["/x/a.png", "/x/a.png"]);
        after(&mut s, 800);
        assert!(!wall(&s, "DP-2").base.has_column());
    }

    #[test]
    fn the_sheets_arrive_have_their_own_dots_and_are_there_at_once_without_motion() {
        let show = |s: &mut State, sheets| s.choose(Show::Sheets(sheets), None);
        let mut s = state("[wallpaper]\nshow = \"rails\"\n[wallpaper.on]\nDP-3 = \"slate\"\n");
        assert_eq!((files(&wall(&s, "DP-2")), files(&wall(&s, "DP-3"))), (vec!["Sheets(Rails)".into()], vec!["Slate".into()]));
        after(&mut s, 200);
        show(&mut s, Sheets::Shelf);
        let w = wall(&s, "DP-2");
        assert_eq!((w.arrival.column, w.arrival.bottom, w.arrival.date, w.date.as_str()), (1.0, 1.0, 1.0, "28 december"), "the old one is gone at once");
        assert_eq!(w.dots, Sheets::Shelf.still());
        after(&mut s, 1200);
        assert!(!s.view_model().motion && s.view_model().tick && s.view_model().paint.is_some());
        // Its dots move, and wait where they are while another one is there.
        for i in 1..200 {
            s.paint_tick(Duration::from_millis(i * 100));
        }
        let dots = wall(&s, "DP-2").dots;
        assert_ne!(dots, Sheets::Shelf.still());
        show(&mut s, Sheets::Corner);
        assert_eq!(wall(&s, "DP-2").dots, Sheets::Corner.still());
        show(&mut s, Sheets::Shelf);
        assert_eq!(wall(&s, "DP-2").dots, dots);
        // Nothing to paint under a fullscreen window.
        s.config.bar.swirl = false;
        s.set_fullscreen_monitors(&["DP-2".into(), "DP-3".into()]);
        assert_eq!((s.view_model().paint, wall(&s, "DP-2").phase), (None, 0.0));
        s.set_fullscreen_monitors(&[]);
        // No motion of decoration: in place, and the paint stands still.
        s.config.motion.decor_ms = 0;
        show(&mut s, Sheets::Pair);
        let w = wall(&s, "DP-2");
        assert_eq!((w.arrival, w.phase, w.dots), (Arrival::default(), 0.0, Sheets::Pair.still()));
        assert_eq!((s.view_model().motion, s.view_model().paint), (false, None));
        // The same with a still paint.
        s.config = Config::parse("[swirl]\nmode = \"still\"\n").unwrap();
        show(&mut s, Sheets::Corner);
        assert_eq!(wall(&s, "DP-2").arrival, Arrival::default());
        assert_eq!((s.view_model().motion, s.view_model().paint), (false, None));
    }

    #[test]
    fn a_picture_that_cannot_be_read_gives_way_to_slate_until_it_is_chosen_again() {
        let mut s = state(PICTURE);
        let pic = s.pictures_wanted()[0].pic.clone();
        s.picture_unreadable(pic);
        assert_eq!((files(&wall(&s, "DP-2")), s.pictures_wanted()), (vec!["Slate".into()], vec![]));
        assert_eq!(wall(&s, "DP-2").arrival.column, 1.0, "which arrives");
        s.choose(file("/x/a.png"), None);
        assert_eq!(s.pictures_wanted().len(), 1);
    }

    #[test]
    fn a_picture_costs_nothing_once_it_is_there() {
        let mut s = state(PICTURE);
        decode(&mut s);
        after(&mut s, 900);
        let a = s.view_model();
        assert!(!a.motion);
        assert_eq!(a.walls["DP-3"].pixels, Some((1440, 3440)));
        s.now = Duration::from_secs(7);
        s.paint_tick(s.now);
        s.tick(ClockTime::hms(10, 10, 0));
        assert_eq!(s.view_model().walls, a.walls);
        s.config.bar.swirl = false;
        assert_eq!(s.view_model().paint, None);
    }

    #[test]
    fn one_screen_can_have_its_own() {
        let mut s = state("");
        s.choose(file("/x/a.png"), Some("DP-3"));
        decode(&mut s);
        after(&mut s, 900);
        assert_eq!((files(&wall(&s, "DP-2")), files(&wall(&s, "DP-3"))), (vec!["Slate".into()], vec!["/x/a.png".into()]));
        s.choose(Show::Swirl, None);
        assert_eq!((files(&wall(&s, "DP-3")), s.config.wallpaper.on.len()), (vec!["Swirl".into()], 0));
    }

    #[test]
    fn the_colors_follow_the_picture_and_come_back() {
        let mut s = state("[colors]\nfrom_picture = true\naccent = \"#123456\"\n");
        let own = s.config.colors.clone();
        let accent = |s: &State| s.view_model().walls["DP-2"].palette.accent_fill;
        s.choose(file("/x/a.png"), None);
        assert!(!s.look_news(), "not before it is seen");
        s.picture_ready(s.pictures_wanted()[0].clone(), inks(1));
        assert_eq!((accent(&s), s.config.colors.swirl), (inks(1).accent, Some(inks(1).swirl)));
        assert!(s.look_news() && !s.look_news(), "the file follows, once");
        assert_eq!(s.config.colors.preset.len(), 1, "the user's own are a preset, in case of a restart");
        s.choose(file("/x/b.png"), None);
        s.picture_ready(s.pictures_wanted()[0].clone(), inks(2));
        assert_eq!((accent(&s), s.config.colors.preset.len()), (inks(2).accent, 1));
        // Slate has the user's own again, and the button gives them back too.
        s.choose(Show::Slate, None);
        assert_eq!((s.config.colors.own(), s.config.colors.from_picture), (own.own(), true));
        s.choose(file("/x/c.png"), None);
        s.picture_ready(s.pictures_wanted()[0].clone(), inks(3));
        s.colors_from_picture(false, None);
        assert_eq!((s.config.colors.own(), s.config.colors.from_picture), (own.own(), false));
        s.colors_from_picture(true, Some("DP-2"));
        assert_eq!(accent(&s), inks(3).accent);
    }

    #[test]
    fn after_a_start_the_colors_in_the_file_stay() {
        let text = format!("[colors]\nfrom_picture = true\nswirl = [\"#111111\", \"#222222\", \"#333333\", \"#444444\"]\n{PICTURE}");
        let mut s = state(&text);
        let was = s.config.colors.clone();
        decode(&mut s);
        after(&mut s, 900);
        assert!(s.config.colors == was && !s.look_news());
        // Written by hand, without the colors: they are taken.
        let mut s = state(&format!("[colors]\nfrom_picture = true\n{PICTURE}"));
        decode(&mut s);
        assert!(s.config.colors.swirl.is_some() && s.look_news());
        // What they were before that start nobody knows: the design's.
        s.choose(Show::Swirl, None);
        assert_eq!(s.config.colors.swirl, None);
    }

    fn clock(s: &mut State, text: &str) {
        let at = chrono::NaiveDateTime::parse_from_str(text, "%F %H:%M").unwrap().and_local_timezone(Local).unwrap();
        s.set_clock(at.into());
    }

    fn at(s: &State) -> Option<String> {
        s.change_at().map(|at| if at == SystemTime::UNIX_EPOCH { "overdue".into() } else { DateTime::<Local>::from(at).format("%F %H:%M").to_string() })
    }

    #[test]
    fn another_picture_comes_once_per_hour_day_or_session() {
        let mut s = state(PICTURE);
        s.restore_change(None, "one".into());
        clock(&mut s, "2026-12-28 10:09");
        assert_eq!((at(&s), s.change_mark()), (None, None));
        s.set_change(Change::Hour);
        assert_eq!(at(&s).as_deref(), Some("2026-12-28 11:00"));
        assert_eq!(s.change_due(), []);
        clock(&mut s, "2026-12-28 11:00");
        assert_eq!(at(&s).as_deref(), Some("overdue"));
        assert_eq!(s.change_due(), [(None, "/x/a.png".into())]);
        assert_eq!((s.change_due(), at(&s).as_deref()), (vec![], Some("2026-12-28 12:00")), "once");
        s.set_change(Change::Day);
        assert_eq!((at(&s).as_deref(), s.change_mark()), (Some("2026-12-29 00:00"), Some("2026-12-28")));
        s.set_change(Change::Login);
        assert_eq!((at(&s), s.change_mark()), (None, Some("one")));
        s.toggle();
        s.set_change(Change::Hour);
        assert_eq!(at(&s), None, "nobody sees it while hidden");
    }

    #[test]
    fn what_was_missed_while_the_shell_was_off_comes_at_the_start() {
        for (change, mark, due) in [("day", "2026-12-27", true), ("day", "2026-12-28", false), ("login", "one", true), ("login", "two", false)] {
            let mut s = state(&format!("[wallpaper]\nshow = \"/x/a.png\"\nchange = \"{change}\"\n[wallpaper.on]\nDP-3 = \"/x/b.png\"\n"));
            s.restore_change(Some(mark.into()), "two".into());
            clock(&mut s, "2026-12-28 08:00");
            assert_eq!(s.change_due().len(), if due { 2 } else { 0 }, "{change} {mark}");
        }
        // The first time ever there was nothing to miss, and slate stays.
        let mut s = state("[wallpaper]\nchange = \"login\"\n");
        s.restore_change(Some("one".into()), "two".into());
        assert_eq!(s.change_due(), []);
        s.restore_change(None, "two".into());
        assert_eq!(s.change_mark(), Some("two"));
    }

    #[test]
    fn the_column_falls_and_its_windows_open_after_it() {
        let ms = Duration::from_millis;
        let a = Arrival::playing(ms(0), Pace::DESIGN);
        let start = a.at(ms(0));
        assert_eq!((start.column, start.top, start.bottom, start.full), (1.0, 1.0, 1.0, 1.0));
        let mid = a.at(ms(480));
        assert_eq!(mid.column, 0.0);
        assert!(mid.top < 1.0 && mid.top > 0.0);
        // The lower window is the last part: 400 + 700 ms.
        assert!(a.running(ms(1099)) && !a.running(ms(1100)));
        // The date of the sheets fades in from 460 to 780 ms.
        assert_eq!((a.at(ms(460)).date, a.at(ms(560)).inner, a.at(ms(780)).date), (1.0, 0.0, 0.0));
        let off = Arrival::playing(ms(0), Pace { controls: 1.0, decor: 0.0 });
        assert!(!off.running(ms(0)) && off.at(ms(0)).bottom == 0.0);
    }
}

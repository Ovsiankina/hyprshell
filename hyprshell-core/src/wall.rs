//! The wallpaper: which of its three kinds it is, and where the parts that
//! arrive slowly are right now, 1 away and 0 home. The kind and the picture are
//! in the config; what the shell decodes for it is a [`Want`].

use crate::config::Wall;
use crate::motion::{Pace, SLOW, Tween};
use crate::state::State;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Wallpaper {
    /// One swirl column with the date in its notch, a ghost clock and the
    /// dot field, on plain ground.
    #[default]
    Slate,
    /// The swirl fills the screen.
    Swirl,
    /// An image file fills the screen, with nothing over it.
    Picture,
}

/// A picture to decode, once, for outputs of these sizes in pixels.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Want {
    pub path: PathBuf,
    pub sizes: BTreeSet<(u32, u32)>,
    /// Another one when the same file is to be read again.
    pub round: u32,
}

impl State {
    /// The kind on screen: a picture that cannot be read is none.
    pub fn wall_kind(&self) -> Wallpaper {
        match self.config.wallpaper.kind {
            Wallpaper::Picture if self.picture_failed => Wallpaper::Slate,
            kind => kind,
        }
    }

    /// The next kind, arriving from the start. Without a picture in the config
    /// there are two. The file has to follow, here and in [`State::choose_picture`].
    pub fn switch_wallpaper(&mut self) {
        let wall = &self.config.wallpaper;
        let kind = match self.wall_kind() {
            Wallpaper::Slate => Wallpaper::Swirl,
            Wallpaper::Swirl if !wall.picture.is_empty() && !self.picture_failed => Wallpaper::Picture,
            Wallpaper::Swirl | Wallpaper::Picture => Wallpaper::Slate,
        };
        self.set_wall(Wall { kind, ..wall.clone() });
    }

    /// This file from now on, read again also when it is the one of before.
    pub fn choose_picture(&mut self, path: &str) {
        self.read_picture_again();
        self.set_wall(Wall { kind: Wallpaper::Picture, picture: path.into(), ..self.config.wallpaper.clone() });
    }

    pub fn read_picture_again(&mut self) {
        self.picture_round += 1;
        self.picture_failed = false;
    }

    pub(crate) fn set_wall(&mut self, wall: Wall) {
        let before = self.wall_kind();
        if wall.picture != self.config.wallpaper.picture {
            self.picture_failed = false;
        }
        self.config.wallpaper = wall;
        if self.wall_kind() != before {
            self.wall = Arrival::playing(self.now, self.config.motion.pace());
        }
    }

    /// `None` while no picture is to be seen: what was decoded can go.
    pub fn picture_wanted(&self) -> Option<Want> {
        let shown = self.visible && self.wall_kind() == Wallpaper::Picture;
        let sizes: BTreeSet<_> = self.monitors.keys().filter_map(|name| self.pixels(name)).collect();
        (shown && !sizes.is_empty()).then(|| Want { path: self.config.wallpaper.path(), sizes, round: self.picture_round })
    }

    /// An output's own pixels, as it is turned. Known once Hyprland answered.
    pub fn pixels(&self, output: &str) -> Option<(u32, u32)> {
        let m = self.hypr_monitors.iter().find(|m| m.name == output)?;
        let turned = m.transform % 2 == 1;
        Some(if turned { (m.height, m.width) } else { (m.width, m.height) }).filter(|(w, h)| *w > 0 && *h > 0)
    }

    /// What was wanted could not be read: the slate wallpaper takes its place.
    pub fn picture_unreadable(&mut self) {
        let before = self.wall_kind();
        self.picture_failed = true;
        if self.wall_kind() != before {
            self.wall = Arrival::playing(self.now, self.config.motion.pace());
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Arrival<T> {
    /// The column, falling from above.
    pub column: T,
    /// Its swirl above the date, opening downward.
    pub top: T,
    /// Its swirl below the date, opening upward.
    pub bottom: T,
    /// The swirl that fills the screen, opening upward.
    pub full: T,
}

impl Arrival<f32> {
    pub const HOME: Self = Arrival { column: 0.0, top: 0.0, bottom: 0.0, full: 0.0 };
}

impl Arrival<Tween> {
    /// Every part away, on its way home.
    pub fn playing(now: Duration, pace: Pace) -> Self {
        let d = |ms| pace.decor(ms);
        let mut a = Arrival { column: Tween::still(1.0), top: Tween::still(1.0), bottom: Tween::still(1.0), full: Tween::still(1.0) };
        a.column.retarget(0.0, now, 0, d(480), SLOW);
        a.top.retarget(0.0, now, d(400), d(520), SLOW);
        a.bottom.retarget(0.0, now, d(400), d(700), SLOW);
        a.full.retarget(0.0, now, 0, d(800), SLOW);
        a
    }

    pub fn running(&self, now: Duration) -> bool {
        [self.column, self.top, self.bottom, self.full].iter().any(|t| t.running(now))
    }

    pub fn at(&self, now: Duration) -> Arrival<f32> {
        Arrival { column: self.column.value(now), top: self.top.value(now), bottom: self.bottom.value(now), full: self.full.value(now) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::ClockTime;
    use crate::config::Config;

    fn state(config: &str) -> State {
        let mut s = State::new(Config::parse(config).unwrap(), ClockTime::hms(10, 9, 0), chrono::NaiveDate::from_ymd_opt(2026, 12, 28).unwrap());
        s.now = Duration::from_secs(5);
        for (name, width, transform) in [("DP-2", 2560, 0), ("DP-3", 3440, 1)] {
            s.monitor_added(name, (width, 1440));
            s.hypr_monitors.push(crate::hypr::Monitor { name: name.into(), width, height: 1440, transform, ..Default::default() });
        }
        s
    }

    const PICTURE: &str = "[wallpaper]\nkind = \"picture\"\npicture = \"/x/a.png\"\n";

    #[test]
    fn the_kinds_go_round_and_a_picture_only_when_there_is_one() {
        let round = |mut s: State| {
            std::array::from_fn::<_, 4, _>(|_| {
                s.switch_wallpaper();
                s.config.wallpaper.kind
            })
        };
        use Wallpaper::*;
        assert_eq!(round(state("")), [Swirl, Slate, Swirl, Slate]);
        assert_eq!(round(state(PICTURE)), [Slate, Swirl, Picture, Slate]);
    }

    #[test]
    fn a_picture_is_wanted_once_per_file_in_the_pixels_of_every_output() {
        let mut s = state(PICTURE);
        let want = s.picture_wanted().unwrap();
        assert_eq!((want.path.to_str(), want.sizes.iter().copied().collect::<Vec<_>>()), (Some("/x/a.png"), vec![(1440, 3440), (2560, 1440)]));
        s.choose_picture("/x/a.png");
        assert_ne!(s.picture_wanted().unwrap(), want, "asked for by hand it is read again");
        // The shell's own file coming back changes nothing.
        let now = s.picture_wanted();
        s.set_config(Ok(s.config.clone()));
        assert_eq!(s.picture_wanted(), now);
        s.toggle();
        assert_eq!(s.picture_wanted(), None);
    }

    #[test]
    fn a_picture_that_cannot_be_read_gives_way_to_slate_until_another_is_chosen() {
        let mut s = state(PICTURE);
        s.picture_unreadable();
        assert_eq!((s.wall_kind(), s.picture_wanted()), (Wallpaper::Slate, None));
        assert_eq!(s.view_model().walls["DP-2"].arrival.full, 1.0, "which arrives");
        s.switch_wallpaper();
        s.switch_wallpaper();
        assert_eq!(s.config.wallpaper.kind, Wallpaper::Slate, "and it is passed over");
        s.choose_picture("/x/b.png");
        assert_eq!(s.wall_kind(), Wallpaper::Picture);
    }

    #[test]
    fn a_picture_costs_nothing_once_it_is_there() {
        let mut s = state(PICTURE);
        let a = s.view_model();
        assert!(!a.motion);
        assert_eq!(a.walls["DP-3"].pixels, Some((1440, 3440)));
        s.now = Duration::from_secs(6);
        s.paint_tick(s.now);
        s.tick(ClockTime::hms(10, 10, 0));
        assert_eq!(s.view_model().walls, a.walls);
        s.config.bar.swirl = false;
        assert_eq!(s.view_model().paint, None);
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
        let off = Arrival::playing(ms(0), Pace { controls: 1.0, decor: 0.0 });
        assert!(!off.running(ms(0)) && off.at(ms(0)).bottom == 0.0);
    }
}

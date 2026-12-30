//! The star that flashes in the middle of a window that gets the focus: three,
//! four or five needles, another one every time.

use crate::color::Rgba;
use crate::hypr;
use crate::state::State;
use std::hash::{BuildHasher, RandomState};
use std::time::Duration;

/// From tip to tip, in logical pixels.
pub const SIZE: u32 = 64;
/// How many branches, and whether it stands on its head: half a branch further.
const SHAPES: [(u8, bool); 6] = [(3, false), (3, true), (4, false), (4, true), (5, false), (5, true)];

/// It is whole at once, to be seen, and then the dither takes it.
const HOLD: Duration = Duration::from_millis(50);
const GO: Duration = Duration::from_millis(80);
/// Hyprland slides a workspace in: a mark during that is not seen.
// shortcut: the speed of `workspaces` in the user's Hyprland config, ask Hyprland for it when that changes often
const LAND: Duration = Duration::from_millis(420);

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Star {
    /// The window that had the focus last. A panel that takes the keyboard
    /// and gives it back is no news.
    window: Option<String>,
    lands: Duration,
    /// Which of [`SHAPES`] was the last.
    shape: usize,
    flash: Option<Flash>,
}

#[derive(Clone, PartialEq, Debug)]
struct Flash {
    output: String,
    /// The corner of its surface on the monitor.
    at: (i32, i32),
    from: Duration,
}

#[derive(Clone, PartialEq, Debug)]
pub struct StarView {
    pub output: String,
    /// See [`Flash::at`].
    pub at: (i32, i32),
    pub branches: u8,
    /// Half a branch further.
    pub turned: bool,
    /// How much of it the dither has taken: 0 is whole, 1 is nothing.
    pub gone: f32,
    pub fill: Rgba,
}

impl State {
    /// Hyprland says who has the focus, also for a new title. Whether to ask
    /// where that window is, for [`star_at`](Self::star_at).
    pub fn star_focus(&mut self, window: Option<String>) -> bool {
        let news = window.is_some() && window != self.star.window;
        if news {
            self.star.window = window;
        }
        news && self.stars()
    }

    /// Another workspace slides in. Its window is asked for too, because it
    /// may be the one that had the focus last.
    pub fn star_slides(&mut self) -> bool {
        self.star.lands = self.now + LAND;
        self.stars()
    }

    pub fn star_at(&mut self, window: Option<&hypr::Client>, monitors: &[hypr::Monitor]) {
        // Any but the last. A new `RandomState` has new keys: chance enough.
        let step = 1 + RandomState::new().hash_one(0) as usize % (SHAPES.len() - 1);
        self.star.shape = (self.star.shape + step) % SHAPES.len();
        self.star.flash = window.filter(|w| self.stars() && w.fullscreen & 2 == 0).and_then(|w| {
            let m = monitors.iter().find(|m| m.id == w.monitor)?;
            let half = SIZE as i32 / 2;
            let at = (w.at.0 + w.size.0 / 2 - half - m.x, w.at.1 + w.size.1 / 2 - half - m.y);
            Some(Flash { output: m.name.clone(), at, from: self.now.max(self.star.lands) })
        });
    }

    fn stars(&self) -> bool {
        self.visible && !self.game_mode.on && self.config.motion.adhd_focus && self.config.motion.decor_ms > 0
    }

    pub(crate) fn star_view(&self, fill: Rgba) -> Option<StarView> {
        let f = self.star.flash.as_ref().filter(|f| self.stars() && self.monitors.contains_key(&f.output))?;
        let pace = self.config.motion.pace().decor;
        let since = self.now.checked_sub(f.from)?;
        let gone = since.saturating_sub(HOLD.mul_f32(pace)).div_duration_f32(GO.mul_f32(pace));
        let (branches, turned) = SHAPES[self.star.shape];
        (gone < 1.0).then(|| StarView { output: f.output.clone(), at: f.at, branches, turned, gone, fill })
    }

    /// When it comes, if it waits.
    pub(crate) fn star_comes(&self) -> Option<Duration> {
        self.star.flash.as_ref().map(|f| f.from).filter(|from| *from > self.now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::ClockTime;
    use crate::config::{Config, Look};
    use crate::controls::{Order, Tile};
    use crate::state::MonitorState;

    fn state() -> State {
        let mut s = State::new(Config::with_bar(), ClockTime::hms(10, 9, 30), chrono::NaiveDate::from_ymd_opt(2026, 12, 29).unwrap());
        s.monitors.insert("DP-2".into(), MonitorState { size: (2560, 1440), fullscreen: false });
        s.advance(ms(7000));
        // The wallpaper has arrived by then.
        s.advance(ms(9000));
        s
    }

    fn ms(v: u64) -> Duration {
        Duration::from_millis(v)
    }

    fn window(fullscreen: u8) -> hypr::Client {
        hypr::Client { address: "0x1".into(), at: (469, 1447), size: (1000, 600), fullscreen, ..Default::default() }
    }

    fn put(s: &mut State, fullscreen: u8) {
        let m: hypr::Monitor = serde_json::from_str(r#"{"id":0,"name":"DP-2","x":462,"y":1440}"#).unwrap();
        s.star_at(Some(&window(fullscreen)), &[m]);
    }

    fn view(s: &State) -> Option<StarView> {
        s.view_model().star
    }

    #[test]
    fn it_flashes_in_the_middle_of_the_window_and_goes() {
        let mut s = state();
        assert!(s.star_focus(Some("0x1".into())));
        put(&mut s, 0);
        let v = view(&s).unwrap();
        assert_eq!((v.output.as_str(), v.at, v.gone), ("DP-2", (7 + 500 - 32, 7 + 300 - 32), 0.0));
        let ink = Rgba::new(0.1, 0.2, 0.3, 1.0);
        assert_eq!(s.star_view(ink).unwrap().fill, ink);
        assert!(s.view_model().motion);
        s.advance(ms(9050));
        assert_eq!(view(&s).unwrap().gone, 0.0, "whole");
        s.advance(ms(9090));
        assert!((0.1..0.9).contains(&view(&s).unwrap().gone));
        s.advance(ms(9130));
        assert_eq!(view(&s), None);
        assert!(!s.view_model().motion, "nothing runs after it");
    }

    #[test]
    fn no_shape_comes_twice_in_a_row() {
        let mut s = state();
        let mut last = None;
        for _ in 0..200 {
            put(&mut s, 0);
            let v = view(&s).unwrap();
            let shape = (v.branches, v.turned);
            assert_ne!(last.replace(shape), Some(shape));
        }
    }

    #[test]
    fn a_title_or_a_panel_is_no_news() {
        let mut s = state();
        assert!(s.star_focus(Some("0x1".into())));
        assert!(!s.star_focus(Some("0x1".into())));
        assert!(!s.star_focus(None));
        assert!(!s.star_focus(Some("0x1".into())));
        assert!(s.star_focus(Some("0x2".into())));
    }

    #[test]
    fn it_waits_until_the_workspace_has_landed() {
        let mut s = state();
        assert!(s.star_slides());
        put(&mut s, 0);
        let vm = s.view_model();
        assert_eq!((vm.star, vm.motion), (None, false), "no frames while it waits");
        assert!(vm.wake.is_some_and(|w| w <= ms(9420)));
        s.advance(ms(9420));
        assert_eq!(view(&s).unwrap().gone, 0.0);
    }

    #[test]
    fn not_in_game_mode_nor_over_a_fullscreen_window_nor_without_motion() {
        let mut s = state();
        put(&mut s, 2);
        assert_eq!(view(&s), None);
        put(&mut s, 1);
        assert!(view(&s).is_some(), "maximized is a window like others");
        s.game_mode.on = true;
        assert_eq!(view(&s), None);
        assert!(!s.star_focus(Some("0x3".into())) && !s.star_slides());
        s.game_mode.on = false;
        s.config.motion.decor_ms = 0;
        assert_eq!(view(&s), None);
    }

    #[test]
    fn the_button_turns_it_off_and_on_and_the_file_remembers() {
        let mut s = state();
        assert!(s.tile(Tile::AdhdFocus).on);
        put(&mut s, 0);
        assert_eq!(s.press_tile(Tile::AdhdFocus), Order::Save);
        assert_eq!((view(&s), s.tile(Tile::AdhdFocus).on), (None, false));
        assert!(!s.star_focus(Some("0x3".into())), "nobody is asked where the window is");

        let file = std::env::temp_dir().join(format!("hyprshell-adhd-focus-{}.toml", std::process::id()));
        std::fs::write(&file, "[motion]\ndecor_ms = 900 # mine\n").unwrap();
        let look = Look { adhd_focus: s.config.motion.adhd_focus, ..Look::of(&crate::config::Config::load(&file).unwrap()) };
        crate::config::write_look(&file, &look).unwrap();
        let kept = crate::config::Config::load(&file).unwrap().motion;
        std::fs::remove_file(crate::config::local_path(&file)).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert_eq!((kept.decor_ms, kept.adhd_focus), (900, false));

        s.press_tile(Tile::AdhdFocus);
        assert!(s.star_focus(Some("0x4".into())));
    }

    #[test]
    fn an_empty_workspace_has_none() {
        let mut s = state();
        put(&mut s, 0);
        s.star_at(None, &[]);
        assert_eq!(view(&s), None);
    }
}

//! The mark that flashes in the middle of a window that gets the focus: one of
//! ten needles, another one every time.

use crate::color::Rgba;
use crate::hypr;
use crate::state::State;
use std::hash::{BuildHasher, RandomState};
use std::time::Duration;

/// From tip to tip, in logical pixels.
pub const SIZE: u32 = 96;
/// The most corners a shape has.
pub const MAX_CORNERS: usize = 16;
/// The corners of a shape around its middle, y down: 1 is half of [`SIZE`].
pub type Corners = &'static [[f32; 2]];

/// Shapes of the password field (`shapes.rs`) with every corner a point.
const SHAPES: [Corners; 10] = [
    // star
    &[[0.0, -1.0], [0.15, -0.15], [1.0, 0.0], [0.15, 0.15], [0.0, 1.0], [-0.15, 0.15], [-1.0, 0.0], [-0.15, -0.15]],
    // tri
    &[[0.0, -1.0], [0.18, -0.1], [0.87, 0.5], [0.0, 0.21], [-0.87, 0.5], [-0.18, -0.1]],
    // kite
    &[[0.0, -1.0], [0.3, 0.0], [0.0, 1.0], [-0.3, 0.0]],
    // hex
    &[
        [0.0, -1.0], [0.13, -0.225], [0.87, -0.5], [0.26, 0.0], [0.87, 0.5], [0.13, 0.225],
        [0.0, 1.0], [-0.13, 0.225], [-0.87, 0.5], [-0.26, 0.0], [-0.87, -0.5], [-0.13, -0.225],
    ],
    // burst
    &[
        [0.0, -1.0], [0.1, -0.24], [0.42, -0.42], [0.24, -0.1], [1.0, 0.0], [0.24, 0.1], [0.42, 0.42], [0.1, 0.24],
        [0.0, 1.0], [-0.1, 0.24], [-0.42, 0.42], [-0.24, 0.1], [-1.0, 0.0], [-0.24, -0.1], [-0.42, -0.42], [-0.1, -0.24],
    ],
    // cross
    &[[0.7, -0.7], [0.21, 0.0], [0.7, 0.7], [0.0, 0.21], [-0.7, 0.7], [-0.21, 0.0], [-0.7, -0.7], [0.0, -0.21]],
    // leaf
    &[[0.7, -0.7], [0.3, 0.1], [-0.7, 0.7], [-0.1, -0.3]],
    // step
    &[[0.25, -1.0], [-0.42, 0.14], [-0.05, 0.08], [-0.25, 1.0], [0.42, -0.14], [0.05, -0.08]],
    // splat
    &[[-0.15, -1.0], [0.1, -0.28], [0.8, -0.6], [0.3, -0.08], [0.95, 0.3], [0.22, 0.2], [0.1, 0.95], [-0.1, 0.25], [-0.9, 0.45], [-0.22, -0.12]],
    // drip
    &[[0.0, -0.7], [0.14, -0.32], [0.6, -0.3], [0.18, -0.06], [0.0, 1.0], [-0.18, -0.06], [-0.6, -0.3], [-0.14, -0.32]],
];

/// The line around it is white in both modes, as David wants it.
const LINE: Rgba = Rgba::new(1.0, 1.0, 1.0, 1.0);
/// It comes out of its dither, stands whole, and goes back into it.
const COME: Duration = Duration::from_millis(30);
const HOLD: Duration = Duration::from_millis(70);
const GO: Duration = Duration::from_millis(120);
/// How much of it is missing in its first frame.
const FIRST: f32 = 0.5;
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
    pub corners: Corners,
    /// How much of it the dither has taken: 0 is whole, 1 is nothing.
    pub gone: f32,
    pub fill: Rgba,
    pub line: Rgba,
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
        self.visible && !self.game_mode.on && self.config.motion.decor_ms > 0
    }

    pub(crate) fn star_view(&self, fill: Rgba) -> Option<StarView> {
        let f = self.star.flash.as_ref().filter(|f| self.stars() && self.monitors.contains_key(&f.output))?;
        let pace = self.config.motion.pace().decor;
        let since = self.now.checked_sub(f.from)?;
        let [come, hold, go] = [COME, HOLD, GO].map(|d| d.mul_f32(pace));
        let gone = match since.checked_sub(come) {
            None => FIRST * (1.0 - since.div_duration_f32(come)),
            Some(stands) => stands.saturating_sub(hold).div_duration_f32(go),
        };
        (gone < 1.0).then(|| StarView { output: f.output.clone(), at: f.at, corners: SHAPES[self.star.shape], gone, fill, line: LINE })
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
    use crate::config::Config;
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
        assert_eq!((v.output.as_str(), v.at, v.gone), ("DP-2", (7 + 500 - 48, 7 + 300 - 48), FIRST));
        let ink = Rgba::new(0.1, 0.2, 0.3, 1.0);
        let inked = s.star_view(ink).unwrap();
        assert_eq!((inked.fill, inked.line), (ink, LINE));
        assert!(s.view_model().motion);
        s.advance(ms(9030));
        assert_eq!(view(&s).unwrap().gone, 0.0, "whole");
        s.advance(ms(9160));
        assert!((0.1..0.9).contains(&view(&s).unwrap().gone));
        s.advance(ms(9220));
        assert_eq!(view(&s), None);
        assert!(!s.view_model().motion, "nothing runs after it");
    }

    #[test]
    fn no_shape_comes_twice_in_a_row_and_all_fit() {
        let mut s = state();
        let mut last = None;
        for _ in 0..200 {
            put(&mut s, 0);
            let corners = view(&s).unwrap().corners;
            assert_ne!(last.replace(corners), Some(corners));
        }
        for corners in SHAPES {
            assert!(corners.len() <= MAX_CORNERS);
            assert!(corners.iter().flatten().all(|v| v.abs() <= 1.0));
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
        assert_eq!(view(&s).unwrap().gone, FIRST);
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
    fn an_empty_workspace_has_none() {
        let mut s = state();
        put(&mut s, 0);
        s.star_at(None, &[]);
        assert_eq!(view(&s), None);
    }
}

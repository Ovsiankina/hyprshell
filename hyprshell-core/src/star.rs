//! The star that flashes in the top right corner of a window that gets the focus.

use crate::color::Rgba;
use crate::hypr;
use crate::motion::SHUT;
use crate::state::State;
use crate::theme::size;
use std::time::Duration;

/// From tip to tip, in logical pixels.
pub const SIZE: u32 = 90;
/// From the edges of the window to its tips.
const INSET: i32 = size::SPACE_3 as i32;
/// White in both modes, as David wants it, and half there.
const COLOR: Rgba = Rgba::new(1.0, 1.0, 1.0, 0.5);
/// It stands whole for this long, then it shrinks.
const HOLD: Duration = Duration::from_millis(70);
const SHRINK: Duration = Duration::from_millis(150);
/// Hyprland slides a workspace in: a star during that is not seen.
// shortcut: the speed of `workspaces` in the user's Hyprland config, ask Hyprland for it when that changes often
const LAND: Duration = Duration::from_millis(420);

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Star {
    /// The window that had the focus last. A panel that takes the keyboard
    /// and gives it back is no news.
    window: Option<String>,
    lands: Duration,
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
    /// 1 is whole.
    pub size: f32,
    pub color: Rgba,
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
        self.star.flash = window.filter(|w| self.stars() && w.fullscreen & 2 == 0).and_then(|w| {
            let m = monitors.iter().find(|m| m.id == w.monitor)?;
            let at = (w.at.0 + w.size.0 - INSET - SIZE as i32 - m.x, w.at.1 + INSET - m.y);
            Some(Flash { output: m.name.clone(), at, from: self.now.max(self.star.lands) })
        });
    }

    fn stars(&self) -> bool {
        self.visible && !self.game_mode.on && self.config.motion.decor_ms > 0
    }

    pub(crate) fn star_view(&self) -> Option<StarView> {
        let f = self.star.flash.as_ref().filter(|f| self.stars() && self.monitors.contains_key(&f.output))?;
        let pace = self.config.motion.pace().decor;
        let gone = self.now.checked_sub(f.from)?.saturating_sub(HOLD.mul_f32(pace)).div_duration_f32(SHRINK.mul_f32(pace));
        (gone < 1.0).then(|| StarView {
            output: f.output.clone(),
            at: f.at,
            size: 1.0 - SHUT.at(gone),
            color: COLOR,
        })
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
    fn it_flashes_in_the_top_right_corner_and_goes() {
        let mut s = state();
        assert!(s.star_focus(Some("0x1".into())));
        put(&mut s, 0);
        let v = view(&s).unwrap();
        assert_eq!((v.output.as_str(), v.at, v.size, v.color), ("DP-2", (1007 - 12 - 90, 7 + 12), 1.0, Rgba::new(1.0, 1.0, 1.0, 0.5)));
        assert!(s.view_model().motion);
        s.advance(ms(9145));
        assert!((0.1..0.9).contains(&view(&s).unwrap().size));
        s.advance(ms(9220));
        assert_eq!(view(&s), None);
        assert!(!s.view_model().motion, "nothing runs after it");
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
        assert_eq!(view(&s).unwrap().size, 1.0);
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

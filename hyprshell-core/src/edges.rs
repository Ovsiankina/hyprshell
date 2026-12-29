//! What the edges of the screen do: the bar that hides by itself and comes
//! back when the pointer touches the bottom edge (`[bar] autohide`), and the
//! corners that open the side panels (`[corners]`). A held Super brings the
//! bars back too (`hyprshellctl peek on`, `peek off`). Both are off by default.
//!
//! The strips and corners that feel the pointer are surfaces with nothing
//! drawn on them.

use crate::side::Side;
use crate::state::{BarMotion, State};
use std::time::Duration;

/// Where the pointer is felt.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Place {
    /// The strip along the bottom edge, there while the bar hides by itself.
    Edge,
    Bar,
}

/// The bar of one monitor, while bars hide by themselves.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Peek {
    pub shown: bool,
    /// Nothing keeps it any more: it goes then, in shell time.
    pub until: Option<Duration>,
    pub motion: BarMotion,
}

/// Super shows the bars after this long, as in Quickshell: a shortcut does not.
const HELD: Duration = Duration::from_millis(240);
/// The bar stays this long after the last reason to be there.
const LINGERS: Duration = Duration::from_millis(350);
/// A corner that has just appeared under a pointer at rest was not pointed at.
const REST: Duration = Duration::from_millis(400);

impl State {
    /// The pointer came to the bar or to the edge below it, or left.
    pub fn bar_pointer(&mut self, output: &str, place: Place, inside: bool) {
        let at = (output.to_string(), place);
        if inside {
            self.bar_under.insert(at);
        } else {
            self.bar_under.remove(&at);
        }
    }

    /// Super went down or up.
    pub fn peek(&mut self, down: bool) {
        self.peek_at = down.then_some(self.now + HELD);
    }

    /// When a held Super shows the bars, or one of them goes, in shell time.
    pub(crate) fn peek_next(&self) -> Option<Duration> {
        let shows = self.peek_at.filter(|at| self.bar_hides() && self.visible && *at > self.now);
        self.peeks.values().filter_map(|p| p.until).chain(shows).min()
    }

    /// Show and hide the bars that hide by themselves. Called before every
    /// view-model.
    pub fn settle_bars(&mut self) {
        if !self.bar_hides() {
            // Those that were away come as they do at start.
            if !self.peeks.is_empty() && self.visible {
                self.bar = BarMotion::opening(self.now, self.config.motion.pace());
            }
            self.peeks.clear();
            self.bar_under.clear();
            return;
        }
        let (now, pace) = (self.now, self.config.motion.pace());
        self.peeks.retain(|name, _| self.monitors.contains_key(name));
        for name in self.monitors.keys() {
            let (possible, held) = self.bar_wanted(name);
            // From the bar that stands, when this was just turned on.
            let peek = self.peeks.entry(name.clone()).or_insert(Peek { shown: true, until: None, motion: self.bar });
            peek.until = (possible && peek.shown && !held).then(|| peek.until.unwrap_or(now + LINGERS));
            let wanted = possible && (held || peek.until.is_some_and(|until| now < until));
            if !wanted {
                peek.until = None;
            }
            if peek.shown != wanted {
                peek.shown = wanted;
                match wanted {
                    true => peek.motion.come(now, pace),
                    false => peek.motion.leave(now),
                }
            }
            // Unmapped, it no longer says that the pointer has left.
            if !wanted {
                self.bar_under.remove(&(name.clone(), Place::Bar));
            }
        }
    }

    /// Whether the bar can be there at all, and whether something keeps it: the
    /// pointer, or a menu that is open on this monitor.
    fn bar_wanted(&self, name: &str) -> (bool, bool) {
        let pointed = [Place::Edge, Place::Bar].iter().any(|place| self.bar_under.contains(&(name.to_string(), *place)));
        let menu = self.sides.values().any(|p| p.open && p.output == name)
            || self.run.as_ref().is_some_and(|r| r.open && r.output == name)
            || self.quit.as_ref().is_some_and(|q| q.open && q.output == name)
            || self.game.as_ref().is_some_and(|g| g.open && g.output == name)
            || self.readout.as_ref().is_some_and(|r| r.output == name)
            || self.osk.as_ref().is_some_and(|k| k.open && k.output == name)
            || self.clock_pop.as_ref().is_some_and(|p| p.output == name)
            || self.tray_pop.as_ref().is_some_and(|p| p.output == name);
        let possible = self.visible && self.monitors.get(name).is_some_and(|m| !m.fullscreen);
        (possible, pointed || menu || self.peek_at.is_some_and(|at| self.now >= at))
    }

    /// The bar of a monitor as it is now: whether it has its cells, and its
    /// motion. `None` while it is away.
    pub(crate) fn bar_on(&self, name: &str) -> Option<(bool, BarMotion)> {
        let (shown, motion) = match self.bar_hides() {
            true => self.peeks.get(name).map(|p| (p.shown, p.motion))?,
            false => (self.visible, self.bar),
        };
        (shown || motion.rise.running(self.now)).then_some((shown, motion))
    }

    /// The monitors whose bottom edge feels the pointer.
    pub(crate) fn edges(&self) -> impl Iterator<Item = &String> {
        let on = self.visible && self.bar_hides();
        self.monitors.iter().filter(move |(_, m)| on && !m.fullscreen).map(|(name, _)| name)
    }

    /// The monitors whose corners feel the pointer.
    pub(crate) fn corners(&self) -> impl Iterator<Item = &String> {
        let on = self.visible && self.config.corners.enabled;
        self.monitors.iter().filter(move |(_, m)| on && !m.fullscreen).map(|(name, _)| name)
    }

    /// The pointer reached a corner of a monitor: its panel opens there, or
    /// closes. `true` when it is to be opened. `since` is when the corners
    /// last appeared.
    pub fn corner(&mut self, side: Side, output: &str, since: Duration) -> bool {
        if self.now < since + REST {
            return false;
        }
        let open = self.sides.get(&side).is_some_and(|p| p.open && p.output == output);
        if open {
            self.close_side(side);
        }
        !open
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::ClockTime;
    use crate::config::Config;
    use crate::view::ViewModel;

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    fn state() -> State {
        let mut s = State::new(Config::default(), ClockTime::default(), chrono::NaiveDate::default());
        s.monitor_added("DP-2", (2560, 1440));
        s.monitor_added("DP-3", (3440, 1440));
        s.config.bar.autohide = true;
        vm(&mut s, 0);
        vm(&mut s, 350);
        vm(&mut s, 60);
        s
    }

    /// What there is this long after the last look.
    fn vm(s: &mut State, later: u64) -> ViewModel {
        s.now += ms(later);
        s.settle_bars();
        s.view_model()
    }

    fn bars(vm: &ViewModel) -> Vec<(&str, bool)> {
        vm.bars.iter().map(|(name, b)| (name.as_str(), b.cells)).collect()
    }

    #[test]
    fn it_is_away_until_the_pointer_touches_the_edge() {
        let mut s = state();
        let away = vm(&mut s, 5000);
        assert_eq!(bars(&away), []);
        assert_eq!(away.edges.len(), 2);
        // Nobody sees a cell, so nothing is measured.
        assert!(away.sample.is_none() && !away.links && !away.trace);
        s.bar_pointer("DP-3", Place::Edge, true);
        let came = vm(&mut s, 0);
        assert_eq!(bars(&came), [("DP-3", true)]);
        assert!(came.motion && came.bars["DP-3"].rise == 1.0 && came.sample.is_some());
        assert_eq!(vm(&mut s, 2000).bars["DP-3"].rise, 0.0);
    }

    #[test]
    fn it_waits_a_moment_for_the_pointer_to_come_back() {
        let mut s = state();
        s.bar_pointer("DP-3", Place::Edge, true);
        vm(&mut s, 2000);
        s.bar_pointer("DP-3", Place::Edge, false);
        assert_eq!(vm(&mut s, 0).wake, Some(s.now + LINGERS));
        assert_eq!(bars(&vm(&mut s, 349)), [("DP-3", true)]);
        s.bar_pointer("DP-3", Place::Bar, true);
        assert_eq!(vm(&mut s, 0).wake, None);
        s.bar_pointer("DP-3", Place::Bar, false);
        assert_eq!(bars(&vm(&mut s, 0)), [("DP-3", true)]);
        assert_eq!(bars(&vm(&mut s, 349)), [("DP-3", true)], "it counts from the last time");
        assert_eq!(bars(&vm(&mut s, 1)), [("DP-3", false)]);
        // Hidden and covered do not wait.
        s.bar_pointer("DP-3", Place::Edge, true);
        vm(&mut s, 0);
        vm(&mut s, 2000);
        s.set_fullscreen_monitors(&["DP-3".to_string()]);
        assert_eq!(bars(&vm(&mut s, 0)), [("DP-3", false)]);
    }

    #[test]
    fn it_leaves_in_60_ms_and_turns_around_without_a_jump() {
        let mut s = state();
        s.bar_pointer("DP-3", Place::Edge, true);
        vm(&mut s, 0);
        // It comes up over the strip: out of the one, into the other.
        s.bar_pointer("DP-3", Place::Edge, false);
        s.bar_pointer("DP-3", Place::Bar, true);
        assert_eq!(bars(&vm(&mut s, 2000)), [("DP-3", true)]);
        s.bar_pointer("DP-3", Place::Bar, false);
        vm(&mut s, 0);
        assert_eq!(bars(&vm(&mut s, 350)), [("DP-3", false)]);
        let half = vm(&mut s, 30).bars["DP-3"].rise;
        assert!((half - 0.5).abs() < 0.01, "{half}");
        s.bar_pointer("DP-3", Place::Edge, true);
        assert_eq!(vm(&mut s, 0).bars["DP-3"].rise, half);
        s.bar_pointer("DP-3", Place::Edge, false);
        vm(&mut s, 1000);
        vm(&mut s, 350);
        assert_eq!(bars(&vm(&mut s, 60)), []);
    }

    #[test]
    fn a_menu_keeps_it_on_its_own_monitor() {
        let mut s = state();
        s.open_side(Side::Right, "DP-2");
        assert_eq!(bars(&vm(&mut s, 0)), [("DP-2", true)]);
        s.close_side(Side::Right);
        vm(&mut s, 0);
        vm(&mut s, 350);
        assert_eq!(bars(&vm(&mut s, 60)), []);
        s.open_quit("DP-3");
        assert_eq!(bars(&vm(&mut s, 0)), [("DP-3", true)]);
    }

    #[test]
    fn a_held_super_shows_them_all_and_a_shortcut_does_not() {
        let mut s = state();
        vm(&mut s, 1000);
        s.peek(true);
        assert_eq!(vm(&mut s, 0).wake, Some(s.now + HELD));
        assert_eq!(bars(&vm(&mut s, 239)), []);
        assert_eq!(bars(&vm(&mut s, 1)), [("DP-2", true), ("DP-3", true)]);
        assert_eq!(vm(&mut s, 2000).wake, None);
        s.peek(false);
        vm(&mut s, 0);
        assert_eq!(bars(&vm(&mut s, 350)), [("DP-2", false), ("DP-3", false)]);
        s.peek(true);
        vm(&mut s, 100);
        s.peek(false);
        assert_eq!(bars(&vm(&mut s, 1000)), []);
        // A bar that never hides needs no timer.
        s.config.bar.autohide = false;
        s.peek(true);
        assert_eq!(vm(&mut s, 0).wake, None);
    }

    #[test]
    fn hidden_and_fullscreen_have_no_edge_and_no_corner() {
        let mut s = state();
        s.config.corners.enabled = true;
        s.set_fullscreen_monitors(&["DP-2".to_string()]);
        s.bar_pointer("DP-2", Place::Edge, true);
        let v = vm(&mut s, 1000);
        assert_eq!((v.edges.len(), v.corners.len(), v.bars.len()), (1, 1, 0));
        s.toggle();
        let v = vm(&mut s, 1000);
        assert_eq!((v.edges.len(), v.corners.len()), (0, 0));
    }

    #[test]
    fn turned_on_and_off_the_bar_goes_and_comes() {
        let mut s = state();
        s.config.bar.autohide = false;
        assert_eq!(bars(&vm(&mut s, 1000)).len(), 2);
        assert_eq!(vm(&mut s, 3000).bars["DP-2"].rise, 0.0);
        s.config.bar.autohide = true;
        vm(&mut s, 0);
        assert_eq!(bars(&vm(&mut s, 350)), [("DP-2", false), ("DP-3", false)], "on their way out");
        assert_eq!(bars(&vm(&mut s, 60)), []);
        s.config.bar.autohide = false;
        let back = vm(&mut s, 0);
        assert!(back.edges.is_empty() && back.bars["DP-2"].rise == 1.0);
    }

    #[test]
    fn a_corner_opens_and_closes_its_panel_on_its_monitor() {
        let mut s = state();
        s.now = ms(10_000);
        assert!(!s.corner(Side::Left, "DP-2", ms(9_900)), "it appeared under the pointer");
        assert!(s.corner(Side::Left, "DP-2", ms(5_000)));
        s.open_side(Side::Left, "DP-2");
        assert!(s.corner(Side::Left, "DP-3", ms(5_000)), "it comes over to this monitor");
        assert!(s.side_open(Side::Left));
        assert!(!s.corner(Side::Left, "DP-2", ms(5_000)));
        assert!(!s.side_open(Side::Left));
    }
}

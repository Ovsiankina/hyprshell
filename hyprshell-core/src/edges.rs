//! What the edges of the screen do: the bar that hides by itself and comes
//! back when the pointer touches the bottom edge (`[bar] autohide`), and the
//! corners that open the side panels while the pointer is held there
//! (`[corners]`). A held Super brings the bars back too (`hyprshellctl peek on`,
//! `peek off`).

use crate::config::Opens;
use crate::motion::{Ease, OUT, Tween};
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

/// A corner of a monitor.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct CornerAt {
    pub side: Side,
    pub bottom: bool,
}

impl CornerAt {
    pub const ALL: [CornerAt; 4] = [
        CornerAt { side: Side::Left, bottom: false },
        CornerAt { side: Side::Right, bottom: false },
        CornerAt { side: Side::Left, bottom: true },
        CornerAt { side: Side::Right, bottom: true },
    ];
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
const WELLS: Ease = Ease(0.2, 0.6, 0.4, 1.0);

/// The corner the pointer is held in, or was: there is one pointer.
#[derive(Clone, PartialEq, Debug)]
pub struct Corner {
    pub at: CornerAt,
    pub output: String,
    pub opens: Opens,
    /// How far the paint has come, 1 when it is full.
    fill: Tween,
    /// Then the corner fires. `None` once the pointer has left.
    fires: Option<Duration>,
}

impl Corner {
    pub fn fill(&self, now: Duration) -> f32 {
        self.fill.value(now)
    }

    pub fn held(&self) -> bool {
        self.fires.is_some()
    }

    pub(crate) fn running(&self, now: Duration) -> bool {
        self.fill.running(now)
    }

    pub(crate) fn fires(&self) -> Option<Duration> {
        self.fires
    }

    /// The paint is pulled back from where it is.
    fn let_go(&mut self, now: Duration, ms: u64) {
        if self.fires.take().is_some() {
            self.fill.retarget(0.0, now, 0, ms, OUT);
        }
    }
}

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
            if self.bar == BarMotion::AWAY && self.visible {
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
            let stands = self.bar != BarMotion::AWAY;
            let peek = self.peeks.entry(name.clone()).or_insert(Peek { shown: stands, until: None, motion: self.bar });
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
        self.bar = BarMotion::AWAY;
    }

    /// Whether the bar can be there at all, and whether something keeps it: the
    /// pointer, or a menu that is open on this monitor.
    fn bar_wanted(&self, name: &str) -> (bool, bool) {
        // A bottom corner lies over the end of the strip: the bar stays there too.
        let corner = self.corner.as_ref().is_some_and(|c| c.held() && c.at.bottom && c.output == name);
        let pointed = corner || [Place::Edge, Place::Bar].iter().any(|place| self.bar_under.contains(&(name.to_string(), *place)));
        let menu = self.sides.values().any(|p| p.open && p.output == name)
            || self.run.as_ref().is_some_and(|r| r.open && r.output == name)
            || self.quit.as_ref().is_some_and(|q| q.open && q.output == name)
            || self.game.as_ref().is_some_and(|g| g.open && g.output == name)
            || self.readout.as_ref().is_some_and(|r| r.output == name)
            || self.osk.as_ref().is_some_and(|k| k.open && k.docked() && k.output == name)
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

    /// How far above the edge of the screen the bar's own edge is. 0 without a
    /// bar.
    pub(crate) fn bar_edge(&self, name: &str) -> f32 {
        let bar = self.bar_on(name).filter(|_| self.monitors.get(name).is_some_and(|m| !m.fullscreen));
        bar.map_or(0.0, |(_, bar)| crate::theme::size::BAR_HEIGHT * (1.0 - bar.rise.value(self.now)))
    }

    /// The monitors whose bottom edge feels the pointer.
    pub(crate) fn edges(&self) -> impl Iterator<Item = &String> {
        let on = self.visible && self.bar_hides();
        self.monitors.iter().filter(move |(_, m)| on && !m.fullscreen).map(|(name, _)| name)
    }

    /// The corners that feel the pointer: the outer ones of the whole desktop,
    /// because past an inner one the pointer goes on to the next monitor.
    pub(crate) fn corners(&self) -> impl Iterator<Item = (&String, CornerAt)> {
        let on = self.visible;
        let places = self.monitors.iter().filter(move |(_, m)| on && !m.fullscreen).flat_map(|(name, _)| CornerAt::ALL.map(|at| (name, at)));
        places.filter(move |(name, at)| self.config.corners.at(*at) != Opens::Nothing && self.outer(name, *at))
    }

    /// No monitor lies beside this corner, nor above or below it.
    fn outer(&self, name: &str, at: CornerAt) -> bool {
        let places = || self.hypr_monitors.iter().filter_map(|m| Some((m, self.monitors.get(&m.name)?.size)));
        let Some((m, (w, h))) = places().find(|(m, _)| m.name == name) else { return false };
        let (x, beside) = if at.side == Side::Left { (m.x, m.x - 1) } else { (m.x + w as i32 - 1, m.x + w as i32) };
        let (y, past) = if at.bottom { (m.y + h as i32 - 1, m.y + h as i32) } else { (m.y, m.y - 1) };
        let covered = |px: i32, py: i32| places().any(|(o, (w, h))| (o.x..o.x + w as i32).contains(&px) && (o.y..o.y + h as i32).contains(&py));
        !covered(beside, y) && !covered(x, past)
    }

    /// What this corner would open now. Nothing while its panel is there, nor
    /// under what takes the whole screen.
    fn corner_opens(&self, name: &str, at: CornerAt) -> Option<Side> {
        let panel = match self.config.corners.at(at) {
            Opens::Ask => Side::Left,
            Opens::Control => Side::Right,
            Opens::Nothing => return None,
        };
        // Also while it leaves: a pointer that rests there comes to the corner
        // when the panel's surface goes.
        let there = self.sides.get(&panel).is_some_and(|p| !p.gone(self.now) && p.output == name);
        let busy = self.game.as_ref().is_some_and(|g| g.open) || self.snip.as_ref().is_some_and(|s| s.is_picking()) || self.auth_open();
        (!there && !busy && self.corners().any(|c| c == (&name.to_string(), at))).then_some(panel)
    }

    /// The pointer came into a corner, or left it.
    pub fn corner_pointer(&mut self, at: CornerAt, output: &str, inside: bool) {
        let (now, back) = (self.now, self.config.motion.pace().control(90));
        let same = self.corner.as_ref().is_some_and(|c| c.at == at && c.output == output);
        if !inside {
            if let Some(corner) = self.corner.as_mut().filter(|_| same) {
                corner.let_go(now, back);
            }
            return;
        }
        let rested = self.corners_free.get(&(output.to_string(), at)).is_some_and(|since| now >= *since + REST);
        if !rested || self.corner_opens(output, at).is_none() {
            return;
        }
        let opens = self.config.corners.at(at);
        // The fill is the time that is left, so `controls_ms` is not in it.
        let hold = self.config.corners.hold_ms.into();
        let mut fill = self.corner.take().filter(|_| same).map_or(Tween::still(0.0), |c| c.fill);
        fill.retarget(1.0, now, 0, hold, WELLS);
        self.corner = Some(Corner { at, output: output.into(), opens, fill, fires: Some(now + Duration::from_millis(hold)) });
    }

    /// A click there does not wait.
    pub fn corner_press(&mut self) {
        if let Some(fires) = self.corner.as_mut().and_then(|c| c.fires.as_mut()) {
            *fires = self.now;
        }
    }

    /// The corner that is full: the panel it opens, and where. Asked with every
    /// message.
    pub fn corner_fired(&mut self) -> Option<(Side, String)> {
        let (now, back) = (self.now, self.config.motion.pace().control(90));
        let corner = self.corner.as_mut().filter(|c| c.fires.is_some_and(|at| now >= at))?;
        corner.let_go(now, back);
        let (at, output) = (corner.at, corner.output.clone());
        Some((self.corner_opens(&output, at)?, output))
    }

    /// Since when each corner would open something, and the paint of one that
    /// no longer does goes. Called before every view-model.
    pub fn settle_corners(&mut self) {
        let free: Vec<_> = self.corners().filter(|(name, at)| self.corner_opens(name, *at).is_some()).map(|(name, at)| (name.clone(), at)).collect();
        self.corners_free.retain(|key, _| free.contains(key));
        for key in free {
            self.corners_free.entry(key).or_insert(self.now);
        }
        let (now, back) = (self.now, self.config.motion.pace().control(90));
        if let Some(corner) = self.corner.as_mut().filter(|c| !self.corners_free.contains_key(&(c.output.clone(), c.at))) {
            corner.let_go(now, back);
        }
        self.corner.take_if(|c| !c.held() && !c.running(now));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::ClockTime;
    use crate::config::Config;
    use crate::view::ViewModel;

    const TL: CornerAt = CornerAt::ALL[0];
    const TR: CornerAt = CornerAt::ALL[1];
    const BL: CornerAt = CornerAt::ALL[2];
    const BR: CornerAt = CornerAt::ALL[3];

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
    fn it_is_away_from_the_first_frame_on_every_monitor() {
        let mut s = State::new(Config::default(), ClockTime::default(), chrono::NaiveDate::default());
        s.monitor_added("DP-2", (2560, 1440));
        assert_eq!(bars(&vm(&mut s, 0)), []);
        s.monitor_added("DP-3", (3440, 1440));
        let first = vm(&mut s, 10);
        assert_eq!((bars(&first), first.edges.len()), (vec![], 2));
        // One that is plugged in after it stood and hid is no different.
        s.config.bar.autohide = false;
        vm(&mut s, 2000);
        s.config.bar.autohide = true;
        vm(&mut s, 0);
        vm(&mut s, 1000);
        s.monitor_added("DP-1", (1920, 1080));
        assert_eq!(bars(&vm(&mut s, 0)).iter().filter(|(name, _)| *name == "DP-1").count(), 0);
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
        let mut s = desk();
        s.set_fullscreen_monitors(&["DP-2".to_string()]);
        s.bar_pointer("DP-2", Place::Edge, true);
        let v = vm(&mut s, 1000);
        assert_eq!((v.edges.len(), v.corners.clone(), v.bars.len()), (1, vec![("DP-3".to_string(), TR), ("DP-3".to_string(), BR)], 0));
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

    /// Two monitors side by side, DP-2 on the left, long after the start.
    fn desk() -> State {
        let mut s = state();
        let at = |name: &str, x, y| crate::hypr::Monitor { name: name.into(), x, y, ..Default::default() };
        s.hypr_monitors = vec![at("DP-2", 0, 0), at("DP-3", 2560, 0)];
        look(&mut s, 0);
        look(&mut s, 10_000);
        s
    }

    fn look(s: &mut State, later: u64) -> ViewModel {
        s.now += ms(later);
        s.settle_corners();
        s.view_model()
    }

    #[test]
    fn only_the_outer_corners_of_the_desktop_feel_the_pointer() {
        let mut s = desk();
        let of = |s: &State, name: &str| s.corners().filter(|(n, _)| *n == name).map(|(_, at)| at).collect::<Vec<_>>();
        assert_eq!((of(&s, "DP-2"), of(&s, "DP-3")), (vec![TL, BL], vec![TR, BR]));
        // David's: the narrower one below, between the ends of the upper one.
        (s.hypr_monitors[1].x, s.hypr_monitors[1].y) = (0, 0);
        (s.hypr_monitors[0].x, s.hypr_monitors[0].y) = (462, 1440);
        assert_eq!((of(&s, "DP-3"), of(&s, "DP-2")), (vec![TL, TR, BL, BR], vec![BL, BR]));
        // Flush on the left, the upper one's lower left corner leads on.
        s.hypr_monitors[0].x = 0;
        assert_eq!((of(&s, "DP-3"), of(&s, "DP-2")), (vec![TL, TR, BR], vec![BL, BR]));
        s.config.corners.bottom_left = Opens::Nothing;
        assert_eq!(of(&s, "DP-2"), [BR]);
        s.hypr_monitors.clear();
        assert_eq!(s.corners().count(), 0, "not before Hyprland has said where they are");
    }

    #[test]
    fn a_bottom_corner_opens_its_panel_and_keeps_the_bar_that_hides() {
        let mut s = desk();
        let bar = |s: &mut State, later| bars(&vm(s, later)).iter().any(|(name, cells)| *name == "DP-2" && *cells);
        assert!(!bar(&mut s, 0));
        s.corner_pointer(BL, "DP-2", true);
        look(&mut s, 0);
        assert!(bar(&mut s, 0), "the strip lies below the corner");
        look(&mut s, 220);
        assert_eq!(s.corner_fired(), Some((Side::Left, "DP-2".into())));
        // One at the top is nowhere near the bar.
        let mut s = desk();
        s.corner_pointer(TL, "DP-2", true);
        assert!(!bar(&mut s, 0));
    }

    #[test]
    fn holding_the_pointer_there_opens_the_panel_and_a_pass_does_not() {
        let mut s = desk();
        s.corner_pointer(TL, "DP-2", true);
        let v = look(&mut s, 0);
        assert_eq!((v.wake, v.motion), (Some(s.now + ms(220)), true));
        assert_eq!(v.corner.as_ref().map(|c| (c.fill, c.held, c.name)), Some((0.0, true, "ask")));
        let half = look(&mut s, 110).corner.unwrap().fill;
        assert!(half > 0.5 && s.corner_fired().is_none());
        // It leaves early: the paint goes back from where it is.
        s.corner_pointer(TL, "DP-2", false);
        let c = look(&mut s, 0).corner.unwrap();
        assert_eq!((c.fill, c.held), (half, false));
        let rest = look(&mut s, 90);
        assert_eq!((rest.corner, rest.motion), (None, false));
        assert_eq!(s.corner_fired(), None);
        s.corner_pointer(TL, "DP-2", true);
        look(&mut s, 220);
        assert_eq!(s.corner_fired(), Some((Side::Left, "DP-2".into())));
        assert_eq!(s.corner_fired(), None, "once");
    }

    #[test]
    fn a_click_fires_at_once() {
        let mut s = desk();
        s.corner_press();
        assert_eq!(s.corner_fired(), None);
        s.corner_pointer(TR, "DP-3", true);
        s.corner_press();
        assert_eq!(s.corner_fired(), Some((Side::Right, "DP-3".into())));
    }

    #[test]
    fn a_corner_whose_panel_is_there_does_nothing_and_not_right_after_it() {
        let mut s = desk();
        s.open_side(Side::Left, "DP-2");
        look(&mut s, 1000);
        s.corner_pointer(TL, "DP-2", true);
        assert_eq!(look(&mut s, 0).corner, None);
        s.close_side(Side::Left);
        look(&mut s, 0);
        s.corner_pointer(TL, "DP-2", true);
        assert_eq!(look(&mut s, 600).corner, None, "it is still leaving");
        s.corner_pointer(TL, "DP-2", true);
        assert_eq!(look(&mut s, 0).corner, None, "the pointer was at rest there");
        look(&mut s, 400);
        s.corner_pointer(TL, "DP-2", true);
        assert!(look(&mut s, 50).corner.is_some());
        // The panel comes by its key meanwhile.
        s.open_side(Side::Left, "DP-2");
        assert_eq!(look(&mut s, 0).corner.map(|c| c.held), Some(false));
        assert_eq!(look(&mut s, 90).corner, None);
        assert_eq!(s.corner_fired(), None);
    }

    #[test]
    fn a_corner_can_open_the_other_panel() {
        let mut s = desk();
        s.config.corners.top_left = Opens::Control;
        s.corner_pointer(TL, "DP-2", true);
        assert_eq!(look(&mut s, 220).corner.map(|c| c.name), Some("control"));
        assert_eq!(s.corner_fired(), Some((Side::Right, "DP-2".into())));
    }
}

//! The shade over bright windows, the button `anti-flash`: a black sheet above
//! the windows and below the bar. A window that is bright is dark in its first
//! frame, then the sheet lifts to where one can read.
//!
//! How light a screen is comes from what each window in sight was like when it
//! was last looked at, times the room it takes. So the sheet can be there
//! before a picture could be: a picture is always a frame late. Afterwards
//! [`eye`] looks, and the sheet follows. Nothing looks on a timer: only a
//! window that came, moved, took the focus or got another title is looked at.

pub mod eye;

use crate::hypr::{Client, Monitor};
use crate::motion::{Pace, SLOW, Tween};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

/// A screen is judged on a grid of this many cells.
pub const COLS: usize = 64;
pub const ROWS: usize = 36;
/// As light as a screen may be without a shade.
const DARK: f32 = 0.35;
const LIFT_MS: u64 = 600;
/// A window's own fade is mostly over by then, so that a second look tells more
/// than the first,
const HALFWAY: Duration = Duration::from_millis(200);
/// and by then it is, and most have drawn what they show.
const SETTLED: Duration = Duration::from_millis(600);
/// For so long after a window came, its light is news and not a change.
const SUDDEN: Duration = Duration::from_millis(250);
/// How much light a window brings before the shade falls for it: a dialog on
/// a bright screen does not.
const MUCH: f32 = 0.1;

/// The windows of a workspace as they look: for each cell of the grid the light
/// that comes from it, 0 to 1, and how much of it is covered at all.
#[derive(Clone, PartialEq, Debug)]
pub struct Picture(pub Vec<(f32, f32)>);

/// Where the shade stands under a light: the design's formula.
fn rest(light: f32, strength: f32) -> f32 {
    strength * ((light - DARK) / (1.0 - DARK)).clamp(0.0, 1.0) * 0.55
}

/// Where it starts for a window that comes.
fn dip(rest: f32) -> f32 {
    (1.75 * rest).min(0.92)
}

/// A window, as far as it is in sight.
#[derive(Clone, PartialEq, Debug)]
struct Pane {
    address: String,
    class: String,
    /// The name of its workspace.
    space: String,
    cells: Vec<usize>,
    /// `None` for one that was there before anybody watched.
    came: Option<Duration>,
    /// When it came, or took other room. It is on its way there for a while.
    moved: Option<Duration>,
}

#[derive(Clone, PartialEq, Debug)]
struct Screen {
    alpha: Tween,
    panes: Vec<Pane>,
}

/// What the config, the mode and the rest of the shell ask of the shade.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Ask {
    /// 0 while it is off, by day or hidden: no shade, and nobody looks.
    pub strength: f32,
    /// The screen is being captured: out of the picture at once.
    pub held: bool,
    pub pace: Pace,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Shades {
    screens: BTreeMap<String, Screen>,
    /// How light a window was when it was last looked at, by address, and the
    /// last one of each class. A class outlives its windows and the shell.
    levels: BTreeMap<String, f32>,
    classes: BTreeMap<String, f32>,
    classes_changed: bool,
    /// The focused window and the letters of its title.
    focus: Option<(String, String)>,
    /// The workspaces to look at now, and those to look at later.
    soon: BTreeSet<String>,
    later: BTreeMap<String, Duration>,
    looking: bool,
    on: bool,
    held: bool,
}

impl Shades {
    /// Fresh replies of Hyprland. `covered` are the outputs with a fullscreen
    /// window: they get no shade.
    pub fn see(&mut self, monitors: &[Monitor], clients: &[Client], covered: &[String], ask: Ask, now: Duration) {
        self.settle(ask, now);
        self.levels.retain(|address, _| clients.iter().any(|c| c.address == *address));
        self.screens.retain(|name, _| monitors.iter().any(|m| m.name == *name));
        let mut met = Vec::new();
        for monitor in monitors {
            let was = self.screens.get(&monitor.name);
            let mut panes = if covered.contains(&monitor.name) { Vec::new() } else { panes(monitor, clients) };
            for pane in &mut panes {
                let old = was.and_then(|s| s.panes.iter().find(|p| p.address == pane.address));
                pane.came = match old {
                    Some(old) => old.came,
                    None => was.map(|_| now),
                };
                pane.moved = match old {
                    Some(old) if old.cells == pane.cells => old.moved,
                    Some(_) => Some(now),
                    None => pane.came,
                };
                if was.is_some() && pane.moved == Some(now) {
                    self.later.insert(pane.space.clone(), now + SETTLED);
                }
                if old.is_some() {
                    continue;
                }
                if !self.levels.contains_key(&pane.address) {
                    self.soon.insert(pane.space.clone());
                }
            }
            // The reply that says one is gone still has the others where they were.
            if was.is_some_and(|s| s.panes.iter().any(|old| panes.iter().all(|p| p.address != old.address))) {
                self.later.extend(panes.iter().map(|p| (p.space.clone(), now + SETTLED)));
            }
            if panes.iter().any(|p| p.came == Some(now) && self.brings_much(p)) {
                met.push(monitor.name.clone());
            }
            self.screens.entry(monitor.name.clone()).or_insert(Screen { alpha: Tween::still(0.0), panes: Vec::new() }).panes = panes;
        }
        self.follow_focus(clients, now);
        let spaces: BTreeSet<&String> = self.screens.values().flat_map(|s| &s.panes).map(|p| &p.space).collect();
        self.soon.retain(|s| ask.strength > 0.0 && spaces.contains(s));
        self.later.retain(|s, _| ask.strength > 0.0 && spaces.contains(s));
        for name in self.screens.keys().cloned().collect::<Vec<_>>() {
            self.aim(&name, met.contains(&name), ask, now);
        }
    }

    /// A window that took the focus is looked at, and one whose title changed
    /// twice: the page behind it may take its time.
    fn follow_focus(&mut self, clients: &[Client], now: Duration) {
        let focus = clients.iter().find(|c| c.focus_history_id == 0).map(|c| (c.address.clone(), letters(&c.title)));
        if focus == self.focus {
            return;
        }
        let was = std::mem::replace(&mut self.focus, focus);
        let Some((address, _)) = &self.focus else { return };
        let pane = self.screens.values().flat_map(|s| &s.panes).find(|p| p.address == *address);
        // One that just came is looked at anyway.
        let Some(pane) = pane.filter(|p| p.came != Some(now)) else { return };
        self.soon.insert(pane.space.clone());
        if was.is_some_and(|(w, _)| w == *address) {
            self.later.insert(pane.space.clone(), now + SETTLED);
        }
    }

    /// Follow the strength, the mode and what holds the shade back.
    pub fn settle(&mut self, ask: Ask, now: Duration) {
        let on = ask.strength > 0.0;
        if on && !self.on {
            self.soon = self.screens.values().flat_map(|s| &s.panes).map(|p| p.space.clone()).collect();
        } else if !on {
            self.soon.clear();
            self.later.clear();
        }
        let back = self.held && !ask.held;
        (self.on, self.held) = (on, ask.held);
        for name in self.screens.keys().cloned().collect::<Vec<_>>() {
            self.aim(&name, false, ask, now);
            if back && let Some(screen) = self.screens.get_mut(&name) {
                screen.alpha = Tween::still(screen.alpha.target());
            }
        }
    }

    /// The workspace to look at now, if any. One at a time: its answer goes to
    /// [`looked`](Self::looked).
    pub fn next_look(&mut self, now: Duration) -> Option<String> {
        if self.looking || self.held {
            return None;
        }
        let space = match self.soon.pop_first() {
            Some(space) => space,
            None => {
                let space = self.later.iter().find(|(_, at)| **at <= now)?.0.clone();
                self.later.remove(&space);
                space
            }
        };
        self.looking = true;
        Some(space)
    }

    /// When the next look is due.
    pub fn wake(&self) -> Option<Duration> {
        self.later.values().min().copied().filter(|_| !self.looking && !self.held)
    }

    /// `None` when there was no picture: everything stays as it is.
    pub fn looked(&mut self, space: &str, picture: Option<&Picture>, ask: Ask, now: Duration) {
        self.looking = false;
        let Some(picture) = picture else { return };
        let mut met = Vec::new();
        for (name, screen) in &self.screens {
            let since = |t: Option<Duration>| t.map(|t| now.saturating_sub(t));
            for pane in screen.panes.iter().filter(|p| p.space == space) {
                let moving = since(pane.moved).is_some_and(|t| t < SETTLED);
                if moving && let Some(moved) = pane.moved {
                    let at = moved + if since(pane.moved) < Some(HALFWAY) { HALFWAY } else { SETTLED };
                    self.later.entry(space.into()).and_modify(|l| *l = at.min(*l)).or_insert(at);
                }
                let Some(mut level) = picture.level(&pane.cells, moving) else {
                    // Too little of it to tell: at the next frame.
                    if since(pane.moved).is_some_and(|t| t < HALFWAY) {
                        self.soon.insert(space.into());
                    }
                    continue;
                };
                // Its shadow shows through: it seems darker than it is.
                let known = self.level(pane);
                if moving && level < known && level > known * 0.7 {
                    level = known;
                }
                self.levels.insert(pane.address.clone(), level);
                if self.classes.get(&pane.class).is_none_or(|l| (l - level).abs() >= 0.1) {
                    self.classes.insert(pane.class.clone(), level);
                    self.classes_changed = true;
                }
            }
            let sudden = screen.panes.iter().any(|p| p.space == space && since(p.came).is_some_and(|t| t < SUDDEN) && self.brings_much(p));
            // Not for one the shade fell for already.
            if sudden && rest(self.light(screen), ask.strength) > screen.alpha.target() + 0.05 {
                met.push(name.clone());
            }
        }
        for name in self.screens.keys().cloned().collect::<Vec<_>>() {
            self.aim(&name, met.contains(&name), ask, now);
        }
    }

    /// Send the shade of a screen where it belongs. It falls at once for what
    /// was just met; everything else is a change it eases to.
    fn aim(&mut self, name: &str, met: bool, ask: Ask, now: Duration) {
        let Some(screen) = self.screens.get(name) else { return };
        let to = rest(self.light(screen), ask.strength);
        let mut alpha = screen.alpha;
        if ask.held {
            alpha = Tween::still(0.0);
        } else if met && to > 0.0 {
            alpha = Tween::still(alpha.value(now).max(dip(to)));
        }
        if !ask.held && alpha.target() != to {
            alpha.retarget(to, now, 0, ask.pace.decor(LIFT_MS), SLOW);
        }
        if let Some(screen) = self.screens.get_mut(name) {
            screen.alpha = alpha;
        }
    }

    /// What this window was like, or the last one of its class.
    fn level(&self, pane: &Pane) -> f32 {
        self.levels.get(&pane.address).or_else(|| self.classes.get(&pane.class)).copied().unwrap_or(0.0)
    }

    fn brings_much(&self, pane: &Pane) -> bool {
        let level = self.level(pane);
        level > DARK && level * share(pane) >= MUCH
    }

    /// The wallpaper counts as dark.
    fn light(&self, screen: &Screen) -> f32 {
        screen.panes.iter().map(|p| self.level(p) * share(p)).sum()
    }

    /// Black, this opaque, for each output.
    pub fn alphas(&self, now: Duration) -> impl Iterator<Item = (&String, f32)> {
        self.screens.iter().map(move |(name, s)| (name, s.alpha.value(now)))
    }

    pub fn running(&self, now: Duration) -> bool {
        self.screens.values().any(|s| s.alpha.running(now))
    }

    pub fn forget(&mut self, output: &str) {
        self.screens.remove(output);
    }

    /// What [`news`](Self::news) gave another time. One that cannot be read
    /// is as good as none.
    pub fn restore(&mut self, kept: &str) {
        self.classes = serde_json::from_str(kept).unwrap_or_default();
    }

    /// What to keep for the next start, once after it changed.
    pub fn news(&mut self) -> Option<String> {
        std::mem::take(&mut self.classes_changed).then(|| serde_json::to_string(&self.classes).ok()).flatten()
    }
}

impl Picture {
    /// The light of these cells. A window that fades in or grows is judged by
    /// what is there of it already.
    fn level(&self, cells: &[usize], moving: bool) -> Option<f32> {
        let (mut sum, mut n) = (0.0, 0);
        for (light, cover) in cells.iter().filter_map(|c| self.0.get(*c)) {
            match moving {
                true if *cover < 0.5 => continue,
                true => sum += light / cover,
                false => sum += light,
            }
            n += 1;
        }
        // In steps, so that a blinking caret is no news.
        (n > 0).then(|| (sum / n as f32 * 50.0).round() / 50.0)
    }
}

fn share(pane: &Pane) -> f32 {
    pane.cells.len() as f32 / (COLS * ROWS) as f32
}

/// A counter, a clock or a spinner in a title is no other page.
pub(crate) fn letters(title: &str) -> String {
    title.chars().filter(|c| c.is_alphabetic()).collect()
}

/// The windows in sight on this monitor, each with the cells where it is the
/// topmost.
fn panes(monitor: &Monitor, clients: &[Client]) -> Vec<Pane> {
    if monitor.scale <= 0.0 {
        return Vec::new();
    }
    // A monitor's size is in its own pixels; windows are in the layout's.
    let (mut w, mut h) = (f64::from(monitor.width) / monitor.scale, f64::from(monitor.height) / monitor.scale);
    if monitor.transform % 2 == 1 {
        std::mem::swap(&mut w, &mut h);
    }
    let special = monitor.special_workspace.id;
    let shown = |c: &&Client| c.monitor == monitor.id && !c.hidden && (c.workspace.id == monitor.active_workspace.id || special != 0 && c.workspace.id == special);
    let mut stack: Vec<&Client> = clients.iter().filter(shown).collect();
    // shortcut: `j/clients` does not give the order of floating windows; the
    // one used last is taken for the upper one.
    stack.sort_by_key(|c| (c.workspace.id != special, !c.floating, c.fullscreen == 0, c.focus_history_id));
    let mut cells = vec![Vec::new(); stack.len()];
    for cell in 0..COLS * ROWS {
        let x = f64::from(monitor.x) + ((cell % COLS) as f64 + 0.5) * w / COLS as f64;
        let y = f64::from(monitor.y) + ((cell / COLS) as f64 + 0.5) * h / ROWS as f64;
        let inside = |at: i32, size: i32, p: f64| (f64::from(at)..f64::from(at + size)).contains(&p);
        if let Some(top) = stack.iter().position(|c| inside(c.at.0, c.size.0, x) && inside(c.at.1, c.size.1, y)) {
            cells[top].push(cell);
        }
    }
    stack
        .into_iter()
        .zip(cells)
        .filter(|(_, cells)| !cells.is_empty())
        .map(|(c, cells)| Pane { address: c.address.clone(), class: c.class.clone(), space: c.workspace.name.clone(), cells, came: None, moved: None })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hypr::WorkspaceRef;

    fn ms(v: u64) -> Duration {
        Duration::from_millis(v)
    }

    fn space(id: i64) -> WorkspaceRef {
        WorkspaceRef { id, name: id.to_string() }
    }

    fn screen(id: i64, name: &str, shows: i64) -> Monitor {
        Monitor { id, name: name.into(), width: 1920, height: 1080, x: 1920 * id as i32, scale: 1.0, active_workspace: space(shows), ..Default::default() }
    }

    fn window(address: &str, class: &str, on: i64, x: i32, w: i32) -> Client {
        Client { address: address.into(), class: class.into(), workspace: space(on), at: (x, 0), size: (w, 1080), focus_history_id: 1, ..Default::default() }
    }

    fn all(cell: (f32, f32)) -> Picture {
        Picture(vec![cell; COLS * ROWS])
    }

    const WHITE: (f32, f32) = (1.0, 1.0);

    /// One screen that shows workspace 1, at night.
    struct Desk {
        shades: Shades,
        monitors: Vec<Monitor>,
        ask: Ask,
        covered: Vec<String>,
    }

    impl Desk {
        fn new() -> Self {
            let mut d = Self {
                shades: Shades::default(),
                monitors: vec![screen(0, "A", 1)],
                ask: Ask { strength: 0.6, held: false, pace: Pace { controls: 1.0, decor: 1.0 } },
                covered: Vec::new(),
            };
            d.see(&[], 0);
            d
        }

        fn see(&mut self, clients: &[Client], at: u64) {
            self.shades.see(&self.monitors, clients, &self.covered, self.ask, ms(at));
        }

        fn settle(&mut self, at: u64) {
            self.shades.settle(self.ask, ms(at));
        }

        fn alpha(&self, at: u64) -> f32 {
            self.of("A", at)
        }

        fn of(&self, name: &str, at: u64) -> f32 {
            self.shades.alphas(ms(at)).find(|(n, _)| *n == name).unwrap().1
        }

        /// Do every look that is due, all with this answer.
        fn look(&mut self, picture: &Picture, at: u64) -> Vec<String> {
            let mut looks = Vec::new();
            while let Some(space) = self.shades.next_look(ms(at)) {
                self.shades.looked(&space, Some(picture), self.ask, ms(at));
                looks.push(space);
            }
            looks
        }
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.015
    }

    /// The design at strength 0.6 under white.
    const REST: f32 = 0.33;
    const DIPPED: f32 = 0.5775;

    #[test]
    fn a_window_known_to_be_white_is_dark_in_its_first_frame_and_then_lifts() {
        let mut d = Desk::new();
        d.shades.restore(r#"{"browser": 1.0}"#);
        d.see(&[window("0x1", "browser", 1, 0, 1920)], 1000);
        assert!(close(d.alpha(1000), DIPPED), "{}", d.alpha(1000));
        assert!(d.shades.running(ms(1000)));
        assert!(d.alpha(1200) < DIPPED && d.alpha(1200) > REST);
        assert!(close(d.alpha(1600), REST), "{}", d.alpha(1600));
        assert!(!d.shades.running(ms(1600)));
    }

    #[test]
    fn a_window_nobody_knows_is_shaded_as_soon_as_it_was_looked_at() {
        let mut d = Desk::new();
        d.see(&[window("0x1", "browser", 1, 0, 1920)], 1000);
        assert_eq!(d.alpha(1000), 0.0);
        // Next to nothing of it is there yet: look again at the next frame.
        let space = d.shades.next_look(ms(1020)).unwrap();
        d.shades.looked(&space, Some(&all((0.1, 0.2))), d.ask, ms(1020));
        assert_eq!(d.alpha(1020), 0.0);
        // Still fading in: six tenths of the light, six tenths covered.
        assert_eq!(d.look(&all((0.6, 0.6)), 1040), ["1"]);
        assert!(close(d.alpha(1040), DIPPED), "{}", d.alpha(1040));
        // Again halfway, and once more when it stands, which finds the same.
        assert_eq!(d.shades.wake(), Some(ms(1200)));
        assert_eq!(d.look(&all((0.9, 0.9)), 1200), ["1"]);
        assert_eq!(d.shades.wake(), Some(ms(1600)));
        assert!(d.look(&all(WHITE), 1599).is_empty());
        assert_eq!(d.look(&all(WHITE), 1600), ["1"]);
        assert!(close(d.alpha(1700), REST), "{}", d.alpha(1700));
        assert_eq!(d.shades.wake(), None);
        // The next one of its kind is known.
        d.see(&[window("0x1", "browser", 1, 0, 1920)], 3000);
        d.see(&[window("0x2", "browser", 1, 0, 1920)], 3001);
        assert!(close(d.alpha(3001), DIPPED), "{}", d.alpha(3001));
    }

    #[test]
    fn a_window_that_fades_in_looks_darker_than_it_is() {
        // Hyprland draws its shadow through it: white reads as three quarters.
        let mut d = Desk::new();
        d.shades.restore(r#"{"browser": 1.0}"#);
        d.see(&[window("0x1", "browser", 1, 0, 1920)], 1000);
        d.look(&all((0.41, 0.53)), 1040);
        assert!(close(d.shades.screens["A"].alpha.target(), REST), "a known one is not doubted for that");
        // But for a page that is dark.
        d.look(&all((0.02, 0.6)), 1200);
        assert_eq!(d.shades.screens["A"].alpha.target(), 0.0);
        // One nobody knows is taken at its word until the next look.
        let mut d = Desk::new();
        d.see(&[window("0x1", "new", 1, 0, 1920)], 1000);
        d.look(&all((0.41, 0.53)), 1040);
        let first = d.shades.screens["A"].alpha.target();
        d.look(&all((0.9, 0.95)), 1200);
        assert!(first > 0.1 && d.shades.screens["A"].alpha.target() > first + 0.05);
    }

    #[test]
    fn a_window_that_grows_is_judged_by_what_is_there_of_it() {
        let mut d = Desk::new();
        d.shades.restore(r#"{"white": 1.0, "dark": 0.0}"#);
        d.see(&[window("0x1", "white", 1, 960, 960), window("0x2", "dark", 1, 0, 960)], 1000);
        d.look(&Picture((0..COLS * ROWS).map(|c| if c % COLS < COLS / 2 { (0.0, 1.0) } else { WHITE }).collect()), 2000);
        // The dark one closes: the white one takes the focus and its room, and
        // is not there yet when it is looked at.
        let alone = Client { focus_history_id: 0, ..window("0x1", "white", 1, 0, 1920) };
        d.see(std::slice::from_ref(&alone), 3000);
        assert_eq!(d.look(&Picture((0..COLS * ROWS).map(|c| if c % COLS < COLS / 2 { (0.0, 0.1) } else { WHITE }).collect()), 3020), ["1"]);
        assert!(close(d.alpha(3700), REST), "{}", d.alpha(3700));
        d.look(&all(WHITE), 3200);
        assert_eq!(d.look(&all(WHITE), 3600), ["1"], "and again when it stands");
        // A reply that still has the others as they were is asked for again.
        let beside = Client { at: (100, 0), size: (1820, 1080), ..alone };
        d.see(&[beside.clone(), window("0x3", "dark", 1, 0, 100)], 5000);
        d.look(&all(WHITE), 6000);
        assert_eq!(d.shades.wake(), None);
        d.see(&[beside], 7000);
        assert_eq!(d.shades.wake(), Some(ms(7600)));
    }

    #[test]
    fn dark_windows_are_left_alone() {
        let mut d = Desk::new();
        d.see(&[window("0x1", "kitty", 1, 0, 1920)], 1000);
        d.look(&all((0.05, 1.0)), 1040);
        d.look(&all((0.35, 1.0)), 1700);
        assert_eq!((d.alpha(1040), d.alpha(1700), d.alpha(2400)), (0.0, 0.0, 0.0));
        assert!(!d.shades.running(ms(1700)));
    }

    #[test]
    fn glass_is_as_light_as_what_comes_through() {
        // White at half its strength over a dark wallpaper is grey.
        let mut d = Desk::new();
        d.see(&[window("0x1", "glass", 1, 0, 1920)], 1000);
        d.look(&all((0.5, 0.5)), 1040);
        d.look(&all((0.5, 0.5)), 1700);
        assert!(close(d.alpha(2400), rest(0.5, 0.6)), "{}", d.alpha(2400));
    }

    #[test]
    fn a_window_counts_for_the_room_it_takes() {
        let mut d = Desk::new();
        d.shades.restore(r#"{"white": 1.0, "dark": 0.0}"#);
        d.see(&[window("0x1", "white", 1, 0, 960), window("0x2", "dark", 1, 960, 960)], 1000);
        assert!(close(d.alpha(2000), rest(0.5, 0.6)), "{}", d.alpha(2000));
        // Below a dark one that covers it, it does not count.
        let over = Client { floating: true, focus_history_id: 0, ..window("0x3", "dark", 1, 0, 1920) };
        d.see(&[window("0x1", "white", 1, 0, 960), window("0x2", "dark", 1, 960, 960), over], 3000);
        assert_eq!(d.alpha(4000), 0.0);
    }

    #[test]
    fn a_small_white_window_does_not_darken_the_screen_for_itself() {
        let mut d = Desk::new();
        d.shades.restore(r#"{"white": 1.0}"#);
        let page = window("0x1", "white", 1, 0, 1920);
        d.see(&[page.clone()], 1000);
        let dialog = Client { floating: true, size: (300, 200), ..window("0x2", "white", 1, 100, 0) };
        d.see(&[page, dialog], 3000);
        assert!(close(d.alpha(3000), REST), "{}", d.alpha(3000));
    }

    #[test]
    fn each_screen_has_its_own_and_a_workspace_that_comes_back_is_known() {
        let mut d = Desk::new();
        d.monitors = vec![screen(0, "A", 1), screen(1, "B", 2)];
        let windows = [window("0x1", "a", 1, 0, 1920), Client { monitor: 1, ..window("0x2", "b", 2, 1920, 1920) }];
        d.see(&windows, 1000);
        while let Some(space) = d.shades.next_look(ms(1700)) {
            let light = if space == "1" { (0.0, 1.0) } else { WHITE };
            d.shades.looked(&space, Some(&all(light)), d.ask, ms(1700));
        }
        assert!(d.of("A", 3000) == 0.0 && close(d.of("B", 3000), REST));
        // B goes to an empty workspace, then back.
        d.monitors[1].active_workspace = space(3);
        d.see(&windows, 3000);
        assert_eq!((d.of("B", 3600), d.shades.wake()), (0.0, None));
        d.monitors[1].active_workspace = space(2);
        d.see(&windows, 4000);
        assert!(close(d.of("B", 4000), DIPPED));
        assert_eq!(d.shades.next_look(ms(4000)), None, "it is known; one look when it stands is enough");
        assert_eq!(d.shades.wake(), Some(ms(4600)));
    }

    #[test]
    fn the_focus_and_another_title_are_looked_at_and_never_darken_at_once() {
        let mut d = Desk::new();
        let mut page = window("0x1", "browser", 1, 0, 1920);
        page.focus_history_id = 0;
        page.title = "dark page".into();
        d.see(&[page.clone()], 1000);
        d.look(&all((0.0, 1.0)), 1700);
        page.title = "white page".into();
        d.see(&[page.clone()], 5000);
        assert_eq!(d.look(&all(WHITE), 5010), ["1"]);
        assert!(d.alpha(5010) == 0.0 && close(d.alpha(5610), REST), "it eases there");
        assert_eq!(d.look(&all(WHITE), 5700), ["1"], "and again when the page has loaded");
        // A counter or a spinner is not another title.
        page.title = "(3) white page 12%".into();
        d.see(&[page.clone()], 6000);
        assert_eq!((d.shades.next_look(ms(6000)), d.shades.wake()), (None, None));
        // The focus goes elsewhere and comes back.
        page.focus_history_id = 1;
        d.see(&[page.clone()], 7000);
        page.focus_history_id = 0;
        d.see(&[page], 7100);
        assert_eq!(d.look(&all(WHITE), 7100), ["1"]);
        assert!(!d.shades.running(ms(7100)) && d.shades.wake().is_none());
    }

    #[test]
    fn a_change_of_strength_or_mode_eases_and_off_means_nobody_looks() {
        let mut d = Desk::new();
        d.shades.restore(r#"{"white": 1.0}"#);
        d.see(&[window("0x1", "white", 1, 0, 1920)], 1000);
        d.look(&all(WHITE), 1700);
        d.ask.strength = 1.0;
        d.settle(3000);
        assert!(close(d.alpha(3000), REST) && close(d.alpha(3600), 0.55));
        d.ask.strength = 0.0;
        d.settle(3600);
        assert!(close(d.alpha(3600), 0.55) && d.alpha(4200) == 0.0);
        d.see(&[window("0x1", "white", 1, 0, 1920), window("0x2", "new", 1, 0, 1920)], 5000);
        assert_eq!((d.shades.next_look(ms(9000)), d.shades.wake()), (None, None));
        // On again: what is in sight is looked at, and nothing falls at once.
        d.ask.strength = 0.6;
        d.settle(9000);
        assert_eq!(d.look(&all(WHITE), 9000), ["1"]);
        assert!(d.alpha(9000) == 0.0 && close(d.alpha(9600), REST));
    }

    #[test]
    fn nothing_is_shaded_or_looked_at_under_a_fullscreen_window() {
        let mut d = Desk::new();
        d.shades.restore(r#"{"white": 1.0}"#);
        let windows = [window("0x1", "white", 1, 0, 1920)];
        d.see(&windows, 1000);
        d.look(&all(WHITE), 1700);
        d.covered = vec!["A".into()];
        d.see(&windows, 3000);
        assert_eq!((d.alpha(3600), d.shades.next_look(ms(3600)), d.shades.wake()), (0.0, None, None));
        d.covered.clear();
        d.see(&windows, 5000);
        assert!(close(d.alpha(5000), DIPPED));
    }

    #[test]
    fn it_is_out_of_a_picture_of_the_screen_and_back_at_once() {
        let mut d = Desk::new();
        d.shades.restore(r#"{"white": 1.0}"#);
        d.see(&[window("0x1", "white", 1, 0, 1920)], 1000);
        d.ask.held = true;
        d.settle(3000);
        assert_eq!((d.alpha(3000), d.shades.next_look(ms(3000))), (0.0, None));
        d.ask.held = false;
        d.settle(4000);
        assert!(close(d.alpha(4000), REST));
    }

    #[test]
    fn one_look_at_a_time_and_one_that_fails_changes_nothing() {
        let mut d = Desk::new();
        d.monitors = vec![screen(0, "A", 1), screen(1, "B", 2)];
        d.see(&[window("0x1", "a", 1, 0, 1920), Client { monitor: 1, ..window("0x2", "b", 2, 1920, 1920) }], 1000);
        let first = d.shades.next_look(ms(1000)).unwrap();
        assert_eq!((d.shades.next_look(ms(2000)), d.shades.wake()), (None, None));
        d.shades.looked(&first, None, d.ask, ms(2000));
        assert!(d.shades.next_look(ms(2000)).is_some());
        assert_eq!((d.of("A", 2000), d.of("B", 2000)), (0.0, 0.0));
    }

    #[test]
    fn what_a_program_looks_like_is_kept_once_per_change() {
        let mut d = Desk::new();
        d.see(&[window("0x1", "browser", 1, 0, 1920)], 1000);
        d.look(&all(WHITE), 1000);
        let kept = d.shades.news().unwrap();
        d.look(&all((0.97, 1.0)), 1700);
        assert_eq!(d.shades.news(), None, "nearly the same");
        let mut later = Desk::new();
        later.shades.restore(&kept);
        assert_eq!(later.shades.news(), None);
        later.see(&[window("0x9", "browser", 1, 0, 1920)], 1000);
        assert!(close(later.alpha(1000), DIPPED));
        later.shades.restore("not json");
    }

    #[test]
    fn a_turned_and_scaled_screen_and_its_special_workspace() {
        let mut d = Desk::new();
        // 1080 x 1920 upright at scale 1.5: 720 x 1280 in the layout.
        d.monitors = vec![Monitor { transform: 1, scale: 1.5, special_workspace: WorkspaceRef { id: -99, name: "special:x".into() }, ..screen(0, "A", 1) }];
        d.shades.restore(r#"{"white": 1.0, "dark": 0.0}"#);
        let top = |c: Client| Client { size: (720, 640), ..c };
        let special = WorkspaceRef { id: -99, name: "special:x".into() };
        d.see(&[top(window("0x1", "white", 1, 0, 0))], 1000);
        assert!(close(d.alpha(2000), rest(0.5, 0.6)), "{}", d.alpha(2000));
        d.see(&[top(window("0x1", "white", 1, 0, 0)), Client { workspace: special, ..top(window("0x2", "dark", 1, 0, 0)) }], 3000);
        assert_eq!(d.alpha(4000), 0.0);
    }
}

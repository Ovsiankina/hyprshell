//! The wallpaper menu, run's sibling: it hangs from the top centre and works
//! by typing. Every wallpaper is a slat, the selected one stands open; under
//! them its name and five buttons. Like in run every moving part is a number,
//! 1 away and 0 home, and opening and closing only retarget. The slats
//! themselves change place without motion.
//!
//! The shell lists the folder while the menu is open and hands the pictures to
//! [`State::walls_found`]. It makes the small pictures one after another:
//! [`State::next_small`] says which, [`State::small_came`] takes what was seen
//! in it, and [`State::small_kept`] says for how long its pixels are needed.

use crate::apps::rank;
use crate::color::Rgba;
use crate::inks::Inks;
use crate::motion::{EASE, FAST, OUT, Pace, SHUT, SLOW, Tween};
use crate::side::Side;
use crate::sheets::Sheets;
use crate::state::{Keys, State};
use crate::theme::Palette;
use crate::config::SwirlMode;
use crate::wall::{Change, Fit, Show};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The surface: the bar, and the plate under it.
pub const WIDTH: f32 = 1440.0;
/// A picture, which is what the open slat shows.
pub const SLAT: (u32, u32) = (568, 320);
pub const GAP: f32 = 6.0;
pub const PAD: f32 = 12.0;
const WIDEST: f32 = 200.0;
/// How many slats show, and how many of them before the open one.
const SHOWN: usize = 16;
const BEFORE: usize = 7;
/// Small pictures are made ready this far beyond the slats that show.
const AHEAD: usize = 8;
/// So many are made at once.
const MAKING: usize = 2;

/// `hs-out-top` and `hs-out-up`: how far up a part leaves, in its own heights.
const OUT_TOP: f32 = 1.8;
const OUT_UP: f32 = 1.01;
/// The buttons come one after another, `use` last.
const DELAYS: [u64; 6] = [16, 32, 48, 64, 80, 96];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Button {
    Fit,
    Colors,
    Change,
    On,
    Random,
}

/// What the keyboard or the pointer asks of the menu.
#[derive(Clone, PartialEq, Debug)]
pub enum Hand {
    /// So many slats on, around the ends.
    Step(isize),
    Home,
    End,
    /// A notch of the wheel, down when positive. It stops at the ends.
    Scroll(f32),
    Type(String),
    /// Where the pointer is on the slats, from their left end.
    Point(f32),
    Leave,
    /// A click there.
    Press,
    Button(Button),
    Use,
    /// Use it and stay.
    Keep,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Parts<T> {
    /// The bar, falling from above the screen.
    pub top: T,
    /// Its two windows of paint, opening downward.
    pub paint: T,
    pub field: T,
    /// The plate with the slats.
    pub body: T,
    /// The five buttons and `use`.
    pub buttons: [T; 6],
}

/// What was seen in a small picture. The shell has its pixels.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Small {
    /// Of the file; a drawing has none.
    pub size: Option<(u32, u32)>,
    pub inks: Inks,
}

#[derive(Clone, PartialEq, Debug)]
pub struct WallMenu {
    pub output: String,
    pub open: bool,
    gone_at: Duration,
    pace: Pace,
    pub text: String,
    all: Vec<Show>,
    /// Counts in what the text leaves.
    at: usize,
    /// What is used goes on this screen only.
    here: bool,
    /// By file; `Err` when it cannot be read.
    small: BTreeMap<PathBuf, Result<Small, String>>,
    making: BTreeSet<PathBuf>,
    pointer: Option<f32>,
    parts: Parts<Tween>,
}

/// One slat, by its place from the left end of the row.
#[derive(Clone, PartialEq, Debug)]
pub struct SlatView {
    pub show: Show,
    /// The small picture is there.
    pub ready: Option<PathBuf>,
    pub x: f32,
    pub w: f32,
    pub open: bool,
    pub used: bool,
    /// The pointer is on it.
    pub over: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct WallMenuView {
    pub output: String,
    pub palette: Palette,
    pub swirl: SwirlMode,
    /// Paint time times speed. Each window adds its own seed.
    pub phase: f32,
    /// Logical size of the output, and how wide the menu is on it.
    pub size: (u32, u32),
    pub width: f32,
    /// False once it was told to close.
    pub open: bool,
    pub text: String,
    /// `11:39`, for the ghost clocks of the slats.
    pub time: String,
    pub parts: Parts<f32>,
    pub slats: Vec<SlatView>,
    pub name: String,
    pub line: String,
    /// `use` has something to do.
    pub usable: bool,
    pub fit: &'static str,
    /// The shell has its colors from the picture, and those it would have.
    pub colors: bool,
    pub inks: [Rgba; 4],
    pub change: &'static str,
    pub on: &'static str,
}

/// Where the slats are, from the left end of a row this wide: the open one has
/// its whole width, the others share what is left.
fn places(n: usize, open: usize, width: f32) -> Vec<(f32, f32)> {
    let whole = (SLAT.0 as f32).min(width);
    let others = n.saturating_sub(1).max(1) as f32;
    let thin = ((width - whole) / others - GAP).clamp(0.0, WIDEST);
    let mut x = 0.0;
    (0..n)
        .map(|i| {
            let w = if i == open { whole } else { thin };
            let at = (x, w);
            x += w + GAP;
            at
        })
        .collect()
}

/// `path` with a `~` for the home folder.
fn tilde(path: &Path) -> String {
    match std::env::home_dir().and_then(|home| path.strip_prefix(home).ok().map(Path::to_path_buf)) {
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

fn next<T: Copy + PartialEq>(all: &[T], now: T) -> T {
    let at = all.iter().position(|one| *one == now).map_or(0, |i| i + 1);
    all[at % all.len()]
}

impl WallMenu {
    fn opening(output: &str, now: Duration, pace: Pace) -> Self {
        let away = Tween::still(1.0);
        let mut menu = Self {
            output: output.into(),
            open: false,
            gone_at: now,
            pace,
            text: String::new(),
            all: Vec::new(),
            at: 0,
            here: false,
            small: BTreeMap::new(),
            making: BTreeSet::new(),
            pointer: None,
            parts: Parts { top: away, paint: away, field: away, body: away, buttons: [away; 6] },
        };
        menu.open(now);
        menu
    }

    fn open(&mut self, now: Duration) {
        self.open = true;
        let p = self.pace;
        self.parts.top.retarget(0.0, now, 0, p.control(90), FAST);
        self.parts.paint.retarget(0.0, now, p.decor(140), p.decor(560), SLOW);
        self.parts.field.retarget(0.0, now, 0, p.control(90), FAST);
        self.parts.body.retarget(0.0, now, 0, p.control(130), FAST);
        for (button, delay) in self.parts.buttons.iter_mut().zip(DELAYS) {
            button.retarget(0.0, now, p.control(delay), p.control(90), FAST);
        }
    }

    fn close(&mut self, now: Duration) {
        self.open = false;
        self.pointer = None;
        let p = self.pace;
        self.gone_at = now + Duration::from_millis(p.control(100).max(p.decor(460)));
        self.parts.top.retarget(OUT_UP, now, p.decor(160), p.decor(300), SHUT);
        self.parts.paint.retarget(1.0, now, 0, p.decor(260), SHUT);
        self.parts.field.retarget(1.0, now, 0, p.control(70), EASE);
        self.parts.body.retarget(OUT_TOP, now, 0, p.control(100), OUT);
    }

    pub fn gone(&self, now: Duration) -> bool {
        !self.open && now >= self.gone_at
    }

    pub fn running(&self, now: Duration) -> bool {
        let p = &self.parts;
        (!self.open && !self.gone(now)) || [p.top, p.paint, p.field, p.body].iter().chain(&p.buttons).any(|t| t.running(now))
    }

    fn at(&self, now: Duration) -> Parts<f32> {
        let p = &self.parts;
        Parts { top: p.top.value(now), paint: p.paint.value(now), field: p.field.value(now), body: p.body.value(now), buttons: p.buttons.map(|b| b.value(now)) }
    }

    /// What the text leaves, in the order of the folder.
    fn found(&self) -> Vec<&Show> {
        // Written as the file is, or as its name is shown.
        let text = Show::File(self.text.clone()).name();
        self.all.iter().filter(|show| rank::matches(&text, &show.name())).collect()
    }

    fn selected(&self) -> Option<Show> {
        self.found().get(self.at).map(|show| (*show).clone())
    }

    fn select(&mut self, show: Option<&Show>) {
        self.at = show.and_then(|show| self.found().iter().position(|s| s.same(show))).unwrap_or(0);
    }

    fn step(&mut self, by: isize) {
        let n = self.found().len().max(1);
        self.at = (self.at as isize + by).rem_euclid(n as isize) as usize;
    }

    /// The first of the slats that show.
    fn first(&self, n: usize) -> usize {
        self.at.saturating_sub(BEFORE).min(n.saturating_sub(SHOWN))
    }

    fn list(&mut self, all: Vec<Show>) {
        let was = self.selected();
        self.all = all;
        self.select(was.as_ref());
    }

    /// The files whose small pictures are wanted, the nearest first.
    fn near(&self) -> Vec<PathBuf> {
        let found = self.found();
        let first = self.first(found.len());
        let near = first.saturating_sub(AHEAD)..(first + SHOWN + AHEAD).min(found.len());
        let mut near: Vec<_> = near.filter_map(|i| Some((i.abs_diff(self.at), found[i].path()?))).collect();
        near.sort_by_key(|(far, _)| *far);
        near.into_iter().map(|(_, path)| path).collect()
    }

    fn broken(&self, show: &Show) -> bool {
        show.path().is_some_and(|path| matches!(self.small.get(&path), Some(Err(_))))
    }
}

impl State {
    /// Open it on a monitor, or turn a leaving one around.
    pub fn open_wall_menu(&mut self, output: &str) {
        if !self.may_open(output) {
            return;
        }
        self.close_pops(|_| true);
        self.take_keyboard(Keys::Walls);
        // The control menu lies where the menu reaches.
        self.close_side(Side::Right);
        let (now, pace) = (self.now, self.config.motion.pace());
        match &mut self.wall_menu {
            Some(menu) if menu.output == output && !menu.gone(now) => menu.open(now),
            _ => self.wall_menu = Some(WallMenu::opening(output, now, pace)),
        }
        let (all, used, here) = (self.all_walls(), self.wall(output).clone(), self.config.wallpaper.on.contains_key(output));
        if let Some(menu) = &mut self.wall_menu {
            menu.text.clear();
            menu.here = here;
            menu.all = all;
            menu.select(Some(&used));
        }
    }

    pub fn close_wall_menu(&mut self) {
        if let Some(menu) = self.wall_menu.as_mut().filter(|m| m.open) {
            menu.close(self.now);
        }
    }

    pub fn wall_menu_open(&self) -> bool {
        self.wall_menu.as_ref().is_some_and(|m| m.open)
    }

    /// Those that move, what is in use from elsewhere, and the folder.
    fn all_walls(&self) -> Vec<Show> {
        let mut all = vec![Show::Slate];
        all.extend(Sheets::ALL.map(Show::Sheets));
        all.push(Show::Swirl);
        for show in self.config.wallpaper.all() {
            let known = show.path().is_none_or(|path| self.found_walls().contains(&path));
            if !known && !all.iter().any(|s| s.same(show)) {
                all.push(show.clone());
            }
        }
        // The config cannot hold a name that is no text.
        all.extend(self.found_walls().iter().filter_map(|path| Some(Show::File(path.to_str()?.into()))));
        all
    }

    fn found_walls(&self) -> &[PathBuf] {
        self.wall_files.as_ref().and_then(|found| found.as_deref().ok()).unwrap_or_default()
    }

    /// The pictures in the folder, the newest first; or what is wrong
    /// with it.
    pub fn walls_found(&mut self, files: Result<Vec<PathBuf>, &'static str>) {
        self.wall_files = Some(files);
        let all = self.all_walls();
        if let Some(menu) = &mut self.wall_menu {
            menu.list(all);
        }
    }

    /// The next file to make a small picture of, once.
    pub fn next_small(&mut self) -> Option<PathBuf> {
        let menu = self.wall_menu.as_mut().filter(|m| m.open)?;
        let near = menu.near();
        menu.small.retain(|path, _| near.contains(path));
        let one = near.into_iter().find(|path| !menu.small.contains_key(path) && !menu.making.contains(path)).filter(|_| menu.making.len() < MAKING)?;
        menu.making.insert(one.clone());
        Some(one)
    }

    pub fn small_came(&mut self, path: PathBuf, small: Result<Small, String>) {
        if let Some(menu) = &mut self.wall_menu
            && menu.making.remove(&path)
        {
            menu.small.insert(path, small);
        }
    }

    pub fn small_kept(&self, path: &Path) -> bool {
        self.wall_menu.as_ref().is_some_and(|m| m.small.contains_key(path))
    }

    /// Where a wallpaper that is chosen now goes: `None` for every screen.
    pub fn wall_target(&self) -> Option<String> {
        self.wall_menu.as_ref().filter(|m| m.open && m.here).map(|m| m.output.clone())
    }

    /// Another one is in use, without a hand in it.
    pub fn change_wall(&mut self, show: Show, output: Option<&str>) {
        match output {
            Some(_) => self.choose(show, output),
            // Those with their own keep it.
            None => {
                self.config.wallpaper.show = show;
                self.hang();
            }
        }
        self.look_news = true;
    }

    /// A random one was found: it is used, and selected.
    pub fn random_came(&mut self, show: Show, output: Option<&str>) {
        self.choose(show.clone(), output);
        self.look_news = true;
        let all = self.all_walls();
        if let Some(menu) = self.wall_menu.as_mut().filter(|m| m.open) {
            menu.text.clear();
            menu.all = all;
            menu.select(Some(&show));
        }
    }

    /// `true`: it asks for a random one, see [`State::wall_target`].
    pub fn walls_do(&mut self, hand: Hand) -> bool {
        let Some(menu) = self.wall_menu.as_mut().filter(|m| m.open) else { return false };
        let output = menu.output.clone();
        let count = menu.found().len();
        let row = self.monitors.get(&output).map_or(WIDTH, |m| WIDTH.min(m.size.0 as f32)) - 2.0 * PAD;
        match hand {
            Hand::Step(by) => menu.step(by),
            Hand::Home => menu.at = 0,
            Hand::End => menu.at = count.saturating_sub(1),
            Hand::Scroll(by) => menu.at = menu.at.saturating_add_signed(by.signum() as isize).min(count.saturating_sub(1)),
            Hand::Type(text) => {
                let was = menu.selected();
                menu.text = text;
                menu.select(was.as_ref());
            }
            Hand::Point(x) => menu.pointer = Some(x),
            Hand::Leave => menu.pointer = None,
            Hand::Press => {
                let first = menu.first(count);
                let places = places((count - first).min(SHOWN), menu.at - first, row);
                let Some(i) = menu.pointer.and_then(|x| places.iter().position(|(at, w)| (*at..at + w).contains(&x))) else { return false };
                if first + i == menu.at {
                    return self.walls_do(Hand::Use);
                }
                menu.at = first + i;
            }
            Hand::Use | Hand::Keep => {
                let Some(show) = menu.selected().filter(|show| !menu.broken(show)) else { return false };
                let target = menu.here.then_some(output.as_str());
                self.choose(show, target);
                self.look_news = true;
                if hand == Hand::Use {
                    self.close_wall_menu();
                }
            }
            Hand::Button(Button::Random) => return true,
            Hand::Button(Button::On) => {
                menu.here = !menu.here;
                // Every screen gets what this one has.
                if !menu.here && self.config.wallpaper.on.contains_key(&output) {
                    let show = self.wall(&output).clone();
                    self.choose(show, None);
                    self.look_news = true;
                }
            }
            Hand::Button(button) => {
                match button {
                    Button::Fit => {
                        self.config.wallpaper.fit = next(&Fit::ALL, self.config.wallpaper.fit);
                        self.hang();
                    }
                    Button::Colors => self.colors_from_picture(!self.config.colors.from_picture, Some(&output)),
                    _ => self.set_change(next(&Change::ALL, self.config.wallpaper.change)),
                }
                self.look_news = true;
            }
        }
        false
    }

    pub(crate) fn wall_menu_view(&self, palette: &Palette, phase: f32) -> Option<WallMenuView> {
        let menu = self.wall_menu.as_ref().filter(|m| self.visible && !m.gone(self.now))?;
        let size = self.monitors.get(&menu.output)?.size;
        let width = WIDTH.min(size.0 as f32);
        let used = self.wall(&menu.output);
        let found = menu.found();
        let first = menu.first(found.len());
        let shown = &found[first..(first + SHOWN).min(found.len())];
        let small = |show: &Show| show.path().and_then(|path| Some((menu.small.get(&path)?.as_ref().ok().copied()?, path)));
        let slats = shown.iter().zip(places(shown.len(), menu.at - first, width - 2.0 * PAD)).enumerate().map(|(i, (show, (x, w)))| SlatView {
            show: (*show).clone(),
            ready: small(show).map(|(_, path)| path),
            x,
            w,
            open: first + i == menu.at,
            used: show.same(used),
            over: menu.pointer.is_some_and(|at| (x..x + w).contains(&at)),
        });
        let wall = &self.config.wallpaper;
        let selected = found.get(menu.at).copied();
        let empty = self.wall_files.as_ref().and_then(|found| match found {
            Ok(files) => files.is_empty().then(|| format!("no picture in {}", wall.folder)),
            Err(wrong) => Some(format!("{} {wrong}", wall.folder)),
        });
        let line = |show: &Show| {
            if let (None, Some(empty)) = (show.path(), &empty) {
                return empty.clone();
            }
            let line = match show {
                Show::Slate => "the date, the dots and the paint. moves".to_string(),
                Show::Sheets(sheets) => format!("{}. moves", sheets.design().about),
                Show::Swirl => "paint from edge to edge. moves".to_string(),
                Show::File(file) => {
                    let path = show.path().unwrap_or_default();
                    let folder = path.parent().filter(|dir| *dir != wall.folder()).map_or_else(|| wall.folder.trim_end_matches('/').to_string(), tilde);
                    match small(show).and_then(|(s, _)| s.size) {
                        Some((w, h)) => format!("{w} \u{d7} {h}, {folder}"),
                        None if menu.broken(show) => format!("cannot be read, {}", tilde(Path::new(file))),
                        None => folder,
                    }
                }
            };
            line + if show.same(used) { ". in use" } else { "" }
        };
        Some(WallMenuView {
            output: menu.output.clone(),
            palette: palette.clone(),
            swirl: self.swirl_mode(),
            phase,
            size,
            width,
            open: menu.open,
            text: menu.text.clone(),
            time: format!("{:02}:{:02}", self.time.hour, self.time.minute),
            parts: menu.at(self.now),
            slats: slats.collect(),
            name: selected.map_or_else(|| "no picture by that name".into(), Show::name),
            line: selected.map_or_else(|| empty.clone().unwrap_or_else(|| wall.folder.clone()), line),
            usable: selected.is_some_and(|show| !show.same(used) && !menu.broken(show)),
            fit: wall.fit.key(),
            colors: self.config.colors.from_picture,
            inks: selected.and_then(small).map_or(palette.swirl, |(s, _)| s.inks.swirl),
            change: match wall.change {
                Change::Never => "never",
                Change::Hour => "every hour",
                Change::Day => "every day",
                Change::Login => "at login",
            },
            on: match self.monitors.len() {
                _ if menu.here => "this screen",
                2 => "both screens",
                _ => "all screens",
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::ClockTime;
    use crate::config::Config;

    const NAMES: [&str; 14] = ["night-city", "blue-ridges", "red-dunes", "sea", "fog", "rain", "snow", "moss", "rust", "salt", "ash", "reef", "dusk", "noon"];

    fn state(config: &str) -> State {
        let mut s = State::new(Config::parse(config).unwrap(), ClockTime::hms(10, 9, 0), chrono::NaiveDate::from_ymd_opt(2026, 12, 28).unwrap());
        s.now = Duration::from_secs(5);
        for name in ["DP-2", "DP-3"] {
            s.monitor_added(name, (1920, 1080));
        }
        s
    }

    fn files() -> Vec<PathBuf> {
        NAMES.iter().map(|n| format!("/w/{n}.png").into()).collect()
    }

    fn open(config: &str) -> State {
        let mut s = state(&format!("[wallpaper]\nfolder = \"/w\"\n{config}"));
        s.walls_found(Ok(files()));
        s.open_wall_menu("DP-2");
        s
    }

    fn view(s: &State) -> WallMenuView {
        s.view_model().wall_menu.unwrap()
    }

    fn hands(s: &mut State, hands: &[Hand]) {
        for hand in hands {
            s.walls_do(hand.clone());
        }
    }

    fn typed(text: &str) -> Hand {
        Hand::Type(text.into())
    }

    fn small(n: u8) -> Small {
        let c = Rgba::from_rgba8(n, 10, 200, 255);
        Small { size: Some((5120, 2880)), inks: Inks { swirl: [c; 4], accent: c } }
    }

    #[test]
    fn sixteen_slats_fill_the_row_as_in_the_design() {
        let s = open("show = \"/w/night-city.png\"\n");
        let v = view(&s);
        assert_eq!((v.slats.len(), v.name.as_str()), (16, "night city"));
        let last = v.slats.last().unwrap();
        assert!((last.x + last.w - 1416.0).abs() < 0.1);
        // Fifteen of them, as the reference measures them.
        let at: Vec<_> = places(15, 3, 1416.0).iter().map(|(x, w)| ((x * 10.0).round() / 10.0, (w * 10.0).round() / 10.0)).collect();
        assert_eq!(at[..5], [(0.0, 54.6), (60.6, 54.6), (121.1, 54.6), (181.7, 568.0), (755.7, 54.6)]);
        assert!(v.slats[6].open && v.slats[6].used && !v.usable);
        assert_eq!(places(3, 0, 1416.0), [(0.0, 568.0), (574.0, 200.0), (780.0, 200.0)], "few are at most 200 wide");
    }

    #[test]
    fn keys_go_around_the_wheel_stops_and_the_row_follows() {
        let mut s = open("");
        assert_eq!(view(&s).name, "slate");
        hands(&mut s, &[Hand::Scroll(1.0), Hand::Scroll(-1.0), Hand::Scroll(-1.0)]);
        assert_eq!(view(&s).name, "slate");
        hands(&mut s, &[Hand::Step(-1)]);
        assert_eq!((view(&s).name.as_str(), view(&s).slats[15].open), ("noon", true));
        hands(&mut s, &[Hand::Scroll(1.0), Hand::Step(1), Hand::Step(1)]);
        assert_eq!((view(&s).name.as_str(), view(&s).line.as_str()), ("shelf", "the slate lying down. moves"));
        s.walls_found(Ok((0..300).map(|i| format!("/w/{i}.png").into()).collect()));
        hands(&mut s, &[Hand::End]);
        let v = view(&s);
        assert_eq!((v.slats.len(), v.slats[15].open, v.name.as_str()), (16, true, "299"));
        hands(&mut s, &[Hand::Home, Hand::Step(20)]);
        assert!(view(&s).slats[7].open);
    }

    #[test]
    fn letters_look_for_a_name_and_the_selected_one_stays_while_it_fits() {
        let mut s = open("");
        hands(&mut s, &[Hand::Step(8), typed("e")]);
        assert_eq!(view(&s).name, "red dunes");
        hands(&mut s, &[typed("nci")]);
        assert_eq!((view(&s).name.as_str(), view(&s).slats.len()), ("night city", 1));
        // As the file is called, too.
        for name in ["night-city", "Night_city.png", "t-c"] {
            hands(&mut s, &[typed(name)]);
            assert_eq!((view(&s).name.as_str(), view(&s).slats.len()), ("night city", 1), "{name}");
        }
        hands(&mut s, &[typed("zzz")]);
        let v = view(&s);
        assert_eq!((v.name.as_str(), v.line.as_str(), v.usable, v.slats.len()), ("no picture by that name", "/w", false, 0));
        hands(&mut s, &[Hand::Step(1), Hand::Press, Hand::End, Hand::Use]);
        assert!(s.wall_menu_open() && s.config.wallpaper.show == Show::Slate, "nothing to use");
    }

    #[test]
    fn a_folder_without_pictures_is_named() {
        let mut s = state("[wallpaper]\nfolder = \"~/none\"\n");
        s.open_wall_menu("DP-2");
        assert_eq!(view(&s).line, "the date, the dots and the paint. moves. in use", "nobody has looked yet");
        s.walls_found(Ok(Vec::new()));
        assert_eq!((view(&s).name.as_str(), view(&s).line.as_str()), ("slate", "no picture in ~/none"));
        hands(&mut s, &[Hand::Step(5)]);
        assert_eq!((view(&s).name.as_str(), view(&s).line.as_str()), ("swirl", "no picture in ~/none"));
        hands(&mut s, &[typed("sea")]);
        assert_eq!((view(&s).name.as_str(), view(&s).line.as_str()), ("no picture by that name", "no picture in ~/none"));
        s.walls_found(Err("cannot be made"));
        assert_eq!(view(&s).line, "~/none cannot be made");
        s.walls_found(Ok(files()));
        assert_eq!(view(&s).name, "sea");
    }

    #[test]
    fn enter_uses_it_and_closes_and_with_shift_stays() {
        let mut s = open("");
        hands(&mut s, &[Hand::Step(6)]);
        assert!(view(&s).usable);
        hands(&mut s, &[Hand::Keep]);
        assert_eq!(s.config.wallpaper.show, Show::File("/w/night-city.png".into()));
        assert!(s.wall_menu_open() && s.look_news());
        let v = view(&s);
        assert!(v.slats[6].used && !v.usable && v.line.ends_with(". in use"));
        hands(&mut s, &[Hand::Step(-1), Hand::Use]);
        assert_eq!((&s.config.wallpaper.show, s.wall_menu_open()), (&Show::Swirl, false));
        hands(&mut s, &[Hand::Step(1), Hand::Use]);
        assert_eq!(s.config.wallpaper.show, Show::Swirl, "one that leaves takes nothing");
    }

    #[test]
    fn a_click_selects_a_slat_and_one_on_the_open_slat_uses_it() {
        let mut s = open("");
        hands(&mut s, &[Hand::Press, Hand::Point(600.0)]);
        assert_eq!(view(&s).slats.iter().position(|s| s.over), Some(1));
        hands(&mut s, &[Hand::Press]);
        assert_eq!((view(&s).name.as_str(), &s.config.wallpaper.show), ("shelf", &Show::Slate));
        hands(&mut s, &[Hand::Press]);
        assert_eq!((&s.config.wallpaper.show, s.wall_menu_open()), (&Show::Sheets(Sheets::Shelf), false));
    }

    #[test]
    fn the_buttons_go_around_and_reach_the_file() {
        let mut s = open("");
        for (button, words) in [(Button::Fit, "column"), (Button::Change, "every hour"), (Button::On, "this screen")] {
            hands(&mut s, &[Hand::Button(button)]);
            let v = view(&s);
            assert!([v.fit, v.change, v.on].contains(&words), "{words}");
        }
        assert!(s.look_news());
        assert_eq!((s.config.wallpaper.fit, s.config.wallpaper.change), (Fit::Column, Change::Hour));
        hands(&mut s, &[Hand::Button(Button::Colors)]);
        assert!(view(&s).colors && s.config.colors.from_picture);
        assert!(s.walls_do(Hand::Button(Button::Random)));
        assert_eq!(s.wall_target().as_deref(), Some("DP-2"));
    }

    #[test]
    fn this_screen_alone_or_all_of_them() {
        let mut s = open("");
        hands(&mut s, &[Hand::Button(Button::On), Hand::Step(5), Hand::Keep]);
        assert_eq!((s.wall("DP-2"), s.wall("DP-3")), (&Show::Swirl, &Show::Slate));
        s.close_wall_menu();
        s.open_wall_menu("DP-2");
        assert_eq!(view(&s).on, "this screen");
        s.open_wall_menu("DP-3");
        assert_eq!((view(&s).on, view(&s).name.as_str()), ("both screens", "slate"));
        // Turned back, the other one follows.
        s.open_wall_menu("DP-2");
        hands(&mut s, &[Hand::Button(Button::On)]);
        assert_eq!((s.wall("DP-3"), s.config.wallpaper.on.len(), view(&s).on), (&Show::Swirl, 0, "both screens"));
    }

    #[test]
    fn small_pictures_are_made_two_at_a_time_the_nearest_first() {
        let mut s = open("");
        s.walls_found(Ok((0..300).map(|i| format!("/w/{i}.png").into()).collect()));
        hands(&mut s, &[Hand::Step(106)]);
        let (a, b) = (s.next_small().unwrap(), s.next_small().unwrap());
        assert_eq!((a.to_str(), s.next_small()), (Some("/w/100.png"), None));
        assert!(["/w/99.png", "/w/101.png"].contains(&b.to_str().unwrap()));
        assert_eq!(view(&s).line, "/w");
        s.small_came(a.clone(), Ok(small(9)));
        let v = view(&s);
        assert_eq!((v.line.as_str(), v.inks[0], v.slats[7].ready.as_ref()), ("5120 \u{d7} 2880, /w", small(9).inks.accent, Some(&a)));
        assert!(s.next_small().is_some() && s.next_small().is_none());
        // Far away it is let go, and made again when it comes near.
        hands(&mut s, &[Hand::Home]);
        s.small_came(b, Ok(small(1)));
        assert!(s.next_small().is_some());
        assert!(!s.small_kept(&a));
        let mut made = 0;
        while let Some(path) = s.next_small() {
            s.small_came(path, Ok(small(2)));
            made += 1;
        }
        assert!(made <= SHOWN + AHEAD, "{made} of 300");
    }

    #[test]
    fn a_file_that_cannot_be_read_says_so_and_cannot_be_used() {
        let mut s = open("");
        hands(&mut s, &[Hand::Step(6)]);
        let path = s.next_small().unwrap();
        s.small_came(path, Err("no".into()));
        let v = view(&s);
        assert_eq!((v.line.as_str(), v.usable), ("cannot be read, /w/night-city.png", false));
        hands(&mut s, &[Hand::Use]);
        assert!(s.wall_menu_open());
    }

    #[test]
    fn a_random_one_is_used_and_selected_and_the_search_is_over() {
        let mut s = open("");
        hands(&mut s, &[typed("sea")]);
        s.random_came(Show::File("/w/dusk.png".into()), None);
        let v = view(&s);
        assert_eq!((v.name.as_str(), v.text.as_str(), v.slats.len()), ("dusk", "", 16));
        assert!(!v.usable && s.look_news());
    }

    #[test]
    fn a_picture_from_elsewhere_stands_before_the_folder() {
        let s = open("show = \"/else/My_dog.jpg\"\n");
        let v = view(&s);
        assert_eq!((v.name.as_str(), v.line.as_str(), v.slats[6].open), ("my dog", "/else. in use", true));
    }

    #[test]
    fn it_turns_around_from_what_is_on_screen_and_leaves_in_order() {
        let mut s = open("");
        let ms = Duration::from_millis;
        assert_eq!(view(&s).parts.body, 1.0);
        s.now += ms(60);
        let before = view(&s).parts;
        assert!(before.body > 0.0 && before.body < 1.0);
        s.close_wall_menu();
        assert_eq!(view(&s).parts, before);
        s.now += ms(30);
        let before = view(&s).parts;
        s.open_wall_menu("DP-2");
        assert_eq!(view(&s).parts, before);
        s.now += ms(2000);
        assert_eq!(view(&s).parts, Parts::default());
        assert!(!s.view_model().motion);
        s.close_wall_menu();
        s.now += ms(100);
        let v = view(&s);
        assert_eq!((v.parts.body, v.parts.top, v.open), (OUT_TOP, 0.0, false));
        s.advance(s.now + ms(360));
        assert!(s.wall_menu.is_none() && s.view_model().wall_menu.is_none());
    }

    #[test]
    fn it_and_the_others_close_each_other() {
        let mut s = open("");
        s.open_side(Side::Right, "DP-2");
        assert!(!s.wall_menu_open());
        s.open_wall_menu("DP-2");
        assert!(s.wall_menu_open() && !s.side_open(Side::Right));
        s.open_quit("DP-2");
        assert!(!s.wall_menu_open());
        s.open_wall_menu("DP-2");
        s.toggle();
        assert!(s.wall_menu.is_none());
        s.open_wall_menu("DP-2");
        assert!(s.wall_menu.is_none(), "not while hidden");
    }
}

//! The little menus of the control menu: internet, bluetooth, audio, night
//! light, power, game mode and anti-flash; and those of the color menu, the
//! programs and the presets. One at a time; it slides out from behind the swirl column over the
//! panel, and the rest dims. Plain data, as [`crate::controls`]: a [`Hand`]
//! goes in, an [`Order`] comes out.

use crate::bluetooth::{self, Bluetooth};
use crate::color::Rgba;
use crate::color_menu::ColorMenu;
use crate::config::{Colors, Config, DEFAULT, Does, FREE, Own, PresetEdit, Starts};
use crate::control::{Audio, Channel, Node, Power};
use crate::controls::{Controls, Field, Line, Order, Slider, Tile, Unsaved, strength};
use crate::game_mode::Turn;
use crate::motion::{EASE, FAST, OUT, Pace, Tween, cascade};
use crate::net::{self, Net};
use crate::programs::Program;
use crate::state::State;
use crate::sysbus::{Call, Join, Row};
use crate::theme::Palette;
use std::time::Duration;

/// How long a scan runs.
pub const SCAN: Duration = Duration::from_secs(6);
/// The dots of a scan go round in this, one dot at a time.
const SWEEP: Duration = Duration::from_millis(1500);
const SWEEP_STEPS: u32 = 39;
/// Past the edge, as a panel's body.
const OUT_X: f32 = 1.3;
/// Any page will do, a network that wants a visit shows its own in the place
/// of it. Quickshell's; the browser asks gnome.org when it is pressed.
const PORTAL: &str = "https://nmcheck.gnome.org/";

/// A password: it is never printed, and its bytes are overwritten when it
/// goes. That holds for the copies kept in this type, not for those a text
/// field makes while it is typed.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Secret(pub String);

impl Drop for Secret {
    fn drop(&mut self) {
        let mut bytes = std::mem::take(&mut self.0).into_bytes();
        // The whole buffer, also what a longer text left behind its end.
        bytes.clear();
        bytes.resize(bytes.capacity(), 0);
        std::hint::black_box(&bytes);
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret")
    }
}

/// What a hand did in a little menu. The strings are ids of rows.
#[derive(Clone, PartialEq, Debug)]
pub enum Hand {
    /// Show the actions of this row, or put them away.
    Fold(String),
    Connect(String),
    /// Also ends an attempt to connect.
    Disconnect(String),
    Forget(String),
    /// Typing in the password field of the open row.
    Password(Secret),
    /// The output or the input to use.
    Choose(Node),
    Scan,
    /// Open [`Tile::details`], and close the panel.
    Details,
    /// Open the page of a network that wants a visit before it lets anybody
    /// out, and close the panel.
    Portal,
    /// The power profile to use, as the machine calls it.
    Profile(String),
    /// Whether the saver takes over on a low battery.
    Saver,
    /// Whether this belongs to game mode.
    Does(Does),
    /// With a game, or by hand.
    Starts,
    /// Anti-flash by day too.
    Always(bool),
    /// Whether this program has the shell's colors.
    Follow(Program),
    EditorsDark,
    /// Put on the preset of this name, `default`, or with `free` the colors
    /// from before one was put on.
    Wear(String),
    SavePreset,
    /// Give the open preset another name: ask for it, type it, take it.
    Rename,
    Named(String),
    Name,
    /// Delete the open preset. The first press asks.
    Delete,
    /// Done, the cross, or a click outside.
    Back,
}

/// A little menu. It exists while it is open and for as long as it takes to
/// leave.
#[derive(Clone, PartialEq, Debug)]
pub struct Little {
    pub tile: Tile,
    pub open: bool,
    gone_at: Duration,
    slide: Tween,
    dim: Tween,
    /// The header, what is in the body, the buttons at the bottom.
    drops: Vec<Tween>,
    unfolded: Option<String>,
    /// The field of the open row, once `connect` asked for it.
    password: Option<Secret>,
    /// The new name of the open preset, while it is typed.
    name: Option<String>,
    /// `delete` was pressed once.
    sure: bool,
    /// When the last scan began.
    scan: Option<Duration>,
}

impl Little {
    fn opening(tile: Tile, parts: usize, now: Duration, pace: Pace) -> Self {
        let away = Tween::still(1.0);
        let c = |ms| pace.control(ms);
        let mut little = Self {
            tile,
            open: true,
            gone_at: now,
            slide: away,
            dim: away,
            drops: vec![away; parts],
            unfolded: None,
            password: None,
            name: None,
            sure: false,
            scan: None,
        };
        little.slide.retarget(0.0, now, 0, c(130), FAST);
        little.dim.retarget(0.0, now, 0, c(100), EASE);
        for (i, drop) in little.drops.iter_mut().enumerate() {
            drop.retarget(0.0, now, c(cascade(i, parts)), c(90), FAST);
        }
        little
    }

    pub(crate) fn close(&mut self, now: Duration, pace: Pace) {
        if std::mem::take(&mut self.open) {
            self.gone_at = now + Duration::from_millis(pace.control(100));
            self.slide.retarget(OUT_X, now, 0, pace.control(100), OUT);
            self.dim.retarget(1.0, now, 0, pace.control(80), EASE);
        }
    }

    pub fn gone(&self, now: Duration) -> bool {
        !self.open && now >= self.gone_at
    }

    pub fn running(&self, now: Duration) -> bool {
        (!self.open && !self.gone(now)) || self.slide.running(now) || self.dim.running(now) || self.drops.iter().any(|t| t.running(now))
    }

    pub fn scanning(&self, now: Duration) -> bool {
        self.open && self.scan.is_some_and(|from| now < from + SCAN)
    }

    /// How far the dots of the scan are, `None` while none runs.
    fn sweep(&self, now: Duration) -> Option<u32> {
        let from = self.scan.filter(|_| self.scanning(now))?;
        Some((steps(now - from) % u128::from(SWEEP_STEPS)) as u32)
    }

    /// When the dots move on, or the scan ends.
    pub fn next_change(&self, now: Duration) -> Option<Duration> {
        let from = self.scan.filter(|_| self.scanning(now))?;
        let next = ((steps(now - from) + 1) * SWEEP.as_nanos()).div_ceil(u128::from(SWEEP_STEPS));
        Some(from + Duration::from_nanos_u128(next).min(SCAN))
    }

    /// It has a field that wants the keyboard.
    pub fn typing(&self) -> bool {
        self.open && (self.password.is_some() || self.name.is_some())
    }

    /// Something stands in it.
    pub(crate) fn password_typed(&self) -> bool {
        self.open && self.password.as_ref().is_some_and(|p| !p.0.is_empty())
    }

    pub(crate) fn end_typing(&mut self) {
        (self.password, self.name) = (None, None);
    }
}

fn steps(since: Duration) -> u128 {
    since.as_nanos() * u128::from(SWEEP_STEPS) / SWEEP.as_nanos()
}

#[derive(Clone, PartialEq, Debug)]
pub struct LittleView {
    pub title: &'static str,
    /// How far it still is behind the column, and how far the rest is lit.
    pub slide: f32,
    pub dim: f32,
    /// How far above its place each part still is, see `Little::drops`.
    pub drops: Vec<f32>,
    /// `None` where there is nothing to scan with. Then how far the dots are.
    pub scan: Option<Option<u32>>,
    /// `save as preset`, and whether it has something to do.
    pub save: Option<bool>,
    pub slider: Option<(Slider, Line)>,
    /// Lists of rows, some under a header.
    pub groups: Vec<(Option<&'static str>, Vec<RowView>)>,
    /// Rows of a name and a value, below those.
    pub options: Vec<OptionView>,
    /// A sentence under those.
    pub small: Option<&'static str>,
    /// The network in use is an open one: it may have a page to visit first.
    pub portal: bool,
    /// Said in the place of the rows when there is none.
    pub quiet: Option<&'static str>,
}

/// A row that a press changes.
#[derive(Clone, PartialEq, Debug)]
pub struct OptionView {
    pub name: String,
    pub value: Choice,
    /// Some room above it.
    pub apart: bool,
    pub press: Hand,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Choice {
    /// Two dots that join, and `on` or `off`. `narrow` leaves more room for
    /// the name.
    Switch { on: bool, narrow: bool },
    /// The same dots and a word that stays: when it happens.
    Says { on: bool, word: &'static str },
    Word(&'static str),
}

/// Where the saver takes over once the switch is on: the design's.
const SAVER_BELOW: u32 = 20;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct RowView {
    pub name: String,
    pub line: String,
    /// Filled with the accent.
    pub on: bool,
    /// The line is in the quiet style.
    pub busy: bool,
    /// Whether its actions show; `None` for a row that has none.
    pub unfolded: Option<bool>,
    pub press: Option<Hand>,
    /// What the arrow does, where it is not what the row does.
    pub fold: Option<Hand>,
    /// In the place of the line: the inks, the text, the accent, the ground.
    pub swatches: Vec<Rgba>,
    pub actions: Vec<(&'static str, Hand)>,
    pub password: Option<Secret>,
    /// A name that is typed, in the place of the password.
    pub renamed: Option<String>,
}

impl Controls {
    fn little(&mut self) -> Option<&mut Little> {
        self.menu.as_mut().filter(|m| m.open)
    }

    /// The rows of internet or bluetooth.
    fn devices(&self, tile: Tile) -> Vec<Row> {
        match tile {
            Tile::Internet => self.net.as_ref().map(Net::rows),
            Tile::Bluetooth => self.bluetooth.as_ref().map(|b| b.rows(&self.busy)),
            _ => None,
        }
        .unwrap_or_default()
    }

    /// The calls that begin a scan, and those that end it: NetworkManager
    /// ends its own. Empty when there is nothing to scan with.
    fn scan_calls(&self, tile: Tile) -> (Vec<Call>, Vec<Call>) {
        match (tile, &self.net, &self.bluetooth) {
            (Tile::Internet, Some(net), _) => (net.calls(&net::Action::Scan), Vec::new()),
            (Tile::Bluetooth, _, Some(bt)) => {
                (bt.calls(&bluetooth::Action::Discover(true)), bt.calls(&bluetooth::Action::Discover(false)))
            }
            _ => Default::default(),
        }
    }

    fn scan(&mut self, now: Duration) -> Order {
        let Some(tile) = self.little().map(|m| m.tile) else { return Order::Nothing };
        let (start, stop) = self.scan_calls(tile);
        if start.is_empty() {
            return Order::Nothing;
        }
        if let Some(menu) = self.little() {
            menu.scan = Some(now);
        }
        Order::Scan { start, stop }
    }

    /// A menu that opened before its adapter was there, or was on, scans now.
    fn scan_late(&mut self, tile: Tile, now: Duration) -> Order {
        match self.little() {
            Some(menu) if menu.tile == tile && menu.scan.is_none() => self.scan(now),
            _ => Order::Nothing,
        }
    }

    /// Take what came while a password was typed.
    pub(crate) fn catch_up(&mut self) {
        if !self.menu.as_ref().is_some_and(Little::typing)
            && let Some(net) = self.net_later.take()
        {
            self.net = Some(net);
        }
    }

    pub fn set_net(&mut self, net: Net, now: Duration) -> Order {
        if self.menu.as_ref().is_some_and(Little::typing) {
            self.net_later = Some(net);
            return Order::Nothing;
        }
        self.net_later = None;
        let busy = |rows: Vec<Row>, id: &String| rows.iter().any(|r| r.id == *id && r.busy);
        // NetworkManager answers at once and says later how it went.
        if let Some(id) = self.asked.clone().filter(|id| busy(self.devices(Tile::Internet), id) && !busy(net.rows(), id)) {
            match net.rows().iter().any(|r| r.id == id && r.connected) {
                true => self.asked = None,
                false => self.joined(&id, false),
            }
        }
        self.net = Some(net);
        self.scan_late(Tile::Internet, now)
    }

    pub fn set_bluetooth(&mut self, bluetooth: Bluetooth, now: Duration) -> Order {
        self.bluetooth = Some(bluetooth);
        self.scan_late(Tile::Bluetooth, now)
    }

    /// The calls of an attempt to connect are done. For bluetooth that is its
    /// end; for a network `well` only means that it has begun.
    pub fn joined(&mut self, id: &str, well: bool) {
        self.busy.remove(id);
        if !well && self.asked.take_if(|asked| asked == id).is_some() {
            self.failed = Some(id.into());
        }
    }

    /// The calls of an action on a row of the open menu.
    fn row_calls(&self, tile: Tile, hand: &Hand, password: Option<Secret>) -> Vec<Call> {
        match (tile, &self.net, &self.bluetooth) {
            (Tile::Internet, Some(net), _) => net.calls(&match (hand, password) {
                (Hand::Connect(id), Some(mut secret)) => net::Action::ConnectWith { id: id.clone(), password: std::mem::take(&mut secret.0) },
                (Hand::Connect(id), None) => net::Action::Connect(id.clone()),
                (Hand::Disconnect(id), _) => net::Action::Disconnect(id.clone()),
                (Hand::Forget(id), _) => net::Action::Forget(id.clone()),
                _ => return Vec::new(),
            }),
            (Tile::Bluetooth, _, Some(bt)) => bt.calls(&match hand {
                Hand::Connect(id) => bluetooth::Action::Connect(id.clone()),
                Hand::Disconnect(id) => bluetooth::Action::Disconnect(id.clone()),
                Hand::Forget(id) => bluetooth::Action::Forget(id.clone()),
                _ => return Vec::new(),
            }),
            _ => Vec::new(),
        }
    }

    pub(crate) fn little_view(&self, output: &str, now: Duration, config: &Config) -> Option<LittleView> {
        let menu = self.menu.as_ref().filter(|m| !m.gone(now))?;
        let groups = self.groups(menu, config);
        let quiet = match menu.tile {
            _ if groups.iter().any(|(_, rows)| !rows.is_empty()) => None,
            Tile::Internet => Some(match &self.net {
                Some(Net { wifi: Some(wifi), .. }) if !wifi.on => "wifi is off",
                Some(Net { wifi: None, .. }) => "no adapter",
                _ => "nothing found",
            }),
            Tile::Bluetooth => Some(match &self.bluetooth {
                Some(Bluetooth { adapter: Some(adapter), .. }) if !adapter.powered => "it is off",
                Some(Bluetooth { adapter: None, .. }) => "no adapter",
                _ => "nothing found",
            }),
            Tile::Audio => Some("no device"),
            _ => None,
        };
        Some(LittleView {
            title: if menu.tile == Tile::Colors { "programs" } else { menu.tile.name() },
            slide: menu.slide.value(now),
            dim: menu.dim.value(now),
            drops: menu.drops.iter().map(|t| t.value(now)).collect(),
            scan: (!self.scan_calls(menu.tile).0.is_empty()).then(|| menu.sweep(now)),
            save: (menu.tile == Tile::Presets).then(|| config.colors.can_save()),
            slider: match menu.tile {
                Tile::NightLight => Some((Slider::Warmth, self.line(Slider::Warmth, output))),
                Tile::Flashbang => Some((Slider::Strength, strength(&config.flash))),
                _ => None,
            },
            groups,
            options: self.options(menu.tile, config),
            small: (menu.tile == Tile::Colors).then_some("kitty and vs code keep the background of the night."),
            portal: menu.tile == Tile::Internet && self.net.as_ref().is_some_and(Net::open),
            quiet,
        })
    }

    fn options(&self, tile: Tile, config: &Config) -> Vec<OptionView> {
        match tile {
            // Only where there is a battery to run low.
            Tile::PowerProfile if self.battery.is_some() => {
                let below = config.battery.saver_below;
                let name = format!("saver below {}%", if below > 0 { below } else { SAVER_BELOW });
                vec![OptionView { name, value: Choice::Switch { on: below > 0, narrow: false }, apart: true, press: Hand::Saver }]
            }
            Tile::Colors => {
                let row = |p: Program| {
                    let value = Choice::Says { on: config.apps.follow.contains(&p), word: p.when() };
                    OptionView { name: p.name().into(), value, apart: false, press: Hand::Follow(p) }
                };
                let value = Choice::Switch { on: config.apps.editors_dark, narrow: false };
                let dark = OptionView { name: "editors stay dark".into(), value, apart: true, press: Hand::EditorsDark };
                Program::ALL.into_iter().map(row).chain([dark]).collect()
            }
            Tile::GameMode => {
                let mode = &config.game.mode;
                let part = |does| {
                    let name = match does {
                        Does::Paint => "paint stands still",
                        Does::Effects => "no window effects",
                        Does::Quiet => "quiet, urgent still comes",
                        Does::Performance => "performance profile",
                        Does::Bar => "bar hides",
                    };
                    let value = Choice::Switch { on: mode.does.contains(&does), narrow: true };
                    OptionView { name: name.into(), value, apart: false, press: Hand::Does(does) }
                };
                let can = |does: &Does| *does != Does::Performance || self.power.here().is_some();
                let starts = OptionView { name: "starts".into(), value: Choice::Word(mode.starts.name()), apart: true, press: Hand::Starts };
                Does::ALL.into_iter().filter(can).map(part).chain([starts]).collect()
            }
            _ => Vec::new(),
        }
    }

    fn groups(&self, menu: &Little, config: &Config) -> Vec<(Option<&'static str>, Vec<RowView>)> {
        let pick = |name: String, line: String, on: bool, press: Hand| RowView { name, line, on, press: Some(press), ..RowView::default() };
        match menu.tile {
            Tile::PowerProfile => {
                let Some(power) = self.power.here() else { return Vec::new() };
                let row = |p: &String| {
                    let lasts = self.drain.lasts(p, *p == power.profile, self.battery.as_ref()).unwrap_or_default();
                    pick(Power::word(p), lasts, *p == power.profile, Hand::Profile(p.clone()))
                };
                return vec![(None, power.profiles().iter().map(row).collect())];
            }
            Tile::Flashbang => {
                let always = config.flash.always;
                let rows = vec![
                    pick("night mode".into(), "white windows open dim".into(), !always, Hand::Always(false)),
                    pick("always".into(), "by day too".into(), always, Hand::Always(true)),
                ];
                return vec![(Some("when"), rows)];
            }
            Tile::GameMode | Tile::NightLight | Tile::Colors => return Vec::new(),
            Tile::Presets => return vec![(None, presets(menu, self.unsaved, &config.colors))],
            _ => {}
        }
        if menu.tile == Tile::Audio {
            let Some(audio) = self.audio.here() else { return Vec::new() };
            let group = |title, all: &[Channel], used: Option<&Channel>| {
                let row = |c: &Channel| pick(c.label.clone(), String::new(), used.is_some_and(|u| u.node == c.node), Hand::Choose(c.node.clone()));
                (Some(title), all.iter().map(row).collect::<Vec<_>>())
            };
            let groups = [group("output", &audio.outputs, audio.output()), group("input", &audio.inputs, audio.input())];
            return groups.into_iter().filter(|(_, rows)| !rows.is_empty()).collect();
        }
        let row = |r: Row| {
            let id = || r.id.clone();
            let mut actions = Vec::new();
            let password = menu.password.clone().filter(|_| menu.unfolded.as_ref() == Some(&r.id));
            match (&password, r.join) {
                _ if r.connected => actions.push(("disconnect", Hand::Disconnect(id()))),
                _ if r.busy => actions.push(("cancel", Hand::Disconnect(id()))),
                (Some(Secret(typed)), _) if typed.is_empty() => {}
                (Some(_), _) | (_, Join::Now | Join::Password) => actions.push(("connect", Hand::Connect(id()))),
                (None, Join::No) => {}
            }
            if r.known {
                actions.push(("forget", Hand::Forget(id())));
            }
            let has = !actions.is_empty() || password.is_some();
            let unfolded = has.then_some(menu.unfolded.as_ref() == Some(&r.id));
            RowView {
                line: match self.failed.as_ref() == Some(&r.id) && !r.connected && !r.busy {
                    true => "did not connect".into(),
                    false => r.line,
                },
                on: r.connected,
                busy: r.busy,
                unfolded,
                press: has.then(|| Hand::Fold(r.id.clone())),
                actions: if unfolded == Some(true) { actions } else { Vec::new() },
                password,
                name: r.name,
                ..RowView::default()
            }
        };
        vec![(None, self.devices(menu.tile).into_iter().map(row).collect())]
    }
}

/// `default`, the colors that are none, and every preset.
fn presets(menu: &Little, unsaved: Option<Unsaved>, colors: &Colors) -> Vec<RowView> {
    let row = |name: &str, own: Own| {
        let mut worn = Colors { mode: colors.mode, ..Colors::default() };
        worn.wear(own);
        let p = Palette::of(&worn);
        RowView {
            name: name.into(),
            on: own == colors.own(),
            press: Some(Hand::Wear(name.into())),
            swatches: p.swirl.into_iter().chain([p.ink, p.accent_fill, p.ground]).collect(),
            ..RowView::default()
        }
    };
    let free = match colors.preset_in_use() {
        FREE => Some(colors.own()),
        _ => unsaved.map(|u| u.own).filter(|own| colors.preset.iter().all(|p| p.own() != *own)),
    };
    let free = free.map(|own| RowView { name: "not saved".into(), ..row(FREE, own) });
    let kept = colors.preset.iter().map(|preset| {
        let open = menu.unfolded.as_ref() == Some(&preset.name);
        let renamed = menu.name.clone().filter(|_| open);
        let actions = match &renamed {
            _ if !open => Vec::new(),
            Some(to) if colors.can_rename(&preset.name, to) => vec![("keep", Hand::Name)],
            Some(to) if colors.preset.iter().any(|p| p.name == to.trim()) => vec![("taken", Hand::Named(to.clone()))],
            Some(_) => Vec::new(),
            None => vec![("rename", Hand::Rename), (if menu.sure { "sure?" } else { "delete" }, Hand::Delete)],
        };
        let fold = Some(Hand::Fold(preset.name.clone()));
        RowView { unfolded: Some(open), fold, actions, renamed, ..row(&preset.name, preset.own()) }
    });
    [row(DEFAULT, Own::default())].into_iter().chain(free).chain(kept).collect()
}

impl State {
    /// The arrow of a button, or a right click on it.
    pub fn open_little(&mut self, tile: Tile) -> Order {
        if !tile.has_menu() || !self.side_open(crate::Side::Right) {
            return Order::Nothing;
        }
        self.lay_over(tile)
    }

    /// The programs that follow the colors, or the presets, over the color menu.
    pub(crate) fn open_over_colors(&mut self, tile: Tile) {
        self.lay_over(tile);
    }

    fn lay_over(&mut self, tile: Tile) -> Order {
        self.typing = false;
        let (now, pace) = (self.now, self.config.motion.pace());
        let c = &mut self.controls;
        c.focus = None;
        c.failed = None;
        c.menu = Some(Little::opening(tile, 0, now, pace));
        // What there is to drop into place, once it is known what it shows.
        let v = c.little_view("", now, &self.config);
        let parts = v.map_or(0, |v| {
            let rows: usize = v.groups.iter().map(|(title, rows)| usize::from(title.is_some()) + rows.len()).sum();
            1 + rows.min(20) + v.options.len() + usize::from(v.slider.is_some() || v.quiet.is_some()) + usize::from(v.small.is_some()) + if v.scan.is_some() || v.save.is_some() { 2 } else { 1 }
        });
        c.menu = Some(Little::opening(tile, parts, now, pace));
        c.scan(now)
    }

    /// Esc, or a click outside: one step back. `false` when there is none
    /// left but to close the panel.
    pub fn back(&mut self) -> bool {
        let (now, pace) = (self.now, self.config.motion.pace());
        if let Some(menu) = self.controls.little() {
            menu.close(now, pace);
            self.controls.focus = None;
            return true;
        }
        std::mem::take(&mut self.typing) || self.color_open() && self.color.as_mut().is_some_and(ColorMenu::end_typing)
    }

    /// A hand in the little menu.
    pub fn little(&mut self, hand: Hand) -> Order {
        let now = self.now;
        let c = &mut self.controls;
        let Some(menu) = c.little() else { return Order::Nothing };
        let tile = menu.tile;
        // Any other hand is a no.
        let sure = std::mem::take(&mut menu.sure);
        match hand {
            Hand::Fold(id) => {
                menu.end_typing();
                menu.unfolded = (menu.unfolded.as_ref() != Some(&id)).then_some(id);
                Order::Nothing
            }
            Hand::Password(typed) => {
                if let Some(password) = &mut menu.password {
                    *password = typed;
                }
                Order::Nothing
            }
            Hand::Connect(ref id) => {
                let password = menu.password.take();
                let asks = c.devices(tile).iter().any(|r| r.id == *id && r.join == Join::Password);
                if asks && password.as_ref().is_none_or(|p| p.0.is_empty()) {
                    if let Some(menu) = c.little() {
                        menu.password = Some(Secret::default());
                    }
                    return Order::Type(Field::Password);
                }
                let calls = c.row_calls(tile, &hand, password);
                if calls.is_empty() {
                    return Order::Nothing;
                }
                c.failed = None;
                c.asked = Some(id.clone());
                c.busy.insert(id.clone());
                Order::Join { id: id.clone(), calls }
            }
            Hand::Disconnect(ref id) | Hand::Forget(ref id) => {
                c.asked.take_if(|asked| asked == id);
                Order::Bus(c.row_calls(tile, &hand, None))
            }
            Hand::Choose(node) => {
                let used = c.audio.here().is_some_and(|a: &Audio| [a.output(), a.input()].iter().flatten().any(|c| c.node == node));
                if used { Order::Nothing } else { Order::Choose(node) }
            }
            Hand::Scan => c.scan(now),
            Hand::Profile(name) => {
                self.game_mode.let_go(Does::Performance);
                Order::Profile(Turn::To(name))
            }
            Hand::Saver => {
                let below = &mut self.config.battery.saver_below;
                *below = if *below > 0 { 0 } else { SAVER_BELOW };
                Order::Save
            }
            Hand::Does(part) => {
                let does = &mut self.config.game.mode.does;
                match does.iter().position(|d| *d == part) {
                    Some(at) => drop(does.remove(at)),
                    None => does.push(part),
                }
                Order::Save
            }
            Hand::Starts => {
                let starts = &mut self.config.game.mode.starts;
                *starts = if *starts == Starts::ByHand { Starts::WithAGame } else { Starts::ByHand };
                Order::Save
            }
            Hand::Always(always) if self.config.flash.always == always => Order::Nothing,
            Hand::Always(always) => {
                self.config.flash.always = always;
                Order::Save
            }
            Hand::Follow(program) => {
                self.config.apps.turn(program);
                Order::Save
            }
            Hand::EditorsDark => {
                self.config.apps.editors_dark ^= true;
                Order::Save
            }
            Hand::Wear(name) => {
                menu.end_typing();
                let colors = &self.config.colors;
                let free = colors.preset_in_use() == FREE;
                let preset = |own| Unsaved { own, from_picture: false, inks: None };
                let on = match name.as_str() {
                    DEFAULT => preset(Own::default()),
                    // They are on already.
                    FREE if free => return Order::Nothing,
                    FREE => match self.controls.unsaved {
                        Some(unsaved) => unsaved,
                        None => return Order::Nothing,
                    },
                    name => match colors.preset.iter().find(|p| p.name == name) {
                        Some(p) => preset(p.own()),
                        None => return Order::Nothing,
                    },
                };
                if free {
                    self.controls.unsaved = Some(Unsaved { own: colors.own(), from_picture: colors.from_picture, inks: self.own_inks });
                }
                self.recolor(|c| {
                    c.wear(on.own);
                    c.from_picture = on.from_picture;
                });
                self.own_inks = on.inks;
                Order::Save
            }
            Hand::SavePreset if self.config.colors.can_save() => {
                menu.end_typing();
                self.recolor(Colors::save_preset);
                Order::Save
            }
            Hand::SavePreset => Order::Nothing,
            Hand::Rename => {
                menu.name = menu.unfolded.clone();
                if menu.name.is_some() { Order::Type(Field::Preset) } else { Order::Nothing }
            }
            Hand::Named(typed) => {
                if let Some(name) = &mut menu.name {
                    *name = typed;
                }
                Order::Nothing
            }
            Hand::Name => {
                let (Some(name), Some(to)) = (menu.unfolded.clone(), menu.name.clone()) else { return Order::Nothing };
                // The field stays until the name is one.
                if !self.config.colors.can_rename(&name, &to) {
                    return Order::Nothing;
                }
                let to = to.trim().to_string();
                (menu.name, menu.unfolded) = (None, Some(to.clone()));
                if name == to {
                    return Order::Nothing;
                }
                self.recolor(|c| c.preset.iter_mut().filter(|p| p.name == name).for_each(|p| p.name = to.clone()));
                Order::Preset(PresetEdit::Rename { name, to })
            }
            Hand::Delete if !sure => {
                menu.sure = menu.unfolded.is_some();
                Order::Nothing
            }
            Hand::Delete => {
                let Some(name) = menu.unfolded.take() else { return Order::Nothing };
                self.recolor(|c| c.preset.retain(|p| p.name != name));
                Order::Preset(PresetEdit::Delete(name))
            }
            Hand::Details | Hand::Portal => {
                let argv: &[&str] = match hand {
                    Hand::Portal => &["xdg-open", PORTAL],
                    _ => tile.details().unwrap_or_default(),
                };
                if argv.is_empty() {
                    return Order::Nothing;
                }
                self.close_side(crate::Side::Right);
                Order::Start(argv.iter().map(|word| word.to_string()).collect())
            }
            Hand::Back => {
                self.back();
                Order::Nothing
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Side;
    use crate::clock::ClockTime;
    use crate::config::Config;
    use crate::net::Link;
    use crate::sysbus::Objects;
    use crate::sysbus::tests::{path, paths};
    use std::collections::BTreeMap;

    #[test]
    fn the_menus_of_power_game_mode_and_anti_flash_change_what_they_show() {
        use crate::control::power::tests::power;
        use crate::controls::Known;
        use crate::vitals::sysfs::Battery;
        let mut s = State::new(Config::default(), ClockTime::hms(10, 9, 30), chrono::NaiveDate::from_ymd_opt(2026, 12, 28).unwrap());
        s.monitor_added("DP-2", (2560, 1440));
        s.open_side(Side::Right, "DP-2");
        s.controls.power = Known::Here(power("balanced"));
        let view = |s: &State| s.controls.little_view("DP-2", s.now, &s.config).unwrap();
        let rows = |s: &State| view(s).groups.into_iter().flat_map(|(_, rows)| rows).map(|r| (r.name, r.line, r.on)).collect::<Vec<_>>();
        let row = |name: &str, line: &str, on| (name.to_string(), line.to_string(), on);

        s.open_little(Tile::PowerProfile);
        assert_eq!(rows(&s), [row("saver", "", false), row("balanced", "", true), row("performance", "", false)]);
        assert!(view(&s).options.is_empty() && view(&s).quiet.is_none(), "without a battery nothing runs low");
        s.set_battery(Battery { percent: 50.0, charging: false, name: None, status: Some("discharging".into()), watts: Some(10.0), hours: Some(2.0), health: None });
        assert_eq!(rows(&s)[1], row("balanced", "about 2 h 0 min", true));
        assert_eq!((view(&s).options[0].name.as_str(), view(&s).options[0].value), ("saver below 20%", Choice::Switch { on: true, narrow: false }));
        assert_eq!(s.little(Hand::Saver), Order::Save);
        assert_eq!((s.config.battery.saver_below, view(&s).options[0].name.as_str()), (0, "saver below 20%"));
        assert_eq!(s.little(Hand::Profile("performance".into())), Order::Profile(Turn::To("performance".into())));

        s.open_little(Tile::GameMode);
        let options = |s: &State| view(s).options.iter().map(|o| (o.name.clone(), o.value)).collect::<Vec<_>>();
        assert_eq!(options(&s).len(), 6);
        assert_eq!(options(&s)[4], ("bar hides".into(), Choice::Switch { on: false, narrow: true }));
        assert_eq!((s.little(Hand::Does(Does::Bar)), s.little(Hand::Does(Does::Paint)), s.little(Hand::Starts)), (Order::Save, Order::Save, Order::Save));
        assert_eq!(s.config.game.mode.does, [Does::Effects, Does::Quiet, Does::Performance, Does::Bar]);
        assert_eq!(options(&s)[5], ("starts".into(), Choice::Word("by hand")));
        s.controls.power = Known::Missing;
        assert!(!options(&s).iter().any(|(name, _)| name == "performance profile"));

        s.open_little(Tile::Flashbang);
        assert_eq!(rows(&s), [row("night mode", "white windows open dim", true), row("always", "by day too", false)]);
        assert_eq!((s.little(Hand::Always(false)), s.little(Hand::Always(true))), (Order::Nothing, Order::Save));
        assert!(rows(&s)[1].2);
        assert_eq!(view(&s).slider, Some((Slider::Strength, Line::At { at: 0.6, steps: 20, text: "60%".into(), muted: false })));
    }

    const HCI: &str = "/org/bluez/hci0";
    const NM: &str = "org.freedesktop.NetworkManager";
    const NM_PATH: &str = "/org/freedesktop/NetworkManager";

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn bluetooth(powered: bool, connected: bool) -> Bluetooth {
        let mut o = Objects::default();
        o.put(HCI, "org.bluez.Adapter1", &[("Powered", powered.into())]);
        for (name, paired, connected) in [("pad", true, connected), ("tv", false, false)] {
            let of = [
                ("Adapter", path(HCI)),
                ("Name", name.into()),
                ("Alias", name.into()),
                ("Paired", paired.into()),
                ("Connected", connected.into()),
            ];
            o.put(&format!("{HCI}/{name}"), "org.bluez.Device1", &of);
        }
        Bluetooth::read(&o)
    }

    /// Wifi that sees an open network and one with a password.
    fn net() -> Net {
        let mut o = Objects::default();
        o.put(NM_PATH, NM, &[("WirelessEnabled", true.into()), ("WirelessHardwareEnabled", true.into())]);
        let radio = format!("{NM_PATH}/Devices/3");
        o.put(&radio, &format!("{NM}.Device"), &[("State", 30u32.into())]);
        for (ap, keys) in [("cafe", 0u32), ("upstairs", 0x188)] {
            let of = [("Ssid", ap.as_bytes().to_vec().into()), ("Strength", 70u8.into()), ("Flags", (keys & 1).into()), ("RsnFlags", keys.into())];
            o.put(&format!("{NM_PATH}/AccessPoint/{ap}"), &format!("{NM}.AccessPoint"), &of);
        }
        let all = ["cafe", "upstairs"].map(|ap| format!("{NM_PATH}/AccessPoint/{ap}"));
        o.put(&radio, &format!("{NM}.Device.Wireless"), &[("AccessPoints", paths(&all.each_ref().map(String::as_str)))]);
        Net::read(&o, &BTreeMap::new())
    }

    fn state() -> State {
        let date = chrono::NaiveDate::from_ymd_opt(2026, 12, 28).unwrap();
        let mut s = State::new(Config::default(), ClockTime::hms(10, 9, 30), date);
        s.monitor_added("DP-2", (1920, 1080));
        s.open_side(Side::Right, "DP-2");
        s.advance(ms(5000));
        s
    }

    fn view(s: &State) -> LittleView {
        s.controls.little_view("DP-2", s.now, &s.config).expect("a little menu")
    }

    fn row(s: &State, name: &str) -> RowView {
        view(s).groups.into_iter().flat_map(|(_, rows)| rows).find(|r| r.name == name).unwrap()
    }

    fn press(s: &mut State, name: &str) -> Order {
        let hand = row(s, name).press.unwrap();
        s.little(hand)
    }

    fn act(s: &mut State, name: &str, what: &str) -> Order {
        let hand = row(s, name).actions.into_iter().find(|(label, _)| *label == what).unwrap().1;
        s.little(hand)
    }

    #[test]
    fn details_and_the_portal_open_a_program_and_close_the_panel() {
        let mut s = state();
        s.controls.net = Some(net());
        let _ = s.open_little(Tile::Internet);
        assert!(!view(&s).portal, "it is on no network");
        let mut on = net();
        on.networks.iter_mut().find(|n| n.name == "cafe").unwrap().link = Link::Connected;
        s.controls.net = Some(on);
        assert!(view(&s).portal);
        assert_eq!(s.little(Hand::Portal), Order::Start(vec!["xdg-open".into(), PORTAL.into()]));
        assert!(!s.side_open(Side::Right));
        s.open_side(Side::Right, "DP-2");
        let _ = s.open_little(Tile::NightLight);
        assert_eq!(s.little(Hand::Details), Order::Nothing, "it is all there");
        let _ = s.open_little(Tile::Audio);
        assert_eq!(s.little(Hand::Details), Order::Start(vec!["pavucontrol-qt".into()]));
    }

    fn methods(calls: &[Call]) -> Vec<&'static str> {
        calls.iter().map(|c| c.method).collect()
    }

    #[test]
    fn esc_closes_the_little_menu_first_and_the_panel_second() {
        let mut s = state();
        s.open_little(Tile::Audio);
        assert!(view(&s).slide == 1.0 && view(&s).dim == 1.0);
        s.advance(ms(5600));
        assert!(view(&s).slide == 0.0 && !s.view_model().motion);
        assert!(s.back() && s.side_open(Side::Right));
        assert!(s.view_model().motion, "it leaves");
        assert!(!s.back(), "nothing left but the panel");
        s.advance(ms(5700));
        assert!(s.controls.menu.is_none() && !s.view_model().motion);
    }

    #[test]
    fn it_leaves_with_the_panel() {
        let mut s = state();
        s.open_little(Tile::Audio);
        s.close_side(Side::Right);
        assert!(!s.controls.menu.as_ref().unwrap().open);
        assert_eq!(s.open_little(Tile::Audio), Order::Nothing);
        s.open_side(Side::Right, "DP-2");
        s.open_little(Tile::Audio);
        s.toggle();
        assert!(s.controls.menu.is_none());
    }

    #[test]
    fn a_scan_runs_six_seconds_and_only_while_the_menu_is_open() {
        let mut s = state();
        let _ = s.controls.set_bluetooth(bluetooth(true, true), ms(5000));
        let Order::Scan { start, stop } = s.open_little(Tile::Bluetooth) else { panic!("it scans as it opens") };
        assert_eq!((methods(&start), methods(&stop)), (vec!["StartDiscovery"], vec!["StopDiscovery"]));
        assert_eq!(view(&s).scan, Some(Some(0)));
        assert!(s.view_model().scanning);
        assert_eq!(s.view_model().wake, Some(ms(5000) + Duration::from_nanos(38_461_539)));
        s.advance(ms(5039));
        assert_eq!(view(&s).scan, Some(Some(1)));
        s.advance(ms(10_999));
        assert!(s.view_model().scanning);
        assert_eq!(s.view_model().wake, Some(ms(11_000)));
        s.advance(ms(11_000));
        assert_eq!((view(&s).scan, s.view_model().scanning, s.view_model().wake), (Some(None), false, None));
        assert!(matches!(s.little(Hand::Scan), Order::Scan { .. }));
        assert!(s.view_model().scanning);
        s.back();
        assert!(!s.view_model().scanning && s.view_model().wake.is_none());
    }

    #[test]
    fn a_scan_waits_for_its_adapter() {
        let mut s = state();
        assert_eq!(s.open_little(Tile::Bluetooth), Order::Nothing);
        assert_eq!(s.controls.set_bluetooth(Bluetooth::default(), ms(5000)), Order::Nothing);
        assert_eq!((view(&s).scan, view(&s).quiet), (None, Some("no adapter")));
        assert_eq!(s.controls.set_bluetooth(bluetooth(false, false), ms(5000)), Order::Nothing);
        assert!(matches!(s.controls.set_bluetooth(bluetooth(true, false), ms(5000)), Order::Scan { .. }));
        assert_eq!(s.controls.set_bluetooth(bluetooth(true, true), ms(5000)), Order::Nothing, "it has begun");
    }

    #[test]
    fn a_device_opens_to_its_actions_one_at_a_time() {
        let mut s = state();
        let _ = s.controls.set_bluetooth(bluetooth(true, true), ms(5000));
        let _ = s.open_little(Tile::Bluetooth);
        assert!(row(&s, "pad").on && row(&s, "pad").actions.is_empty());
        press(&mut s, "pad");
        let labels = |s: &State, name| row(s, name).actions.iter().map(|a| a.0).collect::<Vec<_>>();
        assert_eq!(labels(&s, "pad"), ["disconnect", "forget"]);
        press(&mut s, "tv");
        assert_eq!((labels(&s, "pad"), labels(&s, "tv")), (vec![], vec!["connect"]));
        press(&mut s, "tv");
        assert_eq!(row(&s, "tv").unfolded, Some(false));
        press(&mut s, "pad");
        let Order::Bus(calls) = act(&mut s, "pad", "forget") else { panic!() };
        assert_eq!(methods(&calls), ["RemoveDevice"]);
    }

    #[test]
    fn a_device_says_that_it_connects_and_when_it_could_not() {
        let mut s = state();
        let _ = s.controls.set_bluetooth(bluetooth(true, false), ms(5000));
        let _ = s.open_little(Tile::Bluetooth);
        press(&mut s, "pad");
        let Order::Join { id, calls } = act(&mut s, "pad", "connect") else { panic!() };
        assert_eq!(methods(&calls), ["Connect"]);
        assert_eq!((row(&s, "pad").line.as_str(), row(&s, "pad").busy), ("connecting", true));
        s.controls.joined(&id, false);
        assert_eq!((row(&s, "pad").line.as_str(), row(&s, "pad").busy), ("did not connect", false));
        // Ended by hand: that is no failure.
        act(&mut s, "pad", "connect");
        assert!(matches!(act(&mut s, "pad", "cancel"), Order::Bus(_)));
        s.controls.joined(&id, false);
        assert_eq!(row(&s, "pad").line, "paired");
    }

    #[test]
    fn a_secured_network_asks_for_its_password() {
        let mut s = state();
        let _ = s.controls.set_net(net(), ms(5000));
        let Order::Scan { stop, .. } = s.open_little(Tile::Internet) else { panic!() };
        assert!(stop.is_empty());
        press(&mut s, "cafe");
        assert!(matches!(act(&mut s, "cafe", "connect"), Order::Join { .. }));
        press(&mut s, "upstairs");
        assert!(!s.view_model().sides.values().any(|v| v.typing));
        assert_eq!(act(&mut s, "upstairs", "connect"), Order::Type(Field::Password));
        assert!(s.view_model().sides.values().all(|v| v.typing), "the panel wants the keyboard");
        assert_eq!((row(&s, "upstairs").actions, row(&s, "cafe").password), (vec![], None));
        assert_eq!(s.controls.set_net(Net::default(), ms(5000)), Order::Nothing);
        s.advance(ms(5000));
        assert_eq!(view(&s).groups[0].1.len(), 2, "the rows stay where they are while one is typed in");
        let id = "wifi:upstairs".to_string();
        assert_eq!(s.little(Hand::Connect(id.clone())), Order::Type(Field::Password), "enter in an empty field");
        s.little(Hand::Password(Secret("correct horse".into())));
        assert!(!format!("{s:?}").contains("correct horse"), "it is never printed");
        assert_eq!(s.restart_waits_for(), Some("a password is half typed"));
        let Order::Join { calls, .. } = act(&mut s, "upstairs", "connect") else { panic!() };
        assert_eq!(methods(&calls), ["AddAndActivateConnection"]);
        assert_eq!(row(&s, "upstairs").password, None);
        s.controls.joined(&id, false);
        assert_eq!(row(&s, "upstairs").line, "did not connect");
        s.advance(ms(5010));
        assert_eq!(view(&s).quiet, Some("no adapter"));
    }

    #[test]
    fn a_menu_that_takes_the_keyboard_drops_the_password() {
        let mut s = state();
        let _ = s.controls.set_net(net(), ms(5000));
        let _ = s.open_little(Tile::Internet);
        press(&mut s, "upstairs");
        let _ = act(&mut s, "upstairs", "connect");
        s.little(Hand::Password(Secret("correct".into())));
        let output = s.sides[&Side::Right].output.clone();
        s.open_quit(&output);
        assert_eq!(row(&s, "upstairs").password, None);
        assert!(s.view_model().sides.values().all(|v| !v.typing));
        assert_eq!(s.controls.set_net(Net::default(), ms(5000)), Order::Nothing);
        assert_eq!(view(&s).quiet, Some("no adapter"), "the list goes on");
    }

    #[test]
    fn a_wrong_password_is_told_after_the_call_went_well() {
        let mut s = state();
        let link = |link| {
            let mut net = net();
            net.networks.iter_mut().filter(|n| n.name == "cafe").for_each(|n| n.link = link);
            net
        };
        let _ = s.controls.set_net(net(), ms(5000));
        let _ = s.open_little(Tile::Internet);
        for (end, line) in [(Link::Idle, "did not connect"), (Link::Connected, "connected")] {
            s.little(Hand::Fold("wifi:cafe".into()));
            s.little(Hand::Connect("wifi:cafe".into()));
            s.controls.joined("wifi:cafe", true);
            let _ = s.controls.set_net(link(Link::Connecting), ms(5000));
            assert_eq!(row(&s, "cafe").line, "connecting");
            let _ = s.controls.set_net(link(end), ms(5000));
            assert_eq!(row(&s, "cafe").line, line);
        }
    }

    #[test]
    fn audio_picks_and_the_one_in_use_stays() {
        let mut s = state();
        let channel = |node, label: &str| Channel { node, label: label.into(), volume: 0.5, muted: false };
        let mut audio = Audio::of(channel(Node::Output("a".into()), "headphones"), channel(Node::Input("m".into()), "webcam"));
        audio.outputs.push(channel(Node::Output("b".into()), "speakers"));
        s.controls.set_audio(Some(audio), ms(5000));
        assert_eq!(s.open_little(Tile::Audio), Order::Nothing);
        let v = view(&s);
        assert_eq!(v.groups.iter().map(|(t, rows)| (t.unwrap(), rows.len())).collect::<Vec<_>>(), [("output", 2), ("input", 1)]);
        assert_eq!(v.scan, None);
        assert!(row(&s, "headphones").on && !row(&s, "speakers").on);
        assert_eq!(press(&mut s, "headphones"), Order::Nothing);
        assert_eq!(press(&mut s, "speakers"), Order::Choose(Node::Output("b".into())));
    }
}

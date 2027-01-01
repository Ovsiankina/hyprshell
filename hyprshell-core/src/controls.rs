//! The control menu: what its sliders and buttons show, and what a hand on
//! one of them asks for. Plain data. The values come from the backends of
//! [`crate::control`], [`crate::net`] and [`crate::bluetooth`]; what has to
//! be done to the machine goes back to the shell as an [`Order`].


use crate::bluetooth::Bluetooth;
use crate::config::{Does, Flash, Mode, PresetEdit, Screens};
use crate::osd::{Value, What};
use crate::control::audio::LOUDEST;
use crate::control::power::PERFORMANCE;
use crate::control::{Audio, Drain, Light, Night, Node, Power, Write, night::KELVIN};
use crate::ctl::Command;
use crate::game_mode::Turn;
use crate::little::Little;
use crate::net::Net;
use crate::side::Side;
use crate::state::State;
use crate::sysbus::Call;
use crate::vitals::sysfs::Battery;
use std::collections::BTreeSet;
use std::time::Duration;

/// What a backend said about something that may not be there.
#[derive(Clone, PartialEq, Debug, Default)]
pub enum Known<T> {
    /// It has not been asked yet, or has not answered.
    #[default]
    Waiting,
    Missing,
    Here(T),
}

impl<T> Known<T> {
    pub fn here(&self) -> Option<&T> {
        match self {
            Known::Here(value) => Some(value),
            _ => None,
        }
    }

    pub(crate) fn here_mut(&mut self) -> Option<&mut T> {
        match self {
            Known::Here(value) => Some(value),
            _ => None,
        }
    }
}

impl<T> From<Option<T>> for Known<T> {
    fn from(value: Option<T>) -> Self {
        value.map_or(Known::Missing, Known::Here)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slider {
    Light,
    Volume,
    Gamma,
    /// In the little menu of night light.
    Warmth,
    /// Of the shade, in the little menu of anti-flash.
    Strength,
}

impl Slider {
    /// The three on the panel itself. The last two are about the screen.
    pub const ALL: [Slider; 3] = [Slider::Volume, Slider::Light, Slider::Gamma];

    pub const fn name(self) -> &'static str {
        match self {
            Slider::Light => "light",
            Slider::Volume => "volume",
            Slider::Gamma => "gamma",
            Slider::Warmth => "warmth",
            Slider::Strength => "strength",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tile {
    Internet,
    Bluetooth,
    Audio,
    NightLight,
    NightMode,
    Awake,
    Quiet,
    Mic,
    Bar,
    Keyboard,
    Colors,
    /// No button: it names the list of presets in the color menu.
    Presets,
    Wallpaper,
    PowerProfile,
    GameMode,
    Flashbang,
    /// The star on the window that gets the focus, see [`crate::star`].
    AdhdFocus,
}

impl Tile {
    pub const ROWS: [&[Tile]; 7] = [
        &[Tile::Internet, Tile::Bluetooth],
        &[Tile::Audio, Tile::NightLight],
        &[Tile::PowerProfile, Tile::NightMode],
        &[Tile::GameMode, Tile::Flashbang],
        &[Tile::AdhdFocus, Tile::Quiet],
        &[Tile::Awake, Tile::Mic, Tile::Bar],
        &[Tile::Keyboard, Tile::Colors, Tile::Wallpaper],
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Tile::Internet => "internet",
            Tile::Bluetooth => "bluetooth",
            Tile::Audio => "audio",
            Tile::NightLight => "night light",
            Tile::NightMode => "night mode",
            Tile::Awake => "awake",
            Tile::Quiet => "quiet",
            Tile::Mic => "mic",
            Tile::Colors => "colors",
            Tile::Presets => "presets",
            Tile::Bar => "bar",
            Tile::Keyboard => "keyboard",
            Tile::Wallpaper => "wallpaper",
            Tile::PowerProfile => "power",
            Tile::GameMode => "game mode",
            Tile::Flashbang => "anti-flash",
            Tile::AdhdFocus => "adhd focus",
        }
    }

    /// The program with everything its little menu leaves out.
    pub fn details(self) -> Option<&'static [&'static str]> {
        match self {
            Tile::Internet => Some(&["kcmshell6", "kcm_networkmanagement"]),
            Tile::Bluetooth => Some(&["kcmshell6", "kcm_bluetooth"]),
            Tile::Audio => Some(&["pavucontrol-qt"]),
            _ => None,
        }
    }

    /// It has an arrow that opens its little menu.
    pub const fn has_menu(self) -> bool {
        matches!(
            self,
            Tile::Internet | Tile::Bluetooth | Tile::Audio | Tile::NightLight | Tile::PowerProfile | Tile::GameMode | Tile::Flashbang
        )
    }
}

/// What the shell has to do after a hand was on the menu.
#[derive(PartialEq, Debug)]
pub enum Order {
    Nothing,
    /// For the [`crate::control::Writer`].
    Write(Write),
    Mute(Node, bool),
    /// For a [`crate::sysbus::SystemBus`].
    Bus(Vec<Call>),
    /// The same, to connect a row of a little menu. How it went goes to
    /// [`Controls::joined`].
    Join { id: String, calls: Vec<Call> },
    /// Look for networks or devices for as long as `ViewModel::scanning`. All
    /// on one connection: BlueZ lets nobody else end it.
    Scan { start: Vec<Call>, stop: Vec<Call> },
    /// Make this the output or the input in use.
    Choose(Node),
    /// Put the keyboard in a field that is there now.
    Type(Field),
    /// Write the agenda and the notes, see [`crate::agenda::Agenda::save`].
    Keep,
    /// To the clipboard.
    Copy(String),
    /// hyprsunset does not run: start it.
    StartNight,
    HoldAwake,
    LetSleep,
    /// See [`Power::turned`].
    Profile(Turn),
    /// Do what [`State::follow_game_mode`] says.
    GameMode,
    /// Make Hyprland follow [`crate::game_mode::GameMode::effects_off`].
    Effects,
    /// As if `hyprshellctl` had said it.
    Do(Command),
    /// Start a program and let go of it.
    Start(Vec<String>),
    /// Write what changed in the config, see [`crate::config::write_look`],
    /// and let game mode follow it.
    Save,
    /// The same, after this was done to a preset in the file.
    Preset(PresetEdit),
    /// Open the little menu of this button.
    Menu(Tile),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field {
    /// Of a network, in its little menu.
    Password,
    /// A new task, on the agenda.
    Task,
    /// Of a color, in the color menu.
    Hex,
    /// The name of a preset, in its little menu.
    Preset,
}

/// The right end of a slider's row.
#[derive(Clone, PartialEq, Debug)]
pub enum Line {
    /// Not known yet.
    Loading,
    /// There is nothing to move, and why.
    Words(&'static str),
    /// How far the bar reaches, 0 to 1 or past it for a volume, in how many
    /// steps the way to 1 is, the value, and whether what it sets is muted.
    At { at: f32, steps: u32, text: String, muted: bool },
}

#[derive(Clone, PartialEq, Debug)]
pub struct TileView {
    pub tile: Tile,
    /// Filled with the accent.
    pub on: bool,
    /// The second line, for a button that has one.
    pub line: Option<String>,
}

/// An older reading may still be on its way this long after the hand moved.
const SETTLE: Duration = Duration::from_millis(1000);
/// The warmth night light gets when hyprsunset has none in the slider's range.
const WARMTH: u32 = 3400;
const KELVIN_STEP: u32 = 50;
/// One step of a slider, as a part of the whole.
const STEP: f32 = 0.05;

/// How warm night light is, or will be.
fn warmth(night: &Night) -> u32 {
    if KELVIN.contains(&night.kelvin) { night.kelvin } else { WARMTH }
}

/// Colors that were no preset when one was put on. Kept while the color menu is open.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Unsaved {
    pub own: crate::config::Own,
    pub from_picture: bool,
    /// What the user had before the picture's.
    pub inks: Option<crate::wall::Own>,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Controls {
    /// The outputs that can be dimmed; `None` before the search has ended.
    pub lights: Option<Vec<Light>>,
    pub audio: Known<Audio>,
    pub night: Known<Night>,
    pub net: Option<Net>,
    /// What came while a password was typed: a row that moves would take the
    /// keyboard from its field.
    pub(crate) net_later: Option<Net>,
    pub bluetooth: Option<Bluetooth>,
    pub awake: bool,
    pub power: Known<Power>,
    pub drain: Drain,
    pub battery: Option<Battery>,
    /// The slider the hand was last on: the arrow keys move it.
    pub focus: Option<Slider>,
    pub(crate) touched: Option<(Slider, Duration)>,
    /// The little menu, while it is open or still leaving.
    pub menu: Option<Little>,
    pub(crate) unsaved: Option<Unsaved>,
    /// The rows of it the shell is connecting.
    pub(crate) busy: BTreeSet<String>,
    /// The last one asked for, until it is known how that went.
    pub(crate) asked: Option<String>,
    /// The row that did not connect.
    pub(crate) failed: Option<String>,
}

impl Controls {
    /// The hand is on this slider, or just was: what it shows is newer than
    /// what a backend says now.
    pub(crate) fn held(&self, slider: Slider, now: Duration) -> bool {
        self.touched.is_some_and(|(s, at)| s == slider && now < at + SETTLE)
    }

    pub fn set_lights(&mut self, lights: Vec<Light>, now: Duration) {
        if self.lights.is_none() || !self.held(Slider::Light, now) {
            self.lights = Some(lights);
        }
    }

    /// One output read again.
    pub fn set_light(&mut self, light: Light, now: Duration) {
        if !self.held(Slider::Light, now)
            && let Some(old) = self.lights.iter_mut().flatten().find(|l| l.output == light.output)
        {
            *old = light;
        }
    }

    pub fn set_night(&mut self, night: Option<Night>, now: Duration) {
        if !self.held(Slider::Gamma, now) && !self.held(Slider::Warmth, now) {
            self.night = night.into();
        }
    }

    pub fn set_audio(&mut self, audio: Option<Audio>, now: Duration) {
        let kept = self.audio.here().and_then(Audio::output).filter(|_| self.held(Slider::Volume, now)).cloned();
        self.audio = audio.into();
        if let (Some(kept), Known::Here(audio)) = (kept, &mut self.audio)
            && let Some(output) = audio.output_mut().filter(|o| o.node == kept.node)
        {
            output.volume = kept.volume;
        }
    }

    fn light(&self, output: &str) -> Option<&Light> {
        self.lights.iter().flatten().find(|l| l.output == output)
    }

    /// The same, when the light is that of this very output: see
    /// [`State::slider_line`].
    pub(crate) fn line(&self, slider: Slider, output: &str) -> Line {
        let percent = |v: f32| format!("{:.0}%", v * 100.0);
        let twenty = (1.0 / STEP).round() as u32;
        match slider {
            Slider::Light => match (&self.lights, self.light(output)) {
                (None, _) => Line::Loading,
                (_, None) => Line::Words("this monitor takes no commands"),
                (_, Some(light)) => Line::At { at: light.value(), steps: twenty, text: percent(light.value()), muted: false },
            },
            Slider::Volume => match (&self.audio, self.audio.here().and_then(Audio::output)) {
                (Known::Waiting, _) => Line::Loading,
                (_, None) => Line::Words("no output"),
                (_, Some(output)) => Line::At { at: output.volume, steps: twenty, text: percent(output.volume), muted: output.muted },
            },
            Slider::Gamma => match &self.night {
                Known::Waiting => Line::Loading,
                Known::Missing => Line::Words("hyprsunset does not run"),
                Known::Here(night) => {
                    let (low, high) = night.gamma_range().into_inner();
                    let at = ((night.gamma - low) / (high - low)).clamp(0.0, 1.0);
                    Line::At { at, steps: ((high - low) / STEP).round() as u32, text: format!("{:.2}", night.gamma), muted: false }
                }
            },
            Slider::Warmth => match &self.night {
                Known::Waiting => Line::Loading,
                Known::Missing => Line::Words("hyprsunset does not run"),
                Known::Here(night) => {
                    let kelvin = warmth(night);
                    let (low, high) = KELVIN.into_inner();
                    let at = (kelvin - low) as f32 / (high - low) as f32;
                    Line::At { at, steps: (high - low) / KELVIN_STEP, text: format!("{kelvin} K"), muted: false }
                }
            },
            // Not the machine's: see `strength`.
            Slider::Strength => Line::Loading,
        }
    }

    /// Move a slider to a place on its line, on the menu of this output. It
    /// stops on its steps. `None` when that changes nothing. `screens` are
    /// those whose light it moves.
    pub(crate) fn slide(&mut self, slider: Slider, to: f32, output: &str, screens: Screens, now: Duration) -> Option<Write> {
        let Line::At { at: was, steps, .. } = self.line(slider, output) else { return None };
        self.focus = Some(slider);
        self.touched = Some((slider, now));
        let most = if slider == Slider::Volume { LOUDEST } else { 1.0 };
        let to = (to.clamp(0.0, most) * steps as f32).round() / steps as f32;
        // The other screens can be elsewhere when this one is there.
        if slider != Slider::Light && (to - was).abs() < 1e-4 {
            return None;
        }
        match slider {
            Slider::Light => {
                let mut moved = Vec::new();
                for light in self.lights.iter_mut().flatten().filter(|l| screens == Screens::All || l.output == output) {
                    let raw = light.raw(to);
                    if std::mem::replace(&mut light.now, raw) != raw {
                        moved.push((light.via.clone(), raw));
                    }
                }
                (!moved.is_empty()).then_some(Write::Light(moved))
            }
            Slider::Volume => {
                let Known::Here(audio) = &mut self.audio else { return None };
                let output = audio.output_mut()?;
                output.volume = to;
                Some(Write::Volume(output.node.clone(), to))
            }
            Slider::Gamma => {
                let Known::Here(night) = &mut self.night else { return None };
                let (low, high) = night.gamma_range().into_inner();
                night.gamma = low + to * (high - low);
                Some(Write::Gamma(night.gamma))
            }
            Slider::Warmth => {
                let Known::Here(night) = &mut self.night else { return None };
                let (low, high) = KELVIN.into_inner();
                night.kelvin = low + (to * (high - low) as f32).round() as u32;
                night.on = true;
                Some(Write::Warmth(night.kelvin))
            }
            Slider::Strength => None,
        }
    }
}

/// The slider of anti-flash's little menu.
pub(crate) fn strength(flash: &Flash) -> Line {
    Line::At { at: flash.strength, steps: 20, text: format!("{:.0}%", flash.strength * 100.0), muted: false }
}

impl State {
    /// The monitor the control menu is on, while it takes input.
    fn control_output(&self) -> Option<String> {
        self.sides.get(&Side::Right).filter(|p| p.open && !p.color_shown()).map(|p| p.output.clone())
    }

    /// The output whose light stands for this one's: another one that moves
    /// with it, when it takes no commands itself.
    pub(crate) fn lit_by<'a>(&'a self, output: &'a str) -> &'a str {
        let lights = || self.controls.lights.iter().flatten().map(|l| l.output.as_str());
        match self.config.light.screens {
            Screens::All if !lights().any(|l| l == output) => lights().next().unwrap_or(output),
            _ => output,
        }
    }

    /// What the row of a slider shows, on the menu of this output.
    pub fn slider_line(&self, slider: Slider, output: &str) -> Line {
        self.controls.line(slider, self.lit_by(output))
    }

    /// The hand moved a slider to this place on its line.
    pub fn slide(&mut self, slider: Slider, to: f32) -> Order {
        let Some(output) = self.control_output() else { return Order::Nothing };
        if slider == Slider::Strength {
            let to = (to.clamp(0.0, 1.0) * 20.0).round() / 20.0;
            self.controls.focus = Some(slider);
            // Whoever moves it wants to see it.
            let new = Flash { on: true, strength: to, ..self.config.flash };
            return match std::mem::replace(&mut self.config.flash, new) == new {
                true => Order::Nothing,
                false => Order::Save,
            };
        }
        let output = self.lit_by(&output).to_string();
        self.controls.slide(slider, to, &output, self.config.light.screens, self.now).map_or(Order::Nothing, Order::Write)
    }

    /// One step up or down, from the wheel or an arrow key.
    pub fn step_slider(&mut self, slider: Slider, by: f32) -> Order {
        let Some(output) = self.control_output() else { return Order::Nothing };
        let line = if slider == Slider::Strength { strength(&self.config.flash) } else { self.slider_line(slider, &output) };
        match line {
            Line::At { at, steps, .. } => self.slide(slider, at + by / steps as f32),
            _ => Order::Nothing,
        }
    }

    /// A click on a button.
    pub fn press_tile(&mut self, tile: Tile) -> Order {
        let c = &mut self.controls;
        let mute = |channel: Option<&crate::control::Channel>| channel.map(|c| Order::Mute(c.node.clone(), !c.muted));
        match tile {
            // Without an adapter there is nothing to turn off: show the rest.
            Tile::Internet => c.net.as_ref().map_or(Order::Nothing, |net| match net.toggle() {
                Some(action) => Order::Bus(net.calls(&action)),
                None => Order::Menu(tile),
            }),
            Tile::Bluetooth => c.bluetooth.as_ref().map_or(Order::Nothing, |bt| match bt.toggle() {
                Some(action) => Order::Bus(bt.calls(&action)),
                None => Order::Menu(tile),
            }),
            Tile::Audio => mute(c.audio.here().and_then(Audio::output)).unwrap_or(Order::Menu(tile)),
            Tile::Mic => mute(c.audio.here().and_then(Audio::input)).unwrap_or(Order::Nothing),
            Tile::NightLight => match &mut c.night {
                Known::Waiting => Order::Nothing,
                Known::Missing => Order::StartNight,
                Known::Here(night) => {
                    c.touched = Some((Slider::Gamma, self.now));
                    night.on = !night.on;
                    night.kelvin = warmth(night);
                    Order::Write(if night.on { Write::Warmth(night.kelvin) } else { Write::NightOff })
                }
            },
            Tile::Awake if c.awake => {
                c.awake = false;
                Order::LetSleep
            }
            Tile::Awake => Order::HoldAwake,
            Tile::PowerProfile => match c.power.here() {
                None => Order::Nothing,
                Some(_) => {
                    self.game_mode.let_go(Does::Performance);
                    Order::Profile(Turn::Next)
                }
            },
            Tile::GameMode => {
                self.game_mode.on = !self.game_mode.on;
                self.say_here(What::GameMode, Value::On(self.game_mode.on));
                Order::GameMode
            }
            Tile::Flashbang => {
                self.config.flash.on = !self.config.flash.on;
                Order::Save
            }
            Tile::AdhdFocus => {
                self.config.motion.adhd_focus = !self.config.motion.adhd_focus;
                Order::Save
            }
            Tile::Bar => {
                self.config.bar.autohide = !self.bar_hides();
                self.game_mode.let_go(Does::Bar);
                Order::Save
            }
            Tile::Quiet => {
                self.game_mode.let_go(Does::Quiet);
                self.notes.set_quiet(!self.notes.quiet());
                Order::Nothing
            }
            Tile::NightMode => {
                self.config.colors.mode = match self.config.colors.mode {
                    Mode::Day => Mode::Night,
                    Mode::Night => Mode::Day,
                };
                Order::Save
            }
            Tile::Presets => Order::Nothing,
            Tile::Keyboard => Order::Do(Command::Keyboard),
            Tile::Wallpaper => Order::Do(Command::Wallpaper),
            Tile::Colors => {
                if !self.color_open() {
                    self.swap_colors();
                }
                Order::Nothing
            }
        }
    }

    /// What this machine cannot do has no button.
    pub(crate) fn has_tile(&self, tile: Tile) -> bool {
        tile != Tile::PowerProfile || self.controls.power.here().is_some()
    }

    /// What a button shows.
    pub fn tile(&self, tile: Tile) -> TileView {
        let c = &self.controls;
        // Every button that can have a second line keeps the room for it.
        let button = |b: Option<crate::sysbus::Button>| b.map_or((false, Some(String::new())), |b| (b.on, Some(b.line)));
        let (on, line) = match tile {
            Tile::Internet => button(c.net.as_ref().map(Net::button)),
            Tile::Bluetooth => button(c.bluetooth.as_ref().map(Bluetooth::button)),
            Tile::Audio => match (&c.audio, c.audio.here().and_then(Audio::output)) {
                (Known::Waiting, _) => (false, Some(String::new())),
                (_, None) => (false, Some("no output".into())),
                (_, Some(output)) if output.muted => (false, Some("muted".into())),
                (_, Some(output)) => (true, Some(output.label.clone())),
            },
            Tile::Mic => match (&c.audio, c.audio.here().and_then(Audio::input)) {
                (Known::Waiting, _) => (false, None),
                (_, None) => (false, Some("none".into())),
                (_, Some(input)) => (!input.muted, None),
            },
            Tile::NightLight => match &c.night {
                Known::Waiting => (false, Some(String::new())),
                Known::Here(night) if night.on => (true, Some(format!("{} K", night.kelvin))),
                _ => (false, Some("off".into())),
            },
            Tile::NightMode => (self.config.colors.mode == Mode::Night, None),
            Tile::Awake => (c.awake, None),
            Tile::PowerProfile => match &c.power {
                Known::Here(power) => (power.profile == PERFORMANCE, Some(Power::word(&power.profile))),
                _ => (false, Some(String::new())),
            },
            Tile::GameMode => (self.game_mode.on, None),
            Tile::Flashbang => (self.config.flash.on, None),
            Tile::AdhdFocus => (self.config.motion.adhd_focus, None),
            Tile::Bar => (false, Some(if self.bar_hides() { "hides" } else { "stays" }.into())),
            Tile::Keyboard => (false, None),
            Tile::Quiet => (self.notes.quiet(), None),
            Tile::Colors | Tile::Presets => (false, None),
            Tile::Wallpaper => (false, Some(self.config.wallpaper.show.name())),
        };
        TileView { tile, on, line }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::ClockTime;
    use crate::config::{Config, Screens};
    use crate::control::light::Via;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn light(now: u32) -> Light {
        Light { output: "DP-2".into(), via: Via::Ddc { bus: 9 }, now, max: 100 }
    }

    const NIGHT: Night = Night { gamma: 1.0, max_gamma: 1.0, kelvin: 6000, on: false };

    /// The control menu open on DP-2.
    fn state() -> State {
        let date = chrono::NaiveDate::from_ymd_opt(2026, 12, 28).unwrap();
        let mut s = State::new(Config::with_bar(), ClockTime::hms(10, 9, 30), date);
        s.monitor_added("DP-2", (2560, 1440));
        s.open_side(Side::Right, "DP-2");
        s
    }

    fn at(s: &State, slider: Slider) -> String {
        match s.controls.line(slider, "DP-2") {
            Line::At { text, .. } => text,
            Line::Words(w) => w.into(),
            Line::Loading => "loading".into(),
        }
    }

    fn line(s: &State, tile: Tile) -> (bool, Option<String>) {
        let t = s.tile(tile);
        (t.on, t.line)
    }

    #[test]
    fn a_slider_that_has_nothing_to_move_says_so() {
        let mut s = state();
        for slider in Slider::ALL {
            assert_eq!(at(&s, slider), "loading");
            assert_eq!(s.slide(slider, 0.5), Order::Nothing);
        }
        s.config.light.screens = Screens::One;
        s.controls.set_lights(vec![Light { output: "DP-3".into(), ..light(50) }], ms(0));
        s.controls.set_audio(None, ms(0));
        s.controls.set_night(None, ms(0));
        assert_eq!(at(&s, Slider::Light), "this monitor takes no commands");
        assert_eq!(at(&s, Slider::Volume), "no output");
        assert_eq!(at(&s, Slider::Gamma), "hyprsunset does not run");
        for slider in Slider::ALL {
            assert_eq!(s.slide(slider, 0.5), Order::Nothing);
            assert_eq!(s.step_slider(slider, 1.0), Order::Nothing);
        }
    }

    #[test]
    fn a_drag_writes_once_per_step() {
        let mut s = state();
        s.controls.set_lights(vec![light(59)], ms(0));
        assert_eq!(at(&s, Slider::Light), "59%", "what was read is shown as it is");
        let raw = |order| match order {
            Order::Write(Write::Light(to)) => Some(to[0].1),
            Order::Nothing => None,
            other => panic!("{other:?}"),
        };
        let drag: Vec<_> = [0.61, 0.62, 0.63, 0.66, 0.9999, 1.4].map(|to| raw(s.slide(Slider::Light, to))).into();
        assert_eq!(drag, [Some(60), None, Some(65), None, Some(100), None]);
        // Never black.
        assert_eq!(raw(s.slide(Slider::Light, 0.0)), Some(1));
        assert_eq!(at(&s, Slider::Light), "1%");
    }

    #[test]
    fn the_light_of_the_menu_is_that_of_every_screen() {
        let mut s = state();
        let far = Light { output: "DP-4".into(), via: Via::Ddc { bus: 3 }, ..light(30) };
        s.controls.set_lights(vec![far.clone()], ms(0));
        assert_eq!(s.slider_line(Slider::Light, "DP-2"), Line::At { at: 0.3, steps: 20, text: "30%".into(), muted: false }, "its own takes no commands");
        s.controls.set_lights(vec![far, light(50)], ms(9000));
        let both = |raw| Order::Write(Write::Light(vec![(Via::Ddc { bus: 3 }, raw), (Via::Ddc { bus: 9 }, raw)]));
        assert_eq!(s.slide(Slider::Light, 0.8), both(80));
        assert_eq!(s.slide(Slider::Light, 0.8), Order::Nothing);
    }

    #[test]
    fn an_old_reading_does_not_move_a_slider_under_the_hand() {
        let mut s = state();
        s.controls.set_lights(vec![light(50)], ms(0));
        s.now = ms(5000);
        s.slide(Slider::Light, 0.8);
        s.controls.set_light(light(50), ms(5300));
        assert_eq!(at(&s, Slider::Light), "80%");
        s.controls.set_light(light(40), ms(6000));
        assert_eq!(at(&s, Slider::Light), "40%");
    }

    fn channel(node: Node, volume: f32, muted: bool) -> crate::control::Channel {
        crate::control::Channel { node, label: "Headphones".into(), volume, muted }
    }

    fn sound(volume: f32, muted: bool) -> Option<Audio> {
        let out = channel(Node::Output("a".into()), volume, muted);
        Some(Audio::of(out, channel(Node::Input("b".into()), 1.0, false)))
    }

    #[test]
    fn the_volume_follows_the_hand_and_then_the_machine() {
        let mut s = state();
        s.controls.set_audio(sound(1.2, false), ms(0));
        assert_eq!(s.controls.line(Slider::Volume, "DP-2"), Line::At { at: 1.2, steps: 20, text: "120%".into(), muted: false });
        s.now = ms(5000);
        assert_eq!(s.slide(Slider::Volume, 0.4), Order::Write(Write::Volume(Node::Output("a".into()), 0.4)));
        // The report of the value before the last, and a mute from elsewhere.
        s.controls.set_audio(sound(0.35, true), ms(5100));
        assert_eq!((at(&s, Slider::Volume), line(&s, Tile::Audio).0), ("40%".into(), false));
        s.controls.set_audio(sound(0.35, false), ms(7000));
        assert_eq!(at(&s, Slider::Volume), "35%");
    }

    #[test]
    fn audio_and_mic_mute() {
        let mut s = state();
        s.controls.set_audio(sound(0.5, false), ms(0));
        assert_eq!(line(&s, Tile::Audio), (true, Some("Headphones".into())));
        assert_eq!(line(&s, Tile::Mic), (true, None));
        assert_eq!(s.press_tile(Tile::Audio), Order::Mute(Node::Output("a".into()), true));
        assert_eq!(s.press_tile(Tile::Mic), Order::Mute(Node::Input("b".into()), true));
        assert!(line(&s, Tile::Audio).0, "it is off when the sound server says so");
        s.controls.set_audio(sound(0.5, true), ms(0));
        assert_eq!(line(&s, Tile::Audio), (false, Some("muted".into())));
        assert_eq!(s.controls.line(Slider::Volume, "DP-2"), Line::At { at: 0.5, steps: 20, text: "50%".into(), muted: true }, "its slider says so too");
        assert_eq!(s.press_tile(Tile::Audio), Order::Mute(Node::Output("a".into()), false));
    }

    #[test]
    fn gamma_ends_where_hyprsunset_does() {
        let mut s = state();
        s.controls.set_night(Some(NIGHT), ms(0));
        assert_eq!(s.controls.line(Slider::Gamma, ""), Line::At { at: 1.0, steps: 10, text: "1.00".into(), muted: false });
        assert_eq!(s.step_slider(Slider::Gamma, 1.0), Order::Nothing, "it is at its end");
        let Order::Write(Write::Gamma(g)) = s.step_slider(Slider::Gamma, -1.0) else { panic!() };
        assert!((g - 0.95).abs() < 1e-4);
        assert_eq!(at(&s, Slider::Gamma), "0.95");

        s.now = ms(9000);
        s.controls.set_night(Some(Night { max_gamma: 1.5, ..NIGHT }), ms(9000));
        assert_eq!(s.controls.line(Slider::Gamma, ""), Line::At { at: 0.5, steps: 20, text: "1.00".into(), muted: false });
    }

    #[test]
    fn a_closed_menu_moves_nothing() {
        let mut s = state();
        s.controls.set_night(Some(NIGHT), ms(0));
        s.close_side(Side::Right);
        assert_eq!(s.slide(Slider::Gamma, 0.2), Order::Nothing);
    }

    #[test]
    fn night_light_goes_on_at_a_warmth_of_the_design() {
        let mut s = state();
        assert_eq!(s.press_tile(Tile::NightLight), Order::Nothing, "not known yet");
        s.controls.set_night(None, ms(0));
        assert_eq!(s.press_tile(Tile::NightLight), Order::StartNight);
        // 6000 K is where hyprsunset stands before anybody chose.
        s.controls.set_night(Some(NIGHT), ms(0));
        assert_eq!(line(&s, Tile::NightLight), (false, Some("off".into())));
        assert_eq!(s.press_tile(Tile::NightLight), Order::Write(Write::Warmth(3400)));
        assert_eq!(line(&s, Tile::NightLight), (true, Some("3400 K".into())));
        assert_eq!(s.press_tile(Tile::NightLight), Order::Write(Write::NightOff));
        s.now = ms(5000);
        s.controls.set_night(Some(Night { kelvin: 4000, ..NIGHT }), s.now);
        assert_eq!(s.press_tile(Tile::NightLight), Order::Write(Write::Warmth(4000)));
    }

    #[test]
    fn warmth_moves_in_steps_of_fifty_and_turns_night_light_on() {
        let mut s = state();
        s.controls.set_night(Some(NIGHT), ms(0));
        assert_eq!(at(&s, Slider::Warmth), "3400 K", "6000 K is not on the line");
        assert_eq!(s.step_slider(Slider::Warmth, 1.0), Order::Write(Write::Warmth(3450)));
        assert_eq!(line(&s, Tile::NightLight), (true, Some("3450 K".into())));
        assert_eq!(s.slide(Slider::Warmth, 1.0), Order::Write(Write::Warmth(4750)));
        s.controls.set_night(Some(NIGHT), ms(500));
        assert_eq!(at(&s, Slider::Warmth), "4750 K", "an old reading");
    }

    #[test]
    fn buttons_of_the_shell_itself_change_at_once() {
        let mut s = state();
        assert_eq!(s.press_tile(Tile::NightMode), Order::Save);
        assert_eq!((s.config.colors.mode, line(&s, Tile::NightMode).0), (Mode::Night, true));
        for (hides, says) in [(true, "hides"), (false, "stays")] {
            assert_eq!(s.press_tile(Tile::Bar), Order::Save);
            assert_eq!((s.config.bar.autohide, line(&s, Tile::Bar)), (hides, (false, Some(says.into()))));
        }
        assert!(line(&s, Tile::Flashbang).0, "on without a config");
        assert_eq!(s.press_tile(Tile::Flashbang), Order::Save);
        assert_eq!((s.config.flash.on, line(&s, Tile::Flashbang)), (false, (false, None)));
        assert_eq!(s.press_tile(Tile::Keyboard), Order::Do(Command::Keyboard));
        assert_eq!(s.press_tile(Tile::Quiet), Order::Nothing);
        assert!(s.notes.quiet() && line(&s, Tile::Quiet).0);
        assert_eq!(s.press_tile(Tile::Wallpaper), Order::Do(Command::Wallpaper));
        assert_eq!(line(&s, Tile::Wallpaper), (false, Some("slate".into())));
        s.choose(crate::wall::Show::File("/w/Night-city.png".into()), None);
        assert_eq!(line(&s, Tile::Wallpaper), (false, Some("night city".into())));
        // Awake is on once logind has said so, and off at once.
        assert_eq!(s.press_tile(Tile::Awake), Order::HoldAwake);
        assert!(!line(&s, Tile::Awake).0);
        s.controls.awake = true;
        assert_eq!(s.press_tile(Tile::Awake), Order::LetSleep);
        assert!(!line(&s, Tile::Awake).0);
    }

    #[test]
    fn power_goes_round_and_is_there_only_where_it_can_be_set() {
        use crate::control::power::tests::power;
        let mut s = state();
        for missing in [Known::Waiting, Known::Missing] {
            s.controls.power = missing;
            assert_eq!((s.has_tile(Tile::PowerProfile), s.press_tile(Tile::PowerProfile)), (false, Order::Nothing));
        }
        for (profile, on, says) in [("power-saver", false, "saver"), ("balanced", false, "balanced"), ("performance", true, "performance")] {
            s.controls.power = Known::Here(power(profile));
            assert_eq!(line(&s, Tile::PowerProfile), (on, Some(says.into())));
        }
        assert!(s.has_tile(Tile::PowerProfile));
        assert_eq!(s.press_tile(Tile::PowerProfile), Order::Profile(Turn::Next));
    }

    #[test]
    fn dragging_the_strength_turns_anti_flash_on() {
        let mut s = state();
        s.config.flash.on = false;
        assert_eq!(s.slide(Slider::Strength, 0.76), Order::Save);
        assert_eq!(s.config.flash, Flash { on: true, strength: 0.75, always: false });
        assert_eq!(s.slide(Slider::Strength, 0.74), Order::Nothing, "the same step");
        assert_eq!(s.step_slider(Slider::Strength, -1.0), Order::Save);
        assert!((s.config.flash.strength - 0.7).abs() < 1e-4);
    }

    #[test]
    fn a_button_without_its_device_is_off() {
        let mut s = state();
        assert_eq!(line(&s, Tile::Internet), (false, Some(String::new())));
        assert_eq!(s.press_tile(Tile::Internet), Order::Nothing);
        s.controls.net = Some(Net::default());
        s.controls.bluetooth = Some(Bluetooth::default());
        s.controls.set_audio(Some(Audio::default()), ms(0));
        assert_eq!(line(&s, Tile::Internet), (false, Some("offline".into())));
        assert_eq!(line(&s, Tile::Bluetooth), (false, Some("no adapter".into())));
        assert_eq!(line(&s, Tile::Audio), (false, Some("no output".into())));
        assert_eq!(line(&s, Tile::Mic), (false, Some("none".into())));
        // Nothing to turn off: what there is to see is in the little menu.
        for tile in [Tile::Internet, Tile::Bluetooth, Tile::Audio] {
            assert_eq!(s.press_tile(tile), Order::Menu(tile));
        }
        assert_eq!(s.press_tile(Tile::Mic), Order::Nothing);
    }
}

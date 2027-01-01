//! The one TOML config file: `~/.config/hyprshell/hyprshell.toml`.
//!
//! Typed, validated, hand-editable. The colors that default to the design's
//! are `Option<T>`; they are resolved in the view-model, never here.

use crate::color::Rgba;
use crate::edges::CornerAt;
use crate::programs::Apps;
use crate::snip;
use crate::lock::SHAPES;
use crate::lock::readings::Info;
use crate::side::Side;
use crate::vitals::Vital;
use crate::wall::{Change, Fit, Show};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::ops::Range;
use std::path::{Path, PathBuf};

/// Environment variable that overrides the config path (useful while the
/// repo is not yet stowed as `~/.config/hyprshell`).
pub const CONFIG_ENV: &str = "HYPRSHELL_CONFIG";
pub const CONFIG_FILE: &str = "hyprshell.toml";

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub colors: Colors,
    pub swirl: Swirl,
    pub wallpaper: Wall,
    pub motion: Motion,
    pub bar: Bar,
    pub levels: Levels,
    pub light: Light,
    pub corners: Corners,
    pub battery: crate::battery::Warn,
    pub loudness: crate::loudness::Loudness,
    pub game: Game,
    /// Names for the fans: a chip knows its headers, not what is plugged in.
    pub fans: BTreeMap<String, String>,
    pub notifications: Notifications,
    /// Who answers in the ask panel.
    pub ask: crate::ask::Settings,
    pub control: Control,
    pub timer: Timer,
    /// The bar's temperature.
    pub weather: Weather,
    pub snip: Snip,
    pub ocr: Ocr,
    pub run: Run,
    pub song: Song,
    pub lock: Lock,
    pub keyboard: Keyboard,
    pub flash: Flash,
    /// Other programs with the shell's colors.
    pub apps: Apps,
    /// What the local file says, see [`local_path`]. Part of the values
    /// above; here so that nobody is told them who should not be.
    #[serde(skip)]
    pub local: toml::Table,
}

/// The wallpaper. The shell writes all of it but the folder.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Wall {
    pub show: Show,
    /// Where the wallpaper menu and `hyprshellctl wallpaper random` look.
    pub folder: String,
    pub fit: Fit,
    /// When another picture of the folder comes by itself.
    pub change: Change,
    /// What an output of this name shows in place of `show`.
    pub on: BTreeMap<String, Show>,
}

impl Default for Wall {
    fn default() -> Self {
        Self { show: Show::Slate, folder: "~/Pictures/Wallpapers".into(), fit: Fit::default(), change: Change::default(), on: BTreeMap::new() }
    }
}

impl Wall {
    pub fn folder(&self) -> PathBuf {
        home(&self.folder)
    }

    /// Every wallpaper there is, the one of most outputs first.
    pub fn all(&self) -> impl Iterator<Item = &Show> {
        std::iter::once(&self.show).chain(self.on.values())
    }
}

/// `path` with the home folder in the place of its `~`.
pub fn home(path: &str) -> PathBuf {
    snip::folder(path, &std::env::home_dir().unwrap_or_default())
}

/// The lock screen, `hyprshell lock`.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Lock {
    /// The PAM service that checks the password: a file under /etc/pam.d.
    pub pam: String,
    /// The readings under the clock, in this order. Without a battery `bat`
    /// is `temp`.
    pub info: Vec<Info>,
    /// Whether what plays has a plate.
    pub media: bool,
    /// What can stand for a letter.
    pub shapes: Shapes,
}

impl Default for Lock {
    fn default() -> Self {
        Self { pam: "hyprlock".into(), info: Info::DEFAULT.to_vec(), media: true, shapes: Shapes::Word("all".into()) }
    }
}

/// `"all"`, or a list of names.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Shapes {
    Word(String),
    Names(Vec<String>),
}

impl Shapes {
    pub fn names(&self) -> Vec<&'static str> {
        match self {
            Shapes::Word(_) => SHAPES.to_vec(),
            Shapes::Names(own) => own.iter().filter_map(|name| SHAPES.into_iter().find(|s| s == name)).collect(),
        }
    }
}

/// The on-screen keyboard.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Keyboard {
    /// It comes up by itself when a finger gives a text field the focus.
    pub touch: bool,
}

impl Default for Keyboard {
    fn default() -> Self {
        Self { touch: true }
    }
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Run {
    /// Sites a web search leaves out.
    pub excluded_sites: Vec<String>,
}

/// What `hyprshellctl song` does.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Song {
    pub source: SongSource,
    /// How long it listens before it asks, and before it asks again.
    pub every_s: u32,
    /// When it gives up.
    pub timeout_s: u32,
    /// Prints Shazam's answer for a sound file, whose path is put after it.
    pub recognize: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SongSource {
    /// What the speakers play.
    #[default]
    Monitor,
    /// The microphone.
    Input,
}

impl Default for Song {
    fn default() -> Self {
        Self { source: SongSource::Monitor, every_s: 4, timeout_s: 16, recognize: "songrec recognize --json".into() }
    }
}

/// The control menu.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Control {
    /// Keep awake is on when Hyprland starts. What the button said last holds
    /// until Hyprland ends.
    pub awake: bool,
}

impl Default for Control {
    fn default() -> Self {
        Self { awake: true }
    }
}

/// The pomodoro of the agenda.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Timer {
    pub rhythm: Rhythm,
    /// At the end of each round.
    pub sound: bool,
}

/// Minutes of focus and of break. After the last round the break is longer.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Rhythm {
    #[default]
    #[serde(rename = "25 / 5")]
    Usual,
    #[serde(rename = "50 / 10")]
    Long,
    #[serde(rename = "15 / 3")]
    Short,
}

impl Rhythm {
    pub const fn name(self) -> &'static str {
        match self {
            Rhythm::Usual => "25 / 5",
            Rhythm::Long => "50 / 10",
            Rhythm::Short => "15 / 3",
        }
    }

    /// Focus, break, and the long break.
    pub const fn minutes(self) -> [u32; 3] {
        match self {
            Rhythm::Usual => [25, 5, 15],
            Rhythm::Long => [50, 10, 30],
            Rhythm::Short => [15, 3, 10],
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Rhythm::Usual => Rhythm::Long,
            Rhythm::Long => Rhythm::Short,
            Rhythm::Short => Rhythm::Usual,
        }
    }
}

/// The system overlay.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Game {
    /// Which tools have a tab, in this order.
    pub tools: Vec<crate::game::Tool>,
    /// The Lua file whose lines with `-- [hyprshell]` are the card `keys`.
    pub binds: String,
    pub mode: GameMode,
}

impl Default for Game {
    fn default() -> Self {
        Self { tools: crate::game::Tool::ALL.to_vec(), binds: "~/.config/hypr/hyprland/keybinds.lua".into(), mode: GameMode::default() }
    }
}

/// The game mode of the control menu, see [`crate::game_mode`].
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GameMode {
    pub starts: Starts,
    /// What belongs to it.
    pub does: Vec<Does>,
}

impl Default for GameMode {
    fn default() -> Self {
        Self { starts: Starts::WithAGame, does: vec![Does::Paint, Does::Effects, Does::Quiet, Does::Performance] }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Starts {
    /// GameMode's daemon says when one runs.
    #[default]
    #[serde(rename = "with a game")]
    WithAGame,
    #[serde(rename = "by hand")]
    ByHand,
}

impl Starts {
    pub const fn name(self) -> &'static str {
        match self {
            Starts::WithAGame => "with a game",
            Starts::ByHand => "by hand",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Does {
    /// The paint stands still.
    Paint,
    /// Hyprland's animations, blur, shadows, gaps and rounding are off.
    Effects,
    Quiet,
    /// The performance profile.
    Performance,
    /// The bar hides.
    Bar,
}

impl Does {
    pub const ALL: [Does; 5] = [Does::Paint, Does::Effects, Does::Quiet, Does::Performance, Does::Bar];

    /// As in the file.
    const fn key(self) -> &'static str {
        match self {
            Does::Paint => "paint",
            Does::Effects => "effects",
            Does::Quiet => "quiet",
            Does::Performance => "performance",
            Does::Bar => "bar",
        }
    }
}

/// The shade over bright windows.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Flash {
    pub on: bool,
    /// 0 to 1.
    pub strength: f32,
    /// By day too, not only in night mode.
    pub always: bool,
}

impl Default for Flash {
    fn default() -> Self {
        Self { on: true, strength: 0.6, always: false }
    }
}

/// How long things take to arrive and leave. The design's values are the
/// defaults; larger is slower, 0 turns that kind of motion off.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Motion {
    /// Per control.
    pub controls_ms: u32,
    /// The longest decoration: swirl, frame, title.
    pub decor_ms: u32,
    /// A star flashes in the middle of the window that gets the focus.
    pub adhd_focus: bool,
}

impl Default for Motion {
    fn default() -> Self {
        Self { controls_ms: 90, decor_ms: 950, adhd_focus: true }
    }
}

impl Motion {
    pub fn pace(self) -> crate::motion::Pace {
        crate::motion::Pace { controls: self.controls_ms as f32 / 90.0, decor: self.decor_ms as f32 / 950.0 }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Bar {
    /// Which heartbeats have a cell, in this order. Without a battery `bat`
    /// shows `temp` instead.
    pub vitals: Vec<Vital>,
    /// `false` leaves plain sheet between the cells.
    pub swirl: bool,
    /// How many numbered dots the workspaces cell has.
    pub workspaces: u32,
    /// How often pending updates are counted, from ten seconds after the start.
    pub updates_minutes: u32,
    /// The bar is only there while the pointer is at the bottom edge or a
    /// menu is open, and then lies over the windows.
    pub autohide: bool,
    /// The programs with a place in the bar, by their name. The others are
    /// behind the arrow. The pin of the list writes it.
    pub tray: Vec<String>,
    /// What the wheel moves over the left half and over the right one.
    pub scroll: [Wheel; 2],
    /// How many points a volume or light key and a notch of the wheel move.
    pub step: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Wheel {
    Light,
    Volume,
}

impl Default for Bar {
    fn default() -> Self {
        Self {
            vitals: crate::vitals::DEFAULT_SHOWN.to_vec(),
            swirl: true,
            workspaces: crate::workspaces::DEFAULT_COUNT,
            updates_minutes: 60,
            autohide: true,
            tray: Vec::new(),
            scroll: [Wheel::Light, Wheel::Volume],
            step: 5,
        }
    }
}

/// The level the bar bulges to say.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Levels {
    /// How long it stays after the last change.
    pub life_ms: u32,
}

impl Default for Levels {
    fn default() -> Self {
        Self { life_ms: 1200 }
    }
}

/// The brightness of the screens.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Light {
    /// Which of them a key, the wheel and the slider move.
    pub screens: Screens,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Screens {
    /// All that take commands, to the same value.
    #[default]
    All,
    /// The one with the focus, or with the menu.
    One,
}

/// What a corner of the screen opens.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Opens {
    Ask,
    Control,
    #[serde(rename = "")]
    Nothing,
}

/// The outer corners of the desktop: the pointer held there opens a panel.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Corners {
    pub top_left: Opens,
    pub top_right: Opens,
    pub bottom_left: Opens,
    pub bottom_right: Opens,
    /// How long the pointer is held there.
    pub hold_ms: u32,
    /// The wheel in one does what it does on that half of the bar.
    pub scroll: bool,
}

impl Default for Corners {
    fn default() -> Self {
        Self { top_left: Opens::Ask, top_right: Opens::Control, bottom_left: Opens::Ask, bottom_right: Opens::Control, hold_ms: 220, scroll: true }
    }
}

#[cfg(test)]
impl Config {
    /// The defaults with a bar that is always there, for tests that look at it.
    pub(crate) fn with_bar() -> Self {
        Self { bar: Bar { autohide: false, ..Default::default() }, ..Default::default() }
    }
}

impl Corners {
    pub fn at(&self, at: CornerAt) -> Opens {
        match (at.bottom, at.side) {
            (false, Side::Left) => self.top_left,
            (false, Side::Right) => self.top_right,
            (true, Side::Left) => self.bottom_left,
            (true, Side::Right) => self.bottom_right,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Notifications {
    /// How long a card stays when its sender does not say. Urgent ones stay
    /// until someone deals with them.
    pub life_ms: u32,
    /// At most this many cards at once; the next ones wait.
    pub max: u32,
    /// How many the control menu keeps, also after a restart.
    pub keep: u32,
}

impl Default for Notifications {
    fn default() -> Self {
        Self { life_ms: crate::theme::motion::NOTIFICATION_LIFE as u32, max: 3, keep: 200 }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Snip {
    /// What gets a box of its own.
    pub boxes: Vec<Boxes>,
    /// How long each of the tag's two texts stays; 0 shows only its icon.
    pub tip_ms: u32,
    pub pictures: String,
    pub videos: String,
    /// Whether a plain `record` has the sound of the default output.
    pub sound: bool,
    /// The path of the picture is put after it, and after `other_editor`.
    pub editor: String,
    /// For `hyprshellctl snip edit`.
    pub other_editor: String,
    /// Where `snip search` uploads the picture; empty turns it off.
    pub search_host: String,
    /// The address of the uploaded picture is put after it.
    pub search_page: String,
}

/// Reading text off the screen. Languages are named as tesseract names them.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Ocr {
    /// Empty: all that are installed.
    pub languages: Vec<String>,
    /// What `ocr translate` reads.
    pub foreign: Vec<String>,
    /// A command that reads for `ocr translate` in place of tesseract. It gets
    /// the path of the picture and prints the text.
    pub reader: String,
    /// The text is put after it.
    pub translate: String,
}

impl Default for Ocr {
    fn default() -> Self {
        Self {
            languages: Vec::new(),
            foreign: vec!["deu".into()],
            reader: String::new(),
            translate: "trans -brief -no-bidi -no-ansi de:en".into(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Boxes {
    Windows,
    Panels,
    /// What is found inside the other two.
    Content,
}

impl Default for Snip {
    fn default() -> Self {
        Self {
            boxes: vec![Boxes::Windows, Boxes::Panels, Boxes::Content],
            tip_ms: snip::TIP_MS as u32,
            pictures: snip::PICTURES.into(),
            videos: snip::VIDEOS.into(),
            sound: false,
            editor: snip::EDITOR.into(),
            other_editor: "pinta".into(),
            search_host: String::new(),
            search_page: "https://lens.google.com/uploadbyurl?url=".into(),
        }
    }
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Colors {
    pub mode: Mode,
    /// The user's own colors; `None` is the design's. Resolved by
    /// `theme::Palette::of`, written by [`write_look`].
    pub swirl: Option<[Rgba; 4]>,
    pub text: Option<Rgba>,
    pub accent: Option<Rgba>,
    /// The field behind everything; the sheets on it follow.
    pub ground: Option<Ground>,
    /// `swirl` and `accent` are those of the picture on the wallpaper, and
    /// the next picture brings its own.
    pub from_picture: bool,
    /// Kept by the color menu, see [`rename_preset`] and [`delete_preset`].
    pub preset: Vec<Preset>,
    /// A command that colors other programs, see [`crate::apply`]. Empty: none.
    pub apply: String,
}

/// The four things the color menu changes, under a name. `None` is the
/// design's, which for all but the swirl is not the same by day and at night.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preset {
    pub name: String,
    #[serde(default)]
    pub swirl: Option<[Rgba; 4]>,
    #[serde(default)]
    pub text: Option<Rgba>,
    #[serde(default)]
    pub accent: Option<Rgba>,
    #[serde(default)]
    pub ground: Option<Ground>,
}

/// The user's background. One key with two spellings, so that the file cannot
/// say both.
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(untagged)]
pub enum Ground {
    /// Automatic: one color for both modes, moved in lightness until the
    /// mode's text reads on it.
    One(Rgba),
    /// Manual: each exactly as it is here. `None` is the design's.
    Each { day: Option<Rgba>, night: Option<Rgba> },
}

impl Ground {
    /// The color the user chose for this mode, before any correction.
    pub fn picked(self, mode: Mode) -> Option<Rgba> {
        match (self, mode) {
            (Self::One(c), _) => Some(c),
            (Self::Each { day, .. }, Mode::Day) => day,
            (Self::Each { night, .. }, Mode::Night) => night,
        }
    }

    /// Puts a color in: for this mode when each has its own, else for both.
    pub fn pick(ground: &mut Option<Self>, mode: Mode, color: Rgba) {
        match (ground, mode) {
            (Some(Self::Each { day, .. }), Mode::Day) => *day = Some(color),
            (Some(Self::Each { night, .. }), Mode::Night) => *night = Some(color),
            (ground, _) => *ground = Some(Self::One(color)),
        }
    }

    fn toml(self) -> toml_edit::Value {
        match self {
            Self::One(c) => c.hex().into(),
            Self::Each { day, night } => {
                let sides = [("day", day), ("night", night)];
                toml_edit::InlineTable::from_iter(sides.into_iter().filter_map(|(side, c)| Some((side, c?.hex())))).into()
            }
        }
    }
}

// By hand: the error of an untagged enum does not name the key that is wrong.
impl<'de> Deserialize<'de> for Ground {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Default, Deserialize)]
        #[serde(default, deny_unknown_fields)]
        struct Each {
            day: Option<Rgba>,
            night: Option<Rgba>,
        }
        struct Either;
        impl<'de> serde::de::Visitor<'de> for Either {
            type Value = Ground;

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a color such as \"#000000\", or { day = \"#FFFFFF\", night = \"#000000\" }")
            }

            fn visit_str<E: serde::de::Error>(self, s: &str) -> Result<Ground, E> {
                Rgba::parse_hex(s).map(Ground::One).map_err(E::custom)
            }

            fn visit_map<A: serde::de::MapAccess<'de>>(self, map: A) -> Result<Ground, A::Error> {
                let Each { day, night } = Each::deserialize(serde::de::value::MapAccessDeserializer::new(map))?;
                Ok(Ground::Each { day, night })
            }
        }
        d.deserialize_any(Either)
    }
}

/// Swirl, text, accent and ground.
pub type Own = (Option<[Rgba; 4]>, Option<Rgba>, Option<Rgba>, Option<Ground>);

impl Colors {
    pub fn own(&self) -> Own {
        (self.swirl, self.text, self.accent, self.ground)
    }

    /// Puts on the colors of a preset. A picture has no part in them.
    pub fn wear(&mut self, own: Own) {
        (self.swirl, self.text, self.accent, self.ground) = own;
        self.from_picture = false;
    }

    /// The name of the preset the colors are, [`DEFAULT`] for the design's, or
    /// [`FREE`]. A preset is all four groups; day or night is no part of it.
    pub fn preset_in_use(&self) -> &str {
        match self.own() {
            own if own == Own::default() => DEFAULT,
            own => self.preset.iter().find(|p| p.own() == own).map_or(FREE, |p| &p.name),
        }
    }

    /// Whether [`Colors::save_preset`] has something to do.
    pub fn can_save(&self) -> bool {
        self.preset_in_use() == FREE && self.preset.len() < PRESETS
    }

    /// Keeps the colors under the first free number.
    pub fn save_preset(&mut self) {
        if !self.can_save() {
            return;
        }
        let name = (1..).map(|n| format!("preset {n}")).find(|name| self.preset.iter().all(|p| p.name != *name));
        let (swirl, text, accent, ground) = self.own();
        self.preset.extend(name.map(|name| Preset { name, swirl, text, accent, ground }));
    }

    /// Whether the preset `name` can be called `to`.
    pub fn can_rename(&self, name: &str, to: &str) -> bool {
        is_preset_name(to.trim()) && self.preset.iter().all(|p| p.name == name || p.name != to.trim())
    }
}

fn is_preset_name(name: &str) -> bool {
    !name.trim().is_empty() && !name.contains(char::is_control) && ![DEFAULT, FREE].contains(&name)
}

impl Preset {
    pub fn own(&self) -> Own {
        (self.swirl, self.text, self.accent, self.ground)
    }
}

/// What the menu says when the colors are the design's, and when they are no
/// preset's.
pub const DEFAULT: &str = "default";
pub const FREE: &str = "free";

/// As many presets as there can be.
pub const PRESETS: usize = 32;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    #[default]
    Day,
    Night,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Swirl {
    pub mode: SwirlMode,
    /// Frames per second of the paint. `screen` mode uses half.
    pub fps: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SwirlMode {
    /// Each panel has its own eye; full detail.
    #[default]
    Panel,
    /// One eye in the middle of the output; the pattern is computed at half size.
    Screen,
    /// One frame, then nothing.
    Still,
}

impl SwirlMode {
    pub const ALL: [Self; 3] = [Self::Panel, Self::Screen, Self::Still];

    fn key(self) -> &'static str {
        match self {
            Self::Panel => "panel",
            Self::Screen => "screen",
            Self::Still => "still",
        }
    }

    /// For the row in the color menu.
    pub fn says(self) -> &'static str {
        match self {
            Self::Panel => "per panel",
            Self::Screen => "per screen",
            Self::Still => "still",
        }
    }
}

impl Default for Swirl {
    fn default() -> Self {
        Self { mode: SwirlMode::Panel, fps: 24 }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Weather {
    /// What the readout calls it. Never sent.
    pub place: String,
    /// Latitude and longitude. Both 0: no cell, and nobody is asked.
    pub at: [f64; 2],
    /// A server that answers `/v1/forecast` as Open-Meteo does.
    pub url: String,
}

impl Weather {
    pub fn on(&self) -> bool {
        self.at != [0.0; 2]
    }

    pub fn asks_the_same(&self, other: &Weather) -> bool {
        self.at == other.at && self.url == other.url
    }
}

impl Default for Weather {
    fn default() -> Self {
        Self { place: "home".into(), at: [0.0; 2], url: "https://api.open-meteo.com".into() }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("cannot read {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("cannot write {path}: {source}")]
    Write {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("{path}: {source}")]
    Parse {
        path: PathBuf,
        #[source]
        source: toml::de::Error,
    },
    #[error("{path}: invalid config:\n  {}", .problems.join("\n  "))]
    Invalid { path: PathBuf, problems: Vec<String> },
}

impl Config {
    /// The dot fields may move: neither a still paint nor motion without
    /// decoration was asked for.
    pub fn dots_live(&self) -> bool {
        self.swirl.mode != SwirlMode::Still && self.motion.decor_ms > 0
    }

    /// `$HYPRSHELL_CONFIG`, else `$XDG_CONFIG_HOME/hyprshell/hyprshell.toml`,
    /// else `~/.config/hyprshell/hyprshell.toml`.
    pub fn default_path() -> PathBuf {
        if let Some(p) = std::env::var_os(CONFIG_ENV) {
            return PathBuf::from(p);
        }
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .unwrap_or_else(|| PathBuf::from(".config"));
        base.join("hyprshell").join(CONFIG_FILE)
    }

    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let text = std::fs::read_to_string(path).map_err(|source| ConfigError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        let main = Self::parse(&text).map_err(|e| e.of(path))?;
        match read(&local_path(path))? {
            Some(local) => Self::over(&text, &local).map_err(|e| e.of(&local_path(path))),
            None => Ok(main),
        }
    }

    /// The config of `main` with the text of the local file over it.
    fn over(main: &str, local: &str) -> Result<Self, ParseError> {
        // By itself first: its problems have the lines of its own file.
        Self::parse(local)?;
        let local: toml::Table = toml::from_str(local).map_err(ParseError::Toml)?;
        let mut all: toml::Table = toml::from_str(main).map_err(ParseError::Toml)?;
        // A color or an output that is left out means the design's or none, so
        // these are taken whole.
        if let (true, Some(toml::Value::Table(colors))) = (local.contains_key("colors"), all.get_mut("colors")) {
            colors.retain(|key, _| key == "preset" || key == "apply");
        }
        if let (Some(_), Some(toml::Value::Table(wall))) = (local.get("wallpaper").and_then(|w| w.get("on")), all.get_mut("wallpaper")) {
            wall.remove("on");
        }
        lay_over(&mut all, &local);
        let all = Config { local, ..all.try_into().map_err(ParseError::Toml)? };
        let problems = all.validate();
        if problems.is_empty() { Ok(all) } else { Err(ParseError::Invalid(problems)) }
    }

    /// As TOML, for a reader outside this machine: `private` in the place of
    /// what the user wrote in the local file.
    pub fn shown(&self) -> String {
        /// What the shell writes there is no secret, see [`Look`].
        const CLICKS: [&str; 13] = [
            "colors", "wallpaper.show", "wallpaper.fit", "wallpaper.change", "wallpaper.on", "bar.tray", "bar.autohide", "battery.saver_below", "game.mode", "flash",
            "motion.adhd_focus", "timer.rhythm", "swirl.mode",
        ];
        fn hide(all: &mut toml::Table, local: &toml::Table, section: &str) {
            for (key, value) in local {
                let path = format!("{section}{key}");
                match (all.get_mut(key), value) {
                    _ if CLICKS.contains(&path.as_str()) => {}
                    (Some(toml::Value::Table(all)), toml::Value::Table(local)) => hide(all, local, &format!("{path}.")),
                    (Some(said), _) => *said = "private".into(),
                    (None, _) => {}
                }
            }
        }
        let mut all = toml::Table::try_from(self).unwrap_or_default();
        hide(&mut all, &self.local, "");
        toml::to_string(&all).unwrap_or_default()
    }

    /// The file once more, for a shell that runs. One that has vanished is no
    /// wish for the defaults, unless they are what runs: an editor or a new
    /// link may be about to put it back.
    pub fn again(path: &Path, running: &Config) -> Result<Self, ConfigError> {
        match Self::load(path) {
            Err(ConfigError::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound && *running == Self::default() => Ok(Self::default()),
            result => result,
        }
    }

    pub fn parse(text: &str) -> Result<Self, ParseError> {
        let config: Config = toml::from_str(text).map_err(ParseError::Toml)?;
        let problems = config.validate();
        if problems.is_empty() {
            Ok(config)
        } else {
            Err(ParseError::Invalid(problems))
        }
    }

    /// Every problem, not just the first, so one edit round fixes them all.
    pub fn validate(&self) -> Vec<String> {
        let mut p = Vec::new();
        if !(1..=240).contains(&self.swirl.fps) {
            p.push(format!("swirl.fps must be between 1 and 240, got {}", self.swirl.fps));
        }
        // A leaving panel stays mapped for about half of `decor_ms`.
        for (name, value, max) in [("controls_ms", self.motion.controls_ms, 1000), ("decor_ms", self.motion.decor_ms, 10_000)] {
            if value > max {
                p.push(format!("motion.{name} must be at most {max}, got {value}"));
            }
        }
        let folder = &self.wallpaper.folder;
        if !folder.starts_with('/') && !folder.starts_with("~/") {
            p.push(format!("wallpaper.folder must start with / or ~/, got {folder:?}"));
        }
        if let Some(e) = Some(&self.colors.apply).filter(|a| !a.is_empty()).and_then(|a| crate::apps::exec::argv(a).err()) {
            p.push(format!("colors.apply: {e}"));
        }
        let own = [("colors.".to_string(), self.colors.own())];
        let presets = &self.colors.preset;
        for (of, (swirl, text, accent, ground)) in own.into_iter().chain(presets.iter().map(|s| (format!("colors.preset {:?} ", s.name), s.own()))) {
            let swirl = swirl.into_iter().flatten().map(|c| ("swirl", c));
            let ground = match ground {
                Some(Ground::Each { day, night }) => [("ground.day", day), ("ground.night", night)],
                one => [("ground", one.and_then(|g| g.picked(Mode::Day))), ("", None)],
            };
            let single = [("text", text), ("accent", accent)].into_iter().chain(ground);
            for (name, c) in swirl.chain(single.filter_map(|(n, c)| Some((n, c?)))) {
                if c.a < 1.0 {
                    p.push(format!("{of}{name} must be opaque, got {c}"));
                }
            }
        }
        for (i, name) in presets.iter().map(|s| &s.name).enumerate() {
            if !is_preset_name(name) {
                p.push(format!("colors.preset needs a name of its own on one line, not {DEFAULT:?} or {FREE:?}, got {name:?}"));
            }
            if presets[..i].iter().any(|s| s.name == *name) {
                p.push(format!("colors.preset lists {name:?} twice"));
            }
        }
        if presets.len() > PRESETS {
            p.push(format!("colors.preset can be there {PRESETS} times, got {}", presets.len()));
        }
        let b = &self.bar;
        if let Some(twice) = b.vitals.iter().enumerate().find(|(i, v)| b.vitals[..*i].contains(v)) {
            p.push(format!("bar.vitals lists {} twice", twice.1.name()));
        }
        if b.tray.iter().any(|name| name.trim().is_empty()) {
            p.push("bar.tray must be names of programs, got an empty one".to_string());
        }
        let tools = &self.game.tools;
        if let Some((_, twice)) = tools.iter().enumerate().find(|(i, t)| tools[..*i].contains(t)) {
            p.push(format!("game.tools lists {} twice", twice.name()));
        }
        if !(1..=10).contains(&b.workspaces) {
            p.push(format!("bar.workspaces must be between 1 and 10, got {}", b.workspaces));
        }
        if b.updates_minutes == 0 {
            p.push("bar.updates_minutes must be at least 1".to_string());
        }
        if !(1..=50).contains(&b.step) {
            p.push(format!("bar.step must be between 1 and 50, got {}", b.step));
        }
        if !(200..=60_000).contains(&self.levels.life_ms) {
            p.push(format!("levels.life_ms must be between 200 and 60000, got {}", self.levels.life_ms));
        }
        // Below that a pass through the corner would open it.
        if !(50..=5000).contains(&self.corners.hold_ms) {
            p.push(format!("corners.hold_ms must be between 50 and 5000, got {}", self.corners.hold_ms));
        }
        let w = &self.battery;
        for (name, percent) in [("low", w.low), ("empty", w.empty), ("full", w.full), ("saver_below", w.saver_below)] {
            if percent > 100 {
                p.push(format!("battery.{name} must be at most 100, got {percent}"));
            }
        }
        if !(10..=600).contains(&w.wait_s) {
            p.push(format!("battery.wait_s must be between 10 and 600, got {}", w.wait_s));
        }
        let l = &self.loudness;
        for (name, limit) in [("loud", l.loud), ("long", l.long)] {
            if limit != 0 && !(60..=120).contains(&limit) {
                p.push(format!("loudness.{name} must be 0 or between 60 and 120, got {limit}"));
            }
        }
        if !(1..=600).contains(&l.minutes) {
            p.push(format!("loudness.minutes must be between 1 and 600, got {}", l.minutes));
        }
        for (output, full) in l.full.iter().filter(|(_, full)| !(40.0..=200.0).contains(*full)) {
            p.push(format!("loudness.full {output:?} must be between 40 and 200, got {full}"));
        }
        let n = &self.notifications;
        if !(500..=600_000).contains(&n.life_ms) {
            p.push(format!("notifications.life_ms must be between 500 and 600000, got {}", n.life_ms));
        }
        // Six of the tallest cards fit on 1080 lines.
        if !(1..=6).contains(&n.max) {
            p.push(format!("notifications.max must be between 1 and 6, got {}", n.max));
        }
        // Any program can add to it.
        if !(1..=1000).contains(&n.keep) {
            p.push(format!("notifications.keep must be between 1 and 1000, got {}", n.keep));
        }
        if !(0.0..=1.0).contains(&self.flash.strength) {
            p.push(format!("flash.strength must be between 0 and 1, got {}", self.flash.strength));
        }
        let does = &self.game.mode.does;
        if let Some((_, twice)) = does.iter().enumerate().find(|(i, d)| does[..*i].contains(d)) {
            p.push(format!("game.mode.does lists {} twice", twice.key()));
        }
        p.extend(self.ask.problems());
        p.extend(self.apps.problems());
        let w = &self.weather;
        if w.url.strip_prefix("https://").or(w.url.strip_prefix("http://")).is_none_or(str::is_empty) {
            p.push(format!("weather.url must be an http:// or https:// address, got {}", w.url));
        }
        if !(-90.0..=90.0).contains(&w.at[0]) || !(-180.0..=180.0).contains(&w.at[1]) {
            p.push(format!("weather.at must be a latitude between -90 and 90 and a longitude between -180 and 180, got {:?}", w.at));
        }
        let s = &self.snip;
        if s.tip_ms > 60_000 {
            p.push(format!("snip.tip_ms must be at most 60000, got {}", s.tip_ms));
        }
        for (name, path) in [("pictures", &s.pictures), ("videos", &s.videos)] {
            // The shell has no working folder worth naming.
            if !path.starts_with('/') && !path.starts_with("~/") {
                p.push(format!("snip.{name} must start with / or ~/, got {path:?}"));
            }
        }
        for (name, line) in [("snip.editor", &s.editor), ("snip.other_editor", &s.other_editor), ("ocr.translate", &self.ocr.translate)] {
            if let Err(e) = crate::apps::exec::argv(line) {
                p.push(format!("{name}: {e}"));
            }
        }
        // A picture of the screen goes there: never in the clear, except to
        // this machine.
        let here = ["127.0.0.1", "localhost"];
        let local = s.search_host.strip_prefix("http://").and_then(|h| h.split([':', '/']).next()).is_some_and(|h| here.contains(&h));
        if !(s.search_host.is_empty() || s.search_host.starts_with("https://") || local) {
            p.push(format!("snip.search_host must be an https:// address or empty, got {:?}", s.search_host));
        }
        if !s.search_page.starts_with("https://") {
            p.push(format!("snip.search_page must be an https:// address, got {:?}", s.search_page));
        }
        let o = &self.ocr;
        if let Some(l) = o.languages.iter().chain(&o.foreign).find(|l| l.is_empty() || l.contains(char::is_whitespace)) {
            p.push(format!("ocr.languages and ocr.foreign must be names such as deu, got {l:?}"));
        }
        if let Some(e) = Some(&o.reader).filter(|r| !r.is_empty()).and_then(|r| crate::apps::exec::argv(r).err()) {
            p.push(format!("ocr.reader: {e}"));
        }
        if let Some(site) = self.run.excluded_sites.iter().find(|s| s.is_empty() || s.contains(char::is_whitespace)) {
            p.push(format!("run.excluded_sites must be names such as example.org, got {site:?}"));
        }
        // A name, never a path: PAM would read whatever file it points at.
        let pam = &self.lock.pam;
        if pam.is_empty() || !pam.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)) || pam.starts_with('.') {
            p.push(format!("lock.pam must be the name of a file under /etc/pam.d, got {pam:?}"));
        }
        let lock = &self.lock;
        if let Some((_, twice)) = lock.info.iter().enumerate().find(|(i, info)| lock.info[..*i].contains(info)) {
            p.push(format!("lock.info lists {} twice", twice.name()));
        }
        match &lock.shapes {
            Shapes::Word(all) if all == "all" => {}
            Shapes::Names(own) if !own.is_empty() => {
                if let Some(name) = own.iter().find(|name| !SHAPES.contains(&name.as_str())) {
                    p.push(format!("lock.shapes has no shape {name:?}; there are {}", SHAPES.join(", ")));
                }
                if let Some((_, twice)) = own.iter().enumerate().find(|(i, name)| own[..*i].contains(name)) {
                    p.push(format!("lock.shapes lists {twice} twice"));
                }
            }
            _ => p.push("lock.shapes must be \"all\" or a list of names".to_string()),
        }
        let song = &self.song;
        if song.every_s == 0 || song.timeout_s < song.every_s || song.timeout_s > 120 {
            p.push(format!("song.every_s must be at least 1 and song.timeout_s from there to 120, got {} and {}", song.every_s, song.timeout_s));
        }
        if let Err(e) = crate::apps::exec::argv(&song.recognize) {
            p.push(format!("song.recognize: {e}"));
        }
        p
    }
}

/// The file beside the config for what is of this machine and not to be
/// shared, as `.env` is beside a program: `hyprshell.local.toml`. Same keys,
/// and it wins. The shell writes here and leaves the config alone, but for
/// the presets of the colors.
pub fn local_path(config: &Path) -> PathBuf {
    config.with_extension("local.toml")
}

/// `None` when there is none.
fn read(path: &Path) -> Result<Option<String>, ConfigError> {
    match std::fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        other => other.map(Some).map_err(|source| ConfigError::Io { path: path.to_path_buf(), source }),
    }
}

fn lay_over(all: &mut toml::Table, local: &toml::Table) {
    for (key, value) in local {
        match (all.get_mut(key), value) {
            (Some(toml::Value::Table(all)), toml::Value::Table(local)) => lay_over(all, local),
            _ => drop(all.insert(key.clone(), value.clone())),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ParseError {
    #[error(transparent)]
    Toml(toml::de::Error),
    #[error("invalid config:\n  {}", .0.join("\n  "))]
    Invalid(Vec<String>),
}

impl ParseError {
    pub(crate) fn of(self, path: &Path) -> ConfigError {
        match self {
            ParseError::Toml(source) => ConfigError::Parse { path: path.to_path_buf(), source },
            ParseError::Invalid(problems) => ConfigError::Invalid { path: path.to_path_buf(), problems },
        }
    }
}

#[cfg(test)]
fn write_colors(path: &Path, colors: &Colors) -> Result<(), ConfigError> {
    edit(path, |text| edit_colors(text, colors))
}

/// What the shell itself changes: the colors, the wallpaper, the pins of the
/// tray and what the control menu switches.
#[derive(Clone, PartialEq, Debug)]
pub struct Look {
    pub colors: Colors,
    pub wallpaper: Wall,
    pub tray: Vec<String>,
    pub bar_hides: bool,
    pub saver_below: u32,
    pub game_mode: GameMode,
    pub flash: Flash,
    pub adhd_focus: bool,
    pub rhythm: Rhythm,
    pub swirl_mode: SwirlMode,
    pub apps: Apps,
}

impl Look {
    pub fn of(config: &Config) -> Self {
        Self {
            colors: config.colors.clone(),
            wallpaper: config.wallpaper.clone(),
            tray: config.bar.tray.clone(),
            bar_hides: config.bar.autohide,
            saver_below: config.battery.saver_below,
            game_mode: config.game.mode.clone(),
            flash: config.flash,
            adhd_focus: config.motion.adhd_focus,
            rhythm: config.timer.rhythm,
            swirl_mode: config.swirl.mode,
            apps: config.apps.clone(),
        }
    }

    pub fn put(self, config: &mut Config) {
        config.colors = self.colors;
        config.wallpaper = Wall { folder: std::mem::take(&mut config.wallpaper.folder), ..self.wallpaper };
        config.bar.tray = self.tray;
        config.bar.autohide = self.bar_hides;
        config.battery.saver_below = self.saver_below;
        config.game.mode = self.game_mode;
        config.flash = self.flash;
        config.motion.adhd_focus = self.adhd_focus;
        config.timer.rhythm = self.rhythm;
        config.swirl.mode = self.swirl_mode;
        config.apps = self.apps;
    }
}

/// Makes the local file say `look`, and leaves every byte alone that need not
/// change: comments, order, spacing. A preset whose name the config does not
/// have is added there; none is ever changed or taken out here. Blocking; one
/// call waits for another.
pub fn write_look(path: &Path, look: &Look) -> Result<(), ConfigError> {
    edit(path, |text| {
        let now = Config::parse(text).map_err(|e| e.to_string())?.colors;
        edit_colors(text, &Colors { preset: look.colors.preset.clone(), ..now })
    })?;
    edit_local(path, |text, now| edit_look(text, now, look))
}

/// `now` is what holds with this text over the config.
fn edit_look(text: &str, now: &Config, look: &Look) -> Result<String, String> {
    let mut text = text.to_string();
    let bare = |colors: &Colors| Colors { preset: Vec::new(), apply: String::new(), ..colors.clone() };
    if bare(&now.colors) != bare(&look.colors) {
        let old = toml_edit::Document::parse(text.as_str()).map_err(|e| e.to_string())?;
        // The section is taken whole, so it is there even for the design's own.
        if old.get("colors").is_none() {
            text = put(&text, "colors", "mode", if look.colors.mode == Mode::Night { "night" } else { "day" }.into())?;
        }
        text = edit_colors(&text, &bare(&look.colors))?;
    }
    text = edit_wall(&text, &now.wallpaper, &look.wallpaper)?;
    edit_switches(&text, &Look::of(now), look)
}

/// What the pins of the tray, and the buttons and little menus of the control
/// and the color menu change.
fn edit_switches(text: &str, now: &Look, look: &Look) -> Result<String, String> {
    // Two digits, not the tail of an `f32`.
    let strength = (f64::from(look.flash.strength) * 100.0).round() / 100.0;
    let does = look.game_mode.does.iter().map(|d| d.key()).collect::<toml_edit::Array>();
    let follow = look.apps.follow.iter().map(|p| p.key()).collect::<toml_edit::Array>();
    // A value that is already right keeps its spelling.
    let all: [(bool, &str, &str, toml_edit::Value); 13] = [
        (now.tray != look.tray, "bar", "tray", look.tray.iter().collect()),
        (now.bar_hides != look.bar_hides, "bar", "autohide", look.bar_hides.into()),
        (now.saver_below != look.saver_below, "battery", "saver_below", i64::from(look.saver_below).into()),
        (now.game_mode.starts != look.game_mode.starts, "game.mode", "starts", look.game_mode.starts.name().into()),
        (now.game_mode.does != look.game_mode.does, "game.mode", "does", does.into()),
        (now.flash.on != look.flash.on, "flash", "on", look.flash.on.into()),
        (now.flash.strength != look.flash.strength, "flash", "strength", strength.into()),
        (now.flash.always != look.flash.always, "flash", "always", look.flash.always.into()),
        (now.adhd_focus != look.adhd_focus, "motion", "adhd_focus", look.adhd_focus.into()),
        (now.rhythm != look.rhythm, "timer", "rhythm", look.rhythm.name().into()),
        (now.swirl_mode != look.swirl_mode, "swirl", "mode", look.swirl_mode.key().into()),
        (now.apps.follow != look.apps.follow, "apps", "follow", follow.into()),
        (now.apps.editors_dark != look.apps.editors_dark, "apps", "editors_dark", look.apps.editors_dark.into()),
    ];
    all.into_iter().filter(|(new, ..)| *new).try_fold(text.to_string(), |text, (_, section, key, value)| put(&text, section, key, value))
}

static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Changes the config itself. A missing one is created, one the shell rejects
/// is left as it is.
fn edit(path: &Path, with: impl Fn(&str) -> Result<String, String>) -> Result<(), ConfigError> {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let text = read(path)?.unwrap_or_default();
    // The shell does not run on a file it rejects, so its colors are not the
    // file's: writing them would throw the user's own away.
    Config::parse(&text).map_err(|e| e.of(path))?;
    let new = with(&text)
        .map_err(|problem| ConfigError::Invalid { path: path.to_path_buf(), problems: vec![problem] })?;
    if new == text {
        return Ok(());
    }
    Config::parse(&new).map_err(|e| e.of(path))?;
    write_atomic(path, &new).map_err(|source| ConfigError::Write { path: path.to_path_buf(), source })
}

/// Changes the local file, by the same rules. `with` gets its text and what
/// holds now.
fn edit_local(path: &Path, with: impl Fn(&str, &Config) -> Result<String, String>) -> Result<(), ConfigError> {
    const HEAD: &str = "# This machine's own, over hyprshell.toml: what you click, and what is not to be shared.\n# Not for git.\n";
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let file = local_path(path);
    let (main, local) = (read(path)?, read(&file)?);
    let shared = main.as_deref().unwrap_or_default();
    Config::parse(shared).map_err(|e| e.of(path))?;
    let text = local.unwrap_or_default();
    let now = Config::over(shared, &text).map_err(|e| e.of(&file))?;
    let invalid = |problem| ConfigError::Invalid { path: file.clone(), problems: vec![problem] };
    let mut new = with(&text, &now).map_err(invalid)?;
    if new == text {
        return Ok(());
    }
    Config::over(shared, &new).map_err(|e| e.of(&file))?;
    if text.is_empty() {
        new.insert_str(0, HEAD);
    }
    let write = |path: &Path, text: &str| write_atomic(path, text).map_err(|source| ConfigError::Write { path: path.to_path_buf(), source });
    // The local file counts only beside a config.
    if main.is_none() {
        write(path, "")?;
    }
    write(&file, &new)
}

/// Makes `[colors]` in the text say `colors`. A color that is `None` loses its
/// key, not its comment. A preset the text does not have is added.
fn edit_colors(text: &str, colors: &Colors) -> Result<String, String> {
    let old = toml_edit::Document::parse(text).map_err(|e| e.to_string())?;
    let mode = match colors.mode {
        Mode::Day => "day",
        Mode::Night => "night",
    };
    let wanted = [
        ("mode", Some(toml_edit::Value::from(mode))),
        ("swirl", colors.swirl.map(|s| s.iter().map(|c| c.hex()).collect())),
        ("text", colors.text.map(|c| c.hex().into())),
        ("accent", colors.accent.map(|c| c.hex().into())),
        ("ground", colors.ground.map(Ground::toml)),
        ("from_picture", Some(colors.from_picture.into())),
    ];

    // toml_edit drops the comment above a key together with the key, so a key
    // that goes is cut out of the text by its lines.
    let mut kept = text.to_string();
    let section = old.get("colors");
    if let Some(section) = section.filter(|s| !s.is_inline_table()) {
        let table = section.as_table_like().ok_or("colors is not a table")?;
        let mut cuts = Vec::new();
        for (name, value) in &wanted {
            let Some((key, item)) = table.get_key_value(name) else { continue };
            match (value, item.as_table()) {
                (None, _) => cuts.extend(lines(text, key, item)),
                // `[colors.ground]` or `ground.day`: a side goes, or both for one color.
                (Some(value), Some(old)) => {
                    let stays = |side: &str| value.as_inline_table().is_some_and(|new| new.contains_key(side));
                    if value.is_inline_table() {
                        cuts.extend(old.iter().filter(|(side, _)| !stays(side)).filter_map(|(side, _)| old.get_key_value(side)).flat_map(|(k, i)| lines(text, k, i)));
                    } else {
                        cuts.extend(lines(text, key, item));
                    }
                }
                (Some(_), None) => {}
            }
        }
        kept = without(text, cuts);
    }

    let mut doc: toml_edit::DocumentMut = kept.parse().map_err(|e: toml_edit::TomlError| e.to_string())?;
    // What the file says now; a value that is already right keeps its spelling.
    let now = Config::parse(text).ok().map(|c| c.colors);
    for (name, value) in wanted {
        let same = now.as_ref().is_some_and(|now| match name {
            "mode" => now.mode == colors.mode,
            "swirl" => now.swirl == colors.swirl,
            "text" => now.text == colors.text,
            "ground" => now.ground == colors.ground,
            "from_picture" => now.from_picture == colors.from_picture,
            _ => now.accent == colors.accent,
        });
        if same {
            continue;
        }
        match value {
            Some(value) => {
                let table = doc.entry("colors").or_insert(toml_edit::table());
                let table = table.as_table_like_mut().ok_or("colors is not a table")?;
                match (value.as_inline_table(), table.get_mut(name).and_then(toml_edit::Item::as_table_mut)) {
                    (Some(new), Some(old)) => {
                        let gone: Vec<_> = old.iter().map(|(side, _)| side.to_string()).filter(|side| !new.contains_key(side)).collect();
                        gone.iter().for_each(|side| drop(old.remove(side)));
                        new.iter().for_each(|(side, color)| set(old, side, color.clone()));
                    }
                    _ => set(table, name, value),
                }
            }
            None => {
                if let Some(table) = doc.get_mut("colors").and_then(toml_edit::Item::as_table_like_mut) {
                    table.remove(name);
                }
            }
        }
    }
    let known = now.map(|now| now.preset).unwrap_or_default();
    let mut tail = String::new();
    for preset in colors.preset.iter().filter(|p| known.iter().all(|k| k.name != p.name)) {
        let mut table = toml_edit::Table::new();
        table.insert("name", toml_edit::value(&preset.name));
        if let Some(swirl) = preset.swirl {
            table.insert("swirl", toml_edit::value(swirl.iter().map(|c| c.hex()).collect::<toml_edit::Array>()));
        }
        for (name, color) in [("text", preset.text.map(|c| c.hex().into())), ("accent", preset.accent.map(|c| c.hex().into())), ("ground", preset.ground.map(Ground::toml))] {
            if let Some(color) = color {
                table.insert(name, toml_edit::value::<toml_edit::Value>(color));
            }
        }
        if let Some(section) = doc.get_mut("colors").and_then(toml_edit::Item::as_inline_table_mut) {
            section.entry("preset").or_insert(toml_edit::Array::new().into());
        }
        match doc.get_mut("colors").and_then(|section| section.get_mut("preset")) {
            Some(toml_edit::Item::ArrayOfTables(all)) => {
                table.decor_mut().set_prefix("\n");
                all.push(table);
            }
            Some(toml_edit::Item::Value(toml_edit::Value::Array(all))) => all.push(table.into_inline_table()),
            // At the end of the file: comments under `[colors]` belong to the
            // next header for toml_edit, and would end up below the preset.
            _ => tail += &format!("\n[[colors.preset]]\n{table}"),
        }
    }
    let mut text = doc.to_string();
    if !tail.is_empty() {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text += if text.is_empty() { tail.trim_start() } else { &tail };
    }
    Ok(text)
}

/// What the menu does to a preset that is in the file.
#[derive(Clone, PartialEq, Debug)]
pub enum PresetEdit {
    Delete(String),
    Rename { name: String, to: String },
}

impl PresetEdit {
    /// Blocking.
    pub fn write(&self, path: &Path) -> Result<(), ConfigError> {
        match self {
            Self::Delete(name) => delete_preset(path, name),
            Self::Rename { name, to } => rename_preset(path, name, to),
        }
    }
}

/// Takes the preset of this name out of the file. Same rules as
/// [`edit`]; the others and what was edited meanwhile stay.
pub fn delete_preset(path: &Path, name: &str) -> Result<(), ConfigError> {
    edit(path, |text| preset_gone(text, name))
}

/// Gives the preset of this name another one. Same rules as [`edit`]:
/// a name the file may not have is an error, and nothing is written.
pub fn rename_preset(path: &Path, name: &str, to: &str) -> Result<(), ConfigError> {
    edit(path, |text| preset_named(text, name, to))
}

fn preset_gone(text: &str, name: &str) -> Result<String, String> {
    let doc = toml_edit::Document::parse(text).map_err(|e| e.to_string())?;
    let (all, i) = preset_at(&doc, name)?;
    if let Some(table) = all.as_array_of_tables().and_then(|all| all.get(i)) {
        return Ok(without(text, section(text, table)));
    }
    let mut cut = all.as_array().and_then(|all| all.get(i)?.span()).ok_or("the preset has no place in the file")?;
    let rest = &text[cut.end..];
    if rest.trim_start().starts_with(',') {
        cut.end += rest.len() - rest.trim_start().len() + 1;
    }
    let line = whole_lines(text, &cut);
    let behind = text[cut.end..line.end].trim_start();
    if text[line.start..cut.start].trim().is_empty() && (behind.is_empty() || behind.starts_with('#')) {
        cut = line;
    }
    Ok(without(text, vec![cut]))
}

fn preset_named(text: &str, name: &str, to: &str) -> Result<String, String> {
    let doc = toml_edit::Document::parse(text).map_err(|e| e.to_string())?;
    let (all, i) = preset_at(&doc, name)?;
    let said = all.get(i).and_then(|preset| preset.get("name")?.span());
    let said = said.or_else(|| all.as_array()?.get(i)?.as_inline_table()?.get("name")?.span()).ok_or("the preset has no place in the file")?;
    let mut text = text.to_string();
    text.replace_range(said, &toml_edit::Value::from(to.trim()).to_string());
    Ok(text)
}

/// All presets as the file has them, and which one has the name.
fn preset_at<'a>(doc: &'a toml_edit::Document<&str>, name: &str) -> Result<(&'a toml_edit::Item, usize), String> {
    let all = doc.get("colors").and_then(|colors| colors.get("preset"));
    let is = |said: Option<&str>| said == Some(name);
    let at = |all: &toml_edit::Item| match all {
        toml_edit::Item::ArrayOfTables(all) => all.iter().position(|p| is(p.get("name").and_then(toml_edit::Item::as_str))),
        all => all.as_array()?.iter().position(|p| is(p.as_inline_table().and_then(|p| p.get("name")?.as_str()))),
    };
    all.and_then(|all| Some((all, at(all)?))).ok_or_else(|| format!("no color preset is called {name:?}"))
}

/// The span and what else is on its lines.
fn whole_lines(text: &str, span: &Range<usize>) -> Range<usize> {
    let start = text[..span.start].rfind('\n').map_or(0, |i| i + 1);
    start..text[span.end..].find('\n').map_or(text.len(), |i| span.end + i + 1)
}

/// The lines of a key.
fn lines(text: &str, key: &toml_edit::Key, item: &toml_edit::Item) -> Vec<Range<usize>> {
    match item.as_table() {
        Some(table) => section(text, table),
        None => key.span().zip(item.span()).map(|(key, value)| whole_lines(text, &(key.start..value.end))).into_iter().collect(),
    }
}

/// The lines of a section, from the empty one above its header to its last
/// key, and those of the sections in it, which may be anywhere below.
fn section(text: &str, table: &toml_edit::Table) -> Vec<Range<usize>> {
    let (mut keys, mut others) = (Vec::new(), Vec::new());
    for (key, item) in table.iter().filter_map(|(name, _)| table.get_key_value(name)) {
        let own = item.as_table().is_none_or(toml_edit::Table::is_dotted);
        if own { &mut keys } else { &mut others }.extend(lines(text, key, item));
    }
    match table.span().filter(|_| !table.is_dotted()) {
        Some(header) => {
            let header = whole_lines(text, &(header.start..header.start));
            let start = header.start - usize::from(text[..header.start].ends_with("\n\n"));
            others.push(start..keys.iter().map(|k| k.end).fold(header.end, usize::max));
        }
        None => others.extend(keys),
    }
    others
}

fn without(text: &str, mut cuts: Vec<Range<usize>>) -> String {
    let mut text = text.to_string();
    cuts.sort_by_key(|c| std::cmp::Reverse(c.start));
    cuts.into_iter().for_each(|cut| text.replace_range(cut, ""));
    text
}

/// The value in the place of the old one, with its remark, or as a new key.
fn set(table: &mut dyn toml_edit::TableLike, key: &str, mut value: toml_edit::Value) {
    match table.get_mut(key).and_then(toml_edit::Item::as_value_mut) {
        Some(old) => {
            *value.decor_mut() = old.decor().clone();
            *old = value;
        }
        None => {
            table.insert(key, value.into());
        }
    }
}

/// `holds` is what the shell shows with this text.
fn edit_wall(text: &str, holds: &Wall, wall: &Wall) -> Result<String, String> {
    let now = Config::parse(text).map_err(|e| e.to_string())?.wallpaper;
    let mut text = text.to_string();
    let own = holds.on != wall.on;
    if own && now.on.keys().any(|output| !wall.on.contains_key(output)) {
        let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| e.to_string())?;
        let section = doc.get_mut("wallpaper").and_then(toml_edit::Item::as_table_like_mut).ok_or("wallpaper is not a table")?;
        if let Some(on) = section.get_mut("on").and_then(toml_edit::Item::as_table_like_mut) {
            now.on.keys().filter(|output| !wall.on.contains_key(*output)).for_each(|output| drop(on.remove(output)));
        }
        text = doc.to_string();
    }
    if own && wall.on.is_empty() {
        // Said even so: the config may have some.
        let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| e.to_string())?;
        let section = doc.entry("wallpaper").or_insert(toml_edit::table()).as_table_like_mut().ok_or("wallpaper is not a table")?;
        section.entry("on").or_insert(toml_edit::table());
        text = doc.to_string();
    }
    let own = wall.on.iter().filter(|_| own).map(|(output, show)| (now.on.get(output) != Some(show), "wallpaper.on", output.as_str(), show.to_string()));
    let all = [
        (holds.show != wall.show, "wallpaper", "show", wall.show.to_string()),
        (holds.fit != wall.fit, "wallpaper", "fit", wall.fit.key().into()),
        (holds.change != wall.change, "wallpaper", "change", wall.change.key().into()),
    ];
    all.into_iter().chain(own).filter(|(new, ..)| *new).try_fold(text, |text, (_, section, key, value)| put(&text, section, key, value.into()))
}

/// The text with this value in the place of the old one, or as a new key.
/// A section inside another is written `game.mode`.
fn put(text: &str, section: &str, key: &str, value: toml_edit::Value) -> Result<String, String> {
    let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| e.to_string())?;
    let mut table: &mut dyn toml_edit::TableLike = doc.as_table_mut();
    for part in section.split('.') {
        table = table.entry(part).or_insert(toml_edit::table()).as_table_like_mut().ok_or(format!("{section} is not a table"))?;
    }
    set(table, key, value);
    Ok(doc.to_string())
}

/// The text with `value` for `key`, as in `bar.workspaces`; what the shell
/// would reject is an error. The value may be written as in the file, and a
/// text without its quotes.
pub fn changed(text: &str, key: &str, value: &str) -> Result<String, String> {
    let (section, name) = key.rsplit_once('.').filter(|(s, n)| !s.is_empty() && !n.is_empty()).ok_or("a key is a section and a name, as in bar.workspaces")?;
    let spelled = value.trim().parse::<toml_edit::Value>().ok().map(|mut v| {
        v.decor_mut().clear();
        v
    });
    let mut problem = String::new();
    for value in spelled.into_iter().chain([value.into()]) {
        let new = put(text, section, name, value)?;
        match Config::parse(&new) {
            Ok(_) => return Ok(new),
            // The first spelling is the one that was meant.
            Err(e) if problem.is_empty() => problem = e.to_string(),
            Err(_) => {}
        }
    }
    Err(problem)
}

/// Keeps what an output makes of the loudest signal, see [`crate::loudness`]. Same
/// rules as [`edit`].
pub fn write_measured(path: &Path, output: &str, full: f32) -> Result<(), ConfigError> {
    // One digit, not the tail of an `f32`.
    let full = (f64::from(full) * 10.0).round() / 10.0;
    edit_local(path, |text, _| put(text, "loudness.full", output, full.into()))
}

/// Puts [`changed`] in the local file. Same rules as [`edit`].
pub fn write_key(path: &Path, key: &str, value: &str) -> Result<(), ConfigError> {
    edit_local(path, |text, _| changed(text, key, value))
}

/// Where the shell keeps what is neither a choice nor a cache. A dry run has
/// one only when it says so itself: a test bench must not mix its notes with
/// those of the user.
pub fn state_dir() -> Option<PathBuf> {
    let named = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    let home = || std::env::home_dir().filter(|_| !crate::control::dry_run()).map(|h| h.join(".local/state"));
    Some(named.or_else(home)?.join("hyprshell"))
}

/// Where the shell keeps what it can make again. The same rule for a dry run.
pub fn cache_dir() -> Option<PathBuf> {
    let named = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    let home = || std::env::home_dir().filter(|_| !crate::control::dry_run()).map(|h| h.join(".cache"));
    Some(named.or_else(home)?.join("hyprshell"))
}

/// The file itself when `path` is a symlink, as a stowed config is: a rename
/// onto the link would put a file in its place. Also when nothing is there yet.
pub(crate) fn real(path: &Path) -> PathBuf {
    std::fs::canonicalize(path)
        .or_else(|_| std::fs::read_link(path).map(|to| path.parent().unwrap_or(path).join(to)))
        .unwrap_or_else(|_| path.to_path_buf())
}

/// Replaces a file in one step: a reader sees the old text or the new one,
/// never half. A symlink stays one, see [`real`]. Creates the folder. Blocking; two calls for one path must not overlap.
pub(crate) fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    let path = real(path);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut temp = path.clone().into_os_string();
    temp.push(".tmp");
    let mut file = std::fs::File::create(&temp)?;
    if let Ok(old) = std::fs::metadata(&path) {
        file.set_permissions(old.permissions())?;
    }
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    std::fs::rename(&temp, &path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_file_is_all_defaults() {
        let c = Config::parse("").unwrap();
        assert_eq!(c, Config::default());
    }

    #[test]
    fn run_and_song_are_checked() {
        let c = Config::parse("[run]\nexcluded_sites = [\"quora.com\"]\n[song]\nsource = \"input\"").unwrap();
        assert_eq!((c.run.excluded_sites, c.song.source, c.song.every_s), (vec!["quora.com".to_string()], SongSource::Input, 4));
        let Err(ParseError::Invalid(problems)) =
            Config::parse("[run]\nexcluded_sites = [\"a b\"]\n[song]\nevery_s = 9\ntimeout_s = 8\nrecognize = \"\"")
        else {
            panic!("it was taken")
        };
        assert_eq!(problems.len(), 3, "{problems:?}");
    }

    #[test]
    fn partial_override_keeps_other_defaults() {
        let c = Config::parse("[swirl]\nfps = 12\n").unwrap();
        assert_eq!(c, Config { swirl: Swirl { fps: 12, ..Swirl::default() }, ..Config::default() });
    }

    #[test]
    fn unknown_field_is_an_error() {
        let err = Config::parse("[bar]\nsiez = 3\n").unwrap_err();
        assert!(matches!(err, ParseError::Toml(_)), "{err}");
        assert!(err.to_string().contains("siez"), "{err}");
    }

    #[test]
    fn bad_type_reports_span() {
        let err = Config::parse("[bar]\nworkspaces = \"big\"\n").unwrap_err();
        let ParseError::Toml(e) = err else { panic!() };
        assert!(e.span().is_some());
    }

    #[test]
    fn validation_collects_every_problem() {
        let err = Config::parse("[swirl]\nfps = 0\n[bar]\nworkspaces = 0\nupdates_minutes = 0\n").unwrap_err();
        let ParseError::Invalid(p) = err else { panic!("{err}") };
        assert_eq!(p.len(), 3, "{p:?}");
    }

    #[test]
    fn colors_and_swirl_have_defaults_and_parse() {
        let c = Config::parse("").unwrap();
        assert_eq!((c.colors.mode, c.swirl.mode, c.swirl.fps), (Mode::Day, SwirlMode::Panel, 24));
        let c = Config::parse("[colors]\nmode = \"night\"\n[swirl]\nmode = \"screen\"\nfps = 30\n").unwrap();
        assert_eq!((c.colors.mode, c.swirl.mode, c.swirl.fps), (Mode::Night, SwirlMode::Screen, 30));
        assert!(Config::parse("[colors]\nmode = \"dusk\"\n").is_err());
    }

    #[test]
    fn swirl_fps_is_bounded() {
        for fps in [0, 241] {
            let err = Config::parse(&format!("[swirl]\nfps = {fps}\n")).unwrap_err();
            assert!(matches!(err, ParseError::Invalid(_)), "{err}");
        }
    }

    #[test]
    fn the_bar_section_parses_and_is_checked() {
        use crate::vitals::Vital;
        let c = Config::parse("").unwrap();
        assert_eq!(c.bar.vitals, vec![Vital::Cpu, Vital::Gpu, Vital::Bat]);
        assert_eq!((c.bar.workspaces, c.bar.updates_minutes, c.bar.swirl), (9, 60, true));
        let c = Config::parse("[bar]\nvitals = [\"temp\"]\nworkspaces = 5\nupdates_minutes = 15\n").unwrap();
        assert_eq!((c.bar.vitals, c.bar.workspaces, c.bar.updates_minutes), (vec![Vital::Temp], 5, 15));
        assert!(Config::parse("[bar]\nvitals = [\"fan\"]\n").is_err());
        let err = Config::parse("[bar]\nvitals = [\"cpu\", \"cpu\"]\nworkspaces = 0\nupdates_minutes = 0\n").unwrap_err();
        let ParseError::Invalid(p) = err else { panic!("{err}") };
        assert_eq!(p.len(), 3, "{p:?}");
    }

    #[test]
    fn the_motion_section_parses_and_is_bounded() {
        let c = Config::parse("[motion]\ncontrols_ms = 540\ndecor_ms = 5700\n").unwrap();
        assert_eq!(c.motion.pace(), crate::motion::Pace { controls: 6.0, decor: 6.0 });
        assert!(Config::parse("[motion]\ncontrols_ms = 0\ndecor_ms = 0\n").is_ok());
        // A typo must not hold the keyboard for a minute while a panel leaves.
        let err = Config::parse("[motion]\ncontrols_ms = 9000\ndecor_ms = 95000\n").unwrap_err();
        let ParseError::Invalid(p) = err else { panic!("{err}") };
        assert_eq!(p.len(), 2, "{p:?}");
    }

    #[test]
    fn the_snip_section_parses_and_is_checked() {
        let c = Config::parse("[snip]\nboxes = [\"windows\"]\ntip_ms = 0\npictures = \"/data\"\neditor = \"satty -f\"\n").unwrap().snip;
        assert_eq!((c.boxes, c.tip_ms), (vec![Boxes::Windows], 0));
        assert_eq!((c.pictures.as_str(), c.videos.as_str(), c.editor.as_str()), ("/data", "~/Videos", "satty -f"));
        for bad in ["boxes = [\"menus\"]", "tip_ms = 60001", "pictures = \"snips\"", "videos = \"\"", "editor = \"\""] {
            assert!(Config::parse(&format!("[snip]\n{bad}\n")).is_err(), "{bad}");
        }
        let c = Config::default().snip;
        assert_eq!((c.sound, c.other_editor.as_str(), c.search_host.as_str()), (false, "pinta", ""), "no host: nothing is ever uploaded");
        for good in ["https://a.b/upload", "http://127.0.0.1:8000/", "http://localhost:8000/", ""] {
            assert!(Config::parse(&format!("[snip]\nsearch_host = \"{good}\"\n")).is_ok(), "{good}");
        }
        for bad in ["search_host = \"http://a.b/\"", "search_host = \"http://127.0.0.1.a.b/\"", "search_host = \"-o x\"", "search_page = \"a.b\"", "other_editor = \"\""] {
            assert!(Config::parse(&format!("[snip]\n{bad}\n")).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_ocr_section_parses_and_is_checked() {
        let c = Config::parse("[ocr]\nlanguages = [\"eng\"]\nforeign = [\"fra\"]\nreader = \"rapid\"\ntranslate = \"trans fr:en\"\n").unwrap().ocr;
        assert_eq!((c.languages, c.foreign, c.reader, c.translate), (vec!["eng".into()], vec!["fra".into()], "rapid".into(), "trans fr:en".into()));
        for bad in ["languages = [\"\"]", "foreign = [\"deu eng\"]", "reader = \"'\"", "translate = \"\""] {
            assert!(Config::parse(&format!("[ocr]\n{bad}\n")).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_game_menu_has_the_tools_it_is_given() {
        use crate::game::Tool;
        assert_eq!(Config::default().game.tools, Tool::ALL);
        assert_eq!(Config::parse("[game]\ntools = [\"system\", \"mixer\"]").unwrap().game.tools, [Tool::System, Tool::Mixer]);
        let Err(ParseError::Invalid(problems)) = Config::parse("[game]\ntools = [\"mixer\", \"mixer\"]") else { panic!() };
        assert_eq!(problems, ["game.tools lists mixer twice"]);
        assert!(Config::parse("[game]\ntools = [\"fps\"]").is_err());
    }

    #[test]
    fn the_assistant_has_an_address_and_a_model() {
        let c = Config::parse("").unwrap().ask;
        assert_eq!((c.url.as_str(), c.model.as_str()), ("http://127.0.0.1:11434", ""));
        let c = Config::parse("[ask]\nurl = \"http://10.0.0.2:11434\"\nmodel = \"qwen3:4b\"\n").unwrap().ask;
        assert_eq!((c.url.as_str(), c.model.as_str()), ("http://10.0.0.2:11434", "qwen3:4b"));
        for bad in ["https://10.0.0.2", "10.0.0.2:11434", "http://"] {
            let Err(ParseError::Invalid(p)) = Config::parse(&format!("[ask]\nurl = \"{bad}\"")) else { panic!("{bad}") };
            assert_eq!(p, [format!("ask.url must be an http:// address, got {bad}")]);
        }
    }

    #[test]
    fn the_assistant_is_chosen_and_checked() {
        use crate::ask::Who;
        assert_eq!(Config::default().ask.backend, Who::Ollama);
        let c = Config::parse("[ask]\nbackend = \"claude\"\nclaude_model = \"opus\"\ntemperature = 1\n").unwrap().ask;
        assert_eq!((c.backend, c.chosen(), c.temperature), (Who::Claude, "opus", Some(1.0)));
        assert!(Config::parse("[ask]\nbackend = \"gemini\"\n").is_err());
        let Err(ParseError::Invalid(p)) = Config::parse("[ask]\nclaude_model = \"--dangerously-skip-permissions\"\ntemperature = 3\n") else { panic!() };
        assert_eq!(p.len(), 2, "{p:?}");
    }

    #[test]
    fn one_key_is_changed_and_the_rest_stays() {
        let text = "# mine\n[bar]\nworkspaces = 8  # dots\n";
        assert_eq!(changed(text, "bar.workspaces", "5").unwrap(), "# mine\n[bar]\nworkspaces = 5  # dots\n");
        assert_eq!(changed(text, "bar.vitals", "[\"cpu\"]").unwrap(), format!("{text}vitals = [\"cpu\"]\n"));
        // A text needs no quotes, and one that looks like a number stays one.
        assert_eq!(changed("", "colors.mode", "night").unwrap(), "[colors]\nmode = \"night\"\n");
        assert_eq!(changed("", "ask.model", "7").unwrap(), "[ask]\nmodel = \"7\"\n");
        assert_eq!(changed("", "ask.model", "").unwrap(), "[ask]\nmodel = \"\"\n");
        for (key, value, why) in [
            ("bar.workspaces", "11", "between 1 and 10"),
            ("bar.workspaces", "1\n[snip]\neditor = \"x\"", "invalid type"),
            ("bar.nothing", "1", "unknown field"),
            ("nothing.at_all", "1", "unknown field"),
            ("workspaces", "1", "section"),
        ] {
            let e = changed(text, key, value).unwrap_err();
            assert!(e.contains(why), "{key}: {e}");
        }
    }

    #[test]
    fn the_notifications_section_parses_and_is_bounded() {
        let c = Config::parse("").unwrap();
        assert_eq!((c.notifications.life_ms, c.notifications.max), (6000, 3));
        let c = Config::parse("[notifications]\nlife_ms = 9000\nmax = 5\n").unwrap();
        assert_eq!((c.notifications.life_ms, c.notifications.max), (9000, 5));
        for bad in [(100, 0), (900_000, 7)] {
            let err = Config::parse(&format!("[notifications]\nlife_ms = {}\nmax = {}\n", bad.0, bad.1)).unwrap_err();
            let ParseError::Invalid(p) = err else { panic!("{err}") };
            assert_eq!(p.len(), 2, "{p:?}");
        }
    }

    #[test]
    fn the_weather_is_off_until_it_says_where() {
        let c = Config::default().weather;
        assert_eq!((c.place.as_str(), c.url.as_str(), c.on()), ("home", "https://api.open-meteo.com", false));
        assert!(!Config::parse("[weather]\nplace = \"bern\"").unwrap().weather.on(), "a name is not a place");
        let c = Config::parse("[weather]\nat = [0.0, -12.5]\nurl = \"http://127.0.0.1:8000\"\n").unwrap().weather;
        assert_eq!((c.at, c.url.as_str(), c.on()), ([0.0, -12.5], "http://127.0.0.1:8000", true));
        let problem = |text: &str| match Config::parse(&format!("[weather]\n{text}")) {
            Err(ParseError::Invalid(p)) => p.join("\n"),
            other => panic!("{text}: {other:?}"),
        };
        for bad in ["ftp://x", "wttr.in", "http://", "https://", ""] {
            assert_eq!(problem(&format!("url = \"{bad}\"")), format!("weather.url must be an http:// or https:// address, got {bad}"));
        }
        for bad in ["[91.0, 0.0]", "[0.0, -180.5]", "[nan, 0.0]"] {
            assert!(problem(&format!("at = {bad}")).starts_with("weather.at must be a latitude"));
        }
    }

    #[test]
    fn the_loudness_has_limits_and_keeps_what_was_measured_on_this_machine() {
        assert!(Config::parse("[loudness]\nloud = 0\nlong = 0").is_ok());
        let e = Config::parse("[loudness]\nloud = 200\nlong = 30\nminutes = 0\n[loudness.full]\na = 900").unwrap_err().to_string();
        assert!(["loudness.loud", "loudness.long", "loudness.minutes", "loudness.full"].iter().all(|key| e.contains(key)), "{e}");

        let dir = std::env::temp_dir().join(format!("hyprshell-loudness-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(CONFIG_FILE);
        std::fs::write(&path, "# mine\n[loudness]\nloud = 95\n").unwrap();
        write_measured(&path, "Foo 2.0 \"x\"", 107.3).unwrap();
        write_measured(&path, "Foo 2.0 \"x\"", 101.5).unwrap();
        let config = Config::load(&path).unwrap();
        assert_eq!((config.loudness.loud, config.loudness.full["Foo 2.0 \"x\""]), (95, 101.5));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "# mine\n[loudness]\nloud = 95\n");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_battery_is_in_percent_and_0_is_never() {
        assert!(Config::parse("[battery]\nlow = 0\nfull = 100").is_ok());
        let e = Config::parse("[battery]\nlow = 101\nfull = 200\nwait_s = 5").unwrap_err().to_string();
        assert!(["battery.low", "battery.full", "battery.wait_s"].iter().all(|key| e.contains(key)), "{e}");
    }

    #[test]
    fn a_finger_opens_the_keyboard_unless_the_file_says_no() {
        assert!(Config::parse("").unwrap().keyboard.touch);
        assert!(!Config::parse("[keyboard]\ntouch = false").unwrap().keyboard.touch);
        assert!(Config::parse("[keyboard]\ntouch = \"mouse\"").is_err());
    }

    #[test]
    fn the_levels_and_the_corners_are_bounded_and_a_corner_can_be_off() {
        let c = Config::parse("[bar]\nstep = 2\n[levels]\nlife_ms = 3000\n[corners]\ntop_left = \"\"\ntop_right = \"ask\"\nbottom_left = \"control\"\nhold_ms = 400\nscroll = false").unwrap();
        assert_eq!((c.bar.step, c.levels.life_ms), (2, 3000));
        assert_eq!((c.light.screens, Config::parse("[light]\nscreens = \"one\"").unwrap().light.screens), (Screens::All, Screens::One));
        assert_eq!(c.corners, Corners { top_left: Opens::Nothing, top_right: Opens::Ask, bottom_left: Opens::Control, bottom_right: Opens::Control, hold_ms: 400, scroll: false });
        let e = Config::parse("[bar]\nstep = 0\n[levels]\nlife_ms = 0\n[corners]\nhold_ms = 0").unwrap_err().to_string();
        assert!(["bar.step", "levels.life_ms", "corners.hold_ms"].iter().all(|key| e.contains(key)), "{e}");
        assert!(Config::parse("[corners]\ntop_left = \"quit\"").is_err());
    }

    /// The design's own file: every key of it is one of the shell's.
    #[test]
    fn the_file_of_the_design_is_accepted() {
        Config::parse(include_str!("../../docs/design/tokens/slate.toml")).unwrap();
    }

    #[test]
    fn the_pam_service_is_a_name_and_never_a_path() {
        for bad in ["", "../shadow", "/etc/pam.d/login", ".hidden", "a b"] {
            let problems = Config::parse(&format!("[lock]\npam = {bad:?}\n")).unwrap_err().to_string();
            assert!(problems.contains("lock.pam"), "{bad:?}: {problems}");
        }
        assert_eq!(Config::parse("[lock]\npam = \"system-local-login\"\n").unwrap().lock.pam, "system-local-login");
        assert_eq!(Config::default().lock.pam, "hyprlock");
    }

    #[test]
    fn the_lock_shows_what_it_is_told_to() {
        use crate::lock::{SHAPES, readings::Info};
        let lock = |text: &str| Config::parse(&format!("[lock]\n{text}\n")).map(|c| c.lock);
        let plain = Config::default().lock;
        assert_eq!((plain.info.as_slice(), plain.media, plain.shapes.names()), ([Info::Cpu, Info::Gpu, Info::Mem, Info::Bat].as_slice(), true, SHAPES.to_vec()));
        let own = lock("info = [\"temp\", \"mem\"]\nmedia = false\nshapes = [\"star\", \"blob\"]").unwrap();
        assert_eq!((own.info, own.media, own.shapes.names()), (vec![Info::Temp, Info::Mem], false, vec!["star", "blob"]));
        assert_eq!(lock("shapes = \"all\"").unwrap(), plain);
        assert_eq!(lock("info = []").unwrap().info, []);
        for (bad, says) in [
            ("info = [\"cpu\", \"cpu\"]", "lock.info lists cpu twice"),
            ("shapes = \"some\"", "lock.shapes must be \"all\" or a list"),
            ("shapes = []", "lock.shapes must be \"all\" or a list"),
            ("shapes = [\"blob\", \"circle\"]", "\"circle\""),
            ("shapes = [\"blob\", \"blob\"]", "lock.shapes lists blob twice"),
        ] {
            let problems = lock(bad).unwrap_err().to_string();
            assert!(problems.contains(says), "{bad}: {problems}");
        }
        assert!(lock("info = [\"fan\"]").is_err());
    }

    #[test]
    fn the_wallpaper_is_checked_and_written() {
        let problems = |text: &str| Config::parse(text).unwrap_err().to_string();
        assert!(problems("[wallpaper]\nshow = \"a.png\"\n").contains("slate, shelf, rails, pair, corner, swirl or a file"));
        assert!(problems("[wallpaper.on]\nDP-2 = \"a.png\"\n").contains("slate, shelf, rails, pair, corner, swirl or a file"));
        assert!(problems("[wallpaper]\nfolder = \"\"\n").contains("wallpaper.folder"));
        assert!(problems("[wallpaper]\nchange = \"minute\"\n").contains("change"));
        assert!(problems("[colors]\napply = \"sh -c 'x\"\n").contains("colors.apply"));

        let file = "[wallpaper]\nshow = \"slate\"   # mine\nfolder = \"/w\"\n";
        let mut wall = Config::parse(file).unwrap().wallpaper;
        assert_eq!(wall_in(file, &wall).unwrap(), file);
        wall.show = Show::File("/w/ü \"1\".png".into());
        (wall.fit, wall.change) = (Fit::Column, Change::Hour);
        wall.on = [("DP-3".to_string(), Show::Swirl), ("DP-2".to_string(), Show::File("~/b.png".into()))].into();
        let new = wall_in(file, &wall).unwrap();
        assert!(new.contains("   # mine\nfolder = \"/w\"\nfit = \"column\"\nchange = \"hour\"\n"), "{new}");
        assert_eq!(Config::parse(&new).unwrap().wallpaper, wall);
        // One output less, then none.
        wall.on.remove("DP-3");
        let less = wall_in(&new, &wall).unwrap();
        assert_eq!(Config::parse(&less).unwrap().wallpaper, wall);
        wall.on.clear();
        let none = wall_in(&less, &wall).unwrap();
        assert!(Config::parse(&none).unwrap().wallpaper == wall, "{none}");
        assert_eq!(wall_in("", &wall).and_then(|t| Config::parse(&t).map_err(|e| e.to_string())).unwrap().wallpaper.show, wall.show);
    }

    #[test]
    fn what_the_color_menu_switches_is_written() {
        use crate::programs::Program;
        let file = "[swirl]\nmode = \"panel\" # mine\nfps = 12\n\n[apps]\nfollow = [\"gtk\"]\n";
        let mut config = Config::parse(file).unwrap();
        assert_eq!(switches_in(file, &Look::of(&config)).unwrap(), file);
        config.swirl.mode = SwirlMode::Still;
        config.apps = Apps { follow: vec![Program::Kitty, Program::Vscode], editors_dark: false };
        let new = switches_in(file, &Look::of(&config)).unwrap();
        assert_eq!(new, "[swirl]\nmode = \"still\" # mine\nfps = 12\n\n[apps]\nfollow = [\"kitty\", \"vscode\"]\neditors_dark = false\n");
        assert_eq!(Config::parse(&new).unwrap(), config);
        assert!(Config::parse("[apps]\nfollow = [\"qt\", \"qt\"]\n").unwrap_err().to_string().contains("qt twice"));
        assert!(Config::parse("[apps]\nfollow = [\"emacs\"]\n").is_err());
    }

    #[test]
    fn colors_from_the_picture_are_said_and_taken_back() {
        let mut colors = Colors { from_picture: true, ..Colors::default() };
        let on = edit_colors("[colors]\nmode = \"day\"\n", &colors).unwrap();
        assert!(on.contains("from_picture = true"), "{on}");
        colors.from_picture = false;
        assert!(!Config::parse(&edit_colors(&on, &colors).unwrap()).unwrap().colors.from_picture);
        assert_eq!(edit_colors("", &colors).unwrap(), "", "the default is not written");
    }

    #[test]
    fn the_example_file_is_the_defaults() {
        assert_eq!(Config::parse(include_str!("../../hyprshell.toml")).unwrap(), Config::default());
    }

    #[test]
    fn a_rhythm_is_one_of_three_and_says_so_in_the_file() {
        for rhythm in [Rhythm::Usual, Rhythm::Long, Rhythm::Short] {
            let config = Config::parse(&format!("[timer]\nrhythm = \"{}\"\n", rhythm.name())).unwrap();
            assert_eq!(config.timer.rhythm, rhythm);
        }
        assert!(Config::parse("[timer]\nrhythm = \"20 / 5\"\n").unwrap_err().to_string().contains("25 / 5"));
    }

    #[test]
    fn default_serializes_and_parses_back() {
        let text = toml::to_string_pretty(&Config::default()).unwrap();
        assert_eq!(Config::parse(&text).unwrap(), Config::default());
    }

    fn hex(s: &str) -> Rgba {
        Rgba::parse_hex(s).unwrap()
    }

    #[test]
    fn custom_colors_parse_and_must_be_opaque() {
        let c = Config::parse("").unwrap().colors;
        assert_eq!((c.swirl, c.text, c.accent), (None, None, None));
        let c = Config::parse(
            "[colors]\nswirl = [\"#000001\", \"#000002\", \"#000003\", \"#000004\"]\ntext = \"#15101A\"\naccent = \"#6F1FD0\"\n",
        )
        .unwrap()
        .colors;
        assert_eq!(c.swirl, Some(["#000001", "#000002", "#000003", "#000004"].map(hex)));
        assert_eq!((c.text, c.accent), (Some(hex("#15101A")), Some(hex("#6F1FD0"))));
        assert!(Config::parse("[colors]\nswirl = [\"#000001\"]\n").is_err(), "four inks or none");
        let err = Config::parse("[colors]\ntext = \"#15101A80\"\naccent = \"#6F1FD000\"\n").unwrap_err();
        let ParseError::Invalid(p) = err else { panic!("{err}") };
        assert_eq!(p.len(), 2, "{p:?}");
    }

    const FILE: &str = "# mine\n[colors]\nmode = \"day\"   # day | night\n# my text\ntext = \"#111111\"  # dark\n# my accent\naccent = \"#222222\"\n\n# the paint\n[swirl]\nfps   =  30\n";

    #[test]
    fn writing_colors_touches_only_what_changed() {
        let c = Config::parse(FILE).unwrap().colors;
        assert_eq!(edit_colors(FILE, &c).unwrap(), FILE);
        let c = Colors { mode: Mode::Night, accent: Some(hex("#abcdef")), ..c };
        let want = FILE.replace("mode = \"day\" ", "mode = \"night\" ").replace("#222222", "#ABCDEF");
        assert_eq!(edit_colors(FILE, &c).unwrap(), want);
    }

    #[test]
    fn a_reverted_color_leaves_the_file_and_the_comments_stay() {
        let c = Config::parse(FILE).unwrap().colors;
        let text = edit_colors(FILE, &Colors { accent: None, ..c.clone() }).unwrap();
        assert_eq!(text, FILE.replace("accent = \"#222222\"\n", ""));
        let text = edit_colors(FILE, &Colors { text: None, ..c }).unwrap();
        assert_eq!(text, FILE.replace("text = \"#111111\"  # dark\n", ""));
    }

    #[test]
    fn every_way_to_write_the_section_can_be_edited() {
        let set = Colors { swirl: Some(["#000001", "#000002", "#000003", "#000004"].map(hex)), text: Some(hex("#010203")), ground: Some(Ground::One(hex("#040506"))), ..Colors::default() };
        let old = "swirl = [\n  \"#111111\", \"#222222\", # two\n  \"#333333\", \"#444444\",\n]\naccent = \"#555555\"\n";
        for file in [
            String::new(),
            "[bar]\nworkspaces = 5".to_string(),
            format!("[colors]\n{old}"),
            format!("[colors]\r\n{}[bar]\r\n", old.replace('\n', "\r\n")),
            "colors = { accent = \"#555555\", mode = \"night\" }\n".to_string(),
            "colors.accent = \"#555555\"\ncolors.text = \"#555555\"\n".to_string(),
            "[colors]\naccent = \"#555555\"".to_string(),
        ] {
            let before = Config::parse(&file).unwrap();
            for want in [&set, &Colors::default()] {
                let text = edit_colors(&file, want).unwrap();
                let after = Config::parse(&text).unwrap_or_else(|e| panic!("{e} in\n{text}"));
                assert_eq!(after, Config { colors: want.clone(), ..before.clone() }, "{text}");
                assert!(want.accent.is_some() || !text.contains("accent"), "{text}");
            }
        }
        assert_eq!(edit_colors("", &Colors::default()).unwrap(), "", "nothing to say, nothing written");
    }

    #[test]
    fn the_switches_of_the_control_menu_change_their_keys_only() {
        let text = "# mine\n[bar]\nautohide = false # stays\n\n[game]\ntools = [\"system\"]\n\n[game.mode]\ndoes = [\"bar\"] # little\n\n[weather]\nplace = \"\"\n";
        let mut c = Config::parse(text).unwrap();
        assert_eq!(switches_in(text, &Look::of(&c)).unwrap(), text);
        c.bar.autohide = true;
        c.game.mode = GameMode { starts: Starts::ByHand, does: vec![Does::Paint, Does::Bar] };
        c.flash = Flash { strength: 0.35, always: true, ..c.flash };
        c.battery.saver_below = 0;
        c.timer.rhythm = Rhythm::Long;
        let new = switches_in(text, &Look::of(&c)).unwrap();
        assert_eq!(Config::parse(&new).unwrap(), c);
        for line in ["# mine", "autohide = true # stays", "does = [\"paint\", \"bar\"] # little", "starts = \"by hand\"", "strength = 0.35", "saver_below = 0", "rhythm = \"50 / 10\""] {
            assert!(new.lines().any(|l| l == line), "{line}\n{new}");
        }
        // Into a file without any of it.
        for text in ["", "game = { tools = [\"system\"] }\n", "[game]\ntools = [\"system\"]\n"] {
            let c = Config { game: Config::parse(text).unwrap().game, ..c.clone() };
            let mut wanted = Look::of(&c);
            wanted.game_mode.starts = Starts::ByHand;
            assert_eq!(Look::of(&Config::parse(&switches_in(text, &wanted).unwrap()).unwrap()), wanted, "{text}");
        }
    }

    #[test]
    fn the_new_keys_are_checked_and_a_key_can_be_two_sections_deep() {
        for bad in ["[flash]\nstrength = 1.2\n", "[notifications]\nkeep = 0\n", "[game.mode]\ndoes = [\"bar\", \"bar\"]\n", "[game.mode]\nstarts = \"never\"\n", "[battery]\nsaver_below = 101\n"] {
            assert!(Config::parse(bad).is_err(), "{bad}");
        }
        let new = changed("[game]\n", "game.mode.starts", "by hand").unwrap();
        assert_eq!(Config::parse(&new).unwrap().game.mode.starts, Starts::ByHand);
    }

    #[test]
    fn a_file_that_is_not_toml_is_not_overwritten() {
        let dir = std::env::temp_dir().join(format!("hyprshell-colors-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (real, link) = (dir.join("real.toml"), dir.join("link.toml"));
        for broken in ["[colors\n", "colors = 3\n"] {
            std::fs::write(&real, broken).unwrap();
            assert!(write_colors(&real, &Colors::default()).is_err());
            assert_eq!(std::fs::read_to_string(&real).unwrap(), broken);
        }

        // A stowed config is a symlink: the link stays, its target changes.
        std::fs::write(&real, FILE).unwrap();
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let night = Colors { mode: Mode::Night, ..Colors::default() };
        write_colors(&link, &night).unwrap();
        assert!(link.is_symlink());
        assert_eq!(Config::load(&real).unwrap().colors, night);

        let fresh = dir.join("new/hyprshell.toml");
        write_colors(&fresh, &night).unwrap();
        assert_eq!(Config::load(&fresh).unwrap().colors, night);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_pin_changes_its_line_in_the_local_file_and_nothing_else() {
        let write = |file: &str, tray: &[&str]| {
            let two = Two::new("pins", "[bar]\nworkspaces = 5\n", file);
            let look = Look { tray: tray.iter().map(|s| s.to_string()).collect(), ..Look::of(&two.load()) };
            write_look(&two.0, &look).unwrap();
            assert_eq!(Look::of(&two.load()), look);
            two.texts().1
        };
        let file = "# mine\n[bar]\ntray = [\"chat\"]  # the bar\nstep = 5\n";
        assert_eq!(write(file, &["chat", "mail"]), file.replace("[\"chat\"]", "[\"chat\", \"mail\"]"));
        assert_eq!(write(file, &[]), file.replace("[\"chat\"]", "[]"));
        assert_eq!(write(file, &["chat"]), file);
        let new = write("", &["mail"]);
        assert!(new.starts_with("# This machine's own") && new.ends_with("\n[bar]\ntray = [\"mail\"]\n"), "{new}");
        assert_eq!(write("", &[]), "");
        assert!(Config::parse("[bar]\ntray = [\"a\", \" \"]\n").is_err());
    }

    #[test]
    fn the_shell_writes_nothing_it_would_reject() {
        let two = Two::new("unwritten", "[bar]\nworkspaces = 5\n", "");
        let look = Look { tray: vec![String::new()], ..Look::of(&two.load()) };
        let problem = write_look(&two.0, &look).map_err(|e| e.to_string());
        assert!(problem.is_err_and(|e| e.contains("bar.tray")));
        assert_eq!(two.texts(), ("[bar]\nworkspaces = 5\n".into(), String::new()));
        // Without a config the local file would not count: an empty one is made.
        std::fs::remove_file(&two.0).unwrap();
        write_key(&two.0, "bar.step", "3").unwrap();
        assert_eq!((two.texts().0.as_str(), two.load().bar.step), ("", 3));
    }

    #[test]
    fn a_file_that_vanishes_leaves_the_config_that_runs() {
        let path = std::env::temp_dir().join(format!("hyprshell-gone-{}.toml", std::process::id()));
        std::fs::write(&path, "[apps]\nfollow = []\n").unwrap();
        let running = Config::again(&path, &Config::default()).unwrap();
        assert!(running.apps.follow.is_empty());
        std::fs::remove_file(&path).unwrap();
        assert!(Config::again(&path, &running).is_err(), "in the defaults every program follows");
        // There never was one: the defaults are what runs.
        assert_eq!(Config::again(&path, &Config::default()).unwrap(), Config::default());
    }

    /// With no other file below this one.
    fn wall_in(text: &str, wall: &Wall) -> Result<String, String> {
        edit_wall(text, &Config::parse(text).unwrap().wallpaper, wall)
    }

    fn switches_in(text: &str, look: &Look) -> Result<String, String> {
        edit_switches(text, &Look::of(&Config::parse(text).unwrap()), look)
    }

    /// A config and its local file in a folder of their own.
    struct Two(PathBuf);

    impl Two {
        fn new(name: &str, main: &str, local: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("hyprshell-two-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let two = Self(dir.join("hyprshell.toml"));
            std::fs::write(&two.0, main).unwrap();
            if !local.is_empty() {
                two.local(local);
            }
            two
        }

        fn local(&self, text: &str) {
            std::fs::write(local_path(&self.0), text).unwrap();
        }

        fn texts(&self) -> (String, String) {
            (std::fs::read_to_string(&self.0).unwrap(), std::fs::read_to_string(local_path(&self.0)).unwrap_or_default())
        }

        fn load(&self) -> Config {
            Config::load(&self.0).unwrap()
        }
    }

    impl Drop for Two {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(self.0.parent().unwrap());
        }
    }

    #[test]
    fn the_local_file_wins_and_what_the_user_wrote_there_never_gets_out() {
        let main = "[weather]\nplace = \"home\"\n[bar]\nworkspaces = 5\n";
        let two = Two::new("wins", main, "[weather]\nplace = \"atlantis\"\nat = [12.5, 7.25]\n[flash]\non = true\n");
        let c = two.load();
        assert_eq!((c.weather.place.as_str(), c.weather.at, c.bar.workspaces), ("atlantis", [12.5, 7.25], 5));
        let shown = c.shown();
        assert!(!shown.contains("atlantis") && !shown.contains("12.5") && shown.contains("at = \"private\"") && shown.contains("workspaces = 5") && shown.contains("on = true"), "{shown}");

        write_look(&two.0, &Look { bar_hides: !c.bar.autohide, ..Look::of(&c) }).unwrap();
        write_key(&two.0, "bar.step", "3").unwrap();
        assert_eq!(two.texts().0, main, "a click leaves the shared file alone");
        assert_eq!((two.load().bar.autohide, two.load().bar.step), (!c.bar.autohide, 3));

        for (bad, why) in [("[weather]\nplce = \"a\"\n", "plce"), ("[bar]\nworkspaces = 0\n", "bar.workspaces")] {
            two.local(bad);
            let said = Config::load(&two.0).unwrap_err().to_string();
            assert!(said.contains(why) && said.starts_with(local_path(&two.0).to_str().unwrap()), "{said}");
        }
    }

    #[test]
    fn colors_in_use_are_local_and_presets_are_shared() {
        let main = "[colors] # shared\nmode = \"night\"\naccent = \"#222222\"\napply = \"true\"\n[wallpaper]\nshow = \"swirl\"\n[wallpaper.on]\nDP-2 = \"swirl\"\n";
        let two = Two::new("colors", main, "");
        let before = Look::of(&two.load());
        write_look(&two.0, &before).unwrap();
        assert_eq!(two.texts(), (main.into(), String::new()), "right already");

        let mut look = before.clone();
        look.colors.accent = Some(Rgba::parse_hex("#333333").unwrap());
        write_look(&two.0, &look).unwrap();
        assert_eq!((two.texts().0.as_str(), Look::of(&two.load())), (main, look.clone()));

        // The design's own again, though the shared file has a color and an output.
        for mode in [Mode::Night, Mode::Day] {
            look.colors = Colors { mode, apply: "true".into(), ..Colors::default() };
            look.wallpaper.on.clear();
            write_look(&two.0, &look).unwrap();
            assert_eq!((two.texts().0.as_str(), Look::of(&two.load())), (main, look.clone()));
            let _ = std::fs::remove_file(local_path(&two.0));
        }

        look.colors.preset = vec![Preset { name: "sea".into(), swirl: None, text: None, accent: Some(Rgba::parse_hex("#123456").unwrap()), ground: None }];
        write_look(&two.0, &look).unwrap();
        let (shared, local) = two.texts();
        assert!(shared.starts_with(main) && shared.contains("sea") && !local.contains("preset"), "{shared}\n{local}");
        assert_eq!(Look::of(&two.load()), look);
    }

    #[test]
    fn a_file_the_shell_rejects_is_not_written() {
        let path = std::env::temp_dir().join(format!("hyprshell-rejected-{}.toml", std::process::id()));
        let look = Look::of(&Config { colors: Colors { mode: Mode::Night, ..Colors::default() }, ..Config::default() });
        for problem in ["[bar]\nworkspcaes = 5\n", "[bar]\nworkspaces = 0\n"] {
            let file = format!("[colors]\naccent = \"#222222\"\n{problem}");
            std::fs::write(&path, &file).unwrap();
            let done = write_look(&path, &look);
            assert_eq!(std::fs::read_to_string(&path).unwrap(), file);
            assert!(done.is_err());
        }
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn presets_parse_and_are_checked_like_the_colors() {
        let c = Config::parse("[[colors.preset]]\nname = \"sea\"\naccent = \"#123456\"\n").unwrap().colors;
        assert_eq!(c.preset, [Preset { name: "sea".into(), swirl: None, text: None, accent: Some(hex("#123456")), ground: None }]);
        let problems = |text: &str| match Config::parse(text) {
            Err(ParseError::Invalid(p)) => p,
            other => panic!("{other:?}"),
        };
        for (bad, says) in [
            ("[[colors.preset]]\nname = \" \"\n", "name"),
            ("[[colors.preset]]\nname = \"a\\nb\"\n", "name"),
            ("[[colors.preset]]\nname = \"free\"\n", "name"),
            ("[[colors.preset]]\nname = \"a\"\n[[colors.preset]]\nname = \"a\"\n", "twice"),
            ("[[colors.preset]]\nname = \"a\"\ntext = \"#15101A80\"\n", "opaque"),
        ] {
            let p = problems(bad);
            assert!(p.len() == 1 && p[0].starts_with("colors.preset") && p[0].contains(says), "{p:?}");
        }
        let many: String = (0..=PRESETS).map(|n| format!("[[colors.preset]]\nname = \"{n}\"\n")).collect();
        assert_eq!(problems(&many).len(), 1);
        assert!(Config::parse("[[colors.preset]]\naccent = \"#123456\"\n").is_err(), "it needs a name");
        assert!(Config::parse("[[colors.preset]]\nname = \"a\"\nmode = \"day\"\n").is_err());
    }

    #[test]
    fn a_saved_preset_is_the_current_colors_and_editing_leaves_it_alone() {
        let mut c = Colors { mode: Mode::Night, ..Colors::default() };
        assert_eq!((c.preset_in_use(), c.can_save()), ("default", false), "the design's colors are there already");
        c.save_preset();
        assert!(c.preset.is_empty());
        c.accent = Some(hex("#123456"));
        assert_eq!((c.preset_in_use(), c.can_save()), ("free", true));
        c.save_preset();
        assert_eq!((c.preset_in_use(), c.can_save()), ("preset 1", false));
        let kept = Preset { name: "preset 1".into(), swirl: None, text: None, accent: Some(hex("#123456")), ground: None };
        assert_eq!(c.preset, [kept.clone()], "what is the design's stays the design's, by day and at night");
        c.save_preset();
        assert_eq!(c.preset.len(), 1, "once is enough");
        c.accent = Some(hex("#654321"));
        assert_eq!((c.preset_in_use(), &c.preset[..]), ("free", &[kept.clone()][..]));
        (c.mode, c.from_picture) = (Mode::Day, true);
        c.wear(kept.own());
        assert_eq!((c.preset_in_use(), c.mode, c.from_picture), ("preset 1", Mode::Day, false), "day or night is no part of it");
    }

    #[test]
    fn the_smallest_free_number_names_a_preset_until_there_are_enough() {
        let named = |name: &str, accent: &str| Preset { name: name.into(), swirl: None, text: None, accent: Some(hex(accent)), ground: None };
        let preset = vec![named("preset 1", "#000001"), named("sea", "#000002"), named("preset 3", "#000003")];
        let mut c = Colors { preset, ..Colors::default() };
        for n in 4..=PRESETS {
            c.text = Some(hex(&format!("#0000{n:02}")));
            c.save_preset();
        }
        let names: Vec<_> = c.preset.iter().map(|p| p.name.as_str()).collect();
        assert_eq!((names[3], names[4], names.len()), ("preset 2", "preset 4", PRESETS));
        c.text = Some(hex("#abcdef"));
        assert!(!c.can_save());
        c.save_preset();
        assert_eq!(c.preset.len(), PRESETS);
    }

    #[test]
    fn a_new_preset_goes_to_the_end_and_touches_nothing_else() {
        let kept = |name: &str, accent: &str| Preset { name: name.into(), swirl: None, text: None, accent: Some(hex(accent)), ground: None };
        let mut c = Config::parse(FILE).unwrap().colors;
        c.preset.push(Preset { swirl: Some([hex("#abcdef"); 4]), ..kept("preset 1", "#222222") });
        let one = edit_colors(FILE, &c).unwrap();
        let first = "\n[[colors.preset]]\nname = \"preset 1\"\nswirl = [\"#ABCDEF\", \"#ABCDEF\", \"#ABCDEF\", \"#ABCDEF\"]\naccent = \"#222222\"\n";
        assert_eq!(one, format!("{FILE}{first}"));
        assert_eq!(edit_colors(&one, &c).unwrap(), one);
        c.preset.push(kept("preset 2", "#333333"));
        let two = edit_colors(&one, &c).unwrap();
        assert_eq!(two, format!("{one}\n[[colors.preset]]\nname = \"preset 2\"\naccent = \"#333333\"\n"));
        // The colors above change without them.
        c.accent = None;
        assert_eq!(edit_colors(&two, &c).unwrap(), two.replacen("accent = \"#222222\"\n", "", 1));
        // One the shell has not heard of yet is the user's.
        assert_eq!(edit_colors(&two, &Config::parse(FILE).unwrap().colors).unwrap(), two);
    }

    #[test]
    fn a_preset_fits_every_way_to_write_the_section() {
        let new = Preset { name: "preset 1".into(), swirl: Some([hex("#abcdef"); 4]), text: None, accent: Some(hex("#222222")), ground: None };
        for file in [
            "",
            "[bar]\nworkspaces = 5",
            "[bar]\nworkspaces = 5\n\n# the end\n",
            "[colors]\r\nmode = \"night\"\r\n",
            "colors = { mode = \"night\" }\n[bar]\n",
            "colors = { preset = [{ name = \"a\" }] }\n",
            "colors.mode = \"night\"\n[bar]\n",
            "[colors]\npreset = [\n  { name = \"a\" }, # mine\n]\n[bar]\n",
            "[colors]\npreset = []\n",
            "[[colors.preset]]\nname = \"a\" # mine\n\n# bar\n[bar]\n",
        ] {
            let mut want = Config::parse(file).unwrap();
            want.colors.preset.push(new.clone());
            want.colors.text = Some(hex("#010203"));
            let text = edit_colors(file, &want.colors).unwrap();
            assert_eq!(Config::parse(&text).unwrap_or_else(|e| panic!("{e} in\n{text}")), want, "{text}");
            assert!(!file.contains("# mine") || text.contains("# mine"), "{text}");
        }
    }

    fn both(day: &str, night: &str) -> Ground {
        Ground::Each { day: Some(hex(day)), night: Some(hex(night)) }
    }

    #[test]
    fn a_ground_is_one_color_or_one_for_each_mode() {
        let ground = |text: &str| Config::parse(text).map(|c| c.colors.ground.unwrap());
        assert_eq!(ground("[colors]\nground = \"#000000\"\n").unwrap(), Ground::One(hex("#000000")));
        for file in [
            "[colors]\nground = { day = \"#F4E8E8\", night = \"#1A0505\" }\n",
            "[colors.ground]\nday = \"#F4E8E8\"\nnight = \"#1A0505\"\n",
            "[colors]\nground.day = \"#F4E8E8\"\nground.night = \"#1A0505\"\n",
        ] {
            assert_eq!(ground(file).unwrap(), both("#F4E8E8", "#1A0505"), "{file}");
        }
        let preset = Config::parse("[[colors.preset]]\nname = \"a\"\nground = { night = \"#1A0505\" }\n").unwrap();
        assert_eq!(preset.colors.preset[0].ground, Some(Ground::Each { day: None, night: Some(hex("#1A0505")) }));
        assert_eq!(Config::parse(&toml::to_string(&preset).unwrap()).unwrap(), preset);
        for (bad, says) in [
            ("[colors]\nground = { dya = \"#F4E8E8\" }\n", "unknown field `dya`"),
            ("[colors]\nground = 5\n", "expected a color such as"),
            ("[colors]\nground = \"red\"\n", "#RRGGBB"),
            ("[colors]\nground = { day = \"red\" }\n", "#RRGGBB"),
            ("[colors]\nground = \"#00000080\"\n", "colors.ground must be opaque"),
            ("[colors]\nground = { night = \"#00000080\" }\n", "colors.ground.night must be opaque"),
        ] {
            let said = Config::parse(bad).unwrap_err().to_string();
            assert!(said.contains(says), "{said}");
        }
    }

    #[test]
    fn a_ground_changes_its_spelling_and_the_comments_stay() {
        let files = [
            "# mine\n[colors]\nmode = \"day\" # day\n# end\n\n# bar\n[bar]\nworkspaces = 5\n",
            "# mine\n[colors]\n# above\nground = \"#000000\"\n# end\n",
            "# mine\n[colors]\nground = { day = \"#111111\", night = \"#222222\" }\n# end\n[bar]\n",
            "# mine\n[colors]\nmode = \"day\"\n# above\n\n[colors.ground]\nday = \"#111111\"\nnight = \"#222222\"\n# end\n\n# bar\n[bar]\n",
            "# mine\n[colors.ground]\nnight = \"#222222\"\n\n# end\n[[colors.preset]]\nname = \"a\" # a\n",
            "# mine\n[colors]\nground.day = \"#111111\"\nground.night = \"#222222\"\ntext = \"#333333\" # text\n# end\n",
            "# mine\ncolors.ground.day = \"#111111\"\n# end\n[bar]\n",
            "# mine\ncolors = { ground = { day = \"#111111\" } }\n# end\n",
        ];
        let one = |day, night| Some(Ground::Each { day, night });
        for file in files {
            let before = Config::parse(file).unwrap();
            assert_eq!(edit_colors(file, &before.colors).unwrap(), file, "right already");
            for ground in [None, Some(Ground::One(hex("#ABCDEF"))), Some(both("#ABCDEF", "#FEDCBA")), one(Some(hex("#ABCDEF")), None), one(None, None)] {
                let want = Colors { ground, ..before.colors.clone() };
                let text = edit_colors(file, &want).unwrap();
                let after = Config::parse(&text).unwrap_or_else(|e| panic!("{e} in\n{text}"));
                assert_eq!(after, Config { colors: want, ..before.clone() }, "{text}");
                for comment in ["# mine", "# day", "# above", "# end", "# bar", "# a", "# text"] {
                    assert_eq!(file.contains(comment), text.contains(comment), "{comment} in\n{text}");
                }
            }
        }
        // A remark on the line of a side stays while the side does.
        let file = "[colors.ground]\nday = \"#111111\" # paper\nnight = \"#222222\" # ink\n";
        let set = |ground| edit_colors(file, &Colors { ground, ..Colors::default() }).unwrap();
        assert_eq!(set(Some(both("#ABCDEF", "#222222"))), file.replace("#111111", "#ABCDEF"));
        assert_eq!(set(one(None, Some(hex("#222222")))), file.replace("day = \"#111111\" # paper\n", ""));
        assert_eq!(set(None), "");
    }

    const PRESET_FILES: [&str; 6] = [
        "# mine\n[colors]\nmode = \"day\" # day\n# one\n[[colors.preset]]\nname = \"a\" # a\n\n# two\n[[colors.preset]]\nname = \"b\"\naccent = \"#123456\"\n# three\n\n[[colors.preset]]\nname = \"c\" # c\n\n# bar\n[bar]\nworkspaces = 5\n",
        "[[colors.preset]]\nname = \"b\"\n[bar] # mine\nworkspaces = 5\n[colors.preset.ground]\nday = \"#111111\"\n# three\n[[colors.preset]]\nname = \"c\"\n",
        "[colors]\npreset = [\n  { name = \"a\" }, # a\n  { name = \"b\", ground = { day = \"#111111\" } },\n  # three\n  { name = \"c\" } # c\n]\n# end\n",
        "[colors]\npreset = [{ name = \"a\" }, { accent = \"#123456\", name = 'b' }] # end\n",
        "colors = { preset = [{ name = \"b\" }], mode = \"night\" } # end\n",
        "colors.preset = [{ name = \"b\" }, { name = \"c\" }] # end\n",
    ];

    #[test]
    fn a_preset_is_deleted_by_its_name_and_nothing_else_goes() {
        for file in PRESET_FILES {
            let mut want = Config::parse(file).unwrap();
            want.colors.preset.retain(|p| p.name != "b");
            let text = preset_gone(file, "b").unwrap();
            assert_eq!(Config::parse(&text).unwrap_or_else(|e| panic!("{e} in\n{text}")), want, "{text}");
            for comment in ["# mine", "# day", "# one", "# a", "# two", "# three", "# c", "# bar", "# end"] {
                assert_eq!(file.contains(comment), text.contains(comment), "{comment} in\n{text}");
            }
            assert!(preset_gone(&text, "b").unwrap_err().contains("\"b\""));
        }
        assert!(preset_gone("", "b").is_err());
        // Saved and deleted again, the file is what it was.
        let mut c = Config::parse(FILE).unwrap().colors;
        c.preset.push(Preset { name: "b".into(), swirl: None, text: None, accent: None, ground: Some(both("#111111", "#222222")) });
        let kept = edit_colors(FILE, &c).unwrap();
        assert!(kept.ends_with("\nground = { day = \"#111111\", night = \"#222222\" }\n"), "{kept}");
        assert_eq!(preset_gone(&kept, "b").unwrap(), FILE);
    }

    #[test]
    fn a_preset_is_renamed_in_its_place() {
        for file in PRESET_FILES {
            let mut want = Config::parse(file).unwrap();
            want.colors.preset.iter_mut().filter(|p| p.name == "b").for_each(|p| p.name = "my \"red\"".into());
            let text = preset_named(file, "b", " my \"red\" ").unwrap();
            assert_eq!(Config::parse(&text).unwrap_or_else(|e| panic!("{e} in\n{text}")), want, "{text}");
            assert_eq!(text.lines().count(), file.lines().count());
            assert_eq!(text.lines().zip(file.lines()).filter(|(a, b)| a != b).count(), 1);
        }
    }

    #[test]
    fn a_preset_in_the_file_changes_only_to_what_the_shell_accepts() {
        let path = std::env::temp_dir().join(format!("hyprshell-presets-{}.toml", std::process::id()));
        std::fs::write(&path, PRESET_FILES[0]).unwrap();
        for to in ["", "  ", "a", "default", "free", "x\ny"] {
            assert!(rename_preset(&path, "b", to).is_err(), "{to:?}");
        }
        assert!(rename_preset(&path, "nobody", "d").is_err() && delete_preset(&path, "nobody").is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), PRESET_FILES[0]);
        // An edit by hand that the shell has not read yet survives both.
        std::fs::write(&path, PRESET_FILES[0].replace("#123456", "#654321")).unwrap();
        rename_preset(&path, "b", "red").unwrap();
        delete_preset(&path, "a").unwrap();
        let c = Config::load(&path).unwrap().colors;
        assert_eq!(c.preset.iter().map(|p| (p.name.as_str(), p.accent)).collect::<Vec<_>>(), [("red", Some(hex("#654321"))), ("c", None)]);
        std::fs::remove_file(&path).unwrap();
    }
}

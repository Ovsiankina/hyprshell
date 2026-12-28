//! Everything the shell knows, in one plain struct. Events mutate it; the
//! view-model is derived from it. No I/O here.

use crate::clock::ClockTime;
use crate::config::Config;
use crate::hypr;
use crate::view::ViewModel;
use std::collections::BTreeMap;
use std::time::Duration;

#[derive(Clone, PartialEq, Debug)]
pub struct State {
    pub config: Config,
    /// The last config load error, shown in logs; the last good config stays
    /// in `config` so a typo never blanks the screen.
    pub config_error: Option<String>,
    pub hypr: hypr::Defaults,
    /// `hyprshellctl toggle` flips this.
    pub visible: bool,
    /// Wall-clock time as of the last tick, truncated to the tick granularity.
    pub time: ClockTime,
    /// Time as of the tick before, where an eased hand movement starts.
    pub prev_time: ClockTime,
    /// Easing progress from `prev_time` to `time`, `0.0..=1.0`. Jumps straight
    /// to `1.0` when `clock.animation` is off.
    pub ease: f32,
    /// Incremented by every tick; frames from an older burst are ignored.
    pub ease_generation: u64,
    /// Time since the shell started, as of the last paint tick. It stands
    /// still while nothing is painted and catches up on the next tick.
    pub paint: Duration,
    /// Connected outputs by Wayland output name (matches Hyprland's monitor
    /// name). Fed by the compositor, not by Hyprland events.
    pub monitors: BTreeMap<String, MonitorState>,
    /// The test field of step 1, while it is open.
    pub field: Option<Field>,
}

/// A text field that holds the keyboard.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Field {
    /// The monitor it opened on.
    pub output: String,
    pub text: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct MonitorState {
    /// Logical size of the output.
    pub size: (u32, u32),
    /// The monitor's active workspace holds a fullscreen window: the clock is
    /// covered, so its second hand stops.
    pub fullscreen: bool,
}

impl State {
    pub fn new(config: Config, hypr: hypr::Defaults, time: ClockTime) -> Self {
        Self {
            config,
            config_error: None,
            hypr,
            visible: true,
            time,
            prev_time: time,
            ease: 1.0,
            ease_generation: 0,
            paint: Duration::ZERO,
            monitors: BTreeMap::new(),
            field: None,
        }
    }

    /// Also called when a known monitor changes its mode or scale.
    pub fn monitor_added(&mut self, name: &str, size: (u32, u32)) {
        self.monitors.entry(name.to_string()).or_default().size = size;
    }

    pub fn monitor_removed(&mut self, name: &str) {
        self.monitors.remove(name);
        if self.field.as_ref().is_some_and(|f| f.output == name) {
            self.field = None;
        }
    }

    /// Open the field on a monitor, empty. An unknown monitor gets none.
    pub fn open_field(&mut self, output: &str) {
        self.field = self
            .monitors
            .contains_key(output)
            .then(|| Field { output: output.to_string(), text: String::new() });
    }

    pub fn close_field(&mut self) {
        self.field = None;
    }

    pub fn field_input(&mut self, text: &str) {
        if let Some(field) = &mut self.field {
            field.text = text.to_string();
        }
    }

    /// Replace the fullscreen flags from a fresh Hyprland query.
    pub fn set_fullscreen_monitors(&mut self, fullscreen: &[String]) {
        for (name, m) in &mut self.monitors {
            m.fullscreen = fullscreen.iter().any(|f| f == name);
        }
    }

    pub fn set_config(&mut self, result: Result<Config, String>) {
        match result {
            Ok(config) => {
                self.config = config;
                self.config_error = None;
            }
            Err(e) => self.config_error = Some(e),
        }
    }

    pub fn tick(&mut self, now: ClockTime) {
        self.prev_time = self.time;
        self.time = ClockTime { nanos: 0, ..now };
        self.ease = if self.config.clock.animation { 0.0 } else { 1.0 };
        self.ease_generation += 1;
    }

    /// Jump straight to `now` with no easing: used when the surfaces reappear,
    /// where sweeping from the time they were hidden would be wrong.
    pub fn snap(&mut self, now: ClockTime) {
        self.time = ClockTime { nanos: 0, ..now };
        self.prev_time = self.time;
        self.ease = 1.0;
        self.ease_generation += 1;
    }

    /// Whether the last tick started an eased movement that needs frames.
    pub fn easing(&self) -> bool {
        self.ease < 1.0
    }

    /// Apply one frame of a burst. A frame from an earlier burst (older
    /// generation) is dropped so two bursts can never fight.
    pub fn set_ease(&mut self, generation: u64, progress: f32) {
        if generation == self.ease_generation {
            self.ease = progress.clamp(0.0, 1.0);
        }
    }

    pub fn toggle(&mut self) {
        self.visible = !self.visible;
        // Whatever held the keyboard lets go and does not come back by itself.
        self.field = None;
    }

    pub fn view_model(&self) -> ViewModel {
        ViewModel::derive(self)
    }
}

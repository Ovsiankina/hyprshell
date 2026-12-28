//! The view-model: plain data derived from `State`, compared with `PartialEq`
//! before anything touches the GPU. Hyprland options are folded in here as
//! defaults; config values always win.

use crate::clock::{Angles, ClockTime};
use crate::color::Rgba;
use crate::config::{Anchor, Hand, Mode, SwirlMode};
use crate::state::State;
use crate::theme::{self, Palette};
use std::collections::BTreeMap;

#[derive(Clone, PartialEq, Debug)]
pub struct ViewModel {
    /// Surfaces that should exist, by monitor name. Empty while hidden.
    pub surfaces: BTreeMap<String, ClockView>,
    pub tick: TickRate,
    /// Step 0 test surfaces, by monitor name. Empty while hidden.
    pub sheets: BTreeMap<String, SheetView>,
    /// Frames per second of the paint timer. `None` means no timer at all.
    pub paint: Option<u32>,
    /// The test field of step 1, on one monitor, while it is open.
    pub field: Option<FieldView>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct FieldView {
    pub output: String,
    pub palette: Palette,
    pub text: String,
}

/// The test surface of step 0: the sheet and the paint.
#[derive(Clone, PartialEq, Debug)]
pub struct SheetView {
    pub palette: Palette,
    pub swirl: SwirlMode,
    /// Paint time times speed, wrapped on a whole period of the pattern.
    /// Each window adds its own seed.
    pub phase: f32,
    /// Logical size of the output.
    pub output: (u32, u32),
}

/// Phase per second of paint time.
pub const PAINT_SPEED: f64 = 0.32;
/// The pattern repeats exactly after this much phase: both of its time terms
/// (0.131 and 0.113 of twice the phase) have made whole turns. Wrapping here
/// keeps the phase small enough for an `f32` however long the shell runs.
pub const PAINT_PERIOD: f64 = 1000.0 * std::f64::consts::PI;

/// How often the state must be re-derived. `Off` means no timer at all.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum TickRate {
    Off,
    /// One tick per wall-clock minute, on the minute.
    Minute,
    /// One tick per wall-clock second, on the second.
    Second,
}

#[derive(Clone, PartialEq, Debug)]
pub struct ClockView {
    pub size: u32,
    pub anchor: Anchor,
    pub margin: u32,
    pub face: FaceView,
    pub hour: HandView,
    pub minute: HandView,
    /// `None` when seconds are off or the monitor is covered by a fullscreen
    /// window.
    pub second: Option<HandView>,
    pub animate: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct FaceView {
    pub color: Rgba,
    pub border_color: Rgba,
    pub border_width: f32,
    /// Corner radius in logical pixels, already clamped to `size / 2`.
    pub rounding: f32,
}

#[derive(Clone, PartialEq, Debug)]
pub struct HandView {
    /// Radians clockwise from 12 o'clock.
    pub angle: f32,
    /// Fraction of the face radius.
    pub length: f32,
    /// Logical pixels.
    pub width: f32,
    pub color: Rgba,
}

impl HandView {
    fn new(hand: &Hand, angle: f32) -> Self {
        Self { angle, length: hand.length, width: hand.width, color: hand.color }
    }
}

/// Used when neither the config nor Hyprland provides a value.
const FALLBACK_BORDER: Rgba = Rgba::new(0.57, 0.57, 0.57, 1.0);
const FALLBACK_BORDER_WIDTH: u32 = 2;

impl ViewModel {
    pub fn derive(state: &State) -> Self {
        let c = &state.config.clock;
        let mut surfaces = BTreeMap::new();
        let mut any_seconds = false;

        if state.visible {
            for (name, monitor) in &state.monitors {
                let show_second = c.show_seconds && !monitor.fullscreen;
                any_seconds |= show_second;
                // A monitor without a second hand must not change every second.
                let minute_only = |t: ClockTime| ClockTime { second: 0, nanos: 0, ..t };
                let (time, prev) = if show_second {
                    (state.time, state.prev_time)
                } else {
                    (minute_only(state.time), minute_only(state.prev_time))
                };
                let angles = Angles::at(time).eased_from(Angles::at(prev), state.ease);
                let half = (c.size / 2) as f32;
                let rounding = c
                    .face
                    .rounding
                    .or(state.hypr.rounding)
                    .map(|r| (r as f32).min(half))
                    .unwrap_or(half);
                surfaces.insert(
                    name.clone(),
                    ClockView {
                        size: c.size,
                        anchor: c.position,
                        margin: c.margin,
                        face: FaceView {
                            color: c.face.color,
                            border_color: c.face.border_color.or(state.hypr.active_border).unwrap_or(FALLBACK_BORDER),
                            border_width: c
                                .face
                                .border_width
                                .or(state.hypr.border_size)
                                .unwrap_or(FALLBACK_BORDER_WIDTH) as f32,
                            rounding,
                        },
                        hour: HandView::new(&c.hands.hour, angles.hour),
                        minute: HandView::new(&c.hands.minute, angles.minute),
                        second: show_second.then(|| HandView::new(&c.hands.second, angles.second)),
                        animate: c.animation,
                    },
                );
            }
        }

        let palette = match state.config.colors.mode {
            Mode::Day => theme::DAY,
            Mode::Night => theme::NIGHT,
        };
        let mut sheets = BTreeMap::new();
        if state.visible {
            let phase = ((state.paint.as_secs_f64() * PAINT_SPEED) % PAINT_PERIOD) as f32;
            for (name, monitor) in &state.monitors {
                sheets.insert(
                    name.clone(),
                    SheetView {
                        palette: palette.clone(),
                        swirl: state.config.swirl.mode,
                        phase,
                        output: monitor.size,
                    },
                );
            }
        }
        let fps = state.config.swirl.fps;
        let paint = match state.config.swirl.mode {
            _ if sheets.is_empty() => None,
            SwirlMode::Panel => Some(fps),
            SwirlMode::Screen => Some((fps / 2).max(1)),
            SwirlMode::Still => None,
        };

        let tick = if surfaces.is_empty() {
            TickRate::Off
        } else if any_seconds {
            TickRate::Second
        } else {
            TickRate::Minute
        };
        let field = state.field.as_ref().filter(|_| state.visible).map(|f| FieldView {
            output: f.output.clone(),
            palette: palette.clone(),
            text: f.text.clone(),
        });
        Self { surfaces, tick, sheets, paint, field }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::hypr::Defaults;
    use std::time::Duration;

    fn state() -> State {
        let hypr = Defaults {
            active_border: Some(Rgba::from_rgba8(0x91, 0x91, 0x91, 0x77)),
            border_size: Some(1),
            rounding: Some(18),
        };
        let mut s = State::new(Config::default(), hypr, ClockTime::hms(10, 9, 30));
        s.monitor_added("DP-2", (2560, 1440));
        s.monitor_added("DP-3", (3440, 1440));
        s
    }

    #[test]
    fn hyprland_options_are_defaults_and_config_wins() {
        let s = state();
        let vm = s.view_model();
        let dp2 = &vm.surfaces["DP-2"];
        assert_eq!(dp2.face.border_color, Rgba::from_rgba8(0x91, 0x91, 0x91, 0x77));
        assert_eq!(dp2.face.border_width, 1.0);
        assert_eq!(dp2.face.rounding, 18.0);
        assert_eq!(vm.tick, TickRate::Second);

        let mut s = s;
        s.config.clock.face.border_width = Some(4);
        s.config.clock.face.border_color = Some(Rgba::from_rgba8(1, 2, 3, 255));
        s.config.clock.face.rounding = Some(1000);
        let dp2 = &s.view_model().surfaces["DP-2"];
        assert_eq!(dp2.face.border_width, 4.0);
        assert_eq!(dp2.face.border_color, Rgba::from_rgba8(1, 2, 3, 255));
        assert_eq!(dp2.face.rounding, 110.0, "rounding clamps to half the size");
    }

    #[test]
    fn no_hyprland_no_config_falls_back_to_circle() {
        let mut s = state();
        s.hypr = Defaults::default();
        let dp2 = &s.view_model().surfaces["DP-2"];
        assert_eq!(dp2.face.rounding, 110.0);
        assert_eq!(dp2.face.border_width, 2.0);
    }

    #[test]
    fn fullscreen_monitor_drops_second_hand_and_stays_stable_across_seconds() {
        let mut s = state();
        s.set_fullscreen_monitors(&["DP-2".to_string()]);
        let before = s.view_model();
        assert!(before.surfaces["DP-2"].second.is_none());
        assert!(before.surfaces["DP-3"].second.is_some());
        assert_eq!(before.tick, TickRate::Second, "DP-3 still needs seconds");

        s.tick(ClockTime::hms(10, 9, 31));
        let after = s.view_model();
        assert_eq!(before.surfaces["DP-2"], after.surfaces["DP-2"], "covered clock must not redraw");
        assert_ne!(before.surfaces["DP-3"], after.surfaces["DP-3"]);

        s.set_fullscreen_monitors(&["DP-2".to_string(), "DP-3".to_string()]);
        assert_eq!(s.view_model().tick, TickRate::Minute);
    }

    #[test]
    fn seconds_off_means_minute_ticks_and_minute_granularity() {
        let mut s = state();
        s.config.clock.show_seconds = false;
        let a = s.view_model();
        assert_eq!(a.tick, TickRate::Minute);
        s.tick(ClockTime::hms(10, 9, 45));
        assert_eq!(a, s.view_model());
        s.tick(ClockTime::hms(10, 10, 0));
        assert_ne!(a, s.view_model());
    }

    #[test]
    fn hidden_means_no_surfaces_and_no_timer() {
        let mut s = state();
        s.toggle();
        let vm = s.view_model();
        assert!(vm.surfaces.is_empty());
        assert_eq!(vm.tick, TickRate::Off);
        s.toggle();
        assert_eq!(s.view_model().surfaces.len(), 2);
    }

    #[test]
    fn easing_only_moves_when_animation_is_on() {
        let mut s = state();
        s.config.clock.animation = false;
        s.tick(ClockTime::hms(10, 9, 31));
        assert!(!s.easing());
        let jumped = s.view_model();
        assert_eq!(jumped.surfaces["DP-2"].second.as_ref().unwrap().angle, Angles::at(ClockTime::hms(10, 9, 31)).second);

        s.config.clock.animation = true;
        s.tick(ClockTime::hms(10, 9, 32));
        assert!(s.easing());
        let start = s.view_model();
        assert_eq!(start.surfaces["DP-2"].second.as_ref().unwrap().angle, Angles::at(ClockTime::hms(10, 9, 31)).second);
        let generation = s.ease_generation;
        s.set_ease(generation - 1, 0.9);
        assert_eq!(start, s.view_model(), "a frame from an older burst is ignored");
        s.set_ease(generation, 0.5);
        let mid = s.view_model();
        assert_ne!(start, mid);
        s.set_ease(generation, 1.0);
        assert_eq!(s.view_model().surfaces["DP-2"].second.as_ref().unwrap().angle, Angles::at(ClockTime::hms(10, 9, 32)).second);
    }

    #[test]
    fn snap_never_eases() {
        let mut s = state();
        s.config.clock.animation = true;
        s.snap(ClockTime::hms(11, 0, 0));
        assert!(!s.easing());
        assert_eq!(s.view_model().surfaces["DP-2"].hour.angle, Angles::at(ClockTime::hms(11, 0, 0)).hour);
    }

    #[test]
    fn covered_monitor_does_not_change_while_easing_seconds() {
        let mut s = state();
        s.config.clock.animation = true;
        s.set_fullscreen_monitors(&["DP-2".to_string()]);
        s.tick(ClockTime::hms(10, 9, 32));
        let a = s.view_model();
        s.set_ease(s.ease_generation, 0.5);
        let b = s.view_model();
        assert_eq!(a.surfaces["DP-2"], b.surfaces["DP-2"]);
        assert_ne!(a.surfaces["DP-3"], b.surfaces["DP-3"]);
    }

    #[test]
    fn every_monitor_gets_a_sheet_in_the_palette_of_the_mode() {
        let mut s = state();
        let vm = s.view_model();
        assert_eq!(vm.sheets.keys().collect::<Vec<_>>(), vec!["DP-2", "DP-3"]);
        assert_eq!(vm.sheets["DP-2"].palette, theme::DAY);
        assert_eq!(vm.sheets["DP-3"].output, (3440, 1440));
        s.config.colors.mode = Mode::Night;
        assert_eq!(s.view_model().sheets["DP-2"].palette, theme::NIGHT);
        s.toggle();
        let hidden = s.view_model();
        assert!(hidden.sheets.is_empty());
        assert_eq!(hidden.paint, None, "nothing to paint, no timer");
    }

    #[test]
    fn paint_timer_follows_the_swirl_mode() {
        let mut s = state();
        assert_eq!(s.view_model().paint, Some(24));
        s.config.swirl.mode = SwirlMode::Screen;
        assert_eq!(s.view_model().paint, Some(12), "screen mode paints at half the rate");
        s.config.swirl.fps = 1;
        assert_eq!(s.view_model().paint, Some(1));
        s.config.swirl.mode = SwirlMode::Still;
        assert_eq!(s.view_model().paint, None, "still means one frame, then nothing");
    }

    #[test]
    fn paint_time_moves_the_phase_and_wraps_on_a_whole_period() {
        let mut s = state();
        let phase = |s: &State| s.view_model().sheets["DP-2"].phase;
        let start = phase(&s);
        s.paint = Duration::from_secs(1);
        assert!((phase(&s) - start - 0.32).abs() < 1e-5);
        // One whole period of the pattern later, the picture is the same.
        s.paint = Duration::from_secs_f64(1.0 + PAINT_PERIOD / PAINT_SPEED);
        assert!((phase(&s) - start - 0.32).abs() < 1e-3);
        // Both time terms of swirl.wgsl (0.131 and 0.113 of twice the phase) are whole turns.
        for k in [0.131, 0.113] {
            let turns = k * 2.0 * PAINT_PERIOD / std::f64::consts::TAU;
            assert!((turns - turns.round()).abs() < 1e-9, "{turns}");
        }
    }

    #[test]
    fn removed_monitor_disappears() {
        let mut s = state();
        s.monitor_removed("DP-3");
        assert_eq!(s.view_model().surfaces.keys().collect::<Vec<_>>(), vec!["DP-2"]);
    }

    #[test]
    fn the_field_opens_on_one_monitor_and_carries_its_text() {
        let mut s = state();
        assert_eq!(s.view_model().field, None);
        s.open_field("DP-3");
        s.field_input("héllo");
        let field = s.view_model().field.expect("field is open");
        assert_eq!(field.output, "DP-3");
        assert_eq!(field.text, "héllo");
        assert_eq!(field.palette, theme::DAY);
        s.close_field();
        assert_eq!(s.view_model().field, None);
    }

    #[test]
    fn the_field_goes_with_its_monitor_and_with_hiding() {
        let mut s = state();
        s.open_field("HDMI-9");
        assert_eq!(s.field, None, "an unknown monitor gets no field");
        s.open_field("DP-3");
        s.monitor_removed("DP-3");
        assert_eq!(s.field, None);
        s.monitor_added("DP-3", (3440, 1440));
        s.open_field("DP-3");
        s.toggle();
        assert_eq!(s.view_model().field, None);
        s.toggle();
        assert_eq!(s.view_model().field, None, "it does not come back by itself");
    }
}

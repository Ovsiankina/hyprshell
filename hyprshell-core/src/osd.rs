//! The volume and light keys, and the wheel on the bar and in the corners;
//! and what a popup would say about them ([`Osd`]).
//!
//! Hold a key and it repeats faster than a monitor or the sound server
//! answers. So only the first press reads what is true now; the next ones
//! count on from what was asked for last.

use crate::control::{Audio, Light, Night, Write, light::Via};
use crate::controls::{Line, Order, Slider};
use crate::state::State;
use std::time::Duration;

/// What the wheel is over: a side of the bar or a corner, or the workspaces.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Left,
    Centre,
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Turn {
    Up,
    Down,
}

/// What a key asks for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Press {
    Volume(Turn),
    Mute,
    MicMute,
    /// The light of one monitor; below its darkest and up to there, the gamma
    /// of all of them.
    Light(Turn),
}

impl Press {
    fn is_light(self) -> bool {
        matches!(self, Press::Light(_))
    }
}

/// What a press leads to.
#[derive(PartialEq, Debug)]
pub enum Step {
    Do(Order),
    /// Not known: read it, off the loop, and hand it to
    /// [`State::sound_read`] or [`State::light_read`].
    Read(Need),
    /// It is being read already; the press is counted then.
    Wait,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Need {
    Sound,
    /// The gamma, and the panel when its light is quickly read.
    Light(Option<Light>),
}

/// The last value a key changed, or something else while the sound server was
/// listened to anyway.
#[derive(Clone, PartialEq, Debug)]
pub struct Osd {
    pub what: What,
    /// 0 to 1; gamma up to 1.5.
    pub value: f32,
    /// Of `Volume` and `Mic`.
    pub muted: bool,
    /// The monitor it is about, or that has the focus.
    pub output: String,
    pub until: Duration,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum What {
    Volume,
    Mic,
    Light,
    Gamma,
}

/// Something shows [`State::osd`]. Nothing does until the popup is designed,
/// and until then no timer runs for it.
pub fn shown(_: &State) -> bool {
    false
}

/// Quickshell's time for it, from the last change on.
pub const STAYS: Duration = Duration::from_millis(1000);
/// The threads that write are kept this long after a press.
const WRITES: Duration = Duration::from_millis(2000);

/// Quickshell's steps: finer where it is quiet.
fn volume_step(volume: f32, turn: Turn) -> f32 {
    let step = if volume < 0.1 { 0.01 } else { 0.02 };
    match turn {
        // Another program can have set more than full: leave that.
        Turn::Up if volume >= 1.0 => volume,
        Turn::Up => ((volume + step) * 100.0).round().min(100.0) / 100.0,
        Turn::Down => ((volume - step) * 100.0).round().clamp(0.0, 100.0) / 100.0,
    }
}

impl State {
    /// A key, for the monitor `output`.
    pub fn press(&mut self, press: Press, output: &str) -> Step {
        let light = press.is_light();
        let c = &self.controls;
        let known = match light {
            true if c.lights.is_none() => {
                tracing::info!("light: the monitors are still being looked for");
                return Step::Do(Order::Nothing);
            }
            true => c.held(Slider::Light, self.now) || c.held(Slider::Gamma, self.now),
            false => c.audio.here().is_some() && (self.hears_audio() || c.held(Slider::Volume, self.now)),
        };
        let waiting = self.presses.iter().any(|(p, _)| p.is_light() == light);
        if known && !waiting {
            return Step::Do(self.pressed(press, output));
        }
        self.presses.push((press, output.into()));
        match (waiting, light) {
            (true, _) => Step::Wait,
            (false, false) => Step::Read(Need::Sound),
            // shortcut: a monitor is not asked, which takes it a quarter of a
            // second: its own buttons are noticed when the control menu opens.
            (false, true) => {
                let panel = c.lights.iter().flatten().find(|l| l.output == output);
                Step::Read(Need::Light(panel.filter(|l| matches!(l.via, Via::Backlight { .. })).cloned()))
            }
        }
    }

    /// The sound server's answer to [`Need::Sound`].
    pub fn sound_read(&mut self, audio: Option<Audio>) -> Vec<Order> {
        self.controls.set_audio(audio, self.now);
        self.catch_up(false)
    }

    /// The answer to [`Need::Light`].
    pub fn light_read(&mut self, panel: Option<Light>, night: Option<Night>) -> Vec<Order> {
        if let Some(panel) = panel {
            self.controls.set_light(panel, self.now);
        }
        self.controls.set_night(night, self.now);
        self.catch_up(true)
    }

    fn catch_up(&mut self, light: bool) -> Vec<Order> {
        let (now, later) = std::mem::take(&mut self.presses).into_iter().partition(|(p, _)| p.is_light() == light);
        self.presses = later;
        let now: Vec<(Press, String)> = now;
        now.into_iter().map(|(press, output)| self.pressed(press, &output)).collect()
    }

    /// The sound server spoke, while something listens to it.
    pub fn audio_came(&mut self, audio: Option<Audio>) {
        let seen = |a: Option<&Audio>| a.map(|a| (a.output().cloned(), a.input().cloned()));
        let was = seen(self.controls.audio.here());
        self.controls.set_audio(audio.clone(), self.now);
        self.audio = audio;
        let (Some((was_out, was_in)), Some((out, mic))) = (was, seen(self.controls.audio.here())) else { return };
        // Another device is not another volume.
        let changed = |a: &Option<crate::control::Channel>, b: &Option<crate::control::Channel>| {
            a.as_ref().zip(b.as_ref()).is_some_and(|(a, b)| a.node == b.node && (a.muted != b.muted || (a.volume - b.volume).abs() > 1e-3))
        };
        let output = self.hypr_monitors.iter().find(|m| m.focused).map(|m| m.name.clone()).unwrap_or_default();
        if changed(&was_out, &out) {
            self.say_channel(What::Volume, out, &output);
        } else if changed(&was_in, &mic) {
            self.say_channel(What::Mic, mic, &output);
        }
    }

    /// Something listens to the sound server, so what is known is true.
    fn hears_audio(&self) -> bool {
        self.game_shows(crate::game::Tool::Mixer) || self.side_open(crate::Side::Right) && !self.color_open()
    }

    /// A press whose value is known.
    fn pressed(&mut self, press: Press, output: &str) -> Order {
        self.press_until = self.now + WRITES;
        match press {
            Press::Light(turn) => self.light_pressed(turn, output),
            Press::Volume(turn) => {
                self.controls.touched = Some((Slider::Volume, self.now));
                let Some(channel) = self.controls.audio.here_mut().and_then(Audio::output_mut) else { return no("output") };
                let (was, node) = (channel.volume, channel.node.clone());
                channel.volume = volume_step(was, turn);
                let channel = channel.clone();
                let to = channel.volume;
                self.say_channel(What::Volume, Some(channel), output);
                if to == was { Order::Nothing } else { Order::Write(Write::Volume(node, to)) }
            }
            Press::Mute | Press::MicMute => {
                self.controls.touched = Some((Slider::Volume, self.now));
                let audio = self.controls.audio.here_mut();
                let (what, channel) = match press {
                    Press::Mute => (What::Volume, audio.and_then(Audio::output_mut)),
                    _ => (What::Mic, audio.and_then(Audio::input_mut)),
                };
                let Some(channel) = channel else { return no(if what == What::Mic { "microphone" } else { "output" }) };
                channel.muted = !channel.muted;
                let channel = channel.clone();
                self.say_channel(what, Some(channel.clone()), output);
                Order::Mute(channel.node, channel.muted)
            }
        }
    }

    fn light_pressed(&mut self, turn: Turn, output: &str) -> Order {
        let Some(light) = self.controls.lights.iter().flatten().find(|l| l.output == output) else {
            tracing::info!("light: {output} takes no commands");
            return Order::Nothing;
        };
        let gamma = self.controls.night.here().map(|n| n.gamma);
        // One step is never 0: some panels go black.
        let darkest = light.now <= 1;
        let slider = match (turn, gamma) {
            (Turn::Up, Some(gamma)) if gamma < 0.999 => Slider::Gamma,
            (Turn::Down, Some(_)) if darkest => Slider::Gamma,
            (Turn::Down, None) if darkest => return Order::Nothing,
            _ => Slider::Light,
        };
        // The arrow keys of the control menu stay on their own slider.
        let focus = self.controls.focus;
        let by = if turn == Turn::Up { 1.0 } else { -1.0 };
        let write = match self.controls.line(slider, output) {
            Line::At { at, steps, .. } => self.controls.slide(slider, at + by / steps as f32, output, self.now),
            _ => None,
        };
        self.controls.focus = focus;
        let said = match slider {
            Slider::Gamma => self.controls.night.here().map(|n| (What::Gamma, n.gamma)),
            _ => self.controls.lights.iter().flatten().find(|l| l.output == output).map(|l| (What::Light, l.value())),
        };
        if let Some((what, value)) = said {
            self.osd = Some(Osd { what, value, muted: false, output: output.into(), until: self.now + STAYS });
        }
        write.map_or(Order::Nothing, Order::Write)
    }

    fn say_channel(&mut self, what: What, channel: Option<crate::control::Channel>, output: &str) {
        if let Some(c) = channel {
            self.osd = Some(Osd { what, value: c.volume, muted: c.muted, output: output.into(), until: self.now + STAYS });
        }
    }

    /// The wheel, in notches, upwards: over the left half or the right one.
    /// What comes back is to be pressed, so many times.
    pub fn wheel(&mut self, left: bool, up: f32) -> Option<(Press, u32)> {
        let whole = self.notches(if left { Part::Left } else { Part::Right }, up);
        let turn = if whole > 0 { Turn::Up } else { Turn::Down };
        (whole != 0).then(|| (if left { Press::Light(turn) } else { Press::Volume(turn) }, whole.unsigned_abs()))
    }

    /// The whole notches the wheel has turned over one part.
    pub fn notches(&mut self, part: Part, up: f32) -> i32 {
        let (last, turned) = self.wheeled;
        // Turned the other way or elsewhere, it starts from nothing.
        let turned = if last == part && turned * up >= 0.0 { turned + up } else { up };
        let whole = turned.trunc();
        self.wheeled = (part, turned - whole);
        whole as i32
    }

    /// The threads that write the values are wanted a while longer.
    pub fn writes(&self) -> bool {
        self.now < self.press_until
    }
}

fn no(what: &str) -> Order {
    tracing::info!("sound: there is no {what}");
    Order::Nothing
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::ClockTime;
    use crate::config::Config;
    use crate::control::{Channel, Node};
    use crate::controls::Known;
    use crate::side::Side;
    use Turn::{Down, Up};

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    fn state() -> State {
        let mut s = State::new(Config::default(), ClockTime::default(), chrono::NaiveDate::default());
        s.monitor_added("DP-2", (2560, 1440));
        s.controls.set_lights(vec![Light { output: "DP-2".into(), via: Via::Ddc { bus: 6 }, now: 50, max: 100 }], ms(0));
        s.now = ms(10_000);
        s
    }

    fn sound(volume: f32, muted: bool) -> Option<Audio> {
        let channel = |node, volume, muted| Channel { node, label: "x".into(), volume, muted };
        Some(Audio::of(channel(Node::Output("a".into()), volume, muted), channel(Node::Input("b".into()), 1.0, false)))
    }

    fn night(gamma: f32) -> Option<Night> {
        Some(Night { gamma, max_gamma: 1.0, kelvin: 6000, on: false })
    }

    fn volumes(orders: &[Order]) -> Vec<f32> {
        orders.iter().filter_map(|o| if let Order::Write(Write::Volume(_, v)) = o { Some(*v) } else { None }).collect()
    }

    /// The raw light, or the gamma in percent as a negative number.
    fn lit(order: &Order) -> Option<i32> {
        match order {
            Order::Write(Write::Light { raw, .. }) => Some(*raw as i32),
            Order::Write(Write::Gamma(g)) => Some(-(g * 100.0).round() as i32),
            Order::Nothing => None,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_steps_are_quickshells() {
        for (from, turn, to) in [(0.5, Up, 0.52), (0.5, Down, 0.48), (0.09, Up, 0.1), (0.05, Down, 0.04), (0.99, Up, 1.0), (0.005, Down, 0.0), (1.3, Up, 1.3), (1.3, Down, 1.0)] {
            assert!((volume_step(from, turn) - to).abs() < 1e-6, "{from} {turn:?}");
        }
    }

    #[test]
    fn a_held_key_reads_once_and_counts_every_press() {
        let mut s = state();
        assert_eq!(s.press(Press::Volume(Up), "DP-2"), Step::Read(Need::Sound));
        assert_eq!(s.press(Press::Volume(Up), "DP-2"), Step::Wait);
        assert_eq!(volumes(&s.sound_read(sound(0.5, false))), [0.52, 0.54]);
        // The machine is not there yet; what was asked for last counts.
        s.now += ms(300);
        let Step::Do(order) = s.press(Press::Volume(Up), "DP-2") else { panic!() };
        assert_eq!(volumes(&[order]), [0.56]);
        assert!(s.writes());
        // Later somebody else may have changed it.
        s.now += ms(5000);
        assert!(!s.writes());
        assert_eq!(s.press(Press::Volume(Down), "DP-2"), Step::Read(Need::Sound));
        assert_eq!(volumes(&s.sound_read(sound(0.2, false))), [0.18]);
    }

    #[test]
    fn nothing_is_read_while_the_control_menu_listens() {
        let mut s = state();
        s.open_side(Side::Right, "DP-2");
        assert_eq!(s.press(Press::Mute, "DP-2"), Step::Read(Need::Sound), "it has not answered yet");
        assert_eq!(s.sound_read(sound(0.5, false)), [Order::Mute(Node::Output("a".into()), true)]);
        s.now += ms(60_000);
        s.audio_came(sound(0.3, true));
        assert_eq!(s.press(Press::Mute, "DP-2"), Step::Do(Order::Mute(Node::Output("a".into()), false)));
        assert_eq!(s.press(Press::MicMute, "DP-2"), Step::Do(Order::Mute(Node::Input("b".into()), true)));
        assert_eq!(s.osd.as_ref().map(|o| (o.what, o.muted)), Some((What::Mic, true)));
    }

    #[test]
    fn no_sound_server_is_no_volume() {
        let mut s = state();
        s.press(Press::Volume(Up), "DP-2");
        assert_eq!(s.sound_read(None), [Order::Nothing]);
        assert_eq!((s.controls.audio.clone(), s.osd.clone()), (Known::Missing, None));
    }

    #[test]
    fn light_ends_in_gamma_and_comes_back_through_it() {
        let mut s = state();
        assert_eq!(s.press(Press::Light(Down), "DP-2"), Step::Read(Need::Light(None)));
        assert_eq!(s.light_read(None, night(1.0)).iter().map(lit).collect::<Vec<_>>(), [Some(45)]);
        let mut press = |turn| {
            s.now += ms(30);
            let Step::Do(order) = s.press(Press::Light(turn), "DP-2") else { panic!("it is known") };
            lit(&order)
        };
        let down: Vec<_> = (0..12).map(|_| press(Down)).collect();
        assert_eq!(down[7..], [Some(5), Some(1), Some(-95), Some(-90), Some(-85)]);
        let up: Vec<_> = (0..5).map(|_| press(Up)).collect();
        assert_eq!(up, [Some(-90), Some(-95), Some(-100), Some(5), Some(10)]);
        assert_eq!(s.osd.as_ref().map(|o| (o.what, o.value, o.output.as_str())), Some((What::Light, 0.1, "DP-2")));
        assert_eq!(s.controls.focus, None);
    }

    #[test]
    fn a_built_in_panel_is_read_and_without_hyprsunset_it_stops_at_the_darkest() {
        let mut s = state();
        let panel = Light { output: "DP-2".into(), via: Via::Backlight { device: "x".into() }, now: 500, max: 1000 };
        s.controls.set_lights(vec![panel.clone()], ms(0));
        assert_eq!(s.press(Press::Light(Down), "DP-2"), Step::Read(Need::Light(Some(panel.clone()))));
        assert_eq!(s.light_read(Some(Light { now: 1, ..panel }), None), [Order::Nothing]);
    }

    #[test]
    fn a_monitor_that_takes_no_commands_is_left_alone() {
        let mut s = state();
        s.press(Press::Light(Up), "DP-3");
        assert_eq!(s.light_read(None, night(1.0)), [Order::Nothing]);
        assert_eq!(s.osd, None);
        s.controls.lights = None;
        assert_eq!(s.press(Press::Light(Up), "DP-2"), Step::Do(Order::Nothing));
    }

    #[test]
    fn a_change_from_elsewhere_is_said_and_another_device_is_not() {
        let mut s = state();
        s.audio_came(sound(0.5, false));
        assert_eq!(s.osd, None, "the first answer changes nothing");
        s.audio_came(sound(0.5, false));
        assert_eq!(s.osd, None);
        s.audio_came(sound(0.7, false));
        assert_eq!(s.osd.as_ref().map(|o| (o.what, o.value, o.until)), Some((What::Volume, 0.7, s.now + STAYS)));
        s.advance(s.now + STAYS);
        assert_eq!(s.osd, None);
        let mut other = sound(0.1, true).unwrap();
        other = Audio::of(Channel { node: Node::Output("c".into()), ..other.output().unwrap().clone() }, other.input().unwrap().clone());
        s.audio_came(Some(other));
        assert_eq!(s.osd, None);
    }

    #[test]
    fn nothing_runs_for_a_popup_that_is_not_there() {
        let mut s = state();
        let before = s.view_model().wake;
        s.audio_came(sound(0.5, false));
        s.audio_came(sound(0.7, false));
        assert!(s.osd.is_some());
        assert_eq!((s.view_model().osd, s.view_model().wake), (None, before));
    }

    #[test]
    fn the_wheel_counts_whole_notches() {
        let mut s = state();
        let volume = |turn| Press::Volume(turn);
        let got = [(false, 1.0), (false, 0.4), (false, 0.4), (false, 0.4), (false, -0.4), (true, 0.5), (true, -2.5)].map(|(left, up)| s.wheel(left, up));
        assert_eq!(got, [Some((volume(Up), 1)), None, None, Some((volume(Up), 1)), None, None, Some((Press::Light(Down), 2))]);
    }
}

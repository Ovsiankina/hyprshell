//! The volume and light keys, and the wheel on the bar and in the corners;
//! and the level the bar bulges to say ([`Osd`]): what a key, the wheel or
//! another program just changed.
//!
//! Hold a key and it repeats faster than a monitor or the sound server
//! answers. So only the first press reads what is true now; the next ones
//! count on from what was asked for last.

use crate::config::Wheel;
use crate::control::audio::LOUDEST;
use crate::control::{Audio, Light, Night, Write, light::Via};
use crate::controls::{Line, Order, Slider};
use crate::motion::{FAST, LINEAR, Tween};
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
    Do(Vec<Order>),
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

/// One level. It says one thing at a time: the next one takes its place.
#[derive(Clone, PartialEq, Debug)]
pub struct Osd {
    pub what: What,
    pub value: Value,
    /// The monitor it is about, or that has the focus.
    pub output: String,
    /// Then it sinks. `None` while the pointer is on it.
    until: Option<Duration>,
    /// Its way out from behind the bar, 1 away and 0 there.
    rise: Tween,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Value {
    /// 0 to 1, or more. What is muted keeps its dots.
    Part { at: f32, muted: bool },
    On(bool),
    Words(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum What {
    Volume,
    Mic,
    Light,
    Gamma,
    Layout,
    CapsLock,
    Charging,
    Power,
    GameMode,
}

impl What {
    /// The slider that moves it: the control menu shows it too, and its dots
    /// can be dragged.
    pub fn slider(self) -> Option<Slider> {
        match self {
            What::Volume => Some(Slider::Volume),
            What::Light => Some(Slider::Light),
            What::Gamma => Some(Slider::Gamma),
            _ => None,
        }
    }
}

impl Osd {
    /// It has not begun to sink.
    pub fn open(&self) -> bool {
        self.rise.target() == 0.0
    }

    pub fn away(&self, now: Duration) -> f32 {
        self.rise.value(now)
    }

    pub(crate) fn running(&self, now: Duration) -> bool {
        self.rise.running(now)
    }

    /// When it sinks by itself.
    pub(crate) fn sinks(&self) -> Option<Duration> {
        self.until.filter(|_| self.open())
    }
}

/// The threads that write are kept this long after a press.
/// Room for the widest level and its feet, over the middle of the bar.
pub const WIDTH: f32 = 700.0;
pub const HEIGHT: f32 = 46.0;

const WRITES: Duration = Duration::from_millis(2000);

/// Where the wheel over its dots ends.
fn most(what: What) -> f32 {
    if what == What::Volume { LOUDEST } else { 1.0 }
}

/// One step of a key or a notch, in points.
fn volume_step(volume: f32, turn: Turn, points: u32) -> f32 {
    let step = points as f32 / 100.0;
    match turn {
        // Another program can have set more than that: leave it.
        Turn::Up if volume >= LOUDEST => volume,
        Turn::Up => ((volume + step) * 100.0).round().min(LOUDEST * 100.0) / 100.0,
        Turn::Down => ((volume - step) * 100.0).round().clamp(0.0, LOUDEST * 100.0) / 100.0,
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
                return Step::Do(Vec::new());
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
                let lit = self.lit_by(output);
                let panel = self.controls.lights.iter().flatten().find(|l| l.output == lit);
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
        now.into_iter().flat_map(|(press, output)| self.pressed(press, &output)).collect()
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
        let output = self.focused_output();
        if changed(&was_out, &out) {
            self.say_channel(What::Volume, out.as_ref(), &output);
        } else if changed(&was_in, &mic) {
            self.say_channel(What::Mic, mic.as_ref(), &output);
        }
    }

    /// Something listens to the sound server, so what is known is true. While
    /// the shell is hidden nothing does.
    fn hears_audio(&self) -> bool {
        self.visible
    }

    /// A press whose value is known.
    fn pressed(&mut self, press: Press, output: &str) -> Vec<Order> {
        self.press_until = self.now + WRITES;
        match press {
            Press::Light(turn) => self.light_pressed(turn, output),
            Press::Volume(turn) => {
                let points = self.config.bar.step;
                let Some(was) = self.controls.audio.here().and_then(Audio::output).map(|c| c.volume) else { return no("output") };
                self.channel_to(What::Volume, volume_step(was, turn, points), output)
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
                self.say_channel(what, Some(&channel), output);
                vec![Order::Mute(channel.node, channel.muted)]
            }
        }
    }

    /// Whoever turns it wants to hear it: a muted one is not muted then.
    fn channel_to(&mut self, what: What, to: f32, output: &str) -> Vec<Order> {
        self.controls.touched = Some((Slider::Volume, self.now));
        let audio = self.controls.audio.here_mut();
        let channel = if what == What::Mic { audio.and_then(Audio::input_mut) } else { audio.and_then(Audio::output_mut) };
        let Some(channel) = channel else { return no(if what == What::Mic { "microphone" } else { "output" }) };
        let mut orders = Vec::new();
        if std::mem::take(&mut channel.muted) {
            orders.push(Order::Mute(channel.node.clone(), false));
        }
        if to != channel.volume {
            channel.volume = to;
            orders.push(Order::Write(Write::Volume(channel.node.clone(), to)));
        }
        let channel = channel.clone();
        self.say_channel(what, Some(&channel), output);
        orders
    }

    fn light_pressed(&mut self, turn: Turn, output: &str) -> Vec<Order> {
        let lit = self.lit_by(output).to_string();
        let Some(light) = self.controls.lights.iter().flatten().find(|l| l.output == lit) else {
            tracing::info!("light: {output} takes no commands");
            return Vec::new();
        };
        let gamma = self.controls.night.here().map(|n| n.gamma);
        // One step is never 0: some panels go black.
        let darkest = light.now <= 1;
        let slider = match (turn, gamma) {
            (Turn::Up, Some(gamma)) if gamma < 0.999 => Slider::Gamma,
            (Turn::Down, Some(_)) if darkest => Slider::Gamma,
            (Turn::Down, None) if darkest => return Vec::new(),
            _ => Slider::Light,
        };
        // The arrow keys of the control menu stay on their own slider.
        let focus = self.controls.focus;
        let by = if turn == Turn::Up { 1.0 } else { -1.0 };
        let write = match self.controls.line(slider, &lit) {
            // The wheel and the keys go in points, the slider in steps of five.
            // shortcut: other points are rounded to the slider's steps, let it
            // take a step of its own when somebody sets one that is no multiple of five.
            Line::At { at, steps, .. } => {
                let by = by * (self.config.bar.step as f32 / 5.0).round().max(1.0);
                self.controls.slide(slider, at + by / steps as f32, &lit, self.config.light.screens, self.now)
            }
            _ => None,
        };
        self.controls.focus = focus;
        self.say_light(slider, output);
        write.map(Order::Write).into_iter().collect()
    }

    /// What the light or the gamma is now.
    fn say_light(&mut self, slider: Slider, output: &str) {
        let said = match slider {
            Slider::Gamma => self.controls.night.here().map(|n| (What::Gamma, n.gamma)),
            _ => self.controls.lights.iter().flatten().find(|l| l.output == self.lit_by(output)).map(|l| (What::Light, l.value())),
        };
        if let Some((what, at)) = said {
            self.say(what, Value::Part { at, muted: false }, output);
        }
    }

    fn say_channel(&mut self, what: What, channel: Option<&crate::control::Channel>, output: &str) {
        if let Some(c) = channel {
            self.say(what, Value::Part { at: c.volume, muted: c.muted }, output);
        }
    }

    /// Hyprland says it with every change; the rest of its monitors is asked for
    /// when something else changes.
    pub fn monitor_focused(&mut self, name: &str) {
        for m in &mut self.hypr_monitors {
            m.focused = m.name == name;
        }
    }

    /// The first one, as long as Hyprland has not said.
    pub fn focused_output(&self) -> String {
        let named = self.hypr_monitors.iter().find(|m| m.focused).map(|m| &m.name);
        named.or(self.monitors.keys().next()).cloned().unwrap_or_default()
    }

    /// Say it on the monitor that has the focus.
    pub fn say_here(&mut self, what: What, value: Value) {
        let output = self.focused_output();
        self.say(what, value, &output);
    }

    /// The bar bulges and says this. What is there already is replaced in
    /// place; one that sinks turns around. The sliders of the control menu
    /// show their own changes.
    pub fn say(&mut self, what: What, value: Value, output: &str) {
        if !self.visible || !self.monitors.contains_key(output) || what.slider().is_some() && self.sliders_shown() {
            return;
        }
        let (now, up) = (self.now, self.config.motion.pace().control(110));
        let old = self.osd.take().filter(|o| o.output == output);
        // The pointer stays on what it is on.
        let held = old.as_ref().is_some_and(|o| o.open() && o.until.is_none());
        let mut rise = old.map_or(Tween::still(1.0), |o| o.rise);
        if rise.target() != 0.0 {
            rise.retarget(0.0, now, 0, up, FAST);
        }
        let until = (!held).then(|| now + self.level_life());
        self.osd = Some(Osd { what, value, output: output.into(), until, rise });
    }

    fn level_life(&self) -> Duration {
        Duration::from_millis(self.config.levels.life_ms.into())
    }

    fn sliders_shown(&self) -> bool {
        self.side_open(crate::Side::Right) && !self.color_open()
    }

    /// The pointer came onto the level, or left it.
    pub fn level_pointer(&mut self, inside: bool) {
        let until = (!inside).then(|| self.now + self.level_life());
        if let Some(osd) = self.osd.as_mut().filter(|o| o.open()) {
            osd.until = until;
        }
    }

    /// The hand is here on its dots, 0 to 1.
    pub fn level_slide(&mut self, to: f32) -> Vec<Order> {
        let Some(osd) = self.osd.as_ref().filter(|o| o.open()) else { return Vec::new() };
        let (what, output) = (osd.what, osd.output.clone());
        self.press_until = self.now + WRITES;
        if matches!(what, What::Volume | What::Mic) {
            let step = self.config.bar.step as f32;
            return self.channel_to(what, ((to * 100.0 / step).round() * step / 100.0).clamp(0.0, most(what)), &output);
        }
        let Some(slider) = what.slider() else { return Vec::new() };
        // The dots are the whole way from dark to full; the slider of gamma
        // begins where the screen can still be read.
        let to = match (slider, self.controls.night.here().map(|n| n.gamma_range().into_inner())) {
            (Slider::Gamma, Some((low, high))) => (to - low) / (high - low),
            _ => to,
        };
        let focus = self.controls.focus;
        let lit = self.lit_by(&output).to_string();
        let write = self.controls.slide(slider, to, &lit, self.config.light.screens, self.now);
        self.controls.focus = focus;
        self.say_light(slider, &output);
        write.map(Order::Write).into_iter().collect()
    }

    /// The wheel over its dots, in notches upwards.
    pub fn level_step(&mut self, by: f32) -> Vec<Order> {
        match self.osd.as_ref().map(|o| (&o.value, most(o.what))) {
            // Another program can have set more than that.
            Some((Value::Part { at, .. }, most)) if by < 0.0 || *at < most => self.level_slide(at.min(most) + by * self.config.bar.step as f32 / 100.0),
            _ => Vec::new(),
        }
    }

    /// Sink when it is time, and be gone after that. Called with every
    /// message.
    pub(crate) fn settle_level(&mut self) {
        let (now, down) = (self.now, self.config.motion.pace().control(70));
        let shown = self.sliders_shown();
        let there = |output: &str| self.monitors.contains_key(output);
        self.osd.take_if(|o| !there(&o.output) || !o.open() && !o.running(now));
        if let Some(osd) = self.osd.as_mut().filter(|o| o.open())
            && (osd.until.is_some_and(|until| now >= until) || shown && osd.what.slider().is_some())
        {
            osd.rise.retarget(1.0, now, 0, down, LINEAR);
            self.osd.take_if(|o| !o.running(now));
        }
    }

    /// The wheel, in notches, upwards: over the left half or the right one.
    /// What comes back is to be pressed, so many times.
    pub fn wheel(&mut self, left: bool, up: f32) -> Option<(Press, u32)> {
        let whole = self.notches(if left { Part::Left } else { Part::Right }, up);
        let turn = if whole > 0 { Turn::Up } else { Turn::Down };
        let press = match self.config.bar.scroll[usize::from(!left)] {
            Wheel::Light => Press::Light(turn),
            Wheel::Volume => Press::Volume(turn),
        };
        (whole != 0).then(|| (press, whole.unsigned_abs()))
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

fn no(what: &str) -> Vec<Order> {
    tracing::info!("sound: there is no {what}");
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::ClockTime;
    use crate::config::{Config, Screens};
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
    fn lit(orders: &[Order]) -> Option<i32> {
        match orders {
            [Order::Write(Write::Light(to))] if to.len() == 1 => Some(to[0].1 as i32),
            [Order::Write(Write::Gamma(g))] => Some(-(g * 100.0).round() as i32),
            [] => None,
            other => panic!("{other:?}"),
        }
    }

    fn said(s: &State) -> Option<(What, Value)> {
        s.osd.as_ref().map(|o| (o.what, o.value.clone()))
    }

    fn part(at: f32, muted: bool) -> Value {
        Value::Part { at, muted }
    }

    /// Hidden, so that nothing listens to the sound server.
    fn deaf() -> State {
        let mut s = state();
        s.visible = false;
        s
    }

    #[test]
    fn a_step_is_five_points_and_ends_at_the_loudest() {
        for (from, turn, to) in [(0.5, Up, 0.55), (0.5, Down, 0.45), (0.98, Up, 1.03), (0.02, Down, 0.0), (1.0, Up, 1.05), (1.3, Down, 1.25), (1.48, Up, 1.5), (1.5, Up, 1.5), (1.8, Up, 1.8), (1.8, Down, 1.5)] {
            assert!((volume_step(from, turn, 5) - to).abs() < 1e-6, "{from} {turn:?}");
        }
    }

    #[test]
    fn a_held_key_reads_once_and_counts_every_press() {
        let mut s = deaf();
        assert_eq!(s.press(Press::Volume(Up), "DP-2"), Step::Read(Need::Sound));
        assert_eq!(s.press(Press::Volume(Up), "DP-2"), Step::Wait);
        assert_eq!(volumes(&s.sound_read(sound(0.5, false))), [0.55, 0.6]);
        // The machine is not there yet; what was asked for last counts.
        s.now += ms(300);
        let Step::Do(orders) = s.press(Press::Volume(Up), "DP-2") else { panic!() };
        assert_eq!(volumes(&orders), [0.65]);
        assert!(s.writes());
        // Later somebody else may have changed it.
        s.now += ms(5000);
        assert!(!s.writes());
        assert_eq!(s.press(Press::Volume(Down), "DP-2"), Step::Read(Need::Sound));
        assert_eq!(volumes(&s.sound_read(sound(0.2, false))), [0.15]);
    }

    #[test]
    fn nothing_is_read_while_the_shell_listens() {
        let mut s = state();
        assert_eq!(s.press(Press::Mute, "DP-2"), Step::Read(Need::Sound), "it has not answered yet");
        assert_eq!(s.sound_read(sound(0.5, false)), [Order::Mute(Node::Output("a".into()), true)]);
        s.now += ms(60_000);
        s.audio_came(sound(0.3, true));
        assert_eq!(s.press(Press::Mute, "DP-2"), Step::Do(vec![Order::Mute(Node::Output("a".into()), false)]));
        assert_eq!(s.press(Press::MicMute, "DP-2"), Step::Do(vec![Order::Mute(Node::Input("b".into()), true)]));
        assert_eq!(said(&s), Some((What::Mic, part(1.0, true))));
    }

    #[test]
    fn who_turns_it_up_hears_it() {
        let mut s = state();
        s.audio_came(sound(0.5, true));
        let a = || Node::Output("a".into());
        let up = Step::Do(vec![Order::Mute(a(), false), Order::Write(Write::Volume(a(), 0.55))]);
        assert_eq!(s.press(Press::Volume(Up), "DP-2"), up);
        assert_eq!(said(&s), Some((What::Volume, part(0.55, false))));
    }

    #[test]
    fn no_sound_server_is_no_volume() {
        let mut s = state();
        s.press(Press::Volume(Up), "DP-2");
        assert_eq!(s.sound_read(None), []);
        assert_eq!((s.controls.audio.clone(), s.osd.clone()), (Known::Missing, None));
    }

    #[test]
    fn light_ends_in_gamma_and_comes_back_through_it() {
        let mut s = state();
        assert_eq!(s.press(Press::Light(Down), "DP-2"), Step::Read(Need::Light(None)));
        assert_eq!(lit(&s.light_read(None, night(1.0))), Some(45));
        let mut press = |turn| {
            s.now += ms(30);
            let Step::Do(orders) = s.press(Press::Light(turn), "DP-2") else { panic!("it is known") };
            lit(&orders)
        };
        let down: Vec<_> = (0..12).map(|_| press(Down)).collect();
        assert_eq!(down[7..], [Some(5), Some(1), Some(-95), Some(-90), Some(-85)]);
        let up: Vec<_> = (0..5).map(|_| press(Up)).collect();
        assert_eq!(up, [Some(-90), Some(-95), Some(-100), Some(5), Some(10)]);
        assert_eq!(said(&s), Some((What::Light, part(0.1, false))));
        assert_eq!(s.controls.focus, None);
    }

    #[test]
    fn a_light_key_moves_every_screen_from_any_of_them() {
        let (two, four) = (Via::Ddc { bus: 6 }, Via::Ddc { bus: 8 });
        let lights = |a, b| vec![Light { output: "DP-2".into(), via: two.clone(), now: a, max: 100 }, Light { output: "DP-4".into(), via: four.clone(), now: b, max: 200 }];
        let mut s = state();
        for name in ["DP-3", "DP-4"] {
            s.monitor_added(name, (1920, 1080));
        }
        s.controls.set_lights(lights(50, 20), ms(0));
        // DP-3 takes no commands: the key is for the others then.
        s.press(Press::Light(Up), "DP-3");
        assert_eq!(s.light_read(None, night(1.0)), [Order::Write(Write::Light(vec![(two.clone(), 55), (four.clone(), 110)]))]);
        assert_eq!((said(&s), s.osd.as_ref().unwrap().output.as_str()), (Some((What::Light, part(0.55, false))), "DP-3"));
        // One that is at its end still takes the others along.
        s.now += ms(5000);
        s.controls.set_lights(lights(100, 20), s.now);
        s.press(Press::Light(Up), "DP-2");
        assert_eq!(s.light_read(None, night(1.0)), [Order::Write(Write::Light(vec![(four.clone(), 200)]))]);
        // Each for itself, when the config says so.
        s.config.light.screens = Screens::One;
        s.now += ms(5000);
        s.press(Press::Light(Down), "DP-4");
        assert_eq!(s.light_read(None, night(1.0)), [Order::Write(Write::Light(vec![(four, 190)]))]);
        s.press(Press::Light(Down), "DP-3");
        assert_eq!(s.light_read(None, night(1.0)), []);
    }

    #[test]
    fn a_built_in_panel_is_read_and_without_hyprsunset_it_stops_at_the_darkest() {
        let mut s = state();
        let panel = Light { output: "DP-2".into(), via: Via::Backlight { device: "x".into() }, now: 500, max: 1000 };
        s.controls.set_lights(vec![panel.clone()], ms(0));
        assert_eq!(s.press(Press::Light(Down), "DP-2"), Step::Read(Need::Light(Some(panel.clone()))));
        assert_eq!(s.light_read(Some(Light { now: 1, ..panel }), None), []);
    }

    #[test]
    fn a_monitor_that_takes_no_commands_is_left_alone() {
        let mut s = state();
        s.config.light.screens = Screens::One;
        s.press(Press::Light(Up), "DP-3");
        assert_eq!(s.light_read(None, night(1.0)), []);
        assert_eq!(s.osd, None);
        s.controls.lights = None;
        assert_eq!(s.press(Press::Light(Up), "DP-2"), Step::Do(vec![]));
    }

    #[test]
    fn a_change_from_elsewhere_is_said_and_another_device_is_not() {
        let mut s = state();
        s.audio_came(sound(0.5, false));
        assert_eq!(s.osd, None, "the first answer changes nothing");
        s.audio_came(sound(0.5, false));
        assert_eq!(s.osd, None);
        s.audio_came(sound(0.7, false));
        assert_eq!(said(&s), Some((What::Volume, part(0.7, false))));
        s.advance(s.now + ms(1200));
        s.advance(s.now + ms(70));
        assert_eq!(s.osd, None);
        let mut other = sound(0.1, true).unwrap();
        other = Audio::of(Channel { node: Node::Output("c".into()), ..other.output().unwrap().clone() }, other.input().unwrap().clone());
        s.audio_came(Some(other));
        assert_eq!(s.osd, None);
    }

    /// How far the level is away this long after the last look.
    fn away(s: &mut State, later: u64) -> Option<f32> {
        s.advance(s.now + ms(later));
        s.view_model().osd.map(|o| o.away)
    }

    #[test]
    fn it_rises_stays_sinks_and_leaves_nothing() {
        let mut s = state();
        let rest = s.view_model();
        s.say(What::GameMode, Value::On(true), "DP-2");
        assert_eq!(away(&mut s, 0), Some(1.0));
        assert!(s.view_model().motion);
        assert_eq!(away(&mut s, 110), Some(0.0));
        let wake = s.view_model().wake;
        assert_eq!(wake, Some(s.now + ms(1090)));
        assert_eq!(away(&mut s, 1089), Some(0.0));
        assert_eq!(away(&mut s, 1), Some(0.0));
        assert!((away(&mut s, 35).unwrap() - 0.5).abs() < 0.01);
        assert_eq!(away(&mut s, 35), None);
        assert_eq!((s.view_model().wake, s.view_model().motion), (rest.wake, rest.motion));
    }

    #[test]
    fn the_next_one_takes_its_place_and_one_that_sinks_turns_around() {
        let mut s = state();
        s.say(What::CapsLock, Value::On(true), "DP-2");
        away(&mut s, 1000);
        s.say(What::Layout, Value::Words("us".into()), "DP-2");
        assert_eq!(away(&mut s, 0), Some(0.0), "no motion between the two");
        away(&mut s, 1200);
        let half = away(&mut s, 35);
        s.say(What::CapsLock, Value::On(false), "DP-2");
        assert_eq!(away(&mut s, 0), half);
        assert_eq!(away(&mut s, 110), Some(0.0));
        // On another monitor it is another one.
        s.monitor_added("DP-3", (3440, 1440));
        s.say(What::CapsLock, Value::On(true), "DP-3");
        assert_eq!(away(&mut s, 0), Some(1.0));
        s.monitor_removed("DP-3");
        assert_eq!(away(&mut s, 0), None);
    }

    #[test]
    fn the_pointer_keeps_it_there() {
        let mut s = state();
        s.say(What::CapsLock, Value::On(true), "DP-2");
        away(&mut s, 200);
        s.level_pointer(true);
        assert_eq!(away(&mut s, 60_000), Some(0.0));
        assert_eq!(s.view_model().wake.filter(|at| *at <= s.now), None);
        s.say(What::Layout, Value::Words("us".into()), "DP-2");
        assert_eq!(away(&mut s, 60_000), Some(0.0), "it is still on it");
        s.level_pointer(false);
        assert_eq!(away(&mut s, 1199), Some(0.0));
        away(&mut s, 1);
        assert_eq!(away(&mut s, 70), None);
    }

    #[test]
    fn the_sliders_of_the_control_menu_say_their_own() {
        let mut s = state();
        s.audio_came(sound(0.5, false));
        s.press(Press::Volume(Up), "DP-2");
        assert!(s.osd.is_some());
        s.open_side(Side::Right, "DP-2");
        away(&mut s, 0);
        assert_eq!(away(&mut s, 70), None, "one that is there makes room");
        s.press(Press::Volume(Up), "DP-2");
        assert_eq!(s.osd, None);
        s.press(Press::MicMute, "DP-2");
        assert_eq!(said(&s), Some((What::Mic, part(1.0, true))), "it has no slider there");
    }

    #[test]
    fn a_level_never_covers_the_keys_of_the_on_screen_keyboard() {
        let mut s = state();
        s.audio_came(sound(0.5, false));
        s.open_osk("DP-2", crate::osk::Board::of(&Default::default()).unwrap());
        s.press(Press::Volume(Up), "DP-2");
        assert_eq!(s.view_model().osd, None);
        s.osk_hand(crate::osk::Hand::Grab(700.0, 1200.0));
        s.osk_hand(crate::osk::Hand::Drag(700.0, 1000.0));
        away(&mut s, 110);
        assert!(s.view_model().osd.is_some(), "it was dragged away from there");
        s.osk_hand(crate::osk::Hand::Drag(700.0, 1200.0));
        away(&mut s, 110);
        assert_eq!(s.view_model().osd, None);
        s.osk_hand(crate::osk::Hand::Close);
        assert!(s.view_model().osd.is_some(), "the keyboard went");
    }

    #[test]
    fn a_hidden_shell_says_nothing_and_does_not_make_up_for_it() {
        let mut s = state();
        s.audio_came(sound(0.5, false));
        s.toggle();
        s.say(What::CapsLock, Value::On(true), "DP-2");
        assert_eq!(s.osd, None);
        s.toggle();
        s.audio_came(sound(0.9, false));
        assert_eq!(s.osd, None);
    }

    #[test]
    fn its_dots_can_be_dragged() {
        let mut s = state();
        s.audio_came(sound(0.5, true));
        s.say(What::Volume, part(0.5, true), "DP-2");
        let a = || Node::Output("a".into());
        assert_eq!(s.level_slide(0.31), [Order::Mute(a(), false), Order::Write(Write::Volume(a(), 0.3))]);
        assert_eq!(said(&s), Some((What::Volume, part(0.3, false))));
        assert!(s.writes());
        assert_eq!(s.level_step(-1.0), [Order::Write(Write::Volume(a(), 0.25))]);
        s.say(What::Volume, part(1.0, false), "DP-2");
        assert_eq!(s.level_step(1.0), [Order::Write(Write::Volume(a(), 1.05))], "the wheel goes past full, the hand ends there");
        s.say(What::Mic, part(1.0, false), "DP-2");
        assert_eq!(s.level_step(1.0), []);
        assert_eq!(s.level_slide(0.4), [Order::Write(Write::Volume(Node::Input("b".into()), 0.4))]);
        s.controls.set_night(night(1.0), ms(0));
        s.say(What::Gamma, part(1.0, false), "DP-2");
        assert_eq!(lit(&s.level_slide(0.6)), Some(-60), "the hand is where the value is");
        s.say(What::CapsLock, Value::On(true), "DP-2");
        assert_eq!((s.level_slide(0.6), s.level_step(1.0)), (vec![], vec![]));
    }

    #[test]
    fn the_wheel_counts_whole_notches() {
        let mut s = state();
        let volume = |turn| Press::Volume(turn);
        let got = [(false, 1.0), (false, 0.4), (false, 0.4), (false, 0.4), (false, -0.4), (true, 0.5), (true, -2.5)].map(|(left, up)| s.wheel(left, up));
        assert_eq!(got, [Some((volume(Up), 1)), None, None, Some((volume(Up), 1)), None, None, Some((Press::Light(Down), 2))]);
        s.config.bar.scroll = [Wheel::Volume, Wheel::Volume];
        assert_eq!(s.wheel(true, 1.0), Some((volume(Up), 1)), "the config says what a half moves");
    }
}

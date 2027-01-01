//! How loud it is at the ear, and when to say so. `pw-record` listens to the
//! output before its volume is applied; the volume is added here, and what the
//! headphones make of it is measured once by the user (`hyprshellctl loudness`).
//! An output nobody measured is never listened to. Nothing here changes a volume.
//!
//! The limits are the WHO's for adults: 80 dB(A) for 40 hours a week, and half
//! the time for every 3 dB more.

use crate::agenda::own_note;
use crate::control::{Channel, stand_in};
use crate::notify::{Alarm, Note};
use crate::state::State;
use crate::sysbus::Stop;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::io::{BufReader, Read};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A new card takes the place of the last one.
pub const NOTE: u32 = u32::MAX - 9;
const RATE: u32 = 48_000;
/// A level is the mean of so many seconds: one loud beat is no warning.
const HELD: usize = 5;
/// After so long below a limit it counts from the beginning again.
const BREAK: Duration = Duration::from_secs(5 * 60);
/// What a person may have measured.
pub const MEASURED: std::ops::RangeInclusive<u8> = 40..=120;

/// When to say something, in dB(A) at the ear; 0 is never.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Loudness {
    pub loud: u32,
    /// For `minutes` together.
    pub long: u32,
    pub minutes: u32,
    /// What an output of this name makes of the loudest signal at full volume.
    pub full: BTreeMap<String, f32>,
}

impl Default for Loudness {
    fn default() -> Self {
        Self { loud: 90, long: 80, minutes: 30, full: BTreeMap::new() }
    }
}

/// What was heard lately, and what was said.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Ears {
    /// The energy of each second.
    last: VecDeque<f32>,
    /// When it was last above each limit, and the seconds above the lower one.
    loud: Option<Duration>,
    long: Option<Duration>,
    seconds: u32,
}

/// One pole of the A curve, which hears the bass as weak as the ear does.
#[derive(Clone, Copy)]
struct Pole {
    low: bool,
    gain: f64,
    back: f64,
    x: f64,
    y: f64,
}

impl Pole {
    fn new(hertz: f64, low: bool) -> Self {
        let c = (std::f64::consts::PI * hertz / f64::from(RATE)).tan();
        Self { low, gain: if low { c } else { 1.0 } / (1.0 + c), back: (1.0 - c) / (1.0 + c), x: 0.0, y: 0.0 }
    }

    fn pass(&mut self, x: f64) -> f64 {
        let step = if self.low { x + self.x } else { x - self.x };
        (self.x, self.y) = (x, self.gain * step + self.back * self.y);
        self.y
    }
}

/// The level of each second, in dB(A) below the loudest signal there is.
struct Meter {
    ears: [[Pole; 6]; 2],
    energy: [f64; 2],
    frames: u32,
}

impl Default for Meter {
    fn default() -> Self {
        // IEC 61672.
        let high = [20.599, 20.599, 107.653, 737.862].map(|hertz| Pole::new(hertz, false));
        let low = Pole::new(12194.217, true);
        Self { ears: [[high[0], high[1], high[2], high[3], low, low]; 2], energy: [0.0; 2], frames: 0 }
    }
}

impl Meter {
    /// Left and right. The louder ear counts.
    fn hear(&mut self, frame: [f32; 2]) -> Option<f32> {
        /// What the poles take from 1 kHz, in dB.
        const LOST: f64 = 2.0;
        for ((ear, energy), x) in self.ears.iter_mut().zip(&mut self.energy).zip(frame) {
            *energy += ear.iter_mut().fold(f64::from(x), |x, pole| pole.pass(x)).powi(2);
        }
        self.frames += 1;
        (self.frames == RATE).then(|| {
            let [left, right] = std::mem::take(&mut self.energy);
            self.frames = 0;
            (10.0 * (left.max(right) / f64::from(RATE) + 1e-12).log10() + LOST) as f32
        })
    }
}

/// The level of the output in use, once for each second in which something
/// plays. In silence nothing comes and nothing wakes: the listener is passive,
/// so the output may sleep. Blocks between two of them.
pub struct Listener {
    samples: BufReader<Box<dyn Read + Send>>,
    meter: Meter,
    child: Option<Arc<Mutex<Child>>>,
}

impl Listener {
    pub fn connect() -> Result<(Self, Stop), String> {
        let program = stand_in("pw-record").ok_or("no stand-in for pw-record")?;
        let mut child = Command::new(program)
            .args(["--raw", "--format", "f32", "--channels", "2", "--rate", &RATE.to_string()])
            .args(["-P", "{ stream.capture.sink = true, node.passive = true, node.name = hyprshell-loudness }", "-"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("pw-record: {e}"))?;
        let mut listener = Self::over(Box::new(child.stdout.take().expect("stdout is piped")));
        let child = Arc::new(Mutex::new(child));
        listener.child = Some(child.clone());
        // Its samples end with it. The listener waits for it.
        let stop = Stop::new(move || drop(child.lock().map(|mut c| c.kill())));
        Ok((listener, stop))
    }

    fn over(samples: Box<dyn Read + Send>) -> Self {
        Self { samples: BufReader::new(samples), meter: Meter::default(), child: None }
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        if let Some(Ok(mut child)) = self.child.as_ref().map(|c| c.lock()) {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Iterator for Listener {
    type Item = std::io::Result<f32>;

    fn next(&mut self) -> Option<Self::Item> {
        let mut frame = [0; 8];
        loop {
            match self.samples.read_exact(&mut frame) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return None,
                Err(e) => return Some(Err(e)),
            }
            let [a, b, c, d, e, f, g, h] = frame;
            if let Some(level) = self.meter.hear([f32::from_le_bytes([a, b, c, d]), f32::from_le_bytes([e, f, g, h])]) {
                return Some(Ok(level));
            }
        }
    }
}

/// The levels of the next seconds, for [`State::measured`]. Blocking, ten
/// seconds at most: in silence none come.
pub fn measure() -> Result<Vec<f32>, String> {
    let (listener, stop) = Listener::connect()?;
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(10));
        drop(stop);
    });
    // The first one has the start of the stream in it.
    Ok(listener.skip(1).take(HELD).filter_map(Result::ok).collect())
}

fn energy(level: f32) -> f32 {
    10f32.powf(level / 10.0)
}

fn mean(energies: impl Iterator<Item = f32>) -> f32 {
    10.0 * (energies.sum::<f32>() / HELD as f32).log10()
}

/// What a volume does to the level, in dB. PulseAudio's scale is cubic.
// shortcut: headphones that turn the volume themselves (Bluetooth) may have
// another curve; measure at the usual volume, or keep a curve per output when
// that is too far off.
fn gain(volume: f32) -> f32 {
    60.0 * volume.log10()
}

/// Seconds a week that are safe at this level.
fn safe(level: f32) -> u64 {
    (40.0 * 3600.0 / f64::from((level - 80.0) / 3.0).exp2()).round() as u64
}

impl State {
    fn ear(&self) -> Option<&Channel> {
        self.controls.audio.here()?.output()
    }

    /// Whether somebody has to listen.
    pub(crate) fn listens(&self) -> bool {
        let l = &self.config.loudness;
        self.visible && (l.loud > 0 || l.long > 0) && self.ear().is_some_and(|output| l.full.contains_key(&output.label))
    }

    /// A second at this level. What there is to say about it.
    pub fn ears_heard(&mut self, level: f32) -> Option<Note> {
        let output = self.ear()?;
        let full = *self.config.loudness.full.get(&output.label)?;
        let volume = if output.muted { 0.0 } else { output.volume };
        let (now, limits, ears) = (self.now, &self.config.loudness, &mut self.ears);
        ears.last.push_back(energy(full + gain(volume) + level));
        if ears.last.len() > HELD {
            ears.last.pop_front();
        }
        let level = mean(ears.last.iter().copied());
        let over = |limit: u32| limit > 0 && level >= limit as f32;
        // Whether it was quiet before, for long enough.
        let fresh = |last: &mut Option<Duration>| last.replace(now).is_none_or(|last| now.saturating_sub(last) > BREAK);
        let card = |title: String, body: String| Note { urgent: true, transient: true, alarm: Some(Alarm::Low), ..own_note("loudness", NOTE, title, body, self.unix) };
        if over(limits.long) {
            if fresh(&mut ears.long) {
                ears.seconds = 0;
            }
            ears.seconds += 1;
        }
        if over(limits.loud) && fresh(&mut ears.loud) {
            let body = format!("safe for {} a week. turn it down a little", crate::system::text::duration(safe(level)));
            return Some(card(format!("too loud: about {level:.0} dB"), body));
        }
        if ears.seconds >= limits.minutes * 60 {
            ears.seconds = 0;
            return Some(card(format!("{} min above {} dB", limits.minutes, limits.long), "give your ears a break, or turn it down".into()));
        }
        None
    }

    /// The output in use, and what it makes of the loudest signal at full
    /// volume, when these levels were `db` at the ear.
    pub fn measured(&self, db: u8, heard: &[f32]) -> Result<(String, f32), &'static str> {
        /// Below it only the noise of a program that is silent.
        const SILENT: f32 = -70.0;
        let output = self.ear().ok_or("the output is not known")?;
        if output.muted || output.volume <= 0.0 {
            return Err("the output is muted");
        }
        let level = mean(heard.iter().copied().map(energy));
        if heard.len() < HELD || level < SILENT {
            return Err("nothing plays. it needs a steady sound for six seconds");
        }
        let full = f32::from(db) - level - gain(output.volume);
        Ok((output.label.clone(), (full * 10.0).round() / 10.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::control::{Audio, Node};
    use crate::controls::Known;

    /// What a second of this tone comes to.
    fn tone(hertz: f64, amplitude: f64) -> f32 {
        let mut meter = Meter::default();
        let wave = (0..2 * RATE).map(|i| (amplitude * (std::f64::consts::TAU * hertz * f64::from(i) / f64::from(RATE)).sin()) as f32);
        wave.filter_map(|x| meter.hear([x, 0.0])).last().unwrap()
    }

    #[test]
    fn a_level_is_weighted_as_the_ear_hears() {
        let loudest = tone(1000.0, 1.0);
        assert!((loudest + 3.0).abs() < 0.1, "a full sine is 3 dB below a square: {loudest}");
        assert!((tone(1000.0, 0.1) - loudest + 20.0).abs() < 0.1);
        // The table of IEC 61672.
        for (hertz, weight) in [(50.0, -30.2), (100.0, -19.1), (200.0, -10.9), (500.0, -3.2), (2000.0, 1.2), (4000.0, 1.0), (8000.0, -1.1)] {
            let found = tone(hertz, 1.0) - loudest;
            assert!((found - weight).abs() < 1.0, "{hertz} Hz: {found}, not {weight}");
        }
    }

    #[test]
    fn a_reader_gives_a_level_each_second_and_ends_with_its_program() {
        let samples: Vec<u8> = (0..RATE * 5 / 2).flat_map(|_| [0.0f32, 0.0]).flat_map(f32::to_le_bytes).collect();
        let heard: Vec<f32> = Listener::over(Box::new(std::io::Cursor::new(samples))).map(Result::unwrap).collect();
        assert_eq!(heard.len(), 2);
        assert!(heard.iter().all(|level| *level < -100.0), "{heard:?}");
    }

    fn state(volume: f32, muted: bool) -> State {
        let config = Config::parse("[loudness.full]\n\"WH-1000XM6\" = 110").unwrap();
        let mut s = State::new(config, Default::default(), Default::default());
        let channel = |node, volume| Channel { node, label: "WH-1000XM6".into(), volume, muted };
        s.controls.audio = Known::Here(Audio::of(channel(Node::Output("a".into()), volume), channel(Node::Input("b".into()), 1.0)));
        s
    }

    /// The titles of so many seconds at this level, with the second they came.
    fn listen(s: &mut State, seconds: u64, level: f32) -> Vec<(u64, String)> {
        (1..=seconds)
            .filter_map(|second| {
                s.advance(s.now + Duration::from_secs(1));
                s.ears_heard(level).map(|note| (second, note.title))
            })
            .collect()
    }

    #[test]
    fn too_loud_is_said_once_it_has_lasted_and_again_after_a_break() {
        let mut s = state(1.0, false);
        assert_eq!(listen(&mut s, 60, -21.0), [], "89 dB");
        let mut s = state(1.0, false);
        assert_eq!(listen(&mut s, 60, -17.0), [(3, "too loud: about 91 dB".to_string())], "93 dB, a mean of five seconds");
        listen(&mut s, 60, -40.0);
        assert_eq!(listen(&mut s, 60, -17.0), [], "a quiet minute is no break");
        listen(&mut s, 301, -40.0);
        assert_eq!(listen(&mut s, 60, -17.0).len(), 1);
    }

    #[test]
    fn a_warning_is_a_card_like_that_of_the_battery_and_says_how_long_is_safe() {
        let mut s = state(1.0, false);
        let note = (0..5).find_map(|_| s.ears_heard(-10.0)).unwrap();
        assert_eq!((note.id, note.alarm, note.urgent, note.transient), (NOTE, Some(Alarm::Low), true, true));
        assert_eq!((safe(80.0), safe(83.0), safe(90.0)), (40 * 3600, 20 * 3600, 14287));
        assert!(note.body.starts_with("safe for "), "{}", note.body);
    }

    #[test]
    fn half_an_hour_above_the_lower_limit_is_said_and_quiet_moments_do_not_count() {
        let mut s = state(1.0, false);
        // The first three seconds are not yet a mean of 80.
        assert_eq!(listen(&mut s, 3600, -28.0), [(1803, "30 min above 80 dB".to_string())]);
        let mut s = state(1.0, false);
        listen(&mut s, 1700, -28.0);
        assert_eq!(listen(&mut s, 200, -60.0), []);
        assert_eq!(listen(&mut s, 200, -28.0).len(), 1, "a pause between");
        let mut s = state(1.0, false);
        listen(&mut s, 1700, -28.0);
        listen(&mut s, 310, -60.0);
        assert_eq!(listen(&mut s, 1700, -28.0), [], "a real break");
    }

    #[test]
    fn the_volume_counts_and_a_muted_or_unknown_output_is_silent() {
        // 60% is 13.3 dB less, as pactl says.
        assert!((gain(0.6) + 13.31).abs() < 0.01);
        assert_eq!(listen(&mut state(0.6, false), 60, -10.0), []);
        assert_eq!(listen(&mut state(1.0, true), 60, -10.0), []);
        let mut s = state(1.0, false);
        s.controls.audio = Known::Waiting;
        assert_eq!(listen(&mut s, 60, -10.0), []);
        let mut s = state(1.0, false);
        s.config.loudness.full.clear();
        assert_eq!(listen(&mut s, 60, -10.0), []);
    }

    #[test]
    fn a_limit_of_0_is_never() {
        let mut s = state(1.0, false);
        (s.config.loudness.loud, s.config.loudness.long) = (0, 0);
        assert_eq!(listen(&mut s, 2000, -5.0), []);
    }

    #[test]
    fn only_an_output_that_was_measured_is_listened_to() {
        let mut s = state(1.0, false);
        assert!(s.view_model().listens);
        (s.config.loudness.loud, s.config.loudness.long) = (0, 0);
        assert!(!s.view_model().listens);
        s.config.loudness = Loudness::default();
        assert!(!s.view_model().listens);
        let mut s = state(1.0, false);
        s.toggle();
        assert!(!s.view_model().listens);
    }

    #[test]
    fn what_was_measured_counts_at_every_volume() {
        // 74 dB at 60% with a signal of -20: 74 + 20 + 13.3.
        let (name, full) = state(0.6, false).measured(74, &[-20.0; 5]).unwrap();
        assert_eq!((name.as_str(), full), ("WH-1000XM6", 107.3));
        assert!(state(1.0, true).measured(74, &[-20.0; 5]).is_err());
        assert!(state(1.0, false).measured(74, &[-90.0; 5]).is_err(), "silence");
        assert!(state(1.0, false).measured(74, &[-20.0; 3]).is_err(), "it ended too early");
    }
}

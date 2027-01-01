use super::audio::{Audio, AudioReader, Channel, Node};
use super::light::{Light, Via};
use super::night::{self, Night};
use super::*;
use std::sync::{Arc, Mutex};

/// Answers from a list of `(command, reply)`, in any order; every other
/// command fails as a missing program does. Keeps what was asked.
#[derive(Clone, Default)]
struct Fake {
    replies: Vec<(&'static str, &'static str)>,
    calls: Arc<Mutex<Vec<String>>>,
}

impl Fake {
    fn new(replies: &[(&'static str, &'static str)]) -> Self {
        Self { replies: replies.to_vec(), ..Default::default() }
    }

    fn calls(&self) -> Vec<String> {
        std::mem::take(&mut self.calls.lock().unwrap())
    }
}

impl Runner for Fake {
    fn run(&self, argv: &[&str]) -> Result<String, RunError> {
        let line = argv.join(" ");
        let reply = self.replies.iter().find(|(cmd, _)| *cmd == line).map(|(_, r)| r.to_string());
        self.calls.lock().unwrap().push(line.clone());
        reply.ok_or(RunError { command: line, why: "not found".into() })
    }

    fn start(&self, argv: &[&str]) -> Result<(), RunError> {
        self.calls.lock().unwrap().push(format!("start {}", argv.join(" ")));
        Ok(())
    }
}

fn ddc(output: &str, bus: u32, now: u32, max: u32) -> Light {
    Light { output: output.into(), via: Via::Ddc { bus }, now, max }
}

fn to(light: &Light, value: f32) -> Write {
    Write::Light(vec![(light.via.clone(), light.raw(value))])
}

// --- the queue ---

/// Drag for `drag` ms with a new value every 7 ms, while each write takes
/// `takes` ms. Returns the writes with the time each one started.
fn drag(drag: u64, takes: u64, value: impl Fn(u64) -> Write) -> Vec<(u64, Write)> {
    let zero = Instant::now();
    let at = |ms| zero + Duration::from_millis(ms);
    let (mut queue, mut now, mut asked, mut done) = (Queue::default(), 0, 0, Vec::new());
    loop {
        // What the shell asked for while the writer was away.
        while asked <= now && asked <= drag {
            queue.push(value(asked));
            asked += 7;
        }
        match queue.next(at(now)) {
            Next::Write(w) => {
                done.push((now, w));
                now += takes;
            }
            Next::Wait(d) => now += d.as_millis() as u64,
            Next::Idle if asked <= drag => now = asked,
            Next::Idle => return done,
        }
    }
}

#[test]
fn a_slow_monitor_gets_one_write_at_a_time_and_the_last_value() {
    let light = ddc("DP-2", 9, 0, 1000);
    let done = drag(1000, 280, |ms| to(&light, ms as f32 / 1000.));
    // 143 values asked for; the monitor saw as many as it has time for.
    assert_eq!(done.len(), 5, "{done:?}");
    assert!(done.windows(2).all(|w| w[1].0 - w[0].0 >= 280));
    assert_eq!(done.last().unwrap().1, to(&light, 0.994));
}

#[test]
fn a_fast_backend_is_held_to_the_gap() {
    let done = drag(1000, 3, |ms| Write::Gamma(0.5 + ms as f32 / 2000.));
    assert!((28..=32).contains(&done.len()), "{}", done.len());
    assert_eq!(done.last().unwrap().1, Write::Gamma(0.997));
}

#[test]
fn values_for_different_things_do_not_replace_each_other() {
    let now = Instant::now();
    let mut q = Queue::default();
    let volume = |name: &str, v| Write::Volume(Node::Output(name.into()), v);
    q.push(volume("a", 0.1));
    q.push(volume("b", 0.2));
    q.push(Write::Warmth(3000));
    q.push(volume("a", 0.3));
    assert_eq!(q.next(now), Next::Write(volume("a", 0.3)));
    assert_eq!(q.next(now), Next::Wait(GAP));
    assert_eq!(q.next(now + GAP), Next::Write(volume("b", 0.2)));
    assert_eq!(q.next(now + 2 * GAP), Next::Write(Write::Warmth(3000)));
    assert_eq!(q.next(now + 2 * GAP), Next::Idle);
}

#[test]
fn the_writer_writes_what_is_left_when_it_is_dropped() {
    let fake = Fake::new(&[]);
    let writer = Writer::new(Arc::new(fake.clone()));
    for v in 1..=100 {
        writer.set(to(&ddc("DP-2", 9, 0, 100), v as f32 / 100.));
        writer.set(Write::Gamma(0.5 + v as f32 / 200.));
    }
    drop(writer);
    let calls = fake.calls();
    assert!(calls.len() < 20, "{calls:?}");
    assert_eq!(calls.iter().rfind(|c| c.starts_with("ddcutil")).unwrap(), "ddcutil setvcp 10 100 --bus 9 --noverify");
    assert_eq!(calls.iter().rfind(|c| c.starts_with("hyprctl")).unwrap(), "hyprctl hyprsunset gamma 100");
}

// --- light ---

/// `ddcutil detect --brief` 3.0.2 here on 2026-12-28, the serial replaced.
/// The second monitor does not answer on its bus.
const DETECT: &str = "Display 1
   I2C bus:          /dev/i2c-9
   DRM connector:    card2-DP-2
   drm_connector_id: 1146
   Monitor:          AOC:AG276QZD2:0

Invalid display
   I2C bus:          /dev/i2c-10
   DRM connector:    card2-DP-3
   drm_connector_id: 1150
   Monitor:          AOC:U34G2G4R3:

";

fn outputs(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| n.to_string()).collect()
}

#[test]
fn an_external_monitor_is_found_by_its_connector() {
    let fake = Fake::new(&[
        ("ddcutil detect --brief", DETECT),
        ("ddcutil getvcp 10 --brief --bus 9", "VCP 10 C 59 100\n"),
    ]);
    let lights = light::find(&fake, &outputs(&["DP-2", "DP-3"]));
    assert_eq!(lights, [ddc("DP-2", 9, 59, 100)]);
    assert_eq!(lights[0].value(), 0.59);
    // A monitor without DDC is never asked.
    assert_eq!(fake.calls().len(), 2);
}

#[test]
fn a_built_in_panel_uses_its_backlight() {
    let fake = Fake::new(&[
        ("brightnessctl --list --machine-readable --class=backlight", "intel_backlight,backlight,19200,20%,96000\n"),
    ]);
    let lights = light::find(&fake, &outputs(&["eDP-1"]));
    let device = "intel_backlight".to_string();
    assert_eq!(lights, [Light { output: "eDP-1".into(), via: Via::Backlight { device }, now: 19200, max: 96000 }]);
    // No external monitor, so no second spent on the i2c buses.
    assert_eq!(fake.calls().len(), 1);
    to(&lights[0], 0.5).apply(&fake).unwrap_err();
    assert_eq!(fake.calls(), ["brightnessctl --quiet --class=backlight --device=intel_backlight set 48000"]);
}

#[test]
fn no_program_and_nonsense_are_no_light() {
    assert_eq!(light::find(&Fake::new(&[]), &outputs(&["DP-2", "eDP-1"])), []);
    for reply in ["VCP 10 ERR\n", "", "VCP 10 C 5 0\n", "VCP 10 C x 100\n"] {
        let fake = Fake::new(&[("ddcutil detect --brief", DETECT), ("ddcutil getvcp 10 --brief --bus 9", reply)]);
        assert_eq!(light::find(&fake, &outputs(&["DP-2"])), [], "{reply:?}");
    }
}

#[test]
fn the_light_never_goes_out() {
    let light = ddc("DP-2", 9, 59, 100);
    let raw = |v| light.raw(v);
    assert_eq!((raw(-1.), raw(0.), raw(0.59), raw(1.), raw(7.), raw(f32::NAN)), (1, 1, 59, 100, 100, 1));
}

#[test]
fn screens_are_written_together_and_one_that_fails_stops_no_other() {
    let (a, b) = (ddc("DP-2", 9, 59, 100), ddc("DP-3", 10, 20, 100));
    let both = |v: f32| Write::Light([&a, &b].map(|l| (l.via.clone(), l.raw(v))).into());
    let fake = Fake::new(&[("ddcutil setvcp 10 50 --bus 10 --noverify", "")]);
    assert!(both(0.5).apply(&fake).is_err());
    let mut calls = fake.calls();
    calls.sort();
    assert_eq!(calls, ["ddcutil setvcp 10 50 --bus 10 --noverify", "ddcutil setvcp 10 50 --bus 9 --noverify"]);
    // A value for one of them does not make the others' pointless.
    let (mut q, now) = (Queue::default(), Instant::now());
    q.push(both(0.5));
    q.push(to(&a, 0.6));
    assert_eq!(q.next(now), Next::Write(both(0.5)));
    q.push(both(0.7));
    assert_eq!(q.next(now + GAP), Next::Write(both(0.7)));
    assert_eq!(q.next(now + 2 * GAP), Next::Idle);
}

// --- audio ---

/// `pactl -f json list` here on 2026-12-28, most properties cut.
const LIST: &str = include_str!("../../fixtures/pactl/list-hdmi.json");
/// The same with devices and streams added by hand.
const MANY: &str = include_str!("../../fixtures/pactl/list-many-by-hand.json");
const HDMI: &str = "alsa_output.pci-0000_01_00.1.hdmi-stereo";
const INFO: &str =
    r#"{"default_sink_name":"alsa_output.pci-0000_01_00.1.hdmi-stereo","default_source_name":"@DEFAULT_SOURCE@"}"#;

fn audio(list: &'static str, info: &'static str) -> Audio {
    Audio::read(&Fake::new(&[("pactl -f json list", list), ("pactl -f json info", info)])).unwrap()
}

#[test]
fn reads_the_default_output_and_no_input() {
    let a = audio(LIST, INFO);
    let out = a.output().unwrap();
    assert_eq!(out.node, Node::Output(HDMI.into()));
    assert_eq!((out.label.as_str(), out.volume, out.muted), ("AG276QZD2", 53082. / 65536., false));
    // The monitor of an output is not a microphone.
    assert_eq!((a.inputs.len(), a.input()), (0, None));
    assert_eq!(a.playing.len(), 1);
    assert_eq!(a.playing[0].node, Node::Playing(vec![272]));
    assert_eq!(a.recording, []);
}

#[test]
fn devices_read_by_the_name_a_person_knows() {
    let a = audio(MANY, r#"{"default_sink_name":"x","default_source_name":"webcam"}"#);
    let labels: Vec<_> = a.outputs.iter().map(|o| o.label.as_str()).collect();
    // Two outputs of one device would share its name, so they keep the long one.
    assert_eq!(labels, ["AG276QZD2", "WH-1000XM6", "USB Audio analog", "USB Audio digital"]);
    assert_eq!(a.output(), None);
    let mic = Channel { node: Node::Input("webcam".into()), label: "webcam mic".into(), volume: 0.75, muted: true };
    assert_eq!(a.input(), Some(&mic));
}

#[test]
fn an_app_with_two_streams_is_one_slider() {
    let a = audio(MANY, INFO);
    let apps: Vec<_> = a.playing.iter().map(|c| (c.label.as_str(), c.volume, c.muted)).collect();
    // The loudest stream gives the value; muted only when every one is.
    assert_eq!(apps, [("Zen", 62080. / 65536., false), ("mpv", 0., false)]);
    assert_eq!(a.playing[0].node, Node::Playing(vec![272, 300]));
    assert_eq!(a.recording[0].node, Node::Recording(vec![310]));
}

#[test]
fn an_output_goes_past_full_and_not_past_the_loudest() {
    let fake = Fake::default();
    for volume in [1.2, 7.] {
        let _ = Node::Output("x".into()).set_volume(&fake, volume);
    }
    assert_eq!(fake.calls(), ["pactl set-sink-volume x 78643", "pactl set-sink-volume x 98304"]);
}

#[test]
fn volume_mute_and_choice_name_their_target() {
    let fake = Fake::default();
    // A value that was read is written back to the same step.
    let _ = Write::Volume(Node::Output(HDMI.into()), 53082. / 65536.).apply(&fake);
    let _ = Write::Volume(Node::Input("webcam".into()), 3.).apply(&fake);
    let _ = Node::Input("webcam".into()).mute(&fake, true);
    let _ = Node::Output("x".into()).choose(&fake);
    let _ = Node::Input("webcam".into()).choose(&fake);
    assert_eq!(
        fake.calls(),
        [
            "pactl set-sink-volume alsa_output.pci-0000_01_00.1.hdmi-stereo 53082",
            "pactl set-source-volume webcam 65536",
            "pactl set-source-mute webcam 1",
            "pactl set-default-sink x",
            "pactl set-default-source webcam",
        ]
    );
    // One stream that has just ended does not keep the others from changing.
    assert!(Write::Volume(Node::Playing(vec![272, 300]), 0.5).apply(&fake).is_err());
    assert_eq!(fake.calls(), ["pactl set-sink-input-volume 272 32768", "pactl set-sink-input-volume 300 32768"]);
    assert!(Node::Recording(vec![1]).choose(&fake).is_err());
    assert_eq!(fake.calls().len(), 0);
}

#[test]
fn only_events_that_can_change_the_picture_are_read() {
    let events = concat!(
        r#"{"index":720,"event":"new","on":"client"}"#, "\n",
        r#"{"index":54,"event":"change","on":"sink"}"#, "\n",
        r#"{"index":54,"event":"change","on":"sink"}"#, "\n",
        r#"{"index":720,"event":"remove","on":"client"}"#, "\n",
    );
    let fake = Fake::new(&[("pactl -f json list", LIST), ("pactl -f json info", INFO)]);
    let mut reader = AudioReader::over(Box::new(fake.clone()), Box::new(events.as_bytes()));
    assert_eq!(reader.next().unwrap().unwrap(), audio(LIST, INFO));
    assert_eq!(fake.calls().len(), 2);
    // Two events that came together are one read, and an unchanged picture
    // is not reported; then the stream ends.
    assert!(reader.next().is_none());
    assert_eq!(fake.calls().len(), 2);
}

// --- night ---

const SUNSET: [(&str, &str); 4] = [
    ("hyprctl hyprsunset gamma", "85.000000\n"),
    ("hyprctl hyprsunset gamma max", "Invalid gamma value (should be in range 0-100%)\n"),
    ("hyprctl hyprsunset temperature", "3400\n"),
    ("hyprctl hyprsunset identity get", "false\n"),
];

#[test]
fn reads_gamma_warmth_and_the_upper_end() {
    let night = Night::read(&Fake::new(&SUNSET)).unwrap();
    assert_eq!(night, Night { gamma: 0.85, max_gamma: 1., kelvin: 3400, on: true });
    let mut replies = SUNSET;
    replies[1].1 = "Invalid gamma value (should be in range 0-150.000000%)";
    replies[3].1 = "true";
    let night = Night::read(&Fake::new(&replies)).unwrap();
    assert_eq!((night.max_gamma, night.on), (1.5, false));
}

#[test]
fn hyprsunset_that_does_not_run_is_started_neutral() {
    let gone = "Couldn't connect to /run/user/1000/hypr/x/.hyprsunset.sock. (3)";
    let fake = Fake::new(&[("hyprctl hyprsunset gamma", gone)]);
    assert_eq!(Night::read(&fake), None);
    fake.calls();
    assert_eq!(night::start(&fake), None);
    assert_eq!(fake.calls()[1], "start hyprsunset --identity");
    // Running already: nothing is started.
    let fake = Fake::new(&SUNSET);
    assert!(night::start(&fake).is_some());
    assert!(fake.calls().iter().all(|c| !c.starts_with("start")));
}

#[test]
fn night_light_goes_on_at_a_warmth_and_off_to_none() {
    let fake = Fake::new(&[
        ("hyprctl hyprsunset temperature 3400", "ok"),
        ("hyprctl hyprsunset identity", "ok"),
        ("hyprctl hyprsunset gamma 120", "Invalid gamma value (should be in range 0-100%)"),
    ]);
    Write::Warmth(3400).apply(&fake).unwrap();
    night::off(&fake).unwrap();
    // hyprctl exits 0 when hyprsunset refuses.
    assert!(Write::Gamma(1.2).apply(&fake).unwrap_err().to_string().contains("range"));
    fake.calls();
    // A black screen is never asked for.
    let _ = Write::Gamma(0.).apply(&fake);
    assert_eq!(fake.calls(), ["hyprctl hyprsunset gamma 50"]);
}

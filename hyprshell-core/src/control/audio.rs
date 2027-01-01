//! Outputs, inputs and the apps that use them, through `pactl`. PipeWire
//! answers it as PulseAudio would. `wpctl` is not used: it has no machine
//! readable list and its numbers change when a device returns.

use super::{RunError, Runner};
use crate::snip::{Runner as _, System};
use crate::sysbus::Stop;
use serde::Deserialize;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

/// What a volume belongs to.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Node {
    /// By name, which stays the same when the device returns.
    Output(String),
    Input(String),
    /// The streams of one app, by index.
    Playing(Vec<u32>),
    Recording(Vec<u32>),
}

impl Node {
    /// Still the same device or app: one that goes on playing may have opened
    /// or ended a stream meanwhile.
    pub fn is_still(&self, now: &Node) -> bool {
        match (self, now) {
            (Node::Playing(a), Node::Playing(b)) | (Node::Recording(a), Node::Recording(b)) => a.iter().any(|stream| b.contains(stream)),
            _ => self == now,
        }
    }
}

/// One slider: a device, or an app.
#[derive(Clone, PartialEq, Debug)]
pub struct Channel {
    pub node: Node,
    /// As the device or the app gives it, so in any case.
    pub label: String,
    /// 1 is full. Another program can set more.
    pub volume: f32,
    pub muted: bool,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Audio {
    pub outputs: Vec<Channel>,
    pub inputs: Vec<Channel>,
    pub playing: Vec<Channel>,
    pub recording: Vec<Channel>,
    default_output: String,
    default_input: String,
}

/// `pactl -f json list`, the parts used.
#[derive(Deserialize, Default)]
#[serde(default)]
struct List {
    sinks: Vec<Entry>,
    sources: Vec<Entry>,
    sink_inputs: Vec<Entry>,
    source_outputs: Vec<Entry>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Entry {
    index: u32,
    name: String,
    description: String,
    mute: bool,
    volume: HashMap<String, Level>,
    /// Of a source: the output it listens to, empty for a real input.
    monitor_source: String,
    properties: HashMap<String, serde_json::Value>,
}

#[derive(Deserialize)]
struct Level {
    value: u32,
}

/// `pactl -f json info`, the parts used.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Info {
    default_sink_name: String,
    default_source_name: String,
}

/// As far past full as the keys and the wheel take an output.
pub const LOUDEST: f32 = 1.5;

/// PulseAudio's volume at 100%.
const FULL: f32 = 65536.;

impl Entry {
    fn property(&self, name: &str) -> Option<&str> {
        self.properties.get(name)?.as_str().filter(|s| !s.is_empty())
    }

    /// The loudest channel.
    fn volume(&self) -> f32 {
        self.volume.values().map(|l| l.value).max().unwrap_or(0) as f32 / FULL
    }

    fn device(&self) -> String {
        // HDMI: the device is the graphics card, the nick is the monitor.
        let short = if self.name.contains(".hdmi") { "node.nick" } else { "device.description" };
        self.property(short).unwrap_or(&self.description).to_string()
    }

    fn app(&self) -> String {
        let name = self.property("application.name").or_else(|| self.property("node.name"));
        name.unwrap_or("unknown").to_string()
    }
}

fn devices(entries: &[Entry], node: fn(String) -> Node) -> Vec<Channel> {
    let labels: Vec<String> = entries.iter().map(Entry::device).collect();
    entries
        .iter()
        .zip(&labels)
        .map(|(e, label)| {
            let shared = labels.iter().filter(|l| *l == label).count() > 1;
            Channel {
                node: node(e.name.clone()),
                label: if shared { e.description.clone() } else { label.clone() },
                volume: e.volume(),
                muted: e.mute,
            }
        })
        .collect()
}

/// One channel per app, in the order of its first stream.
fn apps(entries: &[Entry], node: fn(Vec<u32>) -> Node) -> Vec<Channel> {
    let mut apps: Vec<(String, Vec<&Entry>)> = Vec::new();
    for e in entries {
        let label = e.app();
        match apps.iter_mut().find(|(l, _)| *l == label) {
            Some((_, streams)) => streams.push(e),
            None => apps.push((label, vec![e])),
        }
    }
    apps.into_iter()
        .map(|(label, streams)| Channel {
            node: node(streams.iter().map(|e| e.index).collect()),
            label,
            volume: streams.iter().map(|e| e.volume()).fold(0., f32::max),
            muted: streams.iter().all(|e| e.mute),
        })
        .collect()
}

impl Audio {
    /// Blocking, some milliseconds.
    pub fn read(runner: &dyn Runner) -> Result<Audio, RunError> {
        fn json<T: for<'a> Deserialize<'a>>(runner: &dyn Runner, what: &str) -> Result<T, RunError> {
            let argv = ["pactl", "-f", "json", what];
            serde_json::from_str(&runner.run(&argv)?)
                .map_err(|e| RunError { command: argv.join(" "), why: e.to_string() })
        }
        let mut list: List = json(runner, "list")?;
        let info: Info = json(runner, "info")?;
        list.sources.retain(|s| s.monitor_source.is_empty());
        Ok(Audio {
            outputs: devices(&list.sinks, Node::Output),
            inputs: devices(&list.sources, Node::Input),
            playing: apps(&list.sink_inputs, Node::Playing),
            recording: apps(&list.source_outputs, Node::Recording),
            default_output: info.default_sink_name,
            default_input: info.default_source_name,
        })
    }

    #[cfg(test)]
    pub fn of(output: Channel, input: Channel) -> Audio {
        let name = |node: &Node| match node {
            Node::Output(name) | Node::Input(name) => name.clone(),
            _ => String::new(),
        };
        let (default_output, default_input) = (name(&output.node), name(&input.node));
        Audio { outputs: vec![output], inputs: vec![input], default_output, default_input, ..Audio::default() }
    }

    /// The output in use.
    pub fn output(&self) -> Option<&Channel> {
        self.outputs.iter().find(|c| matches!(&c.node, Node::Output(name) if *name == self.default_output))
    }

    pub fn output_mut(&mut self) -> Option<&mut Channel> {
        self.outputs.iter_mut().find(|c| matches!(&c.node, Node::Output(name) if *name == self.default_output))
    }

    pub fn input_mut(&mut self) -> Option<&mut Channel> {
        self.inputs.iter_mut().find(|c| matches!(&c.node, Node::Input(name) if *name == self.default_input))
    }

    /// The input in use, `None` without a microphone.
    pub fn input(&self) -> Option<&Channel> {
        self.inputs.iter().find(|c| matches!(&c.node, Node::Input(name) if *name == self.default_input))
    }
}

impl Node {
    /// Run `pactl set-<kind>-<what> <target> <value>` for every target. All
    /// are tried; the first error is returned.
    fn set(&self, runner: &dyn Runner, what: &str, value: &str) -> Result<(), RunError> {
        let (kind, targets) = match self {
            Node::Output(name) => ("sink", vec![name.clone()]),
            Node::Input(name) => ("source", vec![name.clone()]),
            Node::Playing(ids) => ("sink-input", ids.iter().map(u32::to_string).collect()),
            Node::Recording(ids) => ("source-output", ids.iter().map(u32::to_string).collect()),
        };
        let command = format!("set-{kind}-{what}");
        targets.iter().map(|t| runner.run(&["pactl", &command, t, value]).map(drop)).fold(Ok(()), Result::and)
    }

    /// shortcut: every channel gets the same volume, so a balance is lost;
    /// scale each channel when somebody misses it.
    pub(super) fn set_volume(&self, runner: &dyn Runner, volume: f32) -> Result<(), RunError> {
        let most = if matches!(self, Node::Output(_)) { LOUDEST } else { 1. };
        self.set(runner, "volume", &((volume.clamp(0., most) * FULL).round() as u32).to_string())
    }

    /// Blocking.
    pub fn mute(&self, runner: &dyn Runner, muted: bool) -> Result<(), RunError> {
        self.set(runner, "mute", if muted { "1" } else { "0" })
    }

    /// Make a device the one in use; what plays moves with it. Blocking.
    pub fn choose(&self, runner: &dyn Runner) -> Result<(), RunError> {
        let (command, name) = match self {
            Node::Output(name) => ("set-default-sink", name),
            Node::Input(name) => ("set-default-source", name),
            _ => return Err(RunError { command: "choose".into(), why: "an app is not a device".into() }),
        };
        runner.run(&["pactl", command, name]).map(drop)
    }
}

/// Blocking reader of [`Audio`]. Connect and iterate it on one plain thread: the
/// first item is the state at connect, then one per change. `pactl subscribe`
/// tells it when to look; in between it sleeps.
pub struct AudioReader {
    runner: Box<dyn Runner>,
    events: BufReader<Box<dyn Read + Send>>,
    child: Option<Arc<Mutex<Child>>>,
    /// Whether the apps count too: they come and go all day.
    apps: bool,
    last: Option<Audio>,
    started: bool,
    subscribed: bool,
}

impl AudioReader {
    pub fn connect(runner: Box<dyn Runner>, apps: bool) -> std::io::Result<Self> {
        // The kernel ends it with this thread, however the shell goes.
        let bound: &[&str] = if System.has("setpriv") { &["setpriv", "--pdeathsig", "TERM"] } else { &[] };
        let argv: Vec<&str> = bound.iter().chain(&["pactl", "-f", "json", "subscribe"]).copied().collect();
        let mut child = Command::new(argv[0])
            .args(&argv[1..])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let events = child.stdout.take().expect("stdout is piped");
        let mut reader = Self::over(runner, Box::new(events));
        reader.apps = apps;
        reader.child = Some(Arc::new(Mutex::new(child)));
        Ok(reader)
    }

    /// Drop it to end the reader.
    pub fn stop(&self) -> Stop {
        let child = self.child.clone();
        Stop::new(move || {
            // Its events end with it. The reader waits for it.
            if let Some(child) = child {
                let _ = child.lock().map(|mut c| c.kill());
            }
        })
    }

    pub(super) fn over(runner: Box<dyn Runner>, events: Box<dyn Read + Send>) -> Self {
        Self { runner, events: BufReader::new(events), child: None, apps: true, last: None, started: false, subscribed: false }
    }
}

impl Drop for AudioReader {
    fn drop(&mut self) {
        if let Some(Ok(mut child)) = self.child.as_ref().map(|c| c.lock()) {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// Clients come and go with every `pactl` this module runs.
fn matters(event: &str, apps: bool) -> bool {
    #[derive(Deserialize)]
    struct Event {
        on: String,
    }
    serde_json::from_str::<Event>(event)
        .is_ok_and(|e| ["sink", "source", "server"].contains(&e.on.as_str()) || apps && ["sink-input", "source-output"].contains(&e.on.as_str()))
}

impl Iterator for AudioReader {
    type Item = Result<Audio, RunError>;

    /// Ends when the sound server does.
    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if self.started {
                let mut look = false;
                // Everything that has already arrived is one change.
                loop {
                    let mut event = String::new();
                    if self.events.read_line(&mut event).unwrap_or(0) == 0 {
                        return None;
                    }
                    look |= matters(&event, self.apps);
                    // The first event is this subscription itself: look again,
                    // for what changed between the first read and now.
                    look |= !std::mem::replace(&mut self.subscribed, true);
                    if !self.events.buffer().contains(&b'\n') {
                        break;
                    }
                }
                if !look {
                    continue;
                }
            }
            self.started = true;
            match Audio::read(&*self.runner) {
                Ok(now) if self.last.as_ref() == Some(&now) => {}
                Ok(now) => {
                    self.last = Some(now.clone());
                    return Some(Ok(now));
                }
                Err(e) => return Some(Err(e)),
            }
        }
    }
}

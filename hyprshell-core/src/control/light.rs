//! The brightness of each output: DDC through `ddcutil` for a monitor,
//! `brightnessctl` for a built-in panel.

use super::{RunError, Runner};

/// How an output is dimmed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Via {
    /// The number of `/dev/i2c-N`.
    Ddc { bus: u32 },
    /// A directory of `/sys/class/backlight`.
    Backlight { device: String },
}

/// An output that can be dimmed, with its last reading in the device's steps.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Light {
    /// Hyprland's name for it, `DP-2`.
    pub output: String,
    pub via: Via,
    pub now: u32,
    pub max: u32,
}

fn is_built_in(output: &str) -> bool {
    ["eDP-", "LVDS-", "DSI-"].iter().any(|kind| output.starts_with(kind))
}

/// Those of `outputs` that can be dimmed. Blocking; `ddcutil` searches every
/// i2c bus, about a second.
pub fn find(runner: &dyn Runner, outputs: &[String]) -> Vec<Light> {
    let (built_in, external): (Vec<_>, Vec<_>) = outputs.iter().partition(|o| is_built_in(o));
    let mut lights = Vec::new();
    // shortcut: the first backlight serves the first panel, look the device
    // up by connector when a machine with two built-in panels turns up.
    if let Some(output) = built_in.first()
        && let Some((device, now, max)) = run(runner, &BACKLIGHTS).as_deref().and_then(backlight)
    {
        lights.push(Light { output: output.to_string(), via: Via::Backlight { device }, now, max });
    }
    if !external.is_empty() {
        let found = run(runner, &["ddcutil", "detect", "--brief"]).unwrap_or_default();
        for (connector, bus) in displays(&found) {
            if external.iter().any(|o| **o == connector)
                && let Some((now, max)) = vcp(runner, bus)
            {
                lights.push(Light { output: connector, via: Via::Ddc { bus }, now, max });
            }
        }
    }
    lights
}

const BACKLIGHTS: [&str; 4] = ["brightnessctl", "--list", "--machine-readable", "--class=backlight"];

fn run(runner: &dyn Runner, argv: &[&str]) -> Option<String> {
    runner.run(argv).inspect_err(|e| tracing::debug!("{e}")).ok()
}

/// `intel_backlight,backlight,19200,20%,96000`, the first line.
fn backlight(output: &str) -> Option<(String, u32, u32)> {
    let mut fields = output.lines().next()?.split(',');
    let (device, _class, now, _percent, max) =
        (fields.next()?, fields.next()?, fields.next()?, fields.next()?, fields.next()?);
    Some((device.to_string(), now.parse().ok()?, max.parse().ok().filter(|m| *m > 0)?))
}

/// The connector and the bus of every monitor that answers. One that does not
/// is listed under `Invalid display`.
fn displays(detect: &str) -> Vec<(String, u32)> {
    detect
        .split("\n\n")
        .map(str::trim)
        .filter(|block| block.starts_with("Display "))
        .filter_map(|block| {
            let field = |name| block.lines().find_map(|l| l.trim().strip_prefix(name)).map(str::trim);
            // `card2-DP-2` is `DP-2` to Hyprland.
            let (_card, connector) = field("DRM connector:")?.split_once('-')?;
            Some((connector.to_string(), field("I2C bus:")?.strip_prefix("/dev/i2c-")?.parse().ok()?))
        })
        .collect()
}

/// `VCP 10 C 59 100`: now 59 of 100.
fn vcp(runner: &dyn Runner, bus: u32) -> Option<(u32, u32)> {
    let reply = run(runner, &["ddcutil", "getvcp", "10", "--brief", "--bus", &bus.to_string()])?;
    let mut words = reply.trim().strip_prefix("VCP 10 C ")?.split(' ');
    let (now, max) = (words.next()?.parse().ok()?, words.next()?.parse().ok()?);
    (max > 0).then_some((now, max))
}

impl Light {
    /// 0 to 1.
    pub fn value(&self) -> f32 {
        self.now as f32 / self.max as f32
    }

    /// What to write for a slider at `value`. Never 0: some panels go black.
    pub fn raw(&self, value: f32) -> u32 {
        ((value.clamp(0., 1.) * self.max as f32).round() as u32).max(1)
    }

    /// The same output read again, `None` when it does not answer. Blocking;
    /// a quarter of a second over DDC.
    pub fn read(&self, runner: &dyn Runner) -> Option<Light> {
        let (now, max) = match &self.via {
            Via::Ddc { bus } => vcp(runner, *bus)?,
            Via::Backlight { .. } => backlight(&run(runner, &BACKLIGHTS)?).map(|(_, now, max)| (now, max))?,
        };
        Some(Light { now, max, ..self.clone() })
    }
}

/// All of them at the same time: each has a bus of its own, and takes a
/// quarter of a second.
pub(super) fn write_all(runner: &dyn Runner, to: &[(Via, u32)]) -> Result<(), RunError> {
    std::thread::scope(|scope| {
        let writes: Vec<_> = to.iter().map(|(via, raw)| scope.spawn(move || write(runner, via, *raw))).collect();
        // Every one is waited for, also after one that failed.
        let done: Vec<_> = writes.into_iter().map(|w| w.join().expect("a write does not panic")).collect();
        done.into_iter().collect()
    })
}

fn write(runner: &dyn Runner, via: &Via, raw: u32) -> Result<(), RunError> {
    let raw = raw.to_string();
    match via {
        // `--noverify`: reading it back would double the time.
        Via::Ddc { bus } => runner.run(&["ddcutil", "setvcp", "10", &raw, "--bus", &bus.to_string(), "--noverify"]),
        Via::Backlight { device } => {
            let device = format!("--device={device}");
            runner.run(&["brightnessctl", "--quiet", "--class=backlight", &device, "set", &raw])
        }
    }
    .map(drop)
}

//! Gamma and night light: `hyprctl hyprsunset`. Checked against the source of
//! hyprsunset 0.4.0. It sends no event, so read it when a panel opens.

use super::{RunError, Runner};
use std::ops::RangeInclusive;
use std::time::Duration;

/// The warmth slider's ends, from the design; it moves in steps of 50.
pub const KELVIN: RangeInclusive<u32> = 2700..=4750;
/// The gamma slider's ends when hyprsunset allows them.
const GAMMA: (f32, f32) = (0.5, 1.5);

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Night {
    /// 1 is neutral.
    pub gamma: f32,
    /// `max-gamma` of `hyprsunset.conf`, 1 without it.
    pub max_gamma: f32,
    /// The warmth, also while it is off.
    pub kelvin: u32,
    /// Night light tints the screen.
    pub on: bool,
}

impl Night {
    /// `None` when hyprsunset does not run. Blocking.
    pub fn read(runner: &dyn Runner) -> Option<Night> {
        let ask = |what: &[&str]| runner.run(&[&["hyprctl", "hyprsunset"][..], what].concat()).ok();
        Some(Night {
            gamma: ask(&["gamma"])?.trim().parse::<f32>().ok()? / 100.,
            // Nothing prints the limit, but the refusal of a word that is no
            // number names it, and changes nothing.
            max_gamma: ask(&["gamma", "max"]).as_deref().and_then(limit).unwrap_or(1.),
            kelvin: ask(&["temperature"])?.trim().parse().ok()?,
            on: ask(&["identity", "get"])?.trim() == "false",
        })
    }

    /// Both ends of the gamma slider.
    pub fn gamma_range(&self) -> RangeInclusive<f32> {
        GAMMA.0..=self.max_gamma.clamp(1., GAMMA.1)
    }
}

/// `… (should be in range 0-100%)` is 1.
fn limit(refusal: &str) -> Option<f32> {
    let (_, end) = refusal.split_once("range 0-")?;
    Some(end.split('%').next()?.parse::<f32>().ok()? / 100.)
}

/// Read it, and start hyprsunset first when it does not run. Blocking.
pub fn start(runner: &dyn Runner) -> Option<Night> {
    if let Some(night) = Night::read(runner) {
        return Some(night);
    }
    // Without `--identity` it starts with a tint of 6000 K.
    runner.start(&["hyprsunset", "--identity"]).inspect_err(|e| tracing::warn!("{e}")).ok()?;
    // It says nothing when its socket is there.
    (0..10).find_map(|_| {
        std::thread::sleep(Duration::from_millis(50));
        Night::read(runner)
    })
}

/// Night light off; the gamma stays. Blocking.
pub fn off(runner: &dyn Runner) -> Result<(), RunError> {
    tell(runner, &["identity"])
}

pub(super) fn set_gamma(runner: &dyn Runner, gamma: f32) -> Result<(), RunError> {
    tell(runner, &["gamma", &format!("{:.0}", gamma.max(GAMMA.0) * 100.)])
}

pub(super) fn set_warmth(runner: &dyn Runner, kelvin: u32) -> Result<(), RunError> {
    tell(runner, &["temperature", &kelvin.to_string()])
}

/// hyprctl exits 0 whatever hyprsunset answers.
fn tell(runner: &dyn Runner, what: &[&str]) -> Result<(), RunError> {
    let argv = [&["hyprctl", "hyprsunset"][..], what].concat();
    match runner.run(&argv)?.trim() {
        "ok" => Ok(()),
        reply => Err(RunError { command: argv.join(" "), why: reply.into() }),
    }
}

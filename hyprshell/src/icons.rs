//! The design's icons that no surface draws yet, by the name of their file in
//! `docs/design/assets/icons`. One ink each: color them with `lettering::icon`
//! or `svg::Style { color }`. The older ones are constants beside their use
//! (`bar.rs`, `control.rs`, `snip.rs`, `lettering::CROSS`).
// Each waits for the surface that shows it.
#![allow(dead_code)]

pub const ARCH: &[u8] = include_bytes!("../assets/icons/arch.svg");
pub const BIN: &[u8] = include_bytes!("../assets/icons/bin.svg");
pub const BOLT: &[u8] = include_bytes!("../assets/icons/bolt.svg");
pub const CHAT: &[u8] = include_bytes!("../assets/icons/chat.svg");
pub const CHECK: &[u8] = include_bytes!("../assets/icons/check.svg");
pub const CHIP: &[u8] = include_bytes!("../assets/icons/chip.svg");
pub const CLOUD: &[u8] = include_bytes!("../assets/icons/cloud.svg");
pub const CLIP: &[u8] = include_bytes!("../assets/icons/clip.svg");
pub const CONTRAST: &[u8] = include_bytes!("../assets/icons/contrast.svg");
pub const COPY: &[u8] = include_bytes!("../assets/icons/copy.svg");
pub const DICE: &[u8] = include_bytes!("../assets/icons/dice.svg");
pub const DOCK: &[u8] = include_bytes!("../assets/icons/dock.svg");
pub const DOWN: &[u8] = include_bytes!("../assets/icons/down.svg");
pub const DRIVE: &[u8] = include_bytes!("../assets/icons/drive.svg");
pub const EXIT: &[u8] = include_bytes!("../assets/icons/exit.svg");
pub const FOLDER: &[u8] = include_bytes!("../assets/icons/folder.svg");
pub const GLARE: &[u8] = include_bytes!("../assets/icons/glare.svg");
pub const HIBERNATE: &[u8] = include_bytes!("../assets/icons/hibernate.svg");
pub const HOUR: &[u8] = include_bytes!("../assets/icons/hour.svg");
pub const KEY: &[u8] = include_bytes!("../assets/icons/key.svg");
pub const KEYS: &[u8] = include_bytes!("../assets/icons/keys.svg");
pub const LOCK: &[u8] = include_bytes!("../assets/icons/lock.svg");
pub const LOOK: &[u8] = include_bytes!("../assets/icons/look.svg");
pub const MIC: &[u8] = include_bytes!("../assets/icons/mic.svg");
pub const MOON: &[u8] = include_bytes!("../assets/icons/moon.svg");
pub const MUTE: &[u8] = include_bytes!("../assets/icons/mute.svg");
pub const NOMIC: &[u8] = include_bytes!("../assets/icons/nomic.svg");
pub const NEXT: &[u8] = include_bytes!("../assets/icons/next.svg");
pub const PACMAN: &[u8] = include_bytes!("../assets/icons/pacman.svg");
pub const PAD: &[u8] = include_bytes!("../assets/icons/pad.svg");
pub const PAUSE: &[u8] = include_bytes!("../assets/icons/pause.svg");
pub const PLAY: &[u8] = include_bytes!("../assets/icons/play.svg");
pub const PLUS: &[u8] = include_bytes!("../assets/icons/plus.svg");
pub const POWER: &[u8] = include_bytes!("../assets/icons/power.svg");
pub const PREV: &[u8] = include_bytes!("../assets/icons/prev.svg");
pub const RAIN: &[u8] = include_bytes!("../assets/icons/rain.svg");
pub const RESTART: &[u8] = include_bytes!("../assets/icons/restart.svg");
pub const SHIELD: &[u8] = include_bytes!("../assets/icons/shield.svg");
pub const SLEEP: &[u8] = include_bytes!("../assets/icons/sleep.svg");
pub const SPEAKER: &[u8] = include_bytes!("../assets/icons/speaker.svg");
pub const SUN: &[u8] = include_bytes!("../assets/icons/sun.svg");
pub const SYNC: &[u8] = include_bytes!("../assets/icons/sync.svg");
pub const TOOL: &[u8] = include_bytes!("../assets/icons/tool.svg");
pub const UP: &[u8] = include_bytes!("../assets/icons/up.svg");

//! A finger that gives a text field the focus brings the keyboard up; a mouse
//! never does.
//!
//! Two things say so together. The compositor tells an input method when a
//! field becomes active (`zwp_input_method_v2`), but not what gave it the
//! focus. So the touchscreen is read beside it: a field that becomes active
//! just after a finger was on the glass was touched. A machine that folds into
//! a tablet has a switch for it, and folded every field counts.
//!
//! Only on a machine that has one of the two ([`devices`]): a session has room
//! for one input method, and on any other machine it stays free. This one
//! changes nothing of what is typed.

use crate::sysbus::Stop;
use rustix::event::{PollFd, PollFlags, poll};
use rustix::ioctl::{Getter, ioctl, opcode};
use std::fs::File;
use std::io::Read;
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle, delegate_noop};
use wayland_protocols_misc::zwp_input_method_v2::client::zwp_input_method_manager_v2::ZwpInputMethodManagerV2;
use wayland_protocols_misc::zwp_input_method_v2::client::zwp_input_method_v2::{self, ZwpInputMethodV2};

/// A field that becomes active this long after a finger was on the glass was
/// touched: some programs say it only when the finger leaves.
const JUST: Duration = Duration::from_millis(600);

/// From `input-event-codes.h`.
const EV_KEY: u16 = 1;
const EV_SW: u16 = 5;
const BTN_TOUCH: u16 = 0x14a;
const SW_TABLET_MODE: u16 = 1;
const INPUT_PROP_DIRECT: usize = 1;
const ABS_MT_POSITION_X: usize = 0x35;
/// The size of a `struct input_event`.
const EVENT: usize = 24;

/// The touchscreens and the switches of a tablet, from the kernel's list.
/// A dry run looks into its folder of stand-ins first, for `input/devices`.
// shortcut: asked once at start; watch /dev/input when somebody plugs one in.
pub fn devices() -> Vec<PathBuf> {
    let fakes = std::env::var_os("HYPRSHELL_FAKES").filter(|_| crate::control::dry_run());
    let fake = fakes.map(|dir| Path::new(&dir).join("input")).filter(|dir| dir.join("devices").is_file());
    let (list, folder) = match fake {
        Some(dir) => (dir.join("devices"), dir),
        None => ("/proc/bus/input/devices".into(), "/dev/input".into()),
    };
    let found = named(&std::fs::read_to_string(list).unwrap_or_default()).into_iter().map(|name| folder.join(name)).collect::<Vec<_>>();
    // Only the group `input` may read them, and that does not change by itself.
    found.into_iter().filter(|path| File::open(path).inspect_err(|e| tracing::warn!("no on-screen keyboard by touch: {}: {e}", path.display())).is_ok()).collect()
}

/// `event5`, for every touchscreen and every such switch in
/// `/proc/bus/input/devices`.
fn named(list: &str) -> Vec<&str> {
    let device = |block: &str| {
        let line = |start: &str| block.lines().find_map(|l| l.strip_prefix(start));
        // Sets of bits: hexadecimal words of 64, the lowest one last.
        let has = |start: &str, bit: usize| {
            let word = line(start).and_then(|words| words.split_whitespace().rev().nth(bit / 64));
            word.and_then(|w| u64::from_str_radix(w, 16).ok()).is_some_and(|w| w >> (bit % 64) & 1 != 0)
        };
        // A touchpad is not where the picture is, a drawing tablet knows no finger.
        let touchscreen = has("B: PROP=", INPUT_PROP_DIRECT) && has("B: ABS=", ABS_MT_POSITION_X);
        touchscreen || has("B: SW=", SW_TABLET_MODE.into())
    };
    list.split("\n\n")
        .filter(|block| device(block))
        .filter_map(|block| block.lines().find_map(|l| l.strip_prefix("H: Handlers="))?.split_whitespace().find(|h| h.starts_with("event")))
        .collect()
}

/// What the devices said.
#[derive(Default)]
struct Glass {
    touched: Option<Instant>,
    /// The machine is folded.
    tablet: bool,
}

impl Glass {
    /// `struct input_event` of the kernel, one after another.
    fn hear(&mut self, events: &[u8], now: Instant) {
        for event in events.chunks_exact(EVENT) {
            // The time comes first.
            let part = |at: usize| u16::from_ne_bytes([event[at], event[at + 1]]);
            match (part(16), part(18)) {
                (EV_KEY, BTN_TOUCH) => self.touched = Some(now),
                (EV_SW, SW_TABLET_MODE) => self.tablet = event[20..24] != [0; 4],
                _ => {}
            }
        }
    }

    /// Whether a field that becomes active now wants the keyboard.
    fn wants(&self, now: Instant) -> bool {
        self.tablet || self.touched.is_some_and(|at| now.duration_since(at) <= JUST)
    }
}

/// Every time a touched field became active. Blocks in between, and wakes with
/// every touch.
pub struct Touches {
    devices: Vec<File>,
    glass: Glass,
    queue: EventQueue<Fields>,
    fields: Fields,
    /// Closed when nobody listens any more.
    ended: UnixStream,
}

impl Touches {
    /// Dropping the [`Stop`] ends it.
    pub fn connect(devices: &[PathBuf]) -> Result<(Self, Stop), String> {
        let open = |path: &PathBuf| File::open(path).map_err(|e| format!("{}: {e}", path.display()));
        let devices = devices.iter().map(open).collect::<Result<Vec<_>, _>>()?;
        let tablet = devices.iter().any(folded);
        let connection = Connection::connect_to_env().map_err(|e| e.to_string())?;
        let (globals, queue) = registry_queue_init::<Fields>(&connection).map_err(|e| e.to_string())?;
        let qh = queue.handle();
        let manager: ZwpInputMethodManagerV2 = globals.bind(&qh, 1..=1, ()).map_err(|_| "the compositor takes no input method")?;
        let seat: WlSeat = globals.bind(&qh, 1..=1, ()).map_err(|e| e.to_string())?;
        manager.get_input_method(&seat, &qh, ());
        let (ended, end) = UnixStream::pair().map_err(|e| e.to_string())?;
        let stop = Stop::new(move || drop(end));
        Ok((Self { devices, glass: Glass { tablet, touched: None }, queue, fields: Fields::default(), ended }, stop))
    }

    /// `false` at the end.
    fn wait(&mut self) -> Result<bool, String> {
        let text = |e: &dyn std::fmt::Display| e.to_string();
        self.queue.flush().map_err(|e| text(&e))?;
        // `None`: something is in the queue already.
        let Some(reading) = self.queue.prepare_read() else { return Ok(true) };
        let socket = reading.connection_fd();
        let fds = [self.ended.as_fd(), socket].into_iter().chain(self.devices.iter().map(|d| d.as_fd()));
        let mut fds: Vec<PollFd> = fds.map(|fd| PollFd::from_borrowed_fd(fd, PollFlags::IN)).collect();
        // Another input method was there first: only the end is waited for.
        if self.fields.refused {
            fds.truncate(1);
        }
        while let Err(e) = poll(&mut fds, None) {
            if e != rustix::io::Errno::INTR {
                return Err(text(&e));
            }
        }
        let ready: Vec<bool> = fds.iter().map(|fd| !fd.revents().is_empty()).collect();
        drop(fds);
        if ready[0] {
            return Ok(false);
        }
        // The finger before the field that it gave the focus.
        let mut events = [0; EVENT * 64];
        for (device, _) in self.devices.iter().zip(&ready[2..]).filter(|(_, ready)| **ready) {
            let mut device: &File = device;
            match device.read(&mut events).map_err(|e| text(&e))? {
                0 => return Err("a touchscreen is gone".into()),
                read => self.glass.hear(&events[..read], Instant::now()),
            }
        }
        if ready[1] {
            reading.read().map_err(|e| text(&e))?;
        }
        Ok(true)
    }
}

impl Iterator for Touches {
    type Item = Result<(), String>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let Err(e) = self.queue.dispatch_pending(&mut self.fields) {
                return Some(Err(e.to_string()));
            }
            if std::mem::take(&mut self.fields.active) && self.glass.wants(Instant::now()) {
                return Some(Ok(()));
            }
            match self.wait() {
                Ok(true) => {}
                Ok(false) => return None,
                Err(e) => return Some(Err(e)),
            }
        }
    }
}

/// Whether this switch is on now. `false` for any other device.
fn folded(device: &File) -> bool {
    // SAFETY: `EVIOCGSW(8)`, which fills those 8 bytes.
    let get = unsafe { Getter::<{ opcode::read::<[u8; 8]>(b'E', 0x1b) }, [u8; 8]>::new() };
    unsafe { ioctl(device, get) }.is_ok_and(|on| on[0] & 1 << SW_TABLET_MODE != 0)
}

/// What the compositor says of the text fields.
#[derive(Default)]
struct Fields {
    entered: bool,
    /// One became active.
    active: bool,
    refused: bool,
}

impl Dispatch<ZwpInputMethodV2, ()> for Fields {
    fn event(fields: &mut Self, _: &ZwpInputMethodV2, event: zwp_input_method_v2::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        use zwp_input_method_v2::Event;
        match event {
            Event::Activate => fields.entered = true,
            Event::Deactivate => fields.entered = false,
            // What was said before holds from here on.
            Event::Done => fields.active |= std::mem::take(&mut fields.entered),
            Event::Unavailable => {
                tracing::info!("another input method runs: the on-screen keyboard does not come up by itself");
                fields.refused = true;
            }
            _ => {}
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for Fields {
    fn event(_: &mut Self, _: &WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}

delegate_noop!(Fields: ignore WlSeat);
delegate_noop!(Fields: ignore ZwpInputMethodManagerV2);

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = "\
I: Bus=0003 Vendor=046d Product=c52b Version=0111
N: Name=\"A touchpad\"
H: Handlers=mouse1 event8 
B: PROP=5
B: ABS=6e0800001000003

I: Bus=0003 Vendor=2222 Product=0001 Version=0111
N: Name=\"A touchscreen\"
H: Handlers=mouse2 event9 
B: PROP=2
B: ABS=260800000000003

I: Bus=0003 Vendor=056a Product=0001 Version=0111
N: Name=\"A drawing tablet with a screen\"
H: Handlers=event10 
B: PROP=2
B: ABS=1000003

I: Bus=0019 Vendor=0000 Product=0000 Version=0000
N: Name=\"Intel HID switches\"
H: Handlers=event11 
B: PROP=0
B: SW=2

I: Bus=0000 Vendor=0000 Product=0000 Version=0000
N: Name=\"HDA NVidia HDMI/DP\"
H: Handlers=event12 
B: PROP=0
B: SW=140
";

    fn event(kind: u16, code: u16, value: i32) -> Vec<u8> {
        [&[7; 16][..], &kind.to_ne_bytes(), &code.to_ne_bytes(), &value.to_ne_bytes()].concat()
    }

    #[test]
    fn touchscreens_and_tablet_switches_are_found_and_touchpads_are_not() {
        assert_eq!(named(LIST), ["event9", "event11"]);
        assert!(named("").is_empty());
    }

    #[test]
    fn a_field_counts_just_after_a_finger() {
        let (mut glass, start) = (Glass::default(), Instant::now());
        let at = |ms| start + Duration::from_millis(ms);
        assert!(!glass.wants(at(0)), "a mouse");
        // A place, then the finger, in one read.
        glass.hear(&[event(3, 0x35, 400), event(EV_KEY, BTN_TOUCH, 1), event(0, 0, 0)].concat(), at(1000));
        assert!(glass.wants(at(1100)));
        assert!(glass.wants(at(1600)));
        assert!(!glass.wants(at(1601)), "a mouse, later");
        // Held for long: some programs answer when it leaves.
        glass.hear(&event(EV_KEY, BTN_TOUCH, 0), at(5000));
        assert!(glass.wants(at(5100)));
    }

    #[test]
    fn folded_every_field_counts() {
        let (mut glass, now) = (Glass::default(), Instant::now());
        glass.hear(&event(EV_SW, SW_TABLET_MODE, 1), now);
        assert!(glass.wants(now));
        glass.hear(&event(EV_SW, SW_TABLET_MODE, 0), now);
        assert!(!glass.wants(now));
        glass.hear(&event(EV_SW, 0, 1), now);
        assert!(!glass.wants(now), "a lid");
    }
}

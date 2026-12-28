//! The way to the focused window: a client of `zwp_virtual_keyboard_v1` on a
//! connection of its own, on one thread, for as long as the keyboard is open.
//!
//! Not a helper program: modifiers and held keys are a state, so it would
//! have to live just as long, and be started, watched and told through a pipe
//! what a channel tells a thread. It would help in one case: Hyprland 0.57.2
//! does not let go of the keys of a client that dies. A shell killed with a
//! finger on a key leaves that key repeating until the next one, and its next
//! press is swallowed. Not the shell's own connection: `iced_exwlshell` hands
//! none out.
//!
//! `ydotool`, which Quickshell used, types at the kernel and so into every
//! session; this types only in the compositor of `WAYLAND_DISPLAY`. A dry run
//! types only in a compositor that is a window of another one.

use super::{Stroke, board::xkb_code};
use crate::control::dry::dry_run;
use rustix::fs::{MemfdFlags, memfd_create};
use std::fs::File;
use std::io::Write;
use std::os::fd::AsFd;
use std::sync::mpsc;
use std::time::Instant;
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_keyboard::{KeyState, KeymapFormat};
use wayland_client::protocol::wl_output::{self, WlOutput};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle, delegate_noop};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1;
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1;
use xkbcommon::xkb;

/// Dropping it ends the thread: what is down goes up, and the keyboard is gone.
#[derive(Clone, Debug)]
pub struct Door(mpsc::Sender<Stroke>);

impl Door {
    /// Blocks for two answers of the compositor.
    pub fn open(keymap: String) -> Result<Door, String> {
        let (tx, rx) = mpsc::channel();
        let (ready, answer) = mpsc::channel();
        std::thread::Builder::new()
            .name("osk".into())
            .spawn(move || match Keyboard::connect(&keymap) {
                Ok(mut keyboard) => {
                    let _ = ready.send(Ok(()));
                    for stroke in rx {
                        if let Err(e) = keyboard.press(stroke) {
                            return tracing::warn!("on-screen keyboard: {e}");
                        }
                    }
                    keyboard.leave();
                }
                Err(e) => drop(ready.send(Err(e))),
            })
            .map_err(|e| e.to_string())?;
        answer.recv().map_err(|e| e.to_string())??;
        Ok(Door(tx))
    }

    /// `false` once the compositor no longer listens.
    pub fn send(&self, strokes: Vec<Stroke>) -> bool {
        strokes.into_iter().all(|s| self.0.send(s).is_ok())
    }
}

struct Keyboard {
    /// `None` in a dry run on a real session: what it would do is logged.
    device: Option<ZwpVirtualKeyboardV1>,
    queue: EventQueue<Names>,
    names: Names,
    /// Says which modifiers a stroke changed.
    state: xkb::State,
    start: Instant,
    down: Vec<u16>,
}

impl Keyboard {
    fn connect(keymap: &str) -> Result<Self, String> {
        let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let map = xkb::Keymap::new_from_string(&context, keymap.to_string(), xkb::KEYMAP_FORMAT_TEXT_V1, xkb::KEYMAP_COMPILE_NO_FLAGS)
            .ok_or("cannot read the keymap")?;
        let connection = Connection::connect_to_env().map_err(|e| e.to_string())?;
        let (globals, mut queue) = registry_queue_init::<Names>(&connection).map_err(|e| e.to_string())?;
        let qh = queue.handle();
        let mut names = Names::default();
        if dry_run() {
            for global in globals.contents().clone_list().iter().filter(|g| g.interface == "wl_output") {
                // Version 4 is the first that says the output's name.
                let _: WlOutput = globals.registry().bind(global.name, 4, &qh, ());
            }
            queue.roundtrip(&mut names).map_err(|e| e.to_string())?;
        }
        // Hyprland names an output that is a window `WAYLAND-1`.
        let device = if dry_run() && !names.0.iter().any(|n| n.starts_with("WAYLAND-")) {
            None
        } else {
            let manager: ZwpVirtualKeyboardManagerV1 =
                globals.bind(&qh, 1..=1, ()).map_err(|_| "the compositor has no virtual keyboard")?;
            let seat: WlSeat = globals.bind(&qh, 1..=1, ()).map_err(|e| e.to_string())?;
            let device = manager.create_virtual_keyboard(&seat, &qh, ());
            // The size counts the zero at the end, as `wl_keyboard.keymap` does.
            let mut file = File::from(memfd_create("hyprshell-keymap", MemfdFlags::CLOEXEC).map_err(|e| e.to_string())?);
            file.write_all(keymap.as_bytes()).and_then(|()| file.write_all(&[0])).map_err(|e| e.to_string())?;
            device.keymap(KeymapFormat::XkbV1 as u32, file.as_fd(), keymap.len() as u32 + 1);
            Some(device)
        };
        if let Some(device) = &device {
            clear(device);
        }
        // Also what the compositor has against any of it.
        queue.roundtrip(&mut names).map_err(|e| e.to_string())?;
        Ok(Self { device, queue, names, state: xkb::State::new(&map), start: Instant::now(), down: Vec::new() })
    }

    fn press(&mut self, Stroke { code, down }: Stroke) -> Result<(), String> {
        let Some(device) = &self.device else {
            tracing::info!("dry run: key {code} {}", if down { "down" } else { "up" });
            return Ok(());
        };
        self.down.retain(|c| *c != code);
        if down {
            self.down.push(code);
        }
        let (state, direction) = match down {
            true => (KeyState::Pressed, xkb::KeyDirection::Down),
            false => (KeyState::Released, xkb::KeyDirection::Up),
        };
        device.key(self.start.elapsed().as_millis() as u32, code.into(), state as u32);
        if self.state.update_key(xkb_code(code), direction) != 0 {
            let mods = |which| self.state.serialize_mods(which);
            device.modifiers(
                mods(xkb::STATE_MODS_DEPRESSED),
                mods(xkb::STATE_MODS_LATCHED),
                mods(xkb::STATE_MODS_LOCKED),
                self.state.serialize_layout(xkb::STATE_LAYOUT_EFFECTIVE),
            );
        }
        self.queue.roundtrip(&mut self.names).map_err(|e| e.to_string()).map(drop)
    }

    /// Whatever is down goes up first, the last one before its modifiers.
    fn leave(&mut self) {
        for code in self.down.clone().into_iter().rev() {
            let _ = self.press(Stroke { code, down: false });
        }
        if let Some(device) = &self.device {
            clear(device);
            let _ = self.queue.roundtrip(&mut self.names);
        }
    }
}

/// No modifier, no caps lock: Hyprland does not take them back when their
/// keyboard leaves, and the window would go on typing capitals with the next.
fn clear(device: &ZwpVirtualKeyboardV1) {
    device.modifiers(0, 0, 0, 0);
}

/// The outputs' names.
#[derive(Default)]
struct Names(Vec<String>);

impl Dispatch<WlOutput, ()> for Names {
    fn event(names: &mut Self, _: &WlOutput, event: wl_output::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_output::Event::Name { name } = event {
            names.0.push(name);
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for Names {
    fn event(_: &mut Self, _: &WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}

delegate_noop!(Names: ignore WlSeat);
delegate_noop!(Names: ignore ZwpVirtualKeyboardManagerV1);
delegate_noop!(Names: ignore ZwpVirtualKeyboardV1);

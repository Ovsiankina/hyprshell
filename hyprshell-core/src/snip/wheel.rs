//! A pointer that is no device, to turn the wheel over a window: a client of
//! `zwlr_virtual_pointer_v1` on a connection of its own. It moves the one
//! pointer the user has. A dry run does so only in a compositor that is a
//! window of another one, as `osk::Door` does.

use crate::control::dry::dry_run;
use std::time::Instant;
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_output::{self, WlOutput};
use wayland_client::protocol::wl_pointer::{Axis, AxisSource};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle, delegate_noop};
use wayland_protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1;
use wayland_protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1;

/// What one notch scrolls, as libinput and Hyprland count it.
const NOTCH: f64 = 15.0;

pub(super) struct Wheel {
    device: ZwlrVirtualPointerV1,
    queue: EventQueue<Names>,
    names: Names,
    start: Instant,
}

impl Wheel {
    /// Its places count from the corner of this output.
    pub fn new(output: &str) -> Result<Self, String> {
        let connection = Connection::connect_to_env().map_err(|e| e.to_string())?;
        let (globals, mut queue) = registry_queue_init::<Names>(&connection).map_err(|e| e.to_string())?;
        let qh = queue.handle();
        let mut outputs = Vec::new();
        for global in globals.contents().clone_list().iter().filter(|g| g.interface == "wl_output") {
            // Version 4 is the first that says the output's name.
            let bound: WlOutput = globals.registry().bind(global.name, 4, &qh, outputs.len());
            outputs.push(bound);
        }
        let mut names = Names(vec![String::new(); outputs.len()]);
        queue.roundtrip(&mut names).map_err(|e| e.to_string())?;
        if dry_run() && !names.0.iter().any(|n| n.starts_with("WAYLAND-")) {
            return Err("dry run: the pointer is a person's".into());
        }
        let on = names.0.iter().position(|n| n == output).map(|i| &outputs[i]).ok_or("the monitor is gone")?;
        let manager: ZwlrVirtualPointerManagerV1 = globals.bind(&qh, 2..=2, ()).map_err(|_| "the compositor has no virtual pointer")?;
        let device = manager.create_virtual_pointer_with_output(None::<&WlSeat>, Some(on), &qh, ());
        Ok(Self { device, queue, names, start: Instant::now() })
    }

    fn time(&self) -> u32 {
        self.start.elapsed().as_millis() as u32
    }

    /// End the group of events, and wait until the compositor has it.
    fn frame(&mut self) -> Result<(), String> {
        self.device.frame();
        self.queue.roundtrip(&mut self.names).map(drop).map_err(|e| e.to_string())
    }

    /// `size` is that of the output.
    pub fn go(&mut self, (x, y): (i32, i32), size: (i32, i32)) -> Result<(), String> {
        let whole = |v: i32| v.max(0) as u32;
        self.device.motion_absolute(self.time(), whole(x), whole(y), whole(size.0), whole(size.1));
        self.frame()
    }

    /// Downwards.
    pub fn turn(&mut self, notches: i32) -> Result<(), String> {
        self.device.axis_source(AxisSource::Wheel);
        self.device.axis_discrete(self.time(), Axis::VerticalScroll, f64::from(notches) * NOTCH, notches);
        self.frame()
    }
}

impl Drop for Wheel {
    fn drop(&mut self) {
        self.device.destroy();
        let _ = self.queue.roundtrip(&mut self.names);
    }
}

/// The outputs' names, in the order they were bound.
struct Names(Vec<String>);

impl Dispatch<WlOutput, usize> for Names {
    fn event(names: &mut Self, _: &WlOutput, event: wl_output::Event, i: &usize, _: &Connection, _: &QueueHandle<Self>) {
        if let (wl_output::Event::Name { name }, Some(to)) = (event, names.0.get_mut(*i)) {
            *to = name;
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for Names {
    fn event(_: &mut Self, _: &WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}

delegate_noop!(Names: ignore WlSeat);
delegate_noop!(Names: ignore ZwlrVirtualPointerManagerV1);
delegate_noop!(Names: ignore ZwlrVirtualPointerV1);

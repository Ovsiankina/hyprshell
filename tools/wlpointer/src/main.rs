//! `wlpointer`: move, click, drag and scroll inside a nested test compositor.
//!
//! A client of `zwlr_virtual_pointer_v1`, so it acts on the compositor named by
//! `WAYLAND_DISPLAY` and on nothing else. It refuses a compositor that is not a
//! window of another one: in a normal shell `WAYLAND_DISPLAY` is the desktop in
//! use, and one forgotten `export` would take its user's pointer.

mod action;

use action::{Action, Button, Output, Point};
use std::io::{BufRead, BufReader, Read};
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, ExitCode, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_output::{self, WlOutput};
use wayland_client::protocol::wl_pointer::{Axis, AxisSource, ButtonState};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle, delegate_noop};
use wayland_protocols::xdg::xdg_output::zv1::client::zxdg_output_manager_v1::ZxdgOutputManagerV1;
use wayland_protocols::xdg::xdg_output::zv1::client::zxdg_output_v1::{self, ZxdgOutputV1};
use wayland_protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1;
use wayland_protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1;

/// Between the parts of a click, so a client handles them one by one.
const BEAT: Duration = Duration::from_millis(20);
/// What one wheel notch scrolls, as libinput and Hyprland count it.
const NOTCH: f64 = 15.0;
/// A button nobody releases is released after this, so no holder is left behind.
const LONGEST_HOLD: Duration = Duration::from_secs(60);

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let action = match action::parse(&args.iter().map(String::as_str).collect::<Vec<_>>()) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("wlpointer: {e}\n{}", action::USAGE);
            return ExitCode::from(2);
        }
    };
    match run(action) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("wlpointer: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(action: Action) -> Result<(), String> {
    let display = std::env::var("WAYLAND_DISPLAY")
        .ok()
        .filter(|d| !d.is_empty())
        .ok_or("WAYLAND_DISPLAY is not set; name the nested compositor's display")?;
    match action {
        // The one reader of a holder is `press`, which waits for this answer.
        Action::Hold(b) => {
            if let Err(e) = hold(&display, b) {
                println!("{e}");
            }
            return Ok(());
        }
        _ => println!("wlpointer: acting on {display}"),
    }
    match action {
        Action::Down(b) => return press(&display, b),
        Action::Up(b) if release(&display, b) => return Ok(()),
        Action::Up(b) => return Err(format!("the {} button is not down", b.name())),
        _ => {}
    }
    let mut pointer = Pointer::connect().map_err(|e| format!("{display}: {e}"))?;
    match action {
        Action::Move(p) => pointer.go(p)?,
        Action::Click(p, b) => {
            pointer.go(p)?;
            std::thread::sleep(BEAT);
            pointer.button(b, ButtonState::Pressed)?;
            std::thread::sleep(BEAT);
            pointer.button(b, ButtonState::Released)?;
        }
        Action::Drag { from, to, steps, ms } => {
            let path = action::path(from, to, steps);
            // Before anything moves: a drag cut short is a drop in the wrong place.
            for p in &path {
                action::absolute(&pointer.state.outputs, *p)?;
            }
            pointer.go(from)?;
            std::thread::sleep(BEAT);
            pointer.button(Button::Left, ButtonState::Pressed)?;
            for p in path {
                std::thread::sleep(Duration::from_millis(ms.into()) / steps);
                pointer.go(p)?;
            }
            std::thread::sleep(BEAT);
            pointer.button(Button::Left, ButtonState::Released)?;
        }
        Action::Scroll(p, notches) => {
            pointer.go(p)?;
            std::thread::sleep(BEAT);
            pointer.scroll(notches)?;
        }
        Action::Down(_) | Action::Up(_) | Action::Hold(_) => unreachable!("handled above"),
    }
    Ok(())
}

// Hyprland releases the buttons of a virtual pointer when its client leaves, so
// a button stays down only as long as a process does: `down` starts one and
// `up` ends it through a socket.

fn holder(display: &str, button: Button) -> Result<PathBuf, String> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").ok_or("XDG_RUNTIME_DIR is not set")?;
    let name = format!("wlpointer-{}-{}.sock", display.replace('/', "_"), button.name());
    Ok(PathBuf::from(dir).join(name))
}

fn press(display: &str, button: Button) -> Result<(), String> {
    release(display, button);
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut child = Command::new(exe)
        .args(["hold", button.name()])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut answer = String::new();
    let stdout = child.stdout.take().ok_or("the holder has no output")?;
    BufReader::new(stdout).read_line(&mut answer).map_err(|e| e.to_string())?;
    match answer.trim_end() {
        "down" => Ok(()),
        "" => Err("the holder died".into()),
        problem => Err(problem.into()),
    }
}

fn hold(display: &str, button: Button) -> Result<(), String> {
    let path = holder(display, button)?;
    let mut pointer = Pointer::connect().map_err(|e| format!("{display}: {e}"))?;
    let _ = std::fs::remove_file(&path); // left by a holder that was killed
    let listener = UnixListener::bind(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    pointer.button(button, ButtonState::Pressed)?;
    println!("down");
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || tx.send(listener.accept()));
    // Kept open until the button is up: its end is what `release` waits for.
    let _asked = rx.recv_timeout(LONGEST_HOLD);
    let _ = pointer.button(button, ButtonState::Released);
    let _ = std::fs::remove_file(&path);
    Ok(())
}

/// True when a holder was there and has let go.
fn release(display: &str, button: Button) -> bool {
    let Ok(path) = holder(display, button) else { return false };
    let Ok(mut stream) = UnixStream::connect(path) else { return false };
    stream.read_to_end(&mut Vec::new()).is_ok()
}

struct Pointer {
    device: ZwlrVirtualPointerV1,
    state: State,
    queue: EventQueue<State>,
    start: Instant,
}

impl Pointer {
    fn connect() -> Result<Self, String> {
        let connection = Connection::connect_to_env().map_err(|e| e.to_string())?;
        let (globals, mut queue) =
            registry_queue_init::<State>(&connection).map_err(|e| e.to_string())?;
        let qh = queue.handle();
        let xdg: ZxdgOutputManagerV1 = globals.bind(&qh, 2..=3, ()).map_err(|e| e.to_string())?;
        let mut state = State::default();
        for global in globals.contents().clone_list() {
            if global.interface == "wl_output" {
                let index = state.outputs.len();
                state.outputs.push(Output::default());
                // Version 4 is the first that says the output's name.
                let output: WlOutput = globals.registry().bind(global.name, 4, &qh, index);
                xdg.get_xdg_output(&output, &qh, index);
            }
        }
        queue.roundtrip(&mut state).map_err(|e| e.to_string())?;
        if !action::nested(&state.outputs) {
            let names: Vec<_> = state.outputs.iter().map(|o| o.name.as_str()).collect();
            return Err(format!(
                "not a nested compositor (outputs: {}), its pointer is a person's; refused",
                names.join(", ")
            ));
        }
        let manager: ZwlrVirtualPointerManagerV1 =
            globals.bind(&qh, 1..=2, ()).map_err(|e| e.to_string())?;
        let device = manager.create_virtual_pointer(None, &qh, ());
        Ok(Self { device, state, queue, start: Instant::now() })
    }

    fn now(&self) -> u32 {
        self.start.elapsed().as_millis() as u32
    }

    /// End the group of events and wait until the compositor has handled it.
    fn frame(&mut self) -> Result<(), String> {
        self.device.frame();
        self.queue.roundtrip(&mut self.state).map_err(|e| e.to_string())?;
        Ok(())
    }

    fn go(&mut self, p: Point) -> Result<(), String> {
        let (x, y, w, h) = action::absolute(&self.state.outputs, p)?;
        self.device.motion_absolute(self.now(), x, y, w, h);
        self.frame()
    }

    fn button(&mut self, button: Button, state: ButtonState) -> Result<(), String> {
        self.device.button(self.now(), button as u32, state);
        self.frame()
    }

    fn scroll(&mut self, notches: i32) -> Result<(), String> {
        let axis = Axis::VerticalScroll;
        self.device.axis_source(AxisSource::Wheel);
        self.device.axis_discrete(self.now(), axis, f64::from(notches) * NOTCH, notches);
        self.frame()
    }
}

#[derive(Default)]
struct State {
    outputs: Vec<Output>,
}

impl Dispatch<WlOutput, usize> for State {
    fn event(
        state: &mut Self,
        _: &WlOutput,
        event: wl_output::Event,
        index: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_output::Event::Name { name } = event {
            state.outputs[*index].name = name;
        }
    }
}

impl Dispatch<ZxdgOutputV1, usize> for State {
    fn event(
        state: &mut Self,
        _: &ZxdgOutputV1,
        event: zxdg_output_v1::Event,
        index: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zxdg_output_v1::Event::LogicalPosition { x, y } => state.outputs[*index].pos = (x, y),
            zxdg_output_v1::Event::LogicalSize { width, height } => {
                state.outputs[*index].size = (width, height);
            }
            _ => {}
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(State: ignore ZxdgOutputManagerV1);
delegate_noop!(State: ignore ZwlrVirtualPointerManagerV1);
delegate_noop!(State: ignore ZwlrVirtualPointerV1);

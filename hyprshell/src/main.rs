//! hyprshell: layer-shell surfaces per monitor, one per role. So far a
//! shader-drawn clock and the test surface of the slate design.
//!
//! Data flow: events -> `State` -> `ViewModel` (plain data) -> per-surface
//! diff -> only surfaces whose view changed are redrawn.

mod buttons;
mod clock;
mod control;
mod face;
mod lettering;
mod options;
mod plate;
mod quads;
mod quit;
mod wall;
mod bar;
mod field;
mod hit;
mod side;
mod subscriptions;
mod swirl;
mod toasts;

use hyprshell_core::clock::ClockTime;
use hyprshell_core::config::{self, Anchor as Position, Config, Look};
use hyprshell_core::control::{self as machine, Audio, Awake, Light, Night, Runner, Writer};
use hyprshell_core::controls::Order;
use hyprshell_core::ctl::Command;
use hyprshell_core::hypr;
use hyprshell_core::notify::{self, Note, Signal};
use hyprshell_core::state::State;
use hyprshell_core::view::{ClockView, ViewModel};
use hyprshell_core::Side;
use hyprshell_core::FocusedWindow;
use hyprshell_core::vitals::trace;
use iced::widget::shader;
use iced::{Color, Element, Length, Subscription, Task, window};
use iced_exwlshell::redraw::Scope;
use iced_exwlshell::reexport::{
    Anchor, KeyboardInteractivity, Layer, LayerSize, Margin, NewLayerShellSettings, OutputOption,
};
use iced_exwlshell::settings::{ExWlSettings, LayerShellSettings, StartMode};
use iced_exwlshell::to_layer_message;
use iced_wayland_subscriber::shell::{ShellEvent, ShellReceiver};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tracing_subscriber::EnvFilter;

const NAMESPACE: &str = "hyprshell";

fn main() -> iced_exwlshell::Result {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("hyprshell=info,hyprshell_core=info")),
        )
        .init();

    // shortcut: no clipboard, so nothing can be pasted into a field; turn the
    // worker thread on when the launcher needs paste.
    iced_exwlshell::disable_clipboard();
    let (shell_broadcast, shell_events) = iced_exwlshell::shell::channel();
    let config_path = Config::default_path();

    iced_exwlshell::daemon(
        move || App::boot(config_path.clone(), shell_events.clone()),
        NAMESPACE,
        App::update,
        App::view,
    )
    .style(App::style)
    .subscription(App::subscription)
    .redraw_scope(App::redraw_scope)
    .wl_settings(ExWlSettings {
        layer_settings: LayerShellSettings {
            // No surface at boot; one is opened per output as outputs appear.
            start_mode: StartMode::Background,
            ..Default::default()
        },
        shell_broadcast,
        ..Default::default()
    })
    .font(include_bytes!("../assets/fonts/SlateGrid-Regular.ttf").as_slice())
    .font(include_bytes!("../assets/fonts/SlateDots-Regular.ttf").as_slice())
    .font(include_bytes!("../assets/fonts/GemunuLibre-Regular.ttf").as_slice())
    .font(include_bytes!("../assets/fonts/GemunuLibre-SemiBold.ttf").as_slice())
    .run()
}

#[to_layer_message(multi)]
#[derive(Debug, Clone)]
pub enum Message {
    Shell(ShellEvent),
    WindowClosed(window::Id),
    ConfigLoaded(Result<Config, String>),
    Hypr(hypr::Event),
    HyprDisconnected,
    HyprDefaults(hypr::Defaults),
    /// A fresh `j/monitors` and `j/workspaces`: the bar's dots and the
    /// fullscreen flags.
    HyprState(Option<(Vec<hypr::Monitor>, Vec<hypr::Workspace>, Vec<hypr::Client>)>),
    /// Asked once at start: how to write a dispatch, and what has the focus.
    HyprStart(hypr::ConfigProvider, Option<hypr::Client>),
    Vitals(Vec<hyprshell_core::vitals::Reading>),
    /// One column of every heartbeat.
    Trace,
    Media(Option<hyprshell_core::media::Media>),
    Updates(hyprshell_core::updates::Updates),
    /// A click on a numbered dot of the bar.
    Workspace(u32),
    Ctl(Command),
    Tick,
    /// One frame of the eased hand movement after a tick, progress `0..=1`,
    /// tagged with the tick generation that started the burst.
    Ease { generation: u64, progress: f32 },
    /// One frame of the paint, from its own timer.
    Paint,
    /// One frame of something moving, while anything moves.
    Motion,
    /// The focused monitor, asked for when the field is to open.
    FieldAt(Option<String>),
    /// The focused monitor, asked for when a side panel is to open.
    SideAt(Side, Option<String>),
    SideClose(Side),
    /// The focused monitor, asked for when the quit menu is to open.
    QuitAt(Option<String>),
    /// An arrow on a surface that holds the keyboard: down for 1, up for -1.
    Arrow(window::Id, isize),
    /// Enter on a surface that holds the keyboard.
    Enter(window::Id),
    /// The pointer is over an entry of the quit menu, at this place on it.
    QuitPointer(usize, (i32, i32)),
    /// A click on an entry of the quit menu.
    QuitPick(usize),
    /// The shell got the name: notifications come to it from here on.
    NotesServer(Arc<notify::Server>),
    /// A notification, and the monitor that has the focus.
    NoteArrived(Note, Option<String>),
    /// Its sender took it back.
    NoteWithdrawn(u32),
    NoteClick(u32, toasts::Click),
    /// How far down the pointer is on the cards, `None` when it left them.
    NotePointer(Option<f32>),
    /// A hand on the control menu.
    Touch(control::Touch),
    /// The outputs that can be dimmed.
    Lights(Vec<Light>),
    /// One of them read again.
    LightRead(Option<Light>),
    NightRead(Option<Night>),
    Audio(Option<Audio>),
    Net(hyprshell_core::net::Net),
    Bluetooth(hyprshell_core::bluetooth::Bluetooth),
    AwakeHeld(Option<Arc<Awake>>),
    /// The config file has this look now, or could not be written.
    Saved(Look),
    /// An arrow sideways on a surface that holds the keyboard: right for 1.
    Nudge(window::Id, f32),
    /// The time the view-model asked to be woken at.
    Wake,
    /// Esc on a surface that holds the keyboard.
    Escape(window::Id),
    FieldInput(String),
    FieldClose,
    /// A surface got its first configure and has a widget tree.
    Opened(window::Id),
    /// Emitted by `reconcile` for every surface whose view changed; the only
    /// message the redraw scope maps to a window.
    Redraw(window::Id),
}

/// What a surface shows. One surface per output per role.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Role {
    Clock,
    Side(Side),
    Field,
    Bar,
    Wall,
    Quit,
    Toasts,
}

/// Output name and role.
type Key = (String, Role);

/// Where a surface sits on its output. A change is a new layout request.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Place {
    size: LayerSize,
    anchor: Anchor,
    margin: Margin,
}

impl Place {
    /// A fixed size at a position, `margin` away from the anchored edges.
    fn at(position: Position, size: (u32, u32), margin: u32) -> Self {
        Self { size: LayerSize::px(size.0, size.1), anchor: layer_anchor(position), margin: layer_margin(position, margin) }
    }
}

/// Every surface a view-model asks for.
fn places(vm: &ViewModel) -> BTreeMap<Key, Place> {
    let clocks = vm.surfaces.iter().map(|(name, v)| {
        ((name.clone(), Role::Clock), Place::at(v.anchor, (v.size, v.size), v.margin))
    });
    let sides = vm.sides.keys().map(|(name, side)| {
        let edge = match side {
            Side::Left => Anchor::Left,
            Side::Right => Anchor::Right,
        };
        // No margin for the bar: with an exclusive zone of 0 the compositor
        // already ends the panel where the bar begins.
        let place = Place { size: LayerSize::fill_height(side::WIDTH), anchor: Anchor::Top | Anchor::Bottom | edge, margin: Margin::default() };
        ((name.clone(), Role::Side(*side)), place)
    });
    let field = vm.field.iter().map(|f| {
        ((f.output.clone(), Role::Field), Place::at(Position::Top, field::SIZE, field::MARGIN))
    });
    let bars = vm.bars.keys().map(|name| {
        let place = Place {
            size: LayerSize::fill_width(bar::HEIGHT),
            anchor: Anchor::Bottom | Anchor::Left | Anchor::Right,
            margin: Margin::default(),
        };
        ((name.clone(), Role::Bar), place)
    });
    let walls = vm.walls.keys().map(|name| {
        let place = Place { size: LayerSize::FILL, anchor: Anchor::all(), margin: Margin::default() };
        ((name.clone(), Role::Wall), place)
    });
    let quit = vm.quit.iter().map(|q| {
        let margin = Margin { top: quit::top(q.size.1), ..Margin::default() };
        ((q.output.clone(), Role::Quit), Place { size: LayerSize::px(quit::SIZE.0, quit::SIZE.1), anchor: Anchor::Top, margin })
    });
    let toasts = vm.toasts.iter().map(|t| {
        ((t.output.clone(), Role::Toasts), Place::at(Position::TopRight, toasts::size(t.max), 0))
    });
    clocks.chain(sides).chain(field).chain(bars).chain(walls).chain(quit).chain(toasts).collect()
}

fn same_view(a: &ViewModel, b: &ViewModel, (name, role): &Key) -> bool {
    match role {
        Role::Clock => a.surfaces.get(name) == b.surfaces.get(name),
        Role::Side(side) => a.sides.get(&(name.clone(), *side)) == b.sides.get(&(name.clone(), *side)),
        Role::Field => a.field == b.field,
        Role::Bar => a.bars.get(name) == b.bars.get(name),
        Role::Wall => a.walls.get(name) == b.walls.get(name),
        Role::Quit => a.quit == b.quit,
        Role::Toasts => a.toasts == b.toasts,
    }
}

/// Whether a surface that takes input still wants it. A leaving one lets go.
fn holds(vm: &ViewModel, (name, role): &Key) -> Option<bool> {
    match role {
        Role::Side(side) => vm.sides.get(&(name.clone(), *side)).map(|v| v.open),
        Role::Quit => vm.quit.as_ref().map(|q| q.open),
        _ => None,
    }
}

struct App {
    state: State,
    vm: ViewModel,
    config_path: PathBuf,
    shell_events: ShellReceiver,
    /// Connected outputs: wl_registry global name -> output name.
    outputs: BTreeMap<u32, String>,
    /// Mapped surfaces by output name and role.
    windows: BTreeMap<Key, window::Id>,
    names: BTreeMap<window::Id, Key>,
    /// While the shell owns the notifications.
    notes_server: Option<Arc<notify::Server>>,
    /// Counts the times it was asked for.
    notes_attempt: u32,
    /// Runs the programs that read and change the machine.
    runner: Arc<dyn Runner>,
    /// Writes what the sliders say, one value at a time.
    writer: Writer,
    /// The machine does not go idle while this is there.
    awake: Option<Arc<Awake>>,
    /// The look the config file gets, while it is being written.
    saving: Option<Look>,
    /// Where paint time starts.
    epoch: Instant,
}

impl App {
    fn boot(config_path: PathBuf, shell_events: ShellReceiver) -> (Self, Task<Message>) {
        let config = match subscriptions::load(&config_path) {
            Ok(c) => c,
            Err(e) => {
                tracing::error!("{e}");
                Config::default()
            }
        };
        let state = State::new(config, hypr::Defaults::default(), ClockTime::now(), hyprshell_core::clock::today());
        let vm = state.view_model();
        let runner = machine::runner();
        let app = Self {
            state,
            vm,
            config_path,
            shell_events,
            outputs: BTreeMap::new(),
            windows: BTreeMap::new(),
            names: BTreeMap::new(),
            notes_server: None,
            notes_attempt: 0,
            writer: Writer::new(runner.clone()),
            runner,
            awake: None,
            saving: None,
            epoch: Instant::now(),
        };
        (app, Task::batch([fetch_defaults(), hypr_start()]))
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        self.state.advance(self.epoch.elapsed());
        match message {
            // An update is a new mode or scale: the size may have changed.
            Message::Shell(ShellEvent::OutputAdded(info) | ShellEvent::OutputUpdated(info)) => {
                let name = info.name.clone().unwrap_or_else(|| format!("output-{}", info.id));
                tracing::info!(
                    "output: {name} (global {}) logical {:?} scale {}",
                    info.id,
                    info.logical_size,
                    info.scale_factor
                );
                let size = match info.logical_size {
                    Some((w, h)) if w > 0 && h > 0 => (w as u32, h as u32),
                    // Only the scale of the paint depends on it.
                    _ => {
                        tracing::warn!("{name} has no logical size yet; assuming 1920 x 1080");
                        (1920, 1080)
                    }
                };
                self.outputs.insert(info.id, name.clone());
                self.state.monitor_added(&name, size);
                Task::batch([self.reconcile(), query_hypr()])
            }
            Message::Shell(ShellEvent::OutputRemoved(info)) => {
                if let Some(name) = self.outputs.remove(&info.id) {
                    tracing::info!("output removed: {name} (global {})", info.id);
                    // A re-enabled monitor keeps its name under a new global;
                    // only forget the monitor when no global carries it.
                    if !self.outputs.values().any(|n| *n == name) {
                        self.state.monitor_removed(&name);
                    }
                }
                self.reconcile()
            }
            Message::Shell(_) => Task::none(),
            Message::WindowClosed(id) => {
                // The compositor closes a layer surface when its output goes
                // away. Forget the output too, so the next tick does not
                // reopen a surface on a dead global; OutputAdded brings it back.
                if let Some((name, _)) = self.names.remove(&id) {
                    tracing::info!("surface for {name} closed by the compositor");
                    // The other roles on that output are being closed too.
                    self.windows.retain(|(n, _), _| *n != name);
                    self.names.retain(|_, (n, _)| *n != name);
                    self.outputs.retain(|_, n| *n != name);
                    self.state.monitor_removed(&name);
                    self.vm = self.state.view_model();
                }
                Task::none()
            }
            Message::ConfigLoaded(mut result) => {
                // The file may still have the look before the last click.
                if let (Ok(config), Some(look)) = (&mut result, &self.saving) {
                    look.clone().put(config);
                }
                match &result {
                    Ok(_) => tracing::info!("config reloaded from {}", self.config_path.display()),
                    Err(e) => tracing::error!("{e}"),
                }
                self.state.set_config(result);
                self.reconcile()
            }
            Message::Hypr(event) => match event {
                hypr::Event::ConfigReloaded => fetch_defaults(),
                hypr::Event::Workspace { .. } => {
                    // Changing workspace sends a surge through the bar's paint.
                    self.state.surge();
                    Task::batch([self.reconcile(), query_hypr()])
                }
                hypr::Event::Fullscreen(_) => query_hypr(),
                hypr::Event::ActiveWindow { class, title } => {
                    self.state.focused = FocusedWindow::new(&class, &title);
                    self.reconcile()
                }
                event if event.changes_workspaces() => query_hypr(),
                _ => Task::none(),
            },
            Message::HyprDisconnected => {
                tracing::error!("hyprland event socket closed; fullscreen and reload events are gone");
                Task::none()
            }
            Message::HyprDefaults(defaults) => {
                tracing::info!("hyprland defaults: {defaults:?}");
                self.state.hypr = defaults;
                self.reconcile()
            }
            Message::HyprState(Some((monitors, workspaces, clients))) => {
                self.state.set_hypr(monitors, workspaces, &clients);
                self.reconcile()
            }
            Message::HyprState(None) => Task::none(),
            Message::HyprStart(provider, window) => {
                self.state.provider = provider;
                if let Some(window) = window {
                    self.state.focused = FocusedWindow::new(&window.class, &window.title);
                }
                self.reconcile()
            }
            Message::Vitals(readings) => {
                self.state.set_vitals(readings);
                self.reconcile()
            }
            Message::Trace => {
                self.state.trace_step();
                self.reconcile()
            }
            Message::Media(media) => {
                self.state.media = media;
                self.reconcile()
            }
            Message::Updates(updates) => {
                self.state.updates = updates;
                self.reconcile()
            }
            Message::Workspace(number) => {
                let dispatch = hyprshell_core::workspaces::dispatch(number, self.state.provider);
                Task::future(async move {
                    let sent = tokio::task::spawn_blocking(move || hypr::request(&dispatch)).await;
                    if let Ok(Err(e)) = sent {
                        tracing::warn!("workspace {number}: {e}");
                    }
                })
                .discard()
            }
            Message::Ctl(Command::Reload) => {
                tracing::info!("hyprshellctl reload");
                let result = subscriptions::load(&self.config_path);
                if let Err(e) = &result {
                    tracing::error!("{e}");
                }
                self.state.set_config(result);
                if self.notes_server.is_none() {
                    self.notes_attempt += 1;
                }
                Task::batch([fetch_defaults(), self.reconcile()])
            }
            Message::Ctl(Command::Toggle) => {
                self.state.toggle();
                tracing::info!("hyprshellctl toggle -> visible={}", self.state.visible);
                if self.state.visible {
                    self.state.snap(ClockTime::now());
                    // No tick ran while hidden.
                    self.state.date = hyprshell_core::clock::today();
                }
                self.reconcile()
            }
            Message::Tick => {
                self.state.tick(ClockTime::now());
                self.state.date = hyprshell_core::clock::today();
                let burst = if self.state.easing() {
                    ease_burst(self.state.ease_generation)
                } else {
                    Task::none()
                };
                Task::batch([self.reconcile(), burst])
            }
            Message::Ease { generation, progress } => {
                self.state.set_ease(generation, progress);
                self.reconcile()
            }
            Message::Ctl(Command::Field) => {
                if self.state.field.is_some() {
                    self.state.close_field();
                    self.reconcile()
                } else {
                    focused_monitor(Message::FieldAt)
                }
            }
            Message::FieldAt(Some(name)) => {
                self.state.open_field(&name);
                self.reconcile()
            }
            Message::FieldAt(None) | Message::SideAt(_, None) | Message::QuitAt(None) => Task::none(),
            Message::Ctl(Command::Quit) => {
                if self.state.quit_open() {
                    self.state.close_quit();
                    self.reconcile()
                } else {
                    focused_monitor(Message::QuitAt)
                }
            }
            Message::QuitAt(Some(name)) => {
                self.state.open_quit(&name);
                self.reconcile()
            }
            Message::Arrow(id, by) if matches!(self.names.get(&id), Some((_, Role::Side(_)))) => {
                self.update(Message::Nudge(id, -(by as f32)))
            }
            Message::Arrow(id, by) => {
                if let (Some((_, Role::Quit)), Some(quit)) = (self.names.get(&id), self.state.open_quit_mut()) {
                    quit.step(by);
                }
                self.reconcile()
            }
            Message::QuitPointer(entry, at) => {
                if let Some(quit) = self.state.open_quit_mut() {
                    quit.pointer(entry, at);
                }
                self.reconcile()
            }
            Message::Enter(id) => match self.names.get(&id) {
                Some((_, Role::Quit)) => self.quit_pick(),
                _ => Task::none(),
            },
            Message::QuitPick(entry) => {
                if let Some(quit) = self.state.open_quit_mut() {
                    quit.select(entry);
                }
                self.quit_pick()
            }
            Message::Ctl(Command::Wallpaper) => {
                self.state.switch_wallpaper();
                self.reconcile()
            }
            Message::Ctl(command @ (Command::Ask | Command::Control)) => {
                let side = if command == Command::Ask { Side::Left } else { Side::Right };
                if self.state.side_open(side) {
                    self.state.close_side(side);
                    self.reconcile()
                } else {
                    focused_monitor(move |name| Message::SideAt(side, name))
                }
            }
            Message::SideAt(side, Some(name)) => {
                self.state.open_side(side, &name);
                let read = if self.state.side_open(Side::Right) && side == Side::Right { self.read_machine(&name) } else { Task::none() };
                Task::batch([self.reconcile(), read])
            }
            Message::SideClose(side) => {
                self.state.close_side(side);
                self.reconcile()
            }
            Message::NotesServer(server) => {
                self.notes_server = Some(server);
                Task::none()
            }
            Message::NoteArrived(note, focused) => {
                let signals = self.state.note_arrived(note, focused);
                self.tell(&signals)
            }
            Message::NoteWithdrawn(id) => {
                let signals = self.state.notes.withdraw(id, self.state.now);
                self.tell(&signals)
            }
            Message::NoteClick(id, click) => {
                let (now, notes) = (self.state.now, &mut self.state.notes);
                let action = |n: &Note| n.button().map(|a| a.key.clone());
                let signals = match click {
                    toasts::Click::Dismiss => notes.dismiss(id, now),
                    toasts::Click::Open => notes.act(id, notify::DEFAULT_ACTION, now),
                    toasts::Click::Action => match notes.history().iter().find(|n| n.id == id).and_then(action) {
                        Some(key) => notes.act(id, &key, now),
                        None => Vec::new(),
                    },
                };
                self.tell(&signals)
            }
            Message::NotePointer(y) => {
                self.state.notes.point(y, self.state.now);
                self.reconcile()
            }
            Message::Touch(touch) => {
                use control::Touch;
                let order = match touch {
                    Touch::Slide(slider, to) => self.state.slide(slider, to),
                    Touch::Step(slider, by) => self.state.step_slider(slider, by),
                    Touch::Press(tile) => {
                        self.state.controls.focus = None;
                        self.state.press_tile(tile)
                    }
                    Touch::Menu(tile) => Order::Menu(tile),
                    Touch::Note(id, click) => return self.update(Message::NoteClick(id, click)),
                    Touch::Clear => {
                        let signals = self.state.notes.clear(self.state.now);
                        return self.tell(&signals);
                    }
                };
                self.obey(order)
            }
            Message::Lights(lights) => {
                tracing::info!("can be dimmed: {:?}", lights.iter().map(|l| &l.output).collect::<Vec<_>>());
                self.state.controls.set_lights(lights, self.state.now);
                self.reconcile()
            }
            Message::LightRead(light) => {
                if let Some(light) = light {
                    self.state.controls.set_light(light, self.state.now);
                }
                self.reconcile()
            }
            Message::NightRead(night) => {
                self.state.controls.set_night(night, self.state.now);
                self.reconcile()
            }
            Message::Audio(audio) => {
                self.state.controls.set_audio(audio, self.state.now);
                self.reconcile()
            }
            Message::Net(net) => {
                self.state.controls.net = Some(net);
                self.reconcile()
            }
            Message::Bluetooth(bluetooth) => {
                self.state.controls.bluetooth = Some(bluetooth);
                self.reconcile()
            }
            Message::AwakeHeld(lock) => {
                self.state.controls.awake = lock.is_some();
                self.awake = lock;
                self.reconcile()
            }
            Message::Saved(look) => match self.saving.take() {
                // It was changed again while the file was written.
                Some(newer) if newer != look => self.save(newer),
                _ => Task::none(),
            },
            Message::Nudge(id, by) => match (self.names.get(&id), self.state.controls.focus) {
                (Some((_, Role::Side(Side::Right))), Some(slider)) => {
                    let order = self.state.step_slider(slider, by);
                    self.obey(order)
                }
                _ => Task::none(),
            },
            Message::Escape(id) => {
                match self.names.get(&id) {
                    Some((_, Role::Field)) => self.state.close_field(),
                    Some((_, Role::Side(side))) => self.state.close_side(*side),
                    Some((_, Role::Quit)) => self.state.close_quit(),
                    _ => {}
                }
                self.reconcile()
            }
            Message::FieldInput(text) => {
                tracing::debug!(target: "hyprshell::field", "{text:?}");
                self.state.field_input(&text);
                self.reconcile()
            }
            Message::FieldClose => {
                self.state.close_field();
                self.reconcile()
            }
            // Focus the field before the first key can arrive.
            Message::Opened(id) => match self.names.get(&id) {
                Some((_, Role::Field)) => iced::widget::operation::focus(field::ID),
                _ => Task::none(),
            },
            Message::Paint => {
                self.state.paint_tick(self.epoch.elapsed());
                self.reconcile()
            }
            Message::Motion | Message::Wake => self.reconcile(),
            Message::Redraw(_) => Task::none(),
            // Injected by `to_layer_message`; the runtime consumes them.
            _ => Task::none(),
        }
    }

    /// Enter or a click in the quit menu: it closes, and the session does
    /// what the selected entry says.
    fn quit_pick(&mut self) -> Task<Message> {
        if let Some(action) = self.state.quit_pick() {
            tracing::info!("quit menu: {}", action.name());
            // The test benches set this: a bench must never lock, suspend or
            // power off the machine it runs on.
            let run = |argv: &[String]| match std::env::var_os("HYPRSHELL_DRY_RUN") {
                Some(_) => Ok(tracing::warn!("dry run, not started: {argv:?}")),
                None => hyprshell_core::apps::spawn(argv),
            };
            if let Err(e) = action.run(self.state.provider, run) {
                tracing::error!("{}: {e}", action.name());
            }
        }
        self.reconcile()
    }

    /// What nothing reports by itself, read when the control menu opens.
    fn read_machine(&self, output: &str) -> Task<Message> {
        let light = self.state.controls.lights.iter().flatten().find(|l| l.output == output).cloned();
        let light = light.map(|light| self.blocking(move |runner| light.read(runner), Message::LightRead));
        // It also starts hyprsunset when nobody has.
        let night = self.blocking(machine::night::start, Message::NightRead);
        Task::batch(light.into_iter().chain([night]))
    }

    fn blocking<T: Send + 'static, M: Send + 'static>(
        &self,
        work: impl FnOnce(&dyn Runner) -> T + Send + 'static,
        then: impl Fn(T) -> M + Send + 'static,
    ) -> Task<M> {
        let runner = self.runner.clone();
        Task::future(async move { tokio::task::spawn_blocking(move || work(&*runner)).await.ok() }).and_then(move |t| Task::done(then(t)))
    }

    /// Do to the machine what a hand on the control menu asked for.
    fn obey(&mut self, order: Order) -> Task<Message> {
        if order != Order::Nothing {
            tracing::debug!("control menu: {order:?}");
        }
        let failed = |what: Result<(), String>| {
            if let Err(e) = what {
                tracing::warn!("{e}");
            }
        };
        let task = match order {
            Order::Nothing => Task::none(),
            Order::Write(write) => {
                self.writer.set(write);
                Task::none()
            }
            Order::Mute(node, muted) => {
                self.blocking(move |runner| failed(node.mute(runner, muted).map_err(|e| e.to_string())), |()| ()).discard()
            }
            Order::Bus(calls) if !machine::bus_allowed() => {
                tracing::warn!("dry run, not called: {calls:?}");
                Task::none()
            }
            Order::Bus(calls) => {
                let run = move |_: &dyn Runner| {
                    let done = hyprshell_core::sysbus::SystemBus::connect().and_then(|bus| bus.run(&calls));
                    failed(done.map_err(|e| format!("{calls:?}: {e}")));
                };
                self.blocking(run, |()| ()).discard()
            }
            Order::StartNight => self.blocking(machine::night::start, Message::NightRead),
            Order::HoldAwake if !machine::bus_allowed() => {
                tracing::warn!("dry run, the machine is not kept awake");
                self.state.controls.awake = true;
                Task::none()
            }
            Order::HoldAwake => {
                let hold = |_: &dyn Runner| Awake::hold().map(Arc::new).inspect_err(|e| tracing::warn!("cannot keep awake: {e}")).ok();
                self.blocking(hold, Message::AwakeHeld)
            }
            Order::LetSleep => {
                self.awake = None;
                Task::none()
            }
            Order::Save => {
                let look = Look::of(&self.state.config);
                match self.saving.replace(look.clone()) {
                    // The write that is under way sees that this is newer.
                    Some(_) => Task::none(),
                    None => self.save(look),
                }
            }
            // The hook of what is not built yet: the little menus, and the
            // color menu.
            Order::Menu(tile) => {
                tracing::info!("control menu: the menu of {} is not there yet", tile.name());
                Task::none()
            }
        };
        Task::batch([self.reconcile(), task])
    }

    fn save(&mut self, look: Look) -> Task<Message> {
        self.saving = Some(look.clone());
        let path = self.config_path.clone();
        let write = move |_: &dyn Runner| {
            if let Err(e) = config::write_look(&path, &look) {
                tracing::error!("the look is not kept: {e}");
            }
            look
        };
        self.blocking(write, Message::Saved)
    }

    /// Tell the senders what became of their notifications.
    fn tell(&mut self, signals: &[Signal]) -> Task<Message> {
        if !signals.is_empty() {
            tracing::debug!("notifications: {signals:?}");
        }
        if let Some(server) = &self.notes_server {
            server.emit(signals);
        }
        self.reconcile()
    }

    /// Re-derive the view-model and turn the difference into surface actions:
    /// open, close, re-layout, or redraw exactly the surfaces that changed.
    fn reconcile(&mut self) -> Task<Message> {
        let new = self.state.view_model();
        let wanted = places(&new);
        let before = places(&self.vm);
        let mut tasks = Vec::new();

        for (key, id) in self.windows.clone() {
            if !wanted.contains_key(&key) {
                tracing::debug!("closing {key:?}");
                self.windows.remove(&key);
                self.names.remove(&id);
                tasks.push(window::close(id));
            }
        }

        for (key, place) in &wanted {
            match self.windows.get(key) {
                None => {
                    let Some(global) = self.outputs.iter().find(|(_, n)| **n == key.0).map(|(g, _)| *g) else {
                        continue;
                    };
                    let id = window::Id::unique();
                    tracing::debug!("opening {key:?} as {id}");
                    self.windows.insert(key.clone(), id);
                    self.names.insert(id, key.clone());
                    tasks.push(Task::done(Message::NewLayerShell {
                        settings: NewLayerShellSettings {
                            size: place.size,
                            layer: match key.1 {
                                Role::Wall => Layer::Background,
                                Role::Clock => Layer::Bottom,
                                Role::Bar => Layer::Top,
                                Role::Side(_) | Role::Field | Role::Quit | Role::Toasts => Layer::Overlay,
                            },
                            anchor: place.anchor,
                            // Protocol default 0: sit inside other surfaces'
                            // exclusive zones (bars), never over them.
                            // The wallpaper lies under the bar too: -1.
                            exclusive_zone: match key.1 {
                                Role::Bar => Some(bar::HEIGHT as i32),
                                Role::Wall => Some(-1),
                                _ => None,
                            },
                            margin: Some(place.margin),
                            keyboard_interactivity: keyboard(key.1),
                            output_option: OutputOption::GlobalName(global),
                            // Empty input region: the pointer never enters,
                            // so mouse motion never wakes the loop.
                            events_transparent: !matches!(key.1, Role::Field | Role::Side(_) | Role::Quit),
                            namespace: Some(NAMESPACE.to_string()),
                            ..Default::default()
                        },
                        id,
                    }));
                }
                Some(&id) => {
                    if same_view(&self.vm, &new, key) {
                        continue;
                    }
                    // A leaving panel lets go of the keyboard and the pointer
                    // at once; one that turns around takes them back.
                    if let (Some(was), Some(is)) = (holds(&self.vm, key), holds(&new, key))
                        && was != is
                    {
                        let keyboard_interactivity = if is { keyboard(key.1) } else { KeyboardInteractivity::None };
                        tasks.push(Task::done(Message::KeyboardInteractivityChange { id, keyboard_interactivity }));
                        let callback = iced_exwlshell::actions::RegionActionCB::new(move |region: &mut iced_exwlshell::actions::InputRegion| {
                            if is {
                                let _ = region.add(0, 0, i32::MAX, i32::MAX);
                            }
                        });
                        tasks.push(Task::done(Message::SetInputRegion { id, callback }));
                    }
                    if before.get(key) != Some(place) {
                        tasks.push(Task::done(Message::LayoutChange { id, anchor: place.anchor, size: place.size }));
                        tasks.push(Task::done(Message::MarginChange { id, margin: place.margin }));
                    }
                    tasks.push(Task::done(Message::Redraw(id)));
                }
            }
        }

        self.vm = new;
        Task::batch(tasks)
    }

    fn view(&self, id: window::Id) -> Element<'_, Message> {
        let view = self.names.get(&id).and_then(|(name, role)| match role {
            Role::Clock => self.vm.surfaces.get(name).map(|view| {
                shader(clock::ClockProgram::new(view.clone())).width(Length::Fill).height(Length::Fill).into()
            }),
            Role::Side(side) => self.vm.sides.get(&(name.clone(), *side)).map(|v| side::view(v, Message::SideClose(*side), Message::Touch)),
            Role::Field => self.vm.field.as_ref().map(|f| field::view(f, Message::FieldInput)),
            Role::Bar => self.vm.bars.get(name).map(|bar| bar::view(bar, Message::Workspace)),
            Role::Wall => self.vm.walls.get(name).map(wall::view),
            Role::Quit => self.vm.quit.as_ref().map(|q| quit::view(q, Message::QuitPointer, Message::QuitPick)),
            Role::Toasts => self.vm.toasts.as_ref().map(|t| toasts::view(t, Message::NoteClick, Message::NotePointer)),
        });
        view.unwrap_or_else(|| iced::widget::space::horizontal().into())
    }

    fn style(&self, theme: &iced::Theme) -> iced::theme::Style {
        iced::theme::Style {
            background_color: Color::TRANSPARENT,
            text_color: theme.palette().text,
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            self.shell_events.listen().map(Message::Shell),
            window::close_events().map(Message::WindowClosed),
            window::open_events().map(Message::Opened),
            // Esc closes whatever holds the keyboard. `keyboard::listen` only
            // reports keys no widget took, and a text input takes Esc.
            // The quit menu takes the arrows (or ctrl j and k) and enter too.
            match self.vm.field.is_some() || !self.vm.sides.is_empty() || self.vm.quit.is_some() {
                true => iced::event::listen_with(|event, _, id| {
                    use iced::keyboard::{Event::KeyPressed, Key, key::Named};
                    let iced::Event::Keyboard(KeyPressed { key, modifiers, .. }) = event else { return None };
                    match key.as_ref() {
                        Key::Named(Named::Escape) => Some(Message::Escape(id)),
                        Key::Named(Named::Enter) => Some(Message::Enter(id)),
                        Key::Named(Named::ArrowDown) => Some(Message::Arrow(id, 1)),
                        Key::Named(Named::ArrowUp) => Some(Message::Arrow(id, -1)),
                        Key::Named(Named::ArrowRight) => Some(Message::Nudge(id, 1.0)),
                        Key::Named(Named::ArrowLeft) => Some(Message::Nudge(id, -1.0)),
                        Key::Character("j") if modifiers.control() => Some(Message::Arrow(id, 1)),
                        Key::Character("k") if modifiers.control() => Some(Message::Arrow(id, -1)),
                        _ => None,
                    }
                }),
                false => Subscription::none(),
            },
            subscriptions::config_file(self.config_path.clone()),
            subscriptions::hyprland_events(),
            subscriptions::ctl_server(),
            subscriptions::ticks(self.vm.tick),
            match &self.vm.sample {
                Some(shown) => subscriptions::vitals(shown.clone()),
                None => Subscription::none(),
            },
            match self.vm.trace {
                true => iced::time::every(Duration::from_millis(trace::STEP_MS)).map(|_| Message::Trace),
                false => Subscription::none(),
            },
            subscriptions::media(),
            subscriptions::notifications(self.notes_attempt),
            subscriptions::lights(self.runner.clone(), self.outputs.values().cloned().collect()),
            match self.vm.control {
                true => Subscription::batch([subscriptions::audio(), subscriptions::net(), subscriptions::bluetooth()]),
                false => Subscription::none(),
            },
            match self.vm.wake {
                Some(at) => subscriptions::wake(self.epoch, at),
                None => Subscription::none(),
            },
            // Nothing shows the count while the shell is hidden.
            match self.state.visible {
                true => subscriptions::updates(self.state.config.bar.updates_minutes),
                false => Subscription::none(),
            },
            match self.vm.motion {
                true => iced::time::every(MOTION_FRAME).map(|_| Message::Motion),
                false => Subscription::none(),
            },
            // The paint has its own timer and stops when nothing is painted.
            match self.vm.paint {
                Some(fps) => iced::time::every(Duration::from_secs_f64(1.0 / f64::from(fps))).map(|_| Message::Paint),
                None => Subscription::none(),
            },
        ])
    }

    /// Only `Redraw(id)` paints, and only that surface. Everything else is
    /// bookkeeping: it may *produce* a `Redraw` but never paints by itself.
    fn redraw_scope(message: &Message) -> Scope {
        match message {
            Message::Redraw(id) => Scope::Window(*id),
            _ => Scope::None,
        }
    }
}

/// While something moves, one frame this often.
// shortcut: a fixed 120 per second, not the output's refresh rate; the
// compositor's frame callback still limits what is presented.
const MOTION_FRAME: Duration = Duration::from_micros(8333);

/// The eased movement: a fixed number of frames on a timer, never a frame loop.
const EASE_FRAMES: u32 = 8;
const EASE_FRAME_TIME: std::time::Duration = std::time::Duration::from_millis(25);

fn ease_burst(generation: u64) -> Task<Message> {
    Task::stream(iced::stream::channel(EASE_FRAMES as usize, async move |mut out| {
        use iced::futures::SinkExt;
        for frame in 1..=EASE_FRAMES {
            tokio::time::sleep(EASE_FRAME_TIME).await;
            let progress = frame as f32 / EASE_FRAMES as f32;
            if out.send(Message::Ease { generation, progress }).await.is_err() {
                return;
            }
        }
    }))
}

fn fetch_defaults() -> Task<Message> {
    Task::perform(
        async { tokio::task::spawn_blocking(hypr::Defaults::fetch).await.unwrap_or_default() },
        Message::HyprDefaults,
    )
}

/// Hyprland's events say that something changed, not what it is now: ask.
fn keyboard(role: Role) -> KeyboardInteractivity {
    match role {
        // Ask is for typing. Control takes keys only once it is clicked.
        Role::Field | Role::Side(Side::Left) | Role::Quit => KeyboardInteractivity::Exclusive,
        Role::Side(Side::Right) => KeyboardInteractivity::OnDemand,
        _ => KeyboardInteractivity::None,
    }
}

fn query_hypr() -> Task<Message> {
    Task::perform(
        async {
            tokio::task::spawn_blocking(|| Ok::<_, hypr::HyprError>((hypr::monitors()?, hypr::workspaces()?, hypr::clients()?)))
                .await
                .ok()
                .and_then(|r| r.map_err(|e| tracing::warn!("hyprland query: {e}")).ok())
        },
        Message::HyprState,
    )
}

fn hypr_start() -> Task<Message> {
    Task::perform(
        async {
            tokio::task::spawn_blocking(|| (hypr::config_provider(), hypr::active_window().ok().flatten()))
                .await
                .unwrap_or_default()
        },
        |(provider, window)| Message::HyprStart(provider, window),
    )
}

fn focused_monitor(then: impl Fn(Option<String>) -> Message + Send + 'static) -> Task<Message> {
    Task::perform(
        async {
            tokio::task::spawn_blocking(hypr::ask_focused_monitor).await.ok().flatten()
        },
        then,
    )
}

fn layer_anchor(position: Position) -> Anchor {
    match position {
        Position::TopLeft => Anchor::Top | Anchor::Left,
        Position::Top => Anchor::Top,
        Position::TopRight => Anchor::Top | Anchor::Right,
        Position::Left => Anchor::Left,
        Position::Center => Anchor::empty(),
        Position::Right => Anchor::Right,
        Position::BottomLeft => Anchor::Bottom | Anchor::Left,
        Position::Bottom => Anchor::Bottom,
        Position::BottomRight => Anchor::Bottom | Anchor::Right,
    }
}

/// Margin only on the anchored edges.
fn layer_margin(position: Position, margin: u32) -> Margin {
    let anchor = layer_anchor(position);
    let m = margin as i32;
    let on = |edge: Anchor| if anchor.contains(edge) { m } else { 0 };
    Margin {
        top: on(Anchor::Top),
        right: on(Anchor::Right),
        bottom: on(Anchor::Bottom),
        left: on(Anchor::Left),
    }
}

#[allow(dead_code)]
fn _assert_view_is_plain_data(v: &ClockView) -> &ClockView {
    v
}

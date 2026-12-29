# This project

The proof of concept described below is finished. This is the shell itself, built from the design in `docs/design`.

@docs/design/CLAUDE.md

Two parts of the text below no longer apply: "Out of scope until the POC works" and "The POC (build this first, nothing else)". The order of work is `docs/design/PLAN.md`. Everything else below still stands: the decisions, the verified facts, the workarounds and the style rules.

---

# Hyprshell

Rust shell for Hyprland. `README.md` is the feature wish list. This file is the
plan of record, revised 2026-09-25 after a design review. `docs/architecture.html`
is the pre-review design and is stale; do not follow it where it conflicts with
this file.

## Decisions (made by the user, not up for re-litigation)

- **Rust, from existing crates.** Quickshell, eww and AGS are rejected: dynamic
  typing, poor docs, no clean Hyprland IPC, painful C++ rebuilds. Do not propose them.
- **iced via `iced_layershell` is the UI toolkit.** No custom wgpu scene, no
  sctk/calloop loop, no Bevy. Use what iced gives: its loop, its renderer, its
  `shader` widget, its text input. Custom GPU code lives only inside shader widgets.
- **One process for now.** State, Hyprland IPC, config and UI in one binary.
  Keep non-UI code GPU-free and testable without a display; the split into a
  daemon is a later decision, if ever.
- **Config is one TOML file.** Typed values with validation, hand-editable, and a
  future GUI edits the same file with `toml_edit` so comments and formatting
  survive. Nothing is configured in code.
- **Vim-style binds are ordinary Hyprland binds** in the user's own config, calling
  `hyprshellctl`. The shell does not inject binds.
- **Out of scope until the POC works:** color wheel, style picker, dashboard, side
  panels, app picker, notifications, apps-as-wallpaper (hyprwinwrap), daemon split,
  plugins, occlusion-based animation gating, SIGSTOP pausing.

### Decisions made while building the POC (2026-09-25)

The analog clock was removed on 2026-12-28, with `[clock]`, `animation` and the
`getoption` defaults: what is said about them here is history.

- **Versions:** `iced 0.14.0` with `iced_exwlshell 0.20.1` (+ `iced_wayland_subscriber
  0.20.1`, `wgpu 27` to match `iced_wgpu 0.14`). `iced_layershell` was renamed to
  `iced_exwlshell` in 0.20.0 (2026-08-29); 0.19.1 is the last release under the
  old name. 0.20 was chosen over 0.19.1 because it adds output add/remove events
  (hotplug) and a per-message redraw policy (idle cost), both POC risks.
- **No `hyprland-rs`.** Own tolerant serde structs over `.socket.sock` JSON and a
  line parser for `.socket2.sock`; less code than isolating a beta crate.
- **Config path override:** `$HYPRSHELL_CONFIG` wins over
  `$XDG_CONFIG_HOME/hyprshell/hyprshell.toml`. Needed because this repo is
  `dotfiles/dots/.config/hyprshell`, not yet stowed to `~/.config/hyprshell`.
  At start a missing file means built-in defaults, never a failure. One that
  vanishes while the shell runs leaves the config that runs.
- **Bad config keeps the last good one.** A parse or validation error is logged
  (all problems at once, with line/column) and the running config stays.
  Unknown keys are errors, not silently ignored.
- **`animation` means eased hand movement** on each tick versus an instant jump.
  It is the "clock arm easing" nice-to-have; the flag is parsed from day one.
  The 1 Hz second-hand tick is controlled by `show_seconds`, not by `animation`.
- **Fullscreen per monitor is re-queried, not tracked.** Hyprland's `fullscreen>>0|1`
  event carries no monitor. On `fullscreen` and `workspacev2` the shell asks
  `j/monitors` + `j/workspaces` and marks a monitor covered when its active
  workspace has `hasfullscreen`. A covered monitor's clock loses its second
  hand (nobody can see it) and its view-model stops changing, so it is not
  redrawn until uncovered.
- **`decoration:rounding` is the clock face's corner radius.** The face is a
  rounded square that becomes a circle at `size / 2`; config `clock.face.rounding`
  overrides. This is how "inherits Hyprland rounding" shows up on a clock.
- **Hyprland gradient colors** print as `AARRGGBB` hex per stop plus an angle
  (`"77919191 0deg"`); the first stop is used as the border color.
- **Hidden means unmapped.** `hyprshellctl toggle` closes every surface and
  reopens them; no transparent surface is left composited.
- **Surfaces are keyed by Wayland output name**, which equals Hyprland's monitor
  name (`DP-2`), so IPC results map onto surfaces without an id table.
- **`animation` defaults to off.** Easing is 8 timer-paced frames over 200 ms
  after every tick (8x the GPU submissions with seconds on), so it is opt-in.
- **GPU backend is wgpu's default (Vulkan).** `WGPU_BACKEND=gl` cuts idle
  wakeups from ~245/s to ~1/s on the NVIDIA driver; see the measurements. Not
  made a config option yet because it is a driver quirk, not a style choice.
  As of 2026-12-28 GL does not work on this machine at all; see step 0.
- **`iced_exwlshell` and `iced_wayland_subscriber` are at 0.21.4** since 2026-12-28
  (four edits in `main.rs`, listed in `docs/design/PORTING.md`). The test surface
  was seen on both monitors after the bump. Where this file says 0.20.1, the
  source references are to that version.
- **Bad Hyprland events are dropped in the reader thread.** Only the events the
  shell reacts to cross into the iced loop; every other event would otherwise
  wake the loop and rebuild every surface's widget tree.
- **A compositor-closed surface takes its output with it.** When Hyprland closes
  a layer surface (`WindowClosed`), the shell forgets that output until the
  compositor announces it again, instead of reopening on a possibly dead global.

## The POC (build this first, nothing else)

The clock was removed on 2026-12-28; everything about it below is history.

A single layer-shell surface per monitor showing an analog clock drawn by a
custom shader, driven by Hyprland IPC, styled from a TOML file.

Must have:

1. Layer surface on every output, `bottom` layer, anchored where config says.
   Works on the user's dual-monitor setup, survives monitor hotplug, and handles
   fractional scaling.
2. Clock widget rendered through an iced `shader` widget: face, hour, minute,
   second hands. Simple shader effects allowed (glow, gradient), all cheap.
3. Config in `~/.config/hyprshell/hyprshell.toml`: colors, border width, hand
   lengths and widths, size, position, whether seconds are shown, animation on/off.
   Reload on file change and apply live.
4. Hyprland IPC: read `general:col.active_border`, `general:border_size`,
   `decoration:rounding` through `getoption` and use them as defaults when the
   TOML does not override. Listen on socket2; on `configreloaded` refresh
   options, on `fullscreen` stop the seconds animation on that monitor.
5. `hyprshellctl` with two commands: `reload` and `toggle` (show/hide surfaces).
   Unix socket under `$XDG_RUNTIME_DIR/hypr/$HYPRLAND_INSTANCE_SIGNATURE/`.
6. Idle cost near zero: no seconds shown means one redraw per minute aligned to
   the wall clock; seconds shown means a 1 Hz timer, not a frame loop. Animation
   is paced by a timer, never by frame-callback parity.

Nice to have, only after the above works: clock arm easing, a second widget
(text label bound to a state path) to prove the descriptor idea.

## Architecture for the POC

Cargo workspace, three crates:

- `hyprshell-core` (lib): config schema and loader, Hyprland IPC client, state
  struct, view-model types. No iced, no wgpu. Unit-testable.
- `hyprshell` (bin): iced_layershell app. Subscriptions for Hyprland events,
  config file watch, timer, ctl socket. Widgets. Shaders as WGSL files included
  with `include_str!`.
- `hyprshellctl` (bin): connects, sends one line, prints reply.

Data flow: events (Hyprland, config, timer, ctl) -> update `State` -> derive a
`ViewModel` (plain data, `PartialEq`) -> if unchanged, do nothing -> else build
the iced element tree from it. The diff and the skip happen on the view-model,
never on the iced tree. Snapshot-test the view-model.

Hyprland IPC: own tolerant serde structs (unknown fields ignored, defaults) over
`hyprctl -j`-style JSON on `.socket.sock`, and a line parser for the handful of
`.socket2.sock` events used. `hyprland-rs` may be used if it builds against the
installed version; isolate it behind one module so it can be swapped.

## Environment

- Hyprland 0.56.2 (tag, not main). Every upstream claim must be checked against
  that tag.
- Dual-monitor setup where a previous layer-shell tool (the lockscreen) failed to
  render on either output. Treat multi-output as the primary risk and test it first.
- The user runs blur and transparency, so geometry-based occlusion is never a
  visibility signal.

Verified on the v0.56.2 tag (Renderer.cpp:1161-1248, 2204-2210, Monitor.cpp:1858-1938):
render order is `background`, `bottom`, windows, `top`, `overlay`. Frame events
reach every mapped view only on idle frames; while an opaque fullscreen window
keeps damaging the screen ("solitary" mode) bottom layers are neither rendered
nor sent frame callbacks. Details under "Facts verified".

## Facts verified during the POC (2026-09-25, Hyprland 0.56.2, iced_exwlshell 0.20.1)

- **Multiple outputs:** works. The runtime (`daemon` builder, `StartMode::Background`)
  replays `ShellEvent::OutputAdded` for every connected output to a late
  subscriber, then streams live events. One `NewLayerShell` per output with
  `OutputOption::GlobalName(info.id)` puts the surface on that output. Verified
  on DP-2 + DP-3 plus a headless third output.
- **Hotplug:** `hyprctl output create headless X` / `output remove X` go through
  the same `CMonitor::onConnect/onDisconnect` path as a physical plug/unplug
  (Monitor.cpp:202-213, 258-286, 392-401 on v0.56.2). Add: `OutputAdded` arrives,
  surface opens in ~5 ms. Remove: `OutputRemoved` arrives, surface is closed.
  A physical unplug was not performed; it is the same compositor path.
- **Per-output config:** each surface gets its own `NewLayerShellSettings`, and
  `LayoutChange{id,anchor,size}` + `MarginChange{id,margin}` re-lay out one
  surface live (used on config reload). Margin tuple order is protocol order
  `(top, right, bottom, left)`; the macro doc comment saying top,left,bottom,right
  is wrong.
- **IME / text input:** not needed by the POC, not verified. `disable_clipboard()`
  is called so no clipboard worker thread runs.
- **Fractional scale + viewporter on layer surfaces:** yes. exwlshellev binds
  `wp_fractional_scale_v1` and `wp_viewporter` on every layer surface and
  `set_destination(logical)`; Hyprland 0.56.2 sends `preferred_scale` to layer
  surfaces on map and commit (LayerSurface.cpp:439-463). Verified: a headless
  output at scale 2 rendered at `@2`, at 1.25 rendered at `@1.25`, surface
  geometry stays in logical pixels.
- **Opaque regions:** Hyprland uses `wl_surface.set_opaque_region` only for
  occlusion culling of what is *below* (Pass.cpp:61-86); blur is decided by a
  layerrule or the background-effect protocol, never by the opaque region. A
  transparent clock with no rule costs one alpha blend of 220x220 px and no blur.
- **Zero GPU submissions when idle:** confirmed from source and measurement.
  exwlshellev renders only when a unit's refresh flag is `NextFrame`/`At` and a
  present slot is free; the loop blocks with `timeout = None` otherwise
  (exwlshellev lib.rs:909-953, 1139-1149, 3636-3642). After a present it requests
  one frame callback only to gate the next present; the callback never requests a
  render. Pointer events run `update` but never render unless a widget asks.
  Two things do force redraws of every surface and are disabled: the
  `linux-theme-detection` feature (mundy signal -> `request_refresh_all`) and the
  `unconditional-rendering` feature.
- **Redraw scope:** `Daemon::redraw_scope` decides per *message* before `update`
  runs, so the app maps every message to `Scope::None` and has `reconcile()`
  emit `Redraw(id)` (scope `Window(id)`) only for surfaces whose `ClockView`
  changed. `view()` is still rebuilt for every window on every message (CPU only).
- **`iced::time::every` does not exist** with iced's default `thread-pool`
  executor; the `tokio` feature is required for any timer. It is not wall-clock
  aligned anyway, so the shell sleeps until the next second/minute boundary itself.
- **Bottom layer under fullscreen:** with an opaque fullscreen window and no
  top/overlay layers, Hyprland enters "solitary" mode and neither renders bottom
  layers nor sends them frame callbacks while the window keeps damaging. A pending
  redraw then stalls (does not spin) until a callback arrives. The per-monitor
  fullscreen re-query removes the second hand on covered monitors so no redraw is
  pending there. Frame events are still sent on idle frames via
  `sendFrameEventsToWorkspace`; the earlier note "regardless of fullscreen" is
  only true for that idle path.
- **Same-level z-order is mapping order.** The current shell (quickshell) puts
  its wallpaper on the `bottom` layer too. On the physical monitors hyprshell
  mapped later and draws on top; on a hotplugged output quickshell mapped later
  and covered the clock. The wallpaper raises itself since, see step 8.
- **Surface format:** `Rgba8Unorm`, alpha mode `PreMultiplied`, adapter NVIDIA
  RTX 5070 via Vulkan. The shader writes premultiplied colors.
- **Hyprland IPC:** request = raw bytes, `j/` prefix for JSON, reply until EOF,
  `[[BATCH]]a;b` supported (replies joined by `\n\n\n`). Event lines
  `EVENT>>DATA\n`, data cut at 1024 bytes, a client 64 events behind is dropped
  (the reader reconnects). `fullscreen>>0|1` carries no window or monitor.
  `getoption` reports a gradient under `custom` (legacy `.conf` manager) or
  `gradient` (Lua manager); both are parsed. Colors are `AARRGGBB` hex without
  zero padding, followed by `<int>deg`.
- **Idle cost, measured 2026-09-25** on DP-2 + DP-3, one 220 px clock each.
  GPU submissions are counted from the `hyprshell::gpu` debug log line (one per
  `prepare`, i.e. one per `queue.submit`). CPU is the process's utime+stime.
  `nvidia-smi` numbers are for the whole GPU while a browser was playing video
  on screen, so they are an upper bound, not the clock's cost.

  | build   | mode                     | window | GPU submissions | CPU     | RSS    | GPU util / power (whole card) |
  |---------|--------------------------|--------|-----------------|---------|--------|-------------------------------|
  | debug   | seconds on               | 60 s   | 120 (2/s)       | 220 ms  | 329 MB | 18.2 % / 40.7 W               |
  | debug   | seconds off              | 120 s  | 6 (2 minute marks + reload) | 170 ms | 329 MB | 12.8 % / 37.9 W    |
  | debug   | hidden (`toggle`)        | 60 s   | 0               | 40 ms   | 329 MB | 9.4 % / 35.6 W                |
  | release | seconds on               | 60 s   | 120 (2/s)       | 80 ms   | 311 MB | -                             |
  | release | seconds on + `animation` | 60 s   | 960 (8 per tick per monitor) | 230 ms | 311 MB | -               |

  Seconds off is one redraw per monitor per minute, on the minute; hidden is
  zero GPU work. RSS is mostly the NVIDIA Vulkan driver (36 `/dev/nvidia0` fds,
  33 threads).
- **Wakeup attribution** (release build, 10 s probes, context switches per second):

  | backend | state              | main thread | whole process | threads |
  |---------|--------------------|-------------|---------------|---------|
  | Vulkan  | visible, seconds on| 6.5         | 269           | 33      |
  | Vulkan  | hidden             | 0.0         | 245           | 33      |
  | GL      | visible, seconds on| 5.3         | 15            | 28      |
  | GL      | hidden             | 0.2         | 1.0           | 28      |

  The shell's own loop is idle-clean: the main thread sits in `epoll_wait` and
  does not wake at all while hidden. The ~245/s residual is NVIDIA's Vulkan
  driver threads (`[vkps]`, `[vkcf]`, ...), present even with no surface.
  `WGPU_BACKEND=gl` avoids them entirely; rendering was identical. Whether to
  default to GL on NVIDIA is an open decision; the POC leaves wgpu's default
  (Vulkan) and documents the env var.
- **Wayland traffic at steady state** (`WAYLAND_DEBUG=1`): exactly 12 incoming
  events per second with seconds on, all belonging to the two presents
  (presentation feedback, frame callback, buffer release, delete_id). No pointer
  events reach the surfaces (empty input region).

## Step 0 of the slate plan: facts verified (2026-12-28)

Hyprland 0.57.2 (Lua config), NVIDIA 620.85.02, DP-2 2560 x 1440 and DP-3
3440 x 1440, both at scale 1. Seen on screen through `grim`, nobody at the desk.

- **The test surface** (`sheet.rs`, role `Sheet`, `overlay`, top left, 440 x 300):
  a ground card, a plate with a double slit, two swirls, a line in each
  typeface. It renders on both monitors, and on a headless output at scale 1.25
  (`@1.25`, 550 x 375 physical). Step 3 replaces it.
- **Fonts** load from `include_bytes!` through the daemon's `.font()`; call it
  after `.settings()`, which replaces the whole settings struct. Family names:
  `Slate Grid`, `Slate Dots`, `Gemunu Libre` (400 and 600).
- **Slate Grid at 30px:** horizontal strokes are exactly 3 rows and sharp.
  Vertical strokes are 3px wide but sit on fractional x, so each has a grey
  column on both sides. This is the font's metrics (side bearing 55 units =
  1.65px, advance 770 = 23.1px), not iced: `reference/screens/control-day.png`
  shows the same pixels in the browser. Whole pixels need bearings and advances
  in multiples of 100 units. David's call.
- **Slots are shared across surfaces.** iced keeps one pipeline per primitive
  type for the whole process (`Engine::primitive_storage`), not per window.
  A slot per window still works because each surface is prepared, drawn and
  submitted before the next one.
- **Order inside a layer:** shader primitives are drawn in order, text after
  them. A primitive whose `draw` returns `false` goes through `render`, which
  runs after every other primitive of the layer. So the half-size pass of
  `screen` mode is a submission of its own inside `prepare`, and the swirl
  keeps its place under the plates.
- **`screen` mode** works: `fs_field` into an `R16Float` target of half the
  window, then `fs_ink`. Thin bands far from the eye look coarser than in
  `panel` mode; not yet compared with the prototype.
- **Day and night** switch live from `[colors] mode`, and `[swirl] mode` and
  `fps` apply live too.
- **The test surface keeps painting above a fullscreen window.** It is on
  `overlay`, so it is never covered, and while it exists Hyprland cannot enter
  solitary mode on that monitor. Fine for a test surface; real surfaces need
  the fullscreen gate the clock has.
- **`hyprshell/src/shaders/swirl.wgsl` differs from the design's copy** in
  `fs_ink`: the field is sampled by texel size, not stretched over the window,
  so a half target whose size was rounded up does not squeeze the pattern.
- **Surfaces are keyed by output and role.** A compositor-closed surface still
  takes its output with it, now with every role on that output.
- **The paint's phase wraps at 1000 pi**, a whole period of both time terms in
  `swirl.wgsl`, so it stays exact in an `f32`.
- **`WGPU_BACKEND=gl` no longer works here.** wgpu's GL adapter is not
  compatible with the Wayland surface on this driver (`No config found!`,
  "can present to the window but not natively"), and iced falls back to its
  software renderer without an error. That renderer draws no shader primitive:
  text on nothing. The GL rows of the POC tables above cannot be reproduced
  today, and GL is not a candidate for the default.
- **`hyprctl keyword` answers `unknown request`** under the Lua config. For a
  test output: `hyprctl eval 'hl.monitor({output="X", mode="1920x1080@60",
  position="6000x0", scale=1.25})'`, then `hyprctl output create headless X`.
- **Cost, release build, Vulkan,** both monitors, one test surface and one
  clock with seconds on each, 30 s per row. Frames are counted from the
  `hyprshell::gpu` debug line in a separate run. Wakeups are context switches
  per second. GPU is the whole card with the desktop in use, an upper bound.

  | swirl | frames per monitor | CPU | wakeups, process | wakeups, main thread | RSS | GPU, whole card |
  |---|---|---|---|---|---|---|
  | `panel` | 24 /s | 12 ms/s | 514 /s | 156 /s | 199 MB | 3.8 % / 24.4 W |
  | `screen` | 12 /s | 7 ms/s | 340 /s | 79 /s | 207 MB | 3.8 % / 23.6 W |
  | `still` | 0 | 1 ms/s | 160 /s | 5 /s | 207 MB | 2.0 % / 21.5 W |

  `still` is the clock alone: its second hand, and the driver's threads. RSS
  grows by 8 MB the first time `screen` mode runs and stays there; the cause
  was not looked into.

## Step 1 of the slate plan: facts verified (2026-12-28)

Tested in a nested Hyprland 0.57.2 (a window on DP-3, layout `us_qwerty-fr`)
with `wtype`, so that David's keyboard was never taken. Not yet tried with a
real keyboard or from a real bind.

- **The test field** (`field.rs`, gone since step 4; role `Field`, `overlay`, exclusive keyboard,
  on the focused monitor): `hyprshellctl field` opens and closes it. Step 4
  replaces it.
- **Keyboard input works.** Plain text, accents sent as keysyms, dead keys
  (`dead_acute e`, `dead_circumflex o`), compose (`Multi_key ' a`), backspace,
  ctrl+a, and key repeat (24 repeats in 1.5 s held) all reach an iced
  `text_input`. Nothing had to be written for compose or repeat.
- **The first key:** a key sent 10 ms after `hyprshellctl field` returns lands
  in the field; one sent with no delay at all (about 5 ms) goes to the window
  that had the focus. The surface asks for its layer 1.4 ms after the command.
  A person cannot type inside that gap, a script can.
- **Focus the field on `window::open_events()`.** The widget tree does not
  exist before the first configure, so a focus task sent with the open request
  finds nothing.
- **Esc needs `event::listen_with`.** `keyboard::listen` reports only keys no
  widget took, and a `text_input` takes Esc to drop its focus.
- **Focus goes back** to the window that had it when the layer closes; Hyprland
  does that, the shell does nothing.
- **A nested Hyprland is the test bench for anything that takes input:**
  `Hyprland -c <scratch.lua>` from inside the session opens a window (class
  `aquamarine`) with its own socket and instance signature; `grim`, `wtype` and
  `hyprctl -i` work against it. A runtime rule keeps it off the monitor in use:
  `hyprctl eval 'hl.window_rule({ name = "x", match = { class = "^aquamarine.*" },
  workspace = "2 silent", no_initial_focus = true })'`.
- **`tools/wlpointer` clicks and drags in the nested Hyprland** without David's
  pointer (`cargo build -p wlpointer`, then `target/debug/wlpointer`). First
  export the nested instance's `WAYLAND_DISPLAY`: in a normal shell it names
  David's session. The tool refuses to run without it, and refuses a compositor
  with no `WAYLAND-*` output, so do not remove that output from the bench.
  - `move X Y`, `click X Y [left|right|middle]`, `drag X1 Y1 X2 Y2 [steps] [ms]`
    (20 steps in 300 ms), `scroll X Y NOTCHES` (positive is down, 15 px each),
    `down [button]`, `up [button]`.
  - Coordinates are logical pixels of the whole layout, so an output at
    `3000x0` starts at x = 3000. A point on no output is an error.
  - Hyprland releases a virtual pointer's buttons when its client leaves, so
    `down` leaves a small process behind that holds the button; `up` ends it,
    and it lets go by itself after 60 s.
  - Seen in a kitty's `WAYLAND_DEBUG`: click focus, a six-step drag, scroll
    both ways, a right button held over two moves.
  - A kitty may open maximized and cover the others: check
    `hyprctl clients` before blaming a click.
- **The clipboard was off** in this step (`disable_clipboard()`). Step 4 turned
  it on.

## Step 2 of the slate plan: facts verified (2026-12-28)

The bar, seen in the nested Hyprland on a headless 1920 x 1080 output beside
`reference/screens/desktop-day.png`. Not yet run on David's real monitors
with every cell, and no pointer ever clicked it: no tool here can click
inside the nested compositor without moving David's pointer.

- **The bar** (`bar.rs`, role `Bar`, `top`, 32 high, exclusive zone 32): the
  focused window's name, what is playing, the vitals, the workspaces, the
  clock, pending updates, a bell. Its cells are there in the first frame; the
  sheet rises and the two swirl windows open after them. Hiding unmaps it
  within 120 ms of the command (the motion is 60 ms).
- **A leaving bar keeps the room of its cells** (`Gone` in `bar.rs`): without
  them the two windows, which take what is left, grew to double their width for
  the 60 ms. `BarMotion::leave` also stops windows that are still opening. A test
  lays the bar out and holds every width over the exit; seen at 60 fps for a leave
  from rest, from halfway, and of a bar that hides by itself (2026-12-29).
- **Small shapes are one widget.** `quads.rs` draws a list of rounded
  rectangles with `fill_quad`: the dots of a trace, the dots of the
  workspaces. `snap: false` is required, or a 2.5px dot becomes a square.
- **Icons** are the design's SVGs through iced's `svg` feature, colored by
  `svg::Style { color }`, so no literal color.
- **The input region comes from the widget tree.** `iced_exwlshell` collects
  `InputRegionActions` from every widget's `operate` after each update and
  sets their sum as the surface's input region. `hit.rs` is a leaf that
  reports its own bounds; laid over a control in a `stack!` it makes that
  control the only part of the surface that takes the pointer. Seen in
  `WAYLAND_DEBUG`: `wl_region.add(864, 4, 192, 24)`, the eight dots. A surface
  with no `Hit` keeps whatever region it had.
- **Workspace dispatch under the Lua config** is
  `dispatch hl.dsp.focus({ workspace = N })`; sent by hand, it answers `ok`
  and switches. It acts on the focused monitor, whichever bar was clicked.
- **Hyprland state is re-queried, not tracked:** any event for which
  `Event::changes_workspaces()` holds asks `j/monitors`, `j/workspaces` and
  `j/clients` again. `activewindow` carries the class and the title itself.
- **Covered means real fullscreen.** A workspace's `hasfullscreen` is also
  true for a maximized window, which leaves the bar in sight (seen: the
  nested kitty reports `"fullscreen": 1`). A monitor is covered only when a
  client on its active workspace has bit 2 of `fullscreen` set (0 none,
  1 maximized, 2 fullscreen, 3 both). This replaces the POC's rule above.
- **Vitals** are sampled once per second on the blocking pool, only while a
  bar can be seen on an uncovered monitor. The first cpu reading has no value
  (it needs two samples). At 100% load the cpu cell turned red; at 74 degrees
  the temp cell turned `swirl-3`.
- **Media** is a blocking MPRIS reader on its own thread (zbus 5, blocking
  API). **Updates** run `checkupdates` and `yay -Qua` ten seconds after the start and
  then every `bar.updates_minutes`, with `nice`, once for the process: a hide and show
  or a config reload counts nothing anew. Ten seconds after pacman's lock went for the
  last time they are counted again (inotify), whoever ran the upgrade; the terminal of
  the click cannot be waited for, `kitty -1` hands over and ends. With neither count,
  as without a network, it tries again after five minutes. A dry run counts only
  with stand-ins for both, because the real ones ask the network.
- **The weather cell is off** until `[weather] at` names a place; see
  "The bar's readout, status and weather".
- **With `swirl = still`** the bar on H1 submitted 161 frames in 10 s: 15 per
  second for the traces and one per second when a number changes. The whole
  bar is one surface, so each of those frames redraws its swirl windows too
  (same phase, same picture). CPU 11 ms/s. A covered monitor's bar has no
  vitals in its view and is never redrawn.
- **A left swirl window can be zero wide** at 1920 with a long title and a
  media cell: the cells take what they need and the window gets the rest.
- **`docs/quickshell-inventory.md`** lists what the Quickshell config does,
  read by a subagent, nothing run. David wants to keep the functions, not the
  look.

## Step 3 of the slate plan: facts verified (2026-12-28)

The frame of the two side panels, seen in the nested Hyprland on the headless
1920 x 1080 output, in stills beside `reference/screens/control-day.png` and
`ask-day.png`, in a 60 fps recording, and six times slower in stills. David
has not yet compared the motion with the prototype: that is the plan's stop.

- **The panels** (`side.rs` in both crates, role `Side(Left | Right)`,
  `overlay`, 440 wide, anchored to their edge, top and bottom):
  `hyprshellctl ask` and `hyprshellctl control` open one on the focused
  monitor and close it. Esc closes the one that holds the keyboard; the cross
  closes too, but no pointer has clicked it yet. They replace the test sheet.
- **What hangs in them:** the control menu has its real plates (see its section
  below); ask still has stand-in slabs (`ASK` in `hyprshell/src/side.rs`),
  which step 8 replaces.
- **No bottom margin for the bar.** The spec asks for 32px and an exclusive
  zone of 0. With a zone of 0 Hyprland already ends the panel where the bar's
  exclusive zone begins; a margin on top of that left a 32px hole. The panel's
  height comes from `responsive`, never from the output's size.
- **Every moving part is a number, 1 away and 0 home,** in a `Tween` in
  `side::Panel`; the view turns it into an offset, an inset or an alpha.
  Opening and closing only `retarget`, so an interruption starts from what is
  on screen. Unit tests hold the values equal across the instant of each
  turn. Closing does not name the plates or their controls: they leave with
  the body and it returns in 110 ms.
- **A closed panel stays mapped for 500 ms,** the time the last part needs,
  then its surface is unmapped. A panel that stands asks for no motion frames.
- **A leaving panel holds nothing.** The moment it is told to close,
  `reconcile` sends `KeyboardInteractivityChange` (none) and `SetInputRegion`
  with an empty region; one that turns around gets both back. Seen in
  `WAYLAND_DEBUG`: `wl_keyboard.leave` 0.2 ms after the close, with the layer
  still mapped.
- **Parts are placed with `pin` at negative or overflowing positions.** wgpu 27
  accepts a viewport outside the target and iced scissors it to the surface,
  so a plate can slide in from beyond the edge.
- **Order in the `stack!`:** ground, body, strip, notch, column, frame. What
  hangs off the frame passes under it.
- **The slits** of a plate are 3 wide, 25 and 13 from the edge on the frame's
  side (measured in the reference; the step 0 test surface had them at 21
  and 15).
- **Hyprland fades a new layer in by itself,** over the shell's own motion.
  The shell's surfaces need
  `hl.layer_rule({ name = "hyprshell", match = { namespace = "^hyprshell$" }, no_anim = true })`
  in the user's config. The shell does not add it: same rule as for binds.
- **`[motion] controls_ms` and `decor_ms`** scale every duration and delay of
  their kind; 90 and 950 are the design. `controls_ms = 540`, `decor_ms = 5700`
  is the prototype's slow motion (its key `s` is six times). 0 turns that kind
  off; 1000 and 10000 are the most the config accepts. The bar's rise and windows follow `decor_ms`; its 60 ms exit does not.
- **`grim` needs about 400 ms per full frame** in the nested compositor. Motion
  is checked with `wf-recorder -o H1 -r 60` and `ffmpeg`, or slowed six times.
- **Cost with the control panel open,** release build, `panel` mode: 20 ms of
  CPU per second for the whole shell (bar included). Not yet measured on the
  real monitors.
- **`ctl::Command::ALL` is the only list of commands:** parsing, the error
  text and `hyprshellctl`'s usage line all come from it.

## Step 8 of the slate plan, wallpaper and quit: facts verified (2026-12-28)

Seen in the nested Hyprland on the headless 1920 x 1080 output beside
`reference/screens/desktop-day.png`, `desktop-night.png` and `quit-day.png`,
and on a second headless output at scale 1.25. Not yet run on David's real
monitors. No pointer ever moved over the quit menu or clicked it.

- **The wallpaper** (`wall.rs` in both crates, role `Wall`, `bottom`, all
  four edges, exclusive zone -1 so it lies under the bar too, no input): the
  swirl column in the middle with the date in its notch, the dot field, the
  ghost clock. The dot field, the ghost clock and the date have the
  reference's bounding boxes to the pixel. `hyprshellctl wallpaper` switches
  to the swirl over the whole screen and back. The kind is in the config since
  pictures came: see "Pictures as wallpaper".
- **The column is centred** on the output; the reference's `x: 800` is the
  centre of 1920.
- **Dots are an SVG.** `hyprshell-core/src/dots.rs` is the prototype's
  `dotPath`, checked against its output character by character; iced's `svg`
  draws it and `svg::Style { color }` gives it `plate`. The ghost clock's
  handle is made once per minute, not once per view.
- **The wallpaper's frames:** two windows at `[swirl] fps` in `panel` mode
  (480 submissions in 10 s at 24), half that in `screen`, none in `still`,
  and none at all on a monitor whose workspace holds a real fullscreen
  window. A maximized window (`fullscreen: 1`) does not count: the bar is in
  sight. With the wallpaper, the bar and the POC's clock (since removed) on
  one 1920 x 1080 output: 19 ms of CPU per second in `panel`, 8 in `still`.
- **It is on `bottom`, not on `background` as the design says,** because
  Quickshell's is there too (since 2026-12-29). Hyprland draws a layer in the
  order its surfaces were mapped. When another wallpaper maps later (`openlayer`
  on socket2), `wall::covered` finds ours under it in `j/layers` and the shell
  sends it to `background` and back, which counts as mapped anew. Something
  smaller than the screen stays over it. Seen with a stand-in mapped before,
  after, and on a new output; a hide, a show and a change of the config keep the order.
- **The POC's clock is gone** (2026-12-28), code and config: a `[clock]` section
  left in a config file is an unknown key, so that file is rejected.
- **The quit menu** (`quit.rs` in both crates, role `Quit`, `overlay`,
  612 x 306, anchored to the top with a margin that puts the card 20 above
  the middle: 370 at 1080, as in the reference; exclusive keyboard):
  `hyprshellctl quit` opens it on the focused monitor and closes it. Up and
  down or ctrl k and j move the selection and go round, enter picks, Esc
  closes. A menu that is leaving takes no key.
- **The entries, the card's size and the lock are others since 2026-12-29:** see
  "The quit menu as designed".
- **What the entries run** is `hyprshell-core/src/session.rs`: `systemctl
  suspend`, `hyprctl dispatch hl.dsp.exit()` (`dispatch exit` under a
  `.conf`), `systemctl reboot`, `systemctl poweroff`. The runner is passed
  in; the shell passes `apps::spawn`. **None of them was ever run.** On the
  bench the runner was a line in the log, and enter on `log out` wrote
  `would run ["hyprctl", "dispatch", "hl.dsp.exit()"]`.
- **Quickshell ended every window's program before logging out or powering
  off,** and since the section on what outlives a restart this shell does too.
- **A menu that opens under the pointer must not follow it.** The middle of
  the screen is `log out`, and iced reports the pointer as soon as the
  surface is mapped. Only a pointer that has moved selects
  (`Quit::pointer`), and it is compared by its place on the surface: an
  entry that drops into place under a pointer at rest has not been pointed
  at. A fresh menu always starts on `lock`.
- **The selected entry** is the word sixteen times in `accent-fill` on a
  4px square, a third of the way apart, and once in `on-accent`. A square,
  not `PORTING.md`'s circle: the reference's outline has square corners.
  Its bounding box matches the reference.
- **Slate Grid sits 1px lower in iced than in the browser** at 30px with a
  line height of 40 or 44; at 38 it does not. The quit menu raises its
  lettering by one.
- **The card's frame** is four `Plate`s: `ground` under the column and under
  the menu's plate (6 left and right, 3 above and below), then the two in
  `plate`. The menu's plate slides out from under the column by its own
  `inset` while it moves left; its text is cut by a `container` that clips.
  The column is drawn last.
- **`hl.dsp.cursor.move({ x, y })`** moves the nested compositor's pointer
  but sends the surface under it no motion, so it cannot stand in for a
  mouse. `hl.dsp.window.fullscreen({ mode = "fullscreen" })` makes a real
  fullscreen window, `"maximized"` undoes it.
- **`grim -g "x,y wxh"`** of a small region takes 16 ms, against 400 ms for
  a whole output: stills are enough to follow motion slowed six times.
- **No mark in the quit menu:** the reference's card has none.

## Step 4 of the slate plan, run: facts verified (2026-12-28)

Seen in the nested Hyprland on the headless 1920 x 1080 output beside
`reference/screens/run-day.png` and `run-search-day.png`, in day and night, in
stills and in a 60 fps recording. Not yet run on David's real monitors, with a
real keyboard or from a real bind.

- **Run** (`run.rs` in both crates, role `Run`, `overlay`, 1040 wide, top,
  exclusive keyboard): `hyprshellctl run` opens it on the focused monitor and
  closes it, Esc closes. It replaces the test field of step 1. Three keys sent
  10 ms after the command all land in the field.
- **Every part is a number in `core/run.rs`,** as in the side panels. The
  previews' cascade is a function of the time since it started.
- **Switch workspace only after run let go of the keyboard.** Hyprland then
  focuses the last window, on whatever workspace that is; a dispatch sent
  before that is undone at once. Seen in the event log, three times in four.
  The dispatch waits 30 ms now: eight times in eight it holds. Anything else
  that dispatches while it closes an exclusive layer has the same problem.
- **Never let the last layer of a clipped part be empty.** iced 0.14
  (`iced_graphics` `Stack::merge`) is off by one: when it skips an empty layer
  it merges what lies above into that layer and cuts it to its bounds. During
  the cascade the bar, its swirls and the later cells were not drawn, because
  an empty cell had no dots yet. Each cell ends with a transparent quad. A
  `clip(true)` around a `stack!`, or any stack with a smaller viewport, needs
  the same care. It shows in motion only: record, stills miss it.
- **A `stack!` drops a `None`** and the parts after it move up a place, and
  their state with them: the field lost its focus. `held` keeps the place.
- **Input region:** the bar, and the previews or the list, following them as
  they move; an empty rectangle while run leaves. Seen in `WAYLAND_DEBUG`.
- **The clipboard is on.** Ctrl+v pastes into the field, and enter or a click
  on a sum copies its value, seen through `wl-paste`. The cost is one more
  thread, which sleeps on the display.
- **Apps** are indexed at start and when a folder of desktop files changes
  (`notify`), with their icons (`freedesktop-icons`, SVG or PNG): 100 apps, 94
  with an icon here. The others get a letter.
- **What starts:** an app or a command goes through `apps/exec.rs` in a process
  group of its own (a test runs one), `sudo` and terminal apps in `kitty --`;
  a search goes to DuckDuckGo through `xdg-open`, as in Quickshell, and only
  into the log under `HYPRSHELL_DRY_RUN`. **No app, command or search was ever
  started from run on a screen.**
- **Cost:** open and at rest it adds about 3 ms of CPU per second to the
  shell. Nothing of it runs while it is closed but the folder watch.

## Step 5 of the slate plan, notifications: facts verified (2026-12-28)

Seen on the bench's 1920 x 1080 output beside
`reference/screens/notifications-day.png`, clicked with `wlpointer`, on a
private D-Bus. Not yet run on David's session bus: Quickshell owns the name.

- **The cards** (`toasts.rs`, role `Toasts`, `overlay`, top right, 404 wide):
  the model in `hyprshell-core/src/notify/` decides who shows, where and for
  how long; `notify/card.rs` has the heights and the motion. The surface has
  room for `max` cards and keeps its size; only the cards are in its input
  region. It is unmapped 380 ms after the last cross.
- **One monitor for all cards:** the one that had the focus when the first of
  them came. The next one is chosen when the stack was empty.
- **The name is asked for, never taken.** While another daemon has it the log
  says `no notifications: another notification daemon is running` and
  `hyprshellctl reload` asks again. So: stop Quickshell's server, then reload.
- **From `notify-send` to the first frame is 14 ms** (4 ms to the shell, 10 ms
  to its surface's first submit). In that frame the card is still outside the
  edge; the next one, at 43 ms, shows it.
- **No card, no work:** 0 frames and 0 wakeups of the main thread in 5 s with
  `still`. A card with a life wakes the shell once per dot, 42 times. An urgent
  one that stands costs nothing with `still`, and the paint's 24 frames per
  second otherwise, for as long as nobody deals with it.
- **Cards rest under the pointer by position, not by card:** the pointer's
  height is kept in `Notes`, so a card that moves up under a resting pointer
  stops counting too.
- **A picked action also ends the note:** `notify-send -A` printed the key and
  exited. A click on the title sends `default` when the note has one, and
  dismisses it either way. No activation token is sent, so a program that
  wants the focus asks Hyprland by itself.
- **Texts are cut on the reader thread** with iced's own `Paragraph`, before
  the note enters the state. Lettering ends in three points: Slate Grid has no
  `…`, and a glyph of another font moves its whole line down by 3px. The same
  happens to an app or an action with an accent; the font only has ASCII.
- **Control menu open, or shell hidden:** nothing pops up, not even urgent
  ones; `quiet` lets urgent ones through. Everything is in `Notes::history()`
  (100 at most, not kept across a restart), and the bar's bell counts it.
- **For the control menu:** `state.notes.history()`, `dismiss`, `act`,
  `clear`, `set_quiet`; hand the returned signals to `App::tell`.
- **Testing:** never on the real session bus. Start
  `dbus-daemon --session --nofork --print-address=1`, export its address as
  `DBUS_SESSION_BUS_ADDRESS` for the shell and for `notify-send`.
  `dbus-test-tool echo --name=org.freedesktop.Notifications` plays the other
  daemon.

## The game menu and the system panel: facts verified (2026-12-28)

Seen in the nested Hyprland on H1, 1920 x 1080, day and night, beside
`reference/screens/game-day.png`, clicked with `wlpointer`, typed with `wtype`,
recorded at normal speed and six times slower. Not run on David's own monitors.

- **The menu** (`game.rs`, role `Game`, `overlay`, all edges, zone -1):
  `hyprshellctl game` opens it on the focused monitor and closes it. The state
  is `hyprshell-core/src/game`, the panel's own is `game/panel.rs`, the machine
  is read by `system`.
- **One widget draws it all.** `sheet.rs` takes plates, swirls, graphs, marks
  and labels as data and finds what the pointer hits. It is drawn again only
  when `Arc<GameView>` is another one; the shell keeps the old `Arc` while the
  view is equal. `graph.rs` draws a whole dot matrix in one call.
- **`game.toml` beside the config** holds which tools are on, where the cards
  were dragged, the crosshair's shape and size. The shell writes it, never while
  something is held. The config has `[game] tools`: which tabs, in which order.
- **Pinned and closed:** the surface stays, without a keyboard, and its input
  region holds the pinned cards. The crosshair adds nothing to it: a click on it
  reached the window below. Nothing pinned: unmapped, and the sampler, the
  `pactl subscribe` child and the writer are gone. A click on the pin of a
  closed menu's last card unmaps it.
- **24 threads and 5 disks:** threads in four columns of `ceil(n / 4)` rows that
  share the 112px of the design. Five disks lie 51px apart; more than five lose
  their second line, and at most seven are shown.
- **The user column is 16px wider than the design's,** taken from the program:
  `ovsiankina` was cut.
- **Watts of the cpu are missing:** RAPL is readable by root only. The line then
  leaves them out.
- **The first second has no load per process,** because a load needs two
  samples: the list is by pid until then. The graphs start empty at every
  opening; nothing is sampled while the panel is not on screen.
- **Terminate and kill ask twice:** one press turned the button into `sure?`, the
  process was alive 3 s later and the button calm again; two presses ended it.
  Seen with keys and with the pointer, on a `sleep` started for it. `send` and
  `nice` act at once, as in the reference. `send` was not pressed.
- **`HYPRSHELL_DRY_RUN`** lets only commands that read run, logs every other and
  refuses a signal or nice value to anything not named `sleep`.
- **The recorder hands over to snip:** the menu leaves first, then the screen
  is captured (`App::asked`). `screen` takes the monitor with the pointer at
  once, `area` opens the picking. While a video runs, its word says `stop` and
  the line below counts.
- **Lettering sits 1px off the browser's,** up or down by its size: `raise` in
  `sheet.rs`, measured. The outline of lit words is copies of the word.
- **Cost, release build,** H1 only, swirl in `panel` mode, 30 s per row, CPU as
  utime + stime of the whole shell, wallpaper and bar included:

  | state | `panel` | `still` |
  |---|---|---|
  | menu closed | 37 ms/s | 14 ms/s |
  | open, system card only | 50 ms/s | 21 ms/s |
  | closed, system card pinned | 43 ms/s | - |
  | closed again | 37 ms/s | - |

  The open panel adds 13 ms/s, 1.3% of a core, under the design's 2%. The whole
  shell is at 5% then, most of it the wallpaper and the bar.
- **Not measured: a fullscreen game's frame rate** with and without a pinned
  tool. No game can run in the nested compositor. A pinned tool is a mapped
  `overlay` surface, so expect no direct scanout while it is there.

## The control menu: facts verified (2026-12-28)

The right panel's sliders, buttons and list of notifications, seen in the
nested Hyprland on H1 beside `reference/screens/control-day.png`: positions
within 1px. Clicked, dragged, scrolled and typed at with `wlpointer` and
`wtype`, against stand-in programs. No write has reached a real device from
the panel: no real DDC monitor, sound card, network, adapter or logind.

- **Files:** `hyprshell-core/src/controls.rs` holds the values and turns a hand
  into an `Order`; `main.rs` `obey()` carries it out. `control.rs` places the
  plates, `options.rs` is the slider row, `buttons.rs` the rows of buttons,
  `face.rs` plates under a content (one always there, one under the pointer),
  `lettering.rs` text and icons. The color menu is
  another page of the same panel, see its own section.
- **Readers run only while the panel is open** (`vm.control`): `pactl
  subscribe` (the game menu's mixer shares it, and the two writer threads),
  NetworkManager, BlueZ, one thread each. Each hands its `Stop` to
  the subscription, so dropping that ends a thread that blocks. After closing,
  the list in `/proc/<pid>/task` and the child processes are those from before.
- **One write at a time.** A 1.5 s drag of light gave 13 orders and 7 writes to
  a stand-in `ddcutil` that takes 250 ms, none overlapping, the last one the
  value under the hand. Volume and gamma answer in 15 and 5 ms, so every 5%
  step is written.
- **Readings are ignored for 1 s after the hand moved,** or a slow answer would
  pull the knob back.
- **A slider without a backend says why** in place of its line: `this monitor
  takes no commands`, `no output`, `hyprsunset does not run`.
- **`HYPRSHELL_DRY_RUN=1`** only logs writes; `HYPRSHELL_FAKES=<dir>` names
  programs that stand in, for reads and writes. Calls to the system bus are
  made in a dry run only if `DBUS_SYSTEM_BUS_ADDRESS` is set.
- **Quads lie under the plates of their layer.** A filled container on a plate
  shows only when something opened a layer in between (a `stack!`, an
  overflowing `scrollable`). Use a `Plate` for a line on a plate.
- **`pin` lays its content out in the room that is left,** so a plate sliding
  over the right edge wrapped its text anew. `Face` keeps a fixed width.
- **iced's svg color filter ignores alpha;** `lettering::icon` sets `opacity`.
- **Esc needs the keyboard on the panel,** which has it on demand. With the
  pointer moved out onto the desktop, Esc closed the panel in two runs and did
  not in two others, where Hyprland had moved the focus. The command and the
  cross always close it.
- **Cost with the panel open:** 46 to 54 ms of CPU per second against 34 to 45
  closed (bench, two outputs, `panel` mode, release build, with a game running
  on the machine). After closing, the frames per second are those from before.

## The ask panel and the marks: facts verified (2026-12-28)

Seen in the nested Hyprland on H1 beside `reference/screens/ask-day.png`, in
day and night, and on a headless output at scale 1.25; typed at with `wtype`,
clicked and scrolled with `wlpointer`, recorded at 60 fps. The caption, the
ring and the questions are where the reference has them to the pixel. **No
real Ollama ever answered:** none runs here. A loopback server that streams a
reply in pieces stood in for it.

- **The assistant is a local Ollama:** `[ask] url` and `model` (empty: the
  first one installed). `tokens/slate.toml` had no key for it. When nobody
  listens the thread says `no assistant answers at http://127.0.0.1:11434`.
- **Two of the three questions are answered by the shell,** picked or typed:
  `why is the fan loud?` measures cpu, temperature and the busiest process for
  0.7 s, `summarise my notifications` lists app and title. Those exchanges are
  `private`: they are left out of what the assistant is told later. Only
  `how do i float a window?` goes to it.
- **The conversation is in the state** (`State::ask`), not in the panel:
  closing cancels nothing. One thread per question, gone with its answer
  (seen in `/proc/<pid>/task`). `/clear`
  starts over, as in Quickshell, and the antenna comes back.
- **The first key:** three keys sent 10 ms after `hyprshellctl ask` all land.
  With no wait at all the first two went elsewhere.
- **The field keeps the keyboard:** a click that no widget took focuses it
  again (`Message::Pressed`). Up and down scroll the thread. It is held to its
  end, so a piece that arrives is in sight; iced counts `scroll_by` from there.
- **A mark** is a list of beats in `hyprshell-core/src/mark.rs`, 34 ms apart to
  arrive (30 of them) and 25 to leave (4). What a beat does is a function of
  the seed and its number. `hyprshell/src/mark.rs` draws the SVG once into a
  mask (`resvg`, the one iced has already) and applies each beat once to a
  picture of its own, in `mark.wgsl`. Leaving halfway and coming back go on
  from the torn picture: seen frame by frame.
- **To hang another mark:** `Panel::mark`, or a `Mark` of your own that gets
  `advance` and `leave`, its `next_deadline` in `ViewModel::wake`, and
  `mark::view` at `MARGIN` up and left of its place. The brain is there and
  hangs nowhere yet: it belongs to the color menu.
- **The emblem of the control menu** arrives the same way. What flies off its
  left side is cut by the edge of the surface, 20px away.
- **A mark that stands asks for no frame.** With `still` the open panel is
  drawn twice a second: that is the caret of iced's `text_input`.
- **Cost with the panel open:** 52 ms of CPU per second against 43 closed, in
  `panel` mode, with a game running on the machine.

## Step 7 of the slate plan, snip and record: facts verified (2026-12-28)

Seen in the nested Hyprland on H1 (1920 x 1080), day and night, and on a second
headless output at scale 1.25, driven with `wlpointer` and `wtype`. Not run on
David's own monitors.

- **The layer** (`snip/` in the core, `snip.rs` and `freeze.rs` in the shell,
  roles `Snip` and `Snipped`): `hyprshellctl snip` and `hyprshellctl record`
  open it, turn it into the other kind, or close it; while a video runs both
  end it. `snip::Snip` carries it from picking to the flash or the recording.
- **The picture is exact.** A window's file had 0 pixels different from the same
  window cropped out of a full `grim`, on H1 (1878 x 1006) and at 1.25
  (1868 x 988). It is cut from the frozen frame, so no dim, line or tag can be
  in it.
- **`grim` puts the pointer in the picture** on a headless output, where
  Hyprland draws the pointer itself. Not checked on a monitor with a hardware
  pointer.
- **Capture first:** `grim -t ppm`, 8 ms an output (png: 121 ms). Each frame is
  uploaded once; an open snip that nobody touches draws no frame. The content
  boxes arrive about 25 ms after the surfaces open.
- **Esc unmaps the surface 12 ms after the key,** `wtype`'s own start included.
- **`wf-recorder` needs `--no-damage`:** without it a still screen gave an empty
  file and it did not hear SIGINT. **It needs `-p color_range=tv`:** without it
  the file says full range and black plays as dark grey.
- **`wf-recorder` is deaf to SIGINT in its first moments.** `interrupt` says it
  every 200 ms until it has ended, and kills it after ten seconds.
- **A recorder ends with the shell,** also after `kill -9`, through
  `setpriv --pdeathsig INT`; the file still plays. The signal comes when the
  thread that started it ends, so that thread waits for it.
- **A recording has a surface of its own** (`Snipped`): the window below gets
  the keyboard back only when the surface that had it is gone.
- **Hyprland gives the keyboard to the window when snip goes, also when run or
  another menu lies between.** `App::regrab` asks again for that menu, once
  snip's surfaces are closed; asking before that did nothing. The same holds for
  every surface that had the keyboard or the pointer, so all of them are in
  `App::letting_go`.
- **At 1.25 a shader's viewport and a snapped quad round differently.** The
  paint goes one pixel under the lines, or a dark line shows between them.
- **3 s of a region at 1.25** gave 376 x 376 for 2.999 s from a box of
  376 x 377: yuv420p has even sizes only.
- **Sound** has its own command and key now, see "Snip reads, searches and
  records sound". `gpu-screen-recorder` is preferred when it is installed; it is
  not, so its arguments are not tried.

## Live previews in run: facts verified (2026-12-28)

Seen in the nested Hyprland on H1 (1920 x 1080) in stills and in a 60 fps
recording, with a playing video, a scrolling terminal and windows on hidden
workspaces. Not run on David's own monitors.

- **`grim -T <identifier>` takes one window,** also on a workspace nobody sees.
  The identifier is `stableId` in `j/clients`. 9 to 17 ms a window as `ppm`
  (`png` 40 to 70, `-s 0.2` 32), so no capture crate was added.
- **A window on a hidden workspace stands still:** Hyprland sends it no frame
  callbacks, and a capture does not change that (two pictures of a ticking
  terminal, a second apart, were the same). So `Mini::live` is true only for
  windows on a workspace some monitor shows; the others are taken once per
  opening, and again when the field is cleared.
- **`subscriptions::pictures`** takes them one at a time, off the UI thread. A
  round starts 100 ms after the last one, or later: it rests for as long as it
  worked. A picture equal to the last is not sent. `run::wants` is empty while
  run is closed, leaving or listing matches, and that ends it.
- **The picture is cut, not squeezed,** to the shape of its place in the row,
  and shrunk to two pixels for each logical one. The row follows the windows
  while run is open.
- **grim 1.5 crashes (SIGSEGV, a core dump) on a window that is changing
  size,** most of a second when its neighbour opens or closes. A window that
  gives no picture is tried again after 500 ms, three times, and keeps what it
  has. Without grim the flat tiles stay.
- **A `stack!` is as large as its first layer.** An empty `Space` first made
  the letters vanish.
- **Cost,** release build, two live windows, CPU per second: with pictures the
  shell 103 ms, grim 48, Hyprland 83; without grim the shell 52, Hyprland 37.
  Two windows of 1693 x 1366: shell 144, grim 87, Hyprland 153. The first round
  of nine windows took 147 ms, over before the windows slide in.
- **Closed, nothing of it is left:** no child, no thread, 0 captures in 3 s, and
  the CPU and the wakeups of before.
- **Every capture is a `screencast>>1` and `>>0` on socket2.** The shell drops
  them in the reader thread; Quickshell ignores them too.

## The little menus and the agenda: facts verified (2026-12-28)

The bench again, on H1, beside `control-bluetooth-day.png` and
`control-day.png`, in day and night, in stills and six times slower in a
recording. NetworkManager, BlueZ and `pactl` were stand-ins with 25 networks,
5 devices, 3 outputs: no real network, adapter or sound card was ever told
anything.

- **Files:** `little.rs` and `agenda.rs` in both crates: what a press does in
  the core, the widgets in the shell. A press is a `Hand`, its answer an
  `Order`.
- **A scan is a sender.** `App.scan` holds it while the view-model says
  `scanning`; dropping it ends the task on the blocking pool, which stops the
  discovery on the bus connection that began it. BlueZ keeps a discovery only
  as long as its connection. Seen: stopped 6.00 s after its start, and at once
  when the panel closed.
- **NetworkManager says later how it went.** The call to connect answers at
  once, so `did not connect` comes from the state that leaves `connecting`. A
  wrong password leaves a saved profile behind: `forget` it to be asked again.
- **While a password is typed the list of networks stands still:** what comes
  waits in `net_later`. A row that moves takes its field's place in the widget
  tree, and the keyboard with it.
- **A widget that comes and goes before a `text_input` in a `stack!` costs it
  the keyboard:** the tree is compared by place. The quiet words are an empty
  text instead of none.
- **The panel's keyboard is exclusive while one of its fields is typed in,**
  on demand otherwise. Esc goes back one step: the little menu, or the field
  of the to do list, then the panel.
- **The night light menu has the warmth alone.** hyprsunset has no schedule,
  so the design's `when` is left out.
- **The chosen tab has an outline of 4px:** iced has no text stroke, so it is
  45 copies of the word under itself (`lettering::outlined`).
- **`agenda.toml` is next to the config.** The countdown of 25, 5, 15 and 50
  minutes that was here is gone: see "The agenda's clocks".

## The color menu: facts verified (2026-12-28)

The bench, on H1, beside `color-day.png`, day and night, in stills and six
times slower in a recording. Dragged, clicked, scrolled and typed at with
`wlpointer` and `wtype`; the config file was the bench's own.

- **Files:** `color_menu.rs` in the core turns a `Hand` into an `Order` around
  the model in `wheel.rs`; `hyprshell/src/color.rs` has the widgets.
- **The preview is `config.colors` itself.** Every hand puts the wheel's colors
  there, so `Palette::of` recolors every surface during a drag. A config reload
  meanwhile goes through `Wheel::sync`: the echo of the shell's own write moves
  nothing, an edit by hand wins.
- **The file follows when a button or a key goes up.** While `vm.colors` holds,
  `event::listen_with` reports every release and `Wheel::release` says once
  whether there is news. If the panel goes first (closed with a key held,
  hidden during a drag), `reconcile()` writes. Seen with `diff`: nothing during
  the drag, one line after it, the file as before after `revert to default`. A
  key of the user's own loses the remark behind it on its line when it is
  reverted, and keeps the one above.
- **Two pages, one panel.** `side::Panel` has its own `page` and, once asked
  for, a `color` page. `Panel::swap` moves nothing of the frame: the old page
  fades in 60 ms (`Palette::faded`, iced has no group opacity), the new one
  slides in, and its swirl, with a seed of its own, grows over the old one.
  Swapped back halfway, both turn around from what is on screen; only the title
  starts again, because its words are others.
- **The control menu's readers stop while the color menu shows** and start
  again on `back`, which also reads light and night light anew.
- **Esc closes the panel,** as in the prototype; only in the hex field does it
  leave the field first.
- **The line of a harmony is beads:** a row of 2px dots, one per pixel. iced
  draws no line at an angle without its canvas.
- **No cards pop up over it,** as over the control menu; the bell counts them.
- **Color presets** are `[[colors.preset]]`: a `name` and the three groups. A
  group that was the design's is left out, not written as its value: text and
  accent are other colors at night. Two rows were added to the menu, 78px in
  all; seen on H1 day and night, everything above them where it was.
- **The preset row compares, it remembers nothing:** `Wheel::preset` is the
  first of `default` and the presets whose three groups are the current ones,
  else `free`. So a rename in the file shows at once, and a preset with the
  colors of an earlier one is passed over.
- **The writer only adds presets,** by name, and never changes or removes one:
  a drag that ends while David edits the file cannot take his edit back. The
  first goes to the end of the file, because toml_edit counts the comments
  under `[colors]` to the next header and would put them below the preset.
- **`save as preset` is written on the press, the preset row on the release,**
  as `harmony` is. A core test holds each to one write.

## The whole shell: facts verified (2026-12-28)

Every surface opened once on the bench (H1, 1920 x 1080, release build) and put
beside its reference. Sound, Bluetooth, NetworkManager and `ddcutil` were
stand-ins, D-Bus was private. Not run on David's real monitors.

- **One rule for the keyboard** (`State::take_keyboard`): whoever takes it
  closes the others that had it. That is run, ask, quit and game. The control
  menu only listens, so it stays beside them; it closes them when one of its
  fields is typed in. The prototype closes only run and quit for each other,
  but two layers with an exclusive keyboard at once have no clear owner. Seen
  for seven orders of opening, each with keys that landed in the new one.
- **Snip lies over whatever is open** and gives the keyboard back: run, snip,
  Esc, a letter, Esc put the letter in run and then closed run. Anything that
  opens while snip picks ends snip.
- **Hidden means nobody listens:** `toggle` also ends the readers of Hyprland's
  events and of MPRIS, and asks both again when it shows. What stays are the
  doors: `hyprshellctl`, the notification server, inotify on the config and on
  the app folders, and the agenda's countdown (one sleep). The main thread woke
  0 times in 30 s.
- **A video goes on while the shell is hidden,** and so does its border with the
  stop button: nothing else on screen would say that it records.
- **Every reader has a `Stop`** now and goes through `subscriptions::reader`.
  One that loses its connection tries again every 3 s, without giving up.
- **zbus leaves a thread that wakes twice a second** for each connection it
  opens or closes: its `blocking` pool (1.7) never ends an idle thread.
  `sysbus::builder` connects and `sysbus::hang_up` ends the socket itself.
  Open every connection through `builder`.
- **The bar's bell is a button:** it opens the control menu. A click on the
  bar's recording cell ended a video.
- **The time ticks once per minute** (`ViewModel::tick`), for the bar and the
  wallpaper, and not at all while the shell is hidden.
- **A covered monitor:** with a real fullscreen window on H1 the paint lines in
  the log fell from 255 to 127 per second, those of the other output. The
  control menu opens over the fullscreen window.
- **After an output is removed Hyprland may focus another monitor than the one
  under the pointer,** and a menu opens there.
- **Cost,** release build, the bench's two outputs (1600 x 900 and
  1920 x 1080), 30 s per row, with a game running on the machine (rough):

  | state | CPU | wakeups, process | wakeups, main thread | threads | RSS |
  |---|---|---|---|---|---|
  | everything closed, `still` | 14 ms/s | 518 /s | 122 /s | 50 | 331 MB |
  | everything closed, `panel` | 42 ms/s | 1362 /s | 407 /s | 49 | 331 MB |
  | control open, `panel` | 61 ms/s | 1417 /s | 394 /s | 55 | 337 MB |
  | run open, live pictures, `panel` | 87 ms/s | 2513 /s | 428 /s | 50 | 375 MB |
  | game with the system card, `panel` | 57 ms/s | 1439 /s | 413 /s | 51 | 376 MB |
  | hidden | 0 ms/s | 138 /s | 0 /s | 38 | 310 MB |

  A run before it had 31, 54, 105 and 52 ms/s for the four `panel` rows. The
  138 of a hidden shell are the NVIDIA driver's (`[vkps] Update`). `still` is
  the heartbeats, 15 frames per second on each bar. The clipboard's thread wakes
  with every Wayland event: 100 per second in `still`, 375 in `panel`.
- **`docs/binds.md`** has the binds to paste, the order in which Quickshell's
  parts can go, and what has no replacement. Above all: without Quickshell
  `hypridle` locks nothing until its `lock_cmd` is changed.

## The bar's readout, status and weather: facts verified (2026-12-28)

Seen on the bench's 1920 x 1080 output, day and night, pointed at and clicked
with `wlpointer`. The status cell lies on `desktop-day.png` to the pixel. The
reference has no picture of a readout: the prototype's source was run in a
headless Chromium with the values of `tokens.json`, and that was compared.
No battery here: `bat` was only tested with written `uevent` files.

- **The readout** (`readout.rs` in both crates, role `Readout(Vital)`, `top`,
  276 wide with its rim of 6, as tall as its lines): one at a time, above its
  cell, on the bar that was pointed at. It takes no input. Its place is
  computed from the bar's own (`bar::vital_left`), so the row of vitals must
  keep ending where the workspaces begin.
- **A click pins it; the same cell, another cell, a workspace, a side panel
  or hiding takes it away.** Esc and a click elsewhere do too since the music and
  weather readouts, see their section.
- **No motion.** The prototype's CSS slides it up in 110 ms, but `motion.json`
  has no entry for it and controls are not animated unless David asks.
- **Its numbers are the system panel's:** `vm.machine` is on for both, so there
  is one sampler. A fact the machine cannot give has no line (no swap here:
  five lines for the cpu). `busy` is a thread at 50% or more. Busy threads and
  the busiest process come with the second sample, 0.2 s after the first.
- **Cost of an open readout,** both outputs, `still`, 10 s: CPU 33 ms per second
  against 16, main thread 143 wakeups against 119, and 16 frames per second of
  its own surface. The bars stay at 16 each. Closed, all of it is as before.
- **NetworkManager and BlueZ are followed while a bar is mapped** (`vm.links`),
  by the one reader each that the control menu uses too. In 10 s at rest their
  threads woke once. Hidden, the threads are gone. A service that does not run
  is waited for on the bus; without a system bus the readers try every 3 s.
- **The two icons:** `ink` when connected or on, half of `ink-2` when not, no
  bluetooth icon without an adapter. Wifi has no icon of its own in the design:
  the wired one means any way out. Bluetooth off was not seen on a screen.
- **The weather** comes from another service now: see "The bar's music and
  weather readouts".
- **A count of one digit is 18 wide,** as in the design; it was 17.

## The final review: what was fixed, what was left (2026-12-28)

Ten findings, each fixed behind a test that failed first. "Bench" means it was
also seen in the nested Hyprland.

- **The look is not saved into a config the shell rejects** (`config::edit`):
  an unknown key no longer costs the user their colors.
- **A held key moves, it never acts.** exwlshellev 0.21 never sets `repeat` on
  the presses a held key sends, so a check of that flag alone does nothing:
  `Down` in `main.rs` knows a repeat by the missing release. Every key goes
  through `Message::Key` for that. Bench: `t` held for 1.5 s left a `sleep`
  alive, two presses ended it.
- **Orders go only to a process the user picked,** not to a row the panel chose
  by itself, and never to the shell, pid 1 or the compositor, whose pid is the
  first line of `hyprland.lock` in its instance folder.
- **A dry run starts nothing:** `apps::spawn` and `snip::runner()` look at
  `HYPRSHELL_DRY_RUN` themselves. Readers still run, and so do workspace
  switches and files in the folders the config names. Bench: a typed `touch`
  left no file.
- **Whatever takes the keyboard ends the typing in the control menu.** A task
  keeps its draft, a password is dropped.
- **A pointer at rest chooses nothing in run,** neither a match nor a
  workspace. iced sends `on_enter` and `on_move` when a widget appears under a
  resting pointer too, so anything that selects on hover compares places on
  the surface, as in the quit menu. Bench.
- **What is typed into run is in the log at debug only,** or as the argv of a
  dry run.
- **A linked config is watched where it leads,** and the shell's own writes
  keep the link. Bench: an edit of the target reloads.
- **The time after a suspend:** every message compares the minute
  (`State::set_clock`), and the minute's and the countdown's sleeps are a
  `timerfd` on the wall clock, which is over at once after a resume. Bench: the
  minute and the end of a countdown came on time. No suspend was tried.
- **A drag in the mixer stays with its app's streams** when the list changes,
  and writes nothing once they are gone.

Left as they are, all minor: the bar names the last window after the shell was
hidden and none has the focus; one silent client blocks the ctl socket; a press
and release in one batch can leave the game menu holding a slider; `screen`
mode never frees the half-size textures of old window sizes; `/clear` does not
stop a running answer; a flood of notifications queues without a limit.

## The control menu's other functions: facts verified (2026-12-28)

Power profile, game mode, anti-flash, keep awake at start, pomodoro, stopwatch,
notes. Core, state, view-model, commands and keys. **The first three are drawn and
work otherwise now: see "The control menu as designed".** The rest waits. Tried on the bench with `hyprshellctl`, `wtype` and `wlpointer`.

- **What waits for its design is built and not listed.** `Tile::PowerProfile`,
  `GameMode` and `Flashbang` work as every other button does; in `Tile::ROWS`
  they show, and the power profile is then read when the panel opens.
  `Tab::Pomodoro`, `Stopwatch` and `Notes` the same with `Tab::ALL`; their
  `Page` has everything a widget needs, and `hyprshell/src/agenda.rs` has one
  empty arm for the three. `little::Hand::Details` and `Portal`, and
  `LittleView::portal`, have no button yet.
- **`power-profiles-daemon` is not installed here** and its name cannot be
  started; `upowerd` runs without it. `hyprshellctl profile` says so in a card.
  Against a stand-in on a private bus, `next` and a name were set and read.
- **Game mode** (`hypr/modes.rs`) sets Quickshell's options with
  `hl.config` at run time. A reload of Hyprland's config takes them all away,
  so turning one off is a reload and then the other one again; after any
  other reload (`configreloaded`) the shell sets what is still on. Seen with
  `getoption`. `hl.config` sends no `configreloaded`, so this makes no loop.
- **They are set in a dry run too,** like the dispatches of the workspaces: it
  is the bench's own Hyprland. **On the bench a reload also takes H1's mode and
  the `no_anim` rule,** which were set with `eval`: set both again, or `grim`
  waits for ever on an output that changed under it.
- **`grim` does not see a screen shader.**
- **Keep awake** is on at start (`[control] awake`), once per session of
  Hyprland: the button's last word is in `.hyprshell.awake` beside Hyprland's
  sockets. A change of the key in the config moves the button too.
- **Pomodoro and stopwatch** live in `agenda.toml` as moments, not as ticks. The
  rest of what stood here changed: see "The agenda's clocks".
- **The page of the agenda is kept** in `agenda.toml` (`tab`).
- **Keys of the agenda** go to it only while nothing is typed and no little menu
  or color menu lies over it. The panel has the keyboard once it was clicked.

## Emoji and clipboard history in run: facts verified (2026-12-28)

Seen in the nested Hyprland on H1, typed with `wtype`, clicked and scrolled with
`wlpointer`, with a `cliphist` database of the bench's own. David's history was
never read. Not run on his session.

- **The first character picks one place to look in** (`apps::only`). The characters are
  Quickshell's: `:` emoji, `;` clipboard history, `>` apps, `=` a sum, `$` a
  command, `?` the web. Quickshell only moves that kind to the top; here the
  others are left out. Its `/` commands do not exist here.
- **`hyprshellctl emoji` and `clipboard`** open run with the character typed and
  the list instead of the previews; while run is open they change the place and
  keep what is typed; the place's own command again closes. Neither text is kept
  as the last search: enter on that would copy something.
- **A list longer than eight rows** (`run::PAGE`, what the surface has room for)
  follows the selected row; the wheel moves it three rows a notch. The view-model
  carries only the rows in sight, never all 1924 emoji.
- **The emoji table** is `apps/emoji.tsv`, written by `tools/emoji.py` from the
  one inside GTK 4, plus Quickshell's few that are not single emoji. Names have
  only signs that Slate Grid has: `&`, brackets, `*`, `#` and accents leave a
  hole or another font's glyph.
- **`::` looks among the glyphs of a Nerd Font** (`apps/nerd.rs`, 2026-12-29): the rows
  of emoji, `Row::Emoji { nerd: true }`, with Nerd Fonts' own name as the note.
  `home`, `md home`, `md-home` and `nf-md-home` all find `md-home`. The key of the emoji
  closes run there too. `apps/nerd.tsv` has 10995 names for 10617 glyphs, written by
  `tools/nerd.py` from the `glyphnames.json` of 3.5.1, the version installed here: take
  the new one when the font moves on. One search takes under 2 ms, all rows made.
- **Their tile names its font** (`NERD` in `hyprshell/src/run.rs`): `Symbols Nerd Font`, else
  another installed Nerd Font. cosmic-text's own choice for a private codepoint is any
  font that has it, and Material Symbols has other pictures there. Without a Nerd Font
  the rows are there and copy, the pictures are not to be trusted (not tried).
- **Emoji show in color, 192 of 1924 do not.** cosmic-text falls back to DejaVu
  Sans Bold first, which has the smileys and the old symbols in black and white;
  the rest comes from Twemoji. Naming a font for the tile would change that:
  David's call.
- **A colored glyph ignores the text's alpha,** so a row's emoji waits until its
  row is half in sight.
- **`cliphist list` runs once per opening,** when `;` is typed, off the loop.
  `decode <id>` takes the number as an argument; `delete` wants a line on stdin
  and reads the number up to the tab. An image came back byte for byte.
  A list with nothing stored ends with an error.
- **The dry run never starts the real `cliphist`,** not even to read: only one
  in `HYPRSHELL_FAKES`. A script there that sets `CLIPHIST_DB_PATH` and execs the
  real program is enough.
- **`Clip`'s `Debug` prints its number only:** what was copied stays out of the
  log.
- **`>` and `=` alone leave run's second rule under the last row,** with nothing
  below it. The list was not changed: David's call.

## The rest of Quickshell's launcher: facts verified (2026-12-28)

Seen in the nested Hyprland on H1, driven with `wtype` and `wlpointer`, against
stand-ins for `cliphist`, `wl-copy`, `wtype`, `parec`, `songrec` and
`hyprpicker`. Nobody was asked about a song, no sound was recorded. Nothing
new is drawn: every row is one of run's, every note one of the shell's cards.

- **`/` actions** are `apps/slash.rs`: the rows look like a command's
  (`Row::Action`). One that lacks something, and `/wipeclipboard` when it was
  not typed whole, is written into the field instead of done
  (`Action::Retype`). None of them becomes the last search: enter on a fresh
  run would do it again. A path such as `/usr/bin/vim` is a command as before.
- **Scripts** are the executable files in `actions/` beside the config, read
  each time run opens.
- **`/accentcolor` alone** waits until run is off the screen: `hyprpicker`
  freezes it. `/dark`, `/light` and it write the config like the color menu.
- **qalc** is asked only for what `sum.rs` cannot do, about 25 ms a question,
  and only for a line that starts like a number or with `=`. Enter pressed
  before the answer waits for it. It gives a unicode minus, which is replaced.
- **qalc runs programs and writes files:** `command(...)` and `export(...)` do it
  as soon as the line parses, while it is still typed. Lines with such a name
  are never sent (`REACH_OUT`).
- **Exchange rates** are the ones qalc has. It does not fetch new ones by
  itself with its default config; `qalc -e` does.
- **Sub-actions** are apps in `App::actions`, with the icon of their app. They
  rank after every app whose name or description matches and before scattered
  letters, inside the same five places.
- **A click on a window in the previews** goes to that window, the middle
  button closes it and run stays. The row now follows `j/clients` while run is
  open. grim crashed once more on the window that changed size, and the retry
  covered it.
- **Dragging** is in the core only: `Do::Grab`, `Carry`, `Drop`,
  `PreviewsView::held`. No widget sends them.
- **`song.rs`:** `parec` writes 16 kHz mono into `$XDG_RUNTIME_DIR`, a wav header is
  put before it every `every_s`, and `songrec recognize --json` gets the file. The
  real songrec made a fingerprint of such a file with the network cut off.
  The recording is deleted when it ends.
- **A dry run's `snip::runner().read`** now runs only `grim` and `pactl` for real;
  every other program needs a stand-in.
- **A child that inherits an ignored SIGINT** (a shell started with `&` from a
  script) takes the ten seconds of `interrupt` to die. The real `parec` sets a
  handler of its own.
- **After run closes on an empty workspace** the focus can go to the monitor
  under the pointer, and the next `hyprshellctl run` opens there.

## The system tray, without its pixels: facts verified (2026-12-28)

Everything of a tray but what is drawn, which is "The bar and the tray". Tested against a
stand-in program on a private session bus, in unit tests and once in a shell
on the bench. Nothing was ever registered with, or asked of, a program on
David's own bus; one property of Quickshell's watcher was read there.

- **Files:** `hyprshell-core/src/tray/`. `mod.rs` is the model (`Tray`,
  `Item`, `Icon`, `Order`) and reads an item from its properties; `menu.rs`
  reads a `com.canonical.dbusmenu` layout into rows; `host.rs` is the D-Bus
  end. The top comment of `mod.rs` says how a widget is wired.
- **The host** (on since "The bar and the tray"; seen first in a build that was
  not committed): the shell owned `org.kde.StatusNotifierWatcher` on a
  bus where it was free, the stand-in's two items were in `State::tray`
  within a moment, hiding the shell gave both names back and ended the
  threads it brings (`tray`, `tray-bus`, and by the count one of zbus),
  showing it brought them and the items back. At rest `tray` woke 0 times in
  5 s, `tray-bus` and each zbus thread 0 or 1.
- **The watcher's name is asked for with flags 0, in a `RequestName` of the
  shell's own.** zbus has no way to pass no flag, and
  `BitFlags::<RequestNameFlags>::default()` is allow-replacement, replace and
  do-not-queue: with it a second host took the name from the first, in the
  test that is there for it. With 0 the bus queues the shell and hands it the
  name when the owner leaves; the icons it knew stay meanwhile, and a program
  that registers again is not there twice.
- **Beside another watcher the shell is a host only:** it registers with it by
  its connection, never by the name (a call to a name can start a program),
  reads `RegisteredStatusNotifierItems` and follows its two signals.
- **An item is known by service and path.** Quickshell lists
  `:1.44/org/ayatana/NotificationItem/x`; a program registers with a bus name
  (the path is then `/StatusNotifierItem`) or with a path alone on its own
  connection. It goes when its connection closes or when it gives up the name
  it registered as, whoever the watcher is.
- **One queue for everything:** a thread forwards whatever the connection
  receives, the watcher's object forwards registrations, the shell sends
  orders; the host takes them in turn and blocks in between. Several signals
  of one item are one `GetAll`, read when the queue is empty.
- **Items of libappindicator** (David's session has one item today, and it is
  of this kind) have no `Activate` and no `ItemIsMenu`. A plain press that
  fails with a method error opens the menu instead. Seen with a real one:
  a Python program with `AyatanaAppIndicator3` on the private bus, its window
  system the bench's. Its id, title, named icon and menu were read (three
  levels, a check, two radios, a row that is off, a hidden one left out,
  `_Open window` as `Open window`), the press opened the menu, and a click on
  a row printed in the program.
- **Icons:** a name is looked up in the item's `IconThemePath` first (flat or
  laid out as a theme, at most 2000 files looked at), then as run finds the
  icons of apps; a name that is found wins over the pixmap. Of several
  pixmaps the largest is kept, as RGBA with alpha not multiplied in. A menu
  row's `icon-data` is a png and is decoded.
- **zvariant keeps the children of a layout (`av`) as a variant in a
  variant** when built from a `Vec<Value>`, and as one on the wire: the reader
  unwraps as many as there are.
- **Menus:** read whole (`GetLayout(0, -1, [])`) when opened and again on
  `LayoutUpdated` or `ItemsPropertiesUpdated`; submenus that were open stay
  open if they are still there. Rows that are not visible are left out, and
  separators that separate nothing. `AboutToShow` is sent before the first
  read and for each submenu. A click sends `Event(id, "clicked", 0, 0)` and
  closes the menu.
- **The wheel** is sent as 120 a notch, negative for down: what Qt counts and
  Plasma sends. libayatana reads the sign the other way round: one notch down
  arrived in the Python program as `scroll 120` with direction up. The
  protocol names no sign; the one in `host.rs` is Qt's.
- **`HYPRSHELL_DRY_RUN`:** orders that act on a program (activate, secondary,
  context menu of its own, scroll, a click on a row) are only logged on the user's own
  bus, and the shell does not ask to be the host there. On a bus outside `/run/` (the
  bench's) both are real. Reading items and menus, and `AboutToShow`, still happen.
- **`hyprshellctl tray`** prints the items and every menu as text. It is
  answered by `hyprshellctl` itself (`tray::snapshot`), which reads the
  watcher's list and asks for no name, registers no host and sends no
  `AboutToShow`. Without a watcher it says so.
- **Testing:** `cargo test -p hyprshell-core tray -- --include-ignored` starts
  a `dbus-daemon` of its own (`sysbus::testing::Bus`). For a shell on the
  bench: `HYPRSHELL_TEST_BUS=<address> cargo test -p hyprshell-core
  a_stand_in_for_the_bench -- --ignored` keeps the stand-in on that bus for a
  minute; `HYPRSHELL_TEST_WATCH=1` gives it a host of its own, for
  `hyprshellctl tray` without a shell. `a_host_for_the_bench` is a host that
  acts for real on the item named in `HYPRSHELL_TEST_ITEM`. A GTK program on
  a private bus wants `NO_AT_BRIDGE=1`, or it starts the accessibility bus.

## Snip reads, searches and records sound: facts verified (2026-12-28)

Seen on H1 with a kitty of known German text, clicked with `wlpointer`. Not run
on David's own monitors; no public service was asked.

- **One layer, seven kinds.** `snip::Kind` says what a picked box is for:
  `Picture`, `Editor`, `Text`, `Translation`, `Search`, `Video`, `Sound`. A
  command opens the layer as its kind, turns an open one into it, or closes its
  own. Only the words of the tag differ. Tab goes to a picture, then to a video.
- **`snip/read.rs`** reads the text (`copy_text`), translates it (`translate`)
  or uploads the picture (`search`). The picture is a file with mode 600 in
  `$XDG_RUNTIME_DIR` for as long as that takes; nothing of it stays, and what
  was read never goes into the log.
- **`trans` gets the text with a space in front.** Without it a text that
  starts with `-` is an option, and one that starts with `file://` or
  `https://` is opened.
- **`[snip] search_host` is empty,** so nothing is ever uploaded until a host is
  named. It wants Quickshell's form: the field `files[]`, and `files[0].url` in
  the answer. Tried against a loopback server.
- **While a video runs,** `snip` and `record` in all their forms end it, except
  the three that make neither a picture nor a video, and `snip edit`: they say
  `not now`.
- **Sound:** a 1 kHz tone on a null sink was in the file (`aac`, 3.69 s beside
  3.70 s of video, -24 dB); a plain `record` has no audio stream, and has one
  with `[snip] sound = true`. The null sink never became the default.
- **A picture from `snip edit`** had 0 pixels different from the same window cut
  out of a `grim`.
- **tesseract** read plain text of 14 to 28 px without an error, so it is not
  enlarged first, as Quickshell does. Text of a game was not tried.
- **The bench's `WAYLAND-1` gives no frame** while its window is on a hidden
  workspace: `grim` waits for ever, and snip with it. A stand-in `grim` in
  `HYPRSHELL_FAKES` answers for that output. The same would happen with a real
  monitor that gives no frames.
- **A dry run** runs `tesseract` for real too. A command named by its path is
  looked up in `HYPRSHELL_FAKES` by its file name, no longer run.

## What outlives a restart, and the session: facts verified (2026-12-28)

The bench, on H1, on a private D-Bus, under the dry run. No session command
has ever run for real, and nothing but a test's own `sleep` was ever sent a signal.

- **The list of notifications** is in
  `$XDG_STATE_HOME/hyprshell/notifications.json` (`~/.local/state` without the
  variable), `notify/history.rs`: 100 at most, app, time, title, text, urgent.
  No actions, no pictures, nothing with the `transient` hint. The folder is
  0700. Seen: six notes in a burst were one write, five seconds after the first;
  no second write; after `kill -9` the control menu had five of them, without
  the transient one. The last five seconds before a crash are lost.
- **A dry run keeps no list unless `XDG_STATE_HOME` is set,** so that a bench
  never mixes with David's.
- **It is read after the first surface opened:** iced loads the fonts with the
  compositor, and a card's text is measured with them. Until then nothing is
  written.
- **Restored notes have ids from 2^31,** which the server never gives out: a
  program that still holds an id from before cannot replace somebody else's.
- **In the core, without a widget:** `view::note_groups`, `Notes::fold`,
  `Notes::dismiss_app`, `Note::copy` (gives `Order::Copy`), and pulling a note
  aside: `Notes::grab`, `pull`, `let_go`, with `pulled` in `ToastView` and
  `NoteView`. Further than 70px dismisses, less turns around in 110 ms.
- **`hyprshellctl session lock|sleep|hibernate|logout|restart|firmware|shutdown|kill`**
  acts at once and asks nothing. The quit menu goes the same way
  (`App::session`).
- **The programs of all windows get SIGTERM before the session ends,** and up to
  five seconds. Hyprland and the programs are in one `session-N.scope`, so
  systemd signals them together, and an exit of Hyprland takes the display
  from them. The processes above the shell are spared: started from a
  terminal, it would die before it could say `poweroff`.
- **If systemd or logind refuses then, the windows are gone and the machine is
  on.** Quickshell had the same.
- **Hibernate does nothing on this machine today:** logind says `na`, there is no
  swap. Firmware: `yes`.
- **What runs on the machine** (`session::running`: program names in `/proc`,
  `db.lck`, half files in `~/Downloads`) is looked for when the quit menu opens,
  which draws it itself since 2026-12-29.
- **A kitty on a private D-Bus starts a set of portals there;**
  `xdg-desktop-portal-kde` outlives that bus. End it by pid.

## The keybinds as data: facts verified (2026-12-28)

`hyprshell-core/src/keys.rs`, printed by `hyprshellctl keys [words]`, which asks
Hyprland itself and needs no running shell. No surface draws it yet. Run on the
bench with a fixture of 32 binds and with the 217 of David's own file.

- **`j/binds` does not hold the commands under the Lua config.** `dispatcher` is
  `HL.Dispatcher(exec_cmd)` or `function: 0x...`, `arg` a number: the place of the
  bind's function in Lua's registry. `debug.getregistry()[arg]` is a C closure
  whose upvalues are what the dispatcher was made with; a function of the config
  has a file and a line. Under a `.conf` both fields are plain words.
- **`repl <lua>`** on the request socket is `eval` that answers with the returned
  value; `eval` only says `ok`. In a `[[BATCH]]` with `j/binds` both see the same
  config. No `;` in the Lua: a batch is cut there. 300 kB came back whole.
- **Both commands empty Hyprland's list of config errors** (from the source:
  `CConfigManager::eval`), so `hyprctl configerrors` says nothing after one.
- **`key` is as it was written,** empty with a keycode or `catchall`. A bare
  `Super_L` has super's bit in `modmask` too. `submap_universal` is a string.
  Not in the reply: `transparent`, `ignore_mods`, `click`, `drag`, devices, and
  all but the last of several plain keys.
- **`mouse_down` is the wheel turned down.** Quickshell's sheet had it reversed.
- **`focus` with `+1` may be a workspace or a monitor:** nothing tells which, so
  the text says `focus +1`.
- **`hyprctl reload` on the bench drops H1's size and place and the `no_anim`
  rule:** set them again before the lock goes.

## Media without its popup: facts verified (2026-12-28)

Every player, not only the one the bar shows. The popup is the music readout,
see its section. Tested against a stand-in player on a private session bus, in a test
and on the bench; no player on David's own bus was ever told anything, and no
real player was on the private one.

- **Files:** `hyprshell-core/src/media/`. `mod.rs` is the reader and the model
  (`Playing { players, current() }`), `order.rs` what a hand asks (`Do`),
  `cover.rs` the picture, `view.rs` the data of the popup and how to wire it.
- **The position is a model:** the last known place, the moment it was read,
  the rate. The reader asks again when status, track or rate change, and takes
  it from `Seeked`; counted in the test, a seek costs no question. It asks with
  `GetAll`, because a player may change what it can do without a signal.
- **A rate of 0 counts as 1:** Firefox reports 0 while paused (the fixture).
- **`Seeked` needs a match rule of its own** (its argument is a number), and a
  zbus iterator takes one rule. So the reader sends two `AddMatch` itself and
  reads every message of its connection. The queue is 1024 then: the answers to
  its own calls land in it too, and a full one holds up the next answer.
- **Players that speak for another one are left out** as in Quickshell:
  playerctld, a browser beside Plasma's extension, an mpd bridge.
  `Playing::listed` also takes two players of one track as one. Quickshell's
  rule for that hides players of other tracks (it subtracts without `abs`), so
  here two lengths that differ by more than 2 s are two tracks, and the current
  player always stands for its group.
- **Clicks on the bar's cell:** middle plays or pauses, right is next; the cell
  is in the input region. In stills before and after, the cell differs only
  under the pointer. **The back and forward buttons reach iced as a left
  click** (`iced_exwlshell` 0.21.4 `event.rs`, `from_u32_to_icedmouse`), so
  Quickshell's back button for the previous track cannot be had without a
  change there. Left does nothing: it is the popup's.
- **`hyprshellctl media play-pause|next|previous`** act on the player the bar
  shows. While the shell is hidden no reader runs: the order reads the players
  once, and the one that was last current wins among equals. Seen: with two
  paused players the right one was told, and the thread count stayed at 43.
- **A dry run tells a player only on a bus outside `/run/`,** never on the
  user's own (`control::dry::session_allowed`).
- **With the readout closed** there is no wake for a position. The cover of the
  bar's player is fetched when the track changes, for the lock. With the view on (measured before the readout was drawn): one
  view per second with the position counting, a cover from a loopback server
  fetched once and in the view 7 ms later, and nothing more once the shell was
  hidden. `PlayerView::part` moves in whole seconds: with fractions every
  message made another view, at 24 a second with the paint.
- **Covers on the web** are fetched with `curl`, http and https only, 8 s and
  10 MB at most, into `$XDG_RUNTIME_DIR/hyprshell-covers`, which goes at
  logout; the 20 newest are kept. A cover is known by its bytes, never by the ending
  of its file: Spotify's address has none, and iced's `Handle::from_path` then
  shows nothing. `music::picture` reads it, for the readout and for the lock.
- **Testing:** `cargo test -p hyprshell-core media -- --include-ignored --skip
  bench --skip session_bus`. For a shell on the bench:
  `HYPRSHELL_TEST_BUS=<address> cargo test -p hyprshell-core
  players_for_the_bench -- --ignored --nocapture`, two players for a minute
  that print what they are told; `HYPRSHELL_TEST_COVER` is their cover.

## The lock screen: facts verified (2026-12-28)

The locking core, with the plainest drawing; the look and the motion in full
come after. Seen in the nested Hyprland 0.57.2 on H1 (1920 x 1080), on a
hotplugged output at scale 1.25, in stills and in a 60 fps recording, typed
at with `wtype`, clicked with `wlpointer`. **Only ever with the stand-in
build. PAM was never asked, not once: the real check is David's to try**
(`docs/review.md`, "The lock: try it yourself").

- **`hyprshell lock` is the lock: the same executable, another process**
  (`hyprshell/src/lock/`, the state in `hyprshell-core/src/lock/`). It shares
  the palette, fonts, plates, paint and marks without moving any of them into
  a library, and shares no state with a running shell: either can die without
  the other. Its process name is `hyprshell-lock` (`/proc/self/comm`), so
  `pkill -x hyprshell` does not end it. `hyprshellctl lock` replaces itself
  with it (`exec`), without the socket: it works while the shell does not run.
- **A second start does nothing:** a `flock` on `.hyprshell-lock.lock` in the
  instance folder; the second one logs `one is running already` and exits 0.
- **`iced::exit()` unlocks a locked session.** exwlshellev 0.21.4 answers
  `Request::Exit` with `unlock_and_destroy` when its lock is held. So the lock
  calls it in one place (`App::after`), behind `Lock::gone`, which needs
  `Verdict::Right` for a check that was asked. Every refusal is
  `std::process::exit(1)`; a panic aborts (the hook is set before anything of
  Wayland). `Drop for ExWlEventLoop` destroys the lock manager, not the lock.
- **A dead lock leaves the session locked.** SIGTERM and `kill -9`:
  `hyprctl locked` stayed `true`, Hyprland drew its own screen ("the lockscreen
  app died"), and keys typed at it did nothing. Back in, two ways, both seen:
  `hyprctl eval 'hl.clear_crashed_lockscreen()'` (what that screen says; from a
  TTY with `--instance 0`), or `hyprctl eval 'hl.config({ misc = {
  allow_session_lock_restore = true } })'`, `hyprshell lock`, the password.
  Without that option a new lock is refused (`finished`): the process says
  `the compositor refused` and exits 1.
- **`hyprctl locked`** answers `true` from the lock request on, before the
  client hears `locked`.
- **`locked` comes when every output has shown a lock frame, or after 5 s.**
  On the bench it always took 5.00 s: WAYLAND-1 is a window on a workspace
  nobody sees, gets no frame callback, and never presents (2 buffers attached
  in 5 s; H1 presented its first frame 176 ms after the request). **Not seen
  with every output presenting.** Letters typed before `locked` are kept,
  enter does nothing until then.
- **`grim` and `wf-recorder` capture a locked session:** the lock surfaces,
  not the windows. So the bench needs no preview. There is one anyway,
  `hyprshell lock-preview`, in the stand-in build only: the same view on
  `overlay` layer surfaces with an exclusive keyboard and nothing locked, for
  work on the look without locking the bench the other agents share. It
  differs in that: no `locked` to wait for, other layers and windows stay
  reachable by the pointer where the surface has no control, and the exit
  plays on the same surfaces.
- **One lock surface per output, the same state on all** (the field on one only since the new design). exwlshellev makes
  them, also for an output that comes later: `hyprctl output create headless`
  while locked gave a surface and a picture within 1.5 s (with the countdown
  that ran on H1), removing it left the session locked and the process alive.
- **PAM** (`lock/pam.rs`, `nonstick` 0.1: no bindgen, MIT): one transaction
  per enter, on the blocking pool, `pam_authenticate` only. Service
  `[lock] pam`, `hyprlock` by default; the lock refuses to start when
  `/etc/pam.d/<service>` is missing (PAM would use `other`, which lets nobody
  in). The user is the process's uid in `/etc/passwd`, never `$USER`.
  The password goes once, to the first hidden prompt; a module that asks for
  anything else gets `PAM_CONV_ERR`, and the caption is `could not check the
  password`. What modules say (pam_faillock, a fingerprint reader) goes to the
  log at debug. So a fingerprint module in the stack is waited for by PAM
  itself after enter, and nothing on screen says so.
- **Tries left come from faillock's own record.** PAM answers `PAM_AUTH_ERR`
  for a wrong password and for a locked account alike. `/run/faillock/<user>`
  is the user's to read; `lock/faillock.rs` counts it as pam_faillock does,
  with `deny`, `fail_interval` and `unlock_time` from
  `/etc/security/faillock.conf` (all remarks here: 3, 900 s, 600 s). No
  record: `wrong password`, without a number. Options given in the PAM file
  itself are not read. While the countdown runs that file is watched, and once it blocks
  the account no more (`faillock --reset`) the field takes keys again; PAM still decides
  about each password. On the bench: `HYPRSHELL_LOCK_RECORD` names a written record for
  the stand-in build; the countdown ended within a millisecond of clearing it, and a
  fourth failure in it changed nothing.
- **The password** lives in `lock::auth::Password` (512 bytes, never grows,
  zeroed on drop and after each check); a key's letter crosses the app as a
  `Secret` and is zeroed. `lock::Message` prints as `lock::Message`. The view
  has shape names, picked at random. The clipboard is off
  (`iced_exwlshell::disable_clipboard()`): no clipboard thread, ctrl+c and
  ctrl+x left `wl-paste` empty. A normal build takes `WAYLAND_DEBUG` out of
  its environment before it connects: libwayland would print every key code
  (not run: a normal build never locked anything here).
- **The stand-in** is the feature `lock-stand-in-that-protects-nothing` of
  `hyprshell`. Such a build has no PAM in it (`ldd` shows no libpam), takes
  `slate`, and whatever it is asked to do it refuses to start unless
  `HYPRSHELL_LOCK_BENCH` equals `HYPRLAND_INSTANCE_SIGNATURE`; it says on
  stderr and in the log that it protects nothing. Build it into its own
  folder: `--target-dir target/lock-bench`.
- **A normal build does not lock in a dry run:** `HYPRSHELL_DRY_RUN` set,
  `hyprshell lock` says so and exits 1 before PAM or Wayland. A bench can
  never reach real PAM.
- **The still:** `grim -o <output> -t ppm -` for each output just before the
  lock, at most 50 ms (400 until the new design), in memory, freed when the
  ground is flat. A grim whose output draws no frame never answers: it is
  killed at the 50 ms. On the bench that is WAYLAND-1, so every start there
  costs the whole 50 ms.
- **The exit:** on `Right`, an `overlay` layer surface per output (no input,
  no keyboard, namespace `hyprshell`) with the same picture; 20 ms after it
  opened, or 150 ms at the latest, `unlock_and_destroy`; the exit plays on the
  overlays; then the process ends. Right to unlock: 74 ms; gone 500 ms later.
  The exit is the design's now, see the next section.
- **Redraw only on change, and never from a redraw.** `Message::Redraw` must
  not look at the time again: the paint is a moment further each time, and
  the lock drew 60 frames a second for ever.
- **Whether something moves is decided with the picture,** in `App::after`,
  not in `subscription()`: a moment later the motion is over, the timer is
  dropped, and the frame that would have ended the process never comes (seen
  in `still` mode, where no paint timer hides it).
- **Cost at rest and what was not there yet:** see the next section.

## The lock screen's look and motion: facts verified (2026-12-29)

David's finished design (`docs/design/lock/HOWTO.md`), on the bench's H1 beside
`docs/design/lock/screens/` and `lock-unlock.mp4`, in stills, at 60 fps and six
times slower, typed at with `wtype`, clicked with `wlpointer`, the player a
stand-in on a private session bus. **Only ever with the stand-in build; PAM was
never asked.** Pictures and recordings of the sitting were kept in the
session's scratchpad (`final-lock/`), not in the repo.

- **Files:** `hyprshell-core/src/lock/place.rs` says where every part stands
  on an output of any size, `readings.rs` what the row of readings says and its
  heartbeats; `hyprshell/src/lock/look.rs` draws, `lock/mod.rs` has the readers.
- **At 1920 x 1080 against `screens/lock-day.png` and `lock-night.png`:** the
  clock, the three plates, the cover, the seek line, the caret, the icons: 0px.
  Lettering in Slate Grid: within 1px (it sits 1px lower in iced; the title,
  the date and `unlock` are raised by one). The title of a track is 2px
  narrower than in the browser: Gemunu Libre's own spacing.
- **The arrival's time counts from the first frame, not from the process.**
  The first frame is built with every pipeline and the upload of the still,
  130 ms and more: until `dots::DRAWN` says a frame with the dots was built,
  every message sets the arrival back to its start (`Lock::begin`, which keeps
  what was typed, and does nothing once the lock leaves). With that the real
  lock is within two frames of `lock-unlock.mp4` through the whole arrival,
  and within one through the exit.
- **Three readings here** (history: `temp` is the fourth since the new design):
  cpu, gpu, mem; no battery, so no fourth cell, and
  the three share the width as the prototype's own formula does (48 columns of
  6px each at 1920). A machine without a graphics card that reports a load has
  two. Heavy and critical cells have the bar's fill. The sampler is the system
  panel's, without processes, disks or network, once per second.
- **No player with a title: no player plate,** and the password plate hangs
  directly above the day and night plate (`lock.js`, `if (M)`). The player is
  the one the bar would show.
- **The lock never fetches a cover.** It shows a file cover, or one the shell
  fetched, also one that comes while the lock is up (`awaited` watches the
  folder), else a piece of the paint whose phase is the track's position: it
  moves while it plays.
- **A cover picture** has the plate's own colour as a ring around it, which
  cuts the design's ellipse out of it (iced's image has round corners only).
  The ring is the first-layer-sized part of its `stack!`: with the picture
  first, the ring was laid out 6px too small and two corners stayed square.
  Seen with a png file, and a jpeg since the new design.
- **Orders to a player:** play or pause, next, previous, seek. Never `Raise`.
  A seek is one order at a time; the knob stays under the hand for 1 s. Seen in
  the stand-in's log for a click on each and a drag (21 `SetPosition`).
- **Shapes** are three copies (cyan, red, the accent), cut to a band in a
  clipped container, in a layer of their own that the plate does not move.
  Seen six times slower: they land in bands, shiver while the check runs,
  break up and leave; the caption comes with the break.
- **Captions** are the design's chips on `swirl-3`, uppercase, 10px above the
  password plate. Seen: `wrong password, 2 tries left`, `too many tries. again
  in 0:07` with `wait` in the field. **`caps lock is on` was not seen then** (it is now, see the new design's section): a caps
  lock key from `wtype` does not show in `j/devices`.
- **Other sizes** (headless outputs for one sitting): 2560 x 1440 and
  3440 x 1440 have the plates at their design size and a clock pitch of 37; at
  1536 x 864 (1920 x 1080 at scale 1.25) the password and player plates are 44
  narrower, so that 20px stay free at the right edge, and twelve shapes fit in
  place of thirteen.
- **Hyprland 0.57 sends no event when the monitors go off** (dpms): socket2
  said nothing, only `dpmsStatus` in `j/monitors` changes. The lock asks that
  with its minute; when every monitor in use is off it stops the paint, the
  heartbeats, the sampler and the player's seconds, and a key, a pointer
  that moves or the next minute wakes it. Seen: 0 frames in 3 s with the
  monitors off, 0 after they came back until the pointer moved. So for up to a
  minute after the monitors go off the timers still run, and for up to a
  minute after they come back by themselves the picture stands.
- **In `screen` mode the paint has half the frames,** as in the shell.
- **Cost at rest,** release build, one output drawing (the bench's other one
  gets no frame), no key for 10 s, a player playing:

  | swirl | frames | CPU | wakeups, process | wakeups, main thread |
  |---|---|---|---|---|
  | `panel` | 41 /s | 42 ms/s | 593 /s | 167 /s |
  | `screen` | 29 /s | 32 ms/s | 480 /s | 119 /s |
  | `still` | 17 /s | 20 ms/s | 346 /s | 70 /s |
  | `still`, no player | 16 /s | 17 ms/s | 326 /s | 63 /s |

  The 15 frames of `still` are the heartbeats (one column every 66 ms), each a
  frame of the whole surface; one more per second is the readings. RSS 350 MB.
  `[motion] decor_ms = 0` stops the heartbeats too: then only the minute and
  the readings draw.
- **Without motion** (`controls_ms = 0`, `decor_ms = 0`): flat at once, shapes
  whole, paint and heartbeats still. Seen at rest; the first frame was not
  caught.
- **Under `HYPRSHELL_DRY_RUN` the lock still runs for real:** `grim` for the
  stills, `j/monitors` and `j/devices`, the readings, the MPRIS reader, the
  write of `[colors] mode` to the config file, and (stand-in build only) the
  session lock of the bench. A player is told only on a bus outside `/run/`.
- **wf-recorder's colors are darker than `grim`'s** (`color_range=tv`): compare
  colors in stills only.

## The assistant's functions: facts verified (2026-12-28)

Typed at on H1 with a stand-in `claude` and a loopback Ollama that calls tools.
No real Ollama answered. The real `claude` 2.1.358 was asked four times: see
"Claude's tools".

- **Files:** `hyprshell-core/src/ask/`: `mod.rs` the conversation, the typed
  commands and `work` (does a `Job` on its own thread), `ollama.rs`,
  `claude.rs`, `tools.rs`, `chats.rs`, `start.rs` (a program and its `Stop`).
  The widgets did not change: a command is a question, its answer a line.
- **Claude** (`[ask] backend = "claude"`; Ollama is the default) runs once per
  question in `/tmp/hyprshell-claude` (mode 700, refused when somebody else
  owns it), without the user's settings, MCP servers, hooks or CLAUDE.md. The
  question goes through its input, so `ps` does not show it.
- **What the program adds by itself,** read in its own transcript: the account's
  email address, the folder, platform, shell, kernel version and date. No
  documented switch turns that off. It keeps every conversation under
  `~/.claude/projects/-tmp-hyprshell-claude`; `/clear` does not delete it.
- **Thread and memory agree:** `Session` lists the exchanges Claude has seen.
  The same list as the thread's: `--resume`. Any other (a failure, Ollama in
  between, `/load`, two questions at once): a new conversation that is told the
  earlier turns. The same when it no longer has the old one.
- **Never told to Claude:** the questions the shell answers, typed commands,
  and what a tool gave Ollama. Ollama's own words about it are earlier turns.
- **`/clear` ends the process,** with its whole group: 1 before, 0 after 0.3 s.
  `kill -9` on the shell ends it too (`setpriv --pdeathsig KILL`). Closing the
  panel does not. An Ollama is hung up on at its next piece, not before.
- **An Ollama has tools only on loopback, and there only for a model that runs on
  this machine:** the config and the output of commands would cross the network
  without a word otherwise. For it, reading the config is answered at
  once, four times per question at most. A change is tried against the config's
  rules before it is shown. A command with invisible characters is refused.
- **Nothing is done without a yes** unless `[ask] approve` is `auto`, in a dry run
  not even then.
- **`config::write_key`** changes one key and nothing else in the file.
- **`chat.json`** beside `notifications.json` is written with every question and
  every end; proposals are not in it. `/save` writes to `chats/`.
- **iced's `markdown`** (0.14, measured outside the repo): `Content::push_str`
  takes 1 us a piece, 6 at worst, at 8 kB; letter by letter, five by five and
  in one go gave the same picture, half a code block is a code block. Layout
  costs about what plain text does. Colored code needs the `highlighter`
  feature. The widget is not in the shell.

## The keys, the bar's behaviour and the battery: facts verified (2026-12-28)

On the bench's H1, with stand-ins for `pactl`, `ddcutil` and `hyprctl
hyprsunset` that keep a state, written `uevent` files and a private D-Bus. No
real volume, monitor, gamma or battery was ever told anything.

- **`osd.rs`** has the steps of `hyprshellctl volume|mic|light` and of the
  wheel. The first press reads, off the loop; the ones that come meanwhile are
  counted when the answer is there; for one second after a press the last
  value asked for counts. While the control menu or the mixer listens to
  `pactl` nothing is read. Seen: five `volume up` in a burst, one read, two
  writes, the last one right. Eight `light down` at 33 ms: two writes to a
  `ddcutil` that takes 250 ms, the rest in gamma.
- **A monitor is not read before a step,** it takes 250 ms: the shell counts
  from what it knew. Its own buttons are noticed when the control menu opens.
  A built-in panel is read.
- **The writer's two threads stay two seconds after a press**
  (`State::writes`), or a held key would start a `ddcutil` beside the last.
- **The popup, the corners and the battery's warnings have their design now:** see
  "The levels, the corners and the battery".
- **`edges.rs`** has the bar that hides and the corners; `edge.rs` in the shell
  is the surface that only feels the pointer: a `mouse_area` around nothing,
  with a `Hit`. **A hidden bar is unmapped.** The strip that brings it back
  (`Role::Edge`, 2 high, `top`) is mapped before it and lies under it. Away:
  0 wakeups of the main thread and 0 frames in 5 s with `still`, against 465
  and 160 with the bar there.
- **A bar that hides keeps no exclusive zone, also while it is there:**
  otherwise every window would move at each touch of the edge. The side panels
  and the readout stop at it by a margin instead (`lift` in `places`).
- **`ExclusiveZoneChange` works** on a mapped surface: `reserved` went from 32
  to 0 and back as the file was saved.
- **The bar hides by default** since 2026-12-29, as David's Quickshell bar does: a
  strip of 2 pixels, nothing pushed, Super after 240 ms. It stays 350 ms after the
  pointer left, where Quickshell's goes at once. `BarMotion::AWAY` is where it is from
  the first frame, also on a monitor that is plugged in: before that it rose and fell
  once at every start.
- **The bar takes the pointer over both its sides now,** for the wheel, so
  motion over it reaches the shell. In a still of the whole
  output before and after, without vitals and media, no pixel differs.
- **The battery** (`battery.rs`): UPower's signal says when, the kernel's
  `uevent` says what. No reader without a battery. For a bench:
  `$HYPRSHELL_FAKES/power_supply/BAT0/uevent`, then `dbus-send
  --bus=$DBUS_SYSTEM_BUS_ADDRESS --type=signal
  /org/freedesktop/UPower/devices/DisplayDevice
  org.freedesktop.DBus.Properties.PropertiesChanged
  string:org.freedesktop.UPower.Device`.

## Pictures as wallpaper, and colors for other programs: facts verified (2026-12-28)

Seen in the nested Hyprland on H1 and on a headless 1920 x 1200 output at scale
1.25, with generated images. Not run on David's own monitors, and none of his
pictures was opened.

- **The keys, the menu and how a picture arrives changed** on 2026-12-29: see "The
  wallpaper menu". `picker.rs`, `kind`, `picture` and going round are gone.
- **Files:** `pictures.rs` lists a folder, decodes and cuts; `wall.rs` says
  what is to be decoded (`Want`); `apply.rs` runs the command for the other programs.
- **The picture is exact:** a file of the output's size differed in 0 pixels
  from the screen at scale 1.25, and on H1 only where `grim` put the pointer.
- **Costs nothing once drawn:** 0 frames and one tick of CPU in 10 s with
  `still`. Its view holds no time, date or phase, so no minute redraws it.
  1920 x 1200 took 58 ms to decode and cut for three sizes, 6000 x 4000 768 ms,
  off the loop. Eight times the large one left the memory at 63 MB after 57.
- **`hyprshellctl` reads the file first** and says what is wrong with it; a path
  is made whole there. A picture of the config that cannot be read gives way to
  the slate wallpaper, with a card, and the config keeps it. `random` passes
  over files that cannot be read.
- **Read again under the same name** only when it is chosen again, or with
  `hyprshellctl reload`: nothing watches the file.
- **avif goes through `magick`,** which gets it on stdin; without it the file
  counts as unreadable. Text in an SVG is not drawn. The other kinds are
  decoders of the `image` crate; a photo is turned as its Exif says.
- **`[colors] apply`** (off) runs after the file was written, when the user's
  accent, the mode or the picture is another one than last time: `docs/colors.md`.
  One at a time. Seen with a stand-in; the line for Quickshell's script was run
  against a script that prints its arguments, never the real one.

## The polkit agent, without its card: facts verified (2026-12-28)

Everything of an authentication agent but the card that asks for the
password: David designs that. Tested against stand-ins only: a made-up
authority on a private bus and a made-up helper, in unit tests and twice in
a shell on the bench. **Nothing was ever registered with the real polkit,
no real request was made and PAM was never asked.** The only things read on
this machine were polkit's installed files and logind's session id.

- **Files:** `hyprshell-core/src/polkit/`. `mod.rs` is the state (`Polkit`),
  the card's view (`PolkitView`), the hands and the orders; `helper.rs` is
  the conversation with PAM's helper; `agent.rs` is the system bus. The top
  comment of `mod.rs` says how a card is wired.
- **The shell is no agent yet.** `view::answers_polkit` returns `false`, so
  `ViewModel::polkit` is false and `subscriptions::polkit()` never runs. Seen
  on the bench with the committed build: no line about polkit in the log, no
  thread, and the stand-in authority heard nothing, also after `hyprshellctl
  reload`. An agent takes every request of the session, and one without a
  card answers none: the program that asked would wait for good. With a card
  that draws `ViewModel::auth`, that function returns `true` and nothing else
  changes.
- **polkit 128 is installed, and its helper is not setuid** (`-rwxr-xr-x`).
  systemd starts one helper per connection on
  `/run/polkit/agent-helper.socket` (`polkit-agent-helper.socket` is active);
  the agent writes the user's name, then the cookie, a line each. The helper
  takes the process at the other end of the socket for the agent
  (`SO_PEERPIDFD`), so the shell itself connects, no child. Where the socket
  is missing, the helper is started as a program with the name as its
  argument, as `libpolkit-agent` does; here that way would fail, and says so.
- **The helper tells polkit, the agent does not.** Only root may call
  `AuthenticationAgentResponse2`: the helper does it before it says
  `SUCCESS`. The agent then returns from `BeginAuthentication`, and polkit
  looks at what the helper told it. Read in polkit's source at tag 128
  (`polkitagenthelper-pam.c`, `polkitbackendinteractiveauthority.c`), which
  was fetched from GitHub for this; the task's text had the agent make that
  call.
- **The helper's lines:** `PAM_PROMPT_ECHO_OFF`, `PAM_PROMPT_ECHO_ON`,
  `PAM_ERROR_MSG`, `PAM_TEXT_INFO` with a text escaped as C does it (an `é`
  comes as `\303\251`), then `SUCCESS` or `FAILURE`. An unknown line, or the
  end before a verdict, is a failure. An answer is one line of at most 510
  bytes: PAM reads into 512.
- **A wrong password** ends the helper with `FAILURE`. The cookie stays good
  until `BeginAuthentication` returns, so the next try is a new helper with
  the same cookie, for as long as the user likes: counting tries is PAM's
  part (faillock). The card then says `authentication failed`, or what PAM
  itself said. A helper that ends before it got any answer is not tried
  again: the request fails, or a broken helper would be started in a circle.
- **`Cancelled` is the only error polkit reads as a dismissal;** any other
  means it failed. Esc and `CancelAuthentication` both end in it.
- **Only the user `polkitd` may send on the agent's interface:** the bus's
  own policy (`/usr/share/dbus-1/system.d/org.freedesktop.PolicyKit1.conf`).
  So the sender of a request is not looked at, as in `libpolkit-agent`. And
  a made-up request could only ask for a password that then goes to the real
  helper with a cookie polkit does not know.
- **The session is logind's `session/auto`:** the one of the process, or of
  the user's display when the shell was started by the user's systemd. Read
  here: `2`, the same as `XDG_SESSION_ID`. polkit refuses any other.
- **polkit hands an agent two details only:** the pids of the caller and of
  the subject. `program` in the view is the subject's name in
  `/proc/<pid>/comm`; for `pkexec` that is the program it was started from,
  and what would run is in the message. No command line comes.
- **Groups among the identities are left out,** and users without a line in
  `/etc/passwd`, as polkit's own agents do. The first one asked is the user
  of the session when it is among them.
- **The typed text is a `Secret`** (`little.rs`): printed as `Secret`, in no
  view (`PolkitView::typed` is its length), written to the helper and nowhere
  else. A `Secret` now overwrites its bytes when it is dropped, the wifi
  password too. That holds for the copies the core keeps; iced's text field
  makes a new string for every key, and those are freed as they are. The
  cookie is a `Secret` as well.
- **One thread reads polkit's calls** and blocks; a second hands them to the
  loop; a helper that talks has a third. Seen on the bench with a request
  waiting: 0 wakeups of all three in 5 s. After the request was taken back
  the helper's thread and its process were gone.
- **Seen on the bench** (the switch turned on in a build that was not
  committed): `polkit: this shell is the agent of session 2`; a request from
  the stand-in started the stand-in helper for `ovsiankina`; taking it back
  answered `Cancelled`; killing the shell with a request waiting left no
  helper behind. With the stand-in still holding an agent, a second shell
  said `no polkit agent: ... already exists ...; hyprshellctl reload tries
  again`, and after `reload` it was the agent. **No answer was ever typed
  into a shell:** nothing can type one without a card. Password, wrong
  password, a helper that dies and two requests in a line ran in unit tests.
- **A killed shell leaves no agent:** polkit forgets one whose connection
  ends (`...system_bus_name_owner_changed` in its source). A shell that drops
  the agent in good order unregisters and dismisses what waits. When polkit
  itself starts anew, the agent registers again.
- **To try a card on the bench:** `cargo run -p hyprshell-core --example
  polkit_bench` is polkit's stand-in (`begin COOKIE`, `cancel COOKIE`), and
  `hyprshell-core/examples/polkit-agent-helper-1` in `HYPRSHELL_FAKES` the
  helper's: the password is `right`. In a dry run the real helper is never
  reached, and the agent registers only on a bus named in
  `DBUS_SYSTEM_BUS_ADDRESS`.
- **Not built:** a fingerprint needs nothing here (PAM says `place your
  finger` as an info line, and the verdict follows), but none was tried.
  Identities other than users. A limit on tries.

## The on-screen keyboard, without its keys, and the last sweep: facts verified (2026-12-28)

Typed into a kitty on the bench through `examples/osk_bench.rs` and read what
arrived, with David's layout (`OSK_LAYOUT=us_qwerty-fr OSK_OPTIONS=caps:escape`).
Never on his session. The keys are drawn since: see "The on-screen keyboard as
designed". 
- **Files:** `hyprshell-core/src/osk/`. `mod.rs` is the state and `OskView`,
  `board.rs` the keys, `door.rs` the virtual keyboard. The command makes and ends
  the virtual keyboard and its thread, and so does `toggle`.
- **Labels come from the keymap,** compiled from what `j/devices` says of the
  main keyboard: `Key::labels` by shift, altgr and caps. `caps:escape` makes the
  caps key an `esc`, and the key beside the left shift is there only when it
  types what no other does. `input:kb_file` is not read.
- **A modifier goes down just before its key and up just after.** Held for the
  compositor meanwhile, Super would turn the next touch into `SUPER + mouse`.
  `super f12` ran a bind of Hyprland.
- **Hyprland 0.57.2 keeps the state of a virtual keyboard that dies:** the key
  that was down goes on repeating in the window until the next one, the next
  press of the same key is swallowed, and modifiers and caps stay. So the
  thread lets go of all of it when the `Door` is dropped. After `kill -9` with a
  finger on a key it would stay.
- **3.7 ms** from the start to a keyboard that types.
- **A dry run types only where an output is called `WAYLAND-*`,** and logs the
  keys anywhere else.
- **`wtype` cannot test a bind:** neither `Super_L` nor `SUPER + F12` ran with
  it. `osk_bench super hold:1600 f12` does.
- **`release = true` on `Super_L` with `transparent`** runs also when another
  bind ran in between. `hyprshellctl peek on|off` is that pair.
- **The bar takes clicks beside its cells** (ask, control), the wheel and the
  right button over the workspaces, and the right button on the weather.
- **A config that cannot be used is a card,** also at start, and it goes when
  the file is good again.
- **`ViewModel::answered` and `ClockCard`** wait for a design. The state of every
  function of Quickshell is the first table of `docs/quickshell-inventory.md`.

## The second wave put together: facts verified (2026-12-28)

- **`docs/to-design.md`** has the 17 things that are built and not drawn: build
  none of them before David has designed them.
- **The look is that of before the wave.** The builds of 4853f32 and of the merged
  master ran one after the other on H1 with `still`, and eleven pictures of each
  were compared pixel by pixel. In `still` the paint stands at the same phase in both,
  so only content differs; that is the way to check a change that must not be seen.
  `awake` is lit, and the color menu has its preset rows.
- **Cost, everything closed,** both builds in the same quarter of an hour: 9 and
  11 ms of CPU per second in `still`, 25 and 26 in `panel`, the same threads. The
  main thread woke 0 times in 30 s while hidden.
- **What waits is off:** no polkit call and no thread for it (the tray is on since);
  nothing in the log of a keyboard, a layout or the longer weather.
- **What a dry run does for real** is listed in `docs/review.md`, "The second wave".
- **A bench script that starts stand-ins with `&`** gives them an ignored SIGINT:
  the song's answer then comes ten seconds late.

## The cuts of the paint: facts verified (2026-12-29)

**A new window of paint gets its cut like this:** `shader(swirl.cut(Kind::Rake, End::Right))`,
with `use hyprshell_core::cut::{End, Kind}`, the kind from the table in
`docs/design/specs/swirl.md` and the end that is cut (`Right`, `Left`, `Up`, `Down`).
In a `Sheet` (the game menu): `page.swirls.push((rect, swirl.cut(kind, end)))`. Only
the wallpaper is drawn whole, as `shader(swirl)`. **The new colors** are
`Palette::well`, `on_well` and `on_well_2`; **the code style** is
`theme::text::CODE` and `lettering::code(words, color)`; **the new icons** are
constants in `hyprshell/src/icons.rs` (`icons::PAUSE`, `icons::LOCK`, ...), drawn
with `lettering::icon`. **The twenty password shapes** are in
`docs/design/assets/shapes`; the lock uses its own copy, `hyprshell/assets/shapes`,
embedded in `hyprshell/src/lock/look.rs`.

Seen in the nested Hyprland on H1 (1920 x 1080), day and night, beside the new
reference pictures, each end cropped and enlarged; on a second headless output
at scale 1.25; in a 60 fps recording. Not run on David's own monitors.

- **Files:** `hyprshell-core/src/cut.rs` has the shapes: `Cut::mask(width, height)`
  gives at most seven pieces and the dot of `gap`, for a strip that ends at the
  right, and says how the strip lies in the window. A piece lies between two
  sides, and a side is where it is at the top, at one bend, and at the bottom:
  that holds every shape of the seven. `sizes` is `g` and `s` of the spec.
  `Mask::covers` is for tests. `hyprshell/src/swirl.rs` puts the pieces into
  the uniforms (27 `vec4` now), `mask()` in `swirl.wgsl` draws them.
- **The `Swirl` struct did not change.** `Swirl::cut` gives a `Paint`, which is
  what is drawn (the primitive); a `Swirl` alone is a `Paint` without a cut. So
  the lock's `look.rs`, which builds a `Swirl` field by field, compiles
  untouched and gets its cuts with `.cut(..)` like every other window.
- **The mask is in the pixels of the widget's bounds,** multiplied in `window()`
  after the corners and the inset, so `panel` and `screen` mode share it and it
  stands still while a window opens by its `inset`. In the recording of the
  control menu, of 236 frames: what was plate in every frame is the cut, and no
  pixel that changed between two frames lies in it.
- **A strip that runs down** (`Up`, `Down`) has its top on the window's left side,
  as the prototype turns it: the clipped corner of `two` at the bottom of a
  column is the left one.
- **Every window that existed is cut by the table,** and each end lies on its
  reference to the pixel: the bar (`rake` right, `slash` left), ask (`rake`,
  `ends`), control (`slash`, `two`), color (`arrow`, `tally`), run (`slash` on both
  sides), the quit menu's column (`slash` down), the game menu's strip (`ends`) and
  its tools (crosshair `slash`, recorder `two`, mixer `arrow`, system `tally`), the
  cards (`[two, slash, ends, arrow, tally][id % 5]`, down). The first card is
  `slash`, as in the prototype and its picture: its counter is raised before it
  is read, and the server's first id is 1.
- **Not cut:** the wallpaper, by the spec. The frame of snip: the prototype does
  not cut it and the table does not list it. The lock has its two since.
- **`gap` has no window yet** (the keyboard gets it). It was seen in a gallery
  only, with all seven kinds at 10 and 13 high, 110 long, to all four ends:
  a build that was not committed, which also showed the code style and the 36
  icons. No reference picture was beside that one.
- **Short and thin:** the crosshair's header is 78 long and the recorder's 89:
  both lie on the reference. A strip under 14 high exists nowhere in the shell
  yet (the bar's popups get one); in the gallery it had gaps of 4 and pieces of 6.
- **The color menu's paint grows over the control menu's on a plate of its own**
  (`OVER_SLOT` in `side.rs`, plate slots 12 and 13): without it the first
  paint showed through the gaps of the second until the swap was over. Seen six
  times slower, both ways.
- **`swirl-4` is the plate's color:** a cream band inside the paint is paint, not
  a gap. It fooled me once in a crop.
- **At 1.25** the cut is the same shape in `panel` and in `screen` mode, with soft
  edges; seen on the control menu and the bar of a headless output.
- **A WGSL error is a panic at the first frame, not at the build:** `from` is a
  reserved word. `swirl::tests` now parses and validates every shader with
  naga (`iced::wgpu::naga`) and holds the uniforms to the size the shader reads.
- **`hyprshell/src/shaders/swirl.wgsl` still differs from the design's copy** in
  `fs_ink`, and now by the mask too: the design's shader has no cut.
- **`game.rs` imports the kind as `Cut`:** `snip::Kind` is there already.
- **`well`, `on-well` and `on-well-2` are the same by day and by night,** and the
  user's colors do not move them: a test holds each. `Palette::faded` fades
  them. The inks of highlighted code are not tokens: the prototype makes them
  from `accent-fill`, `swirl-2`, `swirl-3` and `on-well-2`, each corrected against
  `well` to 5:1, which is `Rgba::readable(&[p.well], 5.0)` here. Not built: ask's.
- **`code` is 15 on 22 in the system's monospace:** iced's `Font::MONOSPACE`,
  which cosmic-text reads as `Noto Sans Mono`, and that is what
  `fc-match monospace` says here. Where that font is missing cosmic-text falls
  back by itself; not tried.
- **The icons** are the 36 files of `docs/design/assets/icons` the shell did not
  have, copied to `hyprshell/assets/icons`. All take one ink through the svg
  color filter; `pacman` is filled, the others are strokes.
- **Cost: a cut costs no frame.** `hyprshell::gpu` lines of the build before and
  the build with cuts, bar and wallpaper on both outputs, then the control menu
  open on H1:

  | swirl | closed, 6 s, before | with cuts | control open, 10 s, before | with cuts |
  |---|---|---|---|---|
  | `panel` | 766 | 766 | 1748 | 1750 |
  | `screen` | 480 | 480 | 1032 | 1038 |
  | `still` | 190 | 188 | 316 | 308 |

  CPU with the control menu open in `panel`, 20 s, twice each: 43 and 42 ms per
  second before, 42 and 42 with cuts. The whole card stayed at 2 to 3% and 18.5 W
  in all four runs.

## The new slider: facts verified (2026-12-29)

**To put one into a surface** (all of it is `hyprshell/src/grain.rs`, the math
is `hyprshell-core/src/grain.rs`):

- **A row** (name, dots, value at the right end, 32 high, lifts under the pointer
  and when `held`): `options::slider(p, slot, (name, width of the name, room for
  the dots), &line, held, on_slide, on_step)`, a `Face`. `line` is a
  `controls::Line`; `Line::At { at, steps, text, muted }` draws the dots.
- **The dots alone as a control** (the color menu's lightness):
  `options::dots(p, slot, width, at, muted, on_slide, on_step)`.
- **A bare grain** (the level over the bar, the lock screen, the timer):
  `grain::bare(Grain::new(p, slot, Grid::new(width, rows, pitch, tail), value,
  muted))`. The level is `Grid::new(324.0, 4, 6.0, 16.0)`; `Grid::row(width)` is
  an options row's: four rows, 5px, a tail of 14. `grain::slider(grain, height,
  on_slide, on_step)` is the same with a hand.
- **On a `Sheet`** (the game menu and whatever else `sheet.rs` draws):
  `page.grain(x, y, Grain::new(..))`, the corner of the dots.
- `slot` is unique among the grains of one surface (plates count their own).
  `on_slide` gets where the hand is along the dots, 0 to 1, not yet on a step;
  `on_step` gets notches of the wheel, up is more. Steps and arrow keys are the
  owner's (`State::slide`, `step_slider`), as before.
- A grain takes whole columns: 194 of room is 190 of dots (`grain.size()`).
- **Something else that draws one** keeps a `hyprshell_core::grain::Seen`, calls
  `grain::step(&mut seen, value, now)` on `RedrawRequested`, asks for a redraw
  at the instant it answers, and draws `grain.seen(seen.value())` as a
  primitive. `Slider` in `grain.rs` and `Surface` in `sheet.rs` do that.

Seen on the bench's H1 (1920 x 1080) beside `control-day.png`,
`control-night.png`, `game-day.png`, `game-night.png`, `color-day.png` and
`levels-day.png`, and on a second headless output at scale 1.25; dragged,
scrolled and typed at with `wlpointer` and `wtype`, against stand-ins for sound,
light and gamma. Not run on David's own monitors.

- **Every slider is the new one:** the control menu's three, the warmth in the
  night light's little menu, the lightness in the color menu, the size of the
  crosshair and the apps of the mixer. The dashed line and its knob are gone
  from the code. The lock's one slider (the player's position) is
  `options::dots` like the lightness; seen with the lock's new design. While music plays its value moves once a
  second, which is one or two frames of the dots each time.
- **The same pixels as the prototype.** At 60% and 70% the ragged edge is dot
  for dot the reference's (the key is computed in `f64`, as JavaScript does). Of
  the 3800 pixels of the 60% slider, 5 differ by more than 6% of the range.
  The middle of a loose dot has the reference's color to within one step of 255.
- **Necks and dots are painted over each other,** as the prototype's canvas does:
  the shader multiplies what each leaves open. With the larger of the two the
  bar's outer pixels were lighter than the reference's (0.7 covered against 0.9).
- **The spec's "0.4 in the middle" is the curve's control point:** the neck is
  0.7 of the dot's width in the middle. The prototype's path was followed.
- **One draw per slider:** one triangle, the grid in the fragment shader
  (`grain.wgsl`), the dots packed into a uniform with room for 1024 of them
  (256 columns of four). A wider one would lose its right end.
- **The value on screen lives in the widget,** not in the state or the
  view-model: a `Seen` in the widget's tree state, or per slot in a `Surface`.
  A slider that appears is at its value; only a change moves. It goes by the
  time that passed (0.6 to the power of the frames), so a late frame goes as
  far as the frames it stands for, and a turn starts from what is on screen
  (seen six times slower: from 90% towards 15% and back from halfway).
- **A widget asks for its own frames:** `shell.request_redraw_at` during
  `RedrawRequested` reaches `iced_exwlshell` 0.21.4 (`handle_ui_state`), with no
  message, timer or subscription of the shell.
- **`grain::set_pace`** gets `[motion] controls_ms` over 90 at start and with
  every config that is read; 0 is there at once, 540 is six times slower. It
  is one number for the process. The lock is another process and has to call
  it itself; without that it has the design's pace.
- **Frames,** counted from the `grain <slot> <value>` line of
  `RUST_LOG=hyprshell::gpu=trace`, with `still`: the open control menu at rest
  drew 0 in 5 s, the open color menu 0 in 3 s. A drag of 600 ms over the volume
  drew 39 frames (117 lines: the panel is one surface, so each frame draws its
  three sliders), 5 more in the second after it, then none.
- **Muted** (the bar in `ink-2`, the loose dots in `slit`): the volume row when
  the default output is muted (`Line::At { muted }`), and an app of the mixer
  (the third field of `Body::Mixer`'s apps). The prototype mutes only the
  level over the bar.
- **In the game menu the row is the spot,** so it lifts as a whole under the
  pointer and with the focus; `game::DOTS` and `game::DASH` say where in it the
  dots are, and a press beside them holds nothing. The wheel moves the value
  anywhere on the row; in the prototype only over the dots.
- **At 1.25** the dots and holes are even, no seam or double line. The game
  menu's were not seen there: at 1536 x 864 the system card covers them.
- **The bare grain was seen in a build that was not committed:** three of 324px
  at 6px (65% beside `levels-day.png`, 0, muted) and one of two rows at 4px.
- **Stand-ins for sound must also be first on the shell's `PATH`:**
  `AudioReader::connect` starts `pactl subscribe` by name, not through the
  runner. With `HYPRSHELL_FAKES` alone the real one runs (it only reads), and a
  stand-in's change is never noticed.
- **The rows keep their order** (light, volume, gamma). The reference has volume
  first now; the control menu's layout is another piece of work.

## The bar and the tray: facts verified (2026-12-29)

The bar as designed on 2026-12-29, and the tray in it. Seen on H1 beside
`desktop-day.png`, `desktop-night.png`, `bar-tray-day.png` and `-night`, on a private
session bus with the stand-in item and four `AyatanaAppIndicator3` programs, clicked
with `wlpointer`. Not run on David's own bus or monitors.

- **Files:** `hyprshell-core/src/tray/pop.rs` is what hangs over the cells (`Pop`, a
  `Hand`, `State::tray_hand`), `tray/ink.rs` an icon in one ink, `hyprshell/src/tray.rs`
  the sheets. The cells are `bar::tray`. A hand is `Message::TrayHand(output, hand)`.
- **Where the reference has them, to the pixel:** updates, tray, status, the list
  (1603, 724) and its rows. The app's name and the rest of a title are 3px narrower
  than in the browser.
- **The shell is a host while it is not hidden,** also with a bar that hides by
  itself: a program whose icon comes and goes may close for good. `toggle` gives
  both names back and takes them again.
- **`[bar] tray`** names programs by id, title or name, whatever the case. Chromium's
  `chrome_status_icon_1` counts for nobody, so such a program is known by its name.
  The pin writes the key through `write_look`, as the color menu does: `diff` showed
  that one line change, and the file as before after the second click.
- **One ink:** a picture of one lightness is its alpha, any other its lightness times
  its alpha. What then fills more than 75% of its box is a blob and becomes the first
  letter in Slate Grid; a slim one, such as `!`, never is.
- **One at a time:** `State::close_pops` takes the readout and the tray's sheet. A name
  takes no pointer and no key. The list and a menu have the keyboard
  (`Keys::Tray`): esc goes a level up, then closes.
- **A click elsewhere** closes them: `Role::Away` is a surface over the whole output
  without its bar, on every output, mapped before the sheet; a press on the bar that
  no cell took does the same.
- **They are on `overlay`,** over the control menu, which lies where they do.
- **A pinned sheet's surface is as high as the output** and the plate stands at its
  lower end: a surface that changes its size under a resting pointer tells nobody
  that the pointer is somewhere else now.
- **iced's `button` forgets its status with every message** (the tree is built anew,
  the status is a field of the widget), so under the pointer it asks for no frame.
  On a surface that nothing else redraws it never lifted. `Hit` asks for one when
  the pointer comes or goes: lay one over each `button`. In a list use `Face`.
- **A menu of a program** has the rows of the readout: 32 high, a rule for a
  separator, `>` for a submenu, the two dots of the to do list for a check, a check
  mark for the radio that is on. Seen: three levels, a click on a row, on a check and
  on a radio in the program's own output, attention, a program that quits with its
  menu open.
- **At 1.25,** and a menu of 48 rows on an output 864 high: it ends 24px below the
  top and its rows roll under the wheel, the head stays.
- **A bar that hides stays 350 ms** after the last thing that kept it
  (`edges::LINGERS`), and as long as the tray's list is open.
- **The surge** when the workspace changes was there since step 2; recorded with
  `panel`, the paint runs for half a second. In `still` there is none.
- **The battery** of `HYPRSHELL_FAKES` reaches the bar's cell now too.
- **Cost,** `still`, closed, 12 s, five tray programs: 17 ms of CPU per second against
  14 of the build before it, 88 wakeups of the main thread against 93, three more
  threads (`tray`, `tray-bus`, one of zbus) that woke 0 times. A hidden bar: 0
  wakeups of the main thread. The open list costs no frame at rest in `still`.
- **For the readouts to come:** `State::close_pops` and `Role::Away` are not only the
  tray's; `bar::tray_middle` is how a sheet finds its cell from the right end.

## The control menu as designed: facts verified (2026-12-29)

Seen on H1 at 1920 x 1080, day and night, beside `control-day.png`,
`control-power-day.png`, `control-game-mode-day.png`, `control-bluetooth-day.png`
and their nights, at 2560 x 1440 beside `control-day-2560.png`, and at scale
1.25. Every row of buttons and every option of a little menu lies on the
reference or 1px off it (lettering). Power profiles, GameMode, UPower's battery,
sound, light and gamma were stand-ins; game mode acted on the bench's own
Hyprland. Never run with a real power-profiles-daemon, a real `gamemoded` or a
real battery: this machine has none of the three.

- **Files:** `hyprshell-core/src/game_mode.rs` (game mode, and the saver on a low
  battery), `control/power.rs` (the profile, its reader, `Drain`), `little.rs`
  (`Hand`, `OptionView`), `controls.rs` (`Tile::ROWS`, `State::has_tile`);
  `hyprshell/src/link.rs` is the two dots that join in 250 ms, for every switch.
- **Game mode lies over the config, it writes nothing into it.** What is drawn
  asks `State::swirl_mode()` and `State::bar_hides()`, never `config.swirl.mode`
  or `config.bar.autohide`: **use those two in anything new.** What it took is
  in memory (`taken`), and a value the user changes meanwhile is let go: it stays.
- **`State::follow_game_mode()` after every change** of the switch, the config or
  the number of games; it answers with the orders to carry out. A part switched
  in its menu while game mode is on takes effect at once.
- **Effects off** are the six options of the spec in one `hl.config`, back on is a
  reload of Hyprland. Seen: with game mode on, a reload by somebody else left
  `animations.enabled` false, because `configreloaded` sets it again. A shell
  that is killed leaves the effects off, and the next one starts with game mode
  on: it takes six options that are all off for its own.
- **The profile from before is remembered when it is set,** and given back only if
  the profile is still ours. Seen: `profile power-saver` during game mode, then
  game mode off, left `power-saver`.
- **The saver** takes over at `[battery] saver_below` (20) while the battery runs
  down, and gives back at the plug or two points above. Seen: 19%, 21%, charging.
- **What a machine cannot do is not shown:** no daemon, no power button and no
  `performance profile` row; no battery, no `saver below 20%`. Night mode then
  has its row for itself.
- **How long a profile lasts** is what is left divided by what this machine drew
  in it before (`Drain`, in `power.json` beside `notifications.json`). The profile
  in use needs no memory. No number, no second line.
- **Anti-flash** is `[flash] on`, `strength` and `always`: see "The anti-flash shade".
- **Notifications by app** (`view::note_groups`): urgent ones first, then the
  newest. The fold is `Notes::fold`, by the app's name, and not kept over a
  restart. The cross of a folded card takes all of it, that of an open one its
  own note. 200 are kept (`[notifications] keep`), written one second after the
  last change, no longer five after the first.
- **The side panels have zone -1 and a margin of 32,** so they do not move when
  the bar hides, comes back or is switched. With zone 0 the margin and the bar's
  own zone would add up.
- **Beside the cross** are power, which opens the quit menu, and reload:
  `Command::Restart`. That tells Hyprland to read its config again and then executes the
  program anew in the same process (`restart.rs`: same pid, arguments and environment),
  found by the name it was started as, so an update is taken up. Seen on the bench with
  the file replaced; 177 open files before, 174 after. What would be lost blocks it and is
  named in a card: `State::restart_waits_for`. **Add to it whatever a new surface holds
  that is in no file.** `quiet`, what ask may `always` run and a hidden shell are not
  carried over.
- **The swirl button is gone** from the panel: `[swirl] mode` is in the file only.
- **`wallpaper` and `keyboard` send `Command::Wallpaper` and `Command::Keyboard`**
  (`Order::Do`): whoever builds those surfaces changes the commands, not the
  buttons. The second line of `wallpaper` is the kind in use.
- **Closed, the panel leaves nothing:** the threads `audio` and `power` and the
  `pactl` child are gone. `games` stays while `starts = "with a game"`; it blocks
  on the session bus. Rough, two sittings on a busy machine: 25 ms of CPU per
  second closed, 47 open, 16 open in game mode.
- **Testing:** a stand-in for
  `org.freedesktop.UPower.PowerProfiles` on a private bus named in
  `DBUS_SYSTEM_BUS_ADDRESS`, one for `com.feralinteractive.GameMode` on the
  private session bus, `$HYPRSHELL_FAKES/power_supply/BAT0/uevent` with
  `ENERGY_NOW`, `ENERGY_FULL` and `POWER_NOW`. A dry run turns no profile and
  listens to no GameMode on the user's own buses.

## The quit menu as designed, and the game menu's last difference: facts verified (2026-12-29)

Seen on the bench's H1 beside `quit-day.png` and `quit-night.png`, and at scale
1.25; typed at with `wtype`, clicked with `wlpointer`, recorded at 60 fps.
logind was a stand-in on a private bus, and once the real one, only read. **No
entry was ever carried out, not `lock` either:** each ended in a line of the log.

- **Files:** `session.rs` (what an entry runs, what runs on the machine),
  `logind.rs` (what it can do, what blocks a shutdown), `quit.rs` in both crates.
- **Entries come from logind's `Can...` calls,** asked with everything else before
  the surface opens (4 ms, 17 ms the first time). `na` and `no` are left out,
  `challenge` stays. No answer: all of them.
  Here `CanHibernate` is `na`: seven of the eight.
- **The card is 46 a row** and centred 20 above the middle: `quit::size` and
  `quit::top`. With seven rows it lies where the reference has it.
- **The caption names one program,** in this order: package manager, the shell's
  own video, logind's blockers, a download. Only `block` inhibitors on `shutdown`
  count; the `delay` ones every desktop has do not. While the menu is open logind's
  signal and an inotify on pacman's lock keep it right. The list of processes
  is read once per opening, so an update that only `yay` shows is noticed at the
  next opening.
- **`kill hyprland`** (`Action::Kill`, last, `hyprctl dispatch hl.dsp.exit()`) is there for
  when logging out hangs: no question, no program ended first, nothing written first,
  and never left out. `at once` is all that fits beside its name; a test measures that.
- **`sure?` is asked once,** by log out, restart, firmware and shut down. Another
  entry, a closed menu or the end of that program takes it back; a pointer that
  moves on the same entry does not.
- **The entries pass under a resting pointer as they drop,** and iced reports each
  as a move onto it: with six entries the menu opened on `log out`. Only the
  place on the surface counts now, 1px of rounding aside, as in run.
- **`lock` starts `/proc/self/exe lock`.** `sleep` and `hibernate` start it too and
  wait up to 6 s until Hyprland says it is locked (`session::lock_first`); if
  it does not, the machine stays awake and a card says so, but on an empty
  battery it sleeps all the same.
- **`HYPRSHELL_FAKES/db.lck`** stands for pacman's lock in a dry run.
- **Closed, nothing of it is left:** the thread `logind` and its bus are gone,
  the thread list 13 s later was the one from before.
- **Interrupted twice within 240 ms** it turned around each time from what was on
  screen: frame by frame in the recording.
- **The game menu:** the design's update changed only the block behind the
  crosshair (`well`), beyond sliders and cuts. All four cards were looked at
  day and night. Their places differ from the reference where the content does
  (24 threads, five disks, no app playing).

## The lock screen's new design: facts verified (2026-12-29)

The cuts, the slider of dots, `[lock] info`, `media` and `shapes`, one field for
all monitors, and what an early unlock looks like. Seen on H1 beside the new
`reference/screens/lock-day.png`, `lock-night.png` and `lock-wrong-day.png`: every
part within 1px, but the text of a title (2px narrower, as before). On
the bench only, with the stand-in build only; **PAM was never asked, and the
real session never locked.**

- **`has_field(main, outputs, here)`** in the core says which output has the password
  plate, the day and night button and the emblem: the one that had the focus
  when the lock started, or the first one while that is not connected. The
  others show clock, readings, dot field and player. Keys count on every
  output. Seen on H1 and a second headless output.
- **`[lock] info`** are the cells in their order. `bat` on a machine without a
  battery is `temp`, as in the bar, never twice; its line is the busiest
  process. All processes are read once a second only while `temp` is shown
  (`Sampler::vitals(busy)`). `[lock] media = false` starts no reader. A list in
  `[lock] shapes` may have one name: no shape comes again within the last few,
  as many as the list allows.
- **The player is the bar's.** The shell writes its bus name to
  `.hyprshell.player` beside Hyprland's sockets when it changes, and the lock
  prefers that one among equals (`MediaReader::preferring`): a new process cannot
  know which of two playing players changed last. Seen with two, in both orders.
- **The ground has a motion of its own on the way out** (`Parts::ground`). Before
  that it hung on the column: unlocked while the column was still falling, it
  jumped, and the dots stayed until they popped away. Now the dots are cut by the
  shader as the edges close in (`Dots::away`), and leave with the column.
- **Unlocking during the arrival, seen** ten times slower, recorded: while the
  dots grew and nothing else was there, in a real lock while dots, column and
  plates were on their way, and while the column fell with the ground flat; and
  once at the design's speed. Everything turns from where it is. On the bench a real lock can only
  be opened after 5 s, so it takes `decor_ms = 9500` to see it there.
- **The times of the cascade** are those of `motion.json` now (`TOP_MS`,
  `CONTENT_MS`), and the title `locked` fades in.
- **A cover is known by its bytes,** read off the loop. iced's `Handle::from_path`
  goes by the file's ending, and a cover the shell fetched has none: those
  never showed. A jpeg was seen.
- **No still within 50 ms: plain ground,** flat from the start. `grim -t ppm` takes
  6 to 16 ms here, 15 to 25 at 3440 x 1440. Not seen on a screen: on the bench
  only WAYLAND-1 has no still.
- **`caps lock is on` was seen:** `wtype -M capslock -k Caps_Lock -s 1800 -m capslock`
  shows as `capsLock` in `j/devices`; the key alone does not.
- **`grain::set_pace`** is called in `lock::run`. Dragging the position gave 21
  `SetPosition`.
- **Proved again on a real lock of the bench:** a wrong password leaves it locked;
  `kill -9` with letters typed leaves it locked, and the right word typed at
  Hyprland's dark screen opens nothing. In 10731 lines of log at `trace` neither
  word appears, and no line names a key.
- **Locked for real through hypridle:** on 2026-12-29 David ran `loginctl lock-session` in their
  own session, the lock came up and their password opened it. A suspend was not tried.
- **Lock before sleep is not the lock's:** hypridle holds the suspend
  (`inhibit_sleep = 3`), and the quit menu locks before it sends the machine to
  sleep. The lock listens to nothing of logind.
- **Cost at rest,** one output, release build, 10 s: `panel` 41 frames/s and 50 ms of
  CPU per second, `still` 18 and 29. That is 8 and 9 ms more than the lock before;
  reading the processes for `temp` is new, whether it is all of it was not
  measured. `info` without `bat` and `temp` reads none.

## The agenda's clocks: facts verified (2026-12-29)

The bottom plate as designed, and the timer in the bar. Seen on H1 beside
`control-timer`, `control-stopwatch` and `bar-timer`, day and night; the open
plate at start on a 2560 x 1440 output beside `control-day-2560.png`; the pages
and the popup at scale 1.25. Clicked with `wlpointer`, typed at with `wtype`.
Not run on David's own monitors.

- **Files:** `hyprshell-core/src/clocks.rs` joins the two clocks
  (`pomodoro.rs`, `stopwatch.rs`) into one `ClockView`; `hyprshell/src/clocks.rs`
  draws it once, for the page and for the popup over the bar. A press anywhere is
  a `clocks::Hand`, and `State::clock(which, Do)` is what the commands, the middle
  button and the card's button call.
- **A round that is over waits,** at 0 and in `swirl-3`. `State::clock_over` says
  so once, with an urgent card whose button starts what is next. The card goes
  when the round is moved on from anywhere. A round that ended while the shell was
  off does the same at start, with the time it ended (seen ten minutes later).
- **`State::beat` is the only moment the clocks wake the shell for:** the end of
  the round, or before it the next second, only while a number is in sight. The
  stopwatch counts tenths only while its own face is. Release build, `still`,
  heartbeats running, 10 s per row; a frame is a `hyprshell::gpu` line, two for
  each frame of a bar:

  | state | CPU | main thread | lines in 10 s |
  |---|---|---|---|
  | nothing runs | 14 ms/s | 91 /s | 316 |
  | a pomodoro, the bar's cell | 15 ms/s | 91 /s | 338 |
  | the stopwatch's face over the bar | 25 ms/s | 148 /s | 336 |
  | hidden, a pomodoro runs | 1 ms/s | 0 /s | 0 |

- **The two run beside each other.** The bar shows the one used last, the other
  one when that stands at its start, and no cell when both do.
- **The popup** (`Role::Clock`, `overlay`) has buttons, so the pointer may cross to it:
  it stays 180 ms after the pointer left the cell or the popup. A click pins it.
  `State::close_pops` is one function for the readout, the tray and this: whatever
  hangs over the bar goes through it.
- **`[timer] rhythm`** replaces `[pomodoro]`; a config that still has that section
  is rejected. A new rhythm changes a round that stands, never one that runs.
- **An svg of several colors has dark edges in iced,** one of a single color with
  `svg::Style { color }` has not. The ring and the rounds are three pictures each:
  ahead, done, the hole of the round dot.
- **`agenda.toml` of before keeps its tasks:** the names of the old tabs are
  aliases, the old countdown is ignored.
- **At 1536 x 864** the open plate comes within 4px of the buttons and the list of
  notifications has no room. Folded, which is how it starts there, it has.
- **`start break`** is 9px longer than its column and touches the plate's slits;
  the design has no picture of that state.

## The ask panel as designed: facts verified (2026-12-29)

On the bench's H1 beside the six `ask*` pictures, day and night, and on a headless
output at scale 1.25; clicked, typed at, recorded six times slower. **No real Ollama
and no real claude was asked:** a loopback server and a script stood in. In the dry
run nothing that was approved ran. This replaces what the two older sections about
ask say of its look and of `/save`.

- **Files:** `hyprshell/src/ask.rs` the parts of the panel, `answer.rs` an answer,
  `ask_lists.rs` the lists over it. In `hyprshell-core/src/ask/`: `md.rs` markdown to
  `Block`s, `menu.rs` every `Hand` and the lists (`MenuView`), `tools.rs` proposals and
  verdicts, `chats.rs` a file for each chat. `State::ask_hand` is the one way in.
- **Position:** controls and lettering lie on the reference to the pixel, except the
  crosses (half a pixel). `ask::raised` lifts Slate Grid by 1px, not at `MENU_SM`; code
  on `well` is lifted by 1 too.
- **A streamed answer:** the finished blocks keep their widgets, only the last one is
  shaped anew. At 200 pieces a second, 18 to 35 sections in: 190 to 220 ms of CPU per
  second for the whole shell, 1 ms a piece. The whole answer (60 sections, 31 kB) at
  rest: 33 ms per second against 20 for a short one. So iced's `lazy` was not turned on.
- **`answer::Follow`** keeps a scrollable at its end while it grows, until somebody
  scrolls up, and again once they are back. It works in `layout`, so no message.
- **Enter reaches the shell also when a `text_input` took it.** `on_submit` in a field
  of this panel does the same thing twice: enter in `find a chat` opened the chat and
  sent what stood in the field below. The key path alone acts.
- **A quad under a plate:** the rule in the list of models is a `Plate`, as a filled
  container was not seen.
- **`run` on a block** (sh, bash, zsh, fish) only makes a proposal, unless `approve`
  is `auto`; the
  same block twice makes one. It is started as `bash -c` after a yes, and has no
  `always`. What the assistant asks for is a list of arguments, started without a shell.
- **`always`** is kept for the path of the program, until the shell ends, and is not
  offered for a program that starts others (`find`, `env`, `sudo`, shells).
- **Chats:** one `.jsonl` for each in `[ask] chats`. A dry run has no folder under the
  user's home. Opening one does not write it.
- **Tools:** with an Ollama that is not on this machine the button says `no tools`
  whatever is switched on. `screen` is a switch with nothing behind it, and so is `web`
  for an Ollama: `not yet`.
- **Escape** closes the list first, then the panel. A list of models or tools takes the
  arrows, enter and, for the models, 1 to 4; `find a chat` takes the keyboard.
- **Closed again:** 54 threads against 53 (iced's pool), no child, the CPU as before.

## Marking text in ask: facts verified (2026-12-29)

On H1 and at scale 1.25, day and night, dragged with `wlpointer`, read with `wl-paste`.

- **`passage.rs`:** `Passage` is a text that can be marked (paragraph, bubble, code,
  cell of a table), `Marker` lies around the thread and owns the mark, which goes over
  as many of them as the pointer does. A double click takes a word. Ctrl+c is a widget
  operation (`passage::marked`), so the text is only put together then.
- **No crate:** `iced_selection` 0.5 marks inside one widget only and takes the presses
  that the links and buttons need.
- **The field keeps the keyboard.** A key that is for the field, or a press elsewhere,
  ends the mark (`main::copies`, `App::unmark`).
- **Cost:** at 200 pieces a second 187 to 210 ms of CPU per second for the whole shell,
  against 185 to 187 of the build before; open at rest 24 against 22.

## Claude's tools: facts verified (2026-12-29)

The real program was asked three times from a dry run on the bench (sonnet): it
searched the web for a year, read a file of the bench after `/approve`, and refused to
write a program. The second and third went on with `--resume`. Everything else ran
against the real program with a stand-in for the service on loopback
(`ANTHROPIC_BASE_URL`), or a script. **No command that an assistant wanted ever ran.**

- **`door.rs`:** `claude` starts `hyprshellctl tools <socket>`, which carries lines
  to a socket of that one question; MCP is answered in the shell. It is not the socket
  of the commands: it lies in the 0700 folder, goes with the question, and the kernel
  names the process at the other end, which must descend from that `claude`. A call can
  only wish. Nothing on any socket can say yes, so no program can approve for the user.
  What a process of the user could do before, it can do now, and no more.
- **`--safe-mode` drops `--mcp-config` without a word.** `--restricted` with
  `--strict-mcp-config` and an empty `--setting-sources` keeps the user's files out as
  well: a CLAUDE.md in the folder was not in the request.
- **A tool may wait for hours:** `CLAUDE_CODE_MCP_TOOL_IDLE_TIMEOUT=0`, or the program
  gives up after 30 minutes. `alwaysLoad` spares it a search for the tools.
- **One question, one `claude`:** it stays pending while a permit stands. `stop`, a
  new chat or its end drop what it waits for, and the process and socket are gone.
- **`[ask] approve = "ask"`:** `Tool::asks` says what waits. For Claude also a file and
  the config, because they go to Anthropic; the web never. `"auto"`: nothing waits but
  what names `sudo`, `sudoedit`, `doas`, `su`, `pkexec` or `run0` anywhere, and
  `tools::LATER`, the keys that start a program or send something later.
- **Refused in both:** characters nobody can see, `ask.tools` and `ask.approve`.
- **`INSTRUCTION`** is told to both backends: this system and general questions, short,
  no coding from here. A file in `[ask] prompt` takes its place, that line included.

## The bar's music and weather readouts: facts verified (2026-12-29)

Seen in the nested Hyprland on H1 (1920 x 1080), day and night, beside
`bar-music-*.png` and `bar-weather-*.png`, against a stand-in player on a private
session bus and a stand-in for Open-Meteo on loopback. Not run on David's own
monitors, and Open-Meteo itself was never asked.

- **One readout is open at a time** (`State::readout`). `Cell` says above which
  cell, `Shows` what is in it. The next readout is another variant of both, a
  place in `bar::readout_left` and a size in `readout::place`.
- **The place is taken when it opens** (`Readout::x`): a longer title moves the
  cell, not the buttons under the pointer.
- **Music and weather wait 180 ms** for the pointer to cross. A hand on the line,
  the wheel included, holds the readout for a second.
- **A pinned one takes the keyboard** (exclusive), and `Role::Away` takes the
  clicks beside it. That surface is mapped after the readout and lies over it, so
  it leaves a hole there (`edge::away`).
- **Positions:** everything in both readouts is within 1px of the reference. The
  title is 3px narrower: Gemunu Libre's own spacing. `pause` is 22px, not
  `menu-sm`, and its line is 2 shorter because Slate Grid sits a pixel low.
- **A drag of 400 ms over the line gave 21 `SetPosition`.** The core sends one at a time.
- **The weather:** `/v1/forecast` once an hour through `curl`, the place rounded to
  two decimals. The answer is kept in the state folder and shown with its time
  for a day. A dry run asks only a server on loopback.
- **Not seen on a screen:** a pin, Esc and the click elsewhere, the readout going
  after 180 ms, several players, a title that is cut, a failed
  request, the answer read from the disk, scale 1.25, and the cost. The core's
  tests hold the rules of opening, pinning and leaving.

## The permission card: facts verified (2026-12-29)

The card of `docs/design/specs/permission.md`, and with it the shell is the
session's polkit agent. Seen on the bench's H1 beside `permission-day.png` and
`permission-night.png`, at scale 1.25 and six times slower, typed at with `wtype`,
clicked with `wlpointer`. **Only ever against stand-ins: a made-up authority on a
private bus, a made-up helper whose password is `right`. The real polkit, its
helper and PAM were never asked.** What "The polkit agent, without its card"
says about the switch, tries without a limit and `State::polkit.typed()` is
history: `answers_polkit` is gone, the subscription always runs.

- **The real polkit works too:** on 2026-12-29 David ran `pkexec true` in their own session
  and it went through with the card. The rest of this section was seen against stand-ins.
- **Files:** `hyprshell-core/src/polkit/card.rs` has the card's state, motion and
  `AuthView`; `hyprshell/src/permission.rs` draws it (`Role::Auth`, `overlay`, the
  whole output, exclusive keyboard). `hyprshell-core/src/shapes.rs` (`Row`) and
  `hyprshell/src/shapes.rs` (`field`, `broken`, `fit`) are the shapes of a
  password, for the card and the lock. `quads::flare` draws the hollow corners
  beside what hangs from an edge, for the card and run.
- **Against the reference:** name, `from`, wish, action, letter and the three plates
  lie on it to the pixel; the last row of shapes ends 1px beyond. The lock, in the
  preview of a build before and one after its shapes moved, looks the same.
- **What is typed** goes from the key event into a `Secret`, then into a
  `Password` that is overwritten when it goes. No text field of iced is used:
  those copy the string with every key. `Message::Key` holds a `Pressed`, which
  prints as `Pressed`. The view has a length. Five tests hold that, and each
  failed when the printing was broken on purpose. Nothing typed on the bench was
  in the shell's debug log.
- **Three tries for one request,** over all its identities, and fewer when
  faillock's record says so (`faillock::left`, read only). After the last one the
  card goes and polkit gets `Failed`. A cancel gets `Cancelled`.
- **The name is the parent of the process that asks, `from` is that process,** out
  of `/proc`. A name that cannot be read is left out, and so is pid 1.
- **Tab, or a click on the line with the action, takes the next identity.** The
  design has no control for it, so nothing more is drawn: the line lights up under
  the pointer when there is more than one.
- **Letters typed before the helper asks are kept,** and enter waits for the
  question. While it checks nothing is taken. An empty field sends nothing.
- **The keyboard is the card's alone.** It closes run, ask, quit, game and snip as
  they close each other; the control menu stays and only listens. None of them
  opens while the card is there. After it, letters went back to the window.
- **It shows over a hidden shell,** and moves to another monitor when its own goes,
  with what was typed.
- **A request that comes while the screen is locked** maps the card under the lock.
  The lock got its password, and after it opened the card had the keyboard.
- **A plate goes where the one above it goes.** With the prototype's numbers alone
  the plates hang in the air for the first 90 ms, and on the way out the
  password's plate stays at y 74 after the frame has left and then vanishes.
  Durations and delays are the design's.
- **The shapes that break up stay where they were** while their plate leaves:
  `specs/shapes.md` asks for a layer that no panel moves.
- **Rectangles side by side show seams at 1.25.** The bars of `flare` therefore all
  reach in to the side. Run had the same seams.
- **No helper is left:** after allow, cancel, a withdrawn request, three misses and
  `kill -9` on the shell with one waiting. The two threads of the agent stay for
  as long as the shell runs, and block.
- **At rest the card asks for no frame:** 160 lines of `hyprshell::gpu` in 5 s with
  it open, 164 without, all of them the bars' heartbeats (`still`).
- **For the bench:** `examples/polkit_bench.rs` also takes `as UID...`, `pid PID` and
  `action ID`. It keeps the first agent: say `free` before a second shell starts.
- **The on-screen keyboard** is raised over the card and its dim (`App::raise_osk`).

## The wallpaper menu: facts verified (2026-12-29)

Seen on the bench's H1 (1920 x 1080) beside `wallpaper-menu-*` and
`wallpaper-picture-*`, day and night, at 60 fps and six times slower, and on a headless
output at 1.25; typed at with `wtype`, clicked and scrolled with `wlpointer`. All
pictures were drawn for it. None of David's was opened.

- **A folder that is missing is made** with all above it when the menu opens
  (`pictures::make`), never below the home in a dry run. An empty one is named in
  the second line of slate and swirl, `no picture in ~/Pictures/Wallpapers`, and
  `cannot be made` or `cannot be read` stands there when that is what happened.
- **Files:** `wall.rs` in the core has what is on each output (`Scene`: a base and what
  is coming over it), the change by hour, day or login, and whose inks are used;
  `wall_menu.rs` the menu; `inks.rs` the four inks and the accent of a picture.
  In the shell `slats.rs` with `slats.wgsl` draws a picture, `wall_menu.rs` the menu,
  role `Walls` (`overlay`, exclusive keyboard).
- **Run's bar is `run::Bar`** now, and `run::join` the curve under it: both menus use
  them. `buttons::spaced` is a row of buttons as wide as their words.
- **`[wallpaper]`** has `show`, `folder`, `fit`, `change`, and `[wallpaper.on]` for what
  one output shows in place of `show`. `[colors] from_picture` is `its colors`.
- **Against the reference** every plate, button and word is within 1px.
- **An arrival took 46 frames at 60 per second** (0.77 s), then none: 0 frames of any
  surface in 5 s with `still`. With `decor_ms = 0` it is one frame.
- **The old picture is freed** with the first frame after nothing shows it: the log line
  `wallpaper pictures freed, 1 left` on `hyprshell::gpu`. The pixels leave the memory
  of the process at the upload, so a picture is in the graphics card only.
- **glibc kept 64 MB for each thread that had decoded a picture:** 310 MB grew to 763
  after eight 4K pictures. With `mallopt(M_MMAP_THRESHOLD, 1 MB)` in `main` the shell
  went from 310 to 317 MB with the first one and stood at 318 after eleven, five of them
  with a 3840 x 2160 output. One of 12000 x 8000 left 335. The process's share of the
  graphics card was 131 MB with slate, 140 with a picture, 276 with the 4K output, whose
  own surfaces are most of that.
- **Small pictures** (568 x 320) are made two at a time, nearest first, kept as png in
  `$XDG_CACHE_HOME/hyprshell/thumbnails` and in memory only near the selected one. With
  300 files the shell grew by 6 MB, and an arrow key held for 3 s flew through 60 files.
- **The folder is watched only while the menu is open:** 3 inotify descriptors, 4 while
  open. Open it costs 7 ms of CPU per second in `panel`, and with `still` it is
  drawn twice a second, the caret of its field.
- **A timer set to a time that is past never fires** (`timerfd`, zero disarms it), so an
  overdue change waits for a moment from now.
- **The change was tried with a mark of an earlier period** in
  `$XDG_STATE_HOME/hyprshell/wallpaper` before a start: hour, day and login each brought
  one new picture, a second start in the same login none. A real hour
  was watched too: the next picture was uploaded at 05:00:00.119, and none after it.
- **Its join is `run::join`,** the strip and `quads::flare`, which has no seams at 1.25.
- **Game mode in a dry run is real for the bench:** a click that missed turned it on, and
  a killed shell leaves it on. Undo it with a reload, then H1's mode and `no_anim`.
- **A bench config from before a merge** may have keys that are gone; the shell then
  starts with the defaults, folder included. Look for `parse error` in its log.

## The cards, the color menu and other programs' colors as designed: facts verified (2026-12-29)

Seen on the bench's H1 (1920 x 1080), day and night, beside `notifications-*`, `color-*`
and `color-programs-*`; clicked and dragged with `wlpointer`, typed at with `wtype`, once
six times slower. `gsettings` and `pkill` were stand-ins that write down what they were
told, and the programs' files lay in a folder of the bench. **No real GTK, Qt, kitty or
VS Code took these colors on a screen, and no file of David's was written.**

- **One card per program** (`notify/model.rs`). A note joins the card of the same program
  and urgency, which keeps its place and its paint (`Popup::nth`) and starts its life anew;
  the chip counts them. A click on the title or the cross acts on all of them, a button on
  the newest. Urgent notes never wait, so there can be more cards than `max`.
- **The surface of the cards is as high as the output,** or urgent ones past the third
  would be cut. The input region is still the cards only.
- **`Note::critical` is red** and only the shell sets it, for the last battery warning.
  Seen at 10% with a written `uevent`.
- **Buttons stand side by side** while there is room in the 302px. The rest are left out:
  of `reply`, `mark read`, `mute` two were shown.
- **Against the reference:** every control within 1px. Slate Grid sits 1px lower.
- **The brain of the color menu** stands beside `back`, not under it, where the output is
  too low for two more lines (`preset`, `save as preset`), as 1080 is. With `take the
  picture's` there is no room for it at 1080 and it is not drawn.
- **A mark is drawn under the little menu's dimming,** so before it in the `stack!`.
- **`other programs`** opens as a little menu (`Tile::Colors` in `controls.menu`). Esc,
  `done`, the cross and a click beside it close it. Closed before `done` had arrived, it
  turned around from where it was.
- **`programs.rs` writes the files.** `follow()` runs off the loop at the start, with
  every config that is read and after every save of the look. It writes a file only when
  its text changes: a temporary one beside it, then a rename, through a link.
- **What each gets,** all under `~/.config`:

  | program | file of the shell | what changes in yours |
  |---|---|---|
  | GTK | `gtk-3.0/hyprshell.css`, `gtk-4.0/hyprshell.css` | an `@import` as the last line of `gtk.css`, and `color-scheme` in `org.gnome.desktop.interface` |
  | Qt | `qt6ct/colors/hyprshell.conf` | `custom_palette` and `color_scheme_path` in `qt6ct.conf` |
  | kitty | `kitty/hyprshell.conf` | `include hyprshell.conf` as the last line of `kitty.conf`, then `SIGUSR1` |
  | VS Code | none | `workbench.colorCustomizations` and `editor.tokenColorCustomizations` in `settings.json` of `Code`, `Code - OSS`, `VSCodium` |

- **The `@import` is the last line** because the last definition of a color wins. GTK 3
  and GTK 4 were asked with their own CSS parsers: both take it there, against the CSS rule.
- **Off takes back only what the shell wrote.** On the bench all four files were the same
  as before, byte for byte. The first copy of each is in
  `$XDG_STATE_HOME/hyprshell/apps`, named `...~` after the program was turned off.
- **A program without its folder gets nothing.** David has no `qt6ct` folder and no
  folder of VS Code today, so `all 4` writes GTK and kitty there.
- **A dry run writes only below `$HYPRSHELL_APPS_HOME`,** refuses a path in the real home,
  also through a link, and without the variable writes nothing.
- **At rest** the color menu and the list draw no frame of their own (`still`, 3 s: 98
  lines on `hyprshell::gpu` before, 96 and 92 open), and the threads are 64 before and after.
- **A bench left in game mode** shows only urgent cards and says `swirl moves still`.
  Look at `hyprctl getoption animations:enabled` before blaming the shell.
- **A bench script that fails to load its environment talks to David's session.** It
  happened: four test notes went to his real bus. Check that
  `DBUS_SESSION_BUS_ADDRESS` is not under `/run/` before the first `notify-send`.

## The levels, the corners and the battery: facts verified (2026-12-29)

Seen in the nested Hyprland on H1 (1920 x 1080), day and night, beside
`levels-*.png`, `corner-*.png` and `battery-*.png`, against stand-ins for sound,
light, gamma, UPower, logind and the power profiles on a private system bus. Not run
on David's own monitors. **Nothing real was ever set, and no machine slept.**

**To say something on the bar:** `State::say(What, Value, output)`, or `say_here` for
the monitor with the focus. A new kind is a variant of `osd::What` with its word and
its icon in `hyprshell/src/levels.rs`. `Value` is a part from 0 to 1 with its muted
flag, on or off, or words.

- **Levels** (`osd.rs`, `levels.rs`, role `Level`, `overlay`, 700 wide, no
  keyboard): volume, light, mic, gamma, layout, caps lock, charging, power, game
  mode. One at a time, in the middle of the bar. A second one takes its place at once.
  Everything at 1920 x 1080 is within 1px of the reference. In a recording it rises in
  6 to 7 frames and sinks in 5. Slowed six times, one that sinks turns around from
  where it is.
- **Where the bar is not there** (`autohide`, a fullscreen window) it rises from the
  edge of the screen. It leaves the last 2 pixels free, or it would cover the strip
  that brings the bar back. While the whole shell is hidden nothing shows.
- **With the control menu open** volume, mic, light and gamma stay away, because their
  sliders show it. The other kinds still come.
- **A change made elsewhere shows,** so one `pactl subscribe` runs for as long as
  the shell is visible (`vm.hears`), and is gone when it hides. The kernel ends it
  when the shell is killed (`setpriv`). The streams of the
  apps are listed only while the mixer or the control menu is open
  (`subscriptions::audio(apps)`).
- **A step is `[bar] step`,** five points, for keys and wheel. A key or a drag unmutes.
- **Hyprland has no event for caps lock.** `hyprshellctl caps` asks `j/devices` and
  says it. It belongs on the release of the key (`docs/binds.md`).
- **Corners** (`edges.rs`, `corner.rs`, role `Corner(CornerAt)`, `overlay`): the surface
  is mapped once at 280 x 99. Its input region is 6 x 6 at rest and follows the paint.
  220 ms open the panel, a click opens it at once, 90 ms empty the corner from where
  it is. Only the outer corners of the whole desktop count: between two monitors
  the pointer passes through.
- **The bottom corners do the same** since 2026-12-29 (`bottom_left`, `bottom_right`),
  because a monitor below a wider one has no outer corner at its top. Their input
  region stays 6 x 6, so every cell of the bar takes its clicks, and one that is held
  counts as the edge for a bar that hides. Seen with DP-2 below DP-3, as David has them.
- **A corner does nothing** while its panel is there, for 400 ms after its surface has
  gone, and while the game menu, a picking snip, a permission or a real fullscreen
  window is there. The 400 ms are needed: Hyprland tells a surface under a resting
  pointer that the pointer came, so a panel closed with Esc opened again.
- **Battery** (`battery.rs`): a card at 20% that stays, one at 5% that counts down
  60 s, one at 2% with 20 s and no way to close it. All three are the one card with
  the shell's id: the next takes the place of the last. The charger takes it away and
  `charging` rises. A warning comes again once the battery was 2 points above it.
- **`Note::alarm`** makes a card one of these. `counts()` is the red one: it comes
  through quiet, game mode and the control menu, and `clear all` leaves it. Its
  surface is another one while the control menu is there (`Role::Toasts(bool)`),
  because the last one mapped lies on top.
- **The end of the countdown** locks, waits for the lock and hibernates, or sleeps
  where logind has no hibernate. In the log of the bench, after 10 s:
  `dry run, not started: ["/proc/self/exe", "lock"]`, then `["systemctl",
  "hibernate"]`. It reads the charger once more before that. It runs on while the shell
  is hidden.
- **The lock screen says it too** (`HIBERNATES IN 52 S`). It is another process, so
  the shell writes the moment to `.hyprshell.battery` in Hyprland's instance folder
  (`Handover`) and the lock watches that file. Only on a machine with a battery.
- **The saver profile** takes over below `saver_below` and gives the old one back at
  the plug. With the default of 20 it is already on when the first warning comes, so
  the card's button `power saver` shows only with a lower value.
- **Cost,** release build, `still`, both outputs, 12 s: 12.5 ms of CPU per second and
  94 wakeups of the main thread at rest, 14.2 and 97 after a level and a corner. That
  is the bar's heartbeats. No timer runs for a level that is gone. Hidden: 0.
- **On a bench:** the stand-ins for `pactl` and `ddcutil` must be on the shell's
  `PATH` too. Turning game mode off reloads Hyprland, which takes H1's mode and the
  `no_anim` rule away.

## The on-screen keyboard as designed: facts verified (2026-12-29)

Seen on the bench's H1 beside `keyboard-day.png` and `keyboard-night.png`, day and
night, in stills six times slower, at 60 fps, and on an output at scale 1.25.
Clicked with `wlpointer`, typed into a kitty that writes down its bytes. **No finger
ever touched it:** there is no touchscreen here. Not run on David's session.

- **Files:** `hyprshell-core/src/osk/`: `mod.rs` the state and the view, `board.rs`
  the five rows with their widths, `door.rs` the virtual keyboard, `touch.rs` the
  finger. `hyprshell/src/osk.rs` draws it on a `Sheet`.
- **The keys, the letters and the cuts lie on the reference's pixels.** Letters go
  1px up and words 1px down for that (`NUDGE`). It shows more third signs than the
  picture: those the real keymap has.
- **David changed the spec on 2026-12-29** (`specs/keyboard.md` still has the old
  words): the keyboard lies over the windows and moves none, can be dragged, sticks to
  the bar and to nothing else, and opens in the middle of the bar each time.
- **The surface** (`Role::Osk`, `overlay`) is the whole output, zone -1, no keyboard;
  only the keyboard's own shape takes the pointer. So a drag moves what is drawn and
  not the surface. In a recording at 60 fps it was one frame behind the pointer
  throughout, without a jump. A kitty under it kept its place and size and got the letters.
- **What is no key is the handle:** the paint, the frame and the gaps between the keys. A
  key without a sign is neither. A second finger on a key ends the drag.
- **Stuck or free is one number** (`Osk::stuck`, 110 ms to the bar, 70 off it, the times
  of `motion.json`): the corners below go flat and then turn the other way, and both
  directions start from what is on screen. It sticks nearer than 24px, and has to be
  pulled 40 to come off. 132px of it always stay on its monitor both ways.
- **While the bar is on its way up the keyboard's plate reaches down to it** and covers the
  bar's cells for about 100 ms.
- **`[bar] autohide`:** a keyboard on the bar keeps it, a free one does not, and one that
  is dropped at the bottom edge brings it.
- **While it is dragged the whole output is its input region.** Hyprland holds a pressed
  pointer to its surface only while some window has the focus. On an empty desktop the
  pointer left the keyboard, and the button that went up elsewhere was never heard.
  `sheet.rs` takes a pressed pointer that leaves for one that let go: that also ends
  a key that would have repeated for ever.
- **The order:** the keyboard goes over whatever comes after it and takes text or the
  whole screen (`App::raise_osk`: side panels, run, wallpaper menu, quit, game, the
  card), by `LayerChange` to `top` and back, without a new surface. What hangs over the
  bar goes over the keyboard, the clock too, which is on `overlay` for that. With a readout
  pinned the readout has the focus, so what the keys type does not reach the window.
- **A level shows only where the keyboard is not** (`Osk::over_level`).
- **Latches as in the spec:** once for the next key, twice until it is touched again,
  with no time limit. A dead key stays lit until the next key. `super` goes down with
  its key only: alone it sent nothing, with `fn` it ran a bind on `SUPER + F12`.
- **Repeat is the compositor's,** 380 ms and 29 a second. The shell sets that for its
  virtual keyboard alone (`hl.device`, before the keyboard is made): 37 letters in
  1.6 s, against 28 with Hyprland's defaults. A reload of Hyprland's config
  takes it away until the keyboard is opened again.
- **Another layout** (`activelayout`) brings other keys at once, with the latches off.
- **A finger:** one thread waits on the touchscreens' event files and on
  `zwp_input_method_v2`. A field that gets the focus within 600 ms of a finger opens
  the keyboard, one that gets it without never does. While a tablet is
  folded over, every field does. Seen with a named pipe in the place of the event file and a real change of
  focus between two kitties: opened after the finger, not after a click, not for a
  finger without a field. The user has to be in the group `input`.
- **No touchscreen, no listener.** They are looked for once, at start. With
  `[keyboard] touch = false`, or hidden, the thread is gone.
- **An input method takes the place of another one:** with fcitx or ibus running
  Hyprland refuses the second, and the keyboard opens by its command only.
- **Motion** is one number, up in 110 ms and down in 70, and turns around from where
  it is. The bar's cells do not move. At 60 fps it was up within 8 frames and down
  within 6.
- **Closed with a key down** nothing repeats in the window. The thread `osk` and the
  virtual keyboard are gone, and `toggle` ends both too.
- **Cost, both outputs, 10 s:** `still` 13 ms of CPU per second closed and 12 open, with
  as many frames; `panel` 27 closed and 31 open.
- **`quads::flare_up`** hangs the hollow corners from an edge above. The permission card
  had them upside down and uses it now.
- **For a bench:** `$HYPRSHELL_FAKES/input/devices` in the format of
  `/proc/bus/input/devices`, and a pipe `event9` beside it that gets raw input events.
- **Not built:** the keyboard on the lock screen.

## The anti-flash shade: facts verified (2026-12-29)

Seen in the nested Hyprland on H1 (1920 x 1080) and on a headless output at scale
1.25, in stills and in 60 fps recordings read frame by frame, with kitty windows of
one color. Not run on David's own monitors, and no real browser was used.

- **Files:** `hyprshell-core/src/flash/mod.rs` is the model (`Shades`), `flash/eye.rs`
  the look, `Role::Shade` the surface: black, `top`, all edges, zone -1, no input.
  `State::shaded` says whether it works. By day, hidden or off it is unmapped.
- **To keep it out of a capture** of an output set `State::capturing`, reconcile, and
  wait `LEFT` (50 ms), as `App::capture` does. A window captured by itself never has it.
- **A look** is a picture of one workspace's windows alone, with nothing behind them,
  through `hyprland_workspace_image_capture_source_v1`. No crate has that protocol: its
  XML lies beside `eye.rs`. The shade, the bar and the wallpaper are not in it, and it
  works for a workspace nobody sees.
- **Why not one window:** Hyprland refuses a picture of a window while its size moves, and
  one that has just opened moves. `grim -T` crashed 12 times out of 12 in the first
  180 ms of a window.
- **A look waits for the output's next frame:** 16 ms. It costs Hyprland 3.7 ms of CPU at
  1920 x 1080 and 8.1 ms at 3440 x 1440. One at a time.
- **When:** a window comes, moves, takes the focus, or its title changes in its letters; an
  unknown one is looked at every frame until half of it is there. Again 200 and 600 ms
  after it came. Then nothing: 0 looks in 10 s, also with a video at 60 fps in a
  window and with a fullscreen window.
- **A window that fades in** has its fade in the picture. Its light is divided by its
  alpha; Hyprland's shadow shows through, so white reads as 0.75 at half the way.
- **`closewindow` comes before the others have their new size** in `j/clients`; that is
  there one frame later. So each look asks for the windows again too.
- **The first frame:** in four recordings of a known white window the shade was there in
  the first frame that showed the window. For a class never seen it came in the fourth.
  Its brightest value before that was 148 of 255.
- **The order on `top`:** the surface mapped last lies above. When the shade opens, `App`
  sends the bar and its strip to `overlay` and back (`LayerChange` commits each
  time), and they lie above it again. Seen at start and when night mode came later.
  **Whatever else goes on `top` must join that list** (`Message::Opened`).
- **Clicks go through** to the window below: `wlpointer` changed the focus between two
  windows under a shade.
- **A picture from snip** of a white window was 255 where the screen showed 236. While the
  shell records, the window stands at 255.
- **Cost at rest:** none that could be measured. 13 ms of CPU per second with it, 14
  without, `still`, a white window; with a video 13 and 12 against 11 and 12. The graphics
  card was not measured. Graphics memory: 68 MB for 1920 x 1080 and 1600 x 900 together.
- **A window in a real fullscreen** has no shade, nobody looks, and it falls again when the
  window leaves it.
- **The kitty rule of this bench:** `grim` of a kitty with `--config NONE` and
  `background=#ffffff` is 255, so expect 185 to 188 at strength 0.6.

## The join of the second design: facts verified (2026-12-29)

Every surface on the bench's H1 in the join's release builds, day and night, beside all 72
pictures of `reference/screens`, each pair opened. Sound, light, NetworkManager, BlueZ,
UPower, polkit, the weather, Ollama, the player and four tray programs were stand-ins on
private buses. The lock was the stand-in build. Not run on David's own monitors.
`docs/review.md`, "This wave: start here", has what differs from the pictures.

- **`[bar] scroll = ["light", "volume"]`:** what the wheel moves over the left and the
  right half (`config::Wheel`). It was the last key of the design's `slate.toml` that
  the shell refused; `the_file_of_the_design_is_accepted` parses that file.
- **A dry run asks for no name on the user's own session bus:** `Server::start` answers
  `NotifyError::Dry` and the tray's host does not start, both by
  `control::session_allowed`, the check that orders to a player go through. Read in the
  code; nobody started a dry run on that bus to see it.
- **The tray's cells are sorted by `[bar] tray`,** then by registration: the programs
  start in another order every time.
- **Names,** asked of the private bus: shown, the notifications and the tray's watcher
  are the shell's; hidden by `toggle`, the notifications stay and the watcher and the
  host are gone; shown again, both are back; ended, none is left. The polkit agent's
  threads stay while hidden, as decided.
- **Over each other,** on one monitor: the level stands under run and run keeps the
  keys; the permission card closes quit and the game menu and has the keys; the keyboard
  lifts ask and control, and lies bright over the card's dim; no level shows while the
  keyboard is there. Under the lock nothing of the shell shows; a card asked for
  meanwhile is there after it.
- **An urgent note that comes while the game menu is open** is dimmed by it, and lies
  behind the system card where they meet, if the notes' surface was there first.
- **Closed, no thread is left** of control, run, game, ask, the wallpaper menu or the
  keyboard: the names in `/proc/<pid>/task` were the same before and after.
- **Cost,** release build, the bench's two outputs, nothing else running, 30 s per row
  (those with a star 15 to 20 s), no battery:

  | state | CPU | wakeups, process | wakeups, main thread | threads | RSS |
  |---|---|---|---|---|---|
  | everything closed, `still` | 13 ms/s | 385 /s | 87 /s | 69 | 407 MB |
  | everything closed, `panel` | 29 ms/s | 831 /s | 242 /s | 69 | 407 MB |
  | the same with a tray of four, `still` | 14 ms/s | 382 /s | 90 /s | 69 | 407 MB |
  | the same with a tray of four, `panel` | 30 ms/s | 832 /s | 235 /s | 69 | 407 MB |
  | a running timer, `still` * | 15 ms/s | 401 /s | 94 /s | 69 | 417 MB |
  | a running timer, `panel` * | 30 ms/s | 842 /s | 243 /s | 69 | 417 MB |
  | control open, `panel` | 43 ms/s | 909 /s | 242 /s | 72 | 413 MB |
  | run open, no window, `panel` | 35 ms/s | 925 /s | 253 /s | 70 | 414 MB |
  | run open, two live windows, `panel` | 114 ms/s | 2075 /s | 345 /s | 70 | 411 MB |
  | game with the system card, `panel` | 45 ms/s | 922 /s | 246 /s | 70 | 417 MB |
  | ask open, `still` * | 15 ms/s | 407 /s | 99 /s | 70 | 414 MB |
  | the wallpaper menu, `still` * | 16 ms/s | 409 /s | 100 /s | 71 | 439 MB |
  | the keyboard, `still` * | 14 ms/s | 389 /s | 88 /s | 71 | 418 MB |
  | hidden | 1 ms/s | 142 /s | 0.0 /s | 41 | 395 MB |
  | hidden, with a running timer * | 1 ms/s | 142 /s | 0.0 /s | 41 | 394 MB |

  31 of the 69 threads are the runtime's workers, 7 are zbus's.
- **A stand-in for the recorder** on the bench is a link to `/usr/bin/setpriv` in
  `HYPRSHELL_FAKES`: it then records the nested compositor for real.
- **`polkit_bench`'s `free`** takes the agent's place away: a `begin` after it says
  `no agent`.

## The second final review: what was fixed, what was left (2026-12-29)

26 findings; 1 to 11, 15 to 18, 22 and 23 are fixed, 25 and 26 were dead code and are
deleted. Each fix has a test that failed first, but for 10 and 15, which are in
`main.rs`: those were seen on the bench, and so were 2, 6, 11 and 22.

- **An Ollama on this machine is no proof that the model is:** a cloud model is in the
  same list, with `remote_host` or a name that ends in `cloud`. `ollama::Installed::away`
  decides, from a list read just before the question. Such a model gets no tool and
  nothing a tool gave another one, what it calls is ignored, and it is never the default.
- **A yes counts one second after what waits last came, went or moved** (`READ_FIRST`),
  clicked or typed. Bench: a click 250 ms after the question did nothing, a double
  click on `run` answered the first proposal and left `rm -rf` standing. An answer that
  streams below still scrolls the thread without starting the second anew.
- **`Ask::propose` makes every proposal,** the `run` of a block of code too. It refuses
  characters nobody can see and letters written from the right. A permit shows every
  word of what starts, `bash -c` included.
- **An answer nests 16 deep at most** (`md::DEEP`): 100 000 `>` overflowed the stack.
- **A look that is not in the file is not given to other programs,** nor anything while
  the config is rejected. Bench, with files of its own: kitty's stayed as they were when
  the config went away for two seconds, and after `/dark` on a broken config.
- **`config::edit` parses what it is about to write:** the shell cannot write a file it
  would reject.
- **Two things take the keyboard from a menu that came back.** The one that leaves has to
  let go before the other asks (`KeyboardInteractivityChange` to none goes first), and
  500 ms later, when it is unmapped, Hyprland gives the keyboard to the window although
  the menu still wants it (`App::regrab`). Bench: what was typed into run after quit and
  after game stood in run and not in the window; in 60 orders of the five menus, at gaps
  of 50, 150 and 300 ms, Esc closed the one that came back; and when nothing came back
  the window had the keys.
- **While the permission card asks nothing else holds the keyboard,** a pinned readout
  included, and what was typed for a request that was withdrawn does not go into the
  next one: keys are dropped until a pause of a second or one enter.
- **NVML is started once and never shut down:** each start left a file open. Bench: 175
  open files before and after 30 pairs of `toggle`. A machine whose library comes later
  needs a restart of the shell.
- **`Logind::ask` has 500 ms for all of it,** a bus that says nothing included. Without an
  answer the quit menu shows every entry and no warning of a blocker.
- **The weather and the battery look at the wall clock and at the charge,** not only at
  the timer and the plug: a machine that slept asks for the weather at once, and a
  charge that is back ends the countdown.

Left as they are, all minor: `docs/review.md`, "The second final review".

## A click beside a menu closes it: facts verified (2026-12-29)

Clicked with `wlpointer` on the bench, on both outputs.

- **`Role::Away` is there for ask, control and quit too** (`ViewModel::away`), on every
  output. A press on it, or on the bar where no cell is, is `tray::Hand::Close`, which is
  `State::click_away`. That press does not reach the window below, and neither does the
  wheel while one of them is open.
- **What was mapped before it is raised over it** when it opens: a panel that turned
  around while it left, the cards, the corners, the border of a recording.
- **Run, the wallpaper menu and the game menu** still close by their key only.

## Asking about a part of the screen: facts verified (2026-12-29)

`hyprshellctl snip ask`, seen on the bench's H1 with the real `claude` (sonnet, one
question about the wallpaper: 7 s). Google Lens itself was never opened, nothing was uploaded.

- **`Kind::Ask` and `Kind::Search`** turn into each other with tab. The picked box opens the
  ask panel and is a question of the conversation that is there (`Ask::look_at`).
- **The picture goes through `claude`'s input,** as one line of `--input-format stream-json`
  with a base64 jpeg, never as a file. It is shrunk to 2000 px on its longer side first. It is
  in memory with its exchange, for `again`, and not kept over a restart; what is typed next
  goes on with it, because `--resume` has it.
- **An Ollama gets no picture:** the answer says to choose claude.
- **After the answer the shell offers Google Lens** (`What::Lens`), a proposal like any other.
  It waits for a yes with `approve = "auto"` too, because anybody with the address can see
  what is uploaded. Without `[snip] search_host` nothing is offered.
- **On the bench snip needs a stand-in `grim`** for `WAYLAND-1` while its window is hidden.

## The shell's keys in the game menu: facts verified (2026-12-29)

Seen on the bench's H1: opened by its tab, pinned, with the menu closed.

- **The card `keys`** (`Tool::Keys`) shows the lines of `[game] binds` (a Lua file) that end
  in `-- [hyprshell]`, in the file's order (`keys::tagged`): the keys and the bind's
  description, or the words behind the tag. A line that begins with `--` does not count.
- **The file is read each time the menu opens,** so a pinned card is as old as that.
- **Off until its tab is pressed:** at 1920 it lies over the system card. It does not scroll:
  more than about 38 lines end below a screen of 1080.
- **Five tabs fill the strip** at 1920: a sixth needs a wider one.
- **Tests that send SIGINT fail in a shell job started with `&`,** which ignores it.

## What did not work, and the workarounds (POC build, 2026-09-25)

- `iced_layershell` no longer exists at a current version; the crate is
  `iced_exwlshell` 0.20. Same authors, same code, renamed 2026-08-29.
- `iced::time::every` is absent without the `tokio`/`smol` feature and is not
  wall-clock aligned. Workaround: `tokio` feature plus own `ticks` subscription
  that sleeps until the next second/minute boundary.
- The redraw scope is decided per message *before* `update` runs, so the diff
  result cannot feed it directly. Workaround: `reconcile()` emits a `Redraw(id)`
  message per changed surface and only that message maps to `Scope::Window`.
- A shell action (`LayoutChange`, `close`) for a window id the runtime already
  dropped was retried forever in 0.20. Since 0.21.4 it waits only while that
  window is still being opened; otherwise it is dropped with a warning
  (`window.rs`, `handle_exwlshell_action`).
- The published `iced_layershell`/`iced_exwlshell` crates ship no examples; the
  repo tag was cloned to read them. No `custom_shader` example exists for
  iced 0.14 either; the `Primitive`/`Pipeline` split was taken from the traits.
- quickshell (the current shell) keeps its wallpaper on the `bottom` layer, so
  on a hotplugged output it maps after hyprshell and hid the clock.
- strace is blocked (`ptrace_scope = 1`), so wakeups were attributed with
  `/proc/<pid>/task/*/status` deltas, `wchan` sampling and `WAYLAND_DEBUG=1`.
- A physical monitor unplug was not performed (nobody at the machine); the
  headless output add/remove takes the same compositor path.
- Accepted: when a monitor becomes covered by a fullscreen window its minute
  hand snaps back to the whole minute (up to 6 degrees) because that surface
  stops receiving seconds; nobody can see it at that moment.

## Style rules for this repo

- Idle means zero work. Never poll. Never request frames without an animation.
- One surface per output per role. Never one surface per widget.
- Config values are the single source of truth; Hyprland options are defaults only.
- Prefer a crate that exists and is maintained over writing it. Prefer deleting
  a feature over designing it twice.
- Keep this file current: when a decision is made or a fact verified, edit it here.

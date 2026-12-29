# From the prototype to hyprshell

"The repo" below is David's hyprshell, which this project starts from. Checked against it at `cc5a749`: iced 0.14.0, iced_exwlshell 0.20.1, wgpu 27.

## What was tested, and what was not

| | |
| --- | --- |
| `starter/*.rs` | compile in this repo with the pinned versions. `theme.rs` and `motion.rs` pass their unit tests |
| `swirl.wgsl`, `plate.wgsl` | ran on a WebGPU device. 99.2% of the swirl's pixels are within 24 of 255 of the browser version; the rest are edges of thin bands |
| the starter widgets on screen | **not run.** There was no Wayland session or GPU where this was made |
| D-Bus services, capture, recording | **not run.** The specs name the interfaces, nothing was called |

## Where the starter went

`setup.sh` has done this already, except loading the fonts.

| File | Goes to | Then |
| --- | --- | --- |
| `starter/theme.rs`, `starter/motion.rs` | `hyprshell-core/src/` | `pub mod theme; pub mod motion;` in `lib.rs` |
| `starter/swirl.rs`, `starter/plate.rs` | `hyprshell/src/` | `mod swirl; mod plate;` in `main.rs` |
| `assets/shaders/*.wgsl` | `hyprshell/src/shaders/` | |
| `assets/fonts/*.ttf` | `hyprshell/assets/fonts/` | load with `include_bytes!` in iced's settings, then `Font::with_name("Slate Grid")` |

## What iced 0.14 does not have, and what to do

| The design needs | iced | Do this |
| --- | --- | --- |
| elliptical corners | one radius per corner, circular | `Plate` in a `stack` under the content |
| slits through a plate | nothing | `Plate::slits` |
| a swirl window that opens like a shutter | clipping is rectangular | `Swirl::inset` |
| several swirls on one surface | one `Pipeline` per primitive type | a `slot` per window, as in `swirl.rs`. Copying `clock.rs` would give them all the last one's uniforms |
| a whole panel sliding | no transform on a subtree | move it in layout: `pin` or `float` with an offset from a `Tween`. The surface keeps its full size |
| fading a whole subtree | only images and SVG have opacity | fade only decoration, through the alpha of its colors. Controls slide, they do not fade |
| letter spacing | none | leave it out. It was 0.2 to 0.6px, only on Gemunu Libre |
| selected lettering with an outline | no text stroke | draw the word in `accent-fill` twelve times on a circle of 4px and once at (-3, 3), then once in `on-accent` on top. Cache it: only one word is selected at a time |
| concave corners where run meets its previews | nothing | a third small shader, or two `Plate`s in `ground` over the corners |
| the lockscreen | `iced_exwlshell` draws layers, not lock surfaces | `iced_sessionlock` 0.15.0, for iced 0.14, in a binary of its own. Not tried yet. `specs/lock.md` |
| the unlock, which shows the desktop through the lock | a lock surface is opaque to the compositor | unlock first, play the exit on an `overlay` surface of the running shell |

## How the motion maps

- Keep one `Tween` per moving part in the surface's state. `hs-x` and `hs-y` are offsets, `hs-u` a small drop, `clipPath` in `motion.json` is `inset`.
- Paint the next frame from a timer at the output's refresh rate while any tween is `running`, and stop when none is. The repo's `Redraw(id)` scope already keeps this to one surface.
- `carry` in the prototype is `Tween::retarget`. Parts the new state does not mention keep their value when leaving and return in 110 ms when arriving.
- `delay_ms` as a pair is a cascade: first and last control. Use `cascade(i, n)`.

## Upgrading iced_exwlshell

0.21.4 is out (2026-11-07). The repo compiles with it, the starter included, after four edits in `main.rs`. This was type-checked, not run.

- `use iced_exwlshell::settings::{ExWlSettings, LayerShellSettings, StartMode};`
- `.settings(Settings { … })` becomes `.wl_settings(ExWlSettings { … })`
- `Margin` joins the `reexport` import
- `layer_margin` returns `Margin { top, right, bottom, left }` instead of a tuple

It brings a better input region type, which notifications, the system overlay and snip want. Bump both `iced_exwlshell` and `iced_wayland_subscriber`, as a commit of its own before step 1. The crate has mostly one maintainer and breaks its API often, so keep every use of it in `main.rs` and one `surface.rs`.

## Numbers to watch

The repo's measurements: 311 MB resident with one clock, nearly all of it NVIDIA's Vulkan driver, and about 245 wakeups per second from driver threads. `WGPU_BACKEND=gl` brought wakeups to about 1 per second with the same picture. Measure both again with the swirl before choosing a default.

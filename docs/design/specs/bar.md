# bar

The bottom bar is a 32px strip of the sheet with small square cells that never move. Between them, two low windows look onto the swirl.

`HyprSlate.bar(el, { vitals, show, root, title, path, player, weather, layouts, tray, pacman, aur, notes, active, occupied, count, onWorkspace, onStatus, onLevel, onLayout, onActivate, onShown, held })` returns `{ title(app, path), count(n, urgent), pick(workspace), quiet(on), layout(), autohide(on), rec(time), surge() }`.

- **Order:** focused window, what is playing, vitals; workspaces, 1 to 9 in groups of three, in the exact centre of the screen; recording, timer, clock, weather; updates, tray and status at the far right.
- **Every cell is the same shape:** `cell-height` tall, `cell` radius, `ground` on `plate`, `bar` text. Never a taller cell, never an elliptical corner here.
- The focused window has no cell. Its app's name is lettering in ink, the rest plain text, and it truncates first. With nothing focused it reads `desktop`.
- **Sheet and swirl are decoration.** The windows sit flush with the bottom edge and round off at the top, like the strip in the options menu upside down. They fill whatever space the cells leave, and nothing is written on them.
- **Opening:** the cells are there in the first frame, with no animation. The sheet rises behind them in 0.4 s, then the swirl opens outward over 0.9 s.
- **Changing workspace** sends a surge through both windows: the paint speeds up for half a second and settles. `surge()` does the same for your own events.
- **Every cell answers the pointer.** Hovering opens its readout, a click pins it: vitals, music, weather, timer and tray, see Vitals and BarPopups. The status cell opens the control menu. Under the pointer a cell lifts to `plate-hi`.
- **Scrolling anywhere:** on the left half it is the light, on the right half the volume, over the workspaces it changes workspace. Five points a step. The level comes up in the middle, see Levels.
- **Nothing in the bar opens run or ask.** Those are keys and a corner, see Corners.
- **Updates** are two counts, pac-man for pacman and the arch logo for aur, cut by a line. Never a sum. Sources: `checkupdates | wc -l` and `yay -Qua | wc -l`.
- **Recording** adds a `swirl-3` cell with a camera and the time. A click stops it.
- **A running timer** adds a cell as well. A click opens its clock and buttons over the bar, see Agenda. These two and the music are the only cells that come and go. The swirl gives them the room, so nothing else moves.
- **The battery is only its number.** The dots of cpu and gpu say something every second, a battery does not. Its readout still has them. While it charges a bolt stands where `bat` stands, in the same width.
- **The keyboard layout has no cell.** A level says it when it changes, see Levels.
- **Quiet** puts a stroke through the bell. The count stays.
- **The count beside the bell** is the number of notifications: `swirl-2`, or `swirl-3` when one is urgent.
- **Hiding** is the fastest motion in the shell: cells gone at once, sheet and swirl gone in 60 ms.
- **Autohide:** the windows get the 32px. Touch the bottom edge and the bar is there, over them. It goes 350 ms after the pointer left it, and stays while a readout is open. Opening a side panel brings it back for as long as the panel is open. The panels always end 32px above the edge, with the bar or without it, so nothing in them moves.

## In the shell

- **Surface:** `top`, anchored bottom, left and right, 32px high, exclusive zone 32, no keyboard. Input region: the whole strip, because scrolling works anywhere on it.
- **Window name:** `activewindow` and `activewindowv2` on socket2. **Workspaces:** `j/workspaces` once, then `workspacev2`, `createworkspacev2`, `destroyworkspacev2`; per monitor. A click sends `dispatch workspace N`.
- **Vitals:** `/proc/stat` for cpu, NVML for an NVIDIA gpu and the kernel for an AMD or Intel one, UPower for the battery. Sample cpu and gpu once per second and only while the bar is mapped. The readout above a cell is a popup, never a taller bar.
- **Music, weather and tray** each have their source in `specs/bar-popups.md`. **Updates:** `checkupdates` and `yay -Qua` on a long timer, never at start. **Clock:** the minute tick the shell already has.
- **Icons of the updates:** `assets/icons/pacman.svg` and `arch.svg`. They are filled, not drawn with a line like the others.
- **The timer's cell** is mapped only while a round or the stopwatch runs. The swirl windows take what is left, so its width comes from them.
- **Scrolling:** collect the wheel until it makes one full step, so that a touchpad does not race. Left or right is where the pointer is, against the middle of the output.
- **Autohide:** the exclusive zone goes to 0 and the surface shrinks to an input region 2px high at the bottom edge. The pointer in it brings the bar back over the windows. The timer of 350 ms starts when the pointer leaves bar and edge, and starts again as long as it is on either or a readout is open. An open side panel holds the bar as well: it comes up with the panel and goes 350 ms after it closed.
- **At rest:** with `swirl = still` only the vitals' traces submit frames, 15 times per second in the prototype, and the minute tick.
- **Look up:** positions in `reference/geometry/bar.txt`, timings under `bar` in `motion.json`, pictures in `reference/screens/desktop-day.png` and the same with `-night`, behavior in `reference/src/5-panels-run-bar.js` and `10-bar-parts.js`.

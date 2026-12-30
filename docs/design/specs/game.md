# game

The system overlay, for playing and for looking after the machine. The screen dims, tabs hang from the top like the options menu, and small tools float under them.

`HyprSlate.gameMenu(el, { root, vitals, system, onClose })` returns `{ open(), close(), isOpen() }`.

- **Tabs** turn a tool on or off. Lit means on. What was on comes back the next time.
- **Tools** are whole cards with a swirl header. Drag them by the header. The last one touched is on top.
- **Pin** keeps a tool on screen after the menu closes. Pinning the crosshair keeps only the crosshair, not its card, and it never takes a click.
- **Crosshair:** cross, circle or dot, with a dark edge so that it shows on any game. **Recorder:** screenshot or record, area or screen. With `onCapture(kind, where)` the menu closes and hands over to Snip. Without it, while recording, the button says `stop` and the line below counts. **Mixer:** output or input, the device, one slider per app. **System:** see System. **Vitals:** the cells of the bar as rows, with the heartbeats of their readouts; pinned, they beat over a game. Under them the fans, two in a line, `ink-2` and `ink` at any speed: rpm, percent for the gpu. A header of the board with nothing in it has none. `[fans]` in the config gives them other names. None, no line. **Log:** the lines of the feed on the wallpaper, to be read, see Feed. It shows the end and follows it; scrolled up with the wheel, it stays on what is read until it is back at the end. The keys of the process list (arrows, j, k, g, G) move it when tab chose it, or when the system card is off.
- Esc or a click on the dimmed screen closes it.

## In the shell

- **Surface:** `overlay`, all edges, exclusive zone -1. Closed with something pinned: input region of only the pinned cards. Closed with nothing pinned: unmapped.
- The crosshair never takes input. The recorder hands over to snip.
- An overlay can stop direct scanout, so a fullscreen game can lose frames to a pinned tool. Measure it with and without one, do not assume.
- **Look up:** positions in `reference/geometry/game.txt`, timings under `game` in `motion.json`, pictures in `reference/screens/game-day.png` and the same with `-night`, behavior in `reference/src/6-system-game.js`.

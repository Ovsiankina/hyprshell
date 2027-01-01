# levels

What a key just changed: volume, light, the microphone, the layout. The bar bulges, says it, and is flat again.

`HyprSlate.levels(el, { life })` returns `{ say(kind, value, { muted, set }), hide() }`. A value is a number from 0 to 1, `true` or `false`, or words. With `set` you can drag the dots.

- **One line:** icon, name, dots, value. `muted` replaces the number, and the dots go grey but keep their place, so that you see what comes back.
- **The dots** are the slider of Options, a size larger: four rows, 6px apart, 324px wide.
- **The edge** is ragged another way with each new value, here and in the sliders of the control menu: a random seed is added inside the `sin` of the key. It stays as it is while the value does, and when it is muted.
- **The mark:** two dots grown together, in the next row of the grid above the others, in the bar's color. The value is between the two, to half a column. The ragged edge says about how much, the mark says where: near 100% nearly every dot is reached.
- **Past 100%** the full bar stays and a second one runs over it from the left, with the same edge and gradient, which ends in the bar's color. Its ink is the one of the swirl's four that is furthest from both the bar and the plate; `ink` when muted.
- **Kinds:** `volume`, `light`, `mic`, `gamma`, `layout`, `caps lock`, `charging`, `power`, `game mode`. Two dots for what is on or off, only words for the rest.
- **It says one thing at a time.** A second key replaces the first in place, with no animation. The number changes with the key press, never after it.
- **Where:** always in the middle of the bar, whichever key, wheel or program changed it.
- **Time:** it stays 1.2 s after the last change, and as long as the pointer is on it.
- **Motion:** it rises from behind the bar in 110 ms and sinks in 70 ms. The two curves that tie it to the bar belong to it, so it never leaves an open edge.
- It never takes the keyboard. While the control menu is open its sliders show the change, and this stays away.

## In the shell

- **Keys** call the shell: `hyprshellctl volume +5`, `volume -5`, `volume mute`, `mic mute`, `light +5`, `light -5`. The shell shows the wanted value in the next frame, then sets it. Never wait for the answer of the sound server.
- **Sound** is PipeWire. The keys and the wheel go up to 150%, a hand on the dots to 100%.
- **Light** is `SetBrightness` of the logind session, which needs no root. All screens that take commands get the same value at the same time, or only the one you are on with `[light] screens = "one"`. A monitor on DDC is slow: keep only the newest value while a write is running.
- **Layout** is `activelayout` on Hyprland's socket2. A change made elsewhere shows as well.
- **Surface:** `overlay`, anchored to the bottom with a margin of the bar's height, no keyboard. Clip it at the top edge of the bar, so that it comes out from behind it.
- **Look up:** positions in `reference/geometry/levels.txt`, timings under `levels` in `motion.json`, pictures in `reference/screens/levels-day.png` and the same with `-night`, behavior in `reference/src/10-bar-parts.js`.

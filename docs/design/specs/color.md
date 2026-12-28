# color

The color menu changes three things: the four swirl inks, the text, and the accent. It takes the control menu's place, the way one menu follows another in the game.

`HyprSlate.colorPanel(el, { root, onBack, onClose })` returns `{ pick("swirl" | "ink" | "accent") }`.

- **The wheel** is a dot matrix: hue around, strength outward. Drag a dot, or use the arrow keys. Lightness and hex sit below it. Everything recolors while you drag.
- **Swirl** has four numbered inks. **Harmony** ties the first three together: `triad`, `opposite`, `neighbours`. Moving one moves the others. `free` unties them.
- **Text and accent stay readable.** The shell keeps your hue and shifts the lightness until text reaches 7:1 and accent 4.6:1 on the sheet, in day and in night. The menu says so when it had to. Fills and outlines keep your exact color, and their letters switch between white and ink by themselves.
- **Revert to default** resets the wheel that is showing and nothing else. It is dimmed when there is nothing to revert.
- State and logic live in `HyprSlate.theme`: `get`, `set`, `revert`, `custom`, `setMode`, `on`, `toml`.

## In the shell

- **Surface:** the same slot as control; the two swap without the frame moving.
- Writes `[colors]` in the config with `toml_edit`, so comments survive. Write on release, preview while dragging.
- Text and accent are corrected in lightness, never in hue, until they pass 4.5:1 on ground, plate and plate-hi. The function is `readable` in `reference/src/1-theme-swirl-motion.js`.
- **Done when:** `revert to default` removes the keys from the file instead of writing the default values.

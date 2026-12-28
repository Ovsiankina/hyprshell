# color

The color menu changes three things: the four swirl inks, the text, and the accent. It takes the control menu's place, the way one menu follows another in the game.

`HyprSlate.colorPanel(el, { root, onBack, onClose })` returns `{ pick("swirl" | "ink" | "accent"), ready(), back() }`. With `picture()` it can offer the inks of the wallpaper.

- **The wheel** is a dot matrix: hue around, strength outward. Drag a dot, or use the arrow keys. Lightness and hex sit below it. Everything recolors while you drag.
- **Swirl** has four numbered inks. **Harmony** ties the first three together: `triad`, `opposite`, `neighbours`. Moving one moves the others. `free` unties them.
- **Text and accent stay readable.** The shell keeps your hue and shifts the lightness until text reaches 7:1 and accent 4.6:1 on the sheet, in day and in night. The menu says so when it had to. Fills and outlines keep your exact color, and their letters switch between white and ink by themselves.
- **Take the picture's** shows up while a picture is the wallpaper. It takes the four inks and the accent from it, see WallpaperMenu.
- **Swirl moves:** `per panel`, `per screen` or `still`.
- **Other programs** opens the list of who follows these colors: GTK, Qt, kitty and VS Code, see AppColors.
- **Revert to default** resets the wheel that is showing and nothing else. It is dimmed when there is nothing to revert.
- State and logic live in `HyprSlate.theme`: `get`, `set`, `revert`, `custom`, `setMode`, `on`, `toml`.

## In the shell

- **Surface:** the same slot as control; the two swap without the frame moving.
- Writes `[colors]` in the config with `toml_edit`, so comments survive. Write on release, preview while dragging. `revert to default` removes the keys from the file instead of writing the default values.
- Text and accent are corrected in lightness, never in hue, until they pass 7:1 and 4.6:1 on ground, plate and plate-hi. The function is `readable` in `reference/src/1-theme-swirl-motion.js`.
- **Take the picture's** uses the four inks of `specs/wallpaper-menu.md` and sets `from_picture`, so that the next picture brings its own. Moving a dot on the wheel by hand takes it back.
- **Other programs** are written once, when the drag ends, see `specs/app-colors.md`.
- **Look up:** positions in `reference/geometry/color.txt` and `reference/geometry/color-programs.txt`, timings under `color` in `motion.json`, pictures in `reference/screens/color-day.png` and `reference/screens/color-programs-day.png` and the same with `-night`, behavior in `reference/src/5-panels-run-bar.js`.

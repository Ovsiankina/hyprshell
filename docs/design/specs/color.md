# color

The color menu changes four things: the four swirl inks, the text, the accent, and the background. All of them are on one page, without tabs. It takes the control menu's place, the way one menu follows another in the game.

`HyprSlate.colorPanel(el, { root, onBack, onClose })` returns `{ pick("swirl" | "ink" | "accent"), ready(), back() }`. With `picture()` it can offer the inks of the wallpaper.

- **The swatches** at the top show every color at once: the four numbered inks in one line, text, accent and background in the next. A click puts one on the wheel, and it gets the ring. A small dot in the corner says that a color is yours and not the design's. Nothing on the page moves when another swatch is chosen.
- **The wheel** is a dot matrix: hue around, strength outward. Drag a dot, or use the arrow keys. Lightness and hex sit below it. Everything recolors while you drag.
- **Swirl** has four numbered inks. **Harmony** ties the first three together: `triad`, `opposite`, `neighbours`. Moving one moves the others. `monochrome` gives all four one hue and strength, from dark to bright; the lightness of each can still be moved alone. `free` unties them. The row is dimmed while the text or the accent is on the wheel.
- **Text and accent stay readable.** The shell keeps your hue and shifts the lightness until text reaches 7:1 and accent 4.6:1 on the sheet, in day and in night. The menu says so when it had to. Fills and outlines keep your exact color, and their letters switch between white and ink by themselves.
- **Background** is `ground`. While it is on the wheel the row of the harmony is `day and night`: `automatic` or `manual`. Manual shows two swatches, `day` and `night`, and either can be changed whatever mode is on; the note says when the screen does not show it. To manual, both begin as they show; back, the side of the mode that is on becomes the one color. The sheet, its hover and the rules keep their distance from it in lightness. Automatic is one color for day and night: the hue stays, the lightness moves until text reads at 7:1, and the menu says so. Manual is one color for each: it is never moved, the text and the accent move instead, and the sheet goes to the other side where there is no room. Code stands on the background of the night.
- **Take the picture's** shows up while a picture is the wallpaper. It takes the four inks and the accent from it, see WallpaperMenu.
- **Swirl moves:** `per panel`, `per screen` or `still`.
- **Other programs** opens the list of who follows these colors: GTK, Qt, kitty and VS Code, see AppColors.
- **Preset** shows the name in use, `default` or `free`, and opens a little menu: a row for each preset with its colors, the four inks, text, accent and background, as they show in the mode that is on. A click puts one on at once and the menu stays. `default` resets everything. Colors that are no preset are a row `not saved` while the menu is open, and a click brings them back. The arrow of a row opens `rename` and `delete`, which asks `sure?` once. `save as preset` is under the list and dimmed when the colors are a preset already.
- **Revert** names what it resets: `revert swirl` (all four inks), `revert text`, `revert accent`, `revert background` (both modes). It is dimmed when that is the design's already.
- State and logic live in `HyprSlate.theme`: `get`, `set`, `revert`, `custom`, `setMode`, `on`, `toml`.

## In the shell

- **Surface:** the same slot as control; the two swap without the frame moving.
- Writes `[colors]` in `hyprshell.local.toml`, and presets in the config (David, 2026-12-30: the colors in use are of one machine), with `toml_edit`, so comments survive. Write on release, preview while dragging. Reverting removes the keys from the file instead of writing the default values. A preset is written on the press.
- Text and accent are corrected in lightness, never in hue, until they pass 7:1 and 4.6:1 on ground, plate and plate-hi. The function is `readable` in `reference/src/1-theme-swirl-motion.js`.
- **Take the picture's** uses the four inks of `specs/wallpaper-menu.md` and sets `from_picture`, so that the next picture brings its own. Moving a dot on the wheel by hand takes it back.
- **Other programs** are written once, when the drag ends, see `specs/app-colors.md`.
- **Look up:** positions in `reference/geometry/color.txt` and `reference/geometry/color-programs.txt`, timings under `color` in `motion.json`, pictures (still with the tabs) in `reference/screens/color-day.png` and `reference/screens/color-programs-day.png` and the same with `-night`, behavior in `reference/src/5-panels-run-bar.js`.

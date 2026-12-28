# Slate

hyprshell slate dresses David's Hyprland shell in the menus of his own game: the central, options and slate menus. It covers the bottom bar, the side panels, notifications, run, the game menu with its system panel, the quit menu and the wallpaper, by day and by night.

## The one idea

**The desktop is a sheet. Windows cut in the sheet look onto moving paint.**

- The **sheet** (`ground`, `plate`) is flat, quiet and carries every word.
- The **swirl** (`swirl-1` to `swirl-4`) moves and carries none. When words must cross it, cut a notch in `plate` and write there.
- **What you summon is expressive, what is always there is quiet.** Panels and run get the big swirl, big headers and the big corners. The bar gets two low windows onto the swirl and the window's name in small lettering.

## Speed comes first

- Everything opens from a key, not from a button.
- **What you use is fast, what you look at is slow.** Rows, buttons, fields, matches and readouts are all in place within 0.3 s. Swirl, frame, title and marks take up to 1 s, the pace of the game's own menus.
- **Controls do not perform.** They appear and change without flourish. The exceptions are chosen by David, one at a time. So far there is one: the workspace previews in run. Ask before adding another.
- A surface takes input from its first frame. Decoration never delays, covers or blocks a control.

## Layout

- **Side panels** are the options menu's L: swirl strip on top, swirl column on the outer edge, title in a notch between them. Left and right mirror each other. They lie over the windows.
- **Buttons** share one height and take the width of their words. Never stretch a row of them to equal columns.
- **Plates** hang off the frame through a double slit and round off on the free side. Related plates merge and step in by `space-5`. Never put a box inside a box: cut a plate into rows with slits.
- **Notifications** hang on the right edge from the top, each on its own sliver of swirl.
- **Run** hangs from the top centre. **The quit menu** floats in the middle, and so do the tools of the game menu, so each is a whole card: framed and rounded on all four sides. Only a surface that touches a screen edge may be cut square.
- **The bar** is a 32px strip of the sheet with equal square cells, and low swirl windows in the space between them.
- **Snip** dims a frozen screen and boxes what you can take. All its borders lie outside the box.
- **The game menu** dims the screen. Its tabs hang from the top, its tools float as whole cards.
- **Two corner families.** Summoned surfaces have wide ellipses: `corner-x` with `corner-y`, or the small pair, on the free side only. Small square parts (bar cells, readouts, previews, swatches) have `cell`. Nothing else is round, except dots.
- No shadows, no gradients, no blur, no outlines around plates.

## Color

Two modes, `day` and `night`. Night is the dark plum of the slate menu's own swirl, with the cream as text.

| job | token | rule |
| --- | --- | --- |
| field | `ground` | Wallpaper, bar, panel bodies. |
| sheet | `plate`, `plate-hi` | Everything that holds content. `plate-hi` only under the pointer or on the selected match. |
| words | `ink`, `ink-2` | On `ground`, `plate` and `plate-hi`. |
| action | `accent` | Lettering you can press, dot traces, marks, focus. |
| chosen | `accent-fill` with `on-accent` | Outline of the selected lettering, active workspace, active window. |
| yours | `swirl-2` with `on-swirl-2` | Your messages, the notification count. |
| look here | `swirl-3` with `on-swirl-3` | Captions, urgent, heavy. |
| critical | `red` with `on-red` | Load from 90%, battery to 15%. Nothing else is red, except the glitch of an arriving mark. |

- `swirl-2` and `swirl-3` are never text on the sheet. By day both are under 2:1.
- **The user can change the four swirl inks, `ink` and `accent`** in the color menu. So never write a literal color, and always use the `on-` token of a fill. `ground`, `plate` and `red` stay.
- Text and accent are corrected in lightness, never in hue, so that they stay readable in both modes.

## Type

- **Slate Grid** is the lettering, and it carries the identity. **Every header is set in it**, in `ink`: `title` for the name of a surface, `head` for everything below that (sections, the month, the app a notification comes from, the window's name in the bar). Names you can press use `menu` and `menu-sm` in `accent`. So ink lettering names a thing and accent lettering does a thing. It is drawn for this system on the menu's grid of one-unit strokes and cut corners. Best at multiples of 10px, where a unit is a whole pixel.
- **Slate Dots** (`quiet`, `quiet-sm`) is for text nobody needs in order to act: the invitation in an empty field, `nothing waiting`, `loading`, `now`. Short, 30px where it fits, never for a value, a warning or a sentence. Give a field its full meaning in `aria-label`.
- **Gemunu Libre** writes everything else: options, values, sentences, and the titles other programs send. 400, and 600 for a reading that counts. 16px and up in panels, 15px in the bar.
- The game's own typefaces are not in this system. Both slate faces are redrawn after its menus. To use the originals, replace the files in `fonts/` and keep the family keys. Neither slate face has accented letters; those fall back to Gemunu Libre.

## Words

- Lowercase everywhere. Captions are set in uppercase by the style, not typed.
- Panels are named like the game's screens: `ask menu`, `control menu`, `color menu`, `quit menu`.
- Every reading has its name and its own number: `cpu 34%`, `12 pacman`, `3 aur`. Never an average or a sum.
- A second line states a fact that helps: `1 h 15 min left`, `unsaved work is lost`.

## Marks

Three marks come from the menus, traced from the screenshots: the **antenna** for ask, the **emblem** for control, the **brain** for color. Single ink, `accent`. They arrive datamoshed, see Marks. Use one per surface, in empty space, never as a button. The close cross is the slate menu's.

## Motion

Two speeds, on every surface.

| | fast: controls | slow: decoration |
| --- | --- | --- |
| what | ground, plates, rows, buttons, fields, matches, readouts, tools; the cells of the bar have no animation at all | swirl, frame slabs, swirl column and strip, the bar's sheet and swirl, title, marks, wallpaper |
| open | Cascade from top to bottom, 90 ms each. The last one lands by 270 ms, however many there are. | Slabs from top and bottom in 420 ms, then the swirl opens over 560 ms with its pattern pinned. Done by 0.95 s. |
| close | Gone in 100 ms. | The swirl shuts, then the slabs part. Done by 0.5 s, and clicks pass through. The bar is the exception: all of it is gone in 60 ms. |

- **Run:** the previews are the one control that plays: 0.2 s to the first, 1 s to the last icon, clickable throughout. The first match list cascades; after that, matches change with no animation.
- **Control and color** swap in place: rows change fast, the new swirl grows over the old one.
- **Quit:** the list drops in fast, the swirl column beside it builds slowly.
- **Marks** are fixtures. They arrive datamoshed in 1 s, with red and cyan chromatic aberration, and break up in 0.1 s, both on the spot. Never move a mark with its panel.
- **What is attached passes behind what holds it.** Plates go under the swirl column and its frame, run's previews and matches under the search bar, the quit list under its swirl column, game tabs under their strip, readouts behind the bar. Nothing that hangs off a frame may ever cross in front of it, or fade while its frame stays.
- **Frames are whole shapes.** When what hangs under a frame leaves first, the frame that stays must have no square or open edge. Whatever hangs brings its own join: run's preview strip carries the curve that ties it to the search bar.
- **Interrupting:** a motion that is cut short never jumps to its end. The next one starts from what is on screen, in both directions, for every part.
- **Changing workspace** sends a surge through the bar's swirl.
- Values change at once. Only the two dots of a switch take 250 ms to join.
- Reduced motion: still swirl, still traces, no opening animation.

## In the shell

- **Surfaces**, one per output per role: wallpaper on `background`; bar on `top` with an exclusive zone of 32; ask, control, color, notifications, run, game, quit and snip on `overlay` with an exclusive zone of 0. Map a panel at its full size and animate inside it.
- **Keyboard:** panels with a field take exclusive keyboard focus in the same commit that maps them. Hyprland binds call `hyprshellctl toggle run`, `ask`, `control`, `color`, `game`, `quit`, `bar`, and `hyprshellctl snip`, `record`.
- **`assets/shaders/swirl.wgsl`** follows `clock.wgsl`. It cuts its own window: elliptical corners and an inset per side. It has run on a WebGPU device and matches this reference. It has not run inside hyprshell yet.
- **Load:** the swirl breaks the repo's rule that idle means zero work. With every panel closed, the wallpaper column and the bar's two low windows move. The bar's windows are small, about 20 000 pixels together, but they are always visible. The vitals' traces step 15 times per second on top of that. Stop the wallpaper on a monitor covered by windows, stop both under fullscreen, give it its own timer, and honour `still`.
- **TOML**, matching what the color menu writes:

```toml
[colors]
mode = "day"            # day | night
# swirl = ["#6F1FD0", "#12B5CE", "#FFD91F", "#ECE8CB"]
# text = "#15101A"      # missing means the default of the mode
# accent = "#6F1FD0"

[swirl]
mode = "panel"          # panel | screen | still
fps = 24                # screen mode uses half

[motion]
controls_ms = 90        # per control; 0 turns it off
decor_ms = 950          # swirl, frame, title; 0 turns it off

[bar]
vitals = ["cpu", "gpu", "bat"]
swirl = true            # false leaves plain sheet between the cells

[notifications]
life_ms = 6000          # urgent ones stay
max = 3

[snip]
boxes = ["windows", "panels", "content"]
tip_ms = 1400           # 0 shows only the icon
pictures = "~/pictures/snips"
videos = "~/videos"
editor = "satty -f -"

[game]
tools = ["crosshair", "recorder", "mixer", "system"]
```

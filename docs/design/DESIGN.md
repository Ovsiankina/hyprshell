# Slate

hyprshell slate dresses David's Hyprland shell in the menus of his own game: the central, options and slate menus. It covers the bar with its readouts, the side panels, notifications, run, the wallpaper menu, the system overlay with its system panel, permissions, the on-screen keyboard, the quit menu, the lockscreen and the wallpaper, by day and by night.

## The one idea

**The desktop is a sheet. Windows cut in the sheet look onto moving paint.**

- The **sheet** (`ground`, `plate`) is flat, quiet and carries every word.
- The **swirl** (`swirl-1` to `swirl-4`) moves and carries none. When words must cross it, cut a notch in `plate` and write there.
- **What you summon is expressive, what is always there is quiet.** Panels and run get the big swirl, big headers and the big corners. The bar gets two low windows onto the swirl and the window's name in small lettering.

## Speed comes first

- Everything opens from a key. A corner of the screen or a cell in the bar is the second way, never the only one.
- **What you use is fast, what you look at is slow.** Rows, buttons, fields, matches and readouts are all in place within 0.3 s. Swirl, frame, title and marks take up to 1 s, the pace of the game's own menus.
- **Controls do not perform.** They appear and change without flourish. The exceptions are chosen by David, one at a time. So far there is one: the workspace previews in run. Ask before adding another.
- A surface takes input from its first frame. Decoration never delays, covers or blocks a control.

## Layout

- **Side panels** are the options menu's L: swirl strip on top, swirl column on the outer edge, title in a notch between them. Left and right mirror each other. They lie over the windows and always end 32px above the edge, also while the bar is hidden.
- **Buttons** share one height and take the width of their words. Never stretch a row of them to equal columns.
- **Plates** hang off the frame through a double slit and round off on the free side. Related plates merge and step in by `space-5`. Never put a box inside a box: cut a plate into rows with slits.
- **Notifications** hang on the right edge from the top, each on its own sliver of swirl.
- **Run** hangs from the top centre, and **the wallpaper menu** and **a permission** in the same place. **The quit menu** floats in the middle, and so do the tools of the system overlay, so each is a whole card: framed and rounded on all four sides. Only a surface that touches a screen edge may be cut square.
- **Every menu ends its paint in its own way,** with one of seven cuts, see Swirl. Only the wallpaper stays whole.
- **The bar** is a 32px strip of the sheet with equal square cells, and low swirl windows in the space between them.
- **What rises from the bar** (levels, the keyboard) is a bulge of the bar itself: `plate`, with the wide curve on top and a hollow curve where it meets the bar. Readouts are separate small cards above their cell.
- **The top corners** are held, not clicked: left for ask, right for control.
- **Snip** dims a frozen screen and boxes what you can take. All its borders lie outside the box.
- **The system overlay** dims the screen. Its tabs hang from the top, its tools float as whole cards.
- **The lockscreen** is the slate menu at full size: a wide swirl column with its two rails, and on its right the clock, the readings, the password, the player and the day/night button. The three plates hang off the right rail.
- **Two corner families.** Summoned surfaces have wide ellipses: `corner-x` with `corner-y`, or the small pair, on the free side only. Small square parts (bar cells, readouts, previews, swatches) have `cell`. Nothing else is round, except dots.
- No shadows, no gradients, no blur, no outlines around plates.

## Color

Two modes, `day` and `night`. Night is the dark plum of the slate menu's own swirl, with the cream as text.

| job | token | rule |
| --- | --- | --- |
| field | `ground` | Wallpaper, bar, panel bodies. |
| code | `well` with `on-well`, `on-well-2` | Code, terminals, the crosshair's preview. The same in both modes: dark, or the user's own `ground` of the night. Its other inks are measured against it. |
| sheet | `plate`, `plate-hi` | Everything that holds content. `plate-hi` only under the pointer or on the selected match. |
| words | `ink`, `ink-2` | On `ground`, `plate` and `plate-hi`. |
| action | `accent` | Lettering you can press, graphs, marks, focus. |
| chosen | `accent-fill` with `on-accent` | Outline of the selected lettering, active workspace, active window. |
| yours | `swirl-2` with `on-swirl-2` | Your messages, the notification count. |
| look here | `swirl-3` with `on-swirl-3` | Captions, urgent, heavy. |
| vitals | `vital-good`, `vital-heavy`, `vital-critical` | Green, yellow, red: the heartbeats of the vitals, never their words, on `ground`, `plate` and `plate-hi`. |
| critical | `red` with `on-red` | A vital from 95% (battery to 5%), the last battery warning, and the breath of a low battery's cell. Nothing else is red, except the glitch of an arriving mark or password shape. |

- `swirl-2` and `swirl-3` are never text on the sheet. By day both are under 2:1.
- **The user can change the four swirl inks, `ink`, `accent` and `ground`** in the color menu. So never write a literal color, and always use the `on-` token of a fill. `plate` follows `ground`, `red` stays.
- **They reach further than the shell:** GTK, Qt, kitty and VS Code can follow them, see AppColors.
- **They can come from a picture.** They pass the same correction as a color picked by hand.
- Text and accent are corrected in lightness, never in hue, so that they stay readable in both modes.

## Type

- **Slate Grid** is the lettering, and it carries the identity. **Every header is set in it**, in `ink`: `title` for the name of a surface, `head` for everything below that (sections, the month, the app a notification comes from, the window's name in the bar). Names you can press use `menu` and `menu-sm` in `accent`. So ink lettering names a thing and accent lettering does a thing. It is drawn for this system on the menu's grid of one-unit strokes and cut corners. Best at multiples of 10px, where a unit is a whole pixel.
- **Slate Dots** (`quiet`, `quiet-sm`) is for text nobody needs in order to act: the invitation in an empty field, `nothing waiting`, `loading`, `now`. Short, 30px where it fits, never for a value, a warning or a sentence. Give a field its full meaning in `aria-label`.
- **Gemunu Libre** writes everything else: options, values, sentences, and the titles other programs send. 400, and 600 for a reading that counts. 16px and up in panels, 15px in the bar.
- **Code** is in `mono`, the monospace of the system, at 15px. Nothing else is.
- The game's own typefaces are not in this system. Both slate faces are redrawn after its menus. To use the originals, replace the files in `fonts/` and keep the family keys. Neither slate face has accented letters; those fall back to Gemunu Libre.

## Words

- Lowercase everywhere. Captions are set in uppercase by the style, not typed.
- Panels are named like the game's screens: `ask menu`, `control menu`, `color menu`, `quit menu`.
- Every reading has its name and its own number: `cpu 34%`, `12 pacman`, `3 aur`. Never an average or a sum.
- A second line states a fact that helps: `1 h 15 min left`, `unsaved work is lost`.
- **A question is asked once, where the answer is.** `sure?` replaces the word you pressed. No window asks about another window.
- **What a machine cannot do is not shown.** No greyed entries, no reasons.

## Marks

Three marks come from the menus, traced from the screenshots: the **antenna** for ask, the **emblem** for control, the **brain** for color. Single ink, `accent`. They arrive datamoshed, see Marks. Use one per surface, in empty space, never as a button. The lockscreen uses the emblem.

**Shapes** are twenty blobs and plain geometric forms, all in one flat ink. They have one job: each stands in for a letter of a password. Never use them as icons for an action.

The close cross is the slate menu's.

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
- **Shapes** land torn, with red and cyan out of register, for 0.2 s on the spot. The letter counts from the key press, not from the end of the glitch. They break up on the spot too.
- **Lock** fills the screen with small even dots, from the bottom left corner to the top right one, in 0.64 s. They stand as dots for a moment, then melt into the ground. What you use follows right behind them. On unlock the ground closes up behind the column in 140 ms, then the column leaves like any other.
- **What is attached passes behind what holds it.** Plates go under the swirl column and its frame, run's previews and matches under the search bar, the quit list under its swirl column, game tabs under their strip, readouts behind the bar. Nothing that hangs off a frame may ever cross in front of it, or fade while its frame stays.
- **Frames are whole shapes.** When what hangs under a frame leaves first, the frame that stays must have no square or open edge. Whatever hangs brings its own join: run's preview strip carries the curve that ties it to the search bar.
- **Interrupting:** a motion that is cut short never jumps to its end. The next one starts from what is on screen, in both directions, for every part.
- **What rises from the bar** comes up in 110 ms and sinks in 70 ms, swirl included. It answers a key, so it counts as a control.
- **A corner** fills while you hold it, 220 ms, and empties in 90 ms. That is the time that is left, not an effect.
- **A picture** arrives in slats of 64px from top and bottom in turn, done at 0.8 s. The old wallpaper stays under it.
- **Changing workspace** sends a surge through the bar's swirl.
- Values change at once. Only the two dots of a switch take 250 ms to join.
- Reduced motion: still swirl, still traces, no opening animation.

## In the shell

- **Surfaces**, one per output per role: wallpaper on `background`; the anti-flash shade on `top`, below the bar; bar on `top` with an exclusive zone of 32; ask, control, color, notifications, run, wallpaper menu, levels, corners, game, quit, permission and snip on `overlay` with an exclusive zone of 0; the keyboard on `overlay` with one of its own height. The lockscreen is not a layer: it is an `ext-session-lock-v1` surface on every output. Map a panel at its full size and animate inside it.
- **Keyboard:** panels with a field take exclusive keyboard focus in the same commit that maps them. Hyprland binds call `hyprshellctl toggle run`, `ask`, `control`, `color`, `wallpaper`, `keyboard`, `game`, `quit`, `bar`, and `hyprshellctl snip`, `record`, `lock`, `volume +5`, `light -5`, `wallpaper random`, `layout next`, `timer`.
- **One of each:** the shell is the notification daemon, the tray's host and the polkit agent of the session. Whatever does that now has to stop first.
- **`assets/shaders/swirl.wgsl`** follows `clock.wgsl`. It cuts its own window: elliptical corners and an inset per side. It has run on a WebGPU device and matches this reference. It has not run inside hyprshell yet.
- **Load:** the swirl breaks the repo's rule that idle means zero work. With every panel closed, the wallpaper column and the bar's two low windows move. The bar's windows are small, about 20 000 pixels together, but they are always visible. The vitals' traces step 15 times per second on top of that. Stop the wallpaper on a monitor covered by windows, stop both under fullscreen, give it its own timer, and honour `still`.
- **TOML**, matching what the color menu writes:

```toml
[colors]
mode = "day"            # day | night
# from_picture = true   # inks and accent follow the wallpaper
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
autohide = false
scroll = ["light", "volume"]   # left half, right half
step = 5                # percent per step
tray = ["discord", "nextcloud"]   # have a place in the bar
swirl = true            # false leaves plain sheet between the cells

[notifications]
life_ms = 6000          # urgent ones stay
max = 3
keep = 200              # in the control menu, also after a restart

[snip]
boxes = ["windows", "panels", "content"]
tip_ms = 1400           # 0 shows only the icon
pictures = "~/pictures/snips"
videos = "~/videos"
editor = "satty -f -"

[lock]
info = ["cpu", "gpu", "mem", "bat"]   # also "temp"
media = true
shapes = "all"          # or a list of names

[game]
tools = ["crosshair", "recorder", "mixer", "system"]

[game.mode]
starts = "with a game"  # with a game | by hand
does = ["paint", "effects", "quiet", "performance"]   # also "bar"

[wallpaper]
show = "slate"          # slate | shelf | rails | pair | corner | swirl | a file
folder = "~/pictures/walls"
fit = "screen"          # screen | column
change = "never"        # never | hour | day | login

[apps]
follow = ["gtk", "qt", "kitty", "vscode"]
editors_dark = true     # kitty and vs code keep the ground of the night by day

[levels]
life_ms = 1200

[light]
screens = "all"         # all | one: the screen you are on

[corners]
top_left = "ask"        # "" turns it off
top_right = "control"
hold_ms = 220

[battery]
low = 20
empty = 5               # counts down, then hibernates
wait_s = 60
saver_below = 20        # 0 leaves the profile alone

[flash]
on = true
strength = 0.6
always = false          # true works by day too

[weather]
place = "home"
at = [0.0, 0.0]         # latitude, longitude

[timer]
rhythm = "25 / 5"       # 25 / 5 | 50 / 10 | 15 / 3

[ask]
model = ""              # the one used last
tools = ["web", "files", "settings", "run"]
chats = "~/.local/share/hyprshell/chats"

[keyboard]
touch = true            # comes up by itself, but never for a mouse
```

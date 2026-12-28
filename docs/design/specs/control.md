# control

The right side panel: sliders, buttons, notifications and the agenda, on plates that hang off a frame of swirl.

`HyprSlate.controlPanel(el, { root, vitals, notes, onClose, onColors, onWallpaper, onCount, onAction })` returns `{ notes(), push(note), remove(note), quiet(), back() }`.

- **Frame:** 44px swirl strip, 40px title notch, `column-width` swirl column on the screen edge, `space-3` cream frame. Plates (`.hs-plate--l`) join it through a double slit, all with the same width.
- **Sliders first:** light, volume, gamma. Name, dashed line, value.
- **Buttons** (`HyprSlate.tile(label, { icon, state, on, onChange, menu, act })`) are all 46px high and as wide as their words need. Four rows. On fills the button with `accent-fill`, off leaves it on `ground`. The second line is the value: `wired`, `WH-1000XM6`, `3400 K`. Under the pointer an active button gets a ring, an idle one lifts to `plate-hi`.
- **Little menus:** internet, bluetooth, audio and night light have an arrow, or a right click. The menu slides out from behind the swirl column over the panel, the rest dims. A device opens to its actions, one at a time. `scan` runs the dots for 6 s. Esc, `done` or a click outside goes back; `back()` does the same from code and says whether there was one to close.
- **Notifications** are the history: rows of one plate cut by slits, scrolling when they run out of room. New ones arrive on top, see Notifications.
- **Headers** are lettering in ink: the count of notifications, each app's name, the month, the parts of a little menu. With no notifications the count becomes `nothing waiting` in dots.
- **Agenda** at the bottom: calendar, to do and timer in one plate of fixed height. The week starts on Monday, today is filled, the month's name leads back to today.
- It lies over the windows and ends at the bar. It reserves no space.

## In the shell

- **Surface:** `overlay`, anchored right, top and bottom, 440px wide, 32px bottom margin for the bar, exclusive zone 0. Keyboard on demand, exclusive while a field has focus.
- **Light:** `ddcutil setvcp 10` per monitor, or `brightnessctl` for a built-in panel. DDC is slow, so send at most one write at a time and keep only the last value. **Gamma and night light:** `hyprctl hyprsunset gamma N` and `temperature N`. Above 1.00 needs `max-gamma = 150` in `hyprsunset.conf`; without it, end the slider at 1.00. **Volume, mic, outputs:** PipeWire.
- **Internet:** NetworkManager over D-Bus. **Bluetooth:** BlueZ over D-Bus. Scan only while their little menu is open. **Awake:** an idle inhibitor.
- **To do and timer** are the shell's own small state. Keep them in a file next to the config, not in it.
- **Done when:** every slider works while dragging without flooding its backend, esc closes the little menu first and the panel second, and a closed panel has no timers left except a running countdown.

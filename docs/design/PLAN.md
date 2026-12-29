# Order of work

Each step ends with something David can use or judge. Do not start the next one before its list passes. Quickshell keeps running beside it until step 9; each finished surface replaces one of its own.

## 0. The sheet and the paint

The starter is installed. Load the fonts and put it on a surface. One test surface with a plate, two swirls and a line in each typeface.

Done when: both monitors show it, also at a fractional scale; the two swirls differ; a title in Slate Grid at 30px has sharp 3px strokes; day and night switch live; frames, memory and wakeups are written down for `panel`, `screen` and `still`.

## 1. A field that takes text

The biggest unknown: the repo has never taken keyboard input. A bare field on an `overlay` with exclusive keyboard.

Done when: the first key after the bind is not lost, accents and a dead key work, key repeat works, esc closes, and focus returns to the window that had it. If this fails, stop and tell David before building anything on it.

## 2. The bar

`specs/bar.md`, `specs/vitals.md`, `specs/workspaces.md`. Replaces Quickshell's bar.

## 3. The side panel frame

The frame, plates and cascade of `ask` and `control`, with nothing real in them. This is where the motion is judged.

Done when: opening and closing at any moment never jumps, the plates pass under the swirl column, and David has compared it with the prototype in slow motion (key `s`).

## 4. Run

`specs/run.md`, without live previews at first.

## 5. Notifications

`specs/notifications.md`. From here on the shell owns `org.freedesktop.Notifications`.

## 6. Control and color

`specs/control.md`, `specs/color.md`, `specs/options.md`. Sliders and buttons first, then the little menus one by one, then the agenda.

## 7. Snip and record

`specs/snip.md`. Windows and panels as boxes first, content boxes second, video last.

## 8. Lock

`specs/lock.md`, `specs/shapes.md`. A program of its own on `ext-session-lock-v1`. Start with a black surface, a field and PAM, and add the design after that works. Keep the current locker working until this step is done, and test with a second TTY open.

Done when: the live desktop is never visible once locked, on both monitors, and only its still shows between the dots; the right password opens it and a wrong one does not; killing the locker leaves the screen locked; the first key counts; accents and a dead key work in the password; it locks before sleep; the paint stops when the screen is off.

## 9. The rest

Wallpaper and quit (`specs/desktop.md`, `specs/menu-list.md`), then the system overlay and system panel, ask, and live previews in run. Then Quickshell can go.

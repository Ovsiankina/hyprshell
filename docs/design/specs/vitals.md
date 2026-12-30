# vitals

Heartbeats on a dot matrix, in one row of equal square cells. Each has its name and its own number, never an average.

`HyprSlate.vitals(host, V, { show, pops, bar })` · `HyprSlate.trace(canvas, { value, mode, cols, rows, pitch })`

- **`show`** picks from `cpu`, `gpu`, `temp`, `bat`. The default is cpu, gpu and bat. On a machine without a battery, show temp instead.
- All cells have the same width and height. The row is one block cut by 2px gaps, with `cell` corners only at its ends.
- The pen writes left to right. Older dots shrink before the next pass.
- **The heartbeat is an ecg** (David, 2026-12-29), lead II in real seconds: at rest 60 to 80 beats a minute, active 100 to 130 from heavy on, a tachycardia of 150 to 180 from critical on, where T runs into the next P. For a battery it is what is missing that counts.
- **Easter egg:** at rest, about one time in five minutes, five beats have the Brugada pattern of type 1 in V2: a coved ST segment and T turned over.
- **Dots** are 2px apart: 30 by 10 in a cell, 114 by 36 in the readout and in the system overlay, 21 high and as wide as the reading on the lock screen. The last battery card keeps its large dots.
- **Levels** color the heartbeat alone, the name and the number stay `ink`: `vital-good`, `vital-heavy` (load 70%, battery 30%), `vital-critical` (load 90%, battery 15%). The cell itself changes only from 95% on (battery 5%): `on-red` on `red`. The lock screen does the same.
- **The battery's cell breathes** (David, 2026-12-30), and no other: its fill goes from `ground` to `vital-good` and back while it charges, to `red` and back from `[battery] low` on. The colors are moved in lightness until `ink` reads on them. 4 s a breath, on the heartbeats' timer. At 5% it is filled red as before, unless it charges. A change turns it around from where it is.
- Hover or keyboard focus opens the readout, a click pins it, Esc closes it.

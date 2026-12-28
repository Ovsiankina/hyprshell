# vitals

Heartbeats on a dot matrix, in one row of equal square cells. Each has its name and its own number, never an average.

`HyprSlate.vitals(host, V, { show, pops, bar })` · `HyprSlate.trace(canvas, { value, mode, cols, rows, pitch })`

- **`show`** picks from `cpu`, `gpu`, `temp`, `bat`. The default is cpu, gpu and bat. On a machine without a battery, show temp instead.
- All cells have the same width and height. The row is one block cut by 2px gaps, with `cell` corners only at its ends.
- The pen writes left to right. Older dots shrink before the next pass. **Load:** higher is faster and taller. **Battery:** lower is faster and flatter.
- **Levels** change the whole cell: normal is `accent` on `plate`; heavy (load 70%, battery 30%) is `on-swirl-3` on `swirl-3`; critical (load 90%, battery 15%) is `on-red` on `red`. The number stays readable in each.
- Hover or keyboard focus opens the readout, a click pins it, Esc closes it.

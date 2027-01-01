# options

The options menu's rows: label left, value right, 32px high.

- `HyprSlate.toggle(label, { on, state, onChange })`: two dots. Off, they stand apart. On, they join and turn `accent`. The word beside them says what is on.
- `HyprSlate.choice(label, { options, index, onChange })`: a click or → goes to the next value, ← to the previous.
- `HyprSlate.slider(label, { value, onChange })`: four rows of small dots, 5px apart. Up to the value they grow together into one thick bar in `accent-fill`. Drag, scroll, or use the arrows. Steps of 5%. There is no knob, the edge is it.
  - **The edge is ragged:** each dot has a fixed offset of up to 5 columns, always the same one for the same place. The bar reaches a dot when `column + offset` is below `value × (columns + 5)`, so it grows dot by dot and not column by column.
  - **The gradient is only on the loose dots.** Those that touch no other lit dot run from `accent-fill` through `swirl-2` to `slit` over 14 columns, and get smaller on the way. Each dot is one flat color.
  - A new value slides there in about 100 ms, at once with reduced motion. `HyprSlate.grain(label, { w, rows, p })` is the same without its label and number.
- Hover and focus lift the row to `plate-hi`, whether it is on or off.

## In the shell

- **The grid:** `N = floor(width / 5)` columns, 4 rows, 5px apart, dots with a radius of 2.2px. The level over the bar uses 6px and 324px. Draw it as instanced quads with the distance to a circle, or as one quad with the grid in the fragment shader.
- **Which dots are reached:** `key = x + rag * fract(sin(x * 12.9 + y * 78.2) * 43758.5)` with `rag = 5`. A dot is reached when `key < v * (N + rag)`. A slider of the control menu adds a random seed inside the `sin` with each new value, see Levels; elsewhere the key never changes, so moving the value only adds or takes dots at the edge.
- **Growing together:** two reached neighbours, left and right or above and below, are joined by a neck: as wide as the dots at both ends, and 0.4 of that in the middle, along a quadratic curve. The small holes between four dots stay open, that is the texture.
- **The loose dots:** `t = clamp((key - v * (N + rag) + rag) / (14 + rag), 0, 1)`. Color from `accent-fill` to `swirl-2` for t up to 0.4, then to `slit`. Radius `2.2 * (0.84 - 0.34 * t)`, and full size for a reached dot that touches no other. One color per dot.
- **At 0** every dot is `slit` with half the radius. **Muted** the bar is `ink-2` and the loose dots are `slit`.
- **Moving:** the drawn value goes 40% of what is left each frame at 60 fps, until it is within 0.002. Then nothing draws.
- **Look up:** `grain` in `reference/src/10-bar-parts.js`, and any `control` picture in `reference/screens/`.

# options

The options menu's rows: label left, value right, 32px high.

- `HyprSlate.toggle(label, { on, state, onChange })`: two dots. Off, they stand apart. On, they join and turn `accent`. The word beside them says what is on.
- `HyprSlate.choice(label, { options, index, onChange })`: a click or → goes to the next value, ← to the previous.
- `HyprSlate.slider(label, { value, onChange })`: the dashed line with a `0` as its knob, straight from *camera aim sensitivity*. Drag, scroll, or use the arrows. Steps of 5%.
- Hover and focus lift the row to `plate-hi`, whether it is on or off.

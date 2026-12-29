# workspaces

Nine numbered dots in one bar cell, in groups of three with 12px between them: about what one monitor uses. The dot pattern from the options menu, put to work.

`HyprSlate.workspaces(nav, { count, active, occupied, onChange })`

- Empty: number only. Has windows: a `slit` dot. Active: an `accent-fill` dot with an `on-accent` number.
- Neighbours that both have windows join up, so a run of busy workspaces reads as one shape. Not across two groups.

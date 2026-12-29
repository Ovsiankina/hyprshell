# shelf, rails, pair, corner

Four wallpapers made of slate's parts in other places. **Every position and size is in `tokens/wallpapers.json`,** at 1920 x 1080. In the shell: `hyprshell-core/src/sheets.rs` has the same numbers, and a test compares them with that file; `scene` in `hyprshell/src/wall.rs` draws them.

| name | what it is |
|---|---|
| `shelf` | the slate lying down, a band from edge to edge |
| `rails` | a wide slate on the right, between two thin rails that end at different heights |
| `pair` | two slates side by side: one hangs and carries the date, one stands |
| `corner` | a strip along the top and a column down the right side |

## The parts, from back to front

1. **Ground,** then the **dot field** in `plate` (pitch 40, see `living-dots.md`) and the **ghost clock** in `plate` (pitch 9). The **number of the monitor's workspace** is a ghost of half that size, 48 from the right and 60 from the top of the ground; on `corner`, where the band is on top, in the angle under it (David, 2026-12-30).
2. **Sheets:** flat, in `plate`. A round corner is an ellipse of 30 x 19.
3. **Inner corner:** only `corner` has one. `plate` outside an ellipse of 30 x 19 around the box's bottom left corner, empty inside.
4. **Paint** in two windows. They look onto **one** picture: `eye` is in parts of the whole screen, 30 field units across the diagonal, `seed` from the file. At night it is dimmed to 80%.
5. **Date:** weekday over day and month, Slate Grid 30 on 38, `ink`, right aligned at `date.right`, `date.middle` the middle of both lines.

## Other screens

With `s = output width / 1920` every number is multiplied by `s`, corners, text, clock and dots included. **What ends at 1080 ends at the floor** of any screen. Slate keeps its pixels. **`shelf` takes the smaller of width / 1920 and height / 1080** (David, 2026-12-29): on a wide screen the band would leave it otherwise. It still reaches both edges, and the clock keeps its distance from the right one.

## Arriving

The old wallpaper is gone at once.

| part | starts | lasts | motion | easing |
|---|---|---|---|---|
| ground, dots, clock | 0 | 0 | there at once | |
| sheets | 0 | 480 ms | slide in from the edge in `from`, by their full width or height | SLOW |
| paint | 400 ms | 700 ms | uncovered from the edge in `from`; the paint itself does not move | SLOW |
| inner corner | 440 ms | 120 ms | fades in | ease |
| date | 460 ms | 320 ms | fades in | ease |

With a `still` paint or `decor_ms = 0` all is in place at once and the paint stands still.

## In the shell

- On `bottom` and not on `background`, like every wallpaper here: a wallpaper that maps later would cover it.
- The edges of sheets and windows are rounded to whole pixels.
- With `[swirl] mode = "screen"` they show the paint all surfaces share, not their own eye and seed.
- In the wallpaper menu they come right after `slate`, as the whole wallpaper in small at 60 field units. A narrow slat shows the part around the prototype's `at`.
- `fit = "column"` puts a picture into slate's column, whichever of these was there before.

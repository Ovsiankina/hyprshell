# swirl

The moving paint seen through windows in the sheet. One swirl per panel, one per screen, or a still.

`HyprSlate.swirl(canvas, { screen, panel, eye, seed, inks, scale, speed })` returns `{ surge(n), pause(p), set(opts), stop() }`. `HyprSlate.swirlMode("panel" | "screen" | "still")` switches all of them.

| mode | looks | costs |
| --- | --- | --- |
| `per panel` (default) | Each panel has its own eye and its own moment. The strip and the column of one panel still match. | Full detail, 24 times a second. |
| `per screen` | One eye in the middle of the screen, every window shows its part of it. | An eighth of the shader work: the pattern is computed at half size, 12 times a second, and only the ink edges are drawn at full size. |
| `still` | Per panel, frozen. | One frame, then nothing. |

- **Method:** the one Balatro's background uses. Polar twist around the eye, five rounds of sine and cosine feedback on the coordinates, then distance bands. Written from scratch, with four hard inks.
- **Inks:** `swirl-1` to `swirl-4`, most to least. Night dims them to 80%.
- **Never put text on the swirl.** Cut a notch in `plate` and write there.
- It stops when a window is hidden or the page is in the background. Reduced motion shows one still frame.
- `assets/shaders/swirl.wgsl` holds the same shader for the Rust shell, with all three modes.

## Cuts

`HyprSlate.cut(canvas, kind, to)` shapes how a window of paint ends. `to` is `right`, `left`, `up` or `down`, the end that is cut. What is cut away shows the plate behind.

- `two`: two thin pieces, then an end with its corner clipped. `tally`: six pieces that get thinner towards the end. `slash`: two slanted pieces. `rake`: five slanted pieces that get thinner. `arrow`: two pieces bent like arrowheads. `gap`: one wide break with clipped corners and a single dot in it. `ends`: one cut near each end, opposite corners clipped.
- **Sizes:** gaps are 7px and the thinnest whole piece 10px on a window longer than 330px. Below that both shrink with the length, down to half. A strip under 14px high uses 4 and 6.
- **Where:**

| window | cut |
| --- | --- |
| bar, left and right | `rake`, `slash` |
| lockscreen, above and below the title | `slash`, `two` |
| ask, strip and column | `rake`, `ends` |
| control, strip and column | `slash`, `two` |
| color, strip and column | `arrow`, `tally` |
| run | `slash` on both sides |
| wallpaper menu | `two`, `ends` |
| quit menu, column | `slash` |
| permission | `slash` |
| system overlay, then crosshair, recorder, mixer, system | `ends`, then `slash`, `two`, `arrow`, `tally` |
| keyboard, left and right | `gap`, `rake` |
| tray list, then the menus of its programs | `two`, then `slash`, `arrow`, `gap`, `rake` in turn |
| notifications | `two`, `slash`, `ends`, `arrow`, `tally` in turn |

- **The wallpaper is never cut.** Its two windows stay whole.
- **In the shader** it is a mask in pixels of the window. Multiply the alpha with it, after the rounded corners. It never moves, only the paint behind it does.

The shapes, for a window `W` long and `H` high that ends at the right. Turn it for the other sides. `f = clamp(W / 330, 0.5, 1)`, gap `g = 7f`, piece `s = 10f`. Under 14px high `g = 4`, `s = 6`. Everything is counted from the cut end inward.

- **two:** an end of `3.4s` with its outer top corner clipped by `2.55s` along and `min(0.37H, 1.87s)` down. Then twice a gap and a piece of `s`, then a gap.
- **tally:** pieces of 0.5, 0.9, 1.4, 2.1, 3.1 and 4.6 `s`, a gap after each. Leave out those beyond 60% of the length.
- **slash:** everything leans by `k = min(0.6H, 0.2W, 60)`, the top further out. Pieces of `2.4s` and `1.4s`, a gap after each.
- **rake:** the same lean, pieces of 0.6, 1, 1.6, 2.4 and 3.4 `s`, and none beyond 60% of the length either.
- **arrow:** pieces of `1.4s` and `2.4s`, bent in the middle by `min(0.4H, 0.15W, 30)` towards the end. The end and the rest have the same point.
- **gap:** at 66% of the length, `min(max(3g, 0.7H), 0.2W, 40)` wide. The lower corner before it and the upper one after it are clipped by `min(1.6s, 0.1W)`. In its middle a dot of paint with a radius of 0.26 of the gap.
- **ends:** a piece of `e = min(3.4s, 0.28W)` at both ends, a gap after each. The top corner of the first and the bottom corner of the last are clipped by `0.65e`.

They are `CUTS` in `reference/src/10-bar-parts.js`.

## In the shell

- `starter/swirl.rs` with `assets/shaders/swirl.wgsl`. Give every window its own `slot`: iced shares one pipeline between all primitives of a type.
- `phase` advances by seconds times 0.32. Drive it with a timer at `[swirl] fps`, only while a swirl is visible. `still` draws once.
- For `screen` mode add the half-size pass (`fs_field`, then `fs_ink`) after `panel` works.
- **Done when:** the strip and the column of one panel show different parts of the paint, both corners are ellipses, and stopping the timer stops the submissions.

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

## In the shell

- `starter/swirl.rs` with `assets/shaders/swirl.wgsl`. Give every window its own `slot`: iced shares one pipeline between all primitives of a type.
- `phase` advances by seconds times 0.32. Drive it with a timer at `[swirl] fps`, only while a swirl is visible. `still` draws once.
- For `screen` mode add the half-size pass (`fs_field`, then `fs_ink`) after `panel` works.
- **Done when:** the strip and the column of one panel show different parts of the paint, both corners are ellipses, and stopping the timer stops the submissions.

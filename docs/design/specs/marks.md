# marks

The three pictures from the game's menus, and the way they arrive: broken, like a video that lost its keyframe.

`HyprSlate.mark("antenna" | "emblem" | "brain", width)` returns the element. `HyprSlate.mosh(mark, wait)` plays the arrival, `HyprSlate.unmosh(mark, done)` the exit.

- **A mark is a fixture.** It never slides, scales or fades with its panel. It arrives and vanishes on the spot, in a layer that no panel motion touches.
- **Exit:** it breaks up where it stands, in 4 frames, about 0.1 s. Leaving in the middle of the arrival starts from the torn picture that is on screen.


- **Datamosh:** blocks of the last frame are dragged along and smear, slices of the mark come in red or cyan, and correct blocks land one by one until the picture holds. About 1 s, 30 frames, different every time.
- **Chromatic aberration:** the whole picture is out of register. `glitch-red` is pulled to the left and `glitch-cyan` to the right, by up to 17px and by a different amount in each band, closing until they vanish under the mark. These two colors are fixed and do not follow the color menu.
- `HyprSlate.show` plays it for every mark in the surface it opens. It is decoration: never on a control, never on text, never on a loop.
- After the last frame the mark is a plain vector again. Reduced motion shows it whole from the start.

## In the shell

- Draw the SVG path once into a mask texture, then do the arrival in a shader: blocks that slip, red and cyan offset by a few pixels, all of it decaying to the plain mark. Reference: `mosh` and `unmosh` in `reference/src/3-options-marks-menu.js`.
- The mark sits at a fixed place on the surface. It never moves with the panel.

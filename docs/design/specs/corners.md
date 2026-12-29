# corners

The two top corners of the screen are buttons: hold the pointer in the left one for ask, in the right one for control. Paint wells up while you hold, and when the corner is full it has fired.

`HyprSlate.corners(root, { hold, tl, tr, bl, br })` returns `{ off(yes) }`. Each corner is `{ name, act, when }`, and `when` can refuse.

- **Holding is the button.** 220 ms by default. The growing paint is the time that is left, so a pass through the corner does nothing and shows that it did nothing.
- The name stands beside the paint, in lettering. A click fires at once.
- **Leaving early** pulls the paint back in 90 ms.
- **Shape:** a quarter ellipse, 150 by 96, with its cream frame. It is the corner of the panel that is about to come.
- The bottom corners belong to the bar and stay empty.
- **Off** while a mouse button is down, while something is full screen, and while the system overlay, snip, a permission or the lock is open. A corner whose panel is open does nothing.

## In the shell

- **Surfaces:** one per corner and output on `overlay`, exclusive zone 0, no keyboard. Map the full size once. The input region is 6 by 6 at rest and grows to the paint while it is held.
- **Dragging** needs no check of your own: while a button is held, the compositor sends no `enter` to other surfaces.
- **Full screen:** unmap them on `fullscreen>>1`, so that a game keeps its corners.
- Between two monitors the pointer slides past an inner corner. Only the outer corners of the whole desktop get one.
- The swirl runs only while the paint shows.
- **Look up:** positions in `reference/geometry/corner.txt`, timings under `corner` in `motion.json`, pictures in `reference/screens/corner-day.png` and the same with `-night`, behavior in `reference/src/10-bar-parts.js`.

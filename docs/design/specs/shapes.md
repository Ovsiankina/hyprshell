# shapes

Twenty blobs and plain geometric forms that stand in for the letters of a password, in place of dots.

`HyprSlate.shapes` lists the names. `HyprSlate.shape(name, size)` returns one as an SVG string. The lockscreen draws them at 40px, 48px apart.

- **One flat ink:** every shape is a single path in `accent-fill`. No second color, no details, no outlines. It follows the color menu, by day and by night.
- **Two families.** Blobs: circles melted together like the dots of a dot field, drops and lumps like those in the paint. Geometry: triangle, diamond, hexagon, star, cross and so on, with softened corners. A new one must read as a silhouette at 40px.
- **Random, never derived from the key.** None of the last eight comes up again, so a row never shows a pattern. The same password looks different every time.
- **Arrival:** 0.2 s on the spot, in four steps. A torn band with `glitch-red` on the left and `glitch-cyan` on the right, closing until the shape holds. **Exit:** three torn steps in 0.12 s, in a layer that no panel moves. Deleting one letter removes its shape at once.
- **Only for hidden text.** Never as an icon for an action, never beside a label.
- **Their sharp cousin, David's:** a star of three, four or five needles flashes in the middle of the window that gets the focus, `accent-fill` with a thin white line. It is whole at once and leaves in a Bayer dither, 0.13 s in all: `hyprshell-core/src/star.rs`.
- Reduced motion shows them whole from the start.

## In the shell

- One SVG per shape in `assets/shapes/`, a single path in `#6F1FD0`. Color it with the SVG color filter, using the current `accent-fill`.
- The glitch is three draws of the same picture: one filled with `glitch-red` and moved left, one with `glitch-cyan` and moved right, the shape on top, all cut to one band. The four steps are under `shape` in `motion.json`. Timer driven, no shader needed.
- Pick with the system's random source at the moment of the key press. Keep the picked names in the view, never the letters.

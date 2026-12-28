# desktop

The complete shell at 1920 × 1080. Click the preview once, then drive it with the keys under it.

- **`HyprSlate.wallpaper(el, { root, x, width, mode })`** has two modes. `slate` is the central menu's composition: one swirl column with the date in its notch, a ghost clock, the dot field. `swirl` fills the screen.
- **`HyprSlate.show(el, open, { swap })`** opens and closes every surface. Either can cut the other short: the new motion starts from what is on screen, it never finishes the old one first. `swap: true` on both exchanges two panels in the same place, as control and color do.
- Side panels and run lie over the windows. Only the bar reserves space.
- **Slow motion** in the preview stretches every animation six times, for checking the choreography.
- Window decoration is Hyprland's own: 3px `accent-fill` border on the active window, 18px rounding.

## In the shell

- **Wallpaper surface:** `background`, all edges, no input. One swirl column, the dot field, a ghost clock that changes once per minute.
- Stop its swirl on a monitor that is covered by a fullscreen window. The repo already knows which ones are.

# desktop

The complete shell at 1920 × 1080. Click the preview once, then drive it with the keys under it.

- **`HyprSlate.wallpaper(el, { root, x, width, mode })`** has three modes; `shelf`, `rails`, `pair` and `corner` came later, see `wallpapers.md`. `slate` is the central menu's composition: one swirl column with the date in its notch, a ghost clock, the dot field. `swirl` fills the screen. `picture` shows one of yours, see WallpaperMenu.
- **`HyprSlate.show(el, open, { swap })`** opens and closes every surface. Either can cut the other short: the new motion starts from what is on screen, it never finishes the old one first. `swap: true` on both exchanges two panels in the same place, as control and color do.
- Side panels and run lie over the windows. Only the bar and the on-screen keyboard reserve space.
- **Slow motion** in the preview stretches every animation six times, for checking the choreography.
- Window decoration is Hyprland's own: 3px `accent-fill` border on the active window, 18px rounding.
- **Workspace 2** has a white page, for anti-flash: go there by night.
- **`HyprSlate.shade(el, { on, strength, always })`** is that shade. It returns `{ meet(brightness), set(options) }`. It lies over the windows and under everything the shell draws.
- **`e`** walks through the battery warnings, **`u`** jumps to the last seconds of a round, **`o`** asks for a permission. In the shell none of them has a key.
- **Lock:** press `l`, or pick lock in the quit menu. Any password of four letters or more opens it, a shorter one is wrong. While it is locked, no other key of the desktop works. `p` plays it by itself: it locks, types 1234 and unlocks.

## In the shell

- **Wallpaper surface:** `background`, all edges, no input. In `slate` mode one swirl column, the dot field, and a ghost clock that changes once per minute. In `picture` mode one texture and no timer, see `specs/wallpaper-menu.md`.
- Stop its swirl on a monitor that is covered by a fullscreen window. The repo already knows which ones are.
- **From back to front:** wallpaper, windows, anti-flash shade, bar, panels, corners, levels, notifications, permission. Within one layer the order is the order of mapping, so map the shade before the bar.
- **Look up:** positions in `reference/geometry/wallpaper.txt`, pictures in `reference/screens/desktop-day.png` and `reference/screens/wallpaper-picture-day.png` and the same with `-night`, behavior in `reference/src/desktop.html`.

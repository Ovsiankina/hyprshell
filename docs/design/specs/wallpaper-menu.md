# wallpaper-menu

Choose what is behind everything: the slate column, the full swirl, or a picture from your folder. It is run's sibling, so it hangs from the top centre and works by typing.

`HyprSlate.wallpaperMenu(el, { root, used, onUse(mode, picture), onClose })` returns `{ ready(), random(), used(), pick(name), colors(on), inks() }`.

- **Slats:** every wallpaper is a 55px slat, the one you are on stands open at 568 by 320. The first six are live and move: `slate`, `shelf`, `rails`, `pair`, `corner` and `swirl`. The four in the middle are the whole wallpaper in small: the open slat shows all of it, a narrow one what matters in it. The one in use has a dot at its foot.
- **Keys:** arrows, tab or the wheel move, letters search, enter uses it, esc closes. `ctrl r` takes a random one. Slats change place with no animation, so holding an arrow key flies through the folder.
- **Under the slats:** its name, size and folder, then five buttons.
  - `fit`: `screen` fills the screen. `column` keeps the slate composition and puts the picture where the paint was.
  - `its colors`: the shell takes its four inks and the accent from the picture. The dots show them before you press. They go through the same correction as any color, see ColorPanel.
  - `change`: never, every hour, every day, at login. It picks at random and never the same one twice in a row.
  - `on`: both screens or this one.
  - `random`: another one now.
- **Opening:** field and slats drop together in 0.13 s and take keys from the first frame, the two pieces of paint beside the field follow. It leaves in 0.1 s, the paint last.
- **Arriving:** the new picture comes in as slats of 64px, one from the top, the next from the bottom, each 380 ms, the last one done at 0.8 s. The old one stays under it until it is covered, so there is never an empty frame. A second choice in between starts over what is on screen.
- **A picture stands still** and costs nothing. It has no clock and no dots over it.

## In the shell

- **Surfaces:** the menu on `overlay` with the keyboard. The wallpaper on `background`, one per output.
- **Reading the folder:** list it when the menu opens and watch it only while it is open. Thumbnails of 568 by 320 go to the cache, keyed by path and time of change. Decode them on another thread, nearest slats first, and show `plate` until one is ready.
- **The wallpaper itself** is decoded and scaled once to the size of the output, on another thread. The slats start when the texture is ready, not before.
- **The slats** are one draw with the old and the new texture: `column = floor(x / 64)`, its progress is `ease_out_cubic((t - column / last * 420) / 380)`, and a pixel shows the new picture when its distance to the column's starting edge is below `progress * height`. After the last slat submit no more frames, and free the old texture.
- **Inks from a picture:** scale it to 64 by 36, sort the pixels into 15 bins of hue, weigh each by `saturation * (1 - |2 * lightness - 1|)`. Ink 1 is the heaviest bin. Ink 2 is the largest `weight * distance in hue` from it. Ink 3 is the lightest strong bin at least 18 degrees from both. Ink 4 is ink 3 at 90% lightness. Then set the lightness to 37, 47, 62 and 90%, and lift the saturation by 15%, between 45 and 92%. The accent is ink 1 at 42%. A picture in one hue gets neighbours 40 degrees away.
- `prefers-reduced-motion`, or `decor_ms = 0`: the picture is there at once.
- **Look up:** positions in `reference/geometry/wallpaper-menu.txt`, timings under `wallpaper menu` and `picture` in `motion.json`, pictures in `reference/screens/wallpaper-menu-day.png` and `reference/screens/wallpaper-picture-day.png` and the same with `-night`, behavior in `reference/src/11-wallpaper-apps.js`.

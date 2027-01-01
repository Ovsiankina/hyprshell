# The player in the wallpaper

David's idea and picture, 2026-12-30: the drive of a "loading" screen, set into the swirl. It shows what plays and takes no clicks. In the shell: `cd.rs` in both crates.

- **The paint makes room.** While there is a track, the largest window onto the paint parts (560 ms, SLOW) and closes again when the player is gone. The new edges have the usual round corners, 12px of plate lie between them and the case. The pattern does not move.
- **The case** is a square in `plate` with a line in `ink`. It has **one size on every wallpaper,** 296 a side as on slate, whatever the paint measures (David, 2026-12-30); only where the paint is narrower than that it is as wide as the paint.
- **The cover** is the track's own, cut round from its middle. It turns once in 9 seconds, clockwise, while the music plays, and stops where it is in a pause. It starts to turn when the arm has arrived, not before (David, 2026-12-30). Without a cover the disc is bare. A soft shade lies on it and does not turn.
- **The arm** is `well` with lines in `on-well`, as the disc. It goes **straight off the screen, without a bend** (David): to the right, or to the floor with the whole drawing turned over. In a pause it leaves the way it came (480 ms), and the hole of the disc is seen.
- **The next track:** the arm takes the disc out and comes back with the new one (480 ms each way), which then starts to turn (David, 2026-12-30). Only once a track has stayed for 1.2 s: who skips through several gets one change, at the end, and the old disc turns on until then. In a pause the arm is not there, and the disc is changed without it. A cover that comes late for the same track is no change. In the empty case its place and the pin are seen.
- **A screen on the arm** shows what the computer plays (David, 2026-12-30). It lies in the straight part, 10.5% of the case wide, and is as long as the arm lets it be: from the paint on, or from below the bend, to 6% before the edge of the monitor. None where that leaves less than 12%.
  - Bars of six cells, as on a meter: green, yellow, red, the three colors of the vitals at night. The louder the output is turned, the lower red begins (David, 2027-01-01): at 60% three green, two yellow, one red, at 20% none is red, at 100% three are. On the lock it is always as at 60%. This red is David's exception to "red means critical". The bass is on the left; to the floor all of it is turned with the arm, the bass at the bottom.
  - The glass is black. Unlit cells are a faint gray, so that its pixels can be seen; lit ones glow (David, 2026-12-30).
  - **Glitches** are blocks on the grid of the cells: some show another part of the picture, one is red, one is cyan. At most one in twelve seconds, about one in seventeen, 0.15 to 0.4 s long.
  - **A flat line** when nothing is heard, as when Spotify plays on the phone: it sends no sound here (David chose that over invented bars).
  - `cava` listens to the whole output, so a game or a video moves the bars too. Only while the music plays and the disc may turn.
- **Under the pointer** the arm, its screen too, is 70% clear (120 ms), and the hole of the disc is gone, so that the cover is seen (David, 2026-12-30). Anywhere over the case, on that monitor alone.
- **Slate:** 296 a side, as wide as the paint, its middle 280 above the floor; the arm goes straight down. On a low screen it takes at most 40% of the height.
- **The other four** have their place in `sheets.rs` (`cd`), in the design's 1920 x 1080. In `shelf`, `rails` and `corner` the arm comes from the right edge, in `pair` from the floor.
- **The lock** has it in its column, below the title, as slate has: the same case, the same height above the floor, the arm to the floor (David asked for it, 2026-12-30). The paint is wider there, so plate lies on both sides of the case. `[lock] media = false` leaves it out.
- **None** on the whole-screen swirl, on a picture and in the wallpaper menu.
- **It stands still** when the dots do: game mode, a fullscreen window, `still`, `decor_ms = 0`. With `screen` and `still` it is there at once.

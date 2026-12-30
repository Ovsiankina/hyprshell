# The player in the wallpaper

David's idea and picture, 2026-12-30: the drive of a "loading" screen, set into the swirl. It shows what plays and takes no clicks. In the shell: `cd.rs` in both crates.

- **The paint makes room.** While there is a track, the largest window onto the paint parts (560 ms, SLOW) and closes again when the player is gone. The new edges have the usual round corners, 12px of plate lie between them and the case. The pattern does not move.
- **The case** is a square in `plate` with a line in `ink`. It has **one size on every wallpaper,** 296 a side as on slate, whatever the paint measures (David, 2026-12-30); only where the paint is narrower than that it is as wide as the paint.
- **The cover** is the track's own, cut round from its middle. It turns once in 9 seconds, clockwise, while the music plays, and stops where it is in a pause. It starts to turn when the arm has arrived, not before (David, 2026-12-30). Without a cover the disc is bare. A soft shade lies on it and does not turn.
- **The arm** is `well` with lines in `on-well`, as the disc. It goes **straight off the screen, without a bend** (David): to the right, or to the floor with the whole drawing turned over. In a pause it leaves the way it came (480 ms), and the hole of the disc is seen.
- **The next track:** the arm takes the disc out and comes back with the new one (480 ms each way), which then starts to turn (David, 2026-12-30). Only once a track has stayed for 1.2 s: who skips through several gets one change, at the end, and the old disc turns on until then. In a pause the arm is not there, and the disc is changed without it. A cover that comes late for the same track is no change. In the empty case its place and the pin are seen.
- **Under the pointer** the arm is 70% clear (120 ms), so that the cover is seen (David, 2026-12-30). Anywhere over the case, on that monitor alone.
- **Slate:** 296 a side, as wide as the paint, its middle 280 above the floor; the arm goes straight down. On a low screen it takes at most 40% of the height.
- **The other four** have their place in `sheets.rs` (`cd`), in the design's 1920 x 1080. In `shelf`, `rails` and `corner` the arm comes from the right edge, in `pair` from the floor.
- **The lock** has it in its column, below the title, as slate has: the same case, the same height above the floor, the arm to the floor (David asked for it, 2026-12-30). The paint is wider there, so plate lies on both sides of the case. `[lock] media = false` leaves it out.
- **None** on the whole-screen swirl, on a picture and in the wallpaper menu.
- **It stands still** when the dots do: game mode, a fullscreen window, `still`, `decor_ms = 0`. With `screen` and `still` it is there at once.

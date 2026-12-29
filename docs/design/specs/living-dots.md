# The living dot field

The dot field behind the lockscreen and the wallpapers used to be a still picture. Now its dots duplicate and merge, very slowly. **The dots themselves never move.** This file describes the look and the motion, with exact values. It says nothing about how to plan or structure the work.

In the shell: `hyprshell-core/src/living.rs` is the motion, `hyprshell/src/living.rs` with `living.wgsl` draws it. The design's own code, `lava.js`, gave the numbers the tests hold the motion to.

All lengths are in **cells**: 1 = the pitch of the field, 40 px at 1920 × 1080. Color: `plate` on `ground`, as before.

## What happens

| | |
|---|---|
| **duplicate** | A twin slides out of a dot into the next free cell, **always diagonally**. The dot stays where it is. |
| **merge** | The same thing backwards: one of two joined dots slides into the other and is gone. |

Nothing else. No drifting, fading, breathing or change of size. Every dot has radius `0.41`, always.

- One duplicate or merge takes **28 to 36 s**, random, eased with `e(t) = 0.5 - cos(pi t) / 2`.
- Every **2.8 to 7.2 s**, random, a new one begins if fewer than **5** are running. The first one begins after 0.8 s.
- At the start the field is exactly the one in the design. It stays close to it: 22 to 27 dots for the wallpaper's field, which begins with 24.

## Game mode

**In game mode the dots do not move.** This holds whenever game mode is on, whatever is chosen in its menu.

- They stop at once, exactly where they are, even in the middle of a duplicate. They do not finish it and do not jump back.
- No timer runs and no frame is drawn for them. Frozen dots cost nothing.
- When game mode ends they go on from the same place. The time in between does not count.

The same stop applies while nobody can see them: the wallpaper is covered by a fullscreen window, the output is off, or that wallpaper is not the chosen one. With reduced motion the field is the still picture from the design.

## The rules

The field is read from the same strings as before: `.` empty, `o` dot, `\` joined down-right, `/` joined down-left. The center of cell (i, j) is `(i + 0.5, j + 0.5)`. A **link** is a join between two diagonal neighbours. A dot is *busy* while it takes part in a duplicate or merge.

**Which one begins.** Let `home` be the number of dots at the start. Duplicate if `count < home + random(-3, 3)`, else merge. If that one is not possible, try the other.

**Duplicate.** Pick at random among all dots that are not busy, whose group has fewer than 5 dots, and that have a possible cell. A group is all dots connected by links. A diagonal cell is possible when:
1. it is inside the field and empty, and
2. the two cells beside the path are empty too. From (i, j) to (i+1, j+1) these are (i+1, j) and (i, j+1). Otherwise the twin would brush against a neighbour. And
3. `random(0, 1) < weight(cell)`, where `weight = min(1, 0.7 * sum over the original dots of exp(-distance² / 1.1))`. This keeps the silhouette of the design.

The new cell belongs to the twin from the first moment. The two cells beside the path stay reserved until it has arrived. The twin starts at the center of the dot, linked to it, and that link stays.

**Merge.** Pick at random among all dots that have **exactly one link**, where neither dot is busy, where the two cells beside the path are empty, and where the dot is **not older** than the one it slides into. The original dots all have the same age. When it arrives, remove the dot and its link, and free its cell.

Two of these rules carry the look:
- **Exactly one link:** a neck is never cut. Cutting one leaves two spikes, which is what this rule is there to prevent. Dots without a link never join each other either.
- **Not older:** otherwise a dot could duplicate and then slide after its twin, which looks like a dot walking across the grid.

## The neck

Two linked dots at distance `d` are one smooth shape: both circles, and between them a neck cut out by two big circles, one on each side, that touch both dots. For half the thickness `w` of the neck, with `r = 0.41`:

```
u = min(1, d / 1.41421)              // 0 on top of each other, 1 in neighbouring cells
w = r - (r - 0.1) * u^4
R = min(30, (d²/4 + w² - r²) / max(1e-6, 2 (r - w)))     // radius of the side circles
h = sqrt(max(0, (r + R)² - d²/4))                        // their distance from the axis
```

The fourth power makes it elegant: for the first half of the way the shape is a plain pill, and only then does it get a waist. A constant `R` looks lumpy.

| d | w | R | h |
|---|---|---|---|
| 0.2 | 0.4099 | 30.0000 | 30.4098 |
| 0.4 | 0.4080 | 9.6716 | 10.0797 |
| 0.6 | 0.4000 | 4.0753 | 4.4753 |
| 0.8 | 0.3783 | 2.1260 | 2.5043 |
| 1 | 0.3325 | 1.2417 | 1.5742 |
| 1.2 | 0.2493 | 0.7904 | 1.0397 |
| 1.41 | 0.1000 | 0.5515 | 0.6515 |

When `d < 0.001`, skip the link and draw one circle.

Where two necks leave the same dot, the sharp corner between them is rounded with a smooth minimum of width `0.22`. It is weighted by the angle between the two edges, so that dots do not swell where both shapes share an edge. This is in the shader.

## In the shell

- The dots go on with the paint's own timer, `[swirl] fps` (24, half of it in `screen`), so they cost no frame of their own. The time that passed while they stood still is dropped.
- Reduced motion is `[swirl] mode = "still"` or `[motion] decor_ms = 0`: the field is the still picture of the design.
- A picture in the column has the dots beside it, so it has the paint's timer too. A picture over the whole screen still costs nothing.
- Each field has its own random seed, so two monitors do not move in step.
- The lock is another process: the shell marks game mode with the file `.hyprshell.game` beside Hyprland's sockets, and the lock watches it.
- On the lockscreen no dot shows in the 3px slit between two plates.
- The small previews in the wallpaper menu stay still.

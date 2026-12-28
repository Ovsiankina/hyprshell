# hyprshell lockscreen: what it does and how to get the effects

This file describes the look and the motion, with exact values. It says nothing about how to plan, structure or order the work.

- `lockscreen.html`: the working lockscreen, in one file. Open it in a browser.
- `lock-unlock.mp4`: locking, typing 1234, unlocking, at real speed, 60 fps.
- `source/`: the readable code behind the page (`lock.js`, `lock.css`, `lock-motion.css`, `shapes.js`) and `geometry.txt`, the position of every part at 1920 × 1080.
- `shapes/`: the 20 password shapes as SVG.
- `screens/`: day, night and wrong password.

Names such as `ground`, `plate`, `ink`, `accent-fill`, `swirl-3` are tokens of the design system. Lengths are logical pixels at 1920 × 1080. `W` and `H` are the size of the screen.

Easings:

| name | curve | used for |
|---|---|---|
| FAST | `cubic-bezier(.12, .8, .2, 1)` | things you use, arriving |
| SLOW | `cubic-bezier(.35, .55, .2, 1)` | swirl and frame, arriving |
| SHUT | `cubic-bezier(.5, 0, .6, 1)` | swirl and frame, leaving |
| OUT | `cubic-bezier(.5, 0, .9, .5)` | plates, leaving |

## What is on screen

- **Ground:** the whole screen in `ground`.
- **Column:** from `x = 0.09 W`, `0.34 W` wide, full height, in `plate`. It holds a swirl on top (9.6% of the height), a 56px gap with the title `locked` on the right, and a swirl down to the floor. A 20px rail runs on each side: the left one ends 18% above the floor, the right one starts 38px below the ceiling.
- **Top right:** date, uptime, the dot clock, four readings with heartbeats. All start 44px right of the right rail.
- **Three plates** hang off the right rail, 3px apart, each shorter than the one above: password (880 wide), player (836), day/night button (280).
- **Dot field** behind the plates, **emblem** at the bottom right.

There is no user name, keyboard layout, notification or power button.

## 1. The screen fills with dots

The ground does not fade or slide in. It is a grid of dots that grow until they merge into a flat sheet, in a diagonal sweep from the bottom left corner to the top right corner. It takes 640 ms.

- **Grid:** square cells, pitch `P = H / 72` (15px at 1080p), anchored in the bottom left corner. One dot in the center of each cell, in `ground`.
- **Delay:** a cell in column `i`, row `j` (row 0 at the bottom) belongs to diagonal `s = i + j`. Its dot starts at `400 ms * s / last`, where `last` is the top right diagonal. The sweep is linear.
- **Growth:** each dot takes 240 ms. With `a` from 0 to 1 over that time, the radius is:

| a | radius | what you see |
|---|---|---|
| 0 to 0.30 | `0.41 P * (1 - (1 - a/0.30)²)` | the dot pops up |
| 0.30 to 0.62 | `0.41 P` | it stands still: the clock font look |
| 0.62 to 1 | `0.41 P + 0.32 P * ((a - 0.62) / 0.38)^1.6` | it swells and melts into its neighbours |

The pause in the middle is what makes it read as dots and not as a blurry wipe. The final radius, `0.73 P`, is just over half the diagonal of a cell, so no gap is left.

As a fragment shader on one full screen quad:

```wgsl
struct Dots {
    ground: vec4f,
    size: vec2f,   // of the output, in the same unit as the pixel position
    t_ms: f32,     // since the lock started
    pad: f32,
}
@group(0) @binding(0) var<uniform> u: Dots;

fn dot_radius(a: f32) -> f32 {              // in pitches
    if (a <= 0.0) { return 0.0; }
    if (a < 0.30) { let q = 1.0 - a / 0.30; return 0.41 * (1.0 - q * q); }
    if (a < 0.62) { return 0.41; }
    return 0.41 + 0.32 * pow((min(a, 1.0) - 0.62) / 0.38, 1.6);
}

@fragment
fn fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let pitch = u.size.y / 72.0;
    let p = vec2f(pos.x, u.size.y - pos.y) / pitch;   // origin bottom left, 1 unit = 1 cell
    let last = ceil(u.size.x / pitch) + 72.0 - 2.0;
    var cover = 0.0;
    // a dot grows past its own cell, so look at the neighbours too
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let cell = floor(p) + vec2f(f32(x), f32(y));
            let a = (u.t_ms - 400.0 * (cell.x + cell.y) / last) / 240.0;
            let r = dot_radius(a);
            let d = distance(p, cell + 0.5);
            if (r > 0.0) { cover = max(cover, clamp((r - d) * pitch + 0.5, 0.0, 1.0)); }
        }
    }
    let alpha = u.ground.a * cover;
    return vec4f(u.ground.rgb * alpha, alpha);        // premultiplied
}
```

**What shows between the dots.** A session lock surface cannot show the live desktop. To get the effect, take a still of each output just before locking, lock, and draw the dots over that still on the lock surface. The session is then already locked when the first dot appears. The still only needs to exist in memory until the sheet is flat.

## 2. Everything else arrives behind the dots

Times count from the start of the lock. Keys count from 0 ms, before the field is visible.

| part | starts | lasts | motion | easing |
|---|---|---|---|---|
| column | 320 | 420 | falls from `-100%` of its height | SLOW |
| password plate | 380 | 140 | slides out from under the right rail, from `-100%` of its width | FAST |
| player plate | 400 | 140 | same | FAST |
| day/night plate | 420 | 140 | same | FAST |
| date, clock, readings | 440 | 90 each, 16 apart | fade in and drop 14px | FAST |
| what is on the plates | from about 430 | 90 each, 16 apart | fade in and drop 14px | FAST |
| dot field | 560 | 420 | fade in | plain |
| emblem | 560 | about 1000 | its usual glitch | |
| top swirl | 640 | 460 | uncovered from top to bottom | SLOW |
| bottom swirl | 650 | 620 | uncovered from bottom to top | SLOW |

- The plates are clipped at the rail, so they come out from under it and never cross the column.
- The swirls are uncovered by a moving clip. The paint itself does not move or stretch with it.
- The clock and the plates are in place at about 0.65 s, the swirls at about 1.3 s.

## 3. Letters become shapes

- **One shape per letter,** 40px, 48px from one to the next, all in `accent-fill`. No second color, no outline.
- **Random:** picked at the key press, unrelated to the key, and never one of the last eight. The view only needs the names of the shapes, not the letters.
- **13 fit.** After that the row shifts left by 48px per letter, at once.
- **Caret:** a 3 × 38px bar in `accent` after the last shape. It jumps, it does not slide or blink.

**Arrival, 200 ms, on the spot.** The same shape is drawn three times: in `glitch-red` moved left, in `glitch-cyan` moved right, and in its own color on top. All three are cut to one horizontal band. The frames are held, not blended:

| from | red | cyan | cut from the top | cut from the bottom |
|---|---|---|---|---|
| 0 ms | -9px | +8px | 10% | 58% |
| 52 ms | -6px | +7px | 34% | 0 |
| 100 ms | -4px | +4px | 0 | 0 |
| 152 ms | -2px | +2px | 0 | 0 |
| 200 ms | none | none | 0 | 0 |

**While the password is checked,** the shapes shiver in a 420 ms loop, uncut: red -2 and cyan +2, at 139 ms red +2 and cyan -3, at 277 ms red -3 and cyan +1.

**Leaving, 120 ms,** three held frames, then nothing:

| from | red | cyan | cut from the top | cut from the bottom |
|---|---|---|---|---|
| 0 ms | -6px | +6px | 0 | 38% |
| 41 ms | +9px | -9px | 52% | 12% |
| 80 ms | -12px | +12px | 22% | 66% |

They break up where they stand, even while the plate slides away: draw them in a layer the plate does not move. Backspace removes a shape at once, without the effect.

## 4. The paint reacts

The swirl has a phase that advances with time. An impulse `boost` speeds it up and fades by itself:

```
phase += dt * 0.32 * (1 + boost)
boost *= exp(-2.6 * dt)          // dt in seconds
```

- a letter typed sets `boost = 3`
- a wrong password sets `boost = -14`, so the paint runs backwards for a moment
- the right password sets `boost = 16`

The two swirls of the column are one picture seen through two windows. They share the origin, the seed and the impulse.

## 5. Wrong password

All at once, and nothing on the plate moves:

- the shapes break up as above
- the paint runs backwards
- the emblem breaks up and arrives again with its glitch
- a caption on `swirl-3` appears 10px above the password plate: `wrong password, 2 tries left`

It goes away with the next letter. When too many tries were made, the same caption counts down and the field takes nothing until it ends. `caps lock is on` is a second caption beside it.

## 6. Unlocking

| part | starts | lasts | motion | easing |
|---|---|---|---|---|
| shapes | 0 | 120 | break up on the spot | |
| emblem | 0 | 100 | breaks up on the spot | |
| clock, date, readings, dot field | 0 | 80 | fade out | plain |
| plates | 0 | 100 | slide back under the rail, to `-130%` of their width | OUT |
| ground | 0 | 140 | its left and right edges close in until it is as wide as the column | SHUT |
| top swirl | 0 | 220 | covered from bottom to top | SHUT |
| bottom swirl | 0 | 300 | covered from top to bottom | SHUT |
| column, with the ground behind it | 200 | 300 | leaves through the top, to `-101%` | SHUT |

- The desktop is uncovered after 140 ms and everything is gone after 500 ms.
- The ground has to leave together with the column. If it stays, a cream strip covers the desktop and then pops away.
- If the unlock comes while something is still arriving, it leaves from where it is. Dots that are not full yet stop growing.
- A lock surface cannot show the live desktop, so this exit is drawn on an ordinary overlay surface without input: put the last frame of the lock on it, unlock, then play the exit there.

## 7. Day and night button

One button with the `contrast` icon, on the third plate. It names the mode it brings: `night mode` by day, `day mode` by night. All colors change in the same frame, without a fade. The plate keeps its width, the typed letters stay, and the keyboard stays with the field.

## 8. Reduced motion

The ground is flat at once, every part is in place at once, the shapes appear whole and the paint stands still.

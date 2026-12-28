# Slate: the design of hyprshell

This folder is the finished design for the shell in this project, exported from the browser prototype. The target is the stack this project already has: Rust, iced 0.14, `iced_exwlshell`, wgpu. David decided that and it was re-checked on 2026-12-28. Do not propose another toolkit.

## Read in this order

1. `DESIGN.md`: the rules of the look and of the motion.
2. `PORTING.md`: what iced can and cannot do, and what each part of the design turns into.
3. `PLAN.md`: the order of work and when each step is done.
4. `specs/<surface>.md`: only the one you are building.

Do not load everything at once. The screenshots and `reference/index.html` are not unpacked: `SETUP.md` says how to fetch them. The prototype is large; open it in a browser, do not read it.

## Where to look things up

| You need | Look in |
| --- | --- |
| a color, size or font size | `starter/theme.rs`, or `tokens/tokens.json` with the reason for each. `well`, `on-well`, `on-well-2` and the type style `code` came later and are only in `tokens.json` |
| where a part sits, its size, fill, radius, font | `reference/geometry/<surface>.txt`, measured at 1920 x 1080 |
| how a part arrives or leaves | `motion.json`: part, duration, delay, easing, from, to |
| how it should look | `reference/screens/<surface>-day.png` and `-night.png` |
| how it behaves in a corner case | `reference/src/`, the prototype's source. Behavior only: do not translate its structure |
| config keys | `tokens/slate.toml` |

Lines such as `HyprSlate.bar(el, { … })` in the specs are the prototype's calls. Read them as the list of data a view needs.

## Rules that are easy to break

- **Controls are fast, decoration is slow.** A control takes input from the first frame. Only swirls, frames, titles and marks take their time.
- **Interrupting never jumps.** Close a surface halfway through opening and it turns around from what is on screen. `starter/motion.rs` does this. Do not use a tween that restarts from its first value.
- **Cells in the bar never animate.** The bar leaves in 60 ms.
- **Do not animate a control unless David asks.** The previews in run are the one exception so far.
- **Attached parts pass behind the frame that holds them.** Draw the frame last.
- **Every corner is an ellipse,** except the small square family with radius 4.
- **Every header is Slate Grid, in `ink`.** Text nobody needs in order to act is Slate Dots. Everything else is Gemunu Libre.
- **Red means critical load or battery,** the last battery warning included. Nothing else is red, except the 0.2 s glitch of an arriving mark or password shape. A wrong password is `swirl-3`.
- **Never write a literal color.** The user can change the inks, the text and the accent at run time.
- Lowercase everywhere.
- **The session is locked before the first dot of the lockscreen is drawn,** and only PAM opens it. What shows between the dots is a still, never the live desktop. No effect may delay the lock, no crash may lift it. What was typed never reaches a log or the view.

## Working here

- The repo's own rules stand: view-model diffing, one surface per output per role, no polling, config as the only source of truth.
- The swirl breaks "idle means zero work" on purpose. Keep it to visible windows and to its own timer, and make `still` cost nothing.
- Compare with the reference at the same size: screenshot your surface at 1920 x 1080, put it beside the PNG, and check positions against the geometry file. A difference over 1px in a control is a bug.
- The simulated data in the reference (devices, processes, notifications, weather, chats, pictures) is invented. Never ship it as a fallback.
- No Wayland session on this machine? Build and unit-test what you can, then hand David a short list of things to look at on his desktop. Never say something looks right unless you saw it on a screen.
- When something here cannot be done in iced, say so and propose the nearest thing. Do not quietly change the design.
- Not decided yet: which assistant answers in ask, and what three of the buttons in David's old game overlay did. Ask him.

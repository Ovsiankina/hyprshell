# keyboard

A keyboard on the screen, for a hand on the mouse or a finger on the glass. It rises from behind the bar and the windows move up.

`HyprSlate.keyboard(el, { root, layout, onType(text), onKey(name, modifiers), onClose })` returns `{ layout(name), hold(modifier), press(key) }`. Layouts so far: `ch fr` and `us`.

- **Letters are Gemunu Libre, keys with a name are lettering.** A key is 48px high with a `cell` corner. The third sign of a key stands small in its corner.
- **The keys show what they will type.** Press shift and every key changes in the same frame. The same goes for alt gr, caps and fn.
- **Modifiers:** a tap holds it for one key, a second tap locks it, a third lets go. Held is a ring, locked is filled.
- **Dead keys** of Swiss French work: `^` then `o` gives `ô`. The waiting key stays lit.
- **Holding** a key repeats after 380 ms, 29 times a second.
- It goes to whatever has the focus and never takes the focus itself.
- The layout stands on the space bar and follows the one in the bar.
- **Motion:** 110 ms up, 70 ms down, like Levels. The keys themselves do not move.

## In the shell

- **Typing:** `zwp_virtual_keyboard_v1` with the xkb keymap of the current layout. Send key codes and modifier states, not text. Then dead keys, shortcuts and games work as with a real keyboard, and the compose step stays with the program.
- **The letters on the keys** come from the same keymap through xkbcommon: one state for each combination of modifiers. Never keep a table of layouts by hand. The two in the preview are only for the preview.
- **Surface:** `overlay`, anchored to the bottom above the bar, no keyboard, exclusive zone of its own height. Hyprland then moves the windows.
- **By itself:** it comes up when a field gets the focus through touch, and in tablet mode. `zwp_input_method_v2` says when a field is active. A click with the mouse never opens it.
- No layer surface shows above the lockscreen. The lock draws the same view in its own surface.
- **Look up:** positions in `reference/geometry/keyboard.txt`, timings under `keyboard` in `motion.json`, pictures in `reference/screens/keyboard-day.png` and the same with `-night`, behavior in `reference/src/13-permission-keyboard.js`.

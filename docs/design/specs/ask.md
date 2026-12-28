# ask

The left side panel is the slate menu's layout: swirl column on the left, plates attached to its right.

`HyprSlate.askPanel(el, { root, vitals, notes, onClose })` returns `{ say(text), focus() }`.

- It mirrors ControlPanel exactly. Title left, cross right, plates are `.hs-plate--r`.
- Call `focus()` right after opening, so you can type at once. The empty field says `ask anything` in dots. `send` shows up with the first letter; enter works too.
- While an answer is on its way its place says `loading` in dots.
- Your messages sit on `swirl-2`, right-aligned. Answers are plain text on `ground`, no bubble.
- The antenna mark fills the thread until the first message. It arrives datamoshed, see Marks.
- The answers in the preview are canned and read the simulated sensors. The consumer connects the assistant.

## In the shell

- **Surface:** `overlay`, anchored left, top and bottom, 440px wide, exclusive keyboard while open.
- **Open question for David:** which assistant answers, and how it is called. Build the panel against a trait with a canned backend first. Never send window titles, notifications or sensor values anywhere without a setting that is off by default.
- **Done when:** typing works at once, `loading` shows while a reply is pending, a reply can arrive in pieces, and closing the panel cancels nothing.

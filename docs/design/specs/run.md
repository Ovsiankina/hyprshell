# run

The launcher hangs from the top centre of the screen: a search field between two swirl windows, five workspaces under it. While you type, the workspaces step aside and only the matches show.

`HyprSlate.run(el, { root, windows, active, count, onWorkspace, onRun, onClose })` returns `{ ready(), setActive(n), type(text) }`.

- Call `ready()` right after opening. It focuses the field, so the first key you press already counts, and selects your last search so that typing replaces it.
- The empty field says `run anything` in dots. What it takes (app, command, sum or search) is in its `aria-label`.
- **Workspaces:** five previews, the active one outlined in `accent`. Beyond 5 the row moves so the active one stays in it. Tab or ←/→ chooses, enter goes there. An empty workspace shows its number as ghost dots.
- **Matches** replace the row and cascade in once, then follow your typing with no animation. Up to five apps, then the text as a command and as a web search. A sum such as `12*(3+4.5)` puts its result first. Clear the field and the workspaces come back.
- The letters that matched are underlined. The first match is selected. ↑/↓ or ctrl+j/k moves, enter opens.
- **Tiles** hold the app's own icon in the shell. The previews use its first letter.
- **The previews are animated, the one exception among controls.** Each cell drops in 60 ms after the one before, its windows slide in from the side they are tiled on, then the icon pops. Choosing one slides the ring over and pulls its windows apart. Typing folds the row away in 0.2 s while the matches are already there, clearing the field plays it again. A click counts from the first frame.
- In the shell the previews are live: a screencopy per window at about 10 fps, only while run is open.

## In the shell

- **Surface:** `overlay`, anchored top, 1040px wide, exclusive keyboard while open, input region the visible plates. One surface, on the focused monitor.
- **Apps:** `.desktop` files, indexed at start and on change. **Windows:** `j/clients` when it opens. **Previews:** `ext-image-copy-capture-v1` with a toplevel source, about 10 fps, only while open. Start with the flat tiles of the reference and add live pictures last.
- **Done when:** the first key pressed after the bind lands in the field, five previews show, typing hides them, enter opens the first match, and closing it stops every capture.

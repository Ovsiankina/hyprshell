# bar

The bottom bar is a 32px strip of the sheet with small square cells that never move. Between them, two low windows look onto the swirl.

`HyprSlate.bar(el, { vitals, show, root, title, path, media, weather, pacman, aur, notes, active, occupied, count, onWorkspace, onStatus })` returns `{ title(app, path), count(n, urgent), pick(workspace) }`.

- **Order:** focused window, what is playing, vitals; workspaces in the exact centre of the screen; clock, weather; updates and status at the far right.
- **Every cell is the same shape:** `cell-height` tall, `cell` radius, `ground` on `plate`, `bar` text. Never a taller cell, never an elliptical corner here.
- The focused window has no cell. Its app's name is lettering in ink, the rest plain text, and it truncates first. With nothing focused it reads `desktop`.
- **Sheet and swirl are decoration.** The windows sit flush with the bottom edge and round off at the top, like the strip in the options menu upside down. They fill whatever space the cells leave, and nothing is written on them.
- **Opening:** the cells are there in the first frame, with no animation. The sheet rises behind them in 0.4 s, then the swirl opens outward over 0.9 s.
- **Changing workspace** sends a surge through both windows: the paint speeds up for half a second and settles. `surge()` does the same for your own events.
- **Nothing in the bar opens run or ask.** Those are keys. Only the vitals (readout), the workspaces and the status cell (control menu) answer the pointer.
- **Updates** are two counts, pacman and aur, cut by a line. Never a sum. Sources: `checkupdates | wc -l` and `yay -Qua | wc -l`.
- **Recording** adds a `swirl-3` cell with a camera and the time. A click stops it. It is the only cell that comes and goes.
- **The count beside the bell** is the number of notifications: `swirl-2`, or `swirl-3` when one is urgent.
- Hiding is the fastest motion in the shell: cells gone at once, sheet and swirl gone in 60 ms.

## In the shell

- **Surface:** `top`, anchored bottom, left and right, 32px high, exclusive zone 32, no keyboard. Input region: the vitals, workspaces, recording and status cells.
- **Window name:** `activewindow` and `activewindowv2` on socket2. **Workspaces:** `j/workspaces` once, then `workspacev2`, `createworkspacev2`, `destroyworkspacev2`; per monitor. A click sends `dispatch workspace N`.
- **Vitals:** `/proc/stat` for cpu, NVML for gpu, sysfs for battery. Sample once per second and only while the bar is mapped. The readout above a cell is a second small surface or a popup, never a taller bar.
- **Media:** MPRIS over D-Bus. **Updates:** `checkupdates` and `yay -Qua` on a long timer, never at start. **Clock:** the minute tick the shell already has.
- **Done when:** the cells are in the first frame, hiding takes 60 ms, 90% cpu turns the cell red, and with `swirl = still` the only things that still submit frames are the vitals' traces, 15 times per second in the prototype, and the minute tick.

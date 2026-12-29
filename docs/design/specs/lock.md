# lock

The lockscreen. The sheet closes over the whole desktop and leaves a clock, the readings of the machine, a player, one field for the password and a button for day or night.

`HyprSlate.lock(el, { root, uptime, vitals, show, media, field, mode, check(text, done), onUnlock, onMedia, onMode })` returns `{ open(), close(), isOpen(), focus(), media(track), say(text) }`. Types are in `index.d.ts`. Without `check` it uses a simulated one: four letters or more open it, the third miss makes you wait 20 seconds. Nothing typed is kept.

- **Composition:** the slate menu at full size. The swirl column starts at 9% of the width and takes 34%. Its left rail ends before the floor, its right rail starts below the ceiling. Everything you read or use is on its right, on one line 44px from the rail. Where the two windows of the column face the title they are cut, `slash` above and `two` below, see `specs/swirl.md`.
- **Clock:** the dot digits, in `ink`. They change at once. The dot pitch is 2.6% of the height, so the clock grows with the monitor. The date is a `title`, the uptime faces it.
- **System info:** four readings as wide as the clock, each with its name, its value, a heartbeat and one fact. Levels are those of the bar (`vitals.md`): they color the heartbeat alone, and only from 95% on (battery 5%) the cell is `on-red` on `red`. No battery: replace `bat` with `temp`. Below them each **fan** is a line in their columns, name and speed as in the system overlay (David, 2026-12-30).
- **Password:** every letter becomes a **shape**, see Shapes. Which one is random and unrelated to the key. About 13 fit, then the oldest leave on the left. The plate holds the field and `unlock`, nothing else: no user name, no keyboard layout.
- **The field is always listening.** The first key counts, wherever the pointer or the focus is. Clicking the player gives the keyboard back. Enter unlocks, `esc` and `ctrl u` empty the field.
- **Checking:** the shapes stay and shiver in red and cyan until the answer comes. You can type the next try without waiting for it.
- **Wrong:** a caption on `swirl-3` above the plate says so, with the tries left when they are known. The shapes break up, the emblem loses its picture and finds it again, and the paint runs backwards for a moment. Nothing on the plate moves.
- **Too many tries:** the caption counts down and the field takes nothing until it is over. `caps lock is on` is a second caption beside it.
- **Player:** cover, title, artist, position on the dots, previous, pause, next. Without a cover it shows a small piece of paint that moves while the music plays. No music, no plate. The turning cover in the column is `cd.md`.
- **Day or night:** the third plate, below the player, is one button with the `contrast` icon. Its label names the mode it brings. The whole screen changes in one frame, what you typed stays, and the field keeps the keyboard.
- **The paint answers.** Each key pushes the swirl a little. It says how much you type, never what.
- **Opening:** the ground comes in as dots on an even grid, like the digits of the clock: 72 rows on any screen, 15px apart at 1080p. The first diagonal starts in the bottom left corner, the last one 400 ms later in the top right. Each dot takes 240 ms: it grows to 82% of the pitch, stands still, then grows until it touches its neighbours and the sheet is flat. Plates and clock follow the dots and are complete by 0.65 s, column and swirl by 1.3 s. Typing counts from the first moment, before anything is on screen. **Unlocking:** the ground closes up behind the column in 140 ms and the desktop is usable, then the swirl shuts and the column leaves, taking the ground with it.
- **Second monitor:** `field: false` gives the same screen without the password plate, the day/night button and the emblem.
- **Jokes** (David, 2026-12-29): below the last plate, on the line of everything that is read, runs the log of a machine that does not exist, in the look of the wallpaper's feed (`feed.md`). It ends before the emblem and has as many lines as fit. The text is `hyprshell/assets/lock-feed.txt`: a line is a line, an empty line ends a block. A block is said in order, the blocks are shuffled, and none comes twice before all have come. Nothing in it is true, and nothing in it may look like a word of the lock itself. It stands still in game mode and while the monitors are off.
- It shows no notifications, and nothing on it can shut the machine down.

## In the shell

- **`ext-session-lock-v1`, not a layer.** The compositor then hides the desktop by itself, and keeps it hidden if the locker crashes. `iced_sessionlock` 0.15.0 is built for iced 0.14, from the same repository as `iced_exwlshell`. Not tried yet.
- **A program of its own,** `hyprshell-lock`, started by `hyprshellctl lock`. A crash of the shell must never touch the lock. Set `misc:allow_session_lock_restore` in Hyprland, so that a new locker can take over from one that died.
- **Lock first, then draw the dots.** The desktop you see between the dots is a still: take one frame of each output with screencopy, lock, and draw the dots over that picture on the lock surface. Never delay the lock for the effect. Keep the still in memory only and drop it when the sheet is flat. No still within 50 ms: lock on plain ground.
- **Dots** are one fragment shader on the ground quad: cell from the pixel, delay from the diagonal of the cell, radius from the curve in `motion.json`. No list of dots.
- **Unlock first, play after.** The exit shows the desktop through the lock, which a lock surface cannot do. So the running shell maps an `overlay` surface without input that draws the last frame, the locker unlocks, and the exit plays there. If the shell does not answer within one frame, unlock without an exit.
- **PAM** runs on its own thread, with its own file in `/etc/pam.d`. A wrong password takes about 2 s to come back, which is why typing ahead matters. `pam_faillock` allows 3 tries and then waits 10 minutes unless `faillock.conf` says otherwise: read the numbers, never write them in the shell. If they cannot be read, say only `wrong password`.
- **The password** lives in one buffer that is wiped after every try. Never in a log, never in the view state. The view only knows how many letters there are and which random shapes it drew.
- **Lock before sleep:** listen to logind's `Lock` and `PrepareForSleep`, and hold a delay inhibitor until the lock surfaces are drawn.
- **Player** over MPRIS, cover from `mpris:artUrl`. Read local files only, and never fetch a cover while locked.
- **Load:** this is the largest swirl in the system. Stop it when the screen turns off, and honour `still`.
- **Look up:** positions in `reference/geometry/lock.txt`, timings under `lock` and `shape` in `motion.json`, pictures in `reference/screens/lock-*.png`, behavior in `reference/src/9-lock.js`.

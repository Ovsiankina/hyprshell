# Review of hyprshell, 2026-12-28

Every step of `docs/design/PLAN.md` (0 to 8) is built and merged on `master`.
Nothing was pushed and no remote exists. This file is for David's one overall
review: what to try, what was decided for him, and what nobody has seen yet.

## State

- 665 tests pass (652 in the core, 13 in the binaries); the release build has no warnings.
- Every surface was opened on a test bench (a nested Hyprland, headless
  1920 x 1080 output) and looked at beside its reference picture.
- **Nothing has run on the real monitors, the real session bus, a real
  keyboard or a real bind since the first steps.** Quickshell was never touched.
- The square analog clock of the proof of concept is deleted.

## Try it

1. `cargo install --path hyprshell && cargo install --path hyprshellctl`
2. Add the layer rule and the binds from `docs/binds.md`, sections 1 and 2.
3. Start `hyprshell`. Two bars lie at the bottom until Quickshell's bar is
   turned off (`docs/binds.md`, section 3, in that order).
4. Try each command: `hyprshellctl run | ask | control | game | quit | snip | record | wallpaper | toggle | reload`.
5. Read the first list below before pressing enter on anything in the quit menu.

## Look at these first: they act on the real machine and were never run for real

- **Quit menu:** lock, sleep, log out, restart, shut down were only ever logged.
  Lock and sleep end in hypridle's `lock_cmd`: Quickshell's lock until
  `docs/binds.md` section 5 is done.
- **Run:** no app, command or web search was ever started for real.
- **Game menu, system panel:** terminate, kill, send and nice were only tried on
  a `sleep` started for the test. Send and nice act at once, without asking.
- **Control menu:** light, volume, wifi, bluetooth, night light and awake were
  only written to stand-in programs. A wrong wifi password leaves a saved
  profile behind; press `forget` to be asked again.
- **Ask:** no real Ollama has answered. None runs on this machine.
- **The lock:** `hyprshell lock` has never asked PAM for anything, and has
  never locked the real session. Read the next section before the first try.

## The lock: try it yourself, in this order

Everything below was seen in the nested compositor with a test build that
takes the word `slate` in place of the password. The real check (PAM) is yours
alone to run: three wrong passwords lock the account for ten minutes
(pam_faillock), for `sudo` and the login too. `faillock --user $USER` shows
the count, `faillock --user $USER --reset` clears it.

**The way back, before anything.** If the lock does not take the password, or
its process dies, the session stays locked. Pick one:

- In a terminal, before you lock:
  `sleep 60; pkill -x hyprshell-lock; sleep 1; hyprctl eval 'hl.clear_crashed_lockscreen()'`.
  After a minute the lock is ended and the session opened, whatever happened.
- Or a second TTY where you are logged in already (Ctrl+Alt+F3):
  `pkill -x hyprshell-lock; hyprctl --instance 0 eval 'hl.clear_crashed_lockscreen()'`,
  then Ctrl+Alt+F1 (or the number Hyprland's dark screen names).

Then:

1. `cargo install --path hyprshell && cargo install --path hyprshellctl`.
   `ls /etc/pam.d/hyprlock` must show a file; `faillock --user $USER` must
   show no failures.
2. Start the timer of the way back in one terminal, and in another:
   `hyprshell lock 2>&1 | tee /tmp/lock.log`. Both monitors must be covered.
3. Type the right password once, with care, and enter. It must open.
   **If it says `wrong password` for the right one, stop:** do not try again,
   wait for the timer, and look at `/tmp/lock.log`. `could not check the
   password` means PAM itself failed (the log names PAM's error); whether
   that counted as a miss, `faillock --user $USER` says.
4. In the log: `the compositor says locked, N ms after the start`. It was
   always 5000 on the bench, because one of its outputs draws no frame. With
   both monitors on it should be well under a second. Enter does nothing
   before that line; letters are kept.
5. Lock again, type one wrong password, on purpose and only one. The caption
   must say `wrong password, 2 tries left`. Then the right one: it opens, and
   `faillock --user $USER` is empty again.
6. While locked: caps lock (a caption must say `caps lock is on`: **this one
   was never seen**, the bench cannot press that key), Escape (clears the
   field), a click on `night mode` and back (the shell follows when you are
   back in), a click on `unlock`.
6a. The look, with music playing in any player: the player's plate must show
   title, artist, cover (or a piece of paint), and its three controls and the
   seek line must act on the player. Stop the player and lock again: the plate
   must be gone and the password plate must hang right above `night mode`.
   The readings must be cpu, gpu and mem, with heartbeats that move.
6b. The motion, beside `docs/design/lock/lock-unlock.mp4`: dots from the
   bottom left, the column falls, the plates come out from under the rail, the
   swirls are uncovered last; letters land torn in red and cyan; a wrong word
   breaks them up; the right one closes the ground in to the column and both
   leave through the top. On the bench this was within two frames of the
   video. Say if the start feels late on the real monitors: the first frame
   takes longer there than on a headless output.
6c. Leave it locked until the monitors go off (or `sleep 5; hyprctl dispatch
   'hl.dsp.dpms({ action = "off" })'`), wait two minutes, come back: the clock
   must be right at once, the paint and the heartbeats may stand for up to a
   minute if no key or pointer woke the monitors.
7. `hyprshell lock` twice, the second from the timer's terminal with
   `sleep 3; hyprshell lock`: the second one must do nothing.
8. Turn a monitor off and on while locked, or pull its cable: the lock must
   be on it when it is back, and nothing of the desktop may show meanwhile.
9. `hyprshellctl lock`: the same lock.
10. Now `docs/binds.md`, section 5: hypridle, `loginctl lock-session`, the quit
    menu, suspend.

Do not try three wrong passwords unless you want the ten minutes: the caption
then counts them down (`too many tries. again in 9:59`), read from faillock's
own record. If a fingerprint reader is in the PAM stack: nothing on screen
asks for the finger; PAM waits for it after enter. Say if you want it shown.

## Open decisions for David

- **Weather:** off until `[weather] place` is set. It then sends the place to
  wttr.in over plain http every 30 minutes. wttr.in itself was never asked.
- **The three unknown buttons of the old game overlay:** not built.
- **Quickshell functions with no place in this design:** lock screen, polkit
  agent, clipboard history, emoji, OCR, tray, volume popup and more. The table
  is in `docs/binds.md`, section 4. Quickshell must stay until they are
  replaced.
- **Slate Grid on fractional x:** vertical strokes have a grey column on both
  sides at 30px, as in the browser. Whole pixels need other font metrics.
- **`agenda.toml` and `game.toml`** are written next to the config. If that
  folder is the stowed dotfiles repo, they land in it.

## Decided by the main session

- **Notifications:** the shell asks for the name `org.freedesktop.Notifications`
  and never takes it from another daemon. Cost if wrong: one flag.
- **Ask:** a local Ollama, and the two questions about the machine are answered
  by the shell itself, so nothing about the machine leaves it.
- **Side panels have no bottom margin:** the spec's 32px left a hole above the bar.
- **The `no_anim` layer rule and the binds are documented, not injected.**
- **The wallpaper mode is state, not config:** a restart forgets it.
- **Review findings:** the ten that could harm data or a session, or that David
  would meet every day, were fixed; six minor ones were left (last section).

## The last three pieces of work

### The old clock is gone

- A config that still has a `[clock]` section is now rejected (unknown keys are
  errors). `~/.config/hyprshell/` does not exist on this machine, so nothing of
  David's is affected.
- The `configreloaded` event and the three Hyprland options only the clock read
  are gone with it.

### The bar's readout, status cell and weather

- **Esc does not close a pinned readout,** against the spec: the bar has no
  keyboard, and taking it would take the keys from the focused window. A click
  on the cell, on another cell or on a workspace unpins it.
- **The readout does not animate:** `motion.json` has no entry for it; the
  prototype slides it in over 110 ms.
- **"Threads busy"** counts threads at 50% load or more. The design does not say.
- **Icons:** full ink when connected or on, faint when not. The wired icon
  stands for any connection: the design has no wifi icon.
- **A failed weather request waits the full 30 minutes.**
- Not seen: a battery readout (no battery here), bluetooth off, a pinned
  readout under a fullscreen window.

### The fix pass after the final review

- **A row the system panel selected by itself takes no orders** until it is
  clicked or reached with a key. Nothing on screen shows the difference.
- **Protected from signals:** the shell, pid 1 and the compositor it runs in.
- **When another menu takes the keyboard,** a half-typed task keeps its draft; a
  password or a hex value is dropped.
- **A held key never acts.** The toolkit does not flag repeats, so a repeat is
  known by its missing release.
- **The time after a suspend** rests on `timerfd`. No real suspend was tried.
- Holding enter in a text field still repeats its submit.

## Color presets

**Exists:** in the color menu, a `preset` row under `night mode` and `save as
preset` above `revert to default`. A preset is swirl, text and accent together,
kept as `[[colors.preset]]` at the end of `hyprshell.toml`.

**Try it:** `hyprshellctl control`, `colors`, move a dot, `save as preset`. Move
it again and save again. Click the `preset` row: `default`, `preset 1`,
`preset 2`, and round. Change a `name` in the file while the menu is open.
Deleting one is done in the file only.

**Decided**

- The row says `free` when the colors are no preset's, the word `harmony` has. Cost if wrong: one constant
- From `free` a click goes to `default`; colors that were not saved are gone, as with `revert to default`. Cost if wrong: one line
- `save as preset` is dimmed when the colors are a preset already, or when there are 32. Cost if wrong: small
- A group left at the design's colors stays the design's in the preset, so it follows day and night
- `default` and `free` are no names for a preset, and two cannot share a name: the shell refuses such a file and says so. A long name is cut with `…` in the row
- Day or night is not part of a preset, and picking one sets `harmony` to `free`

**Not checked:** David's real monitors and his real config file; more than two presets on screen; the slide of the two new rows in a recording.

## Left unfixed, all minor

- The bar names the last window after the shell was hidden and no window has the focus.
- One silent client blocks the `hyprshellctl` socket.
- A press and release in one batch can leave the game menu holding a slider.
- `screen` mode never frees the half-size textures of old window sizes.
- A flood of notifications queues without a limit.
- A title is cut wrongly when a file name starts with the app's name (`kitty.conf - Nvim`).
- Two overlapping Hyprland queries can land out of order.
- The focused window is not asked again after the event socket reconnects.

## Per surface: what was decided, what is missing, what can go wrong

Written by the agent that built each surface, unedited.

### Notifications (step 5)

**Decided**

- Which monitor: the one with the focus when the first card of an empty stack arrives; later cards join it. The spec only says one surface. If wrong, one line in State::note_arrived
- Nothing pops up over the open control menu, not even urgent notes; quiet lets urgent ones through. Read literally from the spec. If wrong, a small change in Notes::arrive
- A sender's own timeout is respected, and zero means it stays; life_ms is for senders that give none. Quickshell does the same
- While the shell is hidden nothing pops up; notes only go to the list. Otherwise hidden would not mean unmapped
- A click on the title dismisses the note even when it has no default action, as in the prototype
- Cut lettering ends in three points instead of an ellipsis, because Slate Grid has no such glyph
- The time reads `now` for the first minute, then the clock time; the spec only shows `now`
- Transient notes also land in the list, because the spec says everything does; Quickshell drops them. If wrong, one hint check in the server

**Not done or not seen**

- Not run on David's real session bus or real monitors: Quickshell owns the name there
- The list in the control menu is not visible, because that menu is step 6. The history is covered by core tests and by the bell's count
- Quiet has no button yet: tested in core only, not seen on screen
- Pausing the time on keyboard focus: the surface takes no keyboard, so only the pointer pauses
- Quickshell's grouping by app, swipe to dismiss, copy button and history kept across restarts are not in this design and were not built
- Icons and pictures are kept in the model but not drawn: the design shows none
- No activation token is sent with an action, so a clicked program may not get the focus by itself

**Risks**

- Latency: notify-send to first frame was 14 ms, but the card is still off the edge in that frame. It becomes visible in the next one, at 43 ms, close to the spec's 50 ms. Measured once, in the nested compositor
- An urgent card left standing keeps its swirl painting at 24 fps until someone deals with it; with `swirl = still` it costs nothing
- Slate Grid has only ASCII, so an app name or action with an accent (French labels) falls back to another font and may sit about 3px lower
- Later cards sit up to 1px higher than the reference, whose card heights look fractional (about 91.4px)
- The bench compositor already held six dummy windows (kitty running sleep, with classes such as dolphin and code). I did not start them and left them open

### Run (step 4)

**Decided**

- Search engine (DuckDuckGo) and terminal (kitty) are constants, as in Quickshell, because slate.toml has no keys for them. If wrong: change two constants
- Excluded search sites were not carried over; the spec does not mention them. If wrong: one string to extend
- Typed commands run with `sh -c` and no window; `sudo` opens a kitty that stays open. If wrong: output of other commands is not visible
- Left and right always move the ring while the previews show, also with the last search in the field; the prototype does so only when the whole text is selected. If wrong: a small condition to add
- Enter on the workspace you are already on opens the last search's first match, as the prototype does. If wrong: an accidental enter starts something
- The selected name is outlined with 25 shifted copies, like the quit menu, because iced cannot stroke text. Cost: a few more glyphs on one row
- Preview tiles are 197 x 111 instead of 196.8 x 110.7, so that ring and plate edges meet on whole pixels. Under 1px off
- The dropping cells show briefly above the plate, because the prototype does not clip them either
- Fixed the iced bug on our side with one transparent quad per cell instead of patching iced

**Not done or not seen**

- No app, command or web search was ever started from run on screen. Auto mode refused two test scripts ('Destructive or Unwanted Actions') without saying which step; both started a program from run and clicked the web row, so I left those two out. The first also ended kitty by process name. Tests cover the choice of action, and one test really starts a typed command in its own process group. The line in main.rs from enter to start is unproven, and so is the xdg-open line in the log
- Done when, 'enter opens the first match': tested in the core only. On screen, enter was seen only to go to a workspace, and the sum row was clicked, not entered
- Done when, 'closing it stops every capture': there are no captures yet; live window pictures are the later task
- Not run on David's real monitors, with a real keyboard, from a real bind, or at a fractional scale
- The lighter fill of a preview under the pointer (`button:hover` in the prototype) is missing; the ring moves there instead
- Quickshell launcher functions without a place in this design: clipboard history, emoji, the / commands, unit conversion, excluded search sites, and dragging or closing windows in a preview

**Risks**

- Enter on an app, a command or a search needs one try by David; it is the main function not seen working
- The workspace switch waits a fixed 30 ms for the keyboard to be let go. It held 8 times in 8 (1 in 4 before), but a heavily loaded machine could still jump back
- The iced merge bug can hit any other clipped stack; I did not check the side panels or the notification cards for it
- The clipboard is now on for the whole shell. It costs one more thread (smithay-clipboard); its wakeups were not measured
- An app folder that does not exist when the shell starts is not watched; apps put there later show after a restart
- Long app names are cut at the edge without three points

### Game menu and system panel (step 8)

**Decided**

- Threads: four columns of ceil(n/4) rows sharing the design's 112px. Disks: five lie 51px apart, more than five lose their second line, at most seven are shown. Wrong costs a layout constant
- The user column is 16px wider than the design, taken from the program column, because 'ovsiankina' was cut. Wrong costs four numbers
- 'Under 2% of one core' is read as what the panel adds, because wallpaper and bar alone already cost 3.7%. If the whole shell was meant, the target is missed
- Graphs start empty at each opening, because the spec allows sampling only while the panel is on screen
- Open recordings runs xdg-open on ~/Videos; the prototype names yazi. Wrong costs one line
- The crosshair preview uses the palette's scrim color, not the reference's literal one, because literal colors are forbidden. It looks slightly less purple
- Opening the menu on another monitor takes the pinned cards along, because there is one menu, not one per monitor
- Available and free memory never turn red; only used values do
- Two dependency changes: iced's canvas feature, for cached text, and iced_wgpu directly, for one trait iced does not re-export

**Not done or not seen**

- The spec's own done-when for the game menu, a fullscreen game keeping its frame rate with and without a pinned tool, was not tested: no game can run in the nested compositor
- Capture buttons do nothing but close the menu and log: snip is not in master. The recorder's running state, stop button and counter are not connected and were never seen
- The three unnamed buttons of David's old overlay are not there
- The send button was never pressed. Choosing another sound device was clicked but no command was logged, so it is unproven
- Not run on David's real monitors, at a fractional scale, on a 3440 wide screen, or opened on a second monitor with something pinned
- Watts of the cpu are not shown: the counter is readable by root only

**Risks**

- The 2% limit holds for what the panel adds (1.3%). The whole shell with the panel open uses 50 ms/s, 5% of a core, against 37 ms/s with it closed (21 and 14 ms/s with the swirl still)
- A pinned tool keeps a full-screen overlay surface mapped, so direct scanout is probably lost while a game runs
- For the first second after opening, the process list is ordered by pid, then it jumps to the cpu order
- A card dragged under the system card is hidden completely until the system card is moved or turned off
- Without HYPRSHELL_DRY_RUN, terminate, kill, send and nice act on real processes; send and nice do not ask twice, as in the reference

### Control menu: sliders, tiles, list (step 6)

**Decided**

- A slider without a backend keeps its row and says why in place of its line. Why: no dead slider that pretends. Cost if wrong: one text
- Gamma runs from 0.50 to hyprsunset's limit, so 1.00 sits at the right end, unlike the picture. Cost: one range
- Volume and light snap to 5% steps; readings are ignored for 1 s after the hand moved, so that a slow answer does not pull the knob back. Cost: two constants
- Internet, bluetooth, audio and mic tiles change only when the backend reports the change. Cost: a short delay after the click
- Awake is off at start and not remembered; Quickshell has it on. Cost: one default
- Night light starts at 3400 K when hyprsunset's own warmth is outside 2700 to 4750. Cost: one constant
- The arrow keys move the slider last touched; pressing a tile ends that, and Tab never moves a slider
- The game menu's mixer and this menu share one pactl reader and one writer, alive only while one of them is open. I removed the other track's DryRun and AudioStop in favor of Dry and Stop. Cost: small, one place each
- The custom colors in the config now apply to every surface

**Not done or not seen**

- The little menus, the color menu and the agenda content: left for the next agent, as the task says; the hooks only log
- The emblem fades in instead of arriving datamoshed
- The wallpaper choice is not kept in the config
- Never run on the real monitors or real devices: no real DDC, sound card, NetworkManager, BlueZ or logind write came from the panel. Gamma and night light were written only to the hyprsunset inside the bench
- A click on a note's title (its default action) was not tested by itself; dismiss, action button and clear were

**Risks**

- Esc with the pointer outside the panel closed it in two runs and not in two others, because Hyprland can move the keyboard focus. The command always closes it, and so does the cross
- A press on internet turns wifi off, also when the machine is on a cable; the tile then reads 'wired' but is not lit
- Volume and gamma write every 5% step, because their backends answer faster than the hand moves. Light was coalesced to 7 writes for 13 orders with a 250 ms stand-in, none overlapping
- CPU was 46 to 54 ms/s open against 34 to 45 closed (one 5 s sample after closing read 58); a game was running on the machine during at least the later runs, so these are rough
- I merged two parallel versions of the sound reader, writer and dry run; the game menu was opened afterwards but its mixer sliders were not dragged again

### Snip and record (step 7)

**Decided**

- Default folders and editor are ~/Pictures/Screenshots, ~/Videos and 'swappy -f', as in Quickshell, not the design's ~/pictures/snips: satty is not installed. If wrong: three config lines
- wf-recorder gets --no-damage and color_range=tv: without the first a still screen gave an empty file, without the second black played as grey. If wrong: larger files
- Stop is repeated every 200 ms until the recorder ends, because wf-recorder ignored one sent right after its start. If wrong: nothing visible
- The bar's cell shows camera and time and is itself the stop button, as in the screenshot, without the word stop. If wrong: one word to add
- In the game menu, 'screen' takes the monitor with the pointer at once and 'area' opens the picking, as in the prototype. While a video runs, any of its four buttons stops it
- Videos never have sound, since the design has no place to ask. If wrong: a config key
- hyprshellctl toggle closes the picking but leaves a recording running; snip also works while the shell is hidden
- A command during the 0.2 s flash does nothing
- Snip's own notifications use the shell's cards even while Quickshell owns the notification service. If wrong: David sees them in the shell's style only
- A menu that was open under snip gets the keyboard back when snip closes; Hyprland gave it to the window instead

**Not done or not seen**

- Not run on David's own two monitors, nor with a real keyboard or mouse
- Not compared side by side with snip-day.png and record-day.png with two windows next to each other; only the own box was put beside its reference
- The painted border at scale 1.25 was not looked at again after its gap was fixed
- Sound in videos: the backend can record it, untested, and nothing in the design asks for it
- gpu-screen-recorder is preferred when installed, but it is not installed, so its arguments are untested
- The e key, and wheel down for a smaller box, were not tried on screen
- A click on stop in the time plate was tried before the last changes, not on the merged build

**Risks**

- On the bench the mouse pointer is in the pictures, because Hyprland draws it itself on a headless output. On David's monitors it may or may not be: take one snip and look
- wf-recorder runs with --no-damage: it records constant frames, so files are larger and it works also when nothing moves
- A recorder that does not end within ten seconds of stop is killed, and that file may not play. Otherwise it could go on recording with nothing on screen saying so
- If setpriv is missing, a recorder outlives a crashed shell
- Videos at a fractional scale lose a pixel when a side is odd (376 x 377 became 376 x 376)
- The editor is started for real even with HYPRSHELL_DRY_RUN=1; open folder is only logged

### Ask panel and marks (step 8)

**Decided**

- The fan and notification questions are answered inside the shell, picked or typed, and are never sent to the assistant, because they need private data. Only the float-a-window question goes to it. If wrong: those two answers are plainer than a model's.
- `[ask] url` and `model` were added though tokens/slate.toml has no such keys. If wrong: rename two keys.
- `/clear` starts the conversation over, kept from Quickshell; the design has no control for it. If wrong: delete one constant and its branch.
- The conversation is kept in memory only and a restart forgets it, because writing it to disk was not asked for. If wrong: add a file.
- The field keeps the keyboard while the panel is open: a click that hits nothing focuses it again, and its ring is always shown. If wrong: remove one message.
- Up and down scroll the conversation, because the field has no other use for them.
- The caption is uppercase, as in the reference picture, against the lowercase rule. If wrong: one string.
- The control menu's emblem, which another track had left fading in, was switched to the real mark because the shader already covered it.

**Not done or not seen**

- Never tried against a real Ollama: none runs here, and none was started
- Not run on David's real monitors or with a real keyboard or bind
- The brain mark is built but nothing shows it; the color menu has to hang it
- The suggested questions cannot be reached with Tab, only with the pointer or by typing them
- Quickshell's other AI functions (model list, attachments, markdown, tools, saved chats) are not there
- https addresses are refused by the config

**Risks**

- The parser for Ollama's stream has only met the stand-in server; a real one may differ in a detail
- Keys sent with no delay at all after the command go to the old window (first two of three lost); from 10 ms on all land
- While a reply streams the conversation is held to its end, so text you scrolled up to shifts as pieces arrive
- Question texts are 4 to 5px narrower than the reference, because iced has no letter spacing, and the title sits 1px lower
- The open panel redraws twice a second for the text caret, even with the swirl still
- What flies off the emblem's left side is cut by the panel's edge, 20px away
- The panel's CPU cost (52 ms/s open, 43 closed) was measured before the last merges, with a game running

### Live previews in run (step 4)

**Decided**

- grim per picture instead of a capture crate for ext-image-copy-capture: 9 to 17 ms a window was fast enough and needs no new dependency. If wrong: replace `picture()` in subscriptions.rs with a client that keeps a session open, which might also avoid the crashes
- Windows on hidden workspaces are captured once per opening, not 10 times a second: a ticking terminal on a hidden workspace gave the same picture twice, a second apart. If wrong: an app that draws while hidden looks still until run is opened again; make `live` true for all
- At most 10 fps, one window at a time, resting at least as long as a round took. If wrong: change one constant
- A picture is cut to the shape of its tile, not squeezed. If wrong: on an ultrawide monitor the sides of a window are missing from its preview
- The letter stays on top of the picture, because the spec keeps letters in the previews. If wrong: remove one layer in `cell()`
- Pictures are thrown away when run has closed, so the next opening starts flat for a moment instead of showing old content

**Not done or not seen**

- Not run on David's own two monitors, nor with a real keyboard or mouse
- Not looked at in night mode, nor at a fractional scale
- No pixel check against the geometry file: the tiles' sizes and places were not changed, only what is drawn inside them
- The first-key check of the spec was not repeated; it was verified in step 4
- The matches list with captures stopped was measured (0 grim CPU, one further capture), but its screenshot was not opened
- No automated test for the capture loop's pacing and retries; both were checked on the bench
- The row is still measured once, when run opens: a window that opens, closes or moves while run is open keeps its old place

**Risks**

- grim 1.5 crashes on a window that is changing size, for most of a second after its neighbour opens or closes. The shell retries after 500 ms, up to three times, but each crash leaves a small core dump in coredumpctl. My tests left several there
- Cost only while run shows the row, CPU per second: two live windows, shell 103 ms, grim 48, Hyprland 83 (without pictures 52, 0 and 37). Two windows of 1693 x 1366: 144, 87 and 153. More or larger live windows cost more; the loop then slows down, resting as long as it worked
- Each capture briefly takes Hyprland's main thread; whether that is visible on a high refresh rate monitor was not tested
- Every capture sends screencast events on Hyprland's socket. This shell drops them, and in David's Quickshell config HyprlandData.qml skips them; another program that shows a sharing sign could blink

### Control menu: little menus and agenda (step 6)

**Decided**

- Esc in the to do field first leaves the field, then closes the panel. Cost if wrong: one line in State::back
- The scan button and dots appear only when there is something to scan with; a menu opened before its adapter is ready scans once it is
- The list of networks stands still while a password is typed, because a row that moves would lose the keyboard. Cost: the list can be stale for those seconds
- While connecting the action reads cancel; after a failure the line reads did not connect
- Networks that need more than a password open to nothing, rather than offering a form that cannot work
- The timer's end is an urgent notification: it stays until dismissed and gets through quiet
- Moving warmth turns night light on, so the hand sees what it changes
- The warmth row gives its value 10px more than the other sliders, because 3400 K ran into the dashed line
- Adding a task keeps the keyboard in the field; pressing anything else releases it
- The timer lengths are 25, 5, 15 and 50 minutes, one press each

**Not done or not seen**

- The color menu: its button only logs, for the next agent
- A schedule for night light (the design's 'when'): hyprsunset has none, so it is not drawn
- Wifi strength bars: the design has none; rows are sorted strongest first
- Not clicked: forget, bluetooth disconnect, choosing another input, a new bluetooth device, the timer's reset, the cross of a little menu; unit tests cover forget, bluetooth connect and choosing an output
- Not tried on the real monitors, or against the real NetworkManager, BlueZ or PipeWire

**Risks**

- A wrong wifi password leaves a saved profile in NetworkManager: David must press forget before he is asked for the password again
- A countdown that ends while the machine sleeps rings at the shell's next message after waking, not at once
- NetworkManager and BlueZ were imitated from their documented calls; the first real connect or pairing may show differences, above all devices that need a PIN, since the shell has no pairing agent
- No timers with the panel closed rests on the view-model and its tests, plus measurements: a finished scan's stop call, the same thread count, and main thread wakeups of 293 per second before opening and after closing; the bar's own frames hide anything small

### Color menu (step 6)

**Decided**

- Esc closes the whole panel from the color menu, as in the prototype; in the hex field it only leaves the field. If wrong: a small change in `State::back`
- The preview is written into `config.colors` in memory instead of a separate field, so every surface follows without extra code. If wrong: a contained change in color_menu.rs
- A click anywhere else takes what was typed in the hex field, as the prototype does; Esc discards it
- Notifications do not pop up over the color menu, though the prototype lets them: they would cover its header. The bell still counts them. If wrong: one condition in `hush_notes`
- Contrast targets are the 7:1 and 4.6:1 of the spec's first part, already in theme.rs, not the 4.5:1 its last part mentions
- The control menu's readers stop while the color menu shows and start again on `back`
- The harmony line is a row of 2px dots, because iced draws no angled line without its canvas feature
- The hex value has no letter spacing, because iced has none; the text is 3px narrower than the reference

**Not done or not seen**

- No `hyprshellctl color` command: the menu opens only from the `colors` button
- Left and right arrows do not change the harmony, as they do in the prototype; a click goes to the next one
- The harmonies `opposite` and `neighbours` were clicked past but not looked at; unit tests cover their colors
- Not looked at with the swirl in `screen` or `still` mode
- Not tried on David's real monitors or at a fractional scale
- CPU and GPU cost with the menu open, or during a drag, was not measured

**Risks**

- Reverting a color removes its whole line, so a remark behind the value on that line goes too; remarks on lines above stay
- A drag redraws every surface on every monitor in the new color. It worked on the bench, but a fast mouse on both real monitors is untested
- If the config file has a syntax error when a color is released, the write fails with only a log line; the color then lasts until the next successful reload or restart

### The lock screen: the locking core

**Decided**

- The lock is `hyprshell lock`: the same executable, a process of its own, named `hyprshell-lock`. A second binary would have needed the plates, the paint, the fonts and the marks moved into a library first. Cost if wrong: a new `[[bin]]` and that move; the code is already apart in `hyprshell/src/lock/`
- Every output shows the whole lock with the same state: what is typed on one shows on all. Cost if wrong: one condition in `App::view`
- A normal build refuses to lock while `HYPRSHELL_DRY_RUN` is set, so that no bench can reach PAM. Cost if wrong: a session that exports it never locks, and `hyprshell lock` says why
- No environment variable, config key, signal or command opens the lock; `loginctl unlock-session` does nothing to it. Only `[lock] pam` is configurable, and a missing service file refuses to lock rather than lock with something nobody can open
- One check at a time: enter during a check is ignored (the prototype starts a second one). Enter before the compositor says `locked` is ignored, letters are kept
- The password goes to the first hidden prompt only. Anything else a PAM module asks for ends the check as `could not check the password`, never as a success
- DESIGN: the texts the design does not have: `wrong password, N tries left`, `too many tries. again in m:ss`, `too many tries` (when faillock gives no time), `could not check the password`, `caps lock is on`, and `wait` in the field during the countdown
- The still under the dots is given up after 400 ms: a lock that comes late is worse than dots over nothing

**Not done or not seen**

- PAM was never asked. The mapping of its answers is tested through a stand-in and unit tests of `lock::auth::verdict` and `lock::faillock`
- Never run on the real session, on real monitors, from hypridle, before a suspend, or with a real keyboard
- `locked` with every output presenting was not seen: the bench's first output never presents, so it always took the compositor's 5 s
- `lock` sent to the shell's socket (the shell then starts the lock itself) was not tried; `hyprshellctl lock` does not use the socket
- A monitor that is off (dpms) while the lock starts

**Risks**

- The password passes through `nonstick` and libpam as a copy that neither overwrites when it frees it, and each letter through iced's key event. The lock's own copies are zeroed
- An account that is not in `/etc/passwd` (LDAP, systemd-homed) cannot lock: the lock refuses to start and says so
- `deny` or `unlock_time` given as options in the PAM file, not in `faillock.conf`, are not read: the count on screen would be wrong, the check itself not
- If hypridle's `lock_cmd` names a `hyprshell` that is not in its PATH, nothing locks and nothing says so; step 2 of `docs/binds.md` section 5 shows it

### The lock screen: look and motion

**Decided**

- No battery: three readings (cpu, gpu, mem) share the row's width, by the prototype's own formula. No fourth cell is made up: a temperature would only repeat the cpu's line, and a process name does not belong on a locked screen. Cost if wrong: one entry in `lock::readings::readings`
- No player with a title: no player plate, and the password plate hangs directly above the day and night plate, as `lock.js` does. Cost if wrong: an empty plate is one branch in `look.rs`
- The lock never fetches a cover from the web: a locked screen should not open connections because a player names a URL. It shows a file cover or one the shell fetched before, else a piece of the paint. Cost if wrong: one call to `cover::fetch`
- The player gets four orders only: play or pause, next, previous, seek. Never `Raise`, never a volume
- The arrival's time counts from the first frame that was built, not from the start of the process: otherwise the first 130 ms and more of the dots are never seen. Keys typed meanwhile are kept
- When every monitor is off (asked with the minute, Hyprland sends no event) the lock stops its timers and readers until a key, the pointer or the next minute. Cost if wrong: up to a minute of a standing picture after the monitors come back by themselves
- DESIGN: on an output where the password plate would run over the right edge (under 1900 wide) the password and player plates are narrower by what is missing plus 20px; fewer shapes fit, the title and the seek line lose the same width. The design has 1920 only. Cost if wrong: `place::place`
- DESIGN: memory is written as the system panel writes it (`18.0 GB`, `of 60.5 GB`); a battery that is not discharging has the driver's word (`charging`, `full`) as its line
- DESIGN: a control the player cannot carry out (no previous track) is left out and its place stays empty
- DESIGN: the day and night plate starts at 420 ms also when there is no player plate before it (the prototype would start it 20 ms earlier)
- DESIGN: without a cover the square is a piece of the paint with its own seed, moved by the track's position: it stands when the track is paused or in `still` mode
- Positions are whole pixels: up to 0.4px off `geometry.txt`, which has fractions

**Not done or not seen**

- `caps lock is on` was never seen on a screen: `wtype` cannot turn caps lock on for Hyprland
- A cover from a real player was not seen: only a png file named by the stand-in player, day and night. A jpeg is not decoded (the `image` crate's `jpeg` feature is off), so such a cover shows as the paint
- A battery cell: no battery here. Its text is unit-tested
- The first frame without motion, and the arrival with every output presenting at once
- 2560 x 1440 and 3440 x 1440 were seen at rest only, not in motion
- A real suspend, a real dpms off on a real monitor

**Risks**

- The heartbeats redraw the whole surface 15 times a second on every monitor, also in `still` mode (17 ms of CPU per second on the bench). `[motion] decor_ms = 0` stops them
- Title, artist and cover of what plays can be read on the locked screen, and anyone at the keyboard can skip, pause and seek
- A program on the session bus that calls itself a player can name any image file of yours as its cover, and the lock shows it
- On a slow first frame the lock is on screen later than the bind was pressed by that time (130 ms on the bench); nothing of the desktop can be used meanwhile, the session is locked before

### The whole shell together

**Decided**

- Keyboard: run, ask, quit and game close each other. The prototype does this only for run and quit, but two layers with an exclusive keyboard have no clear owner. Cost if wrong: one function, State::take_keyboard
- The control menu stays open beside the others, as in the prototype, and closes them only when one of its fields is typed in. Cost if wrong: small
- Snip may lie over an open menu, so that it can take a picture of it, and gives the keyboard back; anything opened while it picks ends it. Cost if wrong: small
- A video and its border go on while the shell is hidden: otherwise nothing would say that it records. Cost if wrong: one filter in the view
- Snip and record still open while the shell is hidden, unlike the menus. Cost if wrong: one condition in open_snip
- While hidden, these stay alive: the hyprshellctl socket, the notification server, the file watches and the timer's single sleep. Without them commands, notes or edits would be lost
- The clock's code was left alone as the task said; only its one-second tick was cut, since it is not mapped
- The missing vitals readout and status icons were reported, not built: they are missing features, not something broken. Cost if wrong: one more small task

**Not done or not seen**

- The proof-of-concept clock's code is still there. My task said it stays because David has not decided, but commit 1255245 quotes him saying it must go, and it is already not mapped. Somebody should delete role Clock, clock.rs, the [clock] config and its tests
- The readout above a vital in the bar (specs/vitals.md) was never built by anyone
- The network and bluetooth icons in the bar's status cell are missing, and the weather cell has no source
- Nothing was run on David's real monitors, session bus, devices, keyboard or binds
- No app, command or web search was started from run on screen, no quit action was run, and no real Ollama answered
- The Quickshell edits and the Lua binds in docs/binds.md were written from reading his files, not tried
- Seven of the twelve orders of opening run, ask, quit and game were not looked at on screen; a core test covers all twelve. Opening something while snip picks is also held by the test only
- The game menu's screenshot buttons and its record area button were not clicked
- The MPRIS reader coming back after a toggle was not seen with a real player: the private bus had none
- The bench windows were nearly empty, so snip's content boxes and rich previews were not looked at again

**Risks**

- Screen lock: the quit menu's lock and suspend end in Quickshell's lock through hypridle. If David removes Quickshell before changing lock_cmd to hyprlock, the screen does not lock and nothing says so. docs/binds.md says this
- Quickshell must stay for now: polkit prompts, clipboard history, OCR, tray, volume popup and more have no replacement. The list is in docs/binds.md
- The CPU numbers are rough because a game was running: everything closed in panel mode read 31 ms/s in one run and 42 in the next
- The clipboard thread wakes with every Wayland event, about 375 times per second in panel mode and 100 in still
- Readers of Hyprland's events and MPRIS now retry every 3 s without end when their socket is gone; before, they gave up after five tries
- After a monitor is removed, Hyprland may focus another one than the pointer is on, and a menu opens there

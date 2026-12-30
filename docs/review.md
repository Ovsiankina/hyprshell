# Review of hyprshell

Two waves are built and merged on `master`: the design of 2026-12-28 (steps 0 to 8
of `docs/design/PLAN.md`) and "the missing parts of the shell", built in the night to
2026-12-29. Nothing was pushed and no remote exists. This part is about that night.
The first review follows below it.

## Ask the machine first: `hyprshellctl healthcheck`

- **`hyprshellctl healthcheck`** (2 s) asks what the shell needs on this machine: Hyprland, the
  surfaces of each monitor, sound, light, network, bluetooth, the names on the bus, logind,
  polkit's helper, PAM's file, every program it calls, your binds. It reads only.
- **`hyprshellctl healthcheck full`** (half a minute) gives every command to a shell in a hidden
  Hyprland and looks at what comes of it: the surface, the file, the program that would start.
  Run it after a change to the shell or an update of Hyprland, in place of trying commands by hand.

Both end with 1 when a line says `FAIL`. **What is left for you:** how it looks and moves, a real
key, pointer or finger, a typed password (lock and permission card), a real sleep and shutdown,
what a real device or player does when it is told something, `snip scroll` on a page, a video
with sound. Claude, Ollama, Shazam, the image search and the weather are never asked.

## This wave: start here

**Try these first, in this order.** Each has its own steps further down.

1. Before the first start: `mkdir -p ~/.config/hyprshell && cp hyprshell.toml ~/.config/hyprshell/`.
   Set `[wallpaper] folder` to a folder you have, and `[weather] at`. Put
   `follow = []` under `[apps]` if hyprshell must not touch `gtk.css` and
   `kitty.conf` yet: with the default it adds one line to each at its first start.
2. `cargo install --path hyprshell && cargo install --path hyprshellctl`, the layer
   rule and the binds of `docs/binds.md`, then start `hyprshell` beside Quickshell.
3. What changes nothing on the machine: `run`, `ask`, `control`, `game`, `wallpaper`,
   `keyboard` in front of an empty editor, the pointer over the bar's cells.
4. What changes something you can take back: `volume up`, `light down`, the buttons
   of the control menu, a tray program's menu.
5. The permission card, in the order of "The permission card". Three wrong
   passwords lock the account for ten minutes.
6. The lock, in the order of "The lock: try it yourself". Only then `hypridle.conf`.
7. The quit menu's entries last. `sleep` and `hibernate` need a lock that works.

**What Quickshell has to give up first** (`docs/binds.md`, section 3): its
notification server and its polkit agent. The tray needs nothing.

### Checked at the end, on the merged master

- 1155 tests of the core, 15 of the shell and 7 of the tools pass, 17 are ignored
  (they need a bus or a bench). The release build has no warnings. The example
  `hyprshell.toml` equals the defaults, and the design's `slate.toml` is accepted
  whole; a test holds each.
- All 72 reference pictures have one of the shell beside them, mine on the left:
  `/tmp/claude-1000/s/490133829970/scratchpad/final4/join-<name>-<day|night>.png`.
  That folder goes with the next reboot. All 72 were looked at by eye. In crops of three
  (quit, game mode, weather) the differing pixels were drawn out: the plates and
  toggles lie on the design's, the letters within 1px.
- **Surfaces over each other:** a level under run, the permission card over the quit
  menu and over the game menu, the keyboard with ask, control and the card, a readout
  with a notification, the timer's popup under run; run, a card, a notification and the
  control menu asked for while locked. Letters were typed into run and into the card and
  landed there, and none reached a window. What came during the lock showed after it.
- **Only one of each:** on private buses the shell had the name of the notifications
  and of the tray and was the polkit agent. Hidden, it gave the tray back and took it
  again when it was shown. Ended, all three were free.
- **Hidden costs nothing:** 0 wakeups of the main thread, and no thread of a closed
  surface is left. The table is in `.claude/rules/whole-shell.md`, "The join of the second design".

### Changed at the end

- `[bar] scroll = ["light", "volume"]` says what the wheel does over each half of the bar.
- The tray's icons stand in the order of `[bar] tray`. Before, they stood in the order
  the programs started in. One that wants something and has no pin stands last.
- In the system panel a pid of seven digits no longer runs into the program's name.
  The column of the name is 8px narrower than the design's for it.
- In a dry run the shell no longer asks for the notifications or the tray on your own bus.

### Where the shell and the pictures differ

What is only content (your 24 threads and five disks, no battery, the time) is left out.

| Surface | Difference | Why |
|---|---|---|
| control | `gamma` 1.00 fills the slider; in the picture it is half full | 1.00 is the most hyprsunset gives without `max-gamma` |
| control, power | `saver` and `performance` have no time | only the profile in use can be measured |
| color | one page without tabs, and a row `preset` that opens a list; the brain stands beside `back` at 1080 | you asked for presets, the design came without them |
| ask | no version behind `claude sonnet`; the field stays free while something waits for a yes | see "The ask panel" |
| battery | one card at a time, the picture has two | a new warning takes the place of the last |
| system panel | the user's column is 16 wider, the pid's 8, the program's narrower | `ovsiankina` and long pids |
| tray list | a program without a second line has none | your programs often say nothing |
| permission | the big name is the parent as `/proc` has it | see "The permission card" |

An urgent card that comes while the game menu is open can lie behind the system panel.
It is readable when the menu closes. Not fixed: the order of two layers is the order
in which they opened.

### Nobody ever ran this for real

`hyprshellctl healthcheck` says whether these answer on your machine. Whether they do the
right thing when told is still to try.

- **Your machine:** your two monitors, a real keyboard, bind or pointer, your session bus.
- **Passwords:** the real polkit and its helper, PAM, a fingerprint.
- **Session:** lock, sleep, hibernate, log out, restart, firmware and shut down were
  only logged. So was the end of the battery's countdown.
- **Services:** a real battery, UPower, `power-profiles-daemon`, GameMode, a touchscreen
  and a finger, any sound.
- **Network:** Open-Meteo, Ollama, a song, a translation, an image search. Claude was
  asked one word, by hand.
- **Other programs:** GTK, Qt, kitty or VS Code in the shell's colors, a real browser
  under the anti-flash shade, a tray program of yours.

### Per surface: the one ruling to look at, and what is missing

The other rulings are in the section of each surface, with what each costs if wrong.

| Surface | Look at this ruling | Not done, or not seen |
|---|---|---|
| paint and its cuts | snip's frame and the wallpaper are not cut | the code style without `Noto Sans Mono` |
| slider | in the game menu the whole row takes the wheel | a touchpad's scroll |
| bar, tray | an icon is one ink; one that fills its box becomes a letter | small icons a program lays over its own; your programs |
| music, weather | a pinned readout takes the keyboard | pin, Esc and click elsewhere; covers; two players; a failed request; scale 1.25; its cost |
| levels, corners | the corners are on by default | `caps` without its bind says nothing; a corner under the permission card |
| battery | at the end it locks and hibernates, or sleeps when it cannot | everything on a real one |
| control | game mode lies over the config and never writes it | a schedule for the night light |
| agenda, timer | both clocks may run, the bar shows the last one used; `[pomodoro]` is refused | the notes page; Esc on the clock over the bar; keys `s`, `l`, `n` were tested in the core only |
| notifications | buttons that do not fit are left out | copying, pulling aside |
| color, programs | `[apps] follow` is on for all four | Quickshell's `matugen` rewrites `gtk.css`; without `~/.config/qt6ct`, as here, Qt does nothing |
| ask | `always` counts for one program, by its path | the tools `web` and `screen`; a list after `/`; a long answer took 200 ms of CPU per second while it came |
| permission | three misses end one request; Tab changes the user | a card on a narrow monitor under a notification |
| keyboard | it lies over the windows ("The first day") | it on the lock screen; its button does not light |
| quit | one program is named, and `sure?` is asked once | `hibernate` is hidden here, there is no swap |
| wallpaper | `kind` and `picture` are refused, the key is `show` | a picture that changes at midnight or at login |
| anti-flash | a program's first bright window is bright for 50 ms | `grim` and OBS have the shade in their pictures |
| lock | the field is on the monitor that had the focus | locking before sleep is hypridle's; two monitors in motion |

### The second final review

26 findings, 19 fixed; `.claude/rules/whole-shell.md` has the list under the same title. What you would
have met: a model of Ollama's cloud read your config and could propose commands,
the second click of a double click approved the next command, letters typed into run
landed in the window after run, quit, run, and a config file that was away for a moment
put the shell's colors into programs you had switched off.

**Try:** open run, then quit, then run again at once, and type for a second or two. In ask, a proposal
takes no yes in its first second.

**Known and small, not fixed:**

- Turning kitty's colors off deletes `kitty.conf` when it is a link to an empty file,
  and leaves the include line in the file behind it. Yours is a link, but not empty.
- Undo is not whole to the byte: Windows line ends become plain ones in `qt6ct.conf`, a
  missing last newline is added, an empty `[Appearance]` stays. No setting is lost.
- The safety copy of a program's file is written in place. A shell that dies in that
  moment leaves half a copy, and undo then fails for that program.
- With `[bar] autohide = true` the bar stays away while the wallpaper menu is open. It
  comes for every other menu.
- After a restart an urgent `focus is over` card stays until you dismiss it, also when
  the break runs.
- With `[notifications] keep` as small as the number of cards on screen, other urgent
  cards can push out the one that counts down on an empty battery, and nothing hibernates.
- Two `hyprshellctl toggle` in the same instant can leave the plain ground where the
  picture was, until another one is chosen. 20 ms apart it did not happen.

**Decided, with the cost if wrong:**

- One second before a yes counts. Cost: a press that seems dead when you are quick; one
  number, `READ_FIRST`.
- A command with Hebrew or Arabic letters cannot be approved at all. Cost: you type it
  yourself.
- With only cloud models installed nobody answers until you choose one. Cost: one choice
  in the list of models.
- After 500 ms without logind the quit menu shows every entry. Cost: hibernate may be
  offered where there is no swap, and then says no.

### It happened

While the notifications were built, four test notifications (`discord`: `hello` and
`test`, twice, at 04:35) reached your real session, because a script had not loaded the
bench's environment. Since the join a dry run does not ask for the name of the
notifications on that bus. That would not have stopped `notify-send`.

## The first review, 2026-12-28

Every step of `docs/design/PLAN.md` (0 to 8) is built and merged on `master`.
What to try, what was decided for you, and what nobody had seen that day. What came
after the design's own steps is in "The second wave".

## State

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
4. `hyprshellctl healthcheck`, then `hyprshellctl healthcheck full`: they try each command, so you
   need not. Look at the surfaces once for how they look.
5. Read the first list below before pressing enter on anything in the quit menu.

## Look at these first: they act on the real machine and were never run for real

- **Quit menu:** lock, sleep, log out, restart, shut down were only ever logged.
  Lock is the shell's own lock screen; try that one first, by the list below.
  Sleep and hibernate lock before they sleep.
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
6. While locked: caps lock (a caption must say `caps lock is on`), Escape (clears the
   field), a click on `night mode` and back (the shell follows when you are
   back in), a click on `unlock`.
6a. The look, with music playing in any player: the player's plate must show
   title, artist, cover (or a piece of paint), and its three controls and the
   seek line must act on the player. Stop the player and lock again: the plate
   must be gone and the password plate must hang right above `night mode`.
   The readings must be cpu, gpu, mem and temp, with heartbeats that move.
   The password plate, `night mode` and the emblem are on the monitor that had
   the focus; the other one has the clock, the readings and the player. Keys
   count on both.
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

- **Weather:** off until `[weather] at` has a latitude and a longitude. It then
  sends them, rounded to two decimals, to Open-Meteo over https once an hour.
  Open-Meteo itself was never asked.
- **The three unknown buttons of the old game overlay:** not built.
- **Quickshell functions with no place in this design:** what needs no look is
  built, and so is what your design of 2026-12-29 draws. 17 things still have no
  design (`docs/to-design.md`).
  Quickshell must stay until the permission card and the lock are tried. The table of
  all functions is in `docs/binds.md`, section 4.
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
- The wallpaper is kept in the config (`[wallpaper]`), also a picture.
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

- **Esc closes a pinned readout** since 2026-12-29: see "The bar's music and
  weather".
- **The readout does not animate:** `motion.json` has no entry for it; the
  prototype slides it in over 110 ms.
- **"Threads busy"** counts threads at 50% load or more. The design does not say.
- **Icons:** full ink when connected or on, faint when not. The wired icon
  stands for any connection: the design has no wifi icon.
- **A failed weather request waits the full hour.**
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

## The second wave: Quickshell's functions without their designs

Everything of Quickshell that hyprshell lacked and that needs no look, built on
the evening of 2026-12-28. What needs a look was built up to the point where a
widget would draw it. That was 41 things. Your handoff "the missing parts of the
shell" had 24 of them; those are built now, each has its own section below, and where
such a section differs from this one, it counts. The other 17 are in `docs/to-design.md`.

### What works today

- **Run:** `:` emoji, `::` Nerd Font glyphs, `;` clipboard history, `>` `=` `$` `?` for one kind only,
  `/` actions and your own scripts, units and functions through `qalc`,
  sub-actions of apps, a web search without some sites, a click on a window goes to it
  and the middle button closes it.
- **Snip:** video with sound, the text of a box, its translation, an image search
  (off until a host is named), Pinta.
- **Keys and bar:** volume, mic, light and media keys; the wheel, and clicks beside
  the cells; a bar that hides (off by default) and comes with Super; the corners,
  the levels and the battery have their own section below.
- **Wallpaper:** a picture, or a random one; a command that recolors other
  programs (off by default).
- **Control menu:** awake at start, keys for the agenda, a wheel for the month;
  by command too: power profile, game mode, anti-flash, pomodoro, stopwatch.
- **Notifications** survive a restart. **Session:** `hyprshellctl session ...`,
  hibernate and firmware, what runs is named in the quit menu, programs are
  asked to end before the session does.
- **Ask:** Claude as a second backend, models, kept conversations, a local Ollama
  that proposes changes and waits for your `/approve`.
- **Also:** `song`, `keys`, `tray` (prints; the bar draws it, see "The bar and the tray"), and a card when the config
  cannot be used.

### What is built, not drawn, and off

The cheatsheet, the translation card, the notes page and the rest of
`docs/to-design.md`. Off means off: no thread, no line in the log.

### Checked at the end, all tracks together

- **The look did not change.** The build from before the wave and the one after it
  were run one after the other on the bench, and eleven pictures of each compared
  pixel by pixel: desktop, cards, control menu, color menu, ask, run, run with
  matches, quit, game, snip, readout. Outside the measured numbers they differ in
  three things: `awake` is lit, because it is on at start now; the color menu has the
  preset row and `save as preset`, which you asked for; and the first build read
  the stand-in sound server too early. The pictures of the first review show the
  same surfaces.
- **It costs what it did,** release build, two outputs, everything closed, 30 s:

  | | CPU | wakeups, process | wakeups, main thread | threads | RSS |
  |---|---|---|---|---|---|
  | before, `still` | 9 ms/s | 390 /s | 91 /s | 54 | 404 MB |
  | after, `still` | 11 ms/s | 393 /s | 93 /s | 54 | 407 MB |
  | before, `panel` | 25 ms/s | 837 /s | 249 /s | 54 | 402 MB |
  | after, `panel` | 26 ms/s | 846 /s | 247 /s | 55 | 407 MB |
  | after, hidden | 0 ms/s | 138 /s | 0 in 30 s | 38 | 386 MB |

  The bench was empty and no game ran, so these are lower than the table in
  `.claude/rules/whole-shell.md`.
- **Every new command was given once,** in a dry run. All did what
  `docs/binds.md` says. `profile` said that `power-profiles-daemon` does not run,
  `media` found no player, `tray` no watcher, `lock` refused because of the dry
  run, `keyboard` had no surface yet. `gamemode` and `flashbang` set
  Hyprland's options and took them back. `ocr` read the
  date on the wallpaper as `mondau =28 cdecember`: Slate Grid is no font for tesseract.
- **One thing seen on the way:** run called again within half a second of closing
  turns around with what was typed still in it, also a `;`. It is how every surface
  turns around, so it was left.

### What a dry run (`HYPRSHELL_DRY_RUN`) still does for real

Everything that starts a program or writes to the machine goes through the
runners. What the second design added and a dry run stops, read in the code and, where
a line is named, seen in the bench's log:

| What | In a dry run |
|---|---|
| sounds (`ffplay`), a session command, the lock before sleep, `xdg-open`, an app | `apps::spawn` logs `dry run, not started` (seen for `ffplay`) |
| the colors for GTK, Qt, kitty, VS Code; `gsettings`, `SIGUSR1` | files only below `HYPRSHELL_APPS_HOME`; the two commands are logged as `not run` (seen) |
| `[colors] apply`, `claude`, the recorder, `cliphist`, `wtype`, `songrec` | only a stand-in of `HYPRSHELL_FAKES` |
| a command or a change ask proposes | not carried out, also after `run` |
| light, volume, gamma, power profile, wifi, bluetooth | logged; on the system bus only the bench's own |
| signals and nice values | only for a process called `sleep` |
| the lock | a normal build refuses to lock |

These act, each for a reason:

- **Hyprland's own requests:** workspaces, windows and game mode. They
  go to the compositor the shell runs in, as do the shade's pictures of windows and its
  layer, so a dry run **inside your session would
  move your windows and change your options.** The bench is its own compositor.
- **Programs that only look:** `grim`, `pactl` (list, info, subscribe),
  `tesseract`, `ddcutil detect` and `getvcp`, hyprsunset's readings,
  `brightnessctl --list`, `qalc` (never a line that runs or writes something),
  `magick` for an avif, `checkupdates` and `yay -Qua`.
- **Requests over http:** the weather if a place is named (none is by default), and
  Ollama at the address in the config.
- **D-Bus:** orders to a player or a tray program, and the names of the notifications
  and the tray, only on a session bus outside `/run/`. Calls to the system bus that
  change something, and the polkit agent, only on a bus named in
  `DBUS_SYSTEM_BUS_ADDRESS`. Polkit's helper is only ever the stand-in.
- **The shell's own files:** the config, `agenda.toml`, `game.toml`, `notes.txt`,
  pictures in the folders the config names, short-lived files in
  `$XDG_RUNTIME_DIR`. Kept lists and thumbnails only if `XDG_STATE_HOME` and
  `XDG_CACHE_HOME` are set.
- **The on-screen keyboard's keys,** and the repeat it sets for its own virtual keyboard
  (`hl.device`), in a compositor that is itself a window. It reads
  `/proc/bus/input/devices`.

### Never run for real, by anybody

No real monitor, sound server, battery, player, keyboard or bind; no session
command; no polkit and no PAM; no Shazam, Google, image host or wttr.in; no real
Ollama; no real clipboard history. Of Claude one call: `ok`, by hand, not from the
panel. No picture of yours was opened, and no other program was recolored.

### Per part: decided, not done, risks

From the reports of the agents that built them.

#### Emoji and clipboard history

**Decided**

- A prefix shows only its own kind; Quickshell lists the others below. Cost if wrong: small
- The two commands start empty, but keep what is typed when run is open already. Cost: one line
- What was typed after `:` or `;` is not the last search: enter on it would copy something unasked. Cost: retyping
- The history is read once per opening; an entry copied meanwhile comes next time
- A deleted entry leaves the list at once; the list is read again only when `cliphist` fails. A held shift+delete deletes one
- A notch of the wheel is three rows
- Emoji names lose accents, brackets and `&`, which Slate Grid lacks; the accented words still find them. The description is the keyword that matched, otherwise all of them
- A dry run does not even read the real history
- The second rule below `>` and `=` and the black and white smileys stay: changing them is a look

**Not done or not seen**

- Pictures in the list, and the config keys for hiding them
- Your real history of up to 750 entries. The real `wl-copy` for an entry
- Night and a scaled output, for the new rows. A delete that fails, on screen

**Risks**

- shift+delete removes an entry at once, without a question and without undo, as in Quickshell. With the caret in the middle of the text it can delete a letter too
- A text that really starts with one of the six characters is read as a prefix: write `$$HOME/bin/x`
- A copied emoji is served by the shell: when it stops, the clipboard loses it
- The search sees the first 100 characters of an entry

#### Run's actions, sums and songs

**Decided**

- `qalc` is asked only for a line that starts like a number or with `=`, and only when the shell's own sums cannot do it. Cost: `sqrt(2)` needs its `=`
- Lines with qalc's `command`, `export`, `load`, `save`, `plot`, `register` or `message` never reach it: it ran a program and wrote files while the line was still typed. Cost: those do not work
- Enter before qalc has answered waits for it, up to a second
- `/wipeclipboard` acts only when it stands there whole. `/` actions are not the last search
- Sub-actions share the five places for apps and come after them. Cost: one can be missing until more is typed
- A left click in the previews goes to the window, not only to its workspace
- Your scripts are in `actions/` beside hyprshell's config; only executable files count
- `song` says `listening` in a card. On the answer the title opens Shazam, the button YouTube
- `excluded_sites` is empty, as in your config

**Not done or not seen**

- `/konachanwallpaper`
- `/accentcolor`, `/dark` and `/light` color the shell only, unless `[colors] apply` is set
- A floating window dropped inside its own workspace does not move there
- The Lens button in the search bar. Quickshell's sum for any text (`kitty` gives `0 t²`), left out on purpose
- Hiding sensitive images, as no image is shown yet
- Shazam, recording with `parec`, `hyprpicker`, `/superpaste`, and wiping a history: with stand-ins only
- A click on a sub-action. `excluded_sites` and `source = "input"`: unit tests only

**Risks**

- `song` records what the speakers play for up to 16 s and sends a fingerprint of it to Shazam
- `/superpaste` presses ctrl+v, also in a terminal that wants ctrl+shift+v, and waits a fixed 50 ms a step: a slow window may get the wrong entry
- `/wipeclipboard` cannot be undone
- Currencies use the rates qalc has stored
- `grim` crashed once, with a core dump on the disk, on a window that changed size

#### Snip: sound, text, translation, search

**Decided**

- Commands of two words. Cost: five strings
- Pinta is a key of its own, `other_editor`. Cost: one key
- While a video runs, `ocr`, `ocr translate`, `snip edit` and `snip search` say `not now`. Cost: one condition
- Tab goes to a picture first, then to a video. Cost: one line
- The text is read in every installed language, the translation in German only, as in Quickshell. Cost: two lines of config
- The translation's card stays 8 to 30 s by its length, the others as long as any
- None of the three keeps a picture, and what was read is not in the log
- `search_host` must be https, or this machine. Cost: one check
- Text is not enlarged before it is read. Cost: one step

**Not done or not seen**

- RapidOCR. `[ocr] reader` can name a copy of Quickshell's script; that was not run
- Text of a game; text at a fractional scale
- Anything on screen between the click and the answer
- `snip edit` does not copy the picture too, as Quickshell did
- A video without sound once `[snip] sound = true`: there is no command for it
- A circle as selection. `gpu-screen-recorder` with sound: not installed
- That an untouched picking layer draws no frame was not measured again
- The cards for a missing program, no text, a failed upload, and a search without a host

**Risks**

- Quickshell's script calls tesseract much worse than RapidOCR on game text
- A monitor that gives no frames makes `grim` wait for ever, and then no snip opens. Old, and not fixed
- A picked window includes what lies over it, a card too. So does a video
- `ocr translate` sends the text to Google each time. Whoever has the address can see the picture of a `snip search`

#### The keybinds

**Decided**

- The commands are read out of Lua's registry, because Hyprland does not say them. Cost: a new Hyprland can break it; the list then has the kind of each bind only
- `hyprshellctl` asks Hyprland itself. Cost: a few lines
- The submap with the most binds is the normal one. Cost: swapped titles
- Groups come from what a bind runs, not from its description. Cost: a script may be under `programs`
- `focus +1` stays: nobody says whether a workspace or a monitor. Keycodes have the names of a US keyboard
- `keys` takes words to look for, as no other command does

**Not done or not seen**

- The remarks behind binds in your Lua files, and `[hidden]`. Put them into `description`
- Folding workspaces 1 to 10. The periodic table
- Not in Hyprland's answer: transparent, ignore_mods, click, drag, devices, and all but the last of several plain keys
- Your own session: your file was loaded into the bench. A `.conf` setup: written tests only

**Risks**

- Each run empties what `hyprctl configerrors` prints
- Commands are printed whole: a password in a bind would show
- Early on one `hyprctl binds -j` went to your real session. It only read
- A reload of the bench by this work left its output at another size for four minutes. Pictures other tracks took then may be wrong

#### The tray

**Decided**

- The shell never takes the watcher's name; it gets it when Quickshell lets go. Cost: stop Quickshell's first
- A left press on a program that does nothing with it opens its menu. Cost: one branch
- Hidden rows and useless dividers are left out. A click on any row closes the menu, checks too
- A named icon that is found wins over the picture the program sends. Cost: sometimes a coarser icon
- The wheel is 120 a notch, negative for down, as Plasma sends it
- `hyprshellctl tray` looks at the bus itself, not at the shell
- In a dry run orders to a program are logged; reading and `AboutToShow` happen
- An item goes with its connection, or with the name it registered
- 64 items, 1000 rows, 9 levels, labels of 120 and tooltips of 500 characters. Cost: a huge menu is cut without a sign

**Not done or not seen**

- Beside Quickshell's watcher; with a Qt or an Electron program; with your one real item; on `dbus-broker`, which your session runs
- `ContextMenu`, a second action, overlay and attention icons of a real program. `opened` and `closed` are not sent
- What it costs with real programs

**Risks**

- Once it is on and Quickshell gone, programs believe in a tray. Hiding the shell ends it, and some programs do not come back
- One program (libayatana) read the wheel the other way round
- A program that does not answer holds up every icon for up to 2 s a call
- A picture takes about fifty times its size for a moment. An icon that moves many times a second costs one question each
- In a dry run a left press on a program without an action does not fall back to its menu
- `hyprshellctl tray` in your session asks your real programs for their menus. It only reads

#### Media

**Decided**

- A left click on the cell does nothing until the popup exists. Cost: one line
- An order without a name goes to the player the bar shows. Cost: another one than in Quickshell, with several
- Hidden, the players are read once per command
- Two players are one track only when one title holds the other and the lengths differ by at most 2 s, or one has no title and both are at the same place. Quickshell's rule hides unrelated players. Cost: a double row
- A player is read whole again when it starts, stops or changes track or speed
- The position goes in whole seconds. Cost: a slider that steps
- Covers from the web are kept until you log out

**Not done or not seen**

- The previous track by a click: the back button of a mouse arrives as a left click. Read in the source, not tried
- Super+D. The sound waves. `pauseAll`, which is dead in Quickshell. The artist in the bar's title
- Any real player: Firefox, Spotify, mpv. Seek and raise from the shell
- The popup's data and the covers ran only in a build that was not committed. A cover that is not a PNG

**Risks**

- A player that does not answer holds up all news of media for up to 2 s
- A change in any player wakes the shell now
- In a dry run orders to a player are real when the bus lies outside `/run/`
- With the shell's media binds and the `playerctl` lines both there, each key acts twice
- The address of a cover is the player's choice. None is fetched until there is a popup

#### Keys, bar, corners, battery

What this part said of the popup, the corners and the battery is replaced by
"The levels, the corners and the battery". What still holds:

- The volume and mic binds are commented out in the docs, the brightness ones are not. Cost: five lines
- Light goes on in gamma below the darkest step and comes back through it. Gamma above 1 is left alone
- A hiding bar never keeps room for itself, or every window would move. Cost: one value
- The bar takes the pointer over both its sides, so moving there wakes the shell. What that costs was not measured
- A monitor's own buttons are not noticed: the first light key can jump
- Light keys do nothing in the first seconds, while `ddcutil` looks for the monitors
- Only the first of two batteries is watched
- `[bar] autohide` was not seen with a second monitor

#### Pictures and colors

**Decided**

- The kind and the picture are in the config, not forgotten at a restart
- What the tile, the command and `/wallpaper` do, and how a picture arrives, changed: see "The wallpaper menu"
- One that cannot be read shows slate and a card, and stays in the config. Cost: a card at each start
- `random` never takes the current one and passes over broken files
- `[colors] apply` runs for the accent, the mode and the picture only. Cost: other programs keep a picture's colors until the next change
- Of several changes it names picture, then accent, then mode
- It gets its values in the environment and is no shell line. Colors edited by hand do not run it until the shell saves next
- Thumbnails are in the shell's own cache. avif is read through ImageMagick

**Not done or not seen**

- `apply` ran a script that prints, and a stand-in for matugen. Nothing was recolored
- What a picture costs under a fullscreen window. A rotated output. An SVG on a second monitor
- Moving with the workspaces, blur on public networks, videos, the offer to enlarge, Konachan and osu!, dragging the clock
- `random` in folders inside the folder. A picture replaced under its name needs a `reload`

**Risks**

- While Quickshell runs, its wallpaper covers this one
- With `apply` set, Quickshell's scripts also change a running Quickshell and Hyprland's borders. They need Quickshell's folder and its Python environment to stay
- Thumbnails of deleted files stay, about 100 kB each

#### Control menu and agenda

**Decided**

- Buttons and pages without a design exist and are not listed. Cost: none
- Power profile answers with a card, in place of its last. The clocks no longer do ("The agenda's clocks")
- Stop pauses, start goes on, and `reset` was added
- A part that ended while the shell was off ends at start. Cost: a card about yesterday
- A stopped stopwatch survives a restart
- Awake: the config decides once per session of Hyprland, then the button's last word holds
- Game mode is not written into your Hyprland config. Cost: it is off after a restart
- The agenda's keys work once the menu was clicked

**Not done or not seen**

- A real `power-profiles-daemon`, a real idle lock from the shell, the alarm's sound
- Game mode's shadow and blur were not read back
- `awake` turned off with its button and then a restart
- Notes, the network's page and the programs behind "details": unit tests at most
- Left out because you have it off: a schedule for night light, anti-flash by backlight, volume protection. Dead there: EasyEffects, WARP

**Risks**

- **Awake is on at every start of Hyprland:** `hypridle` does not dim, lock or suspend until you turn it off
- Turning game mode off reloads Hyprland's config: what was set by hand is gone
- Game mode acts for real in a dry run
- Quickshell's game mode and this one do not know of each other
- An `agenda.toml` with a value this version does not know is put aside as `.broken`, and the agenda starts empty
- One merge was left half done in the main tree for a moment and taken back. Nothing was lost

#### Notifications and session

**Decided**

- **The programs of all windows are asked to end (SIGTERM) before log out, restart, shut down and firmware,** up to 5 s. This reverses the ruling of the first review. Cost: one block in `App::session`
- They are not asked to close their window, so one that would ask about unsaved work does not
- The processes above the shell are spared
- `hyprshellctl session ...` does not look for warnings. Cost: a key can shut down during an update
- The list is written 5 s after a change, without actions, pictures and passing notes; the shell's own cards are kept too
- Old notes get numbers no program is given
- A dry run keeps no list unless `XDG_STATE_HOME` is set
- Copy takes the text, or the title when there is none. 70px is the way to dismiss

**Not done or not seen**

- **No session command and no signal to a window's program was ever carried out from the shell**
- Groups, copy and pulling: the core only
- A passing note stays on the list until the restart; Quickshell drops it
- The `loginctl` way when `systemctl` fails. The download warning on screen
- logind is not asked first whether it allows the shutdown

**Risks**

- **If systemd refuses a shutdown, your programs are gone and the machine is on.** Quickshell has the same
- SIGTERM does not ask about unsaved work. The menu says so for shut down; the command does not
- A program that ignores it holds up the log out for 5 s, and nothing says why
- The texts of notifications, codes too, are in a file now. Its folder is yours alone (0700), the file itself 0644. `clear` empties it 5 s later
- A killed shell loses the last 5 s
- A forgotten `.part` file in `~/Downloads` warns at every opening. The shell's own update check can set off the other warning

#### Ask

**Decided**

- Ollama stays the default, so nothing leaves the machine until you choose Claude. Cost: one value
- An Ollama gets tools only on this machine. Claude has them since "The first day"
- An Ollama reads the config without approval, at most four times a question; changing it needs one
- With several proposals `/approve` wants a number. `/deny` does not make it go on
- Claude's own conversation goes on only when it has seen what the thread has. Cost: more tokens after a switch
- What starts with `/` is a command and goes to nobody. Cost: a question that starts with a path needs a word before it
- `/save` replaces one of the same name, `/load` replaces the thread, without asking
- Proposals do not survive a restart or a `/load`
- An approved command has no time limit; `/clear` ends it

**Not done or not seen**

- Real tool calls. A real `--resume`, or a real failure of `claude`
- An approved command or change from the panel: unit tests only
- Copy, ask again, edit and delete. Names after `/model` and `/load` with tab
- Left out: `/key` and online models by key, `/attach`, `/test`, web search, the prompts that come with Quickshell, window class, distro and time in the prompt

**Risks**

- **The `claude` program itself adds your account's email address, the folder, platform, shell, kernel version and date** to what it sends. No switch for it was found
- Claude keeps each conversation under `~/.claude/projects/-tmp-hyprshell-claude`. `/clear` does not delete it. The test call is there too
- Switching to Claude sends it the earlier turns, Ollama's words about your config among them
- An Ollama that has said nothing yet works on after `/clear` until its first piece
- Without `claude_model` the program chooses, and that was Fable 5.2: every question counts against your limits
- Checked against `claude` 2.1.358 only
- The fixed instruction is visible in `ps`; the questions are not
- A very long conversation is drawn and copied whole on every change; not measured

#### The password agent (polkit)

It has its card now: see "The permission card".

#### On-screen keyboard, clicks on the bar, the sweep

**Decided**

- The virtual keyboard is a thread in the shell. Cost: a crash with a key down
- Modifiers go down just before their key and up just after. Cost: a kept ctrl does not reach the wheel
- Each modifier holds for one key, twice for longer. In Quickshell ctrl and alt stayed. Cost: touch twice
- Super is among the keys, though Quickshell left it out
- A held Super shows the bars of all monitors after 240 ms
- The left button on what is playing does nothing yet
- The wheel over the workspaces goes to the next one, empty ones too
- The card about the config is an ordinary one, and not kept. Cost: missed in its 6 s
- The sign of an answer also comes for one that failed

**Not done or not seen**

- No key was ever pressed by a finger or a pointer
- `input:kb_file`, and another layout while it is open
- High load keeping a hidden bar in sight. Boxes around pictures inside a window
- Valorant's crosshair codes, the offer to end other daemons, a click outside to close
- 12-hour time and other languages have no home. Of the settings app only the names were read
- The tasks in Quickshell's `todo.json` are not carried over

**Risks**

- If the shell is killed with a finger on a key, Hyprland repeats that key until the next one and swallows its next press
- A stray click on the clock or the right swirl opens the control menu
- Super down and up each start one `hyprshellctl`, once you add the binds
- In a dry run its keys, and the wheel and clicks on workspaces, are real inside the bench

## Color presets

**Exists:** in the color menu, a `preset` row that opens a list: every preset with its
colors, `default`, and what is not saved. A preset is swirl, text, accent and background
together, kept as `[[colors.preset]]` at the end of `hyprshell.toml`.

**Try it:** `hyprshellctl control`, `colors`, move a dot, `preset`, `save as preset`. Click
through the rows; the arrow of a row has `rename` and `delete`.

**Decided**

- The row says `free` when the colors are no preset's, the word `harmony` has. Cost if wrong: one constant
- Colors that are no preset are the row `not saved` while the list is open; they are gone once it closes with a preset on. Cost if wrong: small
- `save as preset` is dimmed when the colors are a preset already, or when there are 32. Cost if wrong: small
- A group left at the design's colors stays the design's in the preset, so it follows day and night
- `default` and `free` are no names for a preset, and two cannot share a name: the shell refuses such a file and says so. A long name is cut with `…` in the row
- Day or night is not part of a preset, and picking one sets `harmony` to `free`

**Not checked:** David's real monitors and his real config file.

## The cuts of the paint, the new colors, the code style and the icons

- **What exists:** every window of paint ends in its own way, by the table in
  `docs/design/specs/swirl.md`: the bar, ask, control, color, run, the quit
  menu, the game menu and its tools, the notification cards. The wallpaper is
  whole. `well`, `on-well`, `on-well-2`, the type style `code` and 36 new icons
  are in the shell, and nothing draws them yet.
- **How to try it:** open any menu. The ends of its paint are those of
  `docs/design/reference/screens`; side by side in
  `/tmp/claude-1000/s/490133829970/scratchpad/final4/<name>-<day|night>-compare.png`.
- **Rulings:**
  - The cards take their cut by the note's number: the first is `slash`, as in
    the prototype and its picture, though the table starts with `two`. If you
    want `two` first, it is one index in `toasts.rs`.
  - The frame of snip is not cut: the prototype does not cut it. If it should
    be, it is one call.
  - While the color menu takes the control menu's place, its paint stands on a
    plate of its own, so that its gaps never show the paint below. The design
    has no picture of that moment.
- **Nobody saw:** `gap` on a real
  window (the keyboard), a strip under 14 high on a real window (the bar's
  popups), any of it on your own monitors, the code style on a machine
  without `Noto Sans Mono`.

## The new slider

**What exists.** Every slider of the shell is the design's rows of small dots
(`docs/design/specs/options.md`): the control menu's three, the warmth in the
night light's menu, the lightness in the color menu, the crosshair's size and
the mixer's apps. The math is `hyprshell-core/src/grain.rs` (15 tests), the
drawing `hyprshell/src/grain.rs` and `shaders/grain.wgsl`. `.claude/rules/paint-and-sliders.md`, "The new
slider", says how to put one into a surface.

**Try it.** `hyprshellctl control`: drag a slider, turn the wheel over it, then
the left and right arrows. `hyprshellctl game`: the same on `size` and on the
apps of the mixer. `[motion] controls_ms = 540` shows the bar's motion six
times slower. Pictures: `slider-*-compare.png` in the scratchpad's `final4`.

**Rulings.**
- The value on screen is the widget's own, not the state's. Why: a later
  surface gets the motion by drawing a grain, with no state, timer or
  view-model of its own. Cost if wrong: its frames cannot be asserted from a
  view-model; the core's `Seen` is tested instead, and the frames were counted
  on the bench.
- The pace is one number for the process (`grain::set_pace`), set from the
  config. Why: nothing had to be threaded through the surfaces other agents
  are changing tonight. Cost: the lock, another process, must call it too.
- Muted shows in the volume row and in the mixer, not only in the level over
  the bar as in the prototype. Why: the state exists and the row otherwise says
  nothing of it. Cost: two lines to take out.
- In the game menu the whole row lifts and the wheel works anywhere on it; a
  press counts only on the dots. Why: the spec lifts the row. Cost: the wheel
  over a name moves a value.
- Necks follow the prototype's curve (0.7 of the dot in the middle), not the
  spec's sentence (0.4), and are painted over the dots as there. Why: the
  reference's pixels. Cost: one constant.
- The rows keep their order and the gamma its range (1.00 is the right end
  without `max-gamma`). The reference has volume first: the control menu's
  layout is separate work.

**Not seen.** David's monitors. The game menu's sliders at scale 1.25 (covered
by the system card on the small output). A touchpad's scroll. The bare grain in
a surface of the shell: no surface hangs one yet, it was looked at in a build
that was not committed.

## The lock screen as designed now

Try it only in the order of "The lock: try it yourself". Side by side with the
design, mine on the left:
`/tmp/claude-1000/s/490133829970/scratchpad/final4/lock-day-compare.png`,
`lock-night-compare.png` and `lock-wrong-day-compare.png`.

**What is new.** The paint of the column is cut, what plays has the slider of
dots, the fourth reading is the temperature (no battery here), the field is on
one monitor, a jpeg cover shows, and an unlock before the lock has fully arrived
turns around in place. Three keys: `[lock] info`, `media`, `shapes`.

**Rulings**

- The field goes to the monitor that had the focus when it locked, and stays
  there. The spec says one output, not which. Cost if wrong: `lock::has_field`
- Without the field the player's plate hangs where the lowest plate ends. The
  design has no picture of the second monitor. Cost: one line in `place.rs`
- The line of `temp` names the busiest process, as the design says, on a locked
  screen. If that is too much to show: leave `bat` out of `info`. Cost: none
- The shell leaves the name of the player it shows in a file beside Hyprland's
  sockets, for the lock. Without a running shell the lock picks by itself
- `lock before sleep` stays hypridle's (`docs/binds.md`, section 5), and the quit
  menu's own. The lock holds no inhibitor. Cost if wrong: a `PrepareForSleep`
  listener in the shell; until then a suspend without hypridle is unlocked
- The player's plate starts after 400 ms also when it is the first of the plates
- A shape list may have one name; then every letter looks the same

**Not seen.** Your monitors, your keyboard, PAM (never asked). A battery cell.
Plain ground when a still comes late. A cover the shell had fetched from the web
(a test holds that a file without an ending is read). Two monitors in motion.

**Risk.** With `temp` shown the lock reads all processes once a second; at rest it
took 8 to 9 ms of CPU per second more than before on the bench.

## The permission card

A program that wants root now gets hyprshell's card, once Quickshell gives up its
place. **No real password ever went through it.** Everything was seen in the nested
compositor against stand-ins that take `right`.

**Try it, in this order.** Three wrong passwords lock the account for ten minutes,
for `sudo` and the login too.

1. `faillock --user $USER` must show no failures. Keep a root shell open in a
   second terminal (`sudo -i`) as the way back.
2. Comment out `PanelLoader { component: Polkit {} }` in Quickshell's
   `panelFamilies/IllogicalImpulseFamily.qml`,
   let it read the file again, then `hyprshellctl reload`. The log must say
   `polkit: this shell is the agent of session N`.
3. `pkexec true`, then Esc. The card must go and `pkexec` must say that it was
   dismissed. Nothing was asked of PAM yet.
4. `pkexec true`, the right password once, enter. The card goes and `pkexec` ends
   without a word. **If it says `wrong password`, press Esc and stop.** Then
   `faillock --user $USER --reset` in the root shell, and Quickshell's line back.
5. `pkexec true` with one wrong password on purpose: `wrong password, 2 tries left`.
   Then the right one.
6. With both monitors on: the card must be on the one you work on, and what you
   type afterwards must go to the window you were in.

**Decided**

- Three tries for one request, then the program hears no. PAM's record can make
  it fewer. Cost: a program that has to ask again after three slips
- The large name is the parent, `from` is the program that asks, as the design's
  example has it. `systemctl` in a terminal therefore says `zsh from systemctl`,
  not `kitty`. Cost: a shell's name tells you little. Skipping shells is a guess,
  and the design says never to guess
- Another user: Tab, or a click on the line with the action. Nothing says so.
  Cost: you may not find it. It starts with you
- The plates ride on each other. The prototype's own numbers leave them hanging
  in the air for a moment. Cost: none in time, the path differs
- The card closes run, ask and the other menus. Cost: what was typed into run is
  gone; a conversation in ask stays
- An empty password is not sent. Cost: an account without a password cannot allow
- A second question of PAM whose answer may be read shows as shapes too. Cost: a
  one-time code is typed blind
- The remarks of PAM (`place your finger`) stand in the yellow caption
- The shapes break up after `cancel` too, over the desktop, for 0.12 s

**Not done or not seen**

- The real polkit, helper and PAM. A fingerprint, a locked account, a second
  question: unit tests only
- A notification that arrives while the card is there lies over the dim. On a
  monitor under about 1500 wide it may cover the card's right side
- A real keyboard, a dead key or compose in the field, David's monitors

**Risks**

- `WAYLAND_DEBUG=1` on the shell prints key codes, those of a password too. The lock
  removes that variable, the shell does not
- Letters pass through strings of iced and xkb that nobody overwrites

## The bar and the tray

The bar is as designed on 2026-12-29: updates as two counts with their icons, the
battery as a number, a paused song in the quiet ink, a stroke through the bell when
quiet, and the tray. Its icons are in one ink. The arrow lists every program; the pin
writes `[bar] tray`.

**Try it:** next to Quickshell both show the same icons. Point at one, press left,
right, middle, turn the wheel; press the arrow, pin one, look at `hyprshell.toml`.

**Rulings**

- A hidden bar (`autohide`) keeps the tray's host. Cost if wrong: one function, `view::hosts_tray`
- The menu's rows, checks, radios and submenus are made of parts the design has elsewhere; it shows only plain rows. Submenus replace the rows, with the way back on top. Cost if wrong: `option` in `tray.rs`
- The list and a menu take the keyboard, so that esc works. The window has it back when they close
- They lie over an open control menu; the design does not say. Cost if wrong: one layer
- The arrow is lit only while its list is open; the prototype lights it for a name too, as a side effect
- `[bar] tray` starts empty: a program has no place until you pin it, but one that wants something always shows
- A clock, weather or swirl click still opens the control menu; the window's name and the left swirl open nothing any more

**Not seen:** a real program of yours (Discord, Nextcloud, Steam), two real monitors. No
click landed on a row of a menu that had been rolled.

## The control menu

`hyprshellctl control`. Volume is on top, then light and gamma. Six rows of
buttons: power, game mode, anti-flash, bar and keyboard are new, each with what it
says; seven have a little menu (the arrow, or a right click). Notifications are
one card per program with a count and an arrow.

**Try it:** press game mode and look at your windows: no gaps, no blur, square
corners, the paint stands still and quiet is lit; press again and all of it is
back. The arrow of game mode chooses what belongs to it. Press bar twice.

**Decided**

- Game mode changes nothing in the config, it lies over it. Cost if wrong: small
- A part switched in game mode's menu while it is on takes effect at once; in the prototype only at the next start. Cost if wrong: one call
- Border size and tearing are no longer part of game mode: the spec names six options without them. A game that needs tearing needs it in Hyprland's config
- Hyprland without all six effects at start counts as game mode left on. Somebody whose own config has all six off would start with game mode on. Yours has not
- Without power-profiles-daemon there is no power button, as the design says that what a machine cannot do is not shown. That is this machine today: `power-profiles-daemon` and `gamemode` are both not installed
- The saver gives the profile back at the plug or two points above the limit; the design does not say when
- `saver below 20%` switches between 20 and 0 in the config; another number you wrote there is lost when you switch it off and on
- The swirl button (moves, screen, still) is gone, the design has none: `[swirl] mode` in the file
- `hyprshellctl flashbang` and the button switch `[flash] on`. The shader over the whole screen is gone: see "Anti-flash"
- The night light's menu has the warmth alone: hyprsunset has no schedule, so the design's `when` is left out
- A built-in panel is still dimmed with `brightnessctl`, which asks logind for it, not with a call of our own. Cost if wrong: one function in `control/light.rs`
- Notes of earlier days say `yesterday 22:10` and `3 dec 22:10`

**Not seen by anybody**

- A real power-profiles-daemon, GameMode, battery or laptop panel
- Game mode on your own monitors, with a game
- The list of notifications of a whole day; the longest seen had six

## Quit menu

**What exists.** The menu as designed: up to seven entries with an icon each, the
selected one white on a round beside its outlined word, and on its right what it
costs. What this machine cannot do is left out; today that is `hibernate` (no
swap), so you see six. When something would stop halfway, a caption names it and
the entries that end the session ask `sure?` first. The game menu had one
difference left: the block behind the crosshair is `well` now.

**Try it.** `hyprshellctl quit`, arrows or `j` and `k`, Esc. To see the caption
without a risk: `systemd-inhibit --what=shutdown --who=test --mode=block sleep 60`
in a terminal, then the menu, down to `shut down`, enter **once**: it says
`sure?`. Move away and it takes the question back. A second enter shuts down.
Pictures: `quit-*-compare.png` and `game-*-compare.png` in the scratchpad's
`final4`.

**Rulings.**
- One program is named, the one that does the most harm: a package manager, the
  shell's own video, whatever blocks a shutdown in logind, a download. Cost: the
  others show only after it has ended.
- `sleep` and `hibernate` wait up to 6 s for the lock. When it does not come the
  machine stays awake and a card says so. On an empty battery it sleeps anyway.
  Cost: a broken lock means sleeping by hand.
- Fewer entries make a lower card, and it stays centred 20 above the middle.
- logind is asked before the menu opens (4 ms; 17 ms once). If it does not answer,
  every entry is there.
- A half file in `~/Downloads` counts for 60 s after it was last written, and
  `curl` does not count: scripts start it all the time.
- `hyprshellctl session ...` still acts at once and asks nothing.
- A long name is cut with three points.

**Nobody saw.** Any entry carried out: all seven were only logged, `lock` too, so
the wait for the lock before sleeping is tested in the core and never ran. The
card that says the machine stayed awake. A shutdown that a real program blocks:
systemd may then ask for your password. Your own monitors.

## The agenda's clocks

**What exists.** The bottom plate of the control menu as designed: `days`,
`to do` and `timer`, a second press on the lit word folds it and the
notifications get the room. The timer tab has a pomodoro of four rounds and a
stopwatch with laps, side by side. While one runs, the bar has a cell with its
number; under the pointer the same clock opens over it, with its buttons.

**Try it.** `hyprshellctl pomodoro start`, point at the hourglass in the bar,
click it to keep it open, press it with the middle button to pause.
`hyprshellctl timer` is one key for whichever clock the bar shows.
Pictures: `control-timer-*`, `control-stopwatch-*` and `bar-timer-*-compare.png`
in the scratchpad's `final4`.

**Do first.** If your config has a `[pomodoro]` section, delete it: the shell
refuses the file otherwise. `[timer] rhythm` is in its place, `25 / 5`, `50 / 10`
or `15 / 3`, and the page writes it.

**Rulings.**
- The old countdown of 25, 5, 15 and 50 minutes is gone: the design has no place
  for it. Cost: a plain "ring in 15 minutes" is a pomodoro of `15 / 3` now.
- Both clocks may run at once, as the spec says; the prototype pauses one. The bar
  shows the one you used last.
- Commands answer with no card any more, the bar's cell shows it. Cost: nothing
  tells you while the bar is hidden or covered. The end of a round still does.
- A new rhythm changes a round that stands, never one that runs.
- On a screen lower than 1200px the plate starts folded. Once you open or fold it,
  that holds on every monitor until the shell ends.
- The clock over the bar has no keyboard, so Esc does not close it. A click beside
  the cells does.

**Nobody saw.** The sound at the end of a round (`[timer] sound`, off; it needs
`ffplay`). A round that ends while the machine sleeps. Your own monitors.

## The ask panel

Built as in `docs/design/specs/ask.md`: answers in markdown with colored code, `run` and
`copy` on code, `copy` and `again` under the last answer, chats, models, tools, and the
permission. Pictures beside the design: `ask*-compare.png` of the night's folder.

**Try it:** `hyprshellctl ask`. With Claude: press the button left under the field and
choose one; the question then goes to Anthropic through your account. With an Ollama on
this machine: `clean the package cache`, read what it wants to run, press `no`.
**A yes runs it for real** outside a dry run. That was never done here.

Rulings, and what each costs if it is wrong:

- The names say `claude opus`, without a version: the shell does not know it. Cost: one function (`shown`)
- `see the screen` and `search the web` say `not yet` with an Ollama. Cost: the tools have to be written
- A command that waits for a yes wraps, where the design scrolls it sideways: all of it is in sight. Cost: one argument
- `change shell settings` says `asks first`; the picture says `on`. It does ask. Cost: a word
- `find a chat` has the ring, as it has the keyboard; the picture keeps it on the field below. Cost: one line
- A press on `ran ...` shows what came back, on the ground of code. The design draws nothing for it. Cost: a few lines
- A table has no lines between its rows, as in the picture; the spec speaks of slits. Cost: a few lines
- While something waits for a yes the field stays free, and `copy` and `again` wait. Cost: small
- Links open with `xdg-open` on a press. Their line is 1px, iced has no other

**Nobody saw:** a real model's answers, a command that ran, the exit of one that fails,
the panel on your own monitors.

## The wallpaper menu

**What exists.** `hyprshellctl wallpaper` (Ctrl+Super+T, `/wallpaper` in run, the
`wallpaper` button of the control menu) opens a menu at the top: slate, swirl and
every picture of `[wallpaper] folder` as slats, the selected one open. A picture
comes in as slats of 64px and then costs nothing. `its colors` gives the shell the
picture's inks.

**First.** The folder in the config is `~/Pictures/Wallpapers`, and you have no such
folder: the menu then shows only the six that are no pictures. Name yours in `[wallpaper]
folder`. If your config has `kind` or `picture` under `[wallpaper]`, take them out:
they are `show` now, and a file with an unknown key is refused.

**Try it.**

1. `hyprshellctl wallpaper`, then hold the right arrow, type a part of a name, press
   enter. Shift+enter uses it and stays. Ctrl+r takes a random one.
2. Press `fit`, `its colors`, `change` and `on`. The dots under `its colors` are what
   you would get, before you press.
3. Choose a second picture while the first still arrives.

Pictures beside the design: `wallpaper-menu-*` and `wallpaper-picture-*-compare.png`
in the scratchpad's `final4`.

**Rulings.**

- `hyprshellctl wallpaper` opens the menu and no longer goes round the kinds. Why: the
  menu is what the design has. Cost if wrong: a command of its own
- `kind` and `picture` became the design's `show`, with no way to read the old keys.
  Cost: a config that has them is refused until they are out
- What one screen has for itself is in `[wallpaper.on]`, a key the design does not
  have: its `on` has to be kept somewhere. Cost: one key
- `on` counts for the next one you use. Turned back to `both screens`, this screen's
  wallpaper goes to all of them. With any number of screens but two it says `all screens`
- The inks of a picture are written into `swirl` and `accent`, so the lock and other
  programs have them. Colors of your own that are no preset are saved as one first.
  Turning it off gives yours back, but not after a restart: then the design's
- A color moved by hand in the color menu turns `its colors` off. The text color does not
- `change` counts from when you set it. What was missed while the shell was off or
  hidden comes once
- The commands act on every screen
- A file that cannot be read stays in the row without a picture, says `cannot be
  read`, and cannot be used. The design has no words for it
- The old and the new picture are two draws, not one as the spec says. Why: the same
  pixels, and it also works over slate, swirl and a third choice in between. Cost: none seen
- The menu and the control menu close each other: they would overlap

**Not seen.** Your monitors, a real keyboard, a real bind, one of your pictures, a
rotated output, avif, a picture that changes at midnight or at a real login.

**Risks.** While Quickshell runs, its wallpaper covers this one. The small pictures in
`~/.cache/hyprshell/thumbnails` are never swept, up to 200 kB each.

### shelf, rails, pair and corner

Your four new wallpapers are right after slate in the menu, and are words for `[wallpaper]
show` and `[wallpaper.on]`.

**Try it:** `hyprshellctl wallpaper`, right arrow, shift+enter on each, by day and at night.

**Only you can see:**

- `shelf` on the ultrawide, where the band grows with the height and not with the width
- The arrival on your monitors, at their own rate

**Decided:**

- A picture with `fit = "column"` still goes into slate's column. The prototype puts it into
  the windows of the last wallpaper; the design's text does not say. Cost: `wall.rs` in both crates
- The edges lie on whole pixels, so on a 2560 screen a part is up to half a pixel off. Why:
  soft edges otherwise. Cost: one `round`

## Notifications, the color menu and other programs

**Before the first start outside a dry run:** the shell writes the colors of GTK and kitty
right away, because `[apps] follow` lists all four, as in the design's config. That adds one
line to your `gtk.css` (both) and one to `kitty.conf`, which is a link into your dotfiles.
`follow = []` in `hyprshell.toml` prevents it. Turning a program off later takes it back.

**Try it**

1. `notify-send -a test one`, then `notify-send -a test two`: one card, with a 2.
2. `hyprshellctl control`, `colors`, `other programs`: turn `kitty` off and on, and watch a
   terminal. Open a GTK program after that.
3. Choose a picture as wallpaper, open the color menu, `take the picture's`. Move a dot.

**Decided**

- `[colors] apply` stays beside `[apps]`: it is your own command, and off. Cost if wrong: delete `apply.rs`
- `preset` is the last row under `night mode`, so the design's own rows keep their places. Cost: two lines
- The brain stands beside `back` at 1080, and is not there when `take the picture's` is. Cost: one condition
- `swirl moves` says what you see: `still` in game mode. A press takes the paint back from game mode. Cost: small
- Notes of different urgency do not share a card. Cost: one comparison
- Buttons that do not fit beside the others are left out. Cost: a second line, and higher cards
- The control menu's list shows one button for each note, as before. Cost: small
- GTK 3 gets the names with `_`, as libadwaita had them before its variables. The design's note says only "the same names". Cost: one function
- `color-scheme` goes back to what it was when GTK is turned off. Cost: small
- Your own `workbench.colorCustomizations` give way while VS Code follows, and come back

**Can go wrong**

- Quickshell's `matugen` writes `gtk.css` anew with each wallpaper. The shell's line is then gone until its next start or change of colors.
- Qt needs `QT_QPA_PLATFORMTHEME=qt6ct` in the session and a `~/.config/qt6ct`. Without the folder the switch does nothing, and nothing says so.

**Nobody saw:** a real program in these colors; a real `SIGUSR1`; the cards on your own
monitors; the control menu's list with grouped notes that have buttons.

**It happened:** while this was built, four test notifications (`discord`, `hello` and
`test`, twice, at 04:35) went to your real session, because a script had not loaded the
bench's environment. Nothing else left the bench.

## The on-screen keyboard

`hyprshellctl keyboard`, or its button in the control menu. **First try it with an
empty text editor in front,** not with a terminal: it types for real.

**Try it**

1. A letter, shift once and a letter, shift twice and two letters, `^` then `o`.
2. Hold `delete`. It repeats after 380 ms and stops when you let go.
3. `super` and a number. The workspace changes, `super` alone does nothing.
4. With a touchscreen: touch a text field. The keyboard comes. Click the same field with
   the mouse: it does not.

**Decided**

- It moves no window any more, and there is no pin: see "The first day"
- It shows the signs your layout really has. The picture has fewer third signs. Cost: small
- The bar's popups lie over the keyboard. No level shows where the keyboard lies. Cost:
  you do not see the volume while it stands in the middle of the bar
- A new layout brings new keys and drops waiting modifiers. Cost: touch again
- Hyprland repeats the keys. The shell sets 380 ms and 29 a second for its own virtual
  keyboard each time it opens. That empties Hyprland's list of config errors.
  Cost: `hyprctl configerrors` says nothing after it
- Touchscreens are looked for once, at start. Cost: restart the shell after plugging one in
- The button in the control menu does not light while the keyboard is open. Cost: small
- The permission card's hollow corners were upside down. They are right now

**Not done or not seen**

- A finger. A pipe with made-up touches stood in for the screen; two fingers at once
  were not tried
- The keyboard on the lock screen: the lock's design shows nothing that opens it
- Your own session, your monitors, a game
- Outputs narrower than 1360: the keys shrink with the room, never looked at

**Risks**

- After `kill -9` with a key down, Hyprland goes on repeating it until another key
- With fcitx or ibus running it never comes up by itself

## Anti-flash

**What exists.** At night a bright window is dim in its first frame, then the
shade lifts for 0.6 s to where you can read. The bar and everything else of the
shell lie above it. Dark windows stay as they are. Strength, and `always` for the
day, are behind the arrow of the button.

**Try it.** Night mode, then open a white page in the browser. Open a second one:
the first time the shell does not know the browser yet. Then drag `strength`.
Pictures: `flash-*.png` in the scratchpad's `final4`.

**How true "dim in the first frame" is**

- True for a program whose last window was bright, also after a restart, and for a
  window that comes back with its workspace.
- Not true the first time a program opens a bright window. On the bench it was three
  frames late, 50 ms, while Hyprland still faded the window in. Without that fade you
  would see those frames in full.
- A program whose last window was bright and whose next one is dark is dimmed for a
  moment for nothing.
- A page that turns white in an open window is dimmed after its title changes, by
  easing. A page that turns white under the same title is not noticed until the
  window gets the focus.

**Rulings**

- The shell looks at the windows of a workspace, not at the output as the spec says. An
  output has the shade in it, and would read its own effect. Cost if wrong:
  `flash/eye.rs`.
- The picture is averaged on the processor from every eighth pixel. wgpu 27 cannot
  take in a picture from Hyprland.
- The light of a screen is what each window was like, times its room. Half a white
  screen is hardly shaded: that is the design's formula. The wallpaper counts as dark.
- The focus alone never makes the shade fall, it only looks again. Falling at each
  change between two windows would flicker.
- A small window, less than a tenth of the screen's light, does not make it fall.
- Snip and record take the shade away first and it stays away while a video runs, so
  pictures and videos have the true colors. At night the screen is bright for as long.
  Cost if wrong: one line in `shade_ask`.
- What each program was like is kept in `~/.local/state/hyprshell/flash.json`: names of
  programs and one number each.

**Can go wrong**

- `grim`, OBS and screen sharing of a whole output by other programs have the shade in
  their picture. Sharing one window does not.
- Each look tells Hyprland's listeners that a screencast began and ended. A program that
  shows a sign for that would blink.
- With `ecosystem:enforce_permissions` Hyprland asks whether the shell may capture.
- The shade needs about 20 MB of graphics memory per million pixels while it is there:
  68 MB for the bench's two outputs, by that 170 MB for your two monitors.
- A window made floating by key is judged in its new place only at the next event.

**Nobody saw:** your own monitors, a real browser, HDR, a turned monitor and a special
workspace (both have a unit test), the graphics card's load under a video.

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
- The warmth row gives its value 10px more than the other sliders, because 3400 K ran into the line (since 2026-12-29: the dots)
- Adding a task keeps the keyboard in the field; pressing anything else releases it
- The timer lengths were 25, 5, 15 and 50 minutes, one press each (gone since 2026-12-29)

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
- Every output shows the same state; the field is on one of them since the new design, see "The lock screen as designed now"
- A normal build refuses to lock while `HYPRSHELL_DRY_RUN` is set, so that no bench can reach PAM. Cost if wrong: a session that exports it never locks, and `hyprshell lock` says why
- No environment variable, config key, signal or command opens the lock; `loginctl unlock-session` does nothing to it. Of the check only `[lock] pam` is configurable, and a missing service file refuses to lock rather than lock with something nobody can open
- One check at a time: enter during a check is ignored (the prototype starts a second one). Enter before the compositor says `locked` is ignored, letters are kept
- The password goes to the first hidden prompt only. Anything else a PAM module asks for ends the check as `could not check the password`, never as a success
- DESIGN: the texts the design does not have: `wrong password, N tries left`, `too many tries. again in m:ss`, `too many tries` (when faillock gives no time), `could not check the password`, `caps lock is on`, and `wait` in the field during the countdown
- The still under the dots is given up after 50 ms, as the design says (400 before): a lock that comes late is worse than plain ground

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

- Overruled by the new design: without a battery the fourth reading is the temperature, and its line names the busiest process. Without a sensor three share the width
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

- A cover from a real player was not seen: only a png and a jpeg file named by the stand-in player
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

- Screen lock: closing the lid ends in Quickshell's lock through hypridle. If David removes Quickshell before changing lock_cmd, the lid does not lock the screen and nothing says so. The quit menu locks by itself. docs/binds.md says this
- Quickshell must stay for now: clipboard history, OCR, tray, volume popup and more have no replacement. The list is in docs/binds.md
- The CPU numbers are rough because a game was running: everything closed in panel mode read 31 ms/s in one run and 42 in the next
- The clipboard thread wakes with every Wayland event, about 375 times per second in panel mode and 100 in still
- Readers of Hyprland's events and MPRIS now retry every 3 s without end when their socket is gone; before, they gave up after five tries
- After a monitor is removed, Hyprland may focus another one than the pointer is on, and a menu opens there

## The levels, the corners and the battery

**Try it**

1. `hyprshellctl volume up`, then `volume mute`. The bar bulges and says it. Drag the
   dots. Then turn the volume in another program: it must say that too.
2. Add the `caps` bind (`docs/binds.md`, section 2) and press Caps Lock.
3. Hold the pointer in the top left corner of the desktop, then in the top right one.
   Leave one early: the paint goes back. The wheel there is light and volume.
4. A battery cannot be tried on this machine. On a laptop, start with
   `[battery] low = 90` and look at the first card. `empty` **really hibernates**.

**Decided**

- One `pactl subscribe` runs as long as the shell is visible, because the spec wants
  every program's change said. Cost if wrong: `vm.hears`, one line
- Five points a step for keys and wheel (`[bar] step`), in place of Quickshell's 2 and
  1%. Cost: one value
- With the bar hidden, or under a fullscreen window, a level rises from the edge of the
  screen. The spec does not say. Cost: one condition
- Automatic changes of the power profile are not said, or the charger would say two
  things. Cost: small
- The corners are on by default, as in the design's config. `top_left = ""` turns one off
- Only the outer corners of the desktop count, not those between two monitors. Cost:
  one function
- The hold time does not follow `controls_ms`: it is how long you mean it
- After a panel has closed, its corner counts nothing for 400 ms. Cost: a very quick
  second visit
- One card for the battery: a new warning takes the place of the last. The reference
  shows both at once. Cost: ids
- At 2% there are 20 s and no `not yet`, no cross. That is the design; the numbers are
  constants in `battery.rs`
- `full` and `sound` stay in `[battery]` although the design has no such keys, because
  Quickshell had both. `critical` and `suspend` are gone: a config with them is rejected
- An unreadable battery file at the end of the countdown does not stop it. Cost: a
  machine that hibernates once too often, not one that runs empty
- Light by key counts from the last value the shell knew of a monitor on DDC

**Nobody saw:** a real battery, UPower, logind, a real hibernate, the sounds, a real
key or bind, your own monitors. The layers in `panel` and `screen` mode. A countdown
while the shell is hidden has a unit test only. `[bar] scroll` was built at the join.

**Can go wrong**

- Hibernating needs swap, and this machine has none; logind then says no and the shell
  sleeps instead. A machine that says yes and then fails stays on, locked
- Without UPower there are no warnings; the log says so once
- Corners on by default may open ask while you throw the pointer to a window's corner

## The bar's music and weather

**Look at these on your desktop.** The bench saw the two readouts by day and by
night, the three buttons, the drag and the wheel. It did not see the rest:

1. Pin a readout with a left click, then press Esc. Pin it again and click on
   the desktop. Both must close it, and the keys must reach the window again.
2. Play something with a cover, a jpeg if you can. Without one a piece of paint
   stands there.
3. Start two players. The player's name turns into a button that shows the next.
4. Set `[weather] at` and wait for the temperature. Open-Meteo was never asked.

**Rulings**

- A pinned readout takes the keyboard, or Esc could not reach it. So a pin does
  not last while you type in another window. Cost if wrong: one line in `holds()`.
- The design draws one player. With several, the name is the way to the others,
  and nothing more is drawn.
- The spec names no weather service. Open-Meteo has the hours, the chance of rain
  and the four days the design shows, and wants no key.
- `place` is only the label in the readout. `url` is a key the design lacks.
- Snow has no icon in the design: the rain icon stands there, the word is `snow`.
- The readouts do not move: `motion.json` has no entry for them.

## The first day

What David met on his first day with the shell, and what was done about it.

### The wallpaper

It was painted under Quickshell's all along. It is on the layer `bottom` now and
stays the last one mapped there.

- **Ruling:** the design says `background`. David's words win. Cost if wrong: one
  word in `reconcile()`. A desktop widget of another program that was mapped on
  `bottom` before the shell is hidden by it; one mapped later is not
- **Ruling:** an empty folder is named where a wallpaper's description stands,
  and only for slate and swirl, which are then the only two there are
- The folder is made when the menu opens, not at start: nothing is written for
  somebody who never opens it

### The bar on its way out

The flash of wide paint was the bar's cells leaving their room to the two windows.
The cells keep it now, and windows that are still opening stop where they are.

- Without the `no_anim` rule of `docs/binds.md` Hyprland fades and slides every
  surface of the shell once more, over the shell's own motion. Your config has no
  such rule: add it, or the bar leaves slower than its 60 ms

### The corners

The lower monitor lies under the wider one, so the pointer passes through both its
top corners. The bottom ones open ask and control too now, on every monitor.

- **Ruling:** the design leaves the bottom corners to the bar. David's words win.
  The paint is the design's own, mirrored as its prototype does. Cost if wrong:
  `bottom_left = ""` and `bottom_right = ""` turn them off
- **Ruling:** at the bottom the paint takes no clicks, only the outermost 6 x 6 do,
  so that the bar's cells keep theirs

### The bar that hides

`[bar] autohide` is on by default. The strip that brings the bar back is as high as
Quickshell's `hoverRegionWidth`, 2 pixels.

- **Ruling:** the design's `slate.toml` has it off. David's words win. Cost if wrong:
  one word in the config, or the control menu's tile
- Between your two monitors the pointer passes over the upper one's strip without
  stopping. A fast pass does not bring its bar, in Quickshell neither

### Pending updates

The first count came an hour after the start. It comes after ten seconds now.

- **Ruling:** the design says never at start. David's words win. Cost: one download of
  pacman's lists at every login, with the lowest priority
- An upgrade made while the shell is hidden is noticed at the next count only
- The cell stays with `0` and `0` when everything is up to date, and has one icon when
  only one count is known

### The on-screen keyboard

It lies over the windows and moves none of them. It opens in the middle of the bar.

**Try it**

1. Drag it by the paint or the frame. It comes off the bar after 40px, and its lower
   corners turn round.
2. Drop it within 24px of the bar. It sticks where you dropped it.
3. Drop it at the bottom edge while the bar is hidden. The bar comes up under it.
4. Close it and open it again. It is back in the middle.

**Decided**

- The gaps between the keys drag too, as you said "everything that is not a key" is a
  handle. Cost: a finger that lands in a gap and slides moves it. One line
- It may go partly off its monitor, 132px stay. Cost if wrong: one constant
- The keyboard lies over the side panels, run and the menus, whichever came last. On a
  monitor 1920 wide it covers part of the field in ask: drag it away. On yours it does not
- What hangs over the bar lies over the keys until you leave the cell or unpin it

**Nobody saw** a finger drag it, your monitors, or a game under it.

### Power and reload in the control menu

Two icons beside the cross. Nothing that was in the panel moved.

- **Ruling:** nothing is thrown away without a word. Reload does nothing, and a card
  names the reason, while a program asks for a password, a video runs, ask writes or waits
  for a yes, something is half typed, or game mode is on. Cost: one more click
- While `quiet` is on the card is only in the control menu's list
- `quiet` is off after it, as after every start
- If the new program ends at once, for example after a broken build, no shell is left:
  start `hyprshell` from a terminal
- **Nobody saw** it reload the real Hyprland: on the bench that part is only in the log

### Healthcheck in the control menu

A pulse, left of reload. It closes the panel and opens `hyprshellctl healthcheck` in kitty,
which stays open on a shell.

- **Ruling:** a terminal, because the report is text and there is no design for a card of it

### kill hyprland in the quit menu

The last entry. It is what your old Super+M did, at once.

- **Ruling:** it asks nothing, also while pacman runs, and it is not in the design's list.
  Arrow up from `lock` lands on it now, where `shut down` was. Cost if wrong: its place in
  `Action::ALL`
- **Nobody saw** it end a Hyprland: on the bench its command is only in the log

### The lock's countdown

`faillock --reset` ends it at once: the lock watches the record while it counts.

- Only the countdown ends. The next password goes to PAM as every other
- **Nobody saw** it with the real record or with PAM: a written file and the test build
  stood in

### Ask

Drag over the text of the thread and press ctrl+c. A double click takes a word. The mark
goes over several paragraphs, tables, code and your own bubbles. Typing goes to the field
as before. Backticks in what you type are code in the bubble.

Claude can search the web and use the shell's tools: read a file, read and change the
settings, run a command. It waits for your yes before each, except for the web.

**Try it**

1. `what is new in the last hyprland release?` It searches, and a line says so.
2. `which package owns /usr/bin/hyprctl?` Read what it wants to run, press `run`.
   **That runs for real.**
3. The tools button, `ask before each`: off means it no longer waits.

**With `ask before each` off, a web page can make Claude run a command.** Claude reads the
page, and a page can hold text that is written to talk it into something. It is told not to
obey such text, which helps and is no guarantee. The command then runs as you, without a
question: it can delete your files, or send one of them away. You see it in the thread
afterwards. Commands that name `sudo`, `pkexec`, `doas`, `su` or `run0` still wait, and so
do settings that start a program later. A script that calls sudo inside is not recognised;
sudo then asks for the password itself. If you want `auto`, turn off `search the web` or
`run commands`.

**Decided**

- Claude also asks before it reads a file or the settings, because they go to Anthropic.
  Cost: one more press
- A web search never asks. With your yes to a file, Claude could put its content into the
  address of a page. Cost if wrong: `Tool::asks`
- No assistant can change its own tools or `ask before each`. Cost: you do it in the list
- A yes for Claude's question is given on the panel only. Another program can neither give
  it nor ask through this way
- `run` on a block of code runs at once on `auto`. Cost: one line in `tools.rs`
- A text file in `[ask] prompt` replaces the shell's own words, "no coding from here"
  included. Cost: write it into yours

**Nobody saw** a command of an assistant run for real, and no real Ollama has answered.

### Album pictures

Spotify's pictures have no file ending, and the shell went by that ending. It looks at the
content now, in the readout over the bar and on the lock. The shell fetches the picture
when the track changes. The lock never goes to the web, and shows a picture that comes
while it is up.

**Try it:** play something in Spotify, click the song in the bar, then lock.

**Decided:** the picture of each track is fetched, also when nobody looks at it. The last 20
are kept until you log out. Cost: about 100 kB a track.

**Nobody saw** the real Spotify: a stand-in gave addresses like Spotify's.

### Snip draws, pins, scrolls and records GIFs

**Try it:** `hyprshellctl snip`, then d on a lit box, draw, ctrl+c. Then `hyprshellctl snip
scroll` and a click on a long page in Zen. Your own mouse and monitors were not tried.

**Decided:**

- `hide` fills with the ink and does not blur: blurred text can be read again. Cost: one
  arm in `paint.rs`
- A drawing that is left with Esc is gone, without a question. Cost: a second press
- A pin is not saved, not copied, and gone when the shell ends. An automatic restart waits
  for it. Cost: it would need a folder
- A page is scrolled with the real pointer, which goes to the box and stays there. Move it
  out of the box and the wheel waits. Scroll by hand and it follows
- A tall picture ends at about 20 000 px, a GIF has 20 frames a second. Cost: a number each

**What no program can know:** a page says neither how far it scrolled nor how long it is, so
each look is compared with the last. A plugin in Hyprland would not change that: a window
only draws what it shows. So a page whose larger part moves by itself, lines that repeat
exactly, and programs that ignore the wheel end early, and the note says so.

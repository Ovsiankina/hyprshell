# From Quickshell to hyprshell

Written 2026-12-28, brought up to date 2026-12-29, from `~/.config/hypr` and `~/.config/quickshell/ii` as they
were that day. Nothing there was changed, and none of the lines below has run
on the real session: the commands and the layer rule were tried in the nested
test compositor, the edits to Quickshell were not tried at all.

**Do not remove Quickshell yet.** It draws the lock screen until section 5 is
done and tried, and it asks for the password of programs that want root until
you have tried hyprshell's card (step 5 of section 3). The last
table lists everything that would be gone.

## 1. Install and start

It is the pacman package `ov-hyprshell`, which `~/dotfiles` builds from its submodule
`dots/.config/hyprshell/source`. To get what is new on `main` of this repo:

```sh
ov update hyprshell
```

It builds, installs and restarts the shell, and asks whether your other machines should have it
too; they get it with `ov update`. It refuses while the submodule has uncommitted changes, because
they would be installed. No `cargo install`: a copy in `~/.cargo/bin` can hide the one of the package.

```sh
mkdir -p ~/.config/hyprshell && cp hyprshell.toml ~/.config/hyprshell/   # optional: every value has a default
```

In `~/.config/hypr/custom/rules.lua`. Without it Hyprland fades every surface
in, over the shell's own motion:

```lua
hl.layer_rule({ name = "hyprshell", match = { namespace = "^hyprshell$" }, no_anim = true })
```

In `~/.config/hypr/custom/execs.lua`:

```lua
hl.on("hyprland.start", function()
    hl.exec_cmd("hyprshell")
end)
```

## 2. Binds

Every bind of this setup lives in the submap `global`; one outside it does
nothing. Two binds on one key both run, so comment the old line out in
`hyprland/keybinds.lua` when you add the new one to the `global` block of
`custom/keybinds.lua`.

| Keys | Today | Replacement |
|---|---|---|
| Super+P | `searchToggle`, and a second line with `fuzzel` | `hyprshellctl run` |
| Super+V | `overviewClipboardToggle`, and a fallback line with `fuzzel` | `hyprshellctl clipboard`: run on the clipboard history. Enter copies, Shift+Delete deletes |
| Super+E | `overviewEmojiToggle`; a fallback line is on Super+Period | `hyprshellctl emoji`: run on the emoji |
| Super+A, Super+B, Super+O | `sidebarLeftToggle` | `hyprshellctl ask` |
| Super+N | `sidebarRightToggle` | `hyprshellctl control` |
| Super+G | `overlayToggle` | `hyprshellctl game`. Its card `keys` lists every bind whose line in `[game] binds` ends in `-- [hyprshell]` |
| Ctrl+Alt+Delete | `sessionToggle`, and a second line with `wlogout` | `hyprshellctl quit` |
| Super+M | Hyprland's exit at once | `hyprshellctl quit` too. Its last entry, `kill hyprland`, does what the key did, and so does `hyprshellctl session kill` |
| Super+J | `barToggle`, and the dead `overviewToggleRelease` | `hyprshellctl toggle`: hides the whole shell, not only the bar |
| Super+Shift+S | `regionScreenshot`, and a second line with `hyprshot` | `hyprshellctl snip` |
| Super+Shift+R | `regionRecord` | `hyprshellctl record`; again to stop |
| Super+Shift+V | `regionRecordWithSound` | `hyprshellctl record sound`: with what the default output plays; again to stop |
| Super+Shift+T | OCR | `hyprshellctl ocr`: the text of the box is copied |
| Super+Shift+U | OCR and translate | `hyprshellctl ocr translate`: German to English, the English is copied. Sends the text to Google |
| Super+Shift+A | image search | `hyprshellctl snip ask`: Claude says in the ask panel what is in the box, then Google Lens is offered. Tab turns it into `snip search`, which goes to Google Lens at once. Lens is off until `[snip] search_host` names a host: the picture is uploaded there |
| Super+Shift+D | a script that waits for Quickshell's file, then `pinta` | `hyprshellctl snip edit`: opens in `[snip] other_editor`, `pinta` |
| none yet | – | `hyprshellctl snip draw`, `snip pin`, `snip scroll`, `record gif`. Without a bind: Super+Shift+S, then d, p or s on the lit box |
| Ctrl+Super+T | `wallpaperSelectorToggle` (broken: no `kdialog`), and a fallback line | `hyprshellctl wallpaper` opens the wallpaper menu, and closes it. It no longer goes round slate, swirl and picture: they are the first slats of the menu. `hyprshellctl wallpaper FILE` shows a picture on every screen |
| Ctrl+Super+Alt+T | `wallpaperSelectorRandom` | `hyprshellctl wallpaper random`: another picture out of `[wallpaper] folder`, without the menu. In the menu ctrl+r does it |
| Super+F9 | none: buttons and pages of Quickshell's right sidebar | `hyprshellctl gamemode`, and a button: what `[game.mode] does` names, that is the paint at rest, no gaps, blur, shadow, rounding or motion, only urgent notifications, the performance profile; again to undo. By itself with a game when GameMode is installed |
| Super+F10 | same | `hyprshellctl flashbang`, and a button: `[flash] on`, the shade over bright windows; again to undo. It works in night mode, and by day with `always`. The arrow beside the button has the strength |
| Super+F11 | same | `hyprshellctl profile next` (or `power-saver`, `balanced`, `performance`). It needs `power-profiles-daemon`, which is not installed today; until then a card says so and the control menu has no button for it |
| Super+F7, Super+Shift+F7 | same | `hyprshellctl pomodoro start`, `pomodoro stop`; `pomodoro skip` goes to the next round, which waits, `pomodoro reset` to the first. `hyprshellctl timer` is one key for both clocks: it starts or pauses the one the bar shows |
| Super+F8, Super+Ctrl+F8, Super+Shift+F8 | same | `hyprshellctl stopwatch start`, `stopwatch lap`, `stopwatch stop`; `stopwatch reset` |
| Ctrl+Super+M | nothing, it was a button | `hyprshellctl song`: what song is playing; again to stop. Sends a fingerprint of the sound to Shazam |
| none | buttons of the session menu | `hyprshellctl session hibernate`, `session firmware` (restart into the settings of the machine), and `lock`, `sleep`, `logout`, `restart`, `shutdown`. They act at once, without a question, also while a package update runs; `sleep` and `hibernate` lock first: think twice before you put one on a key |
| media keys, or none | `playerctl`, which keeps working | `hyprshellctl media play-pause`, `media next`, `media previous`: for the player the bar shows, also while the shell is hidden. Point a key at one of the two, not at both |
| Super+Alt+L | Quickshell's lock, directly | `hyprshellctl lock`, or `hyprshell lock`: the same. Only after section 5 |
| none | | `hyprshellctl reload`: reads the config again, and asks for the notifications again |
| none | the reload button of the sidebar | `hyprshellctl restart`: Hyprland reads its config again, and hyprshell starts anew in place of the running one, an update included. The control menu has a button for it beside its cross. A card says what is in the way: a video, an answer, something half typed, game mode. `session restart` is another thing: the machine |
| volume, mute and mic keys | `wpctl`, which keeps working in steps of 5% up to 150% | `hyprshellctl volume up`, `volume down`, `volume mute`, `mic mute`: in steps of five points (`[bar] step`), up to 100%. The bar says the new value. It also says it when `wpctl` or a program changed it. Point a key at one of the two, not at both |
| brightness keys | same | `hyprshellctl light up`, `light down`: 5% on the monitor that has the focus, also an external one (`ddcutil`). Darker than its darkest it goes on in gamma, on every monitor, and comes back through it. The bar says it |
| Caps Lock | none | `hyprshellctl caps`, when the key goes up: the bar says whether it is on. Hyprland tells nobody, so without the bind nothing shows |
| none (Super+/ stays with Quickshell's sheet for now) | `cheatsheetToggle`, which shows the old `.conf` files | `hyprshellctl keys`: prints the binds Hyprland really has, in groups. `hyprshellctl keys volume` prints those with that word, `keys super+v` those on these keys |
| hold Super | `workspaceNumber`: numbers on the workspaces, and the hidden bar | `hyprshellctl peek on` when it goes down, `peek off` when it goes up: after 240 ms every hidden bar is there. Needed while the bar hides by itself (`[bar] autohide`); hyprshell's workspaces always have their numbers |
| Super+K | `oskToggle` | `hyprshellctl keyboard`: opens and closes the on-screen keyboard on the monitor in use. The control menu has a button for it, and a finger on a text field opens it by itself. Drag it by what is no key; dropped near the bar it sticks there |
| none | | `hyprshellctl tray`: prints the icons of the tray and their menus as text. For a look, not for a key |
| none | the button with the pulse in the control menu, left of reload: opens it in a terminal | `hyprshellctl healthcheck`: says what works and what is missing, a bind here that calls no real command too. `healthcheck full` tries every command where nobody sees it. In a terminal, not for a key |

```lua
-- inside hl.define_submap("global", function() ... end) of custom/keybinds.lua
hl.bind("SUPER + P", hl.dsp.exec_cmd("hyprshellctl run"), { description = "Run" })
hl.bind("SUPER + V", hl.dsp.exec_cmd("hyprshellctl clipboard"), { description = "Clipboard history" })
hl.bind("SUPER + E", hl.dsp.exec_cmd("hyprshellctl emoji"), { description = "Emoji" })
hl.bind("SUPER + A", hl.dsp.exec_cmd("hyprshellctl ask"), { description = "Ask" })
hl.bind("SUPER + B", hl.dsp.exec_cmd("hyprshellctl ask"))
hl.bind("SUPER + O", hl.dsp.exec_cmd("hyprshellctl ask"))
hl.bind("SUPER + N", hl.dsp.exec_cmd("hyprshellctl control"), { description = "Control menu" })
hl.bind("SUPER + G", hl.dsp.exec_cmd("hyprshellctl game"), { description = "System overlay" })
hl.bind("CTRL + ALT + Delete", hl.dsp.exec_cmd("hyprshellctl quit"), { description = "Quit menu" })
hl.bind("SUPER + M", hl.dsp.exec_cmd("hyprshellctl quit"), { description = "Quit menu" })
hl.bind("SUPER + J", hl.dsp.exec_cmd("hyprshellctl toggle"), { description = "Show or hide the shell" })
hl.bind("SUPER + SHIFT + S", hl.dsp.exec_cmd("hyprshellctl snip"), { description = "Picture of a part of the screen" })
hl.bind("SUPER + SHIFT + R", hl.dsp.exec_cmd("hyprshellctl record"), { locked = true, description = "Video of a part of the screen, again to stop" })
hl.bind("SUPER + SHIFT + V", hl.dsp.exec_cmd("hyprshellctl record sound"), { locked = true, description = "Video with sound, again to stop" })
hl.bind("SUPER + SHIFT + T", hl.dsp.exec_cmd("hyprshellctl ocr"), { description = "Copy the text of a part of the screen" })
hl.bind("SUPER + SHIFT + U", hl.dsp.exec_cmd("hyprshellctl ocr translate"), { description = "Translate a part of the screen" })
hl.bind("SUPER + SHIFT + A", hl.dsp.exec_cmd("hyprshellctl snip ask"), { description = "Ask about a part of the screen" })
hl.bind("SUPER + SHIFT + D", hl.dsp.exec_cmd("hyprshellctl snip edit"), { description = "Part of the screen into Pinta" })
hl.bind("CTRL + SUPER + T", hl.dsp.exec_cmd("hyprshellctl wallpaper"), { description = "Wallpaper menu" })
hl.bind("CTRL + SUPER + ALT + T", hl.dsp.exec_cmd("hyprshellctl wallpaper random"), { description = "Random picture as wallpaper" })
hl.bind("SUPER + F9", hl.dsp.exec_cmd("hyprshellctl gamemode"), { description = "Game mode" })
hl.bind("SUPER + F10", hl.dsp.exec_cmd("hyprshellctl flashbang"), { description = "Darken a bright screen" })
hl.bind("SUPER + F11", hl.dsp.exec_cmd("hyprshellctl profile next"), { description = "Next power profile" })
hl.bind("SUPER + F7", hl.dsp.exec_cmd("hyprshellctl pomodoro start"), { description = "Pomodoro" })
hl.bind("SUPER + SHIFT + F7", hl.dsp.exec_cmd("hyprshellctl pomodoro stop"), { description = "Stop the pomodoro" })
hl.bind("SUPER + ALT + F7", hl.dsp.exec_cmd("hyprshellctl timer"), { description = "Start or pause the timer" })
hl.bind("SUPER + F8", hl.dsp.exec_cmd("hyprshellctl stopwatch start"), { description = "Stopwatch" })
hl.bind("SUPER + CTRL + F8", hl.dsp.exec_cmd("hyprshellctl stopwatch lap"), { description = "Lap" })
hl.bind("SUPER + SHIFT + F8", hl.dsp.exec_cmd("hyprshellctl stopwatch stop"), { description = "Stop the stopwatch" })
hl.bind("SUPER + K", hl.dsp.exec_cmd("hyprshellctl keyboard"), { description = "On-screen keyboard" })
hl.bind("CTRL + SUPER + M", hl.dsp.exec_cmd("hyprshellctl song"), { description = "What song is this" })
-- as long as [bar] autohide is true; both lines, in the place of the workspaceNumber lines, and the same two for Super_R:
-- hl.bind("Super_L", hl.dsp.exec_cmd("hyprshellctl peek on"), { ignore_mods = true, transparent = true })
-- hl.bind("Super_L", hl.dsp.exec_cmd("hyprshellctl peek off"), { ignore_mods = true, transparent = true, release = true })
-- only in the place of the playerctl lines on the same keys:
-- hl.bind("XF86AudioPlay", hl.dsp.exec_cmd("hyprshellctl media play-pause"), { locked = true })
-- hl.bind("XF86AudioNext", hl.dsp.exec_cmd("hyprshellctl media next"), { locked = true })
-- hl.bind("XF86AudioPrev", hl.dsp.exec_cmd("hyprshellctl media previous"), { locked = true })
-- in the place of the two lines that call `qs ... ipc call brightness`:
hl.bind("XF86MonBrightnessUp", hl.dsp.exec_cmd("hyprshellctl light up"), { locked = true, repeating = true })
hl.bind("XF86MonBrightnessDown", hl.dsp.exec_cmd("hyprshellctl light down"), { locked = true, repeating = true })
-- says whether caps lock is on. It must run on the release: before that Hyprland still has the old state
hl.bind("Caps_Lock", hl.dsp.exec_cmd("hyprshellctl caps"), { release = true, transparent = true, ignore_mods = true })
-- only in the place of the wpctl lines on the same keys:
-- hl.bind("XF86AudioRaiseVolume", hl.dsp.exec_cmd("hyprshellctl volume up"), { locked = true, repeating = true })
-- hl.bind("XF86AudioLowerVolume", hl.dsp.exec_cmd("hyprshellctl volume down"), { locked = true, repeating = true })
-- hl.bind("XF86AudioMute", hl.dsp.exec_cmd("hyprshellctl volume mute"), { locked = true })
-- hl.bind("ALT + XF86AudioMute", hl.dsp.exec_cmd("hyprshellctl mic mute"), { locked = true })
-- hl.bind("XF86AudioMicMute", hl.dsp.exec_cmd("hyprshellctl mic mute"), { locked = true })
```

Turning `gamemode` off reloads Hyprland's config, as Quickshell
does: whatever else was set by hand at run time (`hyprctl eval`) goes with it.

In the ask panel: tab writes a `/command` out, up, down, page up and page down
scroll, ctrl+shift+o is `new`. In the list of models or tools: up and down, enter,
and 1 to 4 for a model. In `find a chat` enter opens the first one. Esc closes the
list first, then the panel.

In the control menu, once it was clicked: page up and page down turn the month
(so does the wheel over it), with ctrl the tab, which also opens a folded agenda.
`n` writes a new task. On the timer's tab space or `s` starts and pauses, `l`
takes a lap, `r` resets.

On the bar: the wheel over its left side is the light of that monitor, over its
right side the volume; `[bar] scroll` turns them round. A click on the updates opens `yay -Syu` in kitty, the
right button `sudo pacman -Syu`. A click on the clock or the swirl
beside it opens the control menu. On the timer, which is there while one runs or
waits, a click keeps the clock over it open and the middle button pauses.
Nothing on the bar opens run or ask. Over the workspaces the wheel turns to the
next one. The right button on the weather asks for it again. The pointer on what
is playing, on the weather or on a vital opens its readout, a left click pins it,
and Esc or a click elsewhere closes it.

On the tray: left is what the program does, right its menu, middle its second
action, the wheel goes to the program. The arrow lists every program, and the pin
there gives it a place in the bar (`[bar] tray`). Esc goes one level up in a menu,
then closes; a click anywhere else closes.

Binds that call a program and not Quickshell keep working without a change:
volume and mic keys, `playerctl`, `Print`, `hyprpicker`, windows and
workspaces. Leave these pointed at Quickshell while it runs, they have no
replacement:

| Keys | Function |
|---|---|
| Super+D | media popup, by key. The readout above the bar's media cell does the same, but only the pointer opens it |
| Super+/ | cheatsheet |
| Super+Shift+/, Super+Shift+Alt+/ | Quickshell's settings and welcome apps |
| Super+Alt+A | ask in a window of its own |
| Ctrl+Super+P | panel family |
| the `searchToggleReleaseInterrupt` lines | useless once Quickshell's bar is gone |

Ctrl+Super+R restarts Quickshell. For hyprshell:
`pkill -x hyprshell; hyprshell`.

## 3. Turn Quickshell off, part by part

Three jobs have room for one program only. hyprshell asks for each and never
takes it away from a program that has it, so this is what has to stop first:

| Job | Who has it now | Stop | Then |
|---|---|---|---|
| shows notifications (`org.freedesktop.Notifications`) | the `NotificationServer` in Quickshell's `services/Notifications.qml` | step 3 | `hyprshellctl reload` |
| hosts the tray (`org.kde.StatusNotifierWatcher`) | Quickshell, as long as it runs | nothing: both show the icons | hyprshell gets the name by itself when Quickshell ends |
| asks for the password (polkit agent) | `Polkit {}` in Quickshell's panel family | step 5 | `hyprshellctl reload` |

`hyprshellctl toggle` gives the tray back while the shell is hidden. Notifications
and the permission card stay with a hidden shell: a program that asks would
otherwise wait for nobody. When hyprshell ends, all three are free again.

In this order. Each step stands alone and is undone by taking the `//` away.
The lines are in `~/.config/quickshell/ii/panelFamilies/IllogicalImpulseFamily.qml`;
Quickshell reads its files again when they are saved.

1. **Background**: comment out `PanelLoader { component: Background {} }`.
   hyprshell's wallpaper lies over its one, so this only saves the memory. Its
   desktop clock and weather widget are drawn in the same surface and are hidden
   already.
2. **Bar**: comment out the line with `Bar {}`. Until then two bars lie at the
   bottom. Its weather popup goes with it. hyprshell's tray takes over by itself
   when Quickshell ends; while it runs, both show the same icons.
3. **The notification daemon.** Only one program can have the name
   `org.freedesktop.Notifications`. Commenting out `NotificationPopup {}` hides
   the popups and does **not** give the name free: the server is in
   `services/Notifications.qml`. There, put this in place of the whole
   `NotificationServer { id: notifServer ... }` block, comment out the line with
   `NotificationPopup {}`, restart Quickshell, then `hyprshellctl reload`:

   ```qml
   QtObject {
       id: notifServer
       property var trackedNotifications: ({ values: [] })
   }
   ```

   The log then says `notifications: this shell shows them`. While Quickshell
   still has the name it says `another notification daemon is running`, and
   nothing is lost: Quickshell shows them.
4. **The menus**: comment out `RegionSelector {}` and `TranslationResult {}`, and `SidebarRight {}`, `SidebarLeft {}`,
   `Overlay {}` and `SessionScreen {}`, once their binds point to hyprshell.
5. **The permission card**: comment out `PanelLoader { component: Polkit {} }`
   in the same file and let Quickshell read it again, then `hyprshellctl reload`:
   a session has room for one agent. The log says
   `polkit: this shell is the agent of session N`. While Quickshell still is the
   agent it says `no polkit agent: ... An authentication agent already exists
   for the given subject`, and nothing is lost: Quickshell asks. Then follow
   "The permission card" in `review.md`: the first try has a safe order.
6. **The popup and the corners**: comment out `OnScreenDisplay {}` and
   `ScreenCorners {}`. The bar says what a key changed, and the outer corners
   open ask and control while the pointer is held there (`[corners]`).
7. **The on-screen keyboard**: comment out `OnScreenKeyboard {}` once Super+K points
   to hyprshell.
8. **The media popup and the wallpaper picker**: `MediaControls {}` and
   `WallpaperSelector {}` can go once you have used the bar's readout and
   `hyprshellctl wallpaper` for a while.
9. **Keep**: `Lock {}` until section 5 is done, and `Cheatsheet {}`, which has no
   replacement on the screen.

### Before Quickshell goes for good

- **The lock.** `lock` in the quit menu is the shell's own lock screen, and
  `sleep` and `hibernate` there start it before the machine sleeps. Closing the
  lid still ends in `loginctl lock-session`, which `hypridle` turns into
  Quickshell's lock. Without Quickshell **the lid does not lock the screen and
  nothing says so**. Do section 5 first, and try `loginctl lock-session` after it.
- **The polkit agent.** Without one, programs that ask for root fail without a
  word. Hyprshell is one now (step 5 above), and **its card has only ever asked
  a stand-in**. If no card comes, turn Quickshell's line back on.
- **The clipboard watchers** in `hyprland/execs.lua` call `qs ... ipc` after
  `cliphist store`. Leave out that second half.

## 4. What has no replacement yet

From `quickshell-inventory.md`, "Not in the design". "Works" means you can use it
today. **Built, waiting for its design** means the logic is there and nothing
draws it; `to-design.md` has all of them. **NO REPLACEMENT** means it is gone
when Quickshell goes.

| Function | State |
|---|---|
| lock screen | `hyprshell lock`, section 5. It locks and unlocks with the finished look and motion, and **its password check has never run**: `docs/review.md` says how to try it. `hyprlock` is installed as the way back |
| polkit agent | works against stand-ins: the permission card asks for the password. **No real password ever went through it**: `docs/review.md` says how to try it. Quickshell's `Polkit {}` stays the agent until you take it out |
| clipboard history, emoji | works: `;` and `:` in run, and `::` for the glyphs of a Nerd Font. Built, waiting for its design: the preview of an image. `/superpaste 3` (or `3i` for images) and `/wipeclipboard` work in run |
| OCR, OCR and translate, image search | work: `hyprshellctl ocr`, `ocr translate`, `snip search` (off until `[snip] search_host` names a host). Quickshell reads German with RapidOCR, which its script calls much better on game text; tesseract does it here unless `[ocr] reader` names a command, such as a copy of that script with `--ocr-only`. Built, waiting for its design: a card with the whole translation and the original |
| volume and brightness popup | works: the bar bulges and says it, for keys, wheel and any program that changes the volume. It also says layout, caps lock (needs its bind), charging, power profile and game mode |
| system tray | works, in the bar: icons in one ink, names, menus, the list behind the arrow, pins. Your one pinned name is not carried over: pin it once |
| weather in the bar | `[weather] at` in the config, a latitude and a longitude; off while both are 0 |
| weather on the desktop, and its popup | the popup is the readout above the bar's weather cell. On the desktop: **NO REPLACEMENT** |
| clicks on the media cell | work: middle plays or pauses, right is the next track, left keeps the readout open. Quickshell's back button for the previous one cannot be told from a left click (`iced_exwlshell` hands both over as left): `hyprshellctl media previous` instead |
| media popup | works: the readout above the bar's media cell, with cover, times, seek and the next player. No key opens it. Not built: the sound waves behind it; they are on the arm of the player in the wallpaper |
| pictures as wallpaper, random wallpaper | work: `hyprshellctl wallpaper FILE`, `wallpaper random`; kept in the config. No parallax, no blur on public networks, no videos (`mpvpaper` is not installed) |
| wallpaper picker | works: `hyprshellctl wallpaper`. One folder, no paths typed, no history |
| colors for GTK, Qt, kitty, VS Code | works, **on by default** for all four (`[apps] follow`), and it adds a line to your `gtk.css` and `kitty.conf` at the first start: `docs/colors.md`. Never run for real. `[colors] apply` can run Quickshell's script besides. The shell's own colors out of a picture: `its colors` in the wallpaper menu |
| cheatsheet | **Built, waiting for its design**; `hyprshellctl keys` prints it. A bind with no `description` shows its command, and the remark behind it in the config is not read: put it into `description` to see it. The periodic table is not carried over |
| settings and welcome apps | **NO REPLACEMENT**, by decision. The settings are `hyprshell.toml` and the menus that write it. Without another home: 12-hour time, other languages |
| ask in a window of its own, wider, pinned | **NO REPLACEMENT.** A window and a wider panel are a design. Pinned it is already: nothing but Esc, the cross and the command closes it |
| a sign on the bar that an answer came | **Built, waiting for its design** (`ViewModel::answered`) |
| a config that cannot be used | works: a card says what is wrong with it |
| unit conversion, functions | works in run, through `qalc`: `10 cm to inch`, `=sqrt(2)`. Without `=` a line has to start like a number |
| the `/` actions | work in run: `/accentcolor [hex]`, `/dark`, `/light`, `/superpaste N[i]`, `/todo text`, `/wallpaper` (the menu), `/wipeclipboard`, and any executable file in `~/.config/hyprshell/actions/`. `/konachanwallpaper`: **NO REPLACEMENT** |
| sub-actions of apps | work: rows of run, found by their own name or the app's |
| music recognition | works: `hyprshellctl song`, the answer is a card. Built, waiting for its design: a button for it in run |
| a web search without some sites | works: `[run] excluded_sites` |
| low battery warning, suspend at 5%, plug sounds | work: a card at 20%, a countdown of 60 s at 5% and of 20 s at 2%, then it locks and **hibernates** instead of suspending; without hibernate it sleeps. `[battery]`. This machine has no battery, so it was only tried with written files. Needs UPower |
| power profile, game mode, anti-flashbang | work: buttons of the control menu with a little menu each, and by command. The profile needs `power-profiles-daemon`, a start with a game needs `gamemode`: `hyprshellctl healthcheck` says when the first is not installed or does not run |
| keep awake, on by default | works: `[control] awake` |
| pomodoro, stopwatch with laps | work: the `timer` tab of the control menu, a cell in the bar while one runs, and by command. A round that is over waits for you |
| notes | **Built, waiting for its design**: a text file, `notes.txt` beside the config, and nothing shows it yet |
| captive portal, "details" of internet, bluetooth and audio | **Built, waiting for its design**: a place in the little menus |
| bar: hide by itself, scroll for volume and brightness, click on updates | work: `[bar] autohide` (on by default). It then lies over the windows, as your Quickshell bar does. Holding Super shows it: section 2. High load does not: **NO REPLACEMENT**, it would have to be measured while nobody looks |
| bar: keyboard layout | no cell, by design: the bar says it when it changes. Yours has one layout |
| bar: hover popups | those of the vitals, the player and the weather work. The clock's: **waiting for its design** |
| bar: muted speaker and microphone | no sign, by design: the bar says it when it changes |
| hot corners | work, **on by default**: hold the pointer in an outer corner of the desktop, top or bottom, for 220 ms, or click; the wheel there is light and volume. `[corners] top_left = ""` turns one off. Going there again does not close the panel |
| the assistant's tools, model list, saved chats | work in the ask panel: `chats`, `new`, the two buttons under the field, and `run`, `always`, `no` under what it wants to do. The typed commands still work |
| the assistant's markdown, and buttons to copy and ask again | work. To edit or delete one message: **NO REPLACEMENT**, the design has no place for them |
| the assistant's attachments, online models by key | **NO REPLACEMENT**, left out: off in Quickshell's config. Claude is the online one |
| windows in the overview | a click goes to the window, the middle button closes it. Built, waiting for its design: dragging one to another workspace |
| record with sound | works: `hyprshellctl record sound`, or `[snip] sound = true` for every video. Waiting for its design: a switch in the system overlay |
| notifications: a history that survives a restart | works |
| notifications: grouped by app | works in the control menu |
| notifications: swipe, copy | **Built, waiting for their design** |
| warnings in the session menu (package manager running, download in progress) | work: a line in the quit menu (`YAY IS RUNNING`), also for whatever asks logind to block a shutdown and for a video being recorded. Enter then asks `sure?` once |
| hibernate, reboot to firmware | work, by command: `hyprshellctl session hibernate`, `session firmware`. Both are in the quit menu too, when the machine can do them. Hibernating needs swap, and this machine has none |

## 5. The lock

`hyprshell lock` is the lock screen: the same program as the shell, started as
a process of its own, so it locks whether the shell runs or not. A second one
does nothing while the first runs. It asks PAM's service `hyprlock`
(`/etc/pam.d/hyprlock`, which the `hyprlock` package installed; `[lock] pam`
names another).

**None of this has run on the real session, and the password check has never
run anywhere.** Try the lock by hand first, in the order of `docs/review.md`,
"The lock: try it yourself". Only then change `hypridle.conf`.

`~/.config/hypr/hypridle.conf`, the top of the file. Today:

```
$lock_cmd = hyprctl dispatch 'hl.dsp.global("quickshell:lock")'

general {
    lock_cmd = $lock_cmd
    before_sleep_cmd = loginctl lock-session
    after_sleep_cmd = hyprctl dispatch 'hl.dsp.global("quickshell:lockFocus")'
    inhibit_sleep = 3
}
```

After:

```
$lock_cmd = hyprshell lock

general {
    lock_cmd = $lock_cmd
    before_sleep_cmd = loginctl lock-session
    inhibit_sleep = 3
}
```

- `after_sleep_cmd` goes: it told Quickshell's lock to take the keyboard.
  Hyprland gives the keyboard to a lock surface by itself.
- `inhibit_sleep = 3` stays: hypridle holds the suspend until the session is
  locked.
- There is no `unlock_cmd`, and `loginctl unlock-session` does nothing to this
  lock. Nothing but the password opens it.

Then, in this order:

1. hypridle reads its file at start: `pkill -x hypridle`, then start `hypridle`
   again from a terminal (`hyprland/execs.lua` starts it at login).
2. `loginctl lock-session`. The lock must come. Unlock.
3. `lock` in the quit menu (`hyprshellctl quit`): the same lock, without hypridle.
4. Point Super+Alt+L at `hyprshellctl lock` and comment out the old line in
   `hyprland/keybinds.lua`:
   `hl.bind("SUPER + ALT + L", hl.dsp.exec_cmd("hyprshellctl lock"), { description = "Lock" })`
5. `systemctl suspend`, and wake the machine: it must be locked.
6. Only now comment out `Lock {}` in Quickshell's panel family.

The way back at any point: put the old `$lock_cmd` line back, or the remark
that is already in the file, `pidof hyprlock || hyprlock`, and restart hypridle.

If the lock's process ever dies while locked, the session **stays locked** and
Hyprland says so on a dark screen. From a TTY (Ctrl+Alt+F3, log in):
`hyprctl --instance 0 eval 'hl.clear_crashed_lockscreen()'`.

With `hl.config({ misc = { allow_session_lock_restore = true } })` in your
`hyprland.lua` a new lock may take over from one that died: `hyprshell lock` from
that TTY (with the session's `WAYLAND_DISPLAY`), and the password opens it. The
design asks for it; the shell does not set it.

# The feed on the wallpaper

What happens on the desktop, as raw lines at the bottom left. Decoration: it takes no input and nobody has to read it. David asked for it and approved this on 2026-12-29, after the terminal in the corner of Palantir's shop.

`[23:06:32] hyprland openwindow 55e1c0,3,kitty`

| | |
|---|---|
| **where** | slate, shelf, rails, pair, corner, and a picture in the column. Not on swirl or a picture over the whole screen |
| **place** | 16 from the left, 44 above the lower edge (the bar is 32), at most 760 wide and never up to a sheet |
| **height** | a quarter of the screen at most: 15 lines at 1080, 8 under the band of shelf |
| **text** | the monospace font, 13 on 17. The one place besides ask where it is used |
| **color** | the time in `accent`, the rest in `ink-2` at 55 %: 2.3 to 1 by day. The gray of the dots (1.1 to 1) cannot be read this small |
| **the oldest six lines** | fade, a seventh more each |

## What it says

- **`hyprland`**: every event of its socket, but for titles. Events that come twice are said once, as `v2`. A `screencastv2` of a window is left out: every preview in run is one (David, 2026-12-30).
- **`hyprshellctl`**: each command that reaches the shell, without the path of a picture.
- **`hyprshell`**: the surfaces it opens, and what it logs from `info` up: a path keeps its last part, and of a warning or an error only its subject is said.
- **the journal**: systemd, logind, bluetoothd, wireplumber, pipewire, dbus, rtkit and Hyprland's desktop portal. The list is in `feed.rs`. A line that comes again within ten minutes is left out.

- **scheduled jobs**: a service that has a timer of its name says `timer backup-home` in place of `systemd`, whoever started it. What cron, anacron and fcron say comes from `cron`, with the program and without its arguments or output. A timer with another `Unit=` is not found.

Never: titles of windows, what is asked or copied, the arguments of programs, `sudo`.

## To be read: the card `log`

The system overlay shows the same lines in a card, as a tool: in `ink`, without a fade, up to 2000 of them. David asked for it on 2026-12-29, see Game.

- **It begins with the past:** the last 5000 lines of the journal are read when the card opens. What the shell and Hyprland say is there from when a feed or the card listened: not from under a fullscreen window, and not from game mode without the card.
- **Nothing is left out.** What the journal says again within ten minutes, numbers aside, is one line with `×476` and the last time; after that a new line, so what comes from time to time shows when.
- A line of another day has its date. A long line goes on below.

## Cost

Nothing polls. Lines within 250 ms are one frame. In game mode, where the lines stand still, under a fullscreen window and on a wallpaper without it nothing listens and `journalctl` does not run. The lines are in memory only. The card `log` listens for itself while it is on screen, in game mode too, with a `journalctl` of its own.

Approaches: a wrapper around `hyprctl` misses what Hyprland starts itself, a log file has to be cleaned up; so the shell listens itself.

# Hyprshell

The Hyprcustom widget and shell system

## Commands

`hyprshell` runs the shell, `hyprshellctl <command>` drives it, for Hyprland binds:

| Command | Does |
|---|---|
| `run` | opens or closes run: apps, commands, sums, units, web search, `/` actions, previews of the workspaces |
| `emoji`, `clipboard` | run on the emoji (a second `:` for the glyphs of a Nerd Font), or on the clipboard history |
| `ask` | opens or closes the panel on the left: a chat with a local Ollama, or with Claude through the `claude` program; `/` lists what can be typed |
| `control` | opens or closes the panel on the right: sliders, buttons, notifications, agenda, color menu |
| `game` | opens or closes the system overlay: crosshair, recorder, mixer, system panel, the shell's keys (the lines of `[game] binds` that end in `-- [hyprshell]`), the log of what happens on the desktop, and the vitals with large heartbeats and the fans |
| `quit` | opens or closes the quit menu: lock, sleep, hibernate, log out, restart, firmware, shut down; what this machine cannot do is left out |
| `snip`, `record` | picks a part of the screen as a picture or a video; again to leave, or to end the video |
| `wallpaper` | opens or closes the wallpaper menu: slate, shelf, rails, pair, corner, swirl, the pictures of `[wallpaper] folder`. `wallpaper FILE` shows a picture, `wallpaper random` one out of the folder |
| `snip draw`, `snip pin`, `snip scroll` | draw on the picture before it is saved; keep it floating over the windows; take a page that is longer than the screen. In a plain `snip` the keys d, p and s do the same with the lit box |
| `record gif` | a video that ends up as a GIF (needs ffmpeg) |
| `record sound`, `ocr`, `ocr translate`, `snip edit`, `snip ask`, `snip search` | a video with sound; the text of a box, or its translation; a picture into Pinta, to Claude in the ask panel, or to Google Lens |
| `volume up\|down\|mute`, `mic mute`, `light up\|down`, `media play-pause\|next\|previous` | for the keys of the keyboard |
| `profile`, `gamemode`, `flashbang` | work, by command and in the control menu |
| `timer`, `pomodoro`, `stopwatch` | the clocks of the control menu; `timer` starts or pauses the one the bar shows |
| `song` | works by command; its button waits for a design |
| `session lock\|sleep\|hibernate\|logout\|restart\|firmware\|shutdown\|kill` | at once, without a question |
| `lock` | starts `hyprshell lock`, the lock screen. Read `docs/review.md` before the first time |
| `keyboard` | opens or closes the on-screen keyboard |
| `loudness DB` | what a sound level meter shows at your ear while a steady sound plays: from then on a card says when that output is too loud, or loud for too long. Once per output, `[loudness]` |
| `caps` | the bar says whether caps lock is on; for a bind on the key |
| `keys [words]`, `tray` | print the keybinds Hyprland has, and the icons of the tray with their menus |
| `healthcheck` | is everything there that the shell needs, and does it answer? One line each with `ok`, `warn` or `FAIL` and what to do; it only reads. Ends with 1 when something failed |
| `healthcheck full` | tries every command, about half a minute: in a Hyprland nobody sees, with stand-ins for what would change the machine. Needs `dbus-daemon` and `wtype` |
| `peek on`, `peek off` | show a bar that hides by itself, while Super is held |
| `toggle` | hides or shows everything |
| `reload` | reads the config and Hyprland's options again |
| `restart` | Hyprland reads its config again, and hyprshell starts anew |

[`docs/binds.md`](docs/binds.md) has how to install and update it, the binds to paste, how to move over from
Quickshell part by part, and what has no replacement yet.
[`docs/to-design.md`](docs/to-design.md) lists what is built and not drawn:
what still needs a design. [`docs/review.md`](docs/review.md) says what to try first, what was decided and what nobody has
seen. The config is
`~/.config/hyprshell/hyprshell.toml`; [`hyprshell.toml`](hyprshell.toml) shows
every key with its default, and saving the file applies it.

What nobody else should see, such as where you live, goes into
`hyprshell.local.toml` beside it: the same keys, and they win over the config.
Keep it out of git with `*.local.toml` in `.gitignore`. The shell writes there too:
the colors in use, the wallpaper and what the menus switch are of one machine.
Only the presets you save go into the config. `[colors]` and `[wallpaper.on]`
in the local file are taken whole, not key by key. The assistant reads `private`
in the place of what you wrote there yourself.

## Features

- Menubar at the bottom
- app picker (`hyprshellctl run`)
- A proper, beautifully made, TOML for simplicity.
- Color wheel with color theory settings (triade, complements, etc) available for quick change, like in zen-browser
- side panels
- shader support
- `hyprshellctl` CLI, so Hyprland binds can drive the shell
    (`hl.bind("SUPER + P", hl.dsp.exec_cmd("hyprshellctl run"))`)
- notifications, snip and record, wallpaper, quit menu, system overlay

### Later

- Hyprland itself in slate: its borders, rounding, gaps and colors follow hyprshell's design system
- Color presets of one machine, in `hyprshell.local.toml`, instead of or beside the shared ones:
    saving, renaming or deleting one in the color menu changes the config, so it shows up in the
    git of your dotfiles. Open: a list of presets in the local file takes the place of the
    config's today, so the shared ones would be hidden

## Architecture

What is built is one process in three crates (`hyprshell-core`, `hyprshell`,
`hyprshellctl`), on iced and wgpu. The ideas
below are older than that.

Customizability, type safety, fast data structures are important.

### Ideas

- Workspace monorepo, one crate per responsibility:
    - `proto`: shared types (state, events, requests)
    - `api`: daemon, the *only* thing talking to Hyprland IPC
      (`.socket.sock` for queries, `.socket2.sock` for events).
      Broadcasts typed events to every frontend over its own socket.
    - `ctl`: `hyprshellctl`, thin client of the daemon (like `hyprctl`)
    - `config`: TOML schema + defaults
    - `style`: palettes, color theory, themes (pure functions)
    - `ascii`: glyph atlas + WGSL shaders, renderer-agnostic
    - `layershell`: Wayland layer-shell <-> renderer bridge
    - `ui`: the frontend
- Rule: `proto`, `api`, `config`, `style` never depend on a renderer, so the
    frontend choice stays reversible.
- Frontend candidate: Bevy (ECS, shaders, `bevy_reflect` for the config GUI) on
    a custom layer-shell bridge. Proven with a clock prototype. Open risks:
    idle power (needs on-demand rendering) and text input (app picker).


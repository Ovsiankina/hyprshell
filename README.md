# Hyprshell

The Hyprcustom widget and shell system

## Commands

`hyprshell` runs the shell, `hyprshellctl <command>` drives it, for Hyprland binds:

| Command | Does |
|---|---|
| `run` | opens or closes run: apps, commands, sums, web search, previews of the workspaces |
| `ask` | opens or closes the panel on the left: a chat with a local Ollama, or with Claude through the `claude` program; `/` lists what can be typed |
| `control` | opens or closes the panel on the right: sliders, buttons, notifications, agenda, color menu |
| `game` | opens or closes the game menu: crosshair, recorder, mixer, system panel |
| `quit` | opens or closes the quit menu: lock, sleep, log out, restart, shut down |
| `snip`, `record` | picks a part of the screen as a picture or a video; again to leave, or to end the video |
| `wallpaper` | the next wallpaper: slate, swirl, your picture. `wallpaper FILE` shows a picture, `wallpaper random` one out of `[wallpaper] folder` |
| `toggle` | hides or shows everything |
| `reload` | reads the config and Hyprland's options again |

[`docs/binds.md`](docs/binds.md) has the binds to paste, how to move over from
Quickshell part by part, and what has no replacement yet. The config is
`~/.config/hyprshell/hyprshell.toml`; [`hyprshell.toml`](hyprshell.toml) shows
every key with its default, and saving the file applies it.

## Features

Done is ticked. The rest is still wanted.

- [x] Menubar at the bottom
- [ ] Menubar (top, left, right)
- [ ] apps as wallpaper
- [x] app picker (`hyprshellctl run`)
- [ ] Latest Hyprshell api call status displayed in the background... "baked in the
    wallpaper" (can be moved, like the weather widget of end4)
- [x] A proper, beautifully made, TOML for simplicity.
- [ ] Customizability in a dedicated GUI menu (the color menu does the colors, and writes them to the TOML)
- [ ] vim keybinds as the default, with a dedicated configurable super key
    (ctrl j and k in the menus, h j k l in snip; the binds are Hyprland's own)
- [ ] Widgets made with simple descriptors, to allow fast, easy style switch
- [ ] Style picker (like color picker)
- [x] Color wheel with color theory settings (triade, complements, etc) available for quick change, like in zen-browser
- [x] side panels
- [ ] Dashboard (the control menu and the system panel have parts of it)
- [x] shader support
- [ ] Ascii prerender
- [ ] Inherits Hyprland's styling (borders, rounding, gaps, colors) when applicable
    (not read: the slate design has its own)
- [x] `hyprshellctl` CLI, so Hyprland binds can drive the shell
    (`hl.bind("SUPER + P", hl.dsp.exec_cmd("hyprshellctl run"))`)
- [x] notifications, snip and record, wallpaper, quit menu, game menu

## Architecture

What is built is one process in three crates (`hyprshell-core`, `hyprshell`,
`hyprshellctl`), on iced and wgpu; `CLAUDE.md` has the decisions. The ideas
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


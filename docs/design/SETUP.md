# Set up the project

For Claude Code. This makes a new, standalone project from two things: David's public repo, which already has the Wayland surface, the Hyprland sockets, config reload and `hyprshellctl`, and this design.

You need `git`, `python3`, a Rust toolchain with edition 2024, and the xkbcommon headers (`libxkbcommon` on Arch, `libxkbcommon-dev` on Debian and Ubuntu).

## 1. The base

```sh
git clone https://github.com/Ovsiankina/hyprshell hyprshell-slate
cd hyprshell-slate
git checkout -q cc5a749
rm -rf .git && git init -q
```

The history is dropped on purpose: this is a new project. Keep `LICENSE`.

## 2. The design

Save `bundle.json` from the artifact to disk. **Do not print it,** it is more than a megabyte. With the claude-artifacts connector, call `read_file` with `paths: ["bundle.json"]`, which saves it; `path` would print it. If your tool can only print files, stop and say so.

```sh
python3 - path/to/bundle.json <<'PY'
import base64, json, pathlib, sys
root = pathlib.Path("docs/design").resolve()
bundle = json.load(open(sys.argv[1], encoding="utf-8"))
for kind in ("text", "base64"):
    for name, body in bundle[kind].items():
        path = (root / name).resolve()
        assert path.is_relative_to(root), name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(body.encode() if kind == "text" else base64.b64decode(body))
print(sum(len(bundle[k]) for k in ("text", "base64")), "files")
PY
```

## 3. Install the starter

```sh
sh docs/design/setup.sh
cargo test -p hyprshell-core
cargo check --workspace
```

The script copies the tokens, motion, swirl and plate code, the shaders and the fonts into the crates, and puts a short note at the top of `CLAUDE.md` that points here. Expect 32 passing tests, and warnings about unused code until step 0 uses it.

Commit this state before you change anything.

## 4. Pictures and the prototype

These stay in the artifact. Fetch the ones you need, when you need them, to the same path under `docs/design/`:

- `reference/screens/<surface>-day.png` and `-night.png`: ask, ask-answer, ask-chats, ask-model, ask-permit, ask-tools, bar-music, bar-timer, bar-tray, bar-weather, battery, color, color-programs, control, control-bluetooth, control-game-mode, control-power, control-stopwatch, control-timer, corner, desktop, game, keyboard, levels, lock, notifications, permission, quit, record, run, run-search, snip, snip-own-box, wallpaper-menu, wallpaper-picture. Also `control-day-2560.png` and `lock-wrong-day.png`.
- `reference/index.html`: the working prototype in one file. Open it in a browser, do not read it.

Then read `docs/design/CLAUDE.md`.

## 5. The design changed and the project already exists

Save the new `bundle.json` and run only the unpacking script of part 2, from the project root. It overwrites the files in `docs/design` and touches no code. Do not run `setup.sh` again. Look at `git diff docs/design` to see what changed, then commit it on its own.

Changes since the first bundle:

- **2026-12-28, lockscreen:** `specs/lock.md`, `specs/shapes.md`, `assets/shapes/`, `reference/geometry/lock.txt`, `lock` and `shape` in `motion.json`, `[lock]` in `tokens/slate.toml`, step 8 in `PLAN.md`. The quit menu's `lock` entry opens it. Nothing else in the design moved. An earlier bundle of the same day had `specs/sigils.md`, `assets/sigils/` and `reference/src/8-sigils.js`: delete those if they are there, `shapes` replaces them.
- **2026-12-28, the missing parts of the shell:**
  - New specs: `bar-popups` (music, weather, tray), `levels`, `corners`, `battery`, `wallpaper-menu`, `app-colors`, `agenda` (days, to do, timer), `permission`, `keyboard`, `quit`. Each says what the part does, how the effect is made and where its data comes from.
  - Changed specs: `bar`, `control`, `notifications`, `ask`, `color`, `game`, `desktop`, `options`, `swirl`, `lock`. The bar gained cells for the tray and a running timer, readouts for music, weather and the timer, scrolling and autohide, and shows the updates with icons. Its battery is only a number and the keyboard layout has no cell. Control gained power, game mode, anti-flash, keyboard, bar and wallpaper, its volume is on top, and its notifications are grouped. The quit menu has seven entries, each with an icon.
  - **Every slider is new:** rows of small dots that grow into one bar, see `specs/options.md`. The dashed line with its knob is gone, on the lockscreen too.
  - **Every window of paint has a cut end,** see `specs/swirl.md`. The wallpaper has none.
  - New colors `well`, `on-well`, `on-well-2` and the type style `code`, for code in ask. They are in `tokens/tokens.json` and not in the starter's `theme.rs`.
  - New keys in `tokens/slate.toml`, all optional.
  - `DESIGN.md` has the surfaces, their layers and the words for `hyprshellctl`. `motion.json`, `reference/geometry/`, `assets/icons/` and `reference/src/` 10 to 13 follow.
  - The starter code and the shaders did not change. The cuts are a mask on top of `swirl.wgsl`. On the lockscreen only the ends of the paint and the bar of the player changed, and its player is now the one the bar shows. `PLAN.md` did not change either, so it does not mention these parts.

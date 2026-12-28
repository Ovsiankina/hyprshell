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

Save `bundle.json` from the artifact to disk. **Do not print it,** it is close to a megabyte. With the claude-artifacts connector, call `read_file` with `paths: ["bundle.json"]`, which saves it; `path` would print it. If your tool can only print files, stop and say so.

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

- `reference/screens/<surface>-day.png` and `-night.png`: ask, color, control, control-bluetooth, desktop, game, notifications, quit, record, run, run-search, snip, snip-own-box. Also `control-day-2560.png`.
- `reference/index.html`: the working prototype in one file. Open it in a browser, do not read it.

Then read `docs/design/CLAUDE.md`.

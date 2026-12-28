#!/bin/sh
# Installs the starter into the hyprshell workspace. Run once, from its root.
set -eu
d=docs/design
[ -f hyprshell-core/src/lib.rs ] && [ -f "$d/starter/theme.rs" ] || { echo "run this from the project root, after unpacking docs/design" >&2; exit 1; }
if grep -q '^pub mod theme;' hyprshell-core/src/lib.rs; then echo "already installed"; exit 0; fi
cp "$d/starter/theme.rs" "$d/starter/motion.rs" hyprshell-core/src/
cp "$d/starter/swirl.rs" "$d/starter/plate.rs" hyprshell/src/
cp "$d/assets/shaders/swirl.wgsl" "$d/assets/shaders/plate.wgsl" hyprshell/src/shaders/
mkdir -p hyprshell/assets/fonts
cp "$d"/assets/fonts/* hyprshell/assets/fonts/
sed -i 's/^pub mod hypr;$/pub mod hypr;\npub mod motion;/; s/^pub mod state;$/pub mod state;\npub mod theme;/' hyprshell-core/src/lib.rs
sed -i 's/^mod clock;$/mod clock;\nmod plate;/; s/^mod subscriptions;$/mod subscriptions;\nmod swirl;/' hyprshell/src/main.rs
for m in motion theme; do grep -q "^pub mod $m;" hyprshell-core/src/lib.rs; done
for m in plate swirl; do grep -q "^mod $m;" hyprshell/src/main.rs; done
{
  cat <<'NOTE'
# This project

The proof of concept described below is finished. This is the shell itself, built from the design in `docs/design`.

@docs/design/CLAUDE.md

Two parts of the text below no longer apply: "Out of scope until the POC works" and "The POC (build this first, nothing else)". The order of work is `docs/design/PLAN.md`. Everything else below still stands: the decisions, the verified facts, the workarounds and the style rules.

---

NOTE
  cat CLAUDE.md
} > CLAUDE.md.new
mv CLAUDE.md.new CLAUDE.md
echo "installed"

# Colors for the other programs

GTK, Qt, kitty and VS Code take the shell's colors by themselves:

```toml
[apps]
follow = ["gtk", "qt", "kitty", "vscode"]
editors_dark = true
```

The color menu writes both under `other programs`. A program that is not listed has its
own colors again. `editors_dark` keeps kitty and VS Code on their dark ground by day;
without it they stand on the shell's background of the day.

With a background of your own, `[colors] ground`, that dark ground is exactly the shell's
background at night. Without one it is the design's, `#17121F`.

| Program | A file of the shell's own | What changes in yours | Takes it |
|---|---|---|---|
| GTK 3 and 4 | `gtk-3.0/hyprshell.css`, `gtk-4.0/hyprshell.css` | `@import url("hyprshell.css");` at the end of `gtk.css`; `color-scheme` in `gsettings` | when a program opens |
| Qt | `qt6ct/colors/hyprshell.conf` | `custom_palette`, `color_scheme_path` in `qt6ct.conf` | when a program opens |
| Qt, KDE's way | none | the `Colors:` sections in `kdeglobals` | at once |
| kitty | `kitty/hyprshell.conf` | `include hyprshell.conf` at the end of `kitty.conf` | at once |
| VS Code | none | `workbench.colorCustomizations`, `editor.tokenColorCustomizations` in `settings.json` | at once |

All of them are under `~/.config`. The first time, the shell copies your file to
`~/.local/state/hyprshell/apps`. A program without its folder there gets nothing. Which of
the two a Qt program reads is up to `QT_QPA_PLATFORMTHEME` in the session: `qt6ct`, or `kde`
for `kdeglobals`. The switch `qt` is for both.

## A command of your own

`[colors] apply` in `hyprshell.toml` is a command that hyprshell runs after it
has written a new accent, a new mode or a new picture into `hyprshell.local.toml`
beside it (a script that reads the colors looks there first): from the
color menu, the buttons of the control menu, `/dark`, `/light`, `/accentcolor`,
`hyprshellctl wallpaper`. It is empty by default, and then nothing runs. One
runs at a time, for a minute at most; of several changes meanwhile the last one
counts. A change of yours in the file itself is told with the next one the shell
makes.

What it is told is in its environment:

| Variable | Is |
|---|---|
| `HYPRSHELL_CHANGED` | `picture`, `accent` or `mode`: why it runs |
| `HYPRSHELL_ACCENT` | such as `#6F1FD0`: yours, or the design's |
| `HYPRSHELL_MODE` | `light` by day, `dark` at night |
| `HYPRSHELL_PICTURE` | the image file, or empty when no picture is the wallpaper (`[wallpaper] show`; what one screen has for itself is not told) |

The command is not given to a shell: write `sh -c '...'` for `$` and `;`.

## What Quickshell does

Its `switchwall.sh` runs `matugen` with your templates (`~/.config/matugen`: GTK 3 and 4,
Hyprland, hyprlock, fuzzel), then colors kitty and the open terminals, Qt
through `kde-material-you-colors`, and VS Code. With a picture the colors come
from the picture, with an accent from that; the kind of scheme is `appearance.palette.type`
in `~/.config/illogical-impulse/config.json` (yours is `scheme-monochrome`, so an accent changes little).
This line does the same, in the same three ways:

```toml
[colors]
apply = """sh -c 'S=~/.config/quickshell/ii/scripts/colors/switchwall.sh; case $HYPRSHELL_CHANGED in picture) exec $S --mode $HYPRSHELL_MODE --image "$HYPRSHELL_PICTURE";; accent) exec $S --noswitch --mode $HYPRSHELL_MODE --color "$HYPRSHELL_ACCENT";; mode) exec $S --noswitch --mode $HYPRSHELL_MODE;; esac'"""
```

What to know before you turn it on:

- It needs the scripts, not a running Quickshell: keep that folder and
  `~/.config/illogical-impulse/config.json` when Quickshell goes. A Quickshell
  that does run takes the picture and the colors too.
- `ILLOGICAL_IMPULSE_VIRTUAL_ENV` has to be set, as `hypr/hyprland/env.lua` does.
- `mode` alone takes the picture or accent the script heard of last. Before
  the first of them that is Quickshell's own.
- It writes `~/.config/hypr/hyprland/colors.lua`, so Hyprland's borders change too.
- A picture smaller than your largest monitor gets its card "Upscale?".

## With matugen alone

Without the scripts, for what your templates cover (no terminals, no Qt, no VS Code):

```toml
[colors]
apply = '''sh -c 'M="matugen --source-color-index 0 --mode $HYPRSHELL_MODE --type scheme-monochrome"; if [ "$HYPRSHELL_CHANGED" != accent ] && [ -n "$HYPRSHELL_PICTURE" ]; then exec $M image "$HYPRSHELL_PICTURE"; else exec $M color hex "$HYPRSHELL_ACCENT"; fi' '''
```

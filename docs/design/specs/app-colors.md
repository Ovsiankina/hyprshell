# app-colors

The colors of the shell for the programs beside it: GTK, Qt, kitty and VS Code. The four windows are there to judge a palette by, the values are what each program gets.

`HyprSlate.appFile("gtk" | "qt" | "kitty" | "vscode")` returns the text of the file as it is now. `HyprSlate.appColors()` returns the values. `HyprSlate.programs(el, changed)` is the list of switches, `HyprSlate.appWindows(el)` the four windows.

- **They follow at once:** the four inks, the text, the accent, the background, day and night. Everything goes through the same correction, so text in a terminal is as readable as in the shell.
- **Each can be turned off,** in the color menu under `other programs`. Off means its file is no longer written, and what was in it before comes back.
- **Editors stay dark:** kitty and VS Code stand on `well`, the dark ground of code, by day too. With a background of the user's, `well` is exactly their background at night. Turn it off and they follow the mode, on `ground` by day.
- **Shape is theirs.** Only colors go over. No fonts, no corners, no lettering in other people's windows.
- **The 16 terminal colors** come from the inks where the hue fits, and are tuned to the same lightness where it does not: red and green stay what they are called, yellow and cyan are the third and the second ink, and blue and magenta are the accent. The prototype mixes blue from two inks; the shell does not, because the mix can be a color of neither. Red in a terminal is an error, so it is not the shell's `red`.

## In the shell

- Write each file to a temporary one beside it, then rename. Write only when the text changed. A drag on the wheel writes once, when you let go.
- **GTK 4:** variables in `~/.config/gtk-4.0/gtk.css`, such as `--accent-bg-color` and `--window-bg-color` in `:root`. **GTK 3:** `@define-color` in its own `gtk.css`. Put them in a file of your own and `@import` it, so that the user's css stays. Set the light or dark preference with `color-scheme` in `org.gnome.desktop.interface`. Whether a running program takes new colors depends on its version, so the menu promises `when a program opens`.
- **Qt:** `~/.config/qt6ct/colors/hyprshell.conf`, lists of 22 colors as `#AARRGGBB` for active, inactive and disabled. In `qt6ct.conf` set `custom_palette=true` and `color_scheme_path`. It needs `QT_QPA_PLATFORMTHEME=qt6ct` in the session. Programs take it when they open.
- **kitty:** its own `hyprshell.conf`, pulled in by one `include` line. `SIGUSR1` to every kitty makes it read again.
- **VS Code:** `workbench.colorCustomizations` and `editor.tokenColorCustomizations` in `settings.json`. The file has comments and trailing commas, so edit it as jsonc and touch only these two keys.
- **The first time,** keep a copy of every file you touch.
- **Look up:** positions in `reference/geometry/color-programs.txt`, pictures in `reference/screens/color-programs-day.png` and the same with `-night`, behavior in `reference/src/11-wallpaper-apps.js`.

<!-- Read from the Quickshell `ii` config by a subagent on 2026-12-28. Static reading only: nothing was run. David: strike what you do not want to keep. -->

# The state of every active function, 2026-12-28

Status A of the inventory below, looked up in the code. **works**; **core**: built,
tested, and drawn by nothing until David designs it; **no**: not there.

| Function in Quickshell | State | Where, or why not |
|---|---|---|
| bar: show and hide, hide by itself, Super held | works | `edges.rs`, `hyprshellctl toggle` (the whole shell), `peek` |
| bar: load or temperature stay in sight while it is hidden | no | needs sampling while nobody looks. The battery has cards |
| bar: window name, vitals, workspaces, clock, updates, unread count | works | `bar.rs` |
| bar: an app's icon on its workspace | no | the design has numbers and dots |
| bar: clicks and wheel (panels, light, volume, workspaces, overview, upgrade) | works | `bar.rs`; not the back button (special workspace, previous track): iced gets it as a left click |
| bar: popup of cpu, gpu, temperature, battery (watts, time left, health) | works | the readout, `readout.rs` |
| bar: popup of the clock (date, uptime, five tasks) | core | `clock::ClockCard` |
| bar: weather, ask again; its popup | works | `weather.rs` in both crates |
| bar: sign of an answer | core | `ViewModel::answered` |
| bar: muted speaker and mic | works | a level when it changes; no sign, by design |
| bar: network and bluetooth | works | connected or not; strength is in `net.rs`, not drawn |
| bar: keyboard layout | works | `layout.rs`: a level when it changes, no cell; David has one layout |
| bar: tray | works | `tray/`; the arrow lists every program, the pin gives it a place |
| run: apps, sub-actions, sums, units, commands, web, clipboard, emoji, `/` actions, scripts | works | `run.rs`, `apps/` |
| run: preview of a clipboard image, hidden on public networks | core | `Clip::hidden`; the picture is listed by its size |
| run: `/konachanwallpaper`, seasonal osu! pictures | no | a script in `~/.config/hyprshell/actions/` can do it |
| run: buttons for image search and music | core | `hyprshellctl snip search`, `song` |
| overview: previews, click, close; drag to another workspace | works; core | `run.rs` (`Do::Grab`) |
| notifications: server, cards, actions, history over a restart, clear, quiet | works | `notify/` |
| notifications: groups | works | `Notes::groups`, one card per program |
| notifications: swipe, copy | core | `Notes::grab`, `Note::copy` |
| notifications: pictures and links in the text | no | the design's card has none |
| control: sliders, internet, bluetooth, audio, mic, night light, night mode, awake, quiet | works | `controls.rs`, `little.rs` |
| control: power profile, game mode, anti-flashbang buttons | works | |
| control: captive portal, details | core | `little::Hand::Portal`, `Details` |
| control: uptime, buttons for reload, settings, session | work | reload and power are beside the cross; settings are the config file, uptime is in the system card |
| control: reorder and resize the buttons | no | the design's order is fixed |
| calendar, tasks | works | `agenda.rs` |
| pomodoro, stopwatch | works, with a cell in the bar | `clocks.rs`, `hyprshellctl timer`, `pomodoro`, `stopwatch` |
| notes | core | `jotter.rs` |
| colors for GTK, Qt, terminals, VS Code | works | `programs.rs`, `docs/colors.md`; more with `[colors] apply` |
| settings app, welcome app | no | by decision. 12-hour time and other languages have no other home |
| ask: chat, models, prompts, saved chats, tools with approval | works | `ask/` |
| ask: markdown, code to copy or save, LaTeX, edit, again, delete | no | wait for a design |
| ask: wider, in a window of its own | no | a design |
| snip: region, window, copy, annotate, Pinta, search, OCR, translate | works | `snip/` |
| snip: boxes around pictures inside a window (`find_regions.py`) | no | needs OpenCV |
| snip: card with the translation | core | the English is copied and a card says so |
| record: region, screen, sound, gif | works | `snip/video.rs` |
| game menu: crosshair, recorder, mixer, graphs | works | `game/`; the crosshair has shapes of its own, not Valorant codes |
| game menu: floating picture, notes, resize, click through | no; notes core | a design |
| wallpaper: pictures, random; picker | works | `hyprshellctl wallpaper` |
| wallpaper: parallax, blur on public networks, upscale offer | no | zoom is 1 today, so the first does nothing |
| desktop: clock to drag, weather | no | the design has its own clock; `weather::Report` has the data |
| lock screen | in work | `lock/`, designed by David |
| session menu, warnings, hibernate, firmware | works; entries core | `session.rs` |
| popup of volume and light | works | `osd.rs`, `levels.rs`: the bar bulges |
| on-screen keyboard | works | `osk/`; no pin: it lies over the windows and can be dragged |
| cheatsheet; periodic table | core; no | `keys.rs`, `hyprshellctl keys` |
| media popup | works | the readout, `music.rs`; no sound waves (`cava`) |
| polkit dialog | works | `polkit/`, `permission.rs`; never with the real polkit |
| corners | works | `[corners]`, `corner.rs`: held for 220 ms |
| battery warnings, suspend, sounds | works | `battery.rs`: hibernates after a countdown; never seen with a real battery |
| offer to kill other daemons | no | the log says who has the name of the notifications |
| errors in the config | works | a card |
| click outside closes a panel | no | the spec does not have it; Esc, the cross and the command close |

# What happens to each Quickshell function

Written 2026-12-28 after the inventory below. David wants to keep the
functions, not the look. The slate design covers part of them; the rest need
his word, one line each: keep (and it gets a place in slate's language), leave
to another program, or drop.

## The slate design already has a place for these

| Step of `docs/design/PLAN.md` | Functions |
|---|---|
| 2, the bar (built) | window name, what is playing, cpu / gpu / temp / battery, workspaces with a click, clock and date, pending updates |
| 4, run | apps, shell commands, sums, web search |
| 5, notifications | the notification server, popups, history, actions, clear all, quiet |
| 6, control and color | light, volume, gamma; internet, bluetooth, audio and night light with their little menus; night mode, awake, quiet, mic; colors, swirl, wallpaper; calendar, to do, timer |
| 7, snip and record | region and window shots, copy, open in an editor, record a region or a screen, the recording cell in the bar |
| 8, the rest | wallpaper, quit menu (lock, sleep, log out, restart, shut down), game menu (crosshair, recorder, mixer, system with a process list), ask, window previews in run |

## Not in the design: David decides

Most used first, as far as the keybinds tell.

| Function in Quickshell | Nearest place in slate | Note |
|---|---|---|
| lock screen (PAM, fingerprint), called by hypridle | quit menu's `lock` | the design only names the word. A session lock is security code: `hyprlock` is already installed and is the safe default |
| polkit agent (`pkexec` prompts) | none | without one, programs that ask for root silently fail. Built since: the permission card |
| clipboard history (Super+V), emoji (Super+E) | run, as two more kinds of result | capture stays with `wl-paste` and `cliphist` |
| OCR, OCR and translate, image search (Super+Shift+T, U, A) | snip, as more actions on a box | image search uploads the picture to a public host |
| volume and brightness popup (OSD), brightness keys | none | the keys would call `hyprshellctl` |
| system tray | the bar's tray cell | designed 2026-12-29, built |
| weather | the bar has the cell, no source | Quickshell asks `wttr.in` for Lausanne every 30 min |
| media popup (all players, seek, cover), clicks on the media cell | bar's media cell | the design shows the title only |
| wallpaper picker with thumbnails, random wallpaper | control's `wallpaper` button | |
| colors pushed to GTK, Qt, kitty, VS Code (matugen) | color menu | `other programs`, designed 2026-12-29, built |
| keybind cheatsheet, settings app, welcome app | none | the first is built without its look; the config is one TOML file by decision |
| unit conversion, `/todo`, `/dark`, `/accentcolor`, `/superpaste` and the other `/` actions, desktop-entry sub-actions, music recognition | run | |
| low battery warnings, suspend at 5%, plug sounds | notifications | |
| power profile, game mode, anti-flashbang, keep awake on by default | control's buttons | awake is in the design, the others are not |
| pomodoro with sound, stopwatch with laps, notes | control's timer; game menu | one tab for both clocks; notes have no design |
| bar: hide by itself, scroll for brightness and volume, hover popups, keyboard layout, click on updates to upgrade | bar | |
| hot corners that open the panels | none | |
| the assistant's tools: read and change the shell config, run commands after approval | ask | which assistant is still open |

Broken or dead in Quickshell today, so nothing to keep: the wallpaper key
(needs `kdialog`), video wallpaper, the FPS limiter, WARP, EasyEffects, the
zoom calls, `overviewToggle`, the `waffle` panel family, the dock, the anime
tab, the translator tab.

# Inventory of the Quickshell `ii` shell

**Base path** for all relative paths below: `/home/ovsiankina/dotfiles/dots/.config/quickshell/ii/` (`~/.config/quickshell/ii` is the live path).
**User config** (decides on/off): `/home/ovsiankina/.config/illogical-impulse/config.json`. Schema and defaults are in `modules/common/Config.qml`.

**Status:** A = active; OFF = disabled by current config or unused by it; DEAD = unreferenced or cannot fire; BROKEN = expected to fail.
This is from static reading only. Nothing was run, and "missing" programs come from `command -v`.

## Findings to read first
- **Wallpaper picking looks BROKEN.** `wallpaperSelector.useSystemFileDialog=true`, so Ctrl+Super+T runs `switchwall.sh` with no image. That calls `kdialog`, which is not installed. The in-shell picker is bypassed.
- **AI is local-only** (`policies.ai=2`): only Ollama models can be selected. The anime tab is off (`policies.weeb=0`), and the translator tab and dock are off.
- **Dead binds:** `quickshell:overviewToggleRelease` (Super+J, which also runs barToggle) and `quickshell:overviewToggle` (Super+Tab) name no existing shortcut. `ipc call zoom` (Super+keypad +/-) has no handler.
- **The cheatsheet parses `hyprland/keybinds.conf` and `custom/keybinds.conf`**, not the `.lua` files that are actually in use.
- **Missing programs:** kdialog, warp-cli, easyeffects, satty, mpvpaper, mangohud, plasma-systemmonitor. EasyEffects is autostarted, and plasma-systemmonitor is the configured task manager.
- **Two panel families exist.** `ii` is in use; `waffle` (Windows 11 style) is one keypress away (Ctrl+Super+P).

## 1. bar
Current settings: bottom, horizontal, auto-hide on, plain rectangle, 8 workspaces.

| Function | Where | Depends on | Trigger | Status |
|---|---|---|---|---|
| Show, hide, toggle the bar | modules/ii/bar/Bar.qml | IPC `bar`; global `barToggle/Open/Close` | Super+J, IPC | A |
| Auto-hide, reveal on edge hover or holding Super (240 ms) | Bar.qml | `workspaceNumber` global | automatic | A |
| Battery, high CPU, RAM or temperature items stay visible while the bar is hidden | bar/custom/OvResourceRow.qml, OvBatteryIndicator.qml | thresholds | automatic | A |
| Vertical bar variant (with own clock, date, media) | modules/ii/verticalBar/ | `bar.vertical` | config | OFF |
| Multi-monitor selection, corner style, grouping, background, compact layout on narrow screens | Bar.qml, BarContent.qml | `bar.*` config | automatic | A |
| Active window app and title (else "Desktop / Workspace N") | bar/ActiveWindow.qml | hyprctl JSON, toplevels | automatic | A |
| Left area: click opens the left panel, scroll changes brightness (with hint) | BarContent.qml | Brightness, Hyprsunset gamma | click, scroll | A |
| AI/booru reply indicator on the left panel button | bar/LeftSidebarButton.qml | Ai, Booru signals | automatic | A |
| Right area: click opens the control menu, scroll changes volume (with hint) | BarContent.qml | Pipewire | click, scroll | A |
| RAM, swap and CPU rings | OvResourceRow.qml, services/ResourceUsage.qml | /proc/meminfo, /proc/stat | 3 s timer | A (thresholds read nonexistent `resources.ramHigh/cpuHigh`, so fixed at 80) |
| CPU temperature, pulses above 70 °C | bar/custom/OvCpuTempIndicator.qml | /sys thermal_zone0/1, hwmon0 | timer | A |
| Resources hover popup (used, free, total, load, temp, max frequency) | bar/ResourcesPopup.qml | `lscpu` | hover | A |
| Battery percent, charging bolt, low pulse | bar/custom/OvBatteryIndicator.qml | UPower | automatic | A (hidden without battery) |
| Battery popup (time to full or empty, watts, health) | bar/BatteryPopup.qml | UPower | hover | A |
| Media title; left = player popup, middle = play/pause, right/forward = next, back = previous | bar/Media.qml | MPRIS | mouse | A |
| Workspace indicators with occupied state and largest app icon; click to focus, scroll to switch | bar/Workspaces.qml | Hyprland IPC, desktop entries | click, scroll | A |
| Back mouse button toggles the special workspace; right-click opens the overview | Workspaces.qml, BarContent.qml | Hyprland | mouse | A |
| Workspace numbers while Super is held (custom number map, nerd font) | Workspaces.qml | `workspaceNumber` global | hold Super | A |
| Clock and date | bar/ClockWidget.qml, services/DateTime.qml | system clock | automatic | A |
| Clock popup: date, uptime, up to 5 pending todos | bar/ClockWidgetPopup.qml | /proc/uptime, todo.json | hover | A |
| Weather icon and temperature | bar/weather/WeatherBar.qml, services/Weather.qml | `curl wttr.in` + `jq`, city Lausanne | 30 min timer | A |
| Weather popup (feels like, UV, wind, rain, humidity, visibility, pressure, sunrise, sunset) | bar/weather/WeatherPopup.qml | same | hover | A |
| Manual weather refresh with notification | WeatherBar.qml | notify-send | right-click | A |
| GPS-based location | services/Weather.qml | QtPositioning, GeoClue agent | `enableGPS` | OFF |
| Pending repo and AUR update counts (advice thresholds 75/200) | bar/custom/OvUpdatesIndicator.qml, services/Updates.qml, OvUpdates.qml | `checkupdates`, `yay -Qua` | 120 min (AUR count only after the first interval) | A |
| Click updates: left = `yay -Syu`, right = `sudo pacman -Syu` in a terminal | OvUpdatesIndicator.qml | kitty, zsh | click | A |
| Muted speaker and muted mic icons | BarContent.qml | Pipewire | automatic | A |
| Keyboard layout code | bar/HyprlandXkbIndicator.qml, services/HyprlandXkb.qml | hyprctl devices, xkb base.lst | automatic | A (only with more than 1 layout) |
| Unread count or silent icon | bar/NotificationUnreadCount.qml | Notifications | automatic | A |
| Wi-Fi strength / ethernet icon | BarContent.qml, services/Network.qml | `nmcli monitor` | automatic | A |
| Bluetooth state icon | BarContent.qml | Bluetooth D-Bus | automatic | A |
| System tray: activate, context menu with submenus, pin/unpin, overflow, tooltips | bar/SysTray*.qml, services/TrayService.qml | StatusNotifierItem D-Bus | left/right click | A |
| Quick buttons: screenshot, record, color picker, keyboard, mic, dark mode, power profile | bar/UtilButtons.qml | region IPC, record.sh, hyprpicker, wpctl | click | OFF (all seven false) |
| Recording indicator | none | | | **Does not exist.** Only Recorder notifications, and the lock screen never shows it |
| Screen-share / mic-in-use detection | services/Privacy.qml | Pipewire links | | DEAD (unreferenced) |

## 2. launcher "run" and overview

| Function | Where | Depends on | Trigger | Status |
|---|---|---|---|---|
| Open the launcher and overview | modules/ii/overview/Overview.qml | global `searchToggle`, IPC `search` (toggle/open/close/workspacesToggle) | Super+P | A |
| Toggle on Super release, with cancel on other key or mouse | Overview.qml | `searchToggleRelease`, `...Interrupt` | only the interrupt is bound | DEAD (release variant unbound) |
| Fuzzy app search and launch (optional Levenshtein mode) | services/LauncherSearch.qml, AppSearch.qml | desktop entries, fuzzysort | type (`>` prefix) | A |
| Desktop-entry sub-actions, terminal apps in a terminal | LauncherSearch.qml | kitty | click | A |
| Sums, unit conversion | LauncherSearch.qml | `qalc` | digits or `=` | A, Enter copies |
| Run a shell command (`sudo` goes to a terminal with fish) | LauncherSearch.qml | bash, fish | `$` | A |
| Web search with excluded sites | LauncherSearch.qml | DuckDuckGo URL, xdg-open | `?` | A |
| Clipboard history: search, copy, delete (Shift+Del), image previews | LauncherSearch.qml, services/Cliphist.qml | cliphist, wl-copy | `;`, Super+V | A |
| Blur sensitive clipboard images on public networks | LauncherSearch.qml | SSID keywords | automatic | A (workSafety on) |
| Emoji search and copy | services/Emojis.qml | ~/.config/hypr/hyprland/scripts/fuzzel-emoji.sh data | `:`, Super+E | A |
| `/accentcolor [hex]` (no argument = pick with hyprpicker) | LauncherSearch.qml | switchwall.sh | `/` | A |
| `/dark`, `/light` | same | switchwall.sh | `/` | A |
| `/konachanwallpaper` | same | konachan.net | `/` | A |
| `/wallpaper` (opens the in-shell picker, bypassing the file-dialog flag) | same | | `/` | A |
| `/superpaste N[i]`: paste the last N entries or images | same, Cliphist.qml | ydotool | `/` | A |
| `/todo text` | same, services/Todo.qml | todo.json | `/` | A |
| `/wipeclipboard` | same | cliphist wipe | `/` | A |
| User script actions | LauncherSearch.qml | ~/.config/illogical-impulse/actions/ | `/name args` | A, folder is empty |
| Pin/reorder launcher apps | services/LauncherApps.qml | `launcher.pinnedApps` | used by waffle start menu only, as far as seen | OFF in ii |
| Google Lens button | overview/SearchBar.qml | region IPC `search` | click | A |
| Recognize-music button | SearchBar.qml, services/SongRec.qml | songrec, parec, ffmpeg | click | A |
| Workspace overview with live window previews (1x5 grid per page) | overview/OverviewWidget.qml, OverviewWindow.qml | screencopy, hyprctl | with launcher; Left/Right switch workspace | A |
| Click focus, drag windows between workspaces, close a window from a preview | OverviewWidget.qml | Hyprland IPC | click, drag, middle-click (not checked) | A |

## 3. notifications

| Function | Where | Depends on | Trigger | Status |
|---|---|---|---|---|
| Notification server (actions, markup, links, images, persistence) | services/Notifications.qml | org.freedesktop.Notifications | automatic | A |
| Popups on the focused monitor, 9 s default, sender timeout honoured, transient discarded | modules/ii/notificationPopup/, modules/common/widgets/NotificationItem.qml, NotificationGroup.qml | | automatic | A |
| Grouped by app, expand, swipe/drag to dismiss | NotificationGroup.qml, DragManager.qml | | mouse | A |
| Invoke actions; copy and dismiss buttons | NotificationItem.qml, Notifications.qml | | click | A |
| History list, survives restarts (actions lost) | sidebarRight/notifications/NotificationList.qml | ~/.cache/quickshell/notifications/notifications.json | open control menu | A |
| Count and clear all | NotificationList.qml | | button | A |
| Do-not-disturb | notifications toggle, list status button | `Notifications.silent` (not persisted) | click | A |
| Popups suppressed and marked read while the control menu is open | GlobalStates.qml | | automatic | A |

## 4. control menu (right sidebar, modules/ii/sidebarRight/)

| Function | Where | Depends on | Trigger | Status |
|---|---|---|---|---|
| Open/close | SidebarRight.qml | IPC `sidebarRight`, global `sidebarRightToggle` | Super+N, bar, screen corners, Esc | A |
| Uptime header | SidebarRightContent.qml | /proc/uptime | open | A |
| Reload Hyprland and shell | same | hyprctl reload | button | A |
| Open settings app; open session menu | same | settings.qml | buttons | A |
| Volume, mic, brightness sliders | QuickSliders.qml | Pipewire, Brightness | drag | A |
| Toggle editor (enable, resize, reorder) | quickToggles/AndroidQuickPanel.qml, androidStyle/ | config | edit button | A |
| Classic toggle style | ClassicQuickPanel.qml, classicStyle/ | | `quickToggles.style` | OFF |

Toggle models are in `modules/common/models/quickToggles/`. "Shown" means it is in the current layout; the others can be added through the editor.

| Toggle | Depends on | Status |
|---|---|---|
| Wi-Fi on/off (menu: network list) | nmcli | A, shown |
| Bluetooth on/off (menu: devices) | BlueZ D-Bus | A, shown |
| Keep awake, persisted per Hyprland session, **on by default** (services/Idle.qml) | Wayland idle inhibitor | A, shown |
| Mic mute (menu: input devices) | Pipewire | A, shown |
| Dark/light mode | switchwall.sh, gsettings | A, shown |
| Speaker mute (menu: mixer) | Pipewire | A, shown |
| Night light (menu: settings) | hyprsunset | A, shown |
| Do-not-disturb | Notifications | available |
| Power profile cycle | power-profiles-daemon D-Bus | available |
| Game mode (no gaps, blur, shadow; allow tearing) | hyprconfigurator.py writing hypr/hyprland/shellOverrides/main.conf | available |
| Anti-flashbang screen shader | Hyprland screen_shader | available; here a shade over bright windows |
| Cloudflare WARP (auto-registers) | warp-cli | BROKEN (missing) |
| EasyEffects on/off and open | easyeffects | BROKEN (missing) |
| Identify music (right-click: system sound or mic) | songrec | available |
| On-screen keyboard | | available |
| Screen snip; color picker | region IPC; hyprpicker | available |

| Function | Where | Depends on | Trigger | Status |
|---|---|---|---|---|
| Wi-Fi list, rescan, connect, password entry, disconnect, captive portal, details app | wifiNetworks/, services/Network.qml | nmcli, nmcheck.gnome.org, kcmshell6 | right-click toggle | A |
| Bluetooth list: connect, disconnect, pair/"always connect", forget, details | bluetoothDevices/ | BlueZ, kcmshell6 | right-click | A |
| Per-app volume mixer, output/input device choice, external mixer | volumeMixer/ | Pipewire, pavucontrol | right-click | A |
| Night light: on now, auto schedule, color temperature, gamma, brightness | nightLight/NightLightDialog.qml, services/Hyprsunset.qml | `hyprctl hyprsunset` | dialog | A (auto off) |
| Anti-flashbang by content-adaptive backlight | NightLightDialog.qml, services/Brightness.qml | grim + magick on window/workspace change | toggle | OFF |
| Month calendar (scroll or PgUp/PgDn, jump to today). **No agenda or events** | calendar/ | locale en-GB | bottom group | A |
| Todo list: add, done, undone, delete (`N` to add) | todo/, services/Todo.qml | ~/.local/state/quickshell/user/todo.json | bottom tab | A |
| Pomodoro with notifications and optional sound, survives restarts | pomodoro/, services/TimerService.qml | states.json | Space/S, R | A (sound off) |
| Stopwatch with laps | pomodoro/Stopwatch.qml | states.json | Space, L, R | A |
| Collapse bottom group, remember tab | BottomWidgetGroup.qml | states.json | click, Ctrl+PgUp/Dn | A |
| Color generation from wallpaper or accent: shell, GTK light/dark, Qt/KDE (Kvantum), kitty and open terminals, VS Code; scheme type, auto detection | scripts/colors/, scripts/kvantum/, services/MaterialThemeLoader.qml | matugen, python venv, gsettings, kde-material-you-colors | wallpaper/theme change | A (scheme monochrome) |
| Settings app: quick, general, bar, background, interface, services, advanced, about; copy/open config | settings.qml, modules/settings/ | writes config.json | Super+Shift+/, button | A |
| Audio protection (limit volume jumps and maximum) | services/Audio.qml | Pipewire | automatic | OFF |

## 5. "ask" side panel (left sidebar, modules/ii/sidebarLeft/)

| Function | Where | Depends on | Trigger | Status |
|---|---|---|---|---|
| Open/close; expand Ctrl+O, pin Ctrl+P, detach to window Ctrl+D; tabs Ctrl+PgUp/Dn | SidebarLeft.qml, SidebarLeftContent.qml | IPC `sidebarLeft`, hyprctl | Super+A/B/O, Super+Alt+A, corners, bar | A |
| Streaming AI chat | AiChat.qml, services/Ai.qml | curl via a generated script in /tmp/quickshell/ai/request.sh | Enter | A |
| Local Ollama models, auto-listed | Ai.qml, scripts/ai/show-installed-ollama-models.sh | `ollama list`, localhost:11434/v1/chat/completions | `/model` | A |
| Gemini 2.5 Flash and 3 Flash | Ai.qml, ai/GeminiApiStrategy.qml | generativelanguage.googleapis.com | `/model` | OFF (policy) |
| Mistral Medium 3 | ai/MistralApiStrategy.qml | api.mistral.ai | `/model` | OFF (policy) |
| Custom OpenAI-compatible models (configured: OpenRouter DeepSeek R1 distill) | ai/OpenAiApiStrategy.qml, `ai.extraModels` | openrouter.ai | `/model` | OFF (policy) |
| API keys: `/key VALUE`, `/key get`, `/key` for instructions | Ai.qml, services/KeyringStorage.qml | secret-tool, attribute `application=illogical-impulse`, JSON `.apiKeys.<key_id>`; passed to curl as env `API_KEY` | command | A |
| Context sent: system prompt with `{DISTRO} {DE} {DATETIME} {WINDOWCLASS}`, full chat history, temperature, tool definitions, attached file | Ai.qml | | each request | A |
| Tools: functions / search / none (`/tool`) | Ai.qml | Gemini grounding for search | command | A |
| Model can read the shell config | get_shell_config | config.json | model call | A |
| Model can **set shell config without approval** | set_shell_config | config.json | model call | A |
| Model can run shell commands after Approve/Reject | run_shell_command, MessageCodeBlock.qml | bash | button | A |
| Attach file (Gemini only), paste clipboard image with Ctrl+V | AiChat.qml, AttachedFileIndicator.qml | Gemini file upload, `file`, `identify` | `/attach` | OFF here |
| System prompts: default, custom, load, print | `defaults/ai/prompts/`, ~/.config/illogical-impulse/ai/prompts/ | | `/prompt` | A (`/prompt` overwrites config) |
| Save/load chats; auto-save lastSession | Ai.qml | ~/.local/state/quickshell/user/ai/chats/*.json | `/save`, `/load` | A |
| `/clear`, `/temp`, `/test`, command autocomplete | AiChat.qml | | typing | A |
| Message regenerate, copy, edit (Ctrl+S), view source, delete | aiChat/AiMessage.qml | | buttons | A |
| Markdown, code highlight, copy code, save code to Downloads | aiChat/MessageCodeBlock.qml | | buttons | A |
| LaTeX rendering | MessageTextBlock.qml, services/LatexRenderer.qml | /opt/MicroTeX | automatic | A |
| Thinking blocks, citations, search query links, token count | aiChat/ | | automatic | A |
| Translator tab (languages, paste, copy, search) | Translator.qml, translator/ | `trans` | tab | OFF |
| Anime booru browser: `/mode /clear /next /safe /lewd`, tag suggest, open, source, download to Pictures/homework | Anime.qml, anime/, services/Booru.qml | yande.re, konachan.net, zerochan.net, danbooru.donmai.us, gelbooru.com, api.waifu.im, t.alcy.cc | tab | OFF |
| AI summary or translation of the primary selection, as a notification (outside the shell) | ~/.config/hypr/hyprland/scripts/ai/primary-buffer-query.sh | Ollama /api/generate | Super+Shift+Alt+right-click | A |

## 6. screenshot, region, OCR, recording, color

| Function | Where | Depends on | Trigger | Status |
|---|---|---|---|---|
| Region selector over a frozen screen; rectangle (aim lines) or circle | modules/ii/regionSelector/, common/utils/TempScreenshotProcess.qml | grim, IPC `region` | the shortcuts below, Esc | A |
| Auto-target windows, layers and detected image regions | RegionSelection.qml, scripts/images/find_regions.py | hyprctl, python venv | hover, click | A (layers off) |
| Copy; also save if a path is set (~/Pictures/Screenshots) | common/utils/ScreenshotAction.qml | magick, wl-copy | Super+Shift+S, left drag | A |
| Annotate | same | swappy (satty option is missing) | right drag | A |
| Snip then open in Pinta | keybinds.lua | pinta, jq | Super+Shift+D | A |
| Google Lens search | ScreenshotAction.qml | uploads the image to uguu.se, opens lens.google.com | Super+Shift+A | A |
| OCR to clipboard | ScreenshotAction.qml | tesseract, all languages | Super+Shift+T | A |
| OCR German and translate to English | scripts/ocr/ocr-translate.sh, ocr_daemon.py | RapidOCR venv in ~/.local/state/quickshell/ocr-venv, socket $XDG_RUNTIME_DIR/ocr-translate.sock, socat, translate.googleapis.com, `trans` fallback | Super+Shift+U | A |
| Translation result card: copies English, auto-hides 8 to 30 s, hover holds, click closes | regionSelector/TranslationResult.qml | IPC `ocrTranslate display/hide` | from the script | A |
| Record a region, with or without sound; same key or call stops | scripts/videos/record.sh | wf-recorder, slurp, pactl, saves to ~/Videos | Super+Shift+R / V | A |
| Record the focused monitor | record.sh `--fullscreen --sound` | wf-recorder | overlay recorder | A |
| Full-screen shot to clipboard or file (outside the shell) | keybinds.lua | grim | Print, Ctrl+Print | A |
| Color picker | hyprpicker | | Super+Shift+C | A |

## 7. game overlay / system panel (modules/ii/overlay/)

| Function | Where | Depends on | Trigger | Status |
|---|---|---|---|---|
| Open overlay with widget taskbar, clock, battery; darken and zoom | Overlay.qml, OverlayTaskbar.qml | IPC `overlay toggle`, `overlayToggle` | Super+G, Esc | A |
| Every widget: drag, resize, center, pin over games, click-through, close; position remembered | StyledOverlayWidget.qml | states.json | title buttons | A |
| Crosshair from a Valorant code (editor at vcrdb.net) | crosshair/ | `crosshair.code` | taskbar | A |
| FPS limit | fpsLimiter/ | edits MangoHud.conf, `pkill -SIGUSR2 mangohud` | taskbar | BROKEN (mangohud missing) |
| Floating image or GIF (remote URL, scroll to scale) | floatingImage/ | curl, default tenor.com GIF | taskbar | A |
| Recorder panel: shot region, full shot, record region, record screen, open folder | recorder/Recorder.qml | region IPC, record.sh | buttons | A |
| Resource graphs (CPU, RAM, swap, temp history). **No process list** | resources/Resources.qml | ResourceUsage | taskbar | A |
| Notes with copyable `-` bullets, autosave | notes/ | ~/.local/state/quickshell/user/notes.txt | taskbar | A |
| Volume mixer (output/input) | volumeMixer/ | Pipewire | taskbar | A |
| Process list / task manager | external only | plasma-systemmonitor (config, missing); Ctrl+Shift+Esc tries gnome-system-monitor, then plasma, then btop | | not in the shell |

## 8. wallpaper, lock, session, OSD and others

| Function | Where | Depends on | Trigger | Status |
|---|---|---|---|---|
| Wallpaper drawn per monitor, hidden when fullscreen | modules/ii/background/Background.qml | magick identify | automatic | A |
| Parallax with workspace and sidebar (zoom is 1) | Background.qml | | automatic | A |
| Blur wallpaper on public networks or unsafe filenames | Background.qml | workSafety keywords | automatic | A |
| Desktop clock (cookie/digital, date styles, quote), draggable, auto "least busy" placement | background/widgets/clock/, AbstractBackgroundWidget.qml, scripts/images/least_busy_region.py | python venv | automatic, drag | A (free placement) |
| AI wallpaper category to style the clock | scripts/ai/gemini-categorize-wallpaper.sh | Gemini | `aiStyling` | OFF |
| Desktop weather widget, draggable | background/widgets/weather/ | Weather | automatic | A |
| Video wallpaper with restore at login | switchwall.sh, hypr/custom/scripts/__restore_video_wallpaper.sh | mpvpaper | | BROKEN (missing; restore script empty) |
| Upscale offer for small wallpapers | switchwall.sh | upscayl | notification | A |
| In-shell picker: thumbnails, folders, history, search `/`, keyboard navigation, paste path, light/dark choice, random | modules/ii/wallpaperSelector/, services/Wallpapers.qml, scripts/thumbnails/ | ~/Pictures/Wallpapers, thumbgen venv or magick | `/wallpaper` only | A but not on the key (see top) |
| System file dialog picker | switchwall.sh | kdialog | Ctrl+Super+T | BROKEN |
| Random wallpaper from the current folder | WallpaperSelector.qml | IPC `wallpaperSelector random` | Ctrl+Super+Alt+T | A |
| Random from Konachan or osu! seasonal | scripts/colors/random/ | konachan.net, osu.ppy.sh | settings, welcome, `/` | A |
| Set wallpaper by IPC | Wallpapers.qml | IPC `wallpapers apply PATH` | external | A |
| Lock screen: password (PAM), clock, blur, shape characters, "Locked" text, user name, keyboard layout, battery, tray | modules/ii/lock/, common/panels/lock/ | WlSessionLock, PAM, IPC `lock activate/focus`, global `lock/lockFocus` | Super+Alt+L, hypridle | A |
| Fingerprint unlock | LockContext.qml, pam/fprintd.conf | fprintd (the conf file is empty, 0 lines) | automatic | A only if enrolled |
| Sleep, shutdown, reboot buttons; password required for power actions | LockSurface.qml | systemctl | click | A |
| Unlock and keep awake (Ctrl) | LockSurface.qml, LockContext.qml | Idle | Ctrl+Enter or unlock | A |
| Moves workspaces away while locked, restores after | lock/Lock.qml | hyprctl eval | automatic | A |
| Unlock GNOME keyring at unlock | scripts/keyring/unlock.sh | gnome-keyring-daemon | | OFF |
| Lock at startup; use hyprlock instead | LockScreen.qml | | config | OFF |
| Session menu: lock, sleep, logout, task manager, hibernate, shutdown, reboot, reboot to firmware; keyboard navigable | modules/ii/sessionScreen/, common/functions/Session.qml | loginctl, systemctl; kills all window PIDs before logout or power off | Ctrl+Alt+Del, IPC `session`, Esc | A |
| Warnings: package manager running, download in progress | services/SessionWarnings.qml | pidof, ~/Downloads | on open | A |
| OSD for volume and mute, brightness, gamma, protection warning; hover dismisses | modules/ii/onScreenDisplay/ | IPC `osdVolume`, global `osdVolumeTrigger/Hide` | automatic, 1 s | A |
| Brightness keys per focused monitor, DDC for external; below 0% lowers gamma | services/Brightness.qml | brightnessctl, ddcutil, IPC `brightness increment/decrement` | XF86 keys, scroll | A |
| On-screen keyboard: layouts, shift/caps, pin | modules/ii/onScreenKeyboard/, services/Ydotool.qml | ydotool | Super+K, IPC `osk` | A |
| Cheatsheet: keybinds by section | modules/ii/cheatsheet/, services/HyprlandKeybinds.qml, scripts/hyprland/get_keybinds.py | reads the `.conf` files | Super+/, IPC `cheatsheet` | A (may be stale) |
| Cheatsheet: periodic table tab | CheatsheetPeriodicTable.qml | | tab | A |
| Media popup: all players, cover art, progress/seek, controls, audio visualizer | modules/ii/mediaControls/ | MPRIS, cava, curl for art | Super+D, IPC `mediaControls` | A |
| Media IPC: pauseAll, playPause, previous, next | services/MprisController.qml | IPC `mpris` | external | DEAD here (keys use playerctl) |
| Duplicate player filtering | MprisController.qml | | automatic | A |
| Clipboard capture refresh | Cliphist.qml | IPC `cliphistService update` from wl-paste watchers | automatic | A |
| Polkit authentication dialog | modules/ii/polkit/, services/PolkitService.qml | Polkit agent D-Bus | automatic | A |
| Fake rounded screen corners | screenCorners/ScreenCorners.qml | | `fakeScreenRounding` | OFF (0) |
| Corner actions: hover or click top corners to open panels (left/right), scroll for brightness/volume | ScreenCorners.qml | `sidebar.cornerOpen` | hover (clickless) | A (debug `visualize` is on) |
| Dock with pinned and running apps, previews, close, pin | modules/ii/dock/, services/TaskbarApps.qml | toplevels | edge hover | OFF |
| Waffle family: taskbar, start menu with search and app categories, task view, action center (incl. media), notification center with calendar and focus timer, own lock, OSD, polkit, snip, session screen | modules/waffle/, panelFamilies/WaffleFamily.qml | own IPC `osd` plus the shared names | Ctrl+Super+P, IPC `panelFamily cycle` | A but not selected |

## 9. no home in the list

| Function | Where | Depends on | Trigger | Status |
|---|---|---|---|---|
| Low and critical battery notifications | services/Battery.qml | notify-send | automatic | A |
| Auto suspend at 5% | Battery.qml | systemctl | automatic | A |
| Battery full (85%) notification; plug/unplug sounds | Battery.qml, Audio.qml | ffplay, freedesktop sounds | automatic | A |
| Welcome app on first run (also sets a default wallpaper) | welcome.qml, services/FirstRunExperience.qml | ~/.local/state/quickshell/user/first_run.txt | Super+Shift+Alt+/ | A |
| Conflict killer: offers to kill kded6, mako, dunst | services/ConflictKiller.qml, killDialog.qml | pidof, killall | startup | A |
| UI translations; generate a new one with Gemini | services/Translation.qml, translations/, scripts/ai/gemini-translate.sh | Gemini | settings, welcome | A |
| 12/24 h setting also edits hyprlock.conf | modules/settings/GeneralConfig.qml | sed | settings | A |
| Persisted runtime state | modules/common/Persistent.qml | ~/.local/state/quickshell/states.json | automatic | A |
| Config live reload; reload popup with errors | Config.qml, ReloadPopup.qml | file watch | automatic | A |
| Click-outside-to-close for panels | services/GlobalFocusGrab.qml | Hyprland focus grab | automatic | A |

## Key bindings that call into the shell
All are in `/home/ovsiankina/.config/hypr/hyprland/keybinds.lua`, in submap `global`. The custom keybinds file adds nothing. "global X" means `hl.dsp.global("quickshell:X")`.

| Keys | Does | Command |
|---|---|---|
| Super+P | launcher | global searchToggle |
| Ctrl+Super_L/R, Super+mouse or wheel, catchall | cancel release-toggle | global searchToggleReleaseInterrupt |
| Hold Super | workspace numbers, reveal bar | global workspaceNumber |
| Super+J | toggle bar (first entry dead) | global barToggle; overviewToggleRelease |
| Super+Tab (long press) | nothing | global overviewToggle (dead) |
| Super+V | clipboard | global overviewClipboardToggle |
| Super+E | emoji | global overviewEmojiToggle |
| Super+A, B, O | left panel | global sidebarLeftToggle |
| Super+Alt+A | detach left panel | global sidebarLeftToggleDetach |
| Super+N | control menu | global sidebarRightToggle |
| Super+/ | cheatsheet | global cheatsheetToggle |
| Super+K | on-screen keyboard | global oskToggle |
| Super+D | media popup | global mediaControlsToggle |
| Super+G | overlay | global overlayToggle |
| Ctrl+Alt+Del | session menu | global sessionToggle |
| Super+Alt+L | lock | global lock |
| Ctrl+Super+T | wallpaper picker | global wallpaperSelectorToggle |
| Ctrl+Super+Alt+T | random wallpaper | global wallpaperSelectorRandom |
| Ctrl+Super+P | switch panel family | global panelFamilyCycle |
| Super+Shift+S, D | snip; snip to Pinta | global regionScreenshot |
| Super+Shift+A | Lens | global regionSearch |
| Super+Shift+T | OCR | global regionOcr |
| Super+Shift+U | translate | global regionTranslate |
| Super+Shift+R, V | record, with sound | global regionRecord, regionRecordWithSound |
| XF86MonBrightness Up/Down | brightness | `qs -c ii ipc call brightness increment/decrement \|\| brightnessctl` |
| Super+keypad 82/86 | zoom | `qs -c ii ipc call zoom zoomOut/zoomIn` (dead) |
| Ctrl+Super+R | restart shell | `killall ags agsv1 gjs ydotool qs quickshell; qs -c ii &` |
| Super+Shift+/ | settings | `launch_first_available.sh "qs -p ~/.config/quickshell/ii/settings.qml" ...` |
| Super+Shift+Alt+/ | welcome | `qs -p ~/.config/quickshell/ii/welcome.qml` |

**Fallbacks when the shell is down** (`qs -c ii ipc call TEST_ALIVE || ...`; I did not verify how `qs` exits for this):
- fuzzel on Super+P, V, Period
- wlogout on Ctrl+Alt+Del
- switchwall.sh on Ctrl+Super+T
- hyprshot on Super+Shift+S
- snip_to_search.sh on Super+Shift+A
- zoom.sh on the keypad keys

**Not shell calls:** volume, mic and media keys (wpctl, playerctl; the OSD reacts to Pipewire) and Super+Minus/Equal zoom (zoom.sh).

**Also outside keybinds.lua:**
- `hypridle.conf`: `lock_cmd` is global `lock`, `after_sleep_cmd` is global `lockFocus`, `before_sleep_cmd` is `loginctl lock-session`. All idle listeners are commented out.
- `execs.lua` starts: GeoClue agent, `qs -c ii`, video wallpaper restore, gnome-keyring-daemon (secrets), hypridle, dbus environment update, `easyeffects --service-mode`, two `wl-paste --watch ... cliphist store && qs ipc call cliphistService update`, `hyprctl setcursor`.

## Roles other programs rely on
- Notification daemon (org.freedesktop.Notifications), used by every `notify-send`, including hypr scripts.
- Polkit authentication agent (needed for `pkexec`).
- System tray host and StatusNotifierWatcher.
- Wallpaper (static images drawn by the shell).
- Session lock client. hypridle provides the loginctl-to-lock bridge and is a dependency, not part of the shell.
- Wayland idle inhibitor (keep awake).
- Starts hyprsunset if not running; night light and gamma go through it.
- Global shortcut and IPC server.
- Clipboard UI only; capture is by wl-paste and cliphist.
- Theme generator for GTK, Qt/KDE, terminals and editor.
- Writer of Hyprland overrides (`shellOverrides/main.conf`): game mode, shader.
- OSK input goes through ydotool, which needs ydotoold; I saw nothing that starts it.

## External programs, APIs, services

**System and D-Bus:** Hyprland IPC/hyprctl, Pipewire, UPower, BlueZ, power-profiles-daemon, MPRIS, StatusNotifierItem, Polkit, PAM, fprintd, logind/systemctl, Secret Service (gnome-keyring), QtPositioning/GeoClue, NetworkManager.

**Programs:**
- Network and audio: nmcli, warp-cli, wpctl, pactl, parec, ffplay, ffmpeg, cava, songrec, easyeffects, pavucontrol, playerctl.
- Display: hyprsunset, hyprpicker, hypridle, hyprlock, brightnessctl, ddcutil, grim, slurp, hyprshot.
- Capture and OCR: swappy/satty, wf-recorder, pinta, tesseract, RapidOCR (python), magick/identify, socat.
- Clipboard and input: cliphist, wl-copy/wl-paste, ydotool, fuzzel, wlogout.
- Tools: qalc, trans, jq, curl, file, lscpu, find, bc, secret-tool, busctl, checkupdates, yay, pacman.
- Theming: matugen, gsettings, python venv (`ILLOGICAL_IMPULSE_VIRTUAL_ENV` = ~/.local/state/quickshell/.venv), kde-material-you-colors, Kvantum, mpvpaper, kdialog, upscayl, MicroTeX, mangohud.
- Apps: kitty, zsh, fish, kcmshell6, plasma-systemmonitor, ollama, xdg-open.

**Network endpoints:**

| Endpoint | Used for |
|---|---|
| wttr.in | weather |
| localhost:11434 | Ollama |
| generativelanguage.googleapis.com | Gemini chat, file upload, wallpaper category, UI translation |
| api.mistral.ai | chat |
| openrouter.ai | chat |
| translate.googleapis.com (`client=gtx`), and whatever `trans` calls | translation |
| duckduckgo.com | web search |
| uguu.se (public upload) then lens.google.com | image search |
| nmcheck.gnome.org | captive portal |
| konachan.net, osu.ppy.sh/api/v2/seasonal-backgrounds | wallpapers |
| booru sites listed in section 5 | anime tab |
| media.tenor.com | floating image |
| album-art URLs from players | cover art |
| youtube.com, Shazam URLs | music recognition results |
| vcrdb.net | crosshair editor |
| github.com/end-4, end-4.github.io | help links |
| DuckDuckGo/Google favicon services | probably `Favicon.qml`; not read |

**Key and token locations** (no values were read):
- GNOME keyring item `application=illogical-impulse`, JSON field `.apiKeys.gemini`, `.apiKeys.mistral`, `.apiKeys.openrouter`. It is read by `services/KeyringStorage.qml`, `scripts/keyring/try_lookup.sh`, `gemini-translate.sh` and `gemini-categorize-wallpaper.sh`.
- The Zerochan username (not a secret) is in config `sidebar.booru.zerochan.username`.

## Not read, or read only partially
- **Filtered view:** services, `modules/ii` and the common models were read with imports and styling lines stripped, and `modules/ii` mostly only lines matching behaviour keywords. Small gestures may be missing.
- **Barely read:** `modules/waffle/` (only shortcut, IPC and command greps), `modules/settings/` (section titles and commands), `welcome.qml`, `killDialog.qml`.
- **Skipped:** `modules/common/widgets/` (including shapes), `waffle/looks`, the clock styling files, `translations/`, `assets/`, `periodic_table.js`, OSK `layouts.js`.
- **Script bodies skipped:** `generate_colors_material.py`, `scheme_for_image.py`, `kvantum/`, `find_regions.py`, `least_busy_region.py`, `get_keybinds.py`, `hyprconfigurator.py`, `ocr_daemon.py`, thumbnail scripts, VS Code color script.
- **Unrelated to the shell:** `hypr/scripts/youtube-blocker.sh` and the other `hypr/scripts/` helpers (swap-windows, screenshot scripts) are not part of it.

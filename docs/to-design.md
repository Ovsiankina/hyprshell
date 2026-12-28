# What waits for a design

Written 2026-12-28 for David. These are Quickshell's functions whose logic is
built, or whose place is known, and whose look is not. Nothing in this file is
on screen today unless a section says so.

The lock screen is not here: it has its own design and is being built.

**How to use it.** Take one row of the table at a time. "Shows" is all the data
there is, with honest sizes: design for the longest one, not for the example.
"Ready" is for the agent who builds it afterwards; you can skip it.

## All of them

Most used first, as far as the binds of the Quickshell setup tell. "Part" means it
goes into a surface that exists; "surface" means a new one.

| # | What | Kind | Keys in Quickshell | Code |
|---|---|---|---|---|
| [1](#1-volume-and-light-popup) | volume and light popup | surface | volume, mute, mic and brightness keys, wheel on the bar | ready |
| [2](#2-image-preview-in-the-clipboard-list) | image preview in the clipboard list | part of run | Super+V | mostly |
| [3](#3-runs-list-emoji-long-lists-one-kind-actions) | run's list: emoji, long lists, one kind, actions | part of run | Super+V, Super+E, Super+P | works, plain |
| [4](#4-dragging-a-window-to-another-workspace) | dragging a window to another workspace | part of run | Super+P, then the mouse | ready |
| [5](#5-media-popup) | media popup | surface | Super+D, click on the bar's cell | ready |
| [6](#6-the-password-card-polkit) | password card (polkit) | surface | none; it comes by itself | ready |
| [7](#7-tray-icons) | tray: icons | part of the bar | mouse | ready |
| [8](#8-tray-menu) | tray: menu | surface | mouse | ready |
| [9](#9-tray-tooltip) | tray: tooltip | surface | mouse | ready |
| [10](#10-translation-card) | translation card | surface | Super+Shift+U | mostly |
| [11](#11-wallpaper-picker) | wallpaper picker | surface | Ctrl+Super+T | ready |
| [12](#12-keybind-cheatsheet) | keybind cheatsheet | surface | Super+/ | ready |
| [13](#13-on-screen-keyboard) | on-screen keyboard | surface | Super+K | ready |
| [14](#14-notifications-grouped-by-app) | notifications grouped by app | part of the control menu | Super+N | ready |
| [15](#15-copy-on-a-notification) | copy on a notification | part of card and list | mouse | mostly |
| [16](#16-pulling-a-notification-aside) | pulling a notification aside | part of card and list | mouse | ready |
| [17](#17-three-buttons-power-game-mode-anti-flash) | buttons: power, game mode, anti-flash | part of the control menu | Super+N | ready |
| [18](#18-pomodoro-page) | pomodoro page | part of the agenda | Super+N | ready |
| [19](#19-stopwatch-page) | stopwatch page | part of the agenda | Super+N | ready |
| [20](#20-notes-page) | notes | part of the agenda or the game menu | Super+G | ready |
| [21](#21-portal-and-details-in-the-little-menus) | portal and details | part of the little menus | Super+N | ready |
| [22](#22-header-line-of-the-control-menu) | header line: uptime, reload, settings | part of the control menu | Super+N | not built |
| [23](#23-editing-the-buttons-folding-the-agenda) | editing the buttons, folding the agenda | part of the control menu | Super+N | not built |
| [24](#24-who-answers-backend-and-model) | ask: who answers, which model | part of ask | Super+A, B, O | ready |
| [25](#25-approve-and-deny) | ask: approve and deny | part of ask | same | ready |
| [26](#26-command-suggestions) | ask: suggestions after `/` | part of ask | same | ready |
| [27](#27-kept-conversations) | ask: kept conversations | part of ask | same | ready |
| [28](#28-markdown-in-answers) | ask: markdown in answers | part of ask | same | not built |
| [29](#29-buttons-on-a-message) | ask: buttons on a message | part of ask | same | not built |
| [30](#30-ask-in-a-window-and-wider) | ask in a window, and wider | surface | Super+Alt+A, ctrl+D, ctrl+O | not built |
| [31](#31-sign-on-the-bar-that-an-answer-came) | bar: an answer came | part of the bar | none | ready |
| [32](#32-popup-of-the-bars-clock) | bar: popup of the clock | surface | pointer over it | ready |
| [33](#33-weather-popup) | bar: weather popup | surface | pointer over it | ready |
| [34](#34-muted-speaker-and-microphone-on-the-bar) | bar: muted speaker and microphone | part of the bar | none | values only |
| [35](#35-keyboard-layout-on-the-bar) | bar: keyboard layout | part of the bar | none | ready |
| [36](#36-warning-line-in-the-quit-menu) | quit menu: warning line | part of the quit menu | Ctrl+Alt+Delete | ready |
| [37](#37-hibernate-and-firmware-in-the-quit-menu) | quit menu: hibernate, firmware | part of the quit menu | Ctrl+Alt+Delete | ready |
| [38](#38-sound-switch-in-the-recorder-card) | game menu: sound switch | part of the game menu | Super+G | mostly |
| [39](#39-song-button-in-run) | song button | part of run | mouse | ready |
| [40](#40-clock-and-date-over-a-picture) | clock and date over a picture | part of the wallpaper | none | question first |
| [41](#41-colors-from-the-picture) | colors from the picture | part of the color menu | none; came with each wallpaper | not built |

Three of them hold something back today:

- **6, the password card.** Until it exists Quickshell has to keep running, or
  programs that want root fail without a word.
- **1, the volume popup.** The keys work and nothing shows what they did.
- **7 to 9, the tray.** The shell does not ask programs for their icons before
  something draws them.

## What a design has to contain

An agent can build a surface without asking when the design has what
`docs/design` has for the ones that exist:

1. **A spec**, as `docs/design/specs/run.md`: what each part is for, what each
   key and click does, every state from the section below, and "done when".
2. **A geometry file**, as `docs/design/reference/geometry/run.txt`: every part
   measured at 1920 x 1080 with place, size, fill, radius, text, font and color
   token. One for each state that has another layout.
3. **Entries in `motion.json`**: part, duration, delay, easing, from, to, for
   opening and for closing. If a part does not move, say so in the spec.
4. **Day and night pictures** at 1920 x 1080, as in `reference/screens`: the
   usual state, and the fullest one with the longest texts.
5. **New icons as SVG** in one color, and **new colors as tokens**. Never a
   color that is only in a picture: you can change the inks, the text and the
   accent while the shell runs.
6. **Which existing part changes size**, if the new one takes its room.

A zip with a handoff markdown, as for the lock screen, is a good form.

## Limits that hold everywhere

They are left out of the sections unless they bite there. More of them are in
`docs/design/PORTING.md`.

- A surface is a rectangle on one layer of one monitor. Nothing can be drawn
  outside it, so what flies out, hangs over or shows a tooltip needs room in its
  surface or a surface of its own.
- **Only what says so takes the pointer.** A click beside a small surface goes to
  the window below; the surface never hears of it. "Click outside closes it"
  needs a surface over the whole screen.
- One surface at a time has the keyboard. Run, ask, quit and game close each
  other for it.
- No blur. No fading of a whole group: each color fades by itself, and a colored
  emoji or a picture in color text does not fade at all. iced's pictures and SVGs
  have an opacity of their own.
- Elliptical corners exist for plates, not for pictures: a picture gets one round
  radius, or a frame drawn over its corners.
- An SVG can be tinted with one color; a PNG or JPEG keeps its colors.
- No arcs and no lines at an angle: rings are dots or a small shader.
- No outline around letters except by drawing the word many times: for one or two
  words at once, not for a list.
- **Slate Grid has plain ASCII only.** Any text that a person or a program wrote
  (umlauts, French accents, other scripts) goes in Gemunu Libre. In Slate Grid
  such a letter leaves its font and pushes the line down by 3px.
- Text is not cut with points by itself; the shell measures and cuts. Say where a
  text is cut and where it wraps.
- Cells in the bar never animate, and the bar is 32px high (`DESIGN.md`).
- What moves costs frames, for as long as it moves. At rest it must cost none.

---

## 1. Volume and light popup

Replaces Quickshell's popup for the volume and brightness keys
(`XF86AudioRaiseVolume` and its neighbours, `XF86MonBrightnessUp`, `Down`), and
for the wheel on the bar and in the corners.

- **Shows:** which of four things changed (volume, mic, light, gamma); its value,
  0 to 1 (gamma 0.5 to 1.5, and a volume can be above 1 when another program set
  it); muted or not, for volume and mic; the name of the monitor (`DP-2`).
  Always one value at a time.
- **Lets you:** nothing yet. Quickshell's closes when the pointer goes over it.
- **States:** volume, mic, each of them muted, light, gamma. A new value takes
  the place of the old one and starts the time again. It is gone 1000 ms after
  the last change. Nothing appears for a monitor that takes no commands, or
  without a sound server.
- **Limits:** a held key changes the value many times a second, so nothing in it
  should have to finish a motion first. Changes that another program makes are
  seen only while the control menu or the mixer is open; seeing them always
  means one more process (`pactl subscribe`) for as long as the shell runs. For
  those changes the monitor it names can be out of date. Your call.
- **Lives:** `overlay`, on the monitor named in the data, no keyboard. Quickshell
  puts it in the middle of the edge where the bar is: the bottom, with your config.
- **Nearest part:** a slider row of the control menu (`specs/options.md`).
- **Ready:** `Osd`, `What`, `STAYS` and the switch `shown()` in
  `hyprshell-core/src/osd.rs`; `ViewModel::osd`. The switch also sets the timer
  that ends it. Missing: the role in `hyprshell/src/main.rs` and the widget.

## 2. Image preview in the clipboard list

Super+V opens run on the clipboard history. An image is a line of text today:
`png, 1568 x 138, 25 kib`.

- **Shows:** for each image its number, kind, width x height, size as that one
  text, and `hidden`. Images go from an icon to a whole screenshot of
  3440 x 1440; very wide and very tall ones happen. The history has up to 750
  entries, eight are in sight.
- **Lets you:** enter or a click copies it back, shift+delete removes it, as for
  text today. Quickshell also shows a copy and a delete button on the row.
- **States:** not decoded yet; decoded; could not be decoded, or the entry is
  gone; hidden (Quickshell blurs an image copied right before or after an adult
  link while on a public network); several images in sight at once.
- **Limits:** a row is 44px high and the surface has room for eight. A larger
  preview needs a taller row or a place beside the list, and the size of the
  surface changes with it. There is no blur: `hidden` needs another look, such
  as a plain plate.
- **Lives:** in run (`overlay`, top centre, exclusive keyboard).
- **Nearest part:** run's list, or the window previews above it (`specs/run.md`).
- **Ready:** `apps::clip::bytes(runner, id)` gives the image file; `Clip` in
  `Row::Clip` has the data; `apps::clip::hide(...)` sets `hidden` and is not
  called yet; all in `hyprshell-core/src/apps/clip.rs`. Missing: decoding in the
  shell, and the two lists of words for `hidden` in the config.

## 3. Run's list: emoji, long lists, one kind, actions

These four work today with the rows run already had. Design them only if you
want them better.

**The emoji in its tile.** 1924 emoji, each 19px in the 28px tile of an app's
icon.

- **States:** most are in color (Twemoji); 192, among them most smileys, are
  black and white, because the system's DejaVu font is asked first. `heart suit`
  and `heart exclamation` are two of them.
- **Limits:** color everywhere means naming an emoji font for this tile, and that
  font must be installed. A colored emoji cannot fade in with its row.
- **Ready:** the `Row::Emoji` arm of `found_row` in `hyprshell/src/run.rs`.

**A list that goes on.** More than eight matches scroll, with the wheel and with
up and down; nothing shows it.

- **Shows:** how many there are (up to 1924 emoji or 750 entries) and where the
  eight in sight lie.
- **States:** everything fits; more below; more above; both.
- **Limits:** the plate is 640 wide and its rows 616. A bar or a count has to fit
  there.
- **Ready:** `Run::page()`, `top_row`, `rows` in `hyprshell-core/src/run.rs`.
  `MatchesView` in `view.rs` needs two more numbers.

**One kind only, and the empty row.** With `:`, `;`, `>`, `=`, `$` or `?` typed
first, run looks in one place only. When it has nothing it shows a row like
`command` and `web`.

- **Shows:** the place (`app`, `sum`, `command`, `web`, `emoji`, `clipboard`) and
  why: empty, `nothing found`, `cliphist has no history` or `cliphist is not
  installed`. Enter does nothing on it.
- **States:** only the character typed; nothing found; an error; the history on
  its way (an empty plate for some milliseconds). With `>` and `=` a rule stays
  under the last row with nothing below it.
- **Ready:** `apps::only` in `hyprshell-core/src/apps/mod.rs`, `found` and
  `list_height` in `hyprshell/src/run.rs`.

**`/` actions.** `/dark`, `/todo buy milk`, `/superpaste 3` stand in the list with
the word `command`.

- **Shows:** the line as typed or completed, of any length. Seven are built in,
  plus your own scripts; eight in sight. The core has no description for them
  yet.
- **Lets you:** enter or a click does it, or writes it out when something is
  still missing. Up and down select.
- **States:** one or several; one that lacks something; an argument it cannot
  read (`/accentcolor blue` goes back to `/accentcolor `).
- **Limits:** a word such as `action`, an icon or a hint like `N[i]` changes the
  row.
- **Ready:** `hyprshell-core/src/apps/slash.rs`, `found_row` in
  `hyprshell/src/run.rs`.

## 4. Dragging a window to another workspace

In Quickshell's overview you drag a window's picture onto another workspace. In
run's previews a click goes to the window and the middle button closes it; both
work. Dragging does not.

- **Shows:** the window in the hand (its picture, its first letter, its place and
  size in its workspace), the workspace it came from and the one it is over (0 to
  4, or none). A workspace holds 0 to about 10 windows.
- **Lets you:** press, move, release. On another workspace the window moves
  there, you do not, and run stays open. On its own, or on none, nothing happens.
- **States:** nothing held; held over its own workspace; over another one
  (Quickshell colors and outlines it); over none; dropped, and the row changes
  when Hyprland says so; the window closes while it is held.
- **Limits:** it cannot leave run's surface, 1040px wide. iced has no drag and
  drop, so the held picture is drawn under the pointer by the widget. Today the
  left button acts on the press; with dragging, a click has to wait for the
  release.
- **Lives:** in run. **Nearest part:** its previews (`specs/run.md`).
- **Ready:** `Held`, `Do::{Grab, Carry, Drop}` in `hyprshell-core/src/run.rs`,
  `PreviewsView::held` in `view.rs`, `WindowOrder::Move` in
  `hyprshell-core/src/hypr/mod.rs`. Missing: the drawing and the mouse events in
  `hyprshell/src/run.rs`.

## 5. Media popup

Super+D, or a left click on what is playing in the bar. Neither does anything in
hyprshell yet. The middle button (play or pause) and the right one (next) work.

- **Shows:** a list of players, usually 0 to 3, without a limit, in a fixed
  order. For each: its name (`Mozilla Firefox`); the title, or none (often 60 to
  100 characters, no limit, any script); the artist, or none (several joined with
  commas, can be long); the album, or none; playing, paused or stopped; whether it
  is the one the bar and the keys act on; position and length (`1:23`, `1:02:03`),
  where a player may not know the position and a stream has no length; the part
  played, 0 to 1 in steps of a second, or none; a cover, or none (square as a
  rule, wide for a video); and what it can do right now: play or pause, next,
  previous, seek, come to the front.
- **Lets you:** those five things for each player. Quickshell has three buttons
  and a slider, or a plain bar when the player cannot seek. Bringing its window
  to the front has no button there.
- **States:** no player (Quickshell: `No active player`, and a hint that the
  player must support MPRIS); one; several; playing, paused, stopped; no title;
  no cover, a cover still on its way, a cover that failed (these three look the
  same to the widget); a stream (position only, no slider); cannot seek (no
  handle); next or previous not possible now; the track changes, or a player
  leaves, while it is open.
- **Limits:** the cell in the bar moves with the length of the title, so "above
  the cell" needs its measured place. Quickshell colors each card from its cover,
  puts the blurred cover behind it and draws sound waves: there is no blur here,
  colors from a cover need code of ours, and no reader for the waves (`cava`) is
  built. PNG, JPEG, WebP and BMP covers can be read; only a PNG was tried. The
  back button of a mouse arrives as a left click, so it would open the popup too.
- **Lives:** `overlay`, at the bottom edge above the cell; no keyboard, or one on
  demand for Esc. Quickshell's is at the top, left of the middle.
- **Nearest part:** a notification card, with a slider row of the control menu.
- **Ready:** `MediaView`, `PlayerView` and the switch `shown()` in
  `hyprshell-core/src/media/view.rs`; `ViewModel::media`;
  `Message::MediaDo(Some(key), media::Do)`. The step per second and the covers
  start with the switch.

## 6. The password card (polkit)

A program asks for root, and this card asks you for the password. Quickshell is
that agent today. **The most important one on this list:** without it Quickshell
cannot go.

- **Shows:**
  - the sentence of the action, in the session's language, up to 300
    characters: ``Authentication is needed to run `/usr/bin/true' as the super
    user``. With a long path it takes several lines;
  - the action's id, up to 200 characters without a blank, so it cannot wrap at
    a word: `org.freedesktop.policykit.exec`;
  - an icon's name, often empty;
  - the program that asks, at most 15 characters, or none. For `pkexec` it is
    what started it (`zsh`), not what will run;
  - the users that may answer: at least one, here likely one or two, up to 64
    characters each, and which is chosen;
  - what is asked for, usually `Password`, up to 200 characters, and whether the
    typed text may be read or must be hidden;
  - how many characters are typed;
  - an error: empty, `authentication failed`, or a sentence up to 200 characters
    such as `The account is locked due to 3 failed logins. (10 minutes left to
    unlock)`;
  - a remark, mostly empty, up to 200 characters (`place your finger ...`);
  - whether it is working, and how many more requests wait (usually 0).
- **Lets you:** type; send (Quickshell: enter and an ok button; an empty answer is
  sent too); cancel (Esc and a button); choose another user, which starts over
  and empties the field (Quickshell cannot).
- **States:** just arrived, nothing asked yet (milliseconds, or as long as a
  fingerprint reader waits); asking; checking (the field is empty; about 2 s
  after a wrong password); wrong, and asking again, without a limit; a second
  question after the first, such as a one-time code, perhaps readable; several
  programs at once (one card, then the next); the program gave up (the card goes);
  the check itself is broken (the card goes and **nothing says why**: do you want
  a word for it?).
- **Limits:** the error and the remark must have a place that is always there,
  even when empty, or the field loses the keyboard when they come. The texts come
  as polkit and PAM write them, with capitals and in your language: decide about
  lowercase. It cannot lie over the lock screen, and should not. While it is
  there nothing else may take the keyboard. It should show even while the shell
  is hidden, or a request waits unseen.
- **Lives:** `overlay`, exclusive keyboard from the first frame. Which monitor is
  open: run and quit take the focused one.
- **Nearest part:** the quit menu's card (`reference/geometry/quit.txt`), or the
  password plate of your lock screen.
- **Ready:** `PolkitView`, `Prompt`, `Hand` in `hyprshell-core/src/polkit/mod.rs`,
  `ViewModel::auth`, `State::polkit.typed()` for the field,
  `Message::PolkitHand`. The switch is `answers_polkit()` in `view.rs`; it must
  not be turned on without the card. Missing: a role, its place in `places()`,
  the widget. The first real password goes through it that day: it was only tried
  with stand-ins.

## 7. Tray icons

The icons programs put in a tray (Steam, a VPN, a chat). Quickshell has them in the
bar.

- **Shows:** a list in the order the programs came. One today on this machine; 1
  to 8 is usual; the core takes 64. For each: an icon, or none; a small mark laid
  over it (rare); a special icon for "look here", or none; quiet, active or needs
  attention; a name (`steam`, up to 80 characters) and a title (up to 120, often
  empty); whether it has a menu, and whether it has only that.
- **Lets you:** left button: what the program does, or its menu when it does
  nothing; middle: its second action; right: its menu; wheel: sent to the program.
  Quickshell: left, right and a tooltip. It also has an arrow button with the
  icons kept out of the bar (only `Fcitx` in your config), and pin and unpin in
  each menu. That split is not built: say whether you want it.
- **States:** none; a few; more than fit beside the cells; an item without an icon;
  one that needs attention, with and without an icon for it; quiet ones
  (Quickshell could hide them, you have that off); the one whose menu is open.
  An icon may change at any time, also quickly.
- **Limits:** at most about 24px in a bar of 32. Most icons are in the program's
  own colors and cannot be tinted; some are one-color SVGs and can. So: their
  colors, or a tint for those that allow it? A one-color version of the others
  needs a small shader. The bar is on every monitor, and so are the icons.
- **Lives:** in the bar. **Nearest part:** its status cell, right end
  (`specs/bar.md`).
- **Ready:** `Tray`, `Item` (`press`, `shown`, `name`), `Icon`, `Order` in
  `hyprshell-core/src/tray/mod.rs`; `State::tray`; `Message::TrayOrder`. The
  switch is `hosts_tray` in `view.rs`.

## 8. Tray menu

- **Shows:** the rows of the open level. Usually 4 to 12, 20 to 30 in chat and VPN
  programs, up to three levels seen (the core allows 1000 rows and nine levels).
  For each: a label up to 120 characters, as the program wrote it, in any
  language and with capitals (`Start at login`); on or greyed out; a dividing
  line; a check or a radio mark, on, off or half; an icon (few have one); whether
  it opens another level.
- **Lets you:** pick a row (the program acts, the menu closes, for checks too);
  open a level; go back; close. In Quickshell a level takes the place of the list,
  with a `back` row on top; right click or the mouse's back button goes back; a
  click outside closes.
- **States:** closed; open at any level; no rows at all; rows change while it is
  open; the program quits (it closes); mixed rows, with and without icons and
  marks. There is no loading state: it comes when the program has answered, at
  once as a rule, never when it hangs.
- **Limits:** it cannot be in the bar's surface. Levels that fly out sideways
  need a surface wide enough for all of them; a list that is replaced needs only a
  changing height. More rows than fit need a scroll. Closing on a click elsewhere
  needs a surface over the whole screen, or the keyboard for Esc, or the pointer
  leaving. `lowercase everywhere` against labels of other programs is your call.
- **Lives:** `top` or `overlay`, above the icon. One menu at a time.
- **Nearest part:** the little menus of the control menu (`specs/control.md`), and
  the readout for its place above the bar.
- **Ready:** `Menu` (`shown`, `path`), `Row`, `Toggle` in
  `hyprshell-core/src/tray/menu.rs`; `Order::{Click, Under, Back, Close}`;
  `State::tray.menu`.

## 9. Tray tooltip

- **Shows:** a name (up to 120 characters: `Steam`) and a text (up to 500, one
  line, often empty). Quickshell writes `name • text`.
- **Lets you:** nothing; it is there while the pointer rests on an icon.
- **States:** a name only; a name and a long text; no text at all (possible, not
  seen); the text changes while it shows.
- **Limits:** needs a surface of its own above the bar. Does it arrive with a
  motion or at once?
- **Lives:** `top`, above the icon, no input.
- **Nearest part:** the readout of a vital (`specs/vitals.md`).
- **Ready:** `Item::name()`, `Item::tooltip` in `hyprshell-core/src/tray/mod.rs`.

## 10. Translation card

Super+Shift+U: pick a box, and the English of a German text is copied. Today one
of the shell's ordinary cards shows its first two lines.

- **Shows:** the whole translation and the original. From one word to a full
  screen of text, several thousand characters; paragraphs with an empty line
  between them. Also which monitor it was taken on.
- **Lets you:** rest the pointer on it to hold it, click or press the cross to
  close it. The translation is on the clipboard before it shows. Quickshell:
  the same, no keys.
- **States:** the result; no text found; no translation came back (it names the
  original); a program is missing. Between the click and the result nothing is
  shown: do you want something there? A second one while the first shows:
  Quickshell replaces it, our cards stack.
- **Limits:** a game below must keep its input, so it takes the pointer only over
  itself and never the keyboard. Its height follows the text and needs a limit or
  a scroll.
- **Lives:** `overlay`. Quickshell: top centre, at most 1100 wide, 8 to 30 s by
  the length of the text.
- **Nearest part:** a notification card (`specs/notifications.md`).
- **Ready:** `Translation { from, to }` and `reading_time()` in
  `hyprshell-core/src/snip/read.rs`; `read()` in `hyprshell/src/main.rs` makes
  today's card. Missing: a field in `State` and `ViewModel`.

## 11. Wallpaper picker

Ctrl+Super+T. In Quickshell it is broken today. Until it exists that key goes to the next
kind of wallpaper, and `hyprshellctl wallpaper FILE` and `wallpaper random` work.

- **Shows:** the folder's path (20 to 120 characters); the typed filter; 0 to
  several hundred entries, folders first, then pictures, newest first. Each has a
  file name (5 to 80 characters, capitals as on disk), is a folder, a picture
  still being made small, a picture, or a broken one, and may be selected (one)
  or the wallpaper of now. Also how many small pictures are done (`12 of 140`),
  and whether back and forward are possible.
- **Lets you:** filter by typing (every word must be in the name); move with the
  arrows, by one or by a row; point; choose, or enter a folder (enter, click); go
  up (alt+up), back and forward (alt+left, alt+right, or the mouse's side
  buttons); type or paste a path, where a file leads to its folder. Quickshell
  also has `/` for the filter, ctrl+L for the path, Esc, shortcuts to home,
  documents, downloads, pictures, videos and wallpapers, a light and dark switch
  and a random button. All of that is possible.
- **States:** the folder is being read; it cannot be read (`No such file or
  directory (os error 2)`); empty; a filter that finds nothing; small pictures
  arriving one by one; a picture that cannot be read; the wallpaper of now is, or
  is not, in this folder.
- **Limits:** a small picture keeps its own shape and can be cut to any; size and
  columns are free. Its corners cannot be the design's ellipses without a frame
  over them. Very large folders may need rows built only where they are seen.
- **Lives:** `overlay`, focused monitor, exclusive keyboard.
- **Nearest part:** run with its previews (`specs/run.md`), or the color menu,
  which is a page of the control menu.
- **Ready:** `Picker`, `PickerView`, `Cell`, `What`, `Go`, `Then`, `list`,
  `thumbnails` in `hyprshell-core/src/picker.rs`; `State::choose_picture` in
  `hyprshell-core/src/wall.rs`. Missing: the field in the state, the command, the
  messages.

## 12. Keybind cheatsheet

Super+/. `hyprshellctl keys` prints it in a terminal today.

- **Shows:** groups in a fixed order, each with a title and its binds. With your
  config 8 groups and 217 binds: shell 50, windows 31, workspaces 91, sound and
  light 18, programs 22, session 2, other 1, `in virtual-machine` 1. For each
  bind: 1 to 5 keys of 1 to 15 letters (`super ctrl alt shift delete`,
  `forward button`, `mute microphone`, `keypad 1`); on press, on release or
  held; what it says, usually 5 to 40 letters, at worst a script of several
  hundred on one line; the command; whether the text is a description of yours
  (21 of 217) or only the command; whether it repeats, and works while locked.
- **Lets you:** filter by typing. A bind is not run or changed from here.
  Quickshell opens and closes it with Super+/ and closes it with Esc; its second
  tab, a periodic table, is not carried over.
- **States:** full; filtered, down to one row; no match; no binds at all;
  Hyprland does not answer (one line of text); the commands cannot be read (rows
  say `exec cmd`, `focus`). It takes 3 ms to read, so there is no loading state.
  Rows can change while it is open.
- **Limits:** 217 rows do not fit in one column of 1080px: columns, a scroll or
  the filter. Two binds on one key are two rows. Workspaces 1 to 10 are about 60
  rows: do they fold into one each? And are rows without a description shown,
  dimmed or left out?
- **Lives:** `overlay`, focused monitor; exclusive keyboard if it has a field, on
  demand otherwise, for Esc.
- **Nearest part:** the system panel's list of processes with its filter
  (`specs/system.md`).
- **Ready:** `keys::read()`, `Sheet`, `Group`, `Bind`, `Sheet::filter()`,
  `Bind::chord()` in `hyprshell-core/src/keys.rs`. Missing: the field in the
  state, a command that opens it.

## 13. On-screen keyboard

Super+K. `hyprshellctl keyboard` says today that it waits for its design.

- **Shows:** 6 rows of 15, 14, 14, 13, 12 or 13, and 11 keys. For each key: what
  it types with the modifiers that are on, one character, or nothing at this
  level; or its name (`backspace`, `prtsc`, `shift`, `space`); for modifiers and
  caps: off, on for the next key, or kept; whether it is down. The labels come from
  your own layout, among them `é È œ ß ẞ « » “ ≤ ≥ ≠ ≈ × ÷ € ¤ ˘ ˛ ¿ …`. Also
  whether it is pinned, and the monitor.
- **Lets you:** press and hold (a held key repeats); pin it, so that windows keep
  clear of it, or let it lie over them; close it. A modifier touched once holds
  for one key, touched twice within 300 ms it stays, a third touch ends it.
  Quickshell has a pin and a hide button on the left, and leaves Super out as
  dangerous; here Super is there and can be left out.
- **States:** closed; open; pinned; a modifier waiting, kept or off; caps on; a
  key under the finger; a key that types nothing at this level.
- **Limits:** the widths are yours. Quickshell: a letter 1, tab 1.6, caps 1.9,
  shift 2.5, ctrl 1.3, the top row 0.7 high, and space, enter, backspace and the
  right shift fill the rest. Whether Gemunu Libre has every sign above was not
  checked. Touch was never tried.
- **Lives:** `overlay`, bottom edge, focused monitor. It never takes the keyboard:
  the window keeps it. Input on the keys only.
- **Nearest part:** the control menu's buttons (`specs/control.md`).
- **Ready:** `OskView`, `KeyView`, `Hand`, the switch `shown()` in
  `hyprshell-core/src/osk/mod.rs`; `ViewModel::osk`; `Message::Osk`. The widths
  are not in the data. Missing: the role and the widget.

## 14. Notifications grouped by app

- **Shows:** one group per app, the one that spoke last on top. The app's name (up
  to 40 characters, cut to 160px); how many notes (1 to 100, and 100 in all
  groups together); whether one of them is urgent; open or folded. Each note as
  today: app, `now` or `14:05`, title up to 120 characters, text up to 500, one
  action or none.
- **Lets you:** fold and unfold a group, dismiss a whole one, and everything a
  note can do today. Quickshell: right click unfolds, middle click dismisses the
  group, dragging a folded group dismisses it. No keys.
- **States:** no notes; a group of one; a folded group (how many of its notes stay
  in sight?); a long unfolded one; one with an urgent note; an app without a name.
  After a restart every group is folded and old notes have no action. Notes of
  earlier days show only the hour: must the day appear?
- **Limits:** a group cannot fade as a whole.
- **Lives:** in the control menu's list, perhaps the cards too.
- **Nearest part:** that list (`specs/control.md`, `specs/notifications.md`).
- **Ready:** `GroupView`, `note_groups(&State)` in `hyprshell-core/src/view.rs`;
  `Notes::{groups, fold, dismiss_app}` in `hyprshell-core/src/notify/model.rs`.
  Missing: `note_groups` in `ControlView`, the touches, the drawing.

## 15. Copy on a notification

- **Shows:** a mark for "copy", and for a moment that it was copied (Quickshell
  swaps the icon for 1.5 s). The text is up to 500 characters.
- **Lets you:** put the note's text on the clipboard, or its title when it has no
  text. Quickshell: a button beside the actions, no key.
- **States:** at rest, under the pointer, just copied. A note may also have one
  action, and always has its cross.
- **Limits:** a card has 298px for its lines, and its line for an action (32px)
  is there only when it has one. Copying from a card, which never has the
  keyboard, was not tried.
- **Lives:** in the card and in the control menu's list.
- **Nearest part:** the note's action word and its cross.
- **Ready:** `Note::copy()` in `hyprshell-core/src/notify/mod.rs`, carried out by
  `App::obey`. Missing: the moment "just copied", and a `Click` for it in
  `hyprshell/src/toasts.rs`.

## 16. Pulling a notification aside

- **Shows:** how far the note is from its place, in pixels, to either side; in
  practice up to 440.
- **Lets you:** press, pull, let go. Beyond 70px it is dismissed; before that it
  goes back in 110 ms and can be caught on the way. A card does not age while it
  is held. Quickshell also moves the two neighbours, by 0.3 and 0.1 of the way.
- **States:** at rest; held; past the point of no return (should it look
  different?); going back; leaving. To decide: where a note pulled to the left
  goes, as cards leave to the right; whether the neighbours follow; what happens
  to its empty place in the list.
- **Limits:** a card's frame and swirl are drawn over its text: does the whole
  card move, or only the plate? The cards' surface is 404px wide at the right
  edge, and nothing can be drawn left of it unless it grows.
- **Lives:** in the card and in the control menu's list.
- **Nearest part:** the card's own way in and out (`motion.json`).
- **Ready:** `Notes::{grab, pull, let_go}`, `DRAG_OUT` in
  `hyprshell-core/src/notify/model.rs`; `ToastView::pulled`, `NoteView::pulled`.
  Missing: the mouse events, and telling a pull from a click.

## 17. Three buttons: power, game mode, anti-flash

Quickshell has them in its right sidebar. `hyprshellctl profile next`, `gamemode`
and `flashbang` do them today.

- **Shows:** for each, on (filled with the accent) or off. Power has a second line:
  `power saver`, `balanced` or `performance`, and is on when it is not balanced.
  The names are working names, and **no icons exist** for the three.
- **Lets you:** a click on power goes to the next profile, one on the others
  switches them.
- **States:** power: not known yet (empty line); no daemon, which is this machine
  today (a click does nothing); known. The others: on or off, at once, and back
  if Hyprland refuses.
- **Limits:** the buttons stand in four rows of 2, 2, 3 and 4 in 320px, with no
  free place. A fifth row (46px and a gap of 8) takes its room from the
  notifications, or the rows are arranged anew. A name is never cut, a second
  line is.
- **Lives:** in the control menu. **Nearest part:** its buttons
  (`specs/control.md`).
- **Ready:** `Tile::{PowerProfile, GameMode, Flashbang}` in
  `hyprshell-core/src/controls.rs`: listed in `Tile::ROWS` they show and work.
  Icons go into `hyprshell/src/control.rs`.

## 18. Pomodoro page

`hyprshellctl pomodoro start`, `stop`, `reset` work, and cards say what happens.

- **Shows:** the time left (`25:00`, at most `180:00`); focus, break or long break;
  the part that is left, 1 to 0, for a ring or a bar; the round (`2 of 4`, at most
  12); running or not; whether nothing of this part has run yet.
- **Lets you:** start or go on, pause, go back to the first focus. Quickshell:
  space or s, and r. The lengths, the rounds and the sound are in the config.
- **States:** fresh, running, paused, each in one of three parts. At the end of a
  part the next one starts by itself.
- **Limits:** the agenda is 320px wide and its height is fixed. Three tabs at 20px
  fill about 290px, so six do not fit on one line: **18, 19 and 20 need one answer
  for the tabs.**
- **Lives:** in the agenda of the control menu. **Nearest part:** the timer page.
- **Ready:** `PomodoroView` in `hyprshell-core/src/pomodoro.rs`,
  `agenda::Hand::Pomodoro(Go)`; add `Tab::Pomodoro` to `Tab::ALL` in
  `hyprshell-core/src/agenda.rs` and fill the empty arm in
  `hyprshell/src/agenda.rs`.

## 19. Stopwatch page

`hyprshellctl stopwatch start`, `lap`, `stop`, `reset` work.

- **Shows:** the time as `03:12` and the hundredths `45` apart; minutes go on past
  60; running or not; the laps, newest first, each with its number, the whole time
  (`03:12.45`) and its own (`+01:02.30`). None as a rule, usually under 10, no
  limit.
- **Lets you:** start or go on, pause, take a lap (only while it runs), reset.
  Quickshell: space or s, l, r.
- **States:** zero, running, paused; without laps, with a few, with more than fit.
- **Limits:** running hundredths redraw the whole panel 120 times a second while
  the page is in sight: are they needed? The laps have to scroll inside the fixed
  plate. The tabs: see 18.
- **Lives:** in the agenda. **Nearest part:** the timer page.
- **Ready:** `StopwatchView` in `hyprshell-core/src/stopwatch.rs`,
  `Hand::Stopwatch(Go)`, `Hand::Lap`; `Tab::Stopwatch` as above.

## 20. Notes page

A text of your own, saved by itself in `notes.txt` beside the config. In Quickshell
it is a card of the Super+G overlay. Nothing shows it today.

- **Shows:** the whole text, from nothing to some hundred lines, and its bullets:
  every line that starts with `- `, to copy one by one.
- **Lets you:** write; copy one bullet.
- **States:** empty (Quickshell shows a hint); with text; with bullets; one just
  copied (a check for 0.7 s).
- **Limits:** it takes the panel's whole keyboard while you write. What another
  editor writes into the file while the panel is open is lost at the next letter
  typed here.
- **Lives:** in the agenda, or as a card of the game menu, which could be pinned
  over a game. Your choice; the tabs: see 18.
- **Nearest part:** the to do page, or a card of the game menu (`specs/game.md`).
- **Ready:** `Page::Notes { text, bullets }`, `Hand::Write`, `Hand::Copy` in
  `hyprshell-core/src/agenda.rs`; the file in `hyprshell-core/src/jotter.rs`.

## 21. Portal and details in the little menus

- **Shows:** that the wifi in use is an open one and may want you to visit its page
  first; and that internet, bluetooth and audio have a program with all the rest.
- **Lets you:** open that page in the browser; open that program (KDE's network or
  bluetooth settings, `pavucontrol-qt`). Both close the panel. No keys.
- **States:** portal only on an open network. Details always, but not in night
  light.
- **Limits:** none. It needs a word in a row, or in the bottom row beside `scan`
  and `done`.
- **Lives:** in the control menu's little menus. **Nearest part:** that bottom row
  (`reference/geometry/control-little-menu.txt`).
- **Ready:** `little::Hand::{Portal, Details}`, `LittleView::portal` in
  `hyprshell-core/src/little.rs`; `Tile::details()` in `controls.rs`.

## 22. Header line of the control menu

- **Shows:** in Quickshell, how long the machine is up. The system panel has it
  (`13 h 46 min`).
- **Lets you:** in Quickshell, reload Hyprland and the shell, open the settings,
  open the session menu. `hyprshellctl reload` and `quit` do two of these; the
  settings are the config file.
- **States:** one line, always there.
- **Limits:** the top of the panel is its title and the cross.
- **Lives:** in the control menu. **Nearest part:** its title.
- **Ready:** not built. `Command::Reload`, `Command::Quit`,
  `hypr::request("reload")` and `system::Machine::uptime` are there to call.

## 23. Editing the buttons, folding the agenda

- **Shows and lets you:** in Quickshell, add, remove, resize and move the buttons,
  and fold the agenda away.
- **States:** editing or not; folded or not.
- **Limits:** editing needs a mode of its own in the panel, with dragging. A list
  in the config, as `[game] tools` is, does the same without a design. Do you
  want more than that?
- **Lives:** in the control menu. **Nearest part:** the game menu's cards, which
  can be dragged.
- **Ready:** not built; the rows are fixed in `Tile::ROWS`.

## 24. Who answers: backend and model

You type `/backend claude` and `/model NAME` today.

- **Shows:** Ollama or Claude; the chosen model, or the default (`qwen3:4b`, at the
  longest about 40 letters, `hf.co/name/model-GGUF:Q4_K_M`); Ollama's models, 0 to
  about 20. Claude gives no list: its program names fable, opus and sonnet, and
  takes full names.
- **Lets you:** choose who, choose a model, go back to the default.
- **States:** the list is not read yet; Ollama does not run (`no assistant answers
  at ...`); no model installed; Claude not installed; the choice is being written;
  it could not be written.
- **Limits:** whatever opens must stay inside the panel, 440px wide, and must not
  take the field's place, or the field loses the keyboard.
- **Lives:** in ask (`overlay`, left edge, exclusive keyboard). **Nearest part:**
  the color menu's `harmony` and `preset` rows, or a little menu.
- **Ready:** `AskView::{backend, model, models}` in `hyprshell-core/src/view.rs`;
  `State::ask(Some("/backend claude"))`. It also leaves a line in the thread; a
  silent choice needs a small change.

## 25. Approve and deny

A local Ollama can propose a change of the shell's config or a command. You type
`/approve` or `/deny` today.

- **Shows:** its number; which question it belongs to; either a key and its new
  value (`bar.workspaces` to `5`) or a shell command, one line to several, without
  a limit. Usually one, sometimes two or three.
- **Lets you:** approve or deny each one.
- **States:** one waits; several wait; being done; done, with what it printed (up
  to 16 kB); denied; failed. After a restart or `/clear` none waits.
- **Limits:** the whole command must be readable before you approve it: it may
  wrap, never be cut.
- **Lives:** in ask's thread. **Nearest part:** an answer there, with the words of
  a notification's action.
- **Ready:** `AskView::proposals` (`Proposal`, `What::Set`, `What::Run` in
  `hyprshell-core/src/ask/tools.rs`); `State::ask(Some("/approve 2"))`.

## 26. Command suggestions

- **Shows:** the commands that fit what is typed after `/`, 0 to 10, each with a
  short description (the longest: `list the kept conversations, or go back to
  one`).
- **Lets you:** tab writes one out, today already. Quickshell also moves through
  them with up and down, and offers the names after `/model` and `/load`.
- **States:** none fits; one; all ten.
- **Limits:** up and down scroll the thread today. Above the field, inside the
  panel, without taking the field's place.
- **Lives:** in ask. **Nearest part:** run's list, or ask's three questions.
- **Ready:** `AskView::{commands, models, chats}`; `Ask::complete()` in
  `hyprshell-core/src/ask/mod.rs`.

## 27. Kept conversations

`/save NAME`, `/load`, `/load NAME` today.

- **Shows:** names in alphabetical order, 0 to perhaps 50, at most 100 bytes each.
  No date and no preview.
- **Lets you:** open one (it takes the place of the thread without asking); keep
  this one under a name (it replaces one of that name). Deleting is not built,
  nor in Quickshell.
- **States:** none kept; not read yet; one that cannot be read (`nothing is kept
  as X`).
- **Limits:** as in 24. The list is read when it is asked for.
- **Lives:** in ask. **Nearest part:** the to do list, or a little menu.
- **Ready:** `AskView::chats`; the typed commands through `State::ask`.

## 28. Markdown in answers

The assistant is told to write plain text today.

- **Shows:** headings, bold, slanted, code, links, lists in lists, tables, quotes
  and blocks of code, in answers of a few words to several kB. Quickshell also has
  folded "thinking" parts, formulas, and copy and save on code.
- **Lets you:** nothing yet; links and code buttons would need orders of their own.
- **States:** still arriving (half a block of code already looks like one);
  complete; broken off.
- **Limits:** iced's own markdown is fast enough. It has one text size and takes
  fonts and colors from us; blocks, tables and quotes in slate's look need a
  viewer of ours. Colored code needs one more part of iced. No formulas. None of
  our fonts has a slanted face. Text cannot be selected.
- **Lives:** in ask's thread. **Nearest part:** an answer there (`specs/ask.md`).
- **Ready:** not built; `Exchange::answer` is the plain text.

## 29. Buttons on a message

- **Shows:** each question and answer, and how it ended.
- **Lets you:** in Quickshell: copy, ask again, edit, show the source, delete.
- **States:** arriving; complete; failed; answered by the shell itself.
- **Limits:** no popup that leaves the panel.
- **Lives:** in ask's thread. **Nearest part:** a notification's action word.
- **Ready:** the orders are not built. `Exchange` in
  `hyprshell-core/src/ask/mod.rs`; `controls::Order::Copy` can copy.

## 30. Ask in a window, and wider

Super+Alt+A or ctrl+D takes Quickshell's panel out into a window, ctrl+O makes it
wide, ctrl+P pins it.

- **Shows and lets you:** what ask does today, nothing new.
- **States:** in its panel, in a window, wide.
- **Limits:** Hyprland places a window, so the frame along the screen's edge makes
  no sense there. Pinned it is already: only Esc, the cross and the command close
  it.
- **Lives:** an ordinary window, or the same panel wider.
- **Nearest part:** ask (`specs/ask.md`).
- **Ready:** not built; `AskView` has the data.

## 31. Sign on the bar that an answer came

- **Shows:** yes or no: an answer came while ask was closed. A failed one counts.
- **Lets you:** nothing; opening ask clears it. Quickshell: a dot on the button of
  the left panel.
- **States:** on, off.
- **Limits:** the bar has no button for ask: a click on the window's name or the
  left swirl opens it. It cannot blink or slide.
- **Lives:** in the bar. **Nearest part:** the bell with its count.
- **Ready:** `ViewModel::answered`; it has to be handed into `BarView`.

## 32. Popup of the bar's clock

- **Shows:** the date (`wednesday 30 september 2026` is the longest), how long the
  machine is up (`up 49 h 0 min`, empty in the first minute), up to five open
  tasks as long as you typed them, and how many more there are.
- **Lets you:** nothing; it shows while the pointer is there. A click on the clock
  opens the control menu today.
- **States:** no tasks (Quickshell: `No pending tasks`); one to five; more.
- **Limits:** a surface of its own above the bar.
- **Lives:** `top`, no keyboard, no input.
- **Nearest part:** the readout of a vital (276px wide, `specs/vitals.md`). **1, 9,
  32 and 33 could be one family with it.**
- **Ready:** `ClockCard::of(date, seconds, tasks)` in
  `hyprshell-core/src/clock.rs`; not in the view-model yet.

## 33. Weather popup

- **Shows:** the place's name as the server writes it; degrees; feels like; uv
  index; humidity in %; wind with a direction of up to 3 letters and km/h; rain in
  mm; how far one sees in km; pressure in hPa; sunrise and sunset (`08:14`, or
  words such as `no sunrise`); a code for the kind of weather; when it was asked.
  Metric only.
- **Lets you:** nothing; the pointer on the bar's weather cell opens it. The right
  button on the cell asks again, today already.
- **States:** not there without a place in the config, before the first answer,
  and after one that failed. Asked again every 30 minutes.
- **Limits:** a surface of its own. No icons for the kinds of weather exist: the
  bar has one cloud.
- **Lives:** `top`, above the cell. **Nearest part:** the readout.
- **Ready:** `More`, `ask_more()`, the switch `more_shown()` in
  `hyprshell-core/src/weather.rs`; `ViewModel::weather`. Missing: the pointer on
  the cell, the surface.

## 34. Muted speaker and microphone on the bar

- **Shows:** two yes or no: the speaker is muted, the microphone is muted.
- **Lets you:** nothing. In Quickshell the icons are there only when muted.
- **States:** neither, one, both.
- **Limits:** to know it always, one more process (`pactl subscribe`) runs as long
  as a bar is there. The same question as in 1.
- **Lives:** in the bar. **Nearest part:** its status cell.
- **Ready:** the values only, in `hyprshell-core/src/controls.rs`.

## 35. Keyboard layout on the bar

- **Shows:** a short code of at most 4 letters (`us`), the full name
  (`English (US)`, at most 55 characters), which one is in use, how many there are.
- **Lets you:** nothing.
- **States:** not there with one layout, **which is what you have**; otherwise one
  of several.
- **Limits:** none beyond the bar's.
- **Lives:** in the bar. **Nearest part:** the updates cell.
- **Ready:** `Layout` and the switch `shown()` in `hyprshell-core/src/layout.rs`;
  `ViewModel::layout`.

## 36. Warning line in the quit menu

One of the shell's cards says it today while the menu is open.

- **Shows:** 0 to 2 lines: `your package manager is running`, `a download may be in
  progress`.
- **Lets you:** nothing.
- **States:** none, one, both. They come a moment after the menu opens: does the
  menu grow, or is their place kept?
- **Limits:** the card is 612 x 306 with five rows of 44px and no free line. Red is
  for critical load only.
- **Lives:** in the quit menu. **Nearest part:** the small line of its selected
  row (`unsaved work is lost`).
- **Ready:** `QuitView::warnings` is filled already; `Warning::text()` in
  `hyprshell-core/src/session.rs`. When it is drawn, the card goes
  (`State::quit_warned`).

## 37. Hibernate and firmware in the quit menu

`hyprshellctl session hibernate` and `session firmware` do them today.

- **Shows:** two more rows: `hibernate`, with `windows stay where they are`, and
  `restart to firmware`, with `every window closes`.
- **Lets you:** what the other rows do.
- **States:** selected or not. Hibernating is impossible on this machine today,
  because it has no swap: is such a row left out or dimmed? The core does not ask
  yet.
- **Limits:** in Slate Grid at 30px `restart to firmware` takes about 440px and
  runs into the small text on the right. Two more rows make the card 394px high.
- **Lives:** in the quit menu. **Nearest part:** its rows (`specs/menu-list.md`).
- **Ready:** add `Action::{Hibernate, Firmware}` to `Action::ALL` in
  `hyprshell-core/src/session.rs`. The size of the card in
  `hyprshell/src/quit.rs` is fixed for five.

## 38. Sound switch in the recorder card

`hyprshellctl record sound` records with sound, and `[snip] sound = true` does it
for every video.

- **Shows:** one yes or no: has the next video sound?
- **Lets you:** switch it. Quickshell's recorder card always records with sound.
- **States:** off, on. While a video runs it changes nothing. Without a sound
  server the recording fails, and a card says so.
- **Limits:** the card has a fixed height; one more row changes it.
- **Lives:** in the game menu. **Nearest part:** the system card's `tree` and
  `reverse` switches.
- **Ready:** `Kind::Sound` with `Ask::Capture` in `hyprshell-core/src/game/mod.rs`.
  Missing: the yes or no in `RecorderView`, and in `game.toml` if it is to be
  remembered.

## 39. Song button in run

`hyprshellctl song` listens and says in a card what is playing.

- **Shows:** whether it is listening. The answer comes as a card.
- **Lets you:** start, or stop. Quickshell: a button in the search bar, no key.
- **States:** at rest; listening, up to 16 s.
- **Limits:** it has to fit in the bar beside the field and the two swirls, or the
  design says what gives way. A motion while it listens is possible.
- **Lives:** in run's bar. **Nearest part:** nothing there is a button today.
  Quickshell also has one for the image search beside it, which here is
  `hyprshellctl snip search`.
- **Ready:** `RunView::song` in `hyprshell-core/src/view.rs`;
  `Message::Ctl(Command::Song)`.

## 40. Clock and date over a picture

A question first: with a picture as wallpaper there is nothing else on the desktop
today. Keep it so, put the date in the swirl column over it, or draw a clock of its
own?

- **Shows:** the time (`11:39`), the day (`wednesday` is the longest) and the date
  (`30 september`).
- **Lets you:** nothing. Quickshell's clock could be dragged; that is not built.
- **States:** over a light, a dark, a busy picture; day and night; on both
  monitors.
- **Limits:** the slate wallpaper's ghost clock would vanish on many pictures. A
  swirl over the picture costs frames all the time; a clock costs one a minute.
- **Lives:** in the wallpaper (`background`, under the windows).
- **Nearest part:** the slate wallpaper (`specs/desktop.md`).
- **Ready:** `WallView` in `hyprshell-core/src/view.rs` leaves the three texts
  empty for a picture; `hyprshell/src/wall.rs` draws the picture only.

## 41. Colors from the picture

Quickshell takes its colors from each new wallpaper (`matugen`, which you have on
monochrome).

- **Shows:** an accent, four inks, perhaps a text color, and the picture they come
  from.
- **Lets you:** take them; or take them with every new picture.
- **States:** no picture is the wallpaper; being worked out (well under a second);
  a grey picture; taken; changed by hand afterwards.
- **Limits:** three decisions: a button, a preset named after the picture, or a
  switch? By which rule? And what a grey picture gives.
- **Lives:** in the color menu. **Nearest part:** its `preset` row
  (`specs/color.md`).
- **Ready:** the working out is not built. `pictures::decode` gives the pixels,
  `State::recolor` sets the colors, `Order::Save` keeps them.

---

## Not built, and mostly a question of looks

Quickshell has these too. No core waits for them; say if you want one.

- the icon of an app on its workspace in the bar;
- pictures and links in notifications;
- the game menu: a floating picture, cards that change size, cards that let the
  pointer through;
- the weather on the desktop, and a clock there that can be dragged;
- the periodic table of the cheatsheet.

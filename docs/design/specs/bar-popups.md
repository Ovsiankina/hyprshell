# bar-popups

The three readouts of the bar that you can use: music, weather and the programs of the tray. They hang from their cell like the vitals' readout, and there is only ever one open.

`HyprSlate.mediaReadout(player, root)` and `HyprSlate.weatherReadout(weather)` return the content. `HyprSlate.tray(cell, { items, pops, bar, onActivate })` fills a cell and returns `{ open(name) }`, without a name for the whole list. `HyprSlate.bar` builds all three, see Bar.

- **Opening:** the pointer over a cell opens its readout, a click pins it. Moving to another cell swaps it. A readout with controls waits 180 ms, so that you can cross the gap to it. Esc or a click elsewhere closes a pinned one.
- **Music:** cover, title, who, `<` `pause` `>`, and the position as a slider. The cell itself takes the middle button for pause and the right one for next. Without a cover it shows a piece of paint, always the same one for the same title.
- **Music that is paused** keeps its cell, in `ink-2`. With no player at all the cell is gone and the swirl takes its place.
- **Weather:** now, then the next 24 hours as dots: two columns an hour, 7px apart, the line is the degrees, the dots standing under it are the chance of rain. The dots are small, so that they read as a line and not as beads. Below: six facts and four days. The top right says where and when it was measured, so that an old reading shows its age.
- **Tray:** icons in one ink, 24px apart. A left click opens the program, a right click opens its own menu, the pointer shows its name and what it says. A program that wants something gets a `swirl-3` cell, even when it is normally hidden.
- **The arrow** at the end lists every program with its state. The pin decides who has a place in the bar. The rest stay in the list. A strip of paint, 8px thin, closes the list at the top. Two cuts stand near its end, and the corner of the end is clipped.

## In the shell

- **Music** is MPRIS on the session bus. Follow the player that last changed to `Playing`. `Position` sends no signal: read it when the readout opens and count on from there, correct it on `Seeked`. The bar and the lockscreen share this one player.
- **Tray:** the shell owns `org.kde.StatusNotifierWatcher` and is its host. `Activate` for the left button, `SecondaryActivate` for the middle one, `Scroll` for the wheel. `NeedsAttention` is the yellow cell. The menu comes from `com.canonical.dbusmenu`; draw it with the rows of this readout, never as a foreign menu.
- **One ink:** a symbolic icon only needs its alpha, filled with `ink`. For a colored one take its lightness as alpha. When that leaves a blob, fall back to the program's first letter in Slate Grid.
- **Weather** needs one request an hour and only while the bar is mapped. The place comes from the config and never from the network address. Keep the last answer on disk, and show it with its time when a request fails.
- **Surface:** one popup of the bar's surface, moved from cell to cell. The bar never gets taller.
- **Look up:** positions in `reference/geometry/bar-music.txt`, `reference/geometry/bar-weather.txt`, `reference/geometry/bar-tray.txt` and `reference/geometry/bar-timer.txt`, pictures in `reference/screens/bar-music-day.png`, `reference/screens/bar-weather-day.png`, `reference/screens/bar-tray-day.png` and `reference/screens/bar-timer-day.png` and the same with `-night`, behavior in `reference/src/10-bar-parts.js`.

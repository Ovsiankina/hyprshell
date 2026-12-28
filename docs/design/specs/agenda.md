# agenda

The bottom plate of the control menu: days, to do and timer, one at a time. While the timer runs, the bar has it too.

`HyprSlate.agenda({ open, onFold })` returns an element with `show(tab)` and `isFolded()`. `HyprSlate.timer` is the store behind it, and `HyprSlate.timerView({ pace })` draws it, so that the control menu and the bar show the same thing.

- **Tabs** are lettering. A second press on the open one folds the plate, and the notifications get the room. On a screen lower than 1200px it starts folded.
- **Days:** the week starts on Monday, today is filled, the month's name leads back to today.
- **To do:** type and press enter. The two dots join when it is done.
- **Pomodoro:** a clock with a ring around it. The ring is how much of the round is done: joined into one line behind the round dot, single small dots ahead of it. Beside it stand the four rounds, `start`, `skip` and `reset`. The rhythm is `25 / 5`, `50 / 10` or `15 / 3`, the last rest is a long one. Paused, the ring is `ink-2`. Over, it is closed and `swirl-3`.
- **A round that is over waits for you.** An urgent notification says what is next and starts it. Nothing starts by itself, so a break you did not notice is not counted.
- **Stopwatch:** minutes, seconds and tenths, with laps. Its ring is the running minute. It runs beside the pomodoro.
- **While one runs, the bar has a cell for it,** and only then. A click opens the same clock over the bar, with its buttons. The middle button pauses. Paused the cell is in `ink-2`, over it is on `swirl-3`.
- The numbers of the timer change once a second with no animation.

## In the shell

- **Store the end, not the count.** The timer keeps the moment it ends, the stopwatch the moment it began and what it had before. Then a suspend, a restart of the shell or a slow frame cannot make it wrong. Wake up on the second, and only while a number is visible.
- **After sleep** a round whose end has passed is over, with the time it ended.
- **Look up:** positions in `reference/geometry/control-timer.txt` and `reference/geometry/bar-timer.txt`, pictures in `reference/screens/control-timer-day.png`, `reference/screens/control-stopwatch-day.png` and `reference/screens/bar-timer-day.png` and the same with `-night`, behavior in `reference/src/5-panels-run-bar.js` and `10-bar-parts.js`.

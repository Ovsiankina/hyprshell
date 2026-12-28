# battery

Two warnings and a way out: low says what is left and offers the saver, nearly empty counts down and hibernates before the machine dies.

`HyprSlate.battery(toasts, vitals, { low, empty, end, wait, last, levels, onSaver, onHibernate, onTick })` returns `{ low(), empty(final), plug(on), watch() }`. `watch()` reads the vitals and says each warning once.

- **Low, at 20%:** an urgent notification. The percent on `swirl-3`, how long it lasts, and what the saver would add. One button turns it on. It stays until you deal with it.
- **Nearly empty, at 5%:** the percent on `red`, the trace of the last minutes in red, and `hibernates in 60 s`, counting. `now` or `not yet`. The cross means not yet.
- **`not yet` is heard once.** At 2% it counts down again, from 20 s, and this one has no `not yet` and no cross.
- **The charger** stops the countdown and takes the warnings away. The bar bulges once with `charging` and the percent, see Levels.
- Both come through quiet and game mode, and neither waits behind other notifications. On the lockscreen the countdown stands in the caption above the password.
- **The number is the battery's own.** The time is what this machine used in the last ten minutes, not a constant.

## In the shell

- **UPower** on the system bus sends `Percentage`, `TimeToEmpty` and `State` when they change. No polling.
- Say each warning once, and forget it only after the charge rose 2 points above its limit. Otherwise a wobbling reading warns twice.
- **Hibernate** is `Hibernate` of logind. Ask `CanHibernate` at start. When the machine has no swap for it, the last warning says `sleeps in 60 s` and does that.
- **Lock first**, then hibernate, see Lock.
- The countdown is a deadline, not a counter: it survives a suspend in between.
- **What the saver adds** comes from the power this machine drew in each profile before. Without such a number leave the sentence out.
- **Look up:** positions in `reference/geometry/battery.txt`, timings under `notification` in `motion.json`, pictures in `reference/screens/battery-day.png` and the same with `-night`, behavior in `reference/src/10-bar-parts.js`.

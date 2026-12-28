# notifications

What pops up at the top right when something arrives. Each one hangs on a sliver of swirl at the screen edge.

`HyprSlate.toasts(el, { root, max, life, onOpen, onAction, onDismiss })` returns `{ push(note), clear() }`. A note is `{ app, time, title, body, urgent, action, actions, onAction, critical }`. `push` returns `{ drop(), body(text) }`.

- **Reading order:** the app in lettering, the time in dots, title, up to two lines of text, one action. A click on the title opens it, the cross dismisses it.
- **Time:** 6 s. The row of dots under the text is what is left of it, and it stops while the pointer or the focus is on the card.
- **Urgent** has its title on `swirl-3`, no dots, and stays until you deal with it.
- **The same program again:** the text goes into the card that is already there, in place, with the count on `swirl-2`, and its time starts over. A chat never fills the screen.
- At most three at once. The next ones wait their turn, urgent ones do not. When one leaves, those below move up in 110 ms.
- **More than one answer:** `actions` puts the words next to each other, for instance `now` and `not yet`.
- **Critical** has its title on `red`. It is only for the last battery warning, see Battery.
- **Motion:** the text slides out from behind the frame in 0.13 s and can be clicked at once, the swirl follows slowly. It leaves the same way: text under the frame, then the frame.
- Nothing pops up while the control menu is open or while `quiet` is on, except urgent ones in quiet. Everything lands in the control menu's list either way.

## In the shell

- **Surface:** `overlay`, anchored top and right, exclusive zone 0, input region only the cards, no keyboard. Unmap it when it is empty.
- **Source:** own the name `org.freedesktop.Notifications`. Only one program can, so the current daemon must be stopped. Support actions, urgency, replace by id, expiry, and `CloseNotification`. `ActionInvoked` and `NotificationClosed` go back to the sender.
- **The same program again:** match on the app's name, unless the sender replaces by id. The card keeps its place, only the text and the count change, and the row of dots starts over. A card in the list of control keeps every single one.
- **The time** is one tween from full to empty, paused under the pointer. Draw it by clipping the row of dots to whole dots.
- **Moving up:** the others keep their positions in layout at once and are drawn with an offset that goes to 0 in 110 ms.
- The battery's warnings and the end of a round come from inside the shell and use the same cards, see `specs/battery.md` and `specs/agenda.md`.
- Titles and bodies come from other programs: strip markup, cap the length, never load a remote image.
- **Look up:** positions in `reference/geometry/notifications.txt`, timings under `notification` in `motion.json`, pictures in `reference/screens/notifications-day.png` and the same with `-night`, behavior in `reference/src/5-panels-run-bar.js`.

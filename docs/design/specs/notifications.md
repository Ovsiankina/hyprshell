# notifications

What pops up at the top right when something arrives. Each one hangs on a sliver of swirl at the screen edge.

`HyprSlate.toasts(el, { root, max, life, onOpen, onAction, onDismiss })` returns `{ push(note), clear() }`. A note is `{ app, time, title, body, urgent, action }`.

- **Reading order:** the app in lettering, the time in dots, title, up to two lines of text, one action. A click on the title opens it, the cross dismisses it.
- **Time:** 6 s. The row of dots under the text is what is left of it, and it stops while the pointer or the focus is on the card.
- **Urgent** has its title on `swirl-3`, no dots, and stays until you deal with it.
- At most three at once. The next ones wait their turn. When one leaves, those below move up in 110 ms.
- **Motion:** the text slides out from behind the frame in 0.13 s and can be clicked at once, the swirl follows slowly. It leaves the same way: text under the frame, then the frame.
- Nothing pops up while the control menu is open or while `quiet` is on, except urgent ones in quiet. Everything lands in the control menu's list either way.
- In the shell: one `overlay` surface at the top right with an exclusive zone of 0, its input region limited to the cards. hyprshell then owns `org.freedesktop.Notifications`, so the current daemon has to go.

## In the shell

- **Surface:** `overlay`, anchored top and right, exclusive zone 0, input region only the cards, no keyboard. Unmap it when it is empty.
- **Source:** own the name `org.freedesktop.Notifications`. Only one program can, so the current daemon must be stopped. Support actions, urgency, replace by id, expiry, and `CloseNotification`.
- Titles and bodies come from other programs: strip markup, cap the length, never load a remote image.
- **Done when:** `notify-send test` shows a card in under 50 ms, critical ones stay, hovering pauses the time, and the list in control has all of them.

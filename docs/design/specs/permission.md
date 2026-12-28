# permission

A program asks for more than you have. It hangs from the top edge and says who wants what, and as whom, before it asks for the password.

`HyprSlate.permission(el, { root, tries, check(password, done), onAnswer(ok, request) })` returns `{ ask(request), isOpen(), close() }`. A request is `{ app, from, wants, id, as }`.

- **Three parts, each 48px narrower than the one that holds it:** paint and the program's name on the frame (680px), the wish on the first plate, the password and your answer on the second. Double slits tie them together, as on the lockscreen.
- **Read first:** the wish in one sentence, then the exact action and the user it runs as.
- **The password** is the lockscreen's field: a random shape for each letter, `password` in dots while it is empty. While it is checked the shapes stand and the caret is gone.
- **Wrong** is a `swirl-3` caption with the tries that are left. After the last one the card goes and the program hears no.
- `cancel`, esc, or `allow` and enter. A click on the dimmed screen does nothing: this one you have to answer.
- **More than one** waits in line, and the card says how many. The next one swaps in place, with an empty field.
- **Motion:** the frame drops in, and each plate comes out from behind the one above it. They leave the other way round, the password first.
- The screen behind it dims. The on-screen keyboard stays bright and works.

## In the shell

- **Agent:** implement `org.freedesktop.PolicyKit1.AuthenticationAgent` (`BeginAuthentication`, `CancelAuthentication`) and register it for the session with `RegisterAuthenticationAgent`. A session has one agent: the old one has to go first. The `zbus_polkit` crate is the other side of this, it asks for permission and cannot give it.
- **The password goes to polkit's own helper,** never to PAM from the shell: the shell is not root. The helper, `polkit-agent-helper-1`, asks its question on one line and answers with success or failure. Older versions start it as a setuid program, newer ones through `polkit-agent-helper.socket`. The library `libpolkit-agent-1` handles both.
- **Who asks:** the details of the request carry the caller's process id. Read its name and its parent's from `/proc`. When there is none, leave the line out, and never guess a name.
- `message` from the request is the sentence, in lowercase. The action id stands under it as it is.
- `CancelAuthentication` can come at any time, for instance when the program ends. The card goes as if you had cancelled.
- **Surface:** `overlay` with exclusive keyboard, above every other surface of the shell. Overwrite the password in memory after it was sent, and never log it.
- A request that arrives while the screen is locked waits until it is open again.
- **Look up:** positions in `reference/geometry/permission.txt`, timings under `permission` and `shape` in `motion.json`, pictures in `reference/screens/permission-day.png` and the same with `-night`, behavior in `reference/src/13-permission-keyboard.js`.

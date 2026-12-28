# quit

Seven ways to leave, each with what it means for your windows. When something is still running it says so, and asks once more.

`HyprSlate.quitMenu(el, { root, busy, can, onPick(name), onClose })` returns `{ focus(), busy(name) }`. `can` lists the entries this machine is able to do.

- **Entries:** an icon, then the word: `lock`, `sleep`, `hibernate`, `log out`, `restart`, `firmware`, `shut down`. The second column belongs to the selected one: `everything keeps running`, `off, windows come back`, `restarts into the bios setup`, `unsaved work is lost`.
- **What the machine cannot do is not in the list.** No greyed entries.
- **Something is running:** a `swirl-3` caption names it, for instance `pacman is running`. The first enter on an entry that would end it turns the word into `sure?` and says `pacman stops halfway`. The second one does it. Moving away takes the question back. Lock and sleep never ask.
- **The icon** is 24px in `accent`. The selected one sits white on a round of `accent-fill`, 36px, next to the outlined word.
- The list is one plate that drops in fast, the paint beside it follows slowly.
- Arrows or `j` and `k`, enter, esc.

## In the shell

- **logind** does all of it: `Suspend`, `Hibernate`, `Reboot`, `PowerOff`. The matching `Can…` calls answer `na` or `no` for what to leave out. Log out is Hyprland's own exit.
- **Firmware** is `SetRebootToFirmwareSetup(true)`, then `Reboot`.
- **Running:** `ListInhibitors` of logind, those that block shutdown, and what the shell knows by itself: a recording, a package update. Take the name of the program, not its reason. Read it when the menu opens and listen while it is open.
- Lock before sleep and before hibernate, see Lock.
- **Look up:** positions in `reference/geometry/quit.txt`, timings under `quit` in `motion.json`, pictures in `reference/screens/quit-day.png` and the same with `-night`, behavior in `reference/src/5-panels-run-bar.js`.

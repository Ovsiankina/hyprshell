# menu list

A list of choices in lettering. The quit menu uses it.

`HyprSlate.menu(host, [{ name, sub }], { onPick })`

- One entry is always selected: `on-accent` letters, 8px `accent-fill` outline, 3px offset to the lower left. Pointer and arrows move the same selection. Enter picks.
- `sub` appears on the selected entry only. Use it for a fact that changes the decision, such as `unsaved work is lost`.
- Lettering is for names of one to three words. Sentences go in Gemunu Libre.

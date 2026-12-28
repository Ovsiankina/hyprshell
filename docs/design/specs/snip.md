# snip

Pick a part of the screen, as a picture or as a video. The screen freezes and dims, what can be picked is boxed, and a small tag follows the pointer.

`HyprSlate.snip(el, { root, targets, tip, onShot(box, "copy" | "edit"), onRecord(box), onTime(text | null), onStop(box, time) })` returns `{ open("snip" | "record", [x, y]), close(), stop(), state() }`. Calling `open` while recording stops the recording.

- **Every border lies outside the box.** What is inside the inner line is the picture, to the pixel. Where a box touches the screen edge its border moves inside, and it is hidden there while recording.
- **Detected boxes:** windows, open panels, notifications, the bar, and the content inside whichever of them is under the pointer. All are thin lines in `snip-line`. The one a click would take is lit, has a 3px line, and a tab with its name and size.
- **Your own box** (drag) is a window onto the swirl: 2px line, 6px of paint, 2px line. It is the only thing here with paint, so you see at once which of the two you are making.
- **The tag** hangs off the pointer: scissors for a picture, a camera for a video. For 1.4 s it says what the buttons do, for 1.4 s one more tip that changes every time, then it folds to the icon. While you drag it gives the size. It flips at the screen edges and steps aside for the name tab. The pointer itself is a plain crosshair and never waits for the tag.
- **Picture:** left takes it, right takes it and opens the editor. The box flashes for 0.2 s and a notification says the size.
- **Video:** the dim goes, the painted border stays and everything can be clicked again. A plate under the border has the time and `stop`; when there is no room for it, and always as well, a `swirl-3` cell in the bar has them. Recording again, `stop` or the cell ends it.
- **Keys:** scroll for a bigger or smaller box, space for the whole screen, tab for picture or video, h j k l for the next box, enter to take it, e to edit, esc to leave.
- **Speed:** dim, boxes and tag are there in the first frame. Only the fold of the tag and the flash move.
- **In the shell:** capture every output first (`ext-image-copy-capture-v1`), then map one `overlay` surface per output that draws the frozen frame, so nothing moves under the selection. Windows come from `j/clients` and panels from `j/layers`, offset by the monitor and scaled. Content boxes come from the frozen frame, see below. During a recording the surface stays mapped with an input region of only the time plate.
- **Finding content:** shrink the frame to a quarter, take the brightness edges, close gaps of about 14px, take the connected groups. Keep groups over 80 × 24 that fill less than 94% of their window, and drop one of any two that overlap by more than 70%. Run it off the UI thread after the surface is mapped and add the boxes when they arrive. In this preview the boxes come from the page itself.

## In the shell

- **Surfaces:** one `overlay` per output, all edges, exclusive zone -1, exclusive keyboard, crosshair cursor. Capture first, map second.
- **Capture:** `libwayshot` 0.10 speaks `ext-image-copy-capture-v1`; `latchshot` is a small MIT-licensed Rust tool with window snapping on Hyprland and is worth reading. Hyprland can restrict screen capture: if frames come back empty, look at its permissions first.
- **Drawing:** upload the frozen frame once as a texture and draw it, the dim and the hole in one shader. The dim is one multiply. Do not redraw the texture's upload while the pointer moves.
- **Video:** `gpu-screen-recorder -w region -region WxH+X+Y`, in physical pixels. Not checked with this setup yet. Stop it with SIGINT and wait for it to finish the file.
- **Boxes:** coordinates from `j/clients` and `j/layers` are global and logical. Subtract the monitor's position, multiply by its scale only when cutting the picture.
- **Done when:** a snip of a window equals the same window cropped from a full capture, pixel for pixel, on both monitors and at a fractional scale; the picture never contains the dim, a border or the tag; esc leaves in one frame.

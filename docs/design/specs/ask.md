# ask

The left side panel is the slate menu's layout: swirl column on the left, plates attached to its right.

`HyprSlate.askPanel(el, { root, vitals, notes, model, instant, onClose })` returns `{ say(text), focus(), back(), fresh(), open("chats" | "model" | "tools") }`. `HyprSlate.markdown(el, text, { onRun })` draws one answer.

- It mirrors ControlPanel exactly. Title left, cross right, plates are `.hs-plate--r`.
- Call `focus()` right after opening, so you can type at once. The empty field says `ask anything` in dots. `send` shows up with the first letter; enter works too.
- While an answer is on its way its place says `loading` in dots, and `send` says `stop`. Stopping keeps what is there.
- Your messages sit on `swirl-2`, right-aligned. Answers are plain text on `ground`, no bubble.
- **Answers are markdown:** headings in Slate Grid, lists with the numbers in `accent`, tables with slits, quotes behind a row of dots, links in `accent`. It is drawn while it arrives, so a table grows row by row. Under the last one stand `copy` and `again`.
- **Code** stands on `well`, the dark ground of code in both modes, in `mono`. Its head names the language and has `run` and `copy`. `run` asks first.
- **What it did** is one quiet line each, above the answer: `read the sensors`, and on the right what came back.
- **It asks before it runs anything.** The command stands there in full under a `wants to run` caption: `run`, `always` or `no`. `always` counts for this one program and until the shell restarts. `no` is an answer as well, and it goes on from there.
- **Model and tools** are two small buttons under the field, and their lists open right above them. A check marks the model in use, the numbers 1 to 4 pick one, `effort` and `more models` open to the side. Effort is there only for a model that has it. The button names the model and its effort. Tools are switches: web, files, screen, settings, commands.
- **Chats** at the top left: every chat by day, with a search. The cross deletes one. `new` starts one and brings the antenna back.
- Esc closes an open list first, then the panel.
- The antenna mark fills the thread until the first message. It arrives datamoshed, see Marks.
- The answers in the preview are canned and read the simulated sensors. The consumer connects the assistant.

## In the shell

- **Surface:** `overlay`, anchored left, top and bottom, 440px wide, 32px bottom margin for the bar like control, exclusive keyboard while open.
- **Open question for David:** which assistant answers, and how it is called. The panel needs five things from it: send a message with the chat so far, a stream of pieces, stop, the list of models with a word on what each is good for and the levels of effort it has, if any, and requests to run a tool. A canned one is enough to see the panel work.
- Never send window titles, notifications or sensor values anywhere without a setting that is off by default.
- **Markdown while it streams:** parse the whole text again for each piece, at most once per frame, and keep every block that did not change. An open code block counts as code until it closes, an open `**` is plain text. `pulldown-cmark` does this parsing. Never show html from an answer.
- **Code** is colored in four inks: keywords in `accent-fill`, commands and names in `swirl-2`, strings in `swirl-3`, comments in `on-well-2`. Each is lifted with `readable` until it has 5:1 on `well`. The rest is `on-well`.
- **Staying at the bottom:** follow new text only when the thread was at the bottom before. Scrolling up lets go of it.
- **Running a command:** the request holds the arguments as a list. Show them as they will be run, and start the program directly, without a shell in between. `always` is kept in memory for that program's path. Everything that changes something asks, reading does not.
- **Chats:** one file per chat, one line per message, appended as it comes. The name is the first question. Search reads the files when the menu opens.
- Closing the panel cancels nothing. The answer is there when it opens again.
- **Look up:** positions in `reference/geometry/ask.txt`, `reference/geometry/ask-answer.txt`, `reference/geometry/ask-permit.txt`, `reference/geometry/ask-chats.txt`, `reference/geometry/ask-model.txt` and `reference/geometry/ask-tools.txt`, timings under `ask` in `motion.json`, pictures in `reference/screens/ask-day.png`, `reference/screens/ask-answer-day.png`, `reference/screens/ask-permit-day.png`, `reference/screens/ask-chats-day.png`, `reference/screens/ask-model-day.png` and `reference/screens/ask-tools-day.png` and the same with `-night`, behavior in `reference/src/5-panels-run-bar.js` and `12-flash-answers.js`.

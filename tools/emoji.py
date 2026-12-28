#!/usr/bin/env python3
"""Writes hyprshell-core/src/apps/emoji.tsv, the emoji run finds: one per line,
the emoji, its name and its other keywords, in Unicode's order. One that is
more than a single picture has a fourth part, what stands for it in a tile.

    tools/emoji.py [emoji-test.txt] > hyprshell-core/src/apps/emoji.tsv

Reads the table GTK 4 carries for its own emoji chooser (emojibase, MIT, built
from Unicode's CLDR annotations), so nothing is fetched. Needs `gresource` and
python-gobject. With Unicode's emoji-test.txt it checks every sequence; the
crate unicode-width ships that file in its tests/.
"""
import subprocess
import sys
import unicodedata

from gi.repository import GLib

LIB, DATA = "/usr/lib/libgtk-4.so.1", "/org/gtk/libgtk/emoji/en.data"
SKIN = range(0x1F3FB, 0x1F400)

# Not single emoji, but Quickshell's emoji list has them, so they are looked for here.
MORE = """\
¿?	question	upside down reversed spanish
←	left arrow
↑	up arrow
→	right arrow
↓	down arrow
←↑→↓	all directions	up down left right arrows	←
AH↗️HA↘️HA↗️HA↘️	pekora	arrows hahaha rabbit	A
•	dot	circle separator
「」	japanese quote	square bracket	「
¯\\_(ツ)_/¯	shrug	idk i dont know	ツ
↵	enter key	return
𝕏	x logo	twitter
👉👈	shy	etou ughhhhhhh	👉
👉👌	put it in	imagination perv	👉
"""

raw = subprocess.run(["gresource", "extract", LIB, DATA], capture_output=True, check=True).stdout
table = GLib.Variant.new_from_bytes(GLib.VariantType("a(aussasasu)"), GLib.Bytes.new(raw), False)
assert table.is_normal_form(), "GTK changed the format of its emoji table"

real = set()
if len(sys.argv) > 1:
    for line in open(sys.argv[1], encoding="utf-8"):
        if "; fully-qualified" in line:
            real.add("".join(chr(int(c, 16)) for c in line.split(";")[0].split()))

print("# Written by tools/emoji.py from GTK's table: emojibase (MIT), from CLDR (Unicode License v3).")
seen = set()
for codes, name, _, words, _, _ in table.unpack():
    # GTK marks the place of a skin tone; the emoji without one is the one listed.
    text = "".join(chr(c) for c in codes if c and c not in SKIN)
    if real and text not in real:
        # The tone stood where the plain emoji has its variation selector.
        fixed = next((t for i in range(1, len(text) + 1) if (t := text[:i] + "\ufe0f" + text[i:]) in real), None)
        if fixed is None:
            print(f"not in emoji-test.txt: {text} {name}", file=sys.stderr)
        text = fixed or text
    if text in seen:
        continue
    seen.add(text)
    name = name.replace("’", "'").replace("“", "").replace("”", "").lower()
    # The shell's lettering has no accents and none of these; what is typed
    # with an accent is still found.
    for sign, word in {"&": "and", "(": "", ")": "", "*": "asterisk", "#": "hash"}.items():
        name = name.replace(sign, word)
    plain = "".join(c for c in unicodedata.normalize("NFKD", name) if ord(c) < 128)
    words = [*words, *(w for w in name.split() if not w.isascii())]
    name = plain
    more = [w for w in dict.fromkeys(w.lower() for w in words) if w not in name.split()]
    print(text, name, " ".join(more), sep="\t")
for line in MORE.splitlines():
    print(line if line.count("\t") >= 2 else line + "\t")

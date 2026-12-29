#!/usr/bin/env python3
"""Writes hyprshell-core/src/apps/nerd.tsv, the Nerd Font glyphs run finds: one
name per line, the glyph, its name in words and its name as Nerd Fonts has it.
A glyph with two names has two lines.

    tools/nerd.py glyphnames.json > hyprshell-core/src/apps/nerd.tsv

The file is Nerd Fonts' own (MIT; the icon sets have licenses of their own, see
its license-audit.md). Take the one of the version that is installed, or a
glyph may be missing or another one (3.0 moved all of "mdi" to "md"):
https://raw.githubusercontent.com/ryanoasis/nerd-fonts/v3.5.1/glyphnames.json
"""
import json
import re
import sys

table = json.load(open(sys.argv[1], encoding="utf-8"))
version = table.pop("METADATA")["version"]
assert int(version.split(".")[0]) >= 3, f"{version} still has the old mdi range"

print(f"# Written by tools/nerd.py from glyphnames.json of Nerd Fonts {version} (MIT).")
for full, glyph in table.items():
    # All of it is in the shell's lettering.
    assert re.fullmatch(r"[a-z]+-[a-z0-9_]+", full), full
    print(chr(int(glyph["code"], 16)), full.split("-")[1].replace("_", " ").strip(), full, sep="\t")

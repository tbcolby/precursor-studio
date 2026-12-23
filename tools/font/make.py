#!/usr/bin/env python3
"""Turns glyphs.txt into core/src/font.rs. Run it after changing a letter."""
import pathlib
here = pathlib.Path(__file__).parent
glyphs = {}
for block in (here / "glyphs.txt").read_text().strip("\n").split("\n\n"):
    head, *rows = block.split("\n")
    names = head.split(" ")
    assert len(rows) == 10, (head, len(rows))
    cells = [r.split(" ") for r in rows]
    for i, n in enumerate(names):
        column = [c[i] for c in cells]
        assert len({len(c) for c in column}) == 1, (n, column)
        w = len(column[0])
        glyphs[n] = (w, [sum(1 << x for x, p in enumerate(c) if p == "#") for c in column])
glyphs[" "] = (3, [0] * 10)
out = ["//! The letters. Made by tools/font/make.py from glyphs.txt: change them there.", "",
       "/// Width, then ten rows from the top; the lowest bit is the leftmost dot.",
       "pub type Glyph = (u8, [u8; 10]);", "", "pub const ASCII: [Glyph; 95] = ["]
row = lambda n: "    (%d, [%s])," % (glyphs[n][0], ", ".join("0x%02x" % v for v in glyphs[n][1]))
for c in range(32, 127):
    out.append(row(chr(c)) + " // " + ("space" if c == 32 else chr(c)))
rest = [n for n in glyphs if ord(n) > 126]
out += ["];", "", "pub const SIGNS: [(char, Glyph); %d] = [" % len(rest)]
out += ["    ('%s', %s)," % (n, row(n).strip().rstrip(",")) for n in rest] + ["];", ""]
(here / "../../core/src/font.rs").write_text("\n".join(out))
print(len(glyphs), "glyphs")

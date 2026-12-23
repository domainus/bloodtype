#!/usr/bin/env python3
"""Leans the bundled Inter by 12 degrees into the italics Markdown draws in, as Rune leans a face
with no italic of its own. Needs `pip install fonttools`; run again when Inter changes."""

import math
from pathlib import Path

from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont

FONTS = Path(__file__).parent.parent / "resources" / "fonts"
LEAN = (1, 0, math.tan(math.radians(12)), 1, 0, 0)

for weight, name in (("Regular", "Inter-Italic.ttf"), ("SemiBold", "Inter-SemiBoldItalic.ttf")):
    font = TTFont(FONTS / f"Inter-{weight}.ttf")
    glyphs = font.getGlyphSet()
    leaned = {}
    for glyph in font.getGlyphOrder():
        flat = DecomposingRecordingPen(glyphs)
        glyphs[glyph].draw(flat)
        pen = TTGlyphPen(None)
        flat.replay(TransformPen(pen, LEAN))
        leaned[glyph] = pen.glyph()
    for glyph, outline in leaned.items():
        font["glyf"][glyph] = outline
    # Hints and variations are for the upright outlines.
    for table in ("fpgm", "prep", "cvt ", "gvar", "fvar", "HVAR", "STAT", "avar", "MVAR"):
        if table in font:
            del font[table]
    font["post"].italicAngle = -12
    font.save(FONTS / name)

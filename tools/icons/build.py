#!/usr/bin/env python3
"""Builds the HUD's icon font: tools/icons/icons.json (SVG paths on a 512 square) -> RustedIcons.ttf, one glyph an icon
from U+E000 on, in the file's order. Needs fontTools."""
import json
from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.cu2quPen import Cu2QuPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.svgLib.path import parse_path

HERE = Path(__file__).resolve().parent
OUT = HERE.parents[1] / "rust/crates/hp2-ui/assets/fonts/RustedIcons.ttf"
icons = json.loads((HERE / "icons.json").read_text())

glyphs = {".notdef": TTGlyphPen(None).glyph()}
for icon in icons:
    pen = TTGlyphPen(None)
    parse_path(icon["path"], TransformPen(Cu2QuPen(pen, 0.4), (1, 0, 0, -1, 0, 512)))
    glyphs[icon["name"]] = pen.glyph()
names = list(glyphs)
font = FontBuilder(512, isTTF=True)
font.setupGlyphOrder(names)
font.setupCharacterMap({0xE000 + i: icon["name"] for i, icon in enumerate(icons)})
font.setupGlyf(glyphs)
font.setupHorizontalMetrics({n: (512, glyphs[n].xMin if hasattr(glyphs[n], "xMin") else 0) for n in names})
font.setupHorizontalHeader(ascent=512, descent=0)
font.setupNameTable({
    "familyName": "Rusted Icons",
    "styleName": "Regular",
    "copyright": "This project.",
})
font.setupOS2(sTypoAscender=512, sTypoDescender=0, usWinAscent=512, usWinDescent=0)
font.setupPost()
font.save(OUT)
print(OUT, len(icons), "icons")

# SPDX-License-Identifier: GPL-3.0-or-later
"""Render font glyphs as square, single-path SVG icons.

Usage: glyph2svg.py FONT OUT_DIR NAME=HEXCODEPOINT...

Each glyph is centred in a square view box a little larger than its
bounding box, so glyphs of different shapes come out the same size, as a
symbolic icon set's do. The fill is currentColor; Plasma draws these icons as
masks and colours them itself.
"""

import sys
from pathlib import Path

from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.ttLib import TTFont

PADDING = 1.08


def main() -> None:
    font_path, out_dir, *pairs = sys.argv[1:]
    font = TTFont(font_path)
    cmap = font.getBestCmap()
    glyphs = font.getGlyphSet()
    for pair in pairs:
        name, codepoint = pair.split("=", 1)
        glyph = glyphs[cmap[int(codepoint, 16)]]
        bounds = BoundsPen(glyphs)
        glyph.draw(bounds)
        x0, y0, x1, y1 = bounds.bounds
        side = max(x1 - x0, y1 - y0) * PADDING
        cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
        path = SVGPathPen(glyphs)
        glyph.draw(path)
        # Font units grow upwards and SVG's downwards: flip, then frame.
        view_box = f"{cx - side / 2:.1f} {-cy - side / 2:.1f} {side:.1f} {side:.1f}"
        Path(out_dir, f"{name}.svg").write_text(
            f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{view_box}" '
            f'width="16" height="16"><path transform="scale(1,-1)" '
            f'fill="currentColor" d="{path.getCommands()}"/></svg>\n'
        )


if __name__ == "__main__":
    main()

"""Makes the small fonts in this folder from the originals at github.com/google/fonts (all under the SIL Open Font License).

    pip install fonttools uharfbuzz
    python make.py <folder with the originals>

Each keeps only Latin letters, gets upright figures of equal width, and a name of its own, as the license asks of changed fonts.
"""
import sys

import uharfbuzz as hb
from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

# our name, bold, the original, its weight if the original has many
FONTS = [("Sans", False, "as4.ttf", None), ("Sans", True, "as7.ttf", None), ("Text", False, "al.ttf", 400), ("Text", True, "al.ttf", 700),
         ("Gilded", False, "mar.ttf", None), ("Parchment", False, "fell.ttf", None), ("Arcane", False, "cin.ttf", 600), ("Forge", False, "gre.ttf", 600)]
KEEP = [*range(0x20, 0x7F), *range(0xA0, 0x180), 0x218, 0x219, 0x21A, 0x21B, *range(0x2010, 0x2027), 0x2030, 0x2039, 0x203A, 0x20AC, 0x2122, 0x2190,
        0x2191, 0x2192, 0x2193, 0x2212, 0x2260, 0x2264, 0x2265]

for name, bold, original, weight in FONTS:
    font = TTFont(f"{sys.argv[1]}/{original}")
    if weight:
        font = instancer.instantiateVariableFont(font, {"wght": weight})
    font.save("/tmp/whole.ttf")
    # The figures a text would get with the lnum and tnum features on become the usual ones.
    shaper = hb.Font(hb.Face(open("/tmp/whole.ttf", "rb").read()))
    figures = {}
    for figure in "0123456789":
        words = hb.Buffer()
        words.add_str(figure)
        words.guess_segment_properties()
        hb.shape(shaper, words, {"lnum": True, "tnum": True})
        figures[ord(figure)] = font.getGlyphName(words.glyph_infos[0].codepoint)
    for table in font["cmap"].tables:
        if table.isUnicode():
            table.cmap.update({at: glyph for at, glyph in figures.items() if at in table.cmap})
    options = subset.Options(layout_features=["kern", "mark", "mkmk", "ccmp", "liga"], name_IDs=["*"], notdef_outline=True, hinting=True)
    small = subset.Subsetter(options)
    small.populate(unicodes=KEEP)
    small.subset(font)
    family, style = f"Sagestone {name}", "Bold" if bold else "Regular"
    keep = [n for n in font["name"].names if n.nameID in (0, 7, 8, 9, 11, 12, 13, 14) and n.platformID == 3]
    font["name"].names = keep
    for number, words in {1: family, 2: style, 3: f"{family} {style}", 4: f"{family} {style}", 5: "Version 1.0", 6: f"{family}-{style}".replace(" ", "")}.items():
        font["name"].setName(words, number, 3, 1, 0x409)
    font["OS/2"].usWeightClass = 700 if bold else 400
    font["OS/2"].fsSelection = font["OS/2"].fsSelection & ~0x61 | (0x20 if bold else 0x40)
    font["head"].macStyle = 1 if bold else 0
    if "STAT" in font:
        del font["STAT"]
    font.save(f"{name}{'Bold' if bold else ''}.ttf".lower())

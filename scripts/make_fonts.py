#!/usr/bin/env python3
"""Makes the GPUI app's fonts (app/assets/fonts/*.ttf) from the bundled variable WOFF2 files in
app/assets/fonts/source: one static TTF per weight GPUI draws, the latin and latin-ext subsets merged into one.
GPUI's text systems load static faces, not a variable font's named weights.

Needs fontTools and brotli: python3 -I scripts/make_fonts.py"""
from pathlib import Path
import io
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer
from fontTools.merge import Merger

ROOT = Path(__file__).resolve().parent.parent
SRC, OUT = ROOT / 'app' / 'assets' / 'fonts' / 'source', ROOT / 'app' / 'assets' / 'fonts'
FACES = [
    ('source-sans-3', 'SourceSans3', [400, 500, 600, 700]),
    ('source-sans-3-italic', 'SourceSans3-Italic', [400]),
    ('cinzel', 'Cinzel', [400, 700]),
]
NAMES = {400: 'Regular', 500: 'Medium', 600: 'SemiBold', 700: 'Bold'}


def instance(path, weight):
    font = TTFont(path)
    font = instancer.instantiateVariableFont(font, {'wght': weight}, updateFontNames=False)
    font.flavor = None
    buf = io.BytesIO()
    font.save(buf)
    buf.seek(0)
    return buf


def name_faces(font, name, weight):
    """Gives each static face its own names (family stays the same), so text systems keep the
    weights apart instead of taking them for one face."""
    italic = 'Italic' in name
    sub = NAMES[weight] if not italic else 'Italic'
    table = font['name']
    family = 'Cinzel' if name.startswith('Cinzel') else 'Source Sans 3'
    for rec in list(table.names):
        if rec.nameID in (2, 3, 4, 6, 16, 17, 25):
            table.removeNames(nameID=rec.nameID)
    ps = f"{family.replace(' ', '')}-{sub}"
    for nid, value in [(1, family), (2, sub if sub in ('Regular', 'Bold', 'Italic') else 'Regular'), (3, ps), (4, f'{family} {sub}'), (6, ps), (16, family), (17, sub)]:
        table.setName(value, nid, 3, 1, 0x409)
        table.setName(value, nid, 1, 0, 0)
    if weight != 400 and not italic:
        # sub-families beyond Regular/Bold name themselves in the legacy family, as static fonts do
        table.setName(f'{family} {sub}' if sub not in ('Bold',) else family, 1, 3, 1, 0x409)
    os2 = font['OS/2']
    os2.fsSelection = (os2.fsSelection & ~0b1100001) | (1 if italic else (0b100000 if weight == 700 else 0b1000000))
    font['head'].macStyle = (2 if italic else 0) | (1 if weight == 700 else 0)
    if 'fvar' in font or 'STAT' in font:
        pass


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for stem, name, weights in FACES:
        for w in weights:
            parts = [instance(SRC / f'{stem}-{sub}.woff2', w) for sub in ('latin', 'latin-ext')]
            merged = Merger().merge(parts)
            os2 = merged['OS/2']
            os2.usWeightClass = w
            name_faces(merged, name, w)
            out = OUT / f'{name}-{NAMES[w]}.ttf' if 'Italic' not in name else OUT / f'{name}.ttf'
            merged.save(out)
            print(out.relative_to(ROOT), out.stat().st_size)


if __name__ == '__main__':
    main()

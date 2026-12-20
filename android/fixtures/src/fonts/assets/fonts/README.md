# The fonts example's fonts

`Ahem.ttf` is Ahem, the font for tests that the W3C keeps with its CSS tests, as
`AHEM____.TTF` at <https://www.w3.org/Style/CSS/Test/Fonts/Ahem/>, unchanged. It belongs to the
public domain, and `COPYING` is the W3C's text that says so.

`Ahem-Bold.ttf` is made from it: a face of the same family at weight 700, whose glyphs are twice
as wide. Its `usWeightClass` is 700, the bold bit of its `fsSelection` and of its `macStyle` is
set and the regular bit of its `fsSelection` cleared, its subfamily is Bold and its full name Ahem
Bold, and each glyph's advance is twice Ahem's. It is made by fontTools 4.55.3 on Python 3.12.14,
which uv 0.12.5 fetches into a folder of its own:

```sh
uv run --no-project --python 3.12 --with fonttools==4.55.3 python make_ahem_face.py Ahem.ttf Ahem-Bold.ttf Ahem Bold 700 2
```

`Ahem-Condensed.ttf` is a face of the same family at weight 400 whose `usWidthClass` is 3,
condensed, and whose glyphs are three times as wide, so that text drawn in it is told apart from
text in Ahem. Its subfamily is Condensed and its full name Ahem Condensed. Its path comes before
`Ahem.ttf`'s, so it would be the family's regular font if the host did not draw a family in its
fonts of normal width alone. It is made by the same script and tools:

```sh
uv run --no-project --python 3.12 --with fonttools==4.55.3 python make_ahem_face.py Ahem.ttf Ahem-Condensed.ttf Ahem Condensed 400 3 3
```

with this as `make_ahem_face.py`, which makes the faces under `fixtures/fonts/fonts/` too:

```python
"""Makes a face from Ahem: of the family and style given, at the weight given, with each advance as many times as wide,
and of the width class given, if one is."""

import sys

from fontTools.ttLib import TTFont

source, target, family, style, weight, scale, *width = sys.argv[1:]
weight, scale = int(weight), int(scale)
font = TTFont(source, recalcTimestamp=False)
metrics = font["hmtx"].metrics
for glyph, (advance, left_side_bearing) in metrics.items():
    metrics[glyph] = (advance * scale, left_side_bearing)
font["hhea"].advanceWidthMax = max(advance for advance, _ in metrics.values())
os2 = font["OS/2"]
os2.usWeightClass = weight
if width:
    os2.usWidthClass = int(width[0])
if weight >= 700:
    # fsSelection: BOLD (bit 5) set, REGULAR (bit 6) cleared.
    os2.fsSelection = (os2.fsSelection | 1 << 5) & ~(1 << 6)
    # macStyle: bold (bit 0).
    font["head"].macStyle |= 1
os2.recalcAvgCharWidth(font)
full = family if style == "Regular" else f"{family} {style}"
for record in font["name"].names:
    if record.nameID in (1, 16):
        record.string = family
    elif record.nameID in (2, 17):
        record.string = style
    elif record.nameID == 3:
        record.string = f"Version 1.50 {full}"
    elif record.nameID == 4:
        record.string = full
    elif record.nameID == 6:
        record.string = full.replace(" ", "-")
font.save(target)
```


`Ahem-Broken.ttf` and `Ahem-NoCmap.ttf` are `Ahem.ttf` with one table renamed, so that its `name`
table still reads, naming it Ahem, and Android fails on the font. `Ahem-Broken.ttf` has its `head`
table, which every font has, renamed `hexd`, and Android cannot build it. `Ahem-NoCmap.ttf` has its
`cmap` table, which maps characters to glyphs, renamed `cmaq`: Android builds it, and cannot make a
family of it, which would have no characters. Each is made by the same Python, where `Ahem.ttf` is:

```sh
uv run --no-project --python 3.12 python break_face.py Ahem.ttf Ahem-Broken.ttf head hexd
uv run --no-project --python 3.12 python break_face.py Ahem.ttf Ahem-NoCmap.ttf cmap cmaq
```

with this as `break_face.py`:

```python
"""Renames one of a font's tables, so that its name table still reads and Android fails on the font."""

import sys

source, target, table, renamed = sys.argv[1:]
font = bytearray(open(source, "rb").read())
tables = int.from_bytes(font[4:6], "big")
entry = next(12 + 16 * index for index in range(tables) if font[12 + 16 * index : 16 + 16 * index] == table.encode())
font[entry : entry + 4] = renamed.encode()
open(target, "wb").write(font)
```

`AhemVariable.ttf` is a variable face of a family of its own, Ahem Variable. Its `wght` axis runs
from 100, where it is by default, to 600, short of 900 so that a weight past its end can be asked
for. Each glyph's advance is Ahem's at 100 and three times Ahem's at 600, and in proportion between
them, and its `usWeightClass` is 100. It is made by the same tools from two faces that
`make_ahem_face.py` makes, which are not kept:

```sh
uv run --no-project --python 3.12 --with fonttools==4.55.3 python make_ahem_face.py Ahem.ttf AhemVariable-Thin.ttf "Ahem Variable" Thin 100 1
uv run --no-project --python 3.12 --with fonttools==4.55.3 python make_ahem_face.py Ahem.ttf AhemVariable-SemiBold.ttf "Ahem Variable" SemiBold 600 3
uv run --no-project --python 3.12 --with fonttools==4.55.3 python make_variable_face.py AhemVariable-Thin.ttf AhemVariable-SemiBold.ttf AhemVariable.ttf
```

with this as `make_variable_face.py`:

```python
"""Makes a variable face of two faces of one family that make_ahem_face.py makes: its wght axis runs from the first's
weight, where it is by default, to the second's."""

import sys

from fontTools import varLib
from fontTools.designspaceLib import AxisDescriptor, DesignSpaceDocument, SourceDescriptor
from fontTools.ttLib import TTFont

first, second, target = sys.argv[1:]
faces = [TTFont(path, recalcTimestamp=False) for path in (first, second)]
weights = [face["OS/2"].usWeightClass for face in faces]
document = DesignSpaceDocument()
axis = AxisDescriptor()
axis.tag, axis.name = "wght", "Weight"
axis.minimum, axis.default, axis.maximum = weights[0], weights[0], weights[1]
document.addAxis(axis)
for face, weight in zip(faces, weights):
    source = SourceDescriptor()
    source.font = face
    source.location = {"Weight": weight}
    document.addSource(source)
font, _, _ = varLib.build(document)
font.recalcTimestamp = False
font.save(target)
```

`AhemQuiet.ttf` is a regular face of a family of its own, Ahem Quiet, at weight 400, whose glyphs
are Ahem's. The app adds a bold face of it as it runs, without showing anything new. It is made by
the same script and tools:

```sh
uv run --no-project --python 3.12 --with fonttools==4.55.3 python make_ahem_face.py Ahem.ttf AhemQuiet.ttf "Ahem Quiet" Regular 400 1
```

`AhemWidth.ttf` is a variable face of a family of its own, Ahem Width, whose `wdth` axis runs from
100, where it is by default, to 200. Each glyph's advance is Ahem's at 100 and three times Ahem's
at 200, and in proportion between them. It is made by the same tools from two faces that
`make_ahem_face.py` makes, which are not kept:

```sh
uv run --no-project --python 3.12 --with fonttools==4.55.3 python make_ahem_face.py Ahem.ttf AhemWidth-Normal.ttf "Ahem Width" Regular 400 1
uv run --no-project --python 3.12 --with fonttools==4.55.3 python make_ahem_face.py Ahem.ttf AhemWidth-Expanded.ttf "Ahem Width" Expanded 400 3
uv run --no-project --python 3.12 --with fonttools==4.55.3 python make_width_face.py AhemWidth-Normal.ttf AhemWidth-Expanded.ttf AhemWidth.ttf
```

with this as `make_width_face.py`:

```python
"""Makes a variable face of two faces of one family that make_ahem_face.py makes: its wdth axis runs from 100, the first's
width, where it is by default, to 200, the second's."""

import sys

from fontTools import varLib
from fontTools.designspaceLib import AxisDescriptor, DesignSpaceDocument, SourceDescriptor
from fontTools.ttLib import TTFont

first, second, target = sys.argv[1:]
document = DesignSpaceDocument()
axis = AxisDescriptor()
axis.tag, axis.name = "wdth", "Width"
axis.minimum, axis.default, axis.maximum = 100, 100, 200
document.addAxis(axis)
for path, width in ((first, 100), (second, 200)):
    source = SourceDescriptor()
    source.font = TTFont(path, recalcTimestamp=False)
    source.location = {"Width": width}
    document.addSource(source)
font, _, _ = varLib.build(document)
font.recalcTimestamp = False
font.save(target)
```

`../AhemFile.ttf`, outside this folder so that the host does not read it with the app's fonts, is a
regular face of a family of its own, Ahem File, whose glyphs are three times as wide as Ahem's. The
fonts example's tests register it as a file that the app downloaded would be. It is made by the
same script and tools:

```sh
uv run --no-project --python 3.12 --with fonttools==4.55.3 python make_ahem_face.py Ahem.ttf AhemFile.ttf "Ahem File" Regular 400 3
```

The same commands make the same files each time, whose SHA-256s are:

| File | SHA-256 |
| --- | --- |
| `Ahem-Bold.ttf` | `5ba4648eeb10abfee9a995edc8649921889fb69687ce8c8052be2f2325e612b1` |
| `Ahem-Broken.ttf` | `6f6f5db9fd91d1cd6e50fc67112acd053527eb1f6c479a441d21dbb96c33a645` |
| `Ahem-Condensed.ttf` | `84de1494aea9be598fea18d12a463a27aee0d01536f48329109bc31a3e958731` |
| `Ahem-NoCmap.ttf` | `319995a54752bf53674479834cc10873f0db9122581a0ef7f7e1f8538256d0af` |
| `AhemQuiet.ttf` | `61d2c3570352111efe85ce75214b4c2b922cc6c424bc9e939507e28dda286ac4` |
| `AhemVariable.ttf` | `60187ee141896a9c8fbf45b968e5c23021b8f272dc5ab78489081b9e7d92b98b` |
| `AhemWidth.ttf` | `2348c1049e11b025e11a8650078438a4bf4f4dbd43c0dce4860dea3e5cb3b45b` |
| `../AhemFile.ttf` | `ef9772c7476875f18168aedac1a4decbddf4d6069da61021214e616efa3fc2c9` |

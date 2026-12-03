"""Author Power Red Cyrillic recipes; originals must match the pinned hashes.
No font files are written or distributed. Run with the local Fonts directory.
"""
import argparse
import io
import json
from pathlib import Path
from fontTools.ttLib import TTFont
import generate as base

HERE = Path(__file__).resolve().parent
TARGET = base.TARGET
SOURCES = {
    "power red and green": ("15ba06aeea66db1b5cc30075164a829eea108ed17e59d8c79cea176cfba3040d", "red-green", 64, -2),
    "power red and blue": ("8a6c3fcaf946b8bc12259ff91e406981b7ea965a33d9ee51a6d20643c354e3b4", "red-blue", 157, 0),
    "power red and blue intl": ("4ba98e4654599f8b82525c1f65d58044d4ec8e79b5e2ad830409aade83a56e2e", "red-blue", 157, 0),
}

def designs():
    sections = {}
    for line in (HERE / "power_red_pixels.txt").read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line:
            continue
        if line.startswith("["):
            active = sections.setdefault(line[1:-1], {})
        else:
            c, pattern = line.split()
            if c in active or any(x not in "#./" for x in pattern):
                raise ValueError(line)
            rows = pattern.split("/")
            # Descenders on Ц/Щ may protrude one pixel beyond the body.
            width = max(map(len, rows))
            active[c] = "/".join(row.ljust(width, ".") for row in rows)
    return sections

def shorten_intl(c, pattern):
    # International face has a ten-pixel cap/ascender; x-height stays seven.
    if c not in "БГДЖЗИЙЛПУФЦЧШЩЪЫЬЭЮЯбф":
        return pattern
    rows = pattern.split("/")
    start = 3 if c == "Й" else 0
    candidates = [i for i in range(start+1, len(rows)) if rows[i] == rows[i-1]]
    if not candidates:
        raise ValueError(f"No repeatable row: {c}")
    # Keep end strokes and accent; shorten a repeated body stroke.
    index = min(candidates, key=lambda i: abs(i-(start+len(rows))/2))
    rows.pop(index)
    return "/".join(rows)

def glyph(pattern, tail, pixel, advance_adjust):
    g, advance = base.glyph(pattern, tail)
    if pixel != 64:
        for i, (x,y) in enumerate(g.coordinates):
            g.coordinates[i] = (x//64*pixel, y//64*pixel)
    return g, advance//64*pixel+advance_adjust

def generate(name, old, patterns):
    source, _, pixel, advance_adjust = SOURCES[name]
    if base.digest(old) != source:
        raise ValueError(f"Unexpected original: {name}")
    assert set(patterns) | set(base.ALIASES) == set(base.ALPHABET)
    assert not set(patterns) & set(base.ALIASES)
    font = TTFont(io.BytesIO(old), recalcTimestamp=False)
    original = TTFont(io.BytesIO(old))
    cmap = font.getBestCmap().copy()
    mapping = {}
    for c in base.ALPHABET:
        if ord(c) in cmap:
            continue
        if c in base.ALIASES:
            alias = base.ALIASES[c]
            if ord(alias) not in cmap:
                raise ValueError(f"Missing original alias: {name} {alias}")
            mapping[ord(c)] = cmap[ord(alias)]
            continue
        pattern = patterns[c]
        if name.endswith("intl"):
            pattern = shorten_intl(c, pattern)
        tail = 1 if c in "ДЦЩдцщ" else (2 if pixel == 64 else 1) if c == "ф" else 0
        g, advance = glyph(pattern, tail, pixel, advance_adjust)
        gname = "uni%04X" % ord(c)
        font["glyf"][gname] = g
        font["hmtx"][gname] = (advance,0)
        mapping[ord(c)] = gname
    font.setGlyphOrder(font["glyf"].glyphOrder)
    for table in font["cmap"].tables:
        if table.isUnicode():
            table.cmap.update(mapping)
    font["OS/2"].ulUnicodeRange1 |= 1<<9
    if hasattr(font["OS/2"],"ulCodePageRange1"):
        font["OS/2"].ulCodePageRange1 |= 1<<2
    buffer = io.BytesIO()
    font.save(buffer)
    output = base.assemble(old, buffer.getvalue())
    result = TTFont(io.BytesIO(output))
    cm = result.getBestCmap()
    assert all(ord(c) in cm and cm[ord(c)] != ".notdef" for c in base.ALPHABET)
    assert all(cm[k] == v for k,v in original.getBestCmap().items())
    assert all(result["hmtx"][g] == original["hmtx"][g] for g in original.getGlyphOrder())
    assert all(result["glyf"][g].getCoordinates(result["glyf"]) == original["glyf"][g].getCoordinates(original["glyf"]) for g in original.getGlyphOrder())
    for key in ("ascent","descent","lineGap"):
        assert getattr(result["hhea"],key) == getattr(original["hhea"],key)
    assert result["head"].unitsPerEm == original["head"].unitsPerEm
    encoded = base.delta(old,output)
    assert base.apply(old,encoded) == output
    return {"source":base.digest(old),"output":base.digest(output),"delta":encoded}

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fonts",type=Path)
    parser.add_argument("--output",type=Path,default=TARGET)
    args = parser.parse_args()
    result = json.loads(TARGET.read_text(encoding="utf-8"))
    patterns = designs()
    for name, (_, section, _, _) in SOURCES.items():
        result[name] = generate(name,(args.fonts/(name+".ttf")).read_bytes(),patterns[section])
        print(name, result[name]["source"], result[name]["output"])
    args.output.write_text(json.dumps(result,ensure_ascii=False,indent=2)+"\n",encoding="utf-8")

if __name__ == "__main__":
    main()

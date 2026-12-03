"""Developer-only: generate font patch recipes from a legal local copy of Nova V3.1.
Requires Python and fontTools==4.63.0. No font binaries are written.
Usage: python tools/font-authoring/generate.py /path/to/Nova/Fonts
"""
import argparse
import base64
import hashlib
import io
import json
import struct
import zlib
from collections import defaultdict
from pathlib import Path
from fontTools.ttLib import TTFont
from fontTools.pens.ttGlyphPen import TTGlyphPen

HERE = Path(__file__).resolve().parent
TARGET = HERE.parents[1] / "crates/nova-core/src/power_green_recipes.json"
ALPHABET = "АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯабвгдеёжзийклмнопрстуфхцчшщъыьэюя"
ALIASES = dict(zip("АВЕКМНОРСТХаеорсхуЁё", "ABEKMHOPCTXaeop cxyËë".replace(" ", "")))
SOURCE = {
    "power green": "f2ca5d693564d43f5fc4ad05bbb32991e61627ed541446dc0b4dbefbebdcec3d",
    "power green narrow": "3f1b0ccf89132671840ef1b0c8618e1e52a87de707546a4ad82403ea224ced17",
    "power green small": "2d6b4334382460cea4e367f1ea38d57c51a1a1b54441e2bed92b0c1317357f16",
}

def designs():
    sections = {}
    for line in (HERE / "power_green_pixels.txt").read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line:
            continue
        if line.startswith("["):
            active = sections.setdefault(line[1:-1], {})
        else:
            char, pattern = line.split()
            if char in active or any(c not in "#./" for c in pattern):
                raise ValueError(line)
            active[char] = pattern
    return {
        "power green": sections["normal"],
        "power green narrow": {**sections["normal"], **sections["narrow"]},
        "power green small": sections["small"],
    }

def glyph(pattern, tail):
    rows = pattern.split("/")
    w, h = max(map(len, rows)), len(rows)
    pen = TTGlyphPen(None)
    active = {}
    rect = []
    for y, row in enumerate(rows + [""]):
        spans, x = [], 0
        while x < len(row):
            if row[x] != "#":
                x += 1
                continue
            a = x
            while x < len(row) and row[x] == "#":
                x += 1
            spans.append((a, x))
        for span, top in list(active.items()):
            if span not in spans:
                rect.append((span[0], top, span[1], y))
                del active[span]
        for span in spans:
            active.setdefault(span, y)
    for x0, y0, x1, y1 in rect:
        a, b, c, d = x0*64, (h-tail-y1)*64, x1*64, (h-tail-y0)*64
        pen.moveTo((a,b))
        pen.lineTo((a,d))
        pen.lineTo((c,d))
        pen.lineTo((c,b))
        pen.closePath()
    return pen.glyph(), (w+1)*64

def checksum(data):
    data = data + b"\0" * ((-len(data)) % 4)
    return sum(struct.unpack(">" + "I" * (len(data)//4), data)) & 0xffffffff

def assemble(original, new):
    a, b = TTFont(io.BytesIO(original)), TTFont(io.BytesIO(new))
    tables = {k:b.reader[k] for k in b.reader.keys()}
    old_count = a["maxp"].numGlyphs
    old_offsets, new_offsets = list(a["loca"].locations), list(b["loca"].locations)
    glyf = a.reader["glyf"][:old_offsets[-1]]
    appended = b.reader["glyf"][new_offsets[old_count]:new_offsets[-1]]
    offsets = old_offsets + [len(glyf)+x-new_offsets[old_count] for x in new_offsets[old_count+1:]]
    if any(x % 2 for x in offsets) or offsets[-1] >= 131072:
        raise ValueError("Unsupported short loca offsets")
    tables["glyf"] = glyf + appended
    tables["loca"] = struct.pack(">" + "H" * len(offsets), *(x//2 for x in offsets))
    head = bytearray(tables["head"])
    head[8:12] = b"\0"*4
    head[50:52] = b"\0"*2
    tables["head"] = bytes(head)
    n = len(tables)
    p = 2**(n.bit_length()-1)
    header = struct.pack(">IHHHH", 0x10000, n, p*16, p.bit_length()-1, n*16-p*16)
    directory, body = bytearray(), bytearray()
    headpos = 0
    for tag, data in sorted(tables.items()):
        offset = 12+n*16+len(body)
        if tag == "head":
            headpos = offset
        directory += struct.pack(">4sIII", tag.encode("ascii"), checksum(data), offset, len(data))
        body += data + b"\0"*((-len(data))%4)
    out = bytearray(header+directory+body)
    struct.pack_into(">I",out,headpos+8,(0xB1B0AFBA-checksum(out))&0xffffffff)
    assert checksum(out)==0xB1B0AFBA
    return bytes(out)

def digest(data):
    return hashlib.sha256(data).hexdigest()

def delta(old,new):
    index = defaultdict(list)
    for a in range(len(old)-11):
        index[old[a:a+12]].append(a)
    ops, pos, lit = bytearray(), 0, 0
    while pos < len(new):
        best = (0,0)
        for a in index.get(new[pos:pos+12],[])[:32]:
            n = 12
            while pos+n<len(new) and a+n<len(old) and old[a+n]==new[pos+n]:
                n += 1
            if n > best[1]:
                best = (a,n)
        a,n = best
        if n >= 12:
            if pos > lit:
                d = new[lit:pos]
                ops += b"\x01"+struct.pack("<I",len(d))+d
            ops += b"\x00"+struct.pack("<II",a,n)
            pos += n
            lit = pos
        else:
            pos += 1
    if pos > lit:
        d = new[lit:pos]
        ops += b"\x01"+struct.pack("<I",len(d))+d
    return base64.b64encode(zlib.compress(ops,9)).decode()

def apply(old,encoded):
    ops = zlib.decompress(base64.b64decode(encoded))
    out, i = bytearray(), 0
    while i < len(ops):
        tag = ops[i]
        i += 1
        if tag == 0:
            a,n = struct.unpack_from("<II",ops,i)
            i += 8
            out += old[a:a+n]
        elif tag == 1:
            n, = struct.unpack_from("<I",ops,i)
            i += 4
            out += ops[i:i+n]
            i += n
        else:
            raise ValueError("Invalid delta tag")
    return bytes(out)

def generate(name, old, patterns):
    if digest(old) != SOURCE[name]:
        raise ValueError(f"Unexpected original: {name}")
    assert set(patterns)|set(ALIASES)==set(ALPHABET)
    assert not set(patterns)&set(ALIASES)
    font = TTFont(io.BytesIO(old),recalcTimestamp=False)
    original = TTFont(io.BytesIO(old))
    cmap = font.getBestCmap().copy()
    mapping = {}
    for c in ALPHABET:
        if c in ALIASES:
            mapping[ord(c)] = cmap[ord(ALIASES[c])]
            continue
        tail = 1 if c in "ДЦЩдцщ" else (1 if name.endswith("small") else 2) if c=="ф" else 0
        g, advance = glyph(patterns[c],tail)
        gname = "uni%04X"%ord(c)
        font["glyf"][gname] = g
        font["hmtx"][gname] = (advance,0)
        mapping[ord(c)] = gname
    font.setGlyphOrder(font["glyf"].glyphOrder)
    for table in font["cmap"].tables:
        if table.isUnicode():
            table.cmap.update(mapping)
    font["OS/2"].ulUnicodeRange1 |= 1<<9
    font["OS/2"].ulCodePageRange1 |= 1<<2
    buffer = io.BytesIO()
    font.save(buffer)
    output = assemble(old,buffer.getvalue())
    result = TTFont(io.BytesIO(output))
    cm = result.getBestCmap()
    assert all(ord(c) in cm for c in ALPHABET)
    assert all(cm[k]==v for k,v in original.getBestCmap().items())
    assert all(result["hmtx"][g]==original["hmtx"][g] for g in original.getGlyphOrder())
    assert all(result["glyf"][g].getCoordinates(result["glyf"])==original["glyf"][g].getCoordinates(original["glyf"]) for g in original.getGlyphOrder())
    encoded = delta(old,output)
    assert apply(old,encoded)==output
    return {"source":digest(old),"output":digest(output),"delta":encoded}

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fonts",type=Path)
    args = parser.parse_args()
    result = json.loads(TARGET.read_text(encoding="utf-8")) if TARGET.exists() else {}
    for name, patterns in designs().items():
        result[name] = generate(name,(args.fonts/(name+".ttf")).read_bytes(),patterns)
        print(name,result[name]["output"])
    TARGET.write_text(json.dumps(result,ensure_ascii=False,indent=2)+"\n",encoding="utf-8")

if __name__ == "__main__":
    main()

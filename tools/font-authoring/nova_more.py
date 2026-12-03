import io, json, struct, hashlib, base64, zlib, argparse
from collections import defaultdict
from pathlib import Path
from fontTools.ttLib import TTFont
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.pens.transformPen import TransformPen
from shapely.geometry import LineString, Polygon
from shapely.ops import unary_union
from shapely.geometry.polygon import orient
ROOT = None
OUT = None
SOURCES = {
    'power clear': '988656ada9c4396345eb95ad2a231f2dd49d0d9ea9d0500e0ef069da47da0cde',
    'power clear bold': 'd6ebd33b2b35b2073a5e265610a0e6f0549a0f8d3fa5f002a557ba2228c56845',
    'forced square': '2e027ba6b97588d9a3e433fba26ce8de9bb2914b166bedb4b857692f06e53ebb',
    'blok': '101efb8d6e1210ea68aab782bd48b90eb2765c0fbc932905fa747079cebf7af1',
}

def read_original(root, name):
 matches=[p for p in root.iterdir() if p.is_file() and p.name.lower()==name+'.ttf']
 if len(matches)!=1: raise ValueError(f'Expected one original: {name}')
 data=matches[0].read_bytes()
 if digest(data)!=SOURCES[name]: raise ValueError(f'Unexpected original font: {name}')
 return data

ALPHABET='АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯабвгдеёжзийклмнопрстуфхцчшщъыьэюя'
ALIASES=dict(zip('АВЕКМНОРСТХаеорсхуЁё','ABEKMHOPCTXaeopcxyËë'))
CLEAR='''Б #####/#..../#..../#..../####./#...#/#...#/#...#/####.
Г #####/#..../#..../#..../#..../#..../#..../#..../#....
Д ..##./.#.#./.#.#./.#.#./.#.#./.#.#./.#.#./.#.#./#####/#...#
Ж #.#.#/#.#.#/#.#.#/.###./..#../.###./#.#.#/#.#.#/#.#.#
З .###./#...#/....#/....#/..##./....#/....#/#...#/.###.
И #...#/#...#/#..##/#..##/#.#.#/##..#/##..#/#...#/#...#
Й .#.#./..#../...../#...#/#...#/#..##/#..##/#.#.#/##..#/##..#/#...#/#...#
Л ..###/.#..#/.#..#/.#..#/.#..#/.#..#/.#..#/.#..#/#...#
П #####/#...#/#...#/#...#/#...#/#...#/#...#/#...#/#...#
У #...#/#...#/#...#/.#.#./.#.#./..#../..#../.#.../#....
Ф ..#../.###./#.#.#/#.#.#/#.#.#/#.#.#/.###./..#../..#..
Ц #...#/#...#/#...#/#...#/#...#/#...#/#...#/#...#/######/.....#
Ч #...#/#...#/#...#/#...#/.####/....#/....#/....#/....#
Ш #.#.#/#.#.#/#.#.#/#.#.#/#.#.#/#.#.#/#.#.#/#.#.#/#####
Щ #.#.#/#.#.#/#.#.#/#.#.#/#.#.#/#.#.#/#.#.#/#.#.#/######/.....#
Ъ ##.../.#.../.#.../.#.../.###./.#..#/.#..#/.#..#/.###.
Ы #....#/#....#/#....#/#....#/###..#/#..#.#/#..#.#/#..#.#/###..#
Ь #..../#..../#..../#..../####./#...#/#...#/#...#/####.
Э .###./#...#/....#/....#/.####/....#/....#/#...#/.###.
Ю #..###./#.#...#/#.#...#/#.#...#/###...#/#.#...#/#.#...#/#.#...#/#..###.
Я .####/#...#/#...#/#...#/.####/..#.#/.#..#/.#..#/#...#
б .####/#..../####./#...#/#...#/#...#/#...#/.###.
в ####./#...#/####./#...#/#...#/####.
г #####/#..../#..../#..../#..../#....
д ..##./.#.#./.#.#./.#.#./.#.#./#####/#...#
ж #.#.#/#.#.#/.###./.###./#.#.#/#.#.#
з .###./#...#/..##./....#/#...#/.###.
и #...#/#..##/#..##/#.#.#/##..#/#...#
й .#.#./..#../...../#...#/#..##/#..##/#.#.#/##..#/#...#
к #...#/#..#./###../#..#./#...#/#...#
л ..###/.#..#/.#..#/.#..#/.#..#/#...#
м #...#/##.##/#.#.#/#.#.#/#...#/#...#
н #...#/#...#/#####/#...#/#...#/#...#
п #####/#...#/#...#/#...#/#...#/#...#
т #####/..#../..#../..#../..#../..#..
ф ..#../..#../.###./#.#.#/#.#.#/#.#.#/#.#.#/.###./..#../..#..
ц #...#/#...#/#...#/#...#/#...#/######/.....#
ч #...#/#...#/#...#/.####/....#/....#
ш #.#.#/#.#.#/#.#.#/#.#.#/#.#.#/#####
щ #.#.#/#.#.#/#.#.#/#.#.#/#.#.#/######/.....#
ъ ##.../.#.../.###./.#..#/.#..#/.###.
ы #....#/#....#/###..#/#..#.#/#..#.#/###..#
ь #..../#..../####./#...#/#...#/####.
э .###./#...#/..###/....#/#...#/.###.
ю #..###./#.#...#/###...#/#.#...#/#.#...#/#..###.
я .####/#...#/.####/..#.#/.#..#/#...#'''
BOLD='''Б ######/######/##..../##..../#####./######/##..##/######/#####.
Г ######/######/##..../##..../##..../##..../##..../##..../##....
Д ..####./.#####./.##.##./.##.##./.##.##./.##.##./.##.##./#######/#######/##...##
Ж ##.#.##/##.#.##/.#####./..###../..###../.#####./##.#.##/##.#.##/##.#.##
З .####./######/....##/....##/..###./....##/....##/######/.####.
И ##..##/##..##/##.###/##.###/######/###.##/###.##/##..##/##..##
Й .#..#./..##../....../##..##/##..##/##.###/##.###/######/###.##/###.##/##..##/##..##
Л ..####/.#####/.##.##/.##.##/.##.##/.##.##/.##.##/###.##/##..##
П ######/######/##..##/##..##/##..##/##..##/##..##/##..##/##..##
У ##..##/##..##/##..##/.####./.####./..##../..##../.##.../###...
Ф ...##.../.######./########/##.##.##/##.##.##/##.##.##/########/.######./...##...
Ц ##..##./##..##./##..##./##..##./##..##./##..##./##..##./#######/#######/.....##
Ч ##..##/##..##/##..##/##..##/######/.#####/....##/....##/....##
Ш ##.##.##/##.##.##/##.##.##/##.##.##/##.##.##/##.##.##/##.##.##/########/########
Щ ##.##.##./##.##.##./##.##.##./##.##.##./##.##.##./##.##.##./##.##.##./#########/#########/.......##
Ъ ###.../.##.../.##.../.##.../.####./.#####/.##.##/.#####/.####.
Ы ##...##/##...##/##...##/##...##/####.##/#####.##/##.##.##/#####.##/####..##
Ь ##..../##..../##..../##..../#####./######/##..##/######/#####.
Э .####./######/....##/....##/..####/....##/....##/######/.####.
Ю ##.####./##.#####/##.##.##/##.##.##/#####.##/##.##.##/##.##.##/##.#####/##.####.
Я .#####/######/##..##/##..##/######/.#####/..####/.##.##/##..##
б ..####/.#####/##..../#####./######/##..##/##..##/######/.####.
в #####./######/#####./##..##/######/#####.
г ######/######/##..../##..../##..../##....
д ..####./.##.##./.##.##./.##.##./#######/#######/##...##
ж ##.#.##/.#####./..###../..###../.#####./##.#.##
з .####./######/..###./....##/######/.####.
и ##..##/##.###/######/###.##/##..##/##..##
й .#..#./..##../....../##..##/##.###/######/###.##/##..##/##..##
к ##..##/##.###/#####./####../#####./##.###
л ..####/.##.##/.##.##/.##.##/###.##/##..##
м ##..##/######/######/##..##/##..##/##..##
н ##..##/##..##/######/######/##..##/##..##
п ######/######/##..##/##..##/##..##/##..##
т ######/######/..##../..##../..##../..##..
ф ...##.../...##.../.######./########/##.##.##/##.##.##/########/.######./...##../...##...
ц ##..##./##..##./##..##./##..##./#######/#######/.....##
ч ##..##/##..##/######/.#####/....##/....##
ш ##.##.##/##.##.##/##.##.##/##.##.##/########/########
щ ##.##.##./##.##.##./##.##.##./##.##.##./#########/#########/.......##
ъ ###.../.##.../.####./.#####/.##.##/.####.
ы ##....##/##....##/####..##/#####.##/##.##.##/####..##
ь ##..../##..../#####./######/##..##/#####.
э .####./######/..####/....##/######/.####.
ю ##.####./##.#####/#####.##/##.##.##/##.#####/##.####.
я .#####/######/.#####/..####/.##.##/##..##'''
SQUARE='''Б #####/#..../####./#...#/####.
Г #####/#..../#..../#..../#....
Д .###./.#.#./.#.#./.#.#./#####/#...#
Ж #.#.#/#.#.#/.###./#.#.#/#.#.#
З ####./....#/.###./....#/####.
И #...#/#..##/#.#.#/##..#/#...#
Й .#.#./..#../#...#/#..##/#.#.#/##..#/#...#
Л .####/.#..#/.#..#/.#..#/#...#
П #####/#...#/#...#/#...#/#...#
У #...#/#...#/.####/....#/####.
Ф ..#../#####/#.#.#/#####/..#..
Ц #...#/#...#/#...#/#...#/######/.....#
Ч #...#/#...#/#####/....#/....#
Ш #.#.#/#.#.#/#.#.#/#.#.#/#####
Щ #.#.#/#.#.#/#.#.#/#.#.#/######/.....#
Ъ ##.../.#.../.####/.#..#/.####
Ы #....#/#....#/###..#/#..#.#/###..#
Ь #..../#..../#####/#...#/#####
Э ####./....#/.####/....#/####.
Ю #.####/#.#..#/###..#/#.#..#/#.####
Я #####/#...#/#####/..#.#/.#..#
б ####/#.../####/#..#/####
в ###./#.##/###./####
г ####/#.../#.../#...
д .##./.#.#/.#.#/#####/#...#
ж #.#.#/.###./.###./#.#.#
з ###./...#/.###/###.
и #..#/#.##/##.#/#..#
й #..#/ .##./#..#/#.##/##.#/#..#
к #..#/#.#./##../#..#
л .###/.#.#/.#.#/#..#
м #...#/##.##/#.#.#/#...#
н #..#/####/#..#/#..#
п ####/#..#/#..#/#..#
т #####/..#../..#../..#..
ф ..#../#####/#.#.#/#####/..#../..#..
ц #..#/#..#/#..#/#####/....#
ч #..#/####/...#/...#
ш #.#.#/#.#.#/#.#.#/#####
щ #.#.#/#.#.#/#.#.#/######/.....#
ъ ##.../.###./.#..#/.###.
ы #....#/###..#/#..#.#/###..#
ь #.../####/#..#/####
э ###./.###/...#/###.
ю #.###/###.#/#.#.#/#.###
я ####/#..#/####/#..#'''.replace('/ .','/.')
def parse(s):return dict(l.split(maxsplit=1) for l in s.splitlines())

def pixel_glyph(pat,pix,tail,adjust):
 rows=pat.split('/');w=max(map(len,rows));h=len(rows);pen=TTGlyphPen(None)
 # Union pixel cells, no overlapping contours. Preserve sharp orthogonal edges.
 from shapely.geometry import box
 shapes=[box(x*pix,(h-tail-y-1)*pix,(x+1)*pix,(h-tail-y)*pix) for y,row in enumerate(rows) for x,c in enumerate(row) if c=='#']
 draw_poly(pen,unary_union(shapes))
 return pen.glyph(),(w+1)*pix+adjust,0

def draw_poly(pen,shape):
 for p in (shape.geoms if shape.geom_type=='MultiPolygon' else [shape]):
  p=orient(p,sign=-1)
  for ring in [p.exterior,*p.interiors]:
   coords=[(round(x),round(y)) for x,y in list(ring.coords)[:-1]]
   pen.moveTo(coords[0]); [pen.lineTo(pt) for pt in coords[1:]];pen.closePath()

def digest(data):return hashlib.sha256(data).hexdigest()
def checksum(data):
 data+=b'\0'*(-len(data)%4);return sum(struct.unpack('>'+str(len(data)//4)+'I',data))&0xffffffff

def assemble(old,new):
 a,b=TTFont(io.BytesIO(old)),TTFont(io.BytesIO(new));tables={k:b.reader[k] for k in b.reader.keys()}
 n=a['maxp'].numGlyphs;ao,bo=list(a['loca'].locations),list(b['loca'].locations);g=a.reader['glyf'][:ao[-1]];app=b.reader['glyf'][bo[n]:bo[-1]]; offsets=ao+[len(g)+x-bo[n] for x in bo[n+1:]]
 long=any(x%2 for x in offsets) or offsets[-1]>=131072
 tables['glyf']=g+app;tables['loca']=struct.pack('>'+('I' if long else 'H')*len(offsets),*[x if long else x//2 for x in offsets]);head=bytearray(tables['head']);head[8:12]=b'\0'*4;head[50:52]=struct.pack('>h',int(long));tables['head']=bytes(head)
 n=len(tables);p=2**(n.bit_length()-1);hdr=struct.pack('>IHHHH',0x10000,n,p*16,p.bit_length()-1,n*16-p*16);directory,body=bytearray(),bytearray();hp=0
 for tag,data in sorted(tables.items()):
  off=12+n*16+len(body);directory+=struct.pack('>4sIII',tag.encode(),checksum(data),off,len(data));body+=data+b'\0'*(-len(data)%4)
  if tag=='head':hp=off
 out=bytearray(hdr+directory+body);struct.pack_into('>I',out,hp+8,(0xB1B0AFBA-checksum(out))&0xffffffff);assert checksum(out)==0xB1B0AFBA;return bytes(out)

def delta(old,new):
 idx=defaultdict(list)
 for a in range(len(old)-11):idx[old[a:a+12]].append(a)
 ops=bytearray();pos=lit=0
 while pos<len(new):
  best=(0,0)
  for a in idx.get(new[pos:pos+12],[])[:32]:
   n=12
   while pos+n<len(new) and a+n<len(old) and old[a+n]==new[pos+n]:n+=1
   if n>best[1]:best=a,n
  a,n=best
  if n>=12:
   if pos>lit:ops+=b'\1'+struct.pack('<I',pos-lit)+new[lit:pos]
   ops+=b'\0'+struct.pack('<II',a,n);pos+=n;lit=pos
  else:pos+=1
 if pos>lit:ops+=b'\1'+struct.pack('<I',pos-lit)+new[lit:pos]
 return base64.b64encode(zlib.compress(ops,9)).decode()

def apply(old,enc):
 b=zlib.decompress(base64.b64decode(enc));out=bytearray();i=0
 while i<len(b):
  t=b[i];i+=1
  if t==0:a,n=struct.unpack_from('<II',b,i);i+=8;out+=old[a:a+n]
  elif t==1:n,=struct.unpack_from('<I',b,i);i+=4;out+=b[i:i+n];i+=n
  else:raise ValueError(t)
 return bytes(out)

def generate(name,patterns,pix,adjust):
 old=read_original(ROOT,name);f=TTFont(io.BytesIO(old),recalcTimestamp=False);orig=TTFont(io.BytesIO(old));cmap=f.getBestCmap();mp={};
 assert set(patterns)|set(ALIASES)==set(ALPHABET),(name,set(ALPHABET)-set(patterns)-set(ALIASES))
 for ch in ALPHABET:
  if ord(ch) in cmap:continue
  if ch in ALIASES and ord(ALIASES[ch]) in cmap:mp[ord(ch)]=cmap[ord(ALIASES[ch])];continue
  g,adv,lsb=pixel_glyph(patterns[ch],pix,1 if ch in 'ДЦЩдцщ' else 2 if ch=='ф' else 0,adjust)
  gn='uni%04X'%ord(ch);f['glyf'][gn]=g;f['hmtx'][gn]=(adv,lsb);mp[ord(ch)]=gn
 f.setGlyphOrder(f['glyf'].glyphOrder)
 for t in f['cmap'].tables:
  if t.isUnicode():t.cmap.update(mp)
 f['OS/2'].ulUnicodeRange1|=1<<9
 if hasattr(f['OS/2'],'ulCodePageRange1'):f['OS/2'].ulCodePageRange1|=1<<2
 # Extend per-glyph legacy device metrics for new unhinted glyphs.
 for tag in ('LTSH','hdmx'):
  if tag=='LTSH' and tag in f:
   for gn in mp.values():f[tag].yPels.setdefault(gn,0)
  if tag=='hdmx' and tag in f:
   for ppem, widths in list(f[tag].hdmx.items()):
    widths={gn:widths[gn] for gn in orig.getGlyphOrder()}
    for gn in mp.values():widths.setdefault(gn,round(f['hmtx'][gn][0]*ppem/f['head'].unitsPerEm))
    f[tag].hdmx[ppem]=widths
 buf=io.BytesIO();f.save(buf);out=assemble(old,buf.getvalue());verify(name,old,out,orig)

def verify(name,old,out,orig):
 assert digest(old)==SOURCES[name]
 result=TTFont(io.BytesIO(out));cm=result.getBestCmap();assert all(ord(c) in cm for c in ALPHABET);assert all(cm[k]==v for k,v in orig.getBestCmap().items());assert all(result['hmtx'][g]==orig['hmtx'][g] for g in orig.getGlyphOrder());assert all(result['glyf'][g].getCoordinates(result['glyf'])==orig['glyf'][g].getCoordinates(orig['glyf']) for g in orig.getGlyphOrder());assert all(getattr(result['hhea'],k)==getattr(orig['hhea'],k) for k in ('ascent','descent','lineGap'));assert result['head'].unitsPerEm==orig['head'].unitsPerEm
 assert orig.reader["glyf"][:orig["loca"].locations[-1]] == result.reader["glyf"][:result["loca"].locations[len(orig.getGlyphOrder())]]
 if "hdmx" in orig:
  assert all(orig["hdmx"].hdmx[p][g] == result["hdmx"].hdmx[p][g] for p in orig["hdmx"].hdmx for g in orig.getGlyphOrder())
 if "LTSH" in orig:
  assert all(orig["LTSH"].yPels[g]==result["LTSH"].yPels[g] for g in orig.getGlyphOrder())
 enc=delta(old,out);assert apply(old,enc)==out
 recipe={'source':digest(old),'output':digest(out),'delta':enc};(OUT/(name+'.json')).write_text(json.dumps(recipe));print(name,len(out),len(enc),recipe['output'])

def main():
 global ROOT,OUT
 from tempfile import TemporaryDirectory
 import nova_blok, nova_square
 parser=argparse.ArgumentParser(description="Generate four hash-locked Cyrillic font deltas from an original local Nova V3.1 Fonts folder.")
 parser.add_argument("fonts",type=Path)
 parser.add_argument("--output",type=Path,default=Path(__file__).resolve().parents[2]/"crates/nova-core/src/additional_font_recipes.json")
 args=parser.parse_args()
 ROOT=args.fonts
 with TemporaryDirectory() as tmp:
  OUT=Path(tmp)
  for module in (nova_blok,nova_square):
   module.ROOT=ROOT
   module.OUT=OUT
  # verify() reads OUT from this module, including for the two imported modules.
  generate('power clear',parse(CLEAR),64,-2)
  generate('power clear bold',parse(BOLD),64,-2)
  nova_square.main()
  nova_blok.main()
  recipes={name:json.loads((OUT/(name+'.json')).read_text()) for name in SOURCES}
  args.output.write_text(json.dumps(recipes,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')

if __name__=='__main__':
 # Module identity must be shared with the helper modules.
 import sys
 sys.modules['nova_more']=sys.modules[__name__]
 main()

from nova_more import *
# Forced Square's cap and lowercase strokes are ~104 units wide. Match its
# straight-sided outlines; diagonal strokes are actual diagonals, not staircases.
# All coordinates are on an abstract 5x5 cap / 4x4 x-height grid.
VECTORS={
 'Ж':(6,[(.95,[(.5,.5),(2.9,2.5),(.5,4.5)]),(.98,[(3,.5),(3,4.5)]),(.95,[(5.5,.5),(3.1,2.5),(5.5,4.5)])]),
 'И':(5,[(1,[(.5,.5),(.5,4.5)]),(1,[(4.5,.5),(4.5,4.5)]),(1,[(.5,.5),(4.5,4.5)])]),
 'Й':(5,[(1,[(.5,.5),(.5,4.5)]),(1,[(4.5,.5),(4.5,4.5)]),(1,[(.5,.5),(4.5,4.5)]),(.65,[(1.1,6.15),(1.9,5.55),(3.1,5.55),(3.9,6.15)])]),
 'Л':(5,[(1,[(.5,.5),(2.3,4.5),(4.5,4.5),(4.5,.5)])]),
 'Я':(5,[(1,[(4.5,.5),(4.5,4.5),(.5,4.5),(.5,2.5),(4.5,2.5)]),(1,[(.5,.5),(2.5,2.5)])]),
 'ж':(5.5,[(.95,[(.5,.5),(2.7,2),(.5,3.5)]),(.95,[(2.75,.5),(2.75,3.5)]),(.95,[(5,.5),(2.8,2),(5,3.5)])]),
 'и':(4,[(1,[(.5,.5),(.5,3.5)]),(1,[(3.5,.5),(3.5,3.5)]),(1,[(.5,.5),(3.5,3.5)])]),
 'й':(4,[(1,[(.5,.5),(.5,3.5)]),(1,[(3.5,.5),(3.5,3.5)]),(1,[(.5,.5),(3.5,3.5)]),(.65,[(.8,5.1),(1.4,4.55),(2.6,4.55),(3.2,5.1)])]),
 'к':(4,[(1,[(.5,.5),(.5,3.5)]),(1,[(3.5,.5),(.5,2),(3.5,3.5)])]),
 'л':(4,[(1,[(.5,.5),(1.9,3.5),(3.5,3.5),(3.5,.5)])]),
 'м':(5,[(1,[(.5,.5),(.5,3.5),(2.5,1.8),(4.5,3.5),(4.5,.5)])]),
 'я':(4,[(.9,[(3.5,.5),(3.5,3.5),(.5,3.5),(.5,2),(3.5,2)]),(.9,[(.5,.5),(2.2,2)])]),
}
def vec_glyph(width,strokes):
 from shapely.affinity import scale,translate
 from shapely.geometry import box
 geom=unary_union([LineString(pts).buffer(th/2,cap_style=3,join_style=2,mitre_limit=2) for th,pts in strokes]);geom=geom.intersection(box(0,0,width,8));geom=scale(geom,xfact=104,yfact=104,origin=(0,0));pen=TTGlyphPen(None);draw_poly(pen,geom);g=pen.glyph();g.recalcBounds(None);return g,round((width+1)*104),g.xMin

def main():
 name='forced square';old=read_original(ROOT,name);f=TTFont(io.BytesIO(old),recalcTimestamp=False);orig=TTFont(io.BytesIO(old));cmap=f.getBestCmap();mp={};patterns=parse(SQUARE)
 for c in ALPHABET:
  if c in ALIASES:mp[ord(c)]=cmap[ord(ALIASES[c])];continue
  if c in VECTORS:g,adv,lsb=vec_glyph(*VECTORS[c])
  else:g,adv,lsb=pixel_glyph(patterns[c],104,1 if c in 'ДЦЩдцщ' else 1 if c=='ф' else 0,0)
  gn='uni%04X'%ord(c);f['glyf'][gn]=g;f['hmtx'][gn]=(adv,lsb);mp[ord(c)]=gn
 f.setGlyphOrder(f['glyf'].glyphOrder)
 for t in f['cmap'].tables:
  if t.isUnicode():t.cmap.update(mp)
 f['OS/2'].ulUnicodeRange1|=1<<9
 if hasattr(f['OS/2'],'ulCodePageRange1'):f['OS/2'].ulCodePageRange1|=1<<2
 for gn in mp.values():f['LTSH'].yPels.setdefault(gn,0)
 for ppem,widths in list(f['hdmx'].hdmx.items()):
  widths={gn:widths[gn] for gn in orig.getGlyphOrder()}
  for gn in mp.values():widths.setdefault(gn,round(f['hmtx'][gn][0]*ppem/f['head'].unitsPerEm))
  f['hdmx'].hdmx[ppem]=widths
 buf=io.BytesIO();f.save(buf);out=assemble(old,buf.getvalue());verify(name,old,out,orig)
if __name__=='__main__':main()

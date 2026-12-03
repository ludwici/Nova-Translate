from nova_more import *
import random
from shapely.geometry import LineString, Polygon, box
from fontTools.pens.recordingPen import DecomposingRecordingPen
# Coordinates in a normalized cap-height=100, x-height=80 grid. A stroke is a
# centerline; widths are tuned per stroke and roughened to match the chunky face.
# Coordinates run from baseline upward, minus values are descenders.
# All cap and lowercase skeletons below are independently editable.
STROKES={
 'Б':(65,[(20,[(14,12),(13,91),(54,91)]),(19,[(14,50),(42,50),(53,40),(53,21),(43,10),(14,10)])]),
 'Г':(56,[(21,[(14,10),(14,91),(49,91)])]),
 'Д':(78,[(19,[(18,11),(26,38),(29,91),(60,91),(60,11)]),(19,[(8,-12),(8,11),(70,11),(70,-12)])]),
 'Ж':(89,[(20,[(44,10),(44,91)]),(18,[(10,91),(42,51),(10,10)]),(18,[(79,91),(46,51),(79,10)])]),
 'З':(59,[(19,[(11,85),(24,91),(43,87),(49,73),(44,60),(28,51),(46,41),(50,24),(43,12),(25,9),(10,16)])]),
 'Л':(64,[(21,[(9,10),(21,40),(24,91),(53,91),(53,10)])]),
 'У':(61,[(20,[(10,91),(30,46),(48,91)]),(20,[(48,91),(34,36),(22,11),(11,10)])]),
 'Ф':(81,[(19,[(40,10),(40,91)]),(18,[(39,76),(19,75),(10,60),(10,40),(20,26),(39,26),(61,26),(71,40),(71,60),(61,75),(39,76)])]),
 'Ц':(71,[(20,[(14,91),(14,10),(53,10),(53,91)]),(18,[(53,10),(64,10),(64,-16)])]),
 'Ч':(65,[(21,[(14,91),(14,59),(22,48),(51,48)]),(21,[(51,91),(51,10)])]),
 'Ш':(83,[(20,[(13,91),(13,10),(70,10),(70,91)]),(20,[(42,91),(42,10)])]),
 'Щ':(94,[(20,[(13,91),(13,10),(70,10),(70,91)]),(20,[(42,91),(42,10)]),(18,[(70,10),(86,10),(86,-16)])]),
 'Ъ':(68,[(19,[(8,91),(22,91),(22,10)]),(20,[(22,51),(49,51),(57,42),(57,20),(48,10),(22,10)])]),
 'Ы':(83,[(20,[(14,91),(14,10),(39,10),(48,20),(48,42),(39,51),(14,51)]),(20,[(70,91),(70,10)])]),
 'Ь':(61,[(20,[(14,91),(14,10),(40,10),(50,21),(50,41),(41,51),(14,51)])]),
 'Э':(61,[(19,[(10,82),(23,91),(42,89),(50,76),(50,24),(42,11),(22,9),(10,17)]),(18,[(24,51),(50,51)])]),
 'Ю':(90,[(20,[(14,91),(14,10)]),(18,[(14,51),(38,51)]),(20,[(51,91),(67,91),(77,79),(77,22),(67,10),(51,10),(39,22),(39,79),(51,91)])]),
 'б':(59,[(19,[(48,92),(29,90),(14,76),(12,22),(22,10),(38,10),(48,22),(48,50),(38,62),(14,62)])]),
 'в':(57,[(19,[(13,10),(13,69),(35,69),(44,60),(44,48),(33,40),(13,40),(35,40),(46,30),(46,20),(37,10),(13,10)])]),
 'г':(48,[(20,[(13,10),(13,69),(40,69)])]),
 'д':(69,[(18,[(17,10),(24,34),(26,69),(52,69),(52,10)]),(18,[(7,-12),(7,10),(62,10),(62,-12)])]),
 'ж':(81,[(19,[(40,10),(40,69)]),(17,[(10,69),(38,39),(10,10)]),(17,[(71,69),(42,39),(71,10)])]),
 'з':(52,[(18,[(9,64),(23,70),(38,65),(42,52),(29,40),(42,28),(39,16),(23,10),(9,15)])]),
 'к':(57,[(20,[(13,10),(13,69)]),(18,[(45,69),(15,38),(47,10)])]),
 'л':(60,[(20,[(9,10),(20,34),(22,69),(48,69),(48,10)])]),
 'м':(69,[(20,[(13,10),(13,69),(34,36),(56,69),(56,10)])]),
 'н':(59,[(20,[(13,10),(13,69)]),(20,[(46,10),(46,69)]),(18,[(13,40),(46,40)])]),
 'т':(57,[(19,[(8,69),(49,69)]),(20,[(28,69),(28,10)])]),
 'ф':(76,[(18,[(38,-20),(38,92)]),(18,[(38,69),(20,68),(10,56),(10,22),(20,10),(38,10),(56,10),(66,22),(66,56),(56,68),(38,69)])]),
 'ц':(68,[(20,[(13,69),(13,10),(48,10),(48,69)]),(18,[(48,10),(60,10),(60,-14)])]),
 'ч':(59,[(20,[(13,69),(13,43),(23,35),(46,35)]),(20,[(46,69),(46,10)])]),
 'ш':(79,[(19,[(13,69),(13,10),(66,10),(66,69)]),(19,[(39,69),(39,10)])]),
 'щ':(90,[(19,[(13,69),(13,10),(66,10),(66,69)]),(19,[(39,69),(39,10)]),(18,[(66,10),(82,10),(82,-14)])]),
 'ъ':(63,[(18,[(8,69),(21,69),(21,10)]),(19,[(21,40),(43,40),(52,33),(52,17),(43,10),(21,10)])]),
 'ы':(79,[(19,[(13,69),(13,10),(37,10),(46,19),(46,33),(37,40),(13,40)]),(20,[(66,69),(66,10)])]),
 'ь':(56,[(19,[(13,69),(13,10),(36,10),(45,19),(45,33),(36,40),(13,40)])]),
 'э':(55,[(18,[(9,64),(23,70),(39,64),(45,52),(45,23),(39,12),(23,10),(9,16)]),(17,[(22,40),(45,40)])]),
 'ю':(85,[(19,[(13,69),(13,10)]),(17,[(13,40),(36,40)]),(19,[(47,69),(62,69),(73,58),(73,22),(62,10),(47,10),(36,22),(36,58),(47,69)])]),
 'я':(58,[(19,[(45,10),(45,69),(24,69),(14,63),(12,52),(20,41),(45,41)]),(18,[(26,41),(11,10)])]),
}
# Existing Latin forms for mirror/rotation; they retain the original irregular outline.
TRANSFORMS={'И':('N',-1,1),'Я':('R',-1,1),'П':('U',1,-1),'и':('n',-1,1),'п':('u',1,-1)}
# For lowercase и the N form is correct, not mirror n. Scale N to x-height.
TRANSFORMS['и']=('N',-1,.80)

def geometry(c,width,strokes):
 rng=random.Random(ord(c)*187)
 shapes=[]
 for thickness,pts in strokes:
  p=LineString(pts).buffer(thickness/2,cap_style=2,join_style=2,mitre_limit=2)
  shapes.append(p)
 shape=unary_union(shapes)
 # Roughen vertices moderately, without losing the readable letter silhouette.
 def rough_ring(r):
  return [(x+rng.uniform(-1.0,1.0),y+rng.uniform(-1.0,1.0)) for x,y in list(r.coords)[:-1]]
 polys=[]
 for p in (shape.geoms if shape.geom_type=='MultiPolygon' else [shape]):
  polys.append(Polygon(rough_ring(p.exterior),[rough_ring(r) for r in p.interiors]).buffer(0))
 shape=unary_union(polys)
 from shapely.affinity import scale
 shape=scale(shape,xfact=14.5,yfact=14.5,origin=(0,0))
 pen=TTGlyphPen(None);draw_poly(pen,shape)
 g=pen.glyph();g.recalcBounds(None)
 return g,round((width+4)*14.5),g.xMin

def transform_glyph(f,source,sx,sy,accent=None):
 cmap=f.getBestCmap();gn=cmap[ord(source)];g=f['glyf'][gn];adv,lsb=f['hmtx'][gn];pen=TTGlyphPen(None);gs=f.getGlyphSet();rec=DecomposingRecordingPen(gs);gs[gn].draw(rec)
 # Keep the mirrored glyph's original bounding box and side bearings.
 tx=(g.xMin+g.xMax) if sx<0 else 0;ty=(g.yMin+g.yMax) if sy<0 else 0
 if accent:sy *= .79
 rec.replay(TransformPen(pen,(sx,0,0,sy,tx,ty)))
 if accent:
  # Two dots or a short, chunky breve within the original cap-height.
  center=(g.xMin+g.xMax)/2; y=1350 if source.isupper() else 1195
  if accent=='diaeresis':
   for x in [center-175,center+175]:
    pen.moveTo((round(x-90),y-80));pen.lineTo((round(x-100),y+90));pen.lineTo((round(x+85),y+100));pen.lineTo((round(x+90),y-75));pen.closePath()
  else:
   poly=Polygon([(center-220,y+100),(center-90,y+90),(center-65,y-5),(center+65,y-5),(center+90,y+90),(center+220,y+100),(center+145,y-125),(center-145,y-120)])
   draw_poly(pen,poly)
 out=pen.glyph();out.recalcBounds(None);return out,adv,out.xMin

def main():
 name='blok';old=read_original(ROOT,name);f=TTFont(io.BytesIO(old),recalcTimestamp=False);orig=TTFont(io.BytesIO(old));cmap=f.getBestCmap();mp={}
 for c in ALPHABET:
  if c in ALIASES and ord(ALIASES[c]) in cmap:mp[ord(c)]=cmap[ord(ALIASES[c])];continue
  if c in 'Ёё':g,adv,lsb=transform_glyph(orig,'E' if c=='Ё' else 'e',1,1,'diaeresis')
  elif c in 'Йй':g,adv,lsb=transform_glyph(orig,'N',-1,1 if c=='Й' else .8,'breve')
  elif c in TRANSFORMS:g,adv,lsb=transform_glyph(orig,*TRANSFORMS[c])
  else:g,adv,lsb=geometry(c,*STROKES[c])
  gn='uni%04X'%ord(c);f['glyf'][gn]=g;f['hmtx'][gn]=(adv,lsb);mp[ord(c)]=gn
 f.setGlyphOrder(f['glyf'].glyphOrder)
 for t in f['cmap'].tables:
  if t.isUnicode():t.cmap.update(mp)
 f['OS/2'].ulUnicodeRange1|=1<<9
 if hasattr(f['OS/2'],'ulCodePageRange1'):f['OS/2'].ulCodePageRange1|=1<<2
 buf=io.BytesIO();f.save(buf);out=assemble(old,buf.getvalue());verify(name,old,out,orig)
if __name__=='__main__':main()

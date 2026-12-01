import { mkdirSync, writeFileSync } from 'node:fs';
// Generate a minimal 32-bit 32x32 ICO at build time, without binary assets.
const w=32,h=32,maskSize=4*h,pixels=w*h*4;
const ico=Buffer.alloc(22+40+pixels+maskSize);
ico.writeUInt16LE(1,2);ico.writeUInt16LE(1,4);ico[6]=w;ico[7]=h;
ico.writeUInt16LE(1,10);ico.writeUInt16LE(32,12);ico.writeUInt32LE(40+pixels+maskSize,14);ico.writeUInt32LE(22,18);
ico.writeUInt32LE(40,22);ico.writeInt32LE(w,26);ico.writeInt32LE(h*2,30);
ico.writeUInt16LE(1,34);ico.writeUInt16LE(32,36);ico.writeUInt32LE(pixels+maskSize,42);
for(let y=0;y<h;y++)for(let x=0;x<w;x++){const i=62+(y*w+x)*4;const ink=(x>5&&x<10)||(x>21&&x<26)||Math.abs(x+y-31)<3;ico[i]=ink?255:130;ico[i+1]=ink?255:80;ico[i+2]=ink?255:48;ico[i+3]=255;}
mkdirSync('src-tauri/icons',{recursive:true});writeFileSync('src-tauri/icons/icon.ico',ico);

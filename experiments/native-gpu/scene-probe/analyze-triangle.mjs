// Diagnostic CPU estimate for one known fixture/pixel. Not a software renderer:
// it assumes one opaque triangle, no border/clamp, LOD 0 and full sample coverage.
// It does not simulate GPU rasterization, float rounding, MSAA or browser Canvas.
import {readFile} from 'node:fs/promises';
const [fixture='.cache/native-gpu-probe/stress-one-triangle.json',textures='.cache/native-gpu-probe/stress-one.bin',output='.cache/native-gpu-probe/scene-one-triangle.rgba']=process.argv.slice(2);
const project=JSON.parse(await readFile(fixture,'utf8')),o=project.objects?.[0],mesh=o?.artMesh;
if(project.objects.length!==1||o.id!=='detail_18'||JSON.stringify(mesh.triangles)!==JSON.stringify([['v17','v28','v27']])||Object.keys(o.artPose).length||o.base.opacity!==1)throw Error('expected original one-face fixture');
const bytes=await readFile(textures);let cursor=0;
function u32(){if(cursor+4>bytes.length)throw Error('truncated cache');const x=bytes.readUInt32LE(cursor);cursor+=4;return x;}
function text(){const n=u32();if(n>bytes.length-cursor)throw Error('truncated cache');const result=bytes.toString('utf8',cursor,cursor+n);cursor+=n;return result;}
if(bytes.toString('ascii',0,4)!=='YTX2')throw Error('expected YTX2');cursor=4;
if(u32()!==1||text()!==o.id||text()!==o.image)throw Error('texture cache does not match fixture');
const width=u32(),height=u32();if(width!==64||height!==64||bytes.length-cursor!==width*height*4)throw Error('expected 64x64 RGBA');
const base=o.base,angle=base.rotation*Math.PI/180,kx=Math.tan(base.skewX*Math.PI/180),ky=Math.tan(base.skewY*Math.PI/180);
const cos=Math.cos(angle),sin=Math.sin(angle),a=cos*base.sizeX,b=sin*base.sizeX,c=-sin*base.sizeY,d=cos*base.sizeY;
const matrix={a:a+c*ky,b:b+d*ky,c:a*kx+c,d:b*kx+d};
const points=mesh.triangles[0].map(id=>{
 const v=mesh.vertices.find(v=>v.id===id);if(!v)throw Error('missing vertex');
 const x=v.rest.x-o.width*o.pivot.x,y=v.rest.y-o.height*o.pivot.y;
 return {x:(matrix.a*x+matrix.c*y+base.x)*256/project.canvas.width,y:(matrix.b*x+matrix.d*y+base.y)*256/project.canvas.height,u:v.uv.x,v:v.uv.y};
});
const [p,q,r]=points,x=225.5,y=31.5,den=(q.y-r.y)*(p.x-r.x)+(r.x-q.x)*(p.y-r.y);
const w0=((q.y-r.y)*(x-r.x)+(r.x-q.x)*(y-r.y))/den,w1=((r.y-p.y)*(x-r.x)+(p.x-r.x)*(y-r.y))/den,w2=1-w0-w1;
if(![w0,w1,w2].every(v=>Number.isFinite(v)&&v>0))throw Error('pixel center is not inside triangle');
const u=p.u*w0+q.u*w1+r.u*w2,v=p.v*w0+q.v*w1+r.v*w2;
function sample(u,v){
 const x=u*width-.5,y=v*height-.5,ix=Math.floor(x),iy=Math.floor(y),fx=x-ix,fy=y-iy,out=[0,0,0,0];
 if(ix<0||iy<0||ix+1>=width||iy+1>=height)throw Error('sample reaches texture border');
 for(let dy=0;dy<2;dy++)for(let dx=0;dx<2;dx++)for(let c=0;c<4;c++)out[c]+=bytes[cursor+((iy+dy)*width+ix+dx)*4+c]*(dx?fx:1-fx)*(dy?fy:1-fy);
 return out;
}
const native=await readFile(output);if(native.length!==256*256*4)throw Error('expected 256px RGBA output');
const pixel=[...native.subarray((31*256+225)*4,(31*256+225)*4+4)],estimate=sample(u,v);
console.log(JSON.stringify({pixel:[225,31],triangle:mesh.triangles[0],weights:[w0,w1,w2],uv:[u,v],texel:[u*width-.5,v*height-.5],cpuCenterRgba:estimate,nativeRgba:pixel,cpuAtUMinus001:sample(u-.001,v)},null,2));

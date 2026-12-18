import {MeshAtlas} from './meshAtlas';
import type {MeshGeometry} from './mesh';

/** Research-only renderer. Not connected to the application render path. Entries
 * are already in back-to-front order and coordinates are destination pixels.
 * Known unsupported inputs abort before touching the destination. The caller
 * must ensure there is no Canvas clip, filter or shadow (not detectable here).
 * Pixel parity is not established; do not connect this to production drawing. */
export interface BatchMesh {image:HTMLImageElement; geometry:MeshGeometry; transform:{a:number;b:number;c:number;d:number;e:number;f:number}; opacity:number}
const vertex=`#version 300 es
in vec2 p; in vec2 uv; in vec4 region; in float opacity;
uniform vec2 viewport; out vec2 tex; flat out vec4 rect; flat out float alpha;
void main(){gl_Position=vec4(p.x/viewport.x*2.0-1.0,1.0-p.y/viewport.y*2.0,0,1);tex=uv;rect=region;alpha=opacity;}`;
const fragment=`#version 300 es
precision highp float; in vec2 tex; flat in vec4 rect; flat in float alpha;
uniform sampler2D atlas; out vec4 color;
void main(){vec2 size=rect.zw;vec2 cover=clamp(tex*size+0.5,0.0,1.0)*clamp((1.0-tex)*size+0.5,0.0,1.0);vec2 coord=rect.xy+clamp(tex,0.5/size,1.0-0.5/size)*size;color=texture(atlas,coord/vec2(textureSize(atlas,0)))*cover.x*cover.y*alpha;}`;
export class ExperimentalMeshBatch {
 private canvas:HTMLCanvasElement;private gl:WebGL2RenderingContext;private program:WebGLProgram;private buffer:WebGLBuffer;private indices:WebGLBuffer;private atlas:MeshAtlas;
 private constructor(canvas:HTMLCanvasElement,gl:WebGL2RenderingContext,program:WebGLProgram,buffer:WebGLBuffer,indices:WebGLBuffer){this.canvas=canvas;this.gl=gl;this.program=program;this.buffer=buffer;this.indices=indices;this.atlas=new MeshAtlas(gl);}
 static create():ExperimentalMeshBatch|null{
  const canvas=document.createElement('canvas');const gl=canvas.getContext('webgl2',{alpha:true,premultipliedAlpha:true,antialias:true,depth:false,stencil:false,preserveDrawingBuffer:true});if(!gl)return null;
  const compile=(type:number,source:string)=>{const shader=gl.createShader(type);if(!shader)return null;gl.shaderSource(shader,source);gl.compileShader(shader);if(!gl.getShaderParameter(shader,gl.COMPILE_STATUS)){gl.deleteShader(shader);return null;}return shader;};
  const vs=compile(gl.VERTEX_SHADER,vertex),fs=compile(gl.FRAGMENT_SHADER,fragment);if(!vs||!fs)return null;
  const program=gl.createProgram(),buffer=gl.createBuffer(),indices=gl.createBuffer();if(!program||!buffer||!indices)return null;
  gl.attachShader(program,vs);gl.attachShader(program,fs);gl.linkProgram(program);gl.deleteShader(vs);gl.deleteShader(fs);if(!gl.getProgramParameter(program,gl.LINK_STATUS))return null;
  gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL,1);return new ExperimentalMeshBatch(canvas,gl,program,buffer,indices);
 }
 dispose(){const gl=this.gl;this.atlas.clear();gl.deleteBuffer(this.buffer);gl.deleteBuffer(this.indices);gl.deleteProgram(this.program);}
 draw(ctx:CanvasRenderingContext2D,entries:readonly BatchMesh[]):boolean{
  const gl=this.gl,w=ctx.canvas.width,h=ctx.canvas.height;
  if(!entries.length||!w||!h||gl.isContextLost()||w>gl.getParameter(gl.MAX_TEXTURE_SIZE)||h>gl.getParameter(gl.MAX_TEXTURE_SIZE))return false;
  // Only check the state that Canvas 2D exposes. Clip/filter/shadow require
  // caller-side eligibility checks and are not supported by this prototype.
  const t=ctx.getTransform();if(t.a!==1||t.b!==0||t.c!==0||t.d!==1||t.e!==0||t.f!==0||ctx.globalAlpha!==1||ctx.globalCompositeOperation!=='source-over')return false;
  const regions=[];let texture:WebGLTexture|undefined,vertices=0,indices=0;
  for(const entry of entries){
   const image=entry.image,g=entry.geometry;
   if(!image.complete||!image.naturalWidth||!image.naturalHeight||!Number.isFinite(entry.opacity)||entry.opacity<0||entry.opacity>1||g.targets.length!==g.uv.length||g.triangles.length%3!==0)return false;
   if(vertices+g.targets.length>65535||g.triangles.some(i=>!Number.isInteger(i)||i<0||i>=g.targets.length))return false;
   const region=this.atlas.acquire(image,image.currentSrc||image.src,image.naturalWidth,image.naturalHeight);if(!region||(texture&&texture!==region.texture))return false;
   texture=region.texture;regions.push(region);vertices+=g.targets.length;indices+=g.triangles.length;
  }
  const data=new Float32Array(vertices*9),idx=new Uint16Array(indices);let at=0,base=0,ix=0;
  for(let n=0;n<entries.length;n++){
   const {geometry:g,transform:m,opacity}=entries[n],region=regions[n];
   for(let i=0;i<g.targets.length;i++){const p=g.targets[i],uv=g.uv[i];data.set([m.a*p.x+m.c*p.y+m.e,m.b*p.x+m.d*p.y+m.f,uv.x,uv.y,region.x,region.y,region.width,region.height,opacity],at);at+=9;}
   for(const i of g.triangles)idx[ix++]=base+i;base+=g.targets.length;
  }
  if(this.canvas.width!==w)this.canvas.width=w;if(this.canvas.height!==h)this.canvas.height=h;
  gl.viewport(0,0,w,h);gl.clearColor(0,0,0,0);gl.clear(gl.COLOR_BUFFER_BIT);gl.enable(gl.BLEND);gl.blendFunc(gl.ONE,gl.ONE_MINUS_SRC_ALPHA);gl.disable(gl.DEPTH_TEST);
  gl.useProgram(this.program);gl.bindBuffer(gl.ARRAY_BUFFER,this.buffer);gl.bufferData(gl.ARRAY_BUFFER,data,gl.DYNAMIC_DRAW);gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER,this.indices);gl.bufferData(gl.ELEMENT_ARRAY_BUFFER,idx,gl.DYNAMIC_DRAW);
  for(const [name,size,offset] of [['p',2,0],['uv',2,8],['region',4,16],['opacity',1,32]] as const){const location=gl.getAttribLocation(this.program,name);gl.enableVertexAttribArray(location);gl.vertexAttribPointer(location,size,gl.FLOAT,false,36,offset);}
  gl.uniform2f(gl.getUniformLocation(this.program,'viewport'),w,h);gl.activeTexture(gl.TEXTURE0);gl.bindTexture(gl.TEXTURE_2D,texture!);gl.uniform1i(gl.getUniformLocation(this.program,'atlas'),0);gl.drawElements(gl.TRIANGLES,idx.length,gl.UNSIGNED_SHORT,0);
  if(gl.getError()!==gl.NO_ERROR)return false;
  ctx.drawImage(this.canvas,0,0);return true;
 }
}

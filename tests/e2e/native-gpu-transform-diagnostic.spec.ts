import {test,expect} from '@playwright/test';
import {readFileSync} from 'node:fs';

test('diagnostic: compare triangle vertex transforms at a subpixel rounding boundary',async({page})=>{
 test.skip(process.env.NATIVE_GPU_TRANSFORM_DIAG!=='1','Explicit SwiftShader diagnostic only');
 const fixture=JSON.parse(readFileSync(process.env.NATIVE_GPU_SCENE_FIXTURE??'.cache/native-gpu-probe/stress-one-triangle.json','utf8'));
 expect(fixture.objects).toHaveLength(1);expect(fixture.objects[0].id).toBe('detail_18');
 expect(fixture.objects[0].artMesh.triangles).toEqual([['v17','v28','v27']]);
 await page.goto('/');
 const result=await page.evaluate(async fixture=>{
  const positions:number[][]=[],matrices:number[][]=[],viewports:number[][]=[];
  const proto=WebGL2RenderingContext.prototype,sub=proto.bufferSubData,uniform=proto.uniformMatrix3fv,viewport=proto.viewport;
  // Observe the real drawArtMesh arguments, then restore all prototypes even
  // on failure. This does not modify the shader or reference draw.
  proto.bufferSubData=function(...args:Parameters<WebGL2RenderingContext['bufferSubData']>){
   if(args[1]===0&&args[2] instanceof Float32Array)positions.push([...args[2]]);
   return sub.apply(this,args);
  } as typeof proto.bufferSubData;
  proto.uniformMatrix3fv=function(...args:Parameters<WebGL2RenderingContext['uniformMatrix3fv']>){
   if(args[2] instanceof Float32Array)matrices.push([...args[2]]);return uniform.apply(this,args);
  } as typeof proto.uniformMatrix3fv;
  proto.viewport=function(...args:Parameters<WebGL2RenderingContext['viewport']>){viewports.push(args);return viewport.apply(this,args);};
  const object=fixture.objects[0],canvas=document.createElement('canvas');canvas.width=canvas.height=256;
  const ctx=canvas.getContext('2d')!;
  try {
   const meshModule='/src/render/mesh.ts',runtime='/src/engine/artMeshRuntime.ts',rig='/src/render/rigCanvas.ts';
   const {drawArtMesh}=await import(/* @vite-ignore */ meshModule),{compileArtMesh}=await import(/* @vite-ignore */ runtime),{objectMatrix}=await import(/* @vite-ignore */ rig);
   const image=new Image();image.src=object.image;await image.decode();ctx.scale(256/fixture.canvas.width,256/fixture.canvas.height);
   const m=objectMatrix(object,{x:0,y:0,rotation:0,sizeX:1,sizeY:1,skewX:0,skewY:0});ctx.transform(m.a,m.b,m.c,m.d,m.e,m.f);ctx.translate(-object.width*object.pivot.x,-object.height*object.pivot.y);
   drawArtMesh(ctx,image,compileArtMesh(object.artMesh),object.artPose);
  } finally {proto.bufferSubData=sub;proto.uniformMatrix3fv=uniform;proto.viewport=viewport;}
  if(positions.length!==1||matrices.length!==1||viewports.length!==1)throw new Error('unexpected reference draw calls');
  const transform=ctx.getTransform(),xs:number[]=[],ys:number[]=[];
  for(let i=0;i<positions[0].length;i+=2){
   // Bounds are computed from the original f64 targets, not float32 uploads.
   const v=object.artMesh.vertices[i/2].rest;xs.push(transform.a*v.x+transform.c*v.y+transform.e);ys.push(transform.b*v.x+transform.d*v.y+transform.f);
  }
  const left=Math.max(0,Math.floor(Math.min(...xs))-1),top=Math.max(0,Math.floor(Math.min(...ys))-1);
  const gl=document.createElement('canvas').getContext('webgl2');if(!gl)throw new Error('WebGL2 unavailable');
  const compile=(type:number,source:string)=>{const s=gl.createShader(type)!;gl.shaderSource(s,source);gl.compileShader(s);if(!gl.getShaderParameter(s,gl.COMPILE_STATUS))throw Error(gl.getShaderInfoLog(s)??'compile');return s;};
  const vertex=compile(gl.VERTEX_SHADER,'#version 300 es\nin vec2 a_pos; uniform mat3 u_matrix; out vec2 outPos; void main(){vec3 p=u_matrix*vec3(a_pos,1.0);outPos=p.xy;gl_Position=vec4(p.xy,0.,1.); }');
  const fragment=compile(gl.FRAGMENT_SHADER,'#version 300 es\nprecision highp float;out vec4 c;void main(){c=vec4(0.);}');
  const program=gl.createProgram()!;gl.attachShader(program,vertex);gl.attachShader(program,fragment);gl.transformFeedbackVaryings(program,['outPos'],gl.INTERLEAVED_ATTRIBS);gl.linkProgram(program);
  if(!gl.getProgramParameter(program,gl.LINK_STATUS))throw Error(gl.getProgramInfoLog(program)??'link');gl.useProgram(program);
  gl.uniformMatrix3fv(gl.getUniformLocation(program,'u_matrix'),false,new Float32Array(matrices[0]));
  const input=gl.createBuffer();gl.bindBuffer(gl.ARRAY_BUFFER,input);gl.bufferData(gl.ARRAY_BUFFER,new Float32Array(positions[0]),gl.STATIC_DRAW);
  const loc=gl.getAttribLocation(program,'a_pos');gl.enableVertexAttribArray(loc);gl.vertexAttribPointer(loc,2,gl.FLOAT,false,0,0);
  const feedback=gl.createBuffer();gl.bindBuffer(gl.TRANSFORM_FEEDBACK_BUFFER,feedback);gl.bufferData(gl.TRANSFORM_FEEDBACK_BUFFER,positions[0].length*4,gl.DYNAMIC_READ);gl.bindBufferBase(gl.TRANSFORM_FEEDBACK_BUFFER,0,feedback);
  gl.enable(gl.RASTERIZER_DISCARD);gl.beginTransformFeedback(gl.POINTS);gl.drawArrays(gl.POINTS,0,positions[0].length/2);gl.endTransformFeedback();
  const clip=new Float32Array(positions[0].length);gl.getBufferSubData(gl.TRANSFORM_FEEDBACK_BUFFER,0,clip);
  if(gl.getError()!==gl.NO_ERROR)throw Error('WebGL transform feedback failed');
  const width=viewports[0][2],height=viewports[0][3];
  const browser=[17,28,27].map(i=>({x:left+(clip[i*2]+1)*width/2,y:top+(1-clip[i*2+1])*height/2}));
  const b=object.base,angle=b.rotation*Math.PI/180,kx=Math.tan(b.skewX*Math.PI/180),ky=Math.tan(b.skewY*Math.PI/180),cs=Math.cos(angle),sn=Math.sin(angle),a=cs*b.sizeX,bb=sn*b.sizeX,c=-sn*b.sizeY,d=cs*b.sizeY;
  const native=[17,28,27].map(i=>{const v=object.artMesh.vertices[i].rest,lx=v.x-object.width*object.pivot.x,ly=v.y-object.height*object.pivot.y;
   return {x:(Math.fround(((a+c*ky)*lx+(a*kx+c)*ly+b.x)/fixture.canvas.width*2-1)+1)*128,y:(1-Math.fround(1-((bb+d*ky)*lx+(bb*kx+d)*ly+b.y)/fixture.canvas.height*2))*128};
  });
  const predict=(points:{x:number;y:number}[])=>{
   const [p,q,r]=points.map(({x,y})=>({x:Math.round(x*16)/16,y:Math.round(y*16)/16}));
   const x=225.5,y=31.5,den=(q.y-r.y)*(p.x-r.x)+(r.x-q.x)*(p.y-r.y),w=((r.y-p.y)*(x-r.x)+(p.x-r.x)*(y-r.y))/den;
   const uv=object.artMesh.vertices;return uv[17].uv.x*(1-w)+uv[28].uv.x*w;
  };
  return {left,top,viewport:viewports[0],matrix:matrices[0],browser,native,predictedBrowserU:predict(browser),predictedNativeU:predict(native)};
 },fixture);
 console.log('NATIVE_TRANSFORM_ROUNDING',JSON.stringify(result));
 expect(result.viewport.slice(2)).toEqual([64,64]);expect([result.left,result.top]).toEqual([204,23]);
 // At v27, the two paths straddle the 1/16-pixel rounding midpoint. The
 // predicted U is a hypothesis for this SwiftShader setup, not a general spec.
 if(process.env.NATIVE_GPU_TRANSFORM_AWAY==='1'){
  expect(Math.round(result.native[2].x*16)).toBe(Math.round(result.browser[2].x*16));
  expect(Math.abs(result.predictedNativeU-result.predictedBrowserU)).toBeLessThan(1e-8);
 }else{
  expect(Math.round(result.native[2].x*16)).not.toBe(Math.round(result.browser[2].x*16));
  expect(result.predictedNativeU).toBeCloseTo(0.824403,4);
  expect(result.predictedBrowserU).toBeCloseTo(0.823453,4);
 }
});

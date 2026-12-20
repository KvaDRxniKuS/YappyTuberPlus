import {test,expect} from '@playwright/test';
import {readFileSync} from 'node:fs';

test('native texture probe compares with the current mesh renderer',async({page})=>{
 const path=process.env.NATIVE_GPU_TEXTURE_OUTPUT;
 test.skip(!path,'Run the standalone native GPU probe with NATIVE_GPU_TEXTURE_OUTPUT first');
 const native=readFileSync(path!);expect(native.length).toBe(64*64*4);
 await page.goto('/');
 const browser=await page.evaluate(async()=>{
  const m='/src/render/mesh.ts',r='/src/engine/artMeshRuntime.ts',d='/src/engine/artDeformation.ts';
  const {drawArtMesh}=await import(/* @vite-ignore */ m),{compileArtMesh}=await import(/* @vite-ignore */ r),{generateRegularArt}=await import(/* @vite-ignore */ d);
  const source=document.createElement('canvas');source.width=source.height=2;const s=source.getContext('2d')!;
  s.putImageData(new ImageData(new Uint8ClampedArray([255,0,0,255,0,255,0,128,0,0,255,255,0,0,0,0]),2,2),0,0);
  const target=document.createElement('canvas');target.width=target.height=64;const ctx=target.getContext('2d')!;ctx.scale(32,32);
  drawArtMesh(ctx,source,compileArtMesh(generateRegularArt(2,2,2,2)));
  return Array.from(ctx.getImageData(0,0,64,64).data);
 });
 let max=0,changed=0;for(let i=0;i<native.length;i++){
  const actual=i%4===3?browser[i]:browser[i]*browser[i-i%4+3]/255;
  const delta=Math.abs(native[i]-actual);max=Math.max(max,delta);if(delta>3)changed++;
 }
 console.log('NATIVE_TEXTURE_PREMULTIPLIED_DIFF',JSON.stringify({max,changed,samples:[8,32,55].flatMap(y=>[8,32,55].map(x=>({x,y,native:Array.from(native.subarray((y*64+x)*4,(y*64+x)*4+4)),browser:browser.slice((y*64+x)*4,(y*64+x)*4+4)})))}));
 expect(changed).toBe(0);
});

test('native rotated mesh reports differences from the existing renderer',async({page})=>{
 const path=process.env.NATIVE_GPU_ROTATED_OUTPUT;
 test.skip(!path,'Run the native GPU probe with NATIVE_GPU_ROTATED_OUTPUT first');
 const native=readFileSync(path!);expect(native.length).toBe(64*64*4);
 await page.goto('/');
 const browser=await page.evaluate(async()=>{
  const m='/src/render/mesh.ts',r='/src/engine/artMeshRuntime.ts',d='/src/engine/artDeformation.ts';
  const {drawArtMesh}=await import(/* @vite-ignore */ m),{compileArtMesh}=await import(/* @vite-ignore */ r),{generateRegularArt}=await import(/* @vite-ignore */ d);
  const source=document.createElement('canvas');source.width=source.height=2;const s=source.getContext('2d')!;
  s.putImageData(new ImageData(new Uint8ClampedArray([255,0,0,255,0,255,0,128,0,0,255,255,0,0,0,0]),2,2),0,0);
  const mesh=compileArtMesh(generateRegularArt(2,2,32,32));
  for(const uv of mesh.uv)uv.x=uv.x===0?-.2:1.15;
  const target=document.createElement('canvas');target.width=target.height=64;const ctx=target.getContext('2d')!;
  ctx.setTransform(.91,.26,-.26,.91,12.3,9.7);ctx.globalAlpha=.75;drawArtMesh(ctx,source,mesh);
  return Array.from(ctx.getImageData(0,0,64,64).data);
 });
 let max=0,changed=0,innerMax=0,innerChanged=0;const largest:{i:number,delta:number,native:number,browser:number}[]=[];for(let i=0;i<native.length;i++){
  const actual=i%4===3?browser[i]:browser[i]*browser[i-i%4+3]/255;
  const delta=Math.abs(native[i]-actual);max=Math.max(max,delta);if(delta>3){changed++;largest.push({i,delta,native:native[i],browser:actual});}
  // Central region lies safely inside the transformed quadrilateral.
  const p=Math.floor(i/4),x=p%64,y=Math.floor(p/64);
  if(x>=18&&x<=32&&y>=20&&y<=32){innerMax=Math.max(innerMax,delta);if(delta>3)innerChanged++;}
 }
 console.log('NATIVE_ROTATED_DIFF',JSON.stringify({max,changed,innerMax,innerChanged,largest:largest.sort((a,b)=>b.delta-a.delta).slice(0,8).map(v=>({...v,x:Math.floor(v.i/4)%64,y:Math.floor(v.i/256),channel:v.i%4}))}));
 expect(innerChanged).toBe(0);
 expect(changed).toBe(0);
});


test('native ordered textures compare with separately composited browser meshes',async({page})=>{
 const path=process.env.NATIVE_GPU_LAYERS_OUTPUT;
 test.skip(!path,'Run the native GPU probe with NATIVE_GPU_LAYERS_OUTPUT first');
 const native=readFileSync(path!);expect(native.length).toBe(64*64*4);
 await page.goto('/');
 const browser=await page.evaluate(async()=>{
  const m='/src/render/mesh.ts',r='/src/engine/artMeshRuntime.ts',d='/src/engine/artDeformation.ts';
  const {drawArtMesh}=await import(/* @vite-ignore */ m),{compileArtMesh}=await import(/* @vite-ignore */ r),{generateRegularArt}=await import(/* @vite-ignore */ d);
  const make=(rgba:number[])=>{const c=document.createElement('canvas');c.width=c.height=1;c.getContext('2d')!.putImageData(new ImageData(new Uint8ClampedArray(rgba),1,1),0,0);return c;};
  const red=make([255,0,0,128]),blue=make([0,0,255,128]);
  const mesh=compileArtMesh(generateRegularArt(2,2,32,32));for(const uv of mesh.uv){uv.x=.5;uv.y=.5;}
  const target=document.createElement('canvas');target.width=target.height=64;const ctx=target.getContext('2d')!;
  ctx.translate(8,16);drawArtMesh(ctx,red,mesh);ctx.translate(16,0);drawArtMesh(ctx,blue,mesh);
  return Array.from(ctx.getImageData(0,0,64,64).data);
 });
 let max=0,changed=0;for(let i=0;i<native.length;i++){
  const actual=i%4===3?browser[i]:browser[i]*browser[i-i%4+3]/255;
  const delta=Math.abs(native[i]-actual);max=Math.max(max,delta);if(delta>3)changed++;
 }
 console.log('NATIVE_LAYERS_PREMULTIPLIED_DIFF',JSON.stringify({max,changed}));expect(changed).toBe(0);
});


test('rotated overlapping textures compare to browser compositing',async({page})=>{
 const path=process.env.NATIVE_GPU_ROTATED_LAYERS_OUTPUT;test.skip(!path,'Run the native GPU probe with NATIVE_GPU_ROTATED_LAYERS_OUTPUT first');
 const native=readFileSync(path!);expect(native.length).toBe(64*64*4);await page.goto('/');
 const browser=await page.evaluate(async()=>{
  const m='/src/render/mesh.ts',r='/src/engine/artMeshRuntime.ts',d='/src/engine/artDeformation.ts';
  const {drawArtMesh}=await import(/* @vite-ignore */ m),{compileArtMesh}=await import(/* @vite-ignore */ r),{generateRegularArt}=await import(/* @vite-ignore */ d);
  const make=(rgba:number[])=>{const c=document.createElement('canvas');c.width=c.height=1;c.getContext('2d')!.putImageData(new ImageData(new Uint8ClampedArray(rgba),1,1),0,0);return c;};
  const red=make([255,0,0,128]),blue=make([0,0,255,128]);const mesh=compileArtMesh(generateRegularArt(2,2,32,32));for(const uv of mesh.uv){uv.x=.5;uv.y=.5;}
  const target=document.createElement('canvas');target.width=target.height=64;const ctx=target.getContext('2d')!;ctx.globalAlpha=.75;
  ctx.setTransform(.91,.26,-.26,.91,12.3,9.7);drawArtMesh(ctx,red,mesh);
  ctx.setTransform(.91,.26,-.26,.91,20.3,14.7);drawArtMesh(ctx,blue,mesh);
  return Array.from(ctx.getImageData(0,0,64,64).data);
 });
 let max=0,changed=0;for(let i=0;i<native.length;i++){
  const actual=i%4===3?browser[i]:browser[i]*browser[i-i%4+3]/255;const delta=Math.abs(native[i]-actual);max=Math.max(max,delta);if(delta>3)changed++;
 }
 console.log('NATIVE_ROTATED_LAYERS_DIFF',JSON.stringify({max,changed}));expect(changed).toBe(0);
});
test('coincident rotated layers compare to browser compositing',async({page})=>{
 const path=process.env.NATIVE_GPU_COINCIDENT_LAYERS_OUTPUT;test.skip(!path,'Run the native GPU probe with NATIVE_GPU_COINCIDENT_LAYERS_OUTPUT first');
 const native=readFileSync(path!);expect(native.length).toBe(64*64*4);await page.goto('/');
 const browser=await page.evaluate(async()=>{
  const m='/src/render/mesh.ts',r='/src/engine/artMeshRuntime.ts',d='/src/engine/artDeformation.ts';
  const {drawArtMesh}=await import(/* @vite-ignore */ m),{compileArtMesh}=await import(/* @vite-ignore */ r),{generateRegularArt}=await import(/* @vite-ignore */ d);
  const make=(rgba:number[])=>{const c=document.createElement('canvas');c.width=c.height=1;c.getContext('2d')!.putImageData(new ImageData(new Uint8ClampedArray(rgba),1,1),0,0);return c;};
  const red=make([255,0,0,128]),blue=make([0,0,255,128]);const mesh=compileArtMesh(generateRegularArt(2,2,32,32));for(const uv of mesh.uv){uv.x=.5;uv.y=.5;}
  const target=document.createElement('canvas');target.width=target.height=64;const ctx=target.getContext('2d')!;ctx.globalAlpha=.75;
  ctx.setTransform(.91,.26,-.26,.91,12.3,9.7);drawArtMesh(ctx,red,mesh);
  ctx.setTransform(.91,.26,-.26,.91,12.3,9.7);drawArtMesh(ctx,blue,mesh);
  return Array.from(ctx.getImageData(0,0,64,64).data);
 });
 let max=0,changed=0;for(let i=0;i<native.length;i++){
  const actual=i%4===3?browser[i]:browser[i]*browser[i-i%4+3]/255;const delta=Math.abs(native[i]-actual);max=Math.max(max,delta);if(delta>3)changed++;
 }
 console.log('NATIVE_COINCIDENT_LAYERS_DIFF',JSON.stringify({max,changed}));expect(changed).toBe(0);
});

for(const strength of [1,0.5]) for(const inverse of [false,true]) test(`native raster ${inverse?'inverted ':''}mask strength ${strength} compares with Canvas composition`,async({page})=>{
 const key=strength===1?(inverse?'NATIVE_GPU_MASK_INVERSE_OUTPUT':'NATIVE_GPU_MASK_OUTPUT'):(inverse?'NATIVE_GPU_MASK_HALF_INVERSE_OUTPUT':'NATIVE_GPU_MASK_HALF_OUTPUT');
 const path=process.env[key];
 test.skip(!path,'Run the native GPU probe with the mask output environment variables first');
 const native=readFileSync(path!);expect(native.length).toBe(64*64*4);await page.goto('/');
 const browser=await page.evaluate(async ({invert,strength})=>{
  const m='/src/render/mesh.ts',r='/src/engine/artMeshRuntime.ts',d='/src/engine/artDeformation.ts';
  const {drawArtMesh}=await import(/* @vite-ignore */ m),{compileArtMesh}=await import(/* @vite-ignore */ r),{generateRegularArt}=await import(/* @vite-ignore */ d);
  const red=document.createElement('canvas');red.width=red.height=1;red.getContext('2d')!.putImageData(new ImageData(new Uint8ClampedArray([255,0,0,128]),1,1),0,0);
  const mesh=compileArtMesh(generateRegularArt(2,2,32,32));for(const uv of mesh.uv){uv.x=.5;uv.y=.5;}
  const target=document.createElement('canvas');target.width=target.height=64;const ctx=target.getContext('2d')!;ctx.globalAlpha=strength;ctx.translate(8,16);drawArtMesh(ctx,red,mesh);ctx.setTransform(1,0,0,1,0,0);ctx.globalAlpha=1;
  const image=new ImageData(64,64);for(let y=0;y<64;y++)for(let x=0;x<64;x++)image.data[(y*64+x)*4+3]=y<24?0:x>=16&&x<32?128:x>=32&&x<48?255:0;
  const mask=document.createElement('canvas');mask.width=mask.height=64;mask.getContext('2d')!.putImageData(image,0,0);
  ctx.globalCompositeOperation=invert?'destination-out':'destination-in';ctx.drawImage(mask,0,0);
  if(strength<1){ctx.globalCompositeOperation='source-over';ctx.globalAlpha=1-strength;ctx.translate(8,16);drawArtMesh(ctx,red,mesh);ctx.setTransform(1,0,0,1,0,0);}
  return Array.from(ctx.getImageData(0,0,64,64).data);
 },{invert:inverse,strength});
 let max=0,changed=0;for(let i=0;i<native.length;i++){
  const actual=i%4===3?browser[i]:browser[i]*browser[i-i%4+3]/255;const delta=Math.abs(native[i]-actual);max=Math.max(max,delta);if(delta>3)changed++;
 }
 console.log('NATIVE_RASTER_MASK_DIFF',JSON.stringify({inverse,strength,max,changed}));expect(changed).toBe(0);
});

test('rotated half-strength raster mask over a translucent layer matches Canvas',async({page})=>{
 const path=process.env.NATIVE_GPU_MASK_ROTATED_OUTPUT;test.skip(!path,'Run the native probe with NATIVE_GPU_MASK_ROTATED_OUTPUT first');
 const native=readFileSync(path!);expect(native.length).toBe(64*64*4);await page.goto('/');
 const browser=await page.evaluate(async()=>{
  const m='/src/render/mesh.ts',r='/src/engine/artMeshRuntime.ts',d='/src/engine/artDeformation.ts';
  const {drawArtMesh}=await import(/* @vite-ignore */ m),{compileArtMesh}=await import(/* @vite-ignore */ r),{generateRegularArt}=await import(/* @vite-ignore */ d);
  const make=(rgba:number[])=>{const c=document.createElement('canvas');c.width=c.height=1;c.getContext('2d')!.putImageData(new ImageData(new Uint8ClampedArray(rgba),1,1),0,0);return c;};
  const red=make([255,0,0,128]),blue=make([0,0,255,128]),mesh=compileArtMesh(generateRegularArt(2,2,32,32));for(const uv of mesh.uv){uv.x=.5;uv.y=.5;}
  const target=document.createElement('canvas');target.width=target.height=64;const ctx=target.getContext('2d')!;ctx.translate(24,16);drawArtMesh(ctx,blue,mesh);ctx.resetTransform();
  const layer=document.createElement('canvas');layer.width=layer.height=64;const lc=layer.getContext('2d')!;lc.globalAlpha=.375;lc.setTransform(.91,.26,-.26,.91,12.3,9.7);drawArtMesh(lc,red,mesh);lc.resetTransform();lc.globalAlpha=1;
  const mask=document.createElement('canvas');mask.width=mask.height=64;const data=new ImageData(64,64);for(let y=0;y<64;y++)for(let x=0;x<64;x++)data.data[(y*64+x)*4+3]=y<24?0:x>=16&&x<32?128:x>=32&&x<48?255:0;mask.getContext('2d')!.putImageData(data,0,0);
  lc.globalCompositeOperation='destination-in';lc.drawImage(mask,0,0);ctx.drawImage(layer,0,0);
  ctx.globalAlpha=.375;ctx.setTransform(.91,.26,-.26,.91,12.3,9.7);drawArtMesh(ctx,red,mesh);ctx.resetTransform();
  return Array.from(ctx.getImageData(0,0,64,64).data);
 });
 let max=0,changed=0;for(let i=0;i<native.length;i++){
  const actual=i%4===3?browser[i]:browser[i]*browser[i-i%4+3]/255;const delta=Math.abs(native[i]-actual);max=Math.max(max,delta);if(delta>3)changed++;
 }
 console.log('NATIVE_ROTATED_MASK_DIFF',JSON.stringify({max,changed}));expect(changed).toBe(0);
});

for(const [key,feather,inverse,strength] of [['NATIVE_GPU_MASK_BLUR_05_OUTPUT',.5,false,1],['NATIVE_GPU_MASK_BLUR_1_OUTPUT',1,false,1],['NATIVE_GPU_MASK_BLUR_OUTPUT',2,false,1],['NATIVE_GPU_MASK_BLUR_4_OUTPUT',4,false,1],['NATIVE_GPU_MASK_BLUR_8_OUTPUT',8,false,1],['NATIVE_GPU_MASK_BLUR_INVERSE_OUTPUT',2,true,.5]] as const) test(`GPU raster feather ${feather} inverse ${inverse} strength ${strength}`,async({page})=>{
 const path=process.env[key];test.skip(!path,`Run the native probe with ${key} first`);
 const native=readFileSync(path!);expect(native.length).toBe(64*64*4);await page.goto('/');
 const browser=await page.evaluate(async({feather,inverse,strength})=>{
  const m='/src/render/mesh.ts',r='/src/engine/artMeshRuntime.ts',d='/src/engine/artDeformation.ts';
  const {drawArtMesh}=await import(/* @vite-ignore */ m),{compileArtMesh}=await import(/* @vite-ignore */ r),{generateRegularArt}=await import(/* @vite-ignore */ d);
  const red=document.createElement('canvas');red.width=red.height=1;red.getContext('2d')!.putImageData(new ImageData(new Uint8ClampedArray([255,0,0,128]),1,1),0,0);
  const mesh=compileArtMesh(generateRegularArt(2,2,32,32));for(const uv of mesh.uv){uv.x=.5;uv.y=.5;}
  const target=document.createElement('canvas');target.width=target.height=64;const ctx=target.getContext('2d')!;ctx.globalAlpha=strength;ctx.translate(8,16);drawArtMesh(ctx,red,mesh);ctx.resetTransform();ctx.globalAlpha=1;
  const mask=document.createElement('canvas');mask.width=mask.height=64;const image=new ImageData(64,64);for(let y=0;y<64;y++)for(let x=0;x<64;x++)image.data[(y*64+x)*4+3]=y<24?0:x>=16&&x<32?128:x>=32&&x<48?255:0;mask.getContext('2d')!.putImageData(image,0,0);
  ctx.globalCompositeOperation=inverse?'destination-out':'destination-in';ctx.filter=`blur(${feather}px)`;ctx.drawImage(mask,0,0);
  if(strength<1){ctx.filter='none';ctx.globalCompositeOperation='source-over';ctx.globalAlpha=1-strength;ctx.translate(8,16);drawArtMesh(ctx,red,mesh);ctx.resetTransform();}
  return Array.from(ctx.getImageData(0,0,64,64).data);
 },{feather,inverse,strength});
 let max=0,changed=0;for(let i=0;i<native.length;i++){
  const actual=i%4===3?browser[i]:browser[i]*browser[i-i%4+3]/255;const delta=Math.abs(native[i]-actual);max=Math.max(max,delta);if(delta>3)changed++;
 }
 console.log('NATIVE_MASK_BLUR_DIFF',JSON.stringify({feather,inverse,strength,max,changed}));expect(changed).toBe(0);
});

import {test,expect} from '@playwright/test';

test('five mesh images reuse WebGL textures, while mutable canvas refreshes',async({page})=>{
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);
 const result=await page.evaluate(async()=>{
  const meshModule='/src/render/mesh.ts',runtimeModule='/src/engine/artMeshRuntime.ts',deformationModule='/src/engine/artDeformation.ts';
  const {drawArtMesh,meshRenderBackend}=await import(/* @vite-ignore */ meshModule);
  const {compileArtMesh}=await import(/* @vite-ignore */ runtimeModule);const {generateRegularArt}=await import(/* @vite-ignore */ deformationModule);
  const original=WebGL2RenderingContext.prototype.texImage2D;let uploads=0;
  WebGL2RenderingContext.prototype.texImage2D=function(...args:any[]){uploads++;return (original as any).apply(this,args); } as typeof original;
  try{
   const colors=['red','green','blue','yellow','magenta'];const images=await Promise.all(colors.map(async color=>{const c=document.createElement('canvas');c.width=c.height=16;const ctx=c.getContext('2d')!;ctx.fillStyle=color;ctx.fillRect(0,0,16,16);const image=new Image();image.src=c.toDataURL();await image.decode();return image;}));
   const dest=document.createElement('canvas');dest.width=dest.height=20;const ctx=dest.getContext('2d')!;const mesh=compileArtMesh(generateRegularArt(2,2,16,16));
   const pixels:number[][]=[];for(let frame=0;frame<3;frame++)for(const image of images){ctx.clearRect(0,0,20,20);drawArtMesh(ctx,image,mesh);pixels.push([...ctx.getImageData(8,8,1,1).data]);}
   const afterImages=uploads;images[0].src=images[2].src;await images[0].decode();drawArtMesh(ctx,images[0],mesh);const changedUploads=uploads-afterImages;const beforeDynamic=uploads;const dynamic=document.createElement('canvas');dynamic.width=dynamic.height=16;dynamic.getContext('2d')!.fillRect(0,0,16,16);drawArtMesh(ctx,dynamic,mesh);drawArtMesh(ctx,dynamic,mesh);
   return {backend:meshRenderBackend(),afterImages,changedUploads,dynamicUploads:uploads-beforeDynamic,pixels};
  }finally{WebGL2RenderingContext.prototype.texImage2D=original;}
 });
 expect(result.backend).toContain('WebGL2');expect(result.afterImages).toBe(5);expect(result.changedUploads).toBe(1);expect(result.dynamicUploads).toBe(2);expect(result.pixels.slice(0,5)).toEqual(result.pixels.slice(5,10));expect(result.pixels[0][0]).toBeGreaterThan(200);expect(result.pixels[2][2]).toBeGreaterThan(200);
});

test('one hundred small distinct mesh textures survive successive frames',async({page})=>{
 const {readFileSync}=await import('node:fs');const fixture=JSON.parse(readFileSync('benchmarks/mesh-stress-100x100.yappy.json','utf8'));
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);
 const result=await page.evaluate(async raw=>{
  const path='/src/render/mesh.ts',runtime='/src/engine/artMeshRuntime.ts';const {drawArtMesh,meshRenderBackend}=await import(/* @vite-ignore */ path);const {compileArtMesh}=await import(/* @vite-ignore */ runtime);
  const images=await Promise.all(raw.objects.map(async(o:any)=>{const image=new Image();image.src=o.image;await image.decode();return image;}));
  const canvas=document.createElement('canvas');canvas.width=canvas.height=100;const ctx=canvas.getContext('2d')!,mesh=compileArtMesh(raw.objects[0].artMesh);
  const original=WebGL2RenderingContext.prototype.texImage2D;let count=0;WebGL2RenderingContext.prototype.texImage2D=function(...args:any[]){count++;return (original as any).apply(this,args);} as typeof original;
  try{for(const image of images)drawArtMesh(ctx,image,mesh);const first=count;for(const image of images)drawArtMesh(ctx,image,mesh);return {first,second:count-first,backend:meshRenderBackend()};}finally{WebGL2RenderingContext.prototype.texImage2D=original;}
 },fixture);
 expect(result.backend).toContain('WebGL2');expect(result.first).toBe(100);expect(result.second).toBe(0);
});


test('more than 128 distinct small textures are retained subject to byte and entry limits',async({page})=>{
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);
 const result=await page.evaluate(async()=>{
  const path='/src/render/mesh.ts',runtime='/src/engine/artMeshRuntime.ts',deformation='/src/engine/artDeformation.ts';const {drawArtMesh}=await import(/* @vite-ignore */ path);const {compileArtMesh}=await import(/* @vite-ignore */ runtime);const {generateRegularArt}=await import(/* @vite-ignore */ deformation);
  const images=await Promise.all(Array.from({length:200},async(_,i)=>{const c=document.createElement('canvas');c.width=c.height=16;const c2=c.getContext('2d')!;c2.fillStyle=`rgb(${i},${(i*19)%256},${(i*43)%256})`;c2.fillRect(0,0,16,16);const image=new Image();image.src=c.toDataURL();await image.decode();return image;}));
  const canvas=document.createElement('canvas');canvas.width=canvas.height=20;const ctx=canvas.getContext('2d')!,mesh=compileArtMesh(generateRegularArt(2,2,16,16));const original=WebGL2RenderingContext.prototype.texImage2D;let count=0;WebGL2RenderingContext.prototype.texImage2D=function(...args:any[]){count++;return (original as any).apply(this,args);} as typeof original;
  try{for(const image of images)drawArtMesh(ctx,image,mesh);const first=count;for(const image of images)drawArtMesh(ctx,image,mesh);return {first,second:count-first};}finally{WebGL2RenderingContext.prototype.texImage2D=original;}
 });expect(result.first).toBe(200);expect(result.second).toBe(0);
});

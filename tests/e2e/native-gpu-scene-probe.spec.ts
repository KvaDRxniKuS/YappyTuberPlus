import {test,expect} from '@playwright/test';
import {readFileSync} from 'node:fs';

for(const moved of [false,true]) test(`native stress fixture ${moved?'moved':'rest'} scene compares with existing mesh renderer`,async({page})=>{
 const key=moved?'NATIVE_GPU_SCENE_MOVED_OUTPUT':'NATIVE_GPU_SCENE_OUTPUT';const path=process.env[key];test.skip(!path,`Run native GPU scene probe with ${key} first`);
 const size=Number(process.env.NATIVE_GPU_SCENE_SIZE??128);const native=readFileSync(path!);expect(native.length).toBe(size*size*4);
 const preset=JSON.parse(readFileSync('benchmarks/mesh-stress-100x100.yappy.json','utf8'));
 await page.goto('/');
 const browser=await page.evaluate(async({preset,size,moved})=>{
  const m='/src/render/mesh.ts',r='/src/engine/artMeshRuntime.ts';
  const {drawArtMesh,meshRenderBackend}=await import(/* @vite-ignore */ m),{compileArtMesh}=await import(/* @vite-ignore */ r);
  const images=await Promise.all(preset.objects.map(async(o:any)=>{const image=new Image();image.src=o.image;await image.decode();return image;}));
  const c=document.createElement('canvas');c.width=c.height=size;const ctx=c.getContext('2d')!;
  for(let i=0;i<preset.objects.length;i++){
   const o=preset.objects[i];ctx.save();ctx.scale(size/preset.canvas.width,size/preset.canvas.height);
   ctx.translate(o.base.x-o.width*o.pivot.x,o.base.y-o.height*o.pivot.y);
   const v0=o.artPose?.v0??{x:0,y:0};const offsets=moved?{...o.artPose,v0:{x:v0.x+12,y:v0.y+7}}:o.artPose;
   drawArtMesh(ctx,images[i],compileArtMesh(o.artMesh),offsets);ctx.restore();
  }
  return {pixels:Array.from(ctx.getImageData(0,0,size,size).data),backend:meshRenderBackend()};
 },{preset,size,moved});
 let max=0,changed=0,total=0;for(let i=0;i<native.length;i++){
  const a=i%4===3?browser.pixels[i]:browser.pixels[i]*browser.pixels[i-i%4+3]/255;
  const delta=Math.abs(native[i]-a);max=Math.max(max,delta);total+=delta;if(delta>3)changed++;
 }
 console.log('NATIVE_STRESS_PIXEL_DIFF',JSON.stringify({size,moved,max,changed,mean:total/native.length,backend:browser.backend}));
 expect(browser.backend).toContain('WebGL2');expect(changed).toBe(0);
});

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

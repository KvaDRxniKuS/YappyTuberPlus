import {test,expect} from '@playwright/test';

test('overlapping translucent meshes preserve order and changing geometry across draws',async({page})=>{
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);
 const result=await page.evaluate(async()=>{
  const m='/src/render/mesh.ts',r='/src/engine/artMeshRuntime.ts',d='/src/engine/artDeformation.ts';
  const {drawArtMesh,meshRenderBackend}=await import(/* @vite-ignore */ m),{compileArtMesh}=await import(/* @vite-ignore */ r),{generateRegularArt}=await import(/* @vite-ignore */ d);
  const image=async(color:string)=>{const c=document.createElement('canvas');c.width=c.height=20;const g=c.getContext('2d')!;g.fillStyle=color;g.fillRect(0,0,20,20);const result=new Image();result.src=c.toDataURL();await result.decode();return result;};
  const red=await image('rgba(255,0,0,0.5)'),blue=await image('rgba(0,0,255,0.5)');
  const mesh=compileArtMesh(generateRegularArt(2,2,20,20));const c=document.createElement('canvas');c.width=c.height=40;const ctx=c.getContext('2d')!;
  const sample=(x:number,y:number)=>Array.from(ctx.getImageData(x,y,1,1).data);
  drawArtMesh(ctx,red,mesh);drawArtMesh(ctx,blue,mesh);const redBlue=sample(10,10);
  ctx.clearRect(0,0,40,40);drawArtMesh(ctx,blue,mesh);drawArtMesh(ctx,red,mesh);const blueRed=sample(10,10);
  ctx.clearRect(0,0,40,40);const shift=Object.fromEntries(mesh.ids.map((id:string)=>[id,{x:15,y:0}]));drawArtMesh(ctx,red,mesh,shift);const moved=[sample(3,10),sample(25,10)];
  ctx.clearRect(0,0,40,40);drawArtMesh(ctx,red,mesh);const reset=[sample(3,10),sample(25,10)];
  return {redBlue,blueRed,moved,reset,backend:meshRenderBackend()};
 });
 expect(result.backend).toContain('WebGL2');
 expect(result.redBlue[2]).toBeGreaterThan(result.redBlue[0]);expect(result.blueRed[0]).toBeGreaterThan(result.blueRed[2]);
 expect(result.redBlue[3]).toBeGreaterThan(180);expect(result.redBlue[3]).toBeLessThan(200);
 expect(result.moved[0][3]).toBe(0);expect(result.moved[1][3]).toBeGreaterThan(100);
 expect(result.reset[0][3]).toBeGreaterThan(100);expect(result.reset[1][3]).toBe(0);
});

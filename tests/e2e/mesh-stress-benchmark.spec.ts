import {test,expect} from '@playwright/test';
import {readFileSync} from 'node:fs';

for(const count of [100,200])test(`synthetic ${count} mesh stress measures JS preparation and WebGL drawing`,async({page})=>{
 test.setTimeout(180000);await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);
 const fixture=JSON.parse(readFileSync(`benchmarks/mesh-stress-${count}x100.yappy.json`,'utf8'));
 const stats=await page.evaluate(async raw=>{
  const rf='/src/render/rigCanvas.ts',ff='/src/engine/frame.ts',mf='/src/render/mesh.ts',pf='/src/engine/renderProfile.ts';
  const {SpriteAssets,prepareRigMeshes,drawRig}=await import(/* @vite-ignore */ rf);const {neutralFrame}=await import(/* @vite-ignore */ ff);const {meshRenderBackend}=await import(/* @vite-ignore */ mf);const {startRenderProfile}=await import(/* @vite-ignore */ pf);
  const canvas=document.createElement('canvas');canvas.width=raw.canvas.width;canvas.height=raw.canvas.height;const ctx=canvas.getContext('2d')!;const assets=new SpriteAssets();assets.sync(raw.objects);await Promise.all(raw.objects.map((o:any)=>assets.get(o.image)!.decode()));
  const prep:number[]=[],draw:number[]=[],encode:number[]=[],bytes:number[]=[];const profile=startRenderProfile();let changed=0;
  for(let n=0;n<24;n++){
   const frame=neutralFrame(raw,n),w=.5+.5*Math.sin(n*.13);frame.vars={};for(const o of raw.objects)frame.vars[o.id]={states_art_w0_0:1-w,states_art_w0_1:w};
   let start=performance.now();const meshes=prepareRigMeshes(raw,frame);const elapsed=performance.now()-start;
   const encodeStart=performance.now(),wire=JSON.stringify({t:'frame',frame,sceneVersion:1,meshes});const encodeCost=performance.now()-encodeStart;
   if(n===5)changed=Object.values(meshes).filter((m:any)=>Math.hypot(m.targets[0].x,m.targets[0].y)>0.001).length;
   start=performance.now();ctx.clearRect(0,0,canvas.width,canvas.height);drawRig(ctx,raw,frame,assets,{preparedMeshes:meshes,drawOrder:frame.order});const cost=performance.now()-start;
   if(n>=4){prep.push(elapsed);draw.push(cost);encode.push(encodeCost);bytes.push(new TextEncoder().encode(wire).byteLength);}
  }
  const sum=(a:number[])=>a.reduce((x,y)=>x+y,0)/a.length;const report={backend:meshRenderBackend(),animatedMeshes:changed,meanPrepareMs:sum(prep),meanDrawMs:sum(draw),meanEncodeMs:sum(encode),meanPayloadBytes:sum(bytes),maxPrepareMs:Math.max(...prep),maxDrawMs:Math.max(...draw),samples:prep.length,stages:profile.snapshot()};profile.stop();assets.dispose();return report;
 },fixture);
 console.log(`MESH_STRESS_${count}_RESULT `+JSON.stringify(stats));expect(stats.backend).toContain('WebGL2');expect(stats.animatedMeshes).toBe(count);expect(stats.stages['mesh-upload'].calls).toBe(count*24);expect(stats.samples).toBe(20);
});

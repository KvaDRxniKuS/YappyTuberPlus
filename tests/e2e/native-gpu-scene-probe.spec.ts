import {test,expect} from '@playwright/test';
import {readFileSync} from 'node:fs';

for(const pose of ['rest','one','all','resized','resized-one','resized-all'] as const) test(`native stress fixture ${pose} scene compares with existing mesh renderer`,async({page})=>{
 const key=pose==='rest'?'NATIVE_GPU_SCENE_OUTPUT':pose==='one'?'NATIVE_GPU_SCENE_MOVED_OUTPUT':pose==='all'?'NATIVE_GPU_SCENE_FULL_OUTPUT':pose==='resized'?'NATIVE_GPU_SCENE_RESIZED_OUTPUT':pose==='resized-one'?'NATIVE_GPU_SCENE_RESIZED_MOVED_OUTPUT':'NATIVE_GPU_SCENE_RESIZED_FULL_OUTPUT';const path=process.env[key];test.skip(!path,`Run native GPU scene probe with ${key} first`);
 const size=Number(pose.startsWith('resized')?process.env.NATIVE_GPU_SCENE_RESIZE_SIZE:process.env.NATIVE_GPU_SCENE_SIZE??128);const native=readFileSync(path!);expect(native.length).toBe(size*size*4);
 const preset=JSON.parse(readFileSync(process.env.NATIVE_GPU_SCENE_FIXTURE??'benchmarks/mesh-stress-100x100.yappy.json','utf8'));
 if(process.env.NATIVE_GPU_SCENE_VISUALIZE_UV==='1'||process.env.NATIVE_GPU_SCENE_PACK_UV==='1')await page.route('**/src/render/mesh.ts*',async route=>{
  const response=await route.fetch(),body=await response.text(),original='outColor = sampleImage(u_image, v_uv);';
  if(!body.includes(original))throw new Error('UV diagnostic could not find the expected shader');
  const diagnostic=process.env.NATIVE_GPU_SCENE_PACK_UV==='1'?'outColor = vec4(floor(v_uv.x*256.0)/255.0, fract(v_uv.x*256.0), fract(v_uv.y*256.0), 1.0) + sampleImage(u_image, v_uv) * 0.00000001;':'outColor = vec4(fract(v_uv * 64.0), 0.0, 1.0) + sampleImage(u_image, v_uv) * 0.00000001;';
  await route.fulfill({response,body:body.replace(original,diagnostic)});
 });
 await page.goto('/');
 const browser=await page.evaluate(async({preset,size,pose,pretransform})=>{
  const m='/src/render/mesh.ts',r='/src/engine/artMeshRuntime.ts',rig='/src/render/rigCanvas.ts';
  const {drawArtMesh,meshRenderBackend}=await import(/* @vite-ignore */ m),{compileArtMesh}=await import(/* @vite-ignore */ r),{objectMatrix}=await import(/* @vite-ignore */ rig);
  const images=await Promise.all(preset.objects.map(async(o:any)=>{const image=new Image();image.src=o.image;await image.decode();return image;}));
  const c=document.createElement('canvas');c.width=c.height=size;const ctx=c.getContext('2d')!;
  for(let i=0;i<preset.objects.length;i++){
   const o=preset.objects[i];ctx.save();ctx.globalAlpha=o.base.opacity;ctx.scale(size/preset.canvas.width,size/preset.canvas.height);
   const matrix=objectMatrix(o,{x:0,y:0,rotation:0,sizeX:1,sizeY:1,skewX:0,skewY:0});ctx.transform(matrix.a,matrix.b,matrix.c,matrix.d,matrix.e,matrix.f);ctx.translate(-o.width*o.pivot.x,-o.height*o.pivot.y);
   const offsets={...o.artPose};
   if(pose==='one'||pose==='resized-one'){const v0=offsets.v0??{x:0,y:0};offsets.v0={x:v0.x+12,y:v0.y+7};}
   if(pose==='all'||pose==='resized-all')o.artMesh.vertices.forEach((v:any,index:number)=>{const before=offsets[v.id]??{x:0,y:0};offsets[v.id]={x:before.x+(index%10-4.5)*.6,y:before.y+(Math.floor(index/10)-4.5)*.4};});
   if(pretransform){
    // Diagnostic only: emulate the probe's CPU conversion before WebGL upload.
    // This changes the reference implementation and cannot establish parity.
    const copy=structuredClone(o.artMesh);copy.vertices.forEach((v:any)=>{
     const t=offsets[v.id]??{x:0,y:0},lx=v.rest.x+t.x-o.width*o.pivot.x,ly=v.rest.y+t.y-o.height*o.pivot.y;
     const gx=Math.fround(((matrix.a*lx+matrix.c*ly+matrix.e)/preset.canvas.width)*2-1);
     const gy=Math.fround(1-((matrix.b*lx+matrix.d*ly+matrix.f)/preset.canvas.height)*2);
     v.rest={x:Math.fround((gx+1)*size/2),y:Math.fround((1-gy)*size/2)};
    });
    ctx.setTransform(1,0,0,1,0,0);drawArtMesh(ctx,images[i],compileArtMesh(copy),{});
   }else drawArtMesh(ctx,images[i],compileArtMesh(o.artMesh),offsets);ctx.restore();
  }
  return {pixels:Array.from(ctx.getImageData(0,0,size,size).data),backend:meshRenderBackend()};
 },{preset,size,pose,pretransform:process.env.NATIVE_GPU_SCENE_PRETRANSFORM_REF==='1'});
 let max=0,changed=0,total=0;const differences:{x:number;y:number;channel:number;native:number;browser:number}[]=[];for(let i=0;i<native.length;i++){
  const a=i%4===3?browser.pixels[i]:browser.pixels[i]*browser.pixels[i-i%4+3]/255;
  const delta=Math.abs(native[i]-a);max=Math.max(max,delta);total+=delta;if(delta>3){changed++;if(differences.length<20)differences.push({x:Math.floor(i/4)%size,y:Math.floor(i/4/size),channel:i%4,native:native[i],browser:a});}
 }
 console.log('NATIVE_STRESS_PIXEL_DIFF',JSON.stringify({size,pose,pretransform:process.env.NATIVE_GPU_SCENE_PRETRANSFORM_REF==='1',max,changed,mean:total/native.length,backend:browser.backend,...(process.env.NATIVE_GPU_SCENE_PIXEL_DETAILS==='1'?{differences}:{})}));
 expect(browser.backend).toContain('WebGL2');
 // Explicit diagnostic mode verifies the known mismatch, not arbitrary errors.
 if(process.env.NATIVE_GPU_SCENE_PACK_UV==='1'){
  // Only this known fully covered pixel can be decoded without MSAA/Canvas
  // blending corrupting the packed bytes. This checks a diagnostic difference,
  // not image parity or a general upper bound on UV error.
  expect(size).toBe(256);expect(pose).toBe('rest');expect(preset.objects).toHaveLength(1);
  expect(preset.objects[0].id).toBe('detail_18');expect(preset.objects[0].artMesh.triangles).toEqual([['v17','v28','v27']]);
  const i=(31*size+225)*4,n=[...native.subarray(i,i+4)],b=browser.pixels.slice(i,i+4);
  expect(n[3]).toBe(255);expect(b[3]).toBe(255);
  const nu=(n[0]+n[1]/255)/256,bu=(b[0]+b[1]/255)/256;
  console.log('NATIVE_PACKED_U_FOCUS',JSON.stringify({x:225,y:31,native:n,browser:b,nativeU:nu,browserU:bu,delta:nu-bu}));
  if(process.env.NATIVE_GPU_SCENE_PRETRANSFORM_REF==='1')expect(Math.abs(nu-bu)).toBeLessThanOrEqual(2/(255*256));
  else expect(Math.abs(nu-bu)).toBeGreaterThan(.0003);
 }else if(process.env.NATIVE_GPU_SCENE_EXPECT_TRIANGLE_MISMATCH==='1'){
  // Pin the original failing pixel, not new antialiased boundaries introduced
  // by deleting faces. This is a diagnostic failure assertion, not parity.
  expect(size).toBe(256);expect(pose).toBe('rest');expect(preset.objects).toHaveLength(1);
  expect(preset.objects[0].id).toBe('detail_18');
  expect(preset.objects[0].artMesh.triangles).toEqual([['v17','v28','v27']]);
  expect(process.env.NATIVE_GPU_SCENE_VISUALIZE_UV).not.toBe('1');
  const alpha=(31*size+225)*4+3;
  console.log('NATIVE_TRIANGLE_FOCUS',JSON.stringify({x:225,y:31,nativeAlpha:native[alpha],browserAlpha:browser.pixels[alpha]}));
  expect(Math.abs(native[alpha]-browser.pixels[alpha])).toBeGreaterThan(3);
 }else if(process.env.NATIVE_GPU_SCENE_PRETRANSFORM_REF==='1'){
  expect(process.env.NATIVE_GPU_SCENE_VISUALIZE_UV).toBe('1');expect(pose).toBe('rest');expect(changed).toBeLessThanOrEqual(1);
 }else if(process.env.NATIVE_GPU_SCENE_EXPECT_OVERLAP_FAILURE==='1'&&(pose==='rest'||pose==='one'))expect(changed).toBeGreaterThan(0);
 else expect(changed).toBe(0);
});

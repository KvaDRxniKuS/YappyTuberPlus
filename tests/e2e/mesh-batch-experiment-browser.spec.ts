import {test,expect} from '@playwright/test';
test('experimental atlas batch compares pixels to existing renderer and fails safely',async({page})=>{
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);
 const r=await page.evaluate(async()=>{
  const b='/src/render/experimentalMeshBatch.ts',m='/src/render/mesh.ts',r='/src/engine/artMeshRuntime.ts',d='/src/engine/artDeformation.ts';
  const {ExperimentalMeshBatch}=await import(/* @vite-ignore */ b),{drawArtMesh}=await import(/* @vite-ignore */ m),{compileArtMesh,evaluateArtMesh}=await import(/* @vite-ignore */ r),{generateRegularArt}=await import(/* @vite-ignore */ d);
  const images=await Promise.all(['rgba(255,30,20,.6)','rgba(20,30,255,.7)','rgba(40,240,40,1)'].map(async color=>{const c=document.createElement('canvas');c.width=c.height=16;const x=c.getContext('2d')!;x.fillStyle=color;x.fillRect(0,0,16,16);const im=new Image();im.src=c.toDataURL();await im.decode();return im;}));
  const compiled=compileArtMesh(generateRegularArt(2,2,16,16)),geometry=evaluateArtMesh(compiled,{}),entries=images.map((image,i)=>({image,geometry,opacity:[1,.65,1][i],transform:{a:1,b:0,c:0,d:1,e:8+i*9,f:8+i*5}}));
  const ref=document.createElement('canvas'),out=document.createElement('canvas');ref.width=out.width=64;ref.height=out.height=64;const a=ref.getContext('2d')!,z=out.getContext('2d')!;
  for(const e of entries){const q=e.transform;a.save();a.setTransform(q.a,q.b,q.c,q.d,q.e,q.f);a.globalAlpha=e.opacity;drawArtMesh(a,e.image,compiled);a.restore();}
  const batch=ExperimentalMeshBatch.create();if(!batch)return {available:false};const ok=batch.draw(z,entries);const x=a.getImageData(0,0,64,64).data,y=z.getImageData(0,0,64,64).data;
  let max=0,changed=0,total=0;for(let i=0;i<x.length;i++){const delta=Math.abs(x[i]-y[i]);max=Math.max(max,delta);total+=delta;if(delta>3)changed++;}
  const before=Array.from(y);z.globalAlpha=.5;const declined=batch.draw(z,entries),after=Array.from(z.getImageData(0,0,64,64).data);batch.dispose();
  return {available:true,ok,max,changed,total,declined,unchanged:before.every((v,i)=>v===after[i]),centerRef:Array.from(a.getImageData(20,15,1,1).data),centerBatch:Array.from(z.getImageData(20,15,1,1).data)};
 });
 console.log('EXPERIMENTAL_BATCH_PIXEL_DIFF',JSON.stringify(r));expect(r.available).toBe(true);expect(r.ok).toBe(true);expect(r.declined).toBe(false);expect(r.unchanged).toBe(true);expect(r.changed).toBe(0);
});

test('experimental batch handles changed texture and declines oversized images without touching output',async({page})=>{
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);
 const r=await page.evaluate(async()=>{
  const b='/src/render/experimentalMeshBatch.ts',r='/src/engine/artMeshRuntime.ts',d='/src/engine/artDeformation.ts';const {ExperimentalMeshBatch}=await import(/* @vite-ignore */ b),{compileArtMesh,evaluateArtMesh}=await import(/* @vite-ignore */ r),{generateRegularArt}=await import(/* @vite-ignore */ d);
  const make=async(color:string,size:number)=>{const c=document.createElement('canvas');c.width=c.height=size;const ctx=c.getContext('2d')!;ctx.fillStyle=color;ctx.fillRect(0,0,size,size);const im=new Image();im.src=c.toDataURL();await im.decode();return im;};
  const red=await make('red',16),blue=await make('blue',16),large=await make('green',129);const c=document.createElement('canvas');c.width=c.height=40;const x=c.getContext('2d')!;const renderer=ExperimentalMeshBatch.create();if(!renderer)return null;
  const geometry=evaluateArtMesh(compileArtMesh(generateRegularArt(2,2,16,16))),transform={a:1,b:0,c:0,d:1,e:4,f:4},entry={image:red,geometry,transform,opacity:1};
  const first=renderer.draw(x,[entry]),firstPixel=Array.from(x.getImageData(10,10,1,1).data);red.src=blue.src;await red.decode();x.clearRect(0,0,40,40);const second=renderer.draw(x,[entry]),secondPixel=Array.from(x.getImageData(10,10,1,1).data);
  const before=Array.from(x.getImageData(0,0,40,40).data),unsupported=renderer.draw(x,[entry,{...entry,image:large}]),after=Array.from(x.getImageData(0,0,40,40).data);renderer.dispose();return {first,second,firstPixel,secondPixel,unsupported,unchanged:before.every((v,i)=>v===after[i])};
 });
 expect(r).not.toBeNull();expect(r!.first).toBe(true);expect(r!.second).toBe(true);expect(r!.firstPixel[0]).toBeGreaterThan(200);expect(r!.secondPixel[2]).toBeGreaterThan(200);expect(r!.unsupported).toBe(false);expect(r!.unchanged).toBe(true);
});

test('experimental 100 mesh batch records draw-call count and controlled timing',async({page})=>{
 const {readFileSync}=await import('node:fs');const preset=JSON.parse(readFileSync('benchmarks/mesh-stress-100x100.yappy.json','utf8'));
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);
 const stats=await page.evaluate(async raw=>{
  const b='/src/render/experimentalMeshBatch.ts',m='/src/render/mesh.ts',r='/src/engine/artMeshRuntime.ts';const {ExperimentalMeshBatch}=await import(/* @vite-ignore */ b),{drawMeshImage}=await import(/* @vite-ignore */ m),{compiledArtMesh,evaluateArtMesh}=await import(/* @vite-ignore */ r);
  const images=await Promise.all(raw.objects.map(async(o:any)=>{const image=new Image();image.src=o.image;await image.decode();return image;}));
  const entries=raw.objects.map((o:any,i:number)=>({image:images[i],geometry:evaluateArtMesh(compiledArtMesh(o.artMesh)),opacity:1,transform:{a:1,b:0,c:0,d:1,e:(i%10)*80,f:Math.floor(i/10)*80}}));
  const ref=document.createElement('canvas'),out=document.createElement('canvas');ref.width=out.width=800;ref.height=out.height=800;const a=ref.getContext('2d')!,z=out.getContext('2d')!,batch=ExperimentalMeshBatch.create();if(!batch)return null;
  const original=WebGL2RenderingContext.prototype.drawElements;let calls=0;WebGL2RenderingContext.prototype.drawElements=function(...args:any[]){calls++;return (original as any).apply(this,args);} as typeof original;
  try{
   const old:number[]=[],next:number[]=[];let oldCalls=0,newCalls=0;
   for(let round=0;round<12;round++){
    let start=performance.now();a.clearRect(0,0,800,800);for(let i=0;i<entries.length;i++){const e=entries[i];a.save();a.translate(e.transform.e,e.transform.f);drawMeshImage(a,e.image,raw.objects[i],80,80,null,null,undefined,e.geometry);a.restore();}a.getImageData(0,0,1,1);let cost=performance.now()-start;if(round>=2){old.push(cost);oldCalls+=calls;}calls=0;
    start=performance.now();z.clearRect(0,0,800,800);if(!batch.draw(z,entries))return {error:'batch declined'};z.getImageData(0,0,1,1);cost=performance.now()-start;if(round>=2){next.push(cost);newCalls+=calls;}calls=0;
   }
   const mean=(a:number[])=>a.reduce((s,x)=>s+x,0)/a.length;return {oldMeanMs:mean(old),batchMeanMs:mean(next),oldCalls,newCalls,frames:old.length};
  }finally{WebGL2RenderingContext.prototype.drawElements=original;batch.dispose();}
 },preset);
 console.log('EXPERIMENTAL_BATCH_STRESS',JSON.stringify(stats));expect(stats).not.toBeNull();expect(stats!.oldCalls).toBe(1000);expect(stats!.newCalls).toBe(10);
});

test('experimental batch compares rotated fractional UV boundaries',async({page})=>{
 await page.goto('/');await expect(page.locator('.tree-row')).toHaveCount(10);
 const stats=await page.evaluate(async()=>{
  const b='/src/render/experimentalMeshBatch.ts',m='/src/render/mesh.ts',r='/src/engine/artMeshRuntime.ts',d='/src/engine/artDeformation.ts';const {ExperimentalMeshBatch}=await import(/* @vite-ignore */ b),{drawArtMesh}=await import(/* @vite-ignore */ m),{compileArtMesh,evaluateArtMesh}=await import(/* @vite-ignore */ r),{generateRegularArt}=await import(/* @vite-ignore */ d);
  const src=document.createElement('canvas');src.width=src.height=16;const s=src.getContext('2d')!;s.fillStyle='rgba(240,30,180,.7)';s.fillRect(0,0,8,16);s.fillStyle='rgba(20,220,50,.4)';s.fillRect(8,0,8,16);const image=new Image();image.src=src.toDataURL();await image.decode();
  const mesh=compileArtMesh(generateRegularArt(2,2,16,16));mesh.uv[0].x=-.2;mesh.uv[1].x=1.15;const geometry=evaluateArtMesh(mesh);const transform={a:.91,b:.26,c:-.26,d:.91,e:12.3,f:9.7},opacity=.75;
  const ref=document.createElement('canvas'),out=document.createElement('canvas');ref.width=out.width=64;ref.height=out.height=64;const a=ref.getContext('2d')!,z=out.getContext('2d')!;a.setTransform(transform.a,transform.b,transform.c,transform.d,transform.e,transform.f);a.globalAlpha=opacity;drawArtMesh(a,image,mesh);
  const batch=ExperimentalMeshBatch.create();if(!batch)return null;const ok=batch.draw(z,[{image,geometry,transform,opacity}]);const x=a.getImageData(0,0,64,64).data,y=z.getImageData(0,0,64,64).data;let max=0,changed=0,total=0,premultMax=0,premultChanged=0;for(let i=0;i<x.length;i++){const delta=Math.abs(x[i]-y[i]);max=Math.max(max,delta);total+=delta;if(delta>3)changed++;const p=i%4===3?delta:Math.abs(x[i]*x[i-i%4+3]/255-y[i]*y[i-i%4+3]/255);premultMax=Math.max(premultMax,p);if(p>3)premultChanged++;}batch.dispose();return {ok,max,changed,total,premultMax,premultChanged};
 });console.log('EXPERIMENTAL_ROTATED_PIXEL_DIFF',JSON.stringify(stats));expect(stats?.ok).toBe(true);expect(stats?.premultChanged).toBe(0);test.fail(true,'Raw low-alpha RGBA differs at rotated edges; batch must remain disabled until parity is established.');expect(stats?.changed).toBe(0);
});

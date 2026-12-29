// Chromium drawRig reference for isolated mesh-backed shape-mask interiors.
// This does not validate native GPU output, antialiased edges, or blur parity.
import {createServer} from 'vite';
import {chromium} from 'playwright';
import {readFile,writeFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
const target=new URL('./rig-demo/tests/fixtures/mask-mesh-raster-reference.json',import.meta.url);
const vite=await createServer({server:{host:'127.0.0.1',port:0},configFile:false,optimizeDeps:{noDiscovery:true,include:[]}});
let browser;
try {
 await vite.listen();browser=await chromium.launch(process.env.CHROME_EXECUTABLE?{executablePath:process.env.CHROME_EXECUTABLE,headless:true,args:['--no-sandbox']}:{channel:'chrome',headless:true});
 const page=await browser.newPage();await page.goto(`http://127.0.0.1:${vite.httpServer.address().port}/`);
 const cases=await page.evaluate(async()=>{
  const {drawRig}=await import('/src/render/rigCanvas.ts');
  const imageCanvas=document.createElement('canvas');imageCanvas.width=imageCanvas.height=2;imageCanvas.getContext('2d').fillRect(0,0,2,2);const img=new Image();img.src=imageCanvas.toDataURL();await img.decode();
  const common={x:0,y:0,rotation:0,sizeX:1,sizeY:1,skewX:0,skewY:0,opacity:1,visible:1,layer:0};
  const vertices=[{id:'v0',rest:{x:0,y:0},uv:{x:0,y:0}},{id:'v1',rest:{x:40,y:0},uv:{x:1,y:0}},{id:'v2',rest:{x:40,y:32},uv:{x:1,y:1}},{id:'v3',rest:{x:0,y:32},uv:{x:0,y:1}}];
  const modes=[{name:'quad'}, {name:'translated',pose:{v0:{x:7,y:2},v1:{x:7,y:2},v2:{x:7,y:2},v3:{x:7,y:2}}}, {name:'warped',pose:{v1:{x:-10,y:7},v2:{x:4,y:-5}}}, {name:'triangle',triangle:true}, {name:'empty',empty:true}, {name:'rotated',rotation:27}, {name:'clipped',x:-9}, {name:'fractional',x:10.25,y:4.75}, {name:'mirrored',x:50,sizeX:-1}, {name:'state-zero',weight:0}, {name:'state-half',weight:0.5}, {name:'state-one',weight:1}, {name:'parent-neutral',parent:0}, {name:'parent-moved',parent:6}, {name:'state-parent',weight:1,parent:6}];
  const result=[];
  for(const mode of modes)for(const scale of [1,2]){
   const shape={id:'shape',kind:'shape',enabled:false,parentId:null,script:'',width:40,height:32,pivot:{x:0,y:0},base:{...common,x:mode.x??10,y:mode.y??4,rotation:mode.rotation??0,sizeX:mode.sizeX??1},shape:{draw:false,items:[{kind:'rect',x:0,y:0,width:40,height:32},{kind:'rect',x:10,y:8,width:10,height:10}]},artMesh:{schema:1,nextId:4,vertices,triangles:mode.empty?[]:mode.triangle?[['v0','v1','v2']]:[['v0','v1','v2'],['v0','v2','v3']]}};
   if(mode.pose)shape.artPose=mode.pose;
   const vars={};if(mode.weight!==undefined){shape.script='// @states {"layers":[{"poses":[{"at":0,"points":{"v0":[7,0],"v1":[7,0],"v2":[7,0],"v3":[7,0]}}]}]}';vars.shape={states_art_w0_0:mode.weight};}
   let parent=null;if(mode.parent!==undefined){parent={id:'parent',kind:'sprite',enabled:false,parentId:null,script:'',width:40,height:32,pivot:{x:0,y:0},base:{...common,x:10,y:4},artMesh:{schema:1,nextId:4,vertices,triangles:[['v0','v1','v2'],['v0','v2','v3']]},artPose:Object.fromEntries(vertices.map(v=>[v.id,{x:mode.parent,y:0}]))};shape.parentId='parent';shape.deformParent=true;}
   const sprite={id:'sprite',kind:'sprite',enabled:true,parentId:null,script:'',image:'sprite',width:80,height:48,pivot:{x:0,y:0},base:common,mask:{kind:'shape',shapeId:'shape',feather:0,invert:false}};
   const values={...common,mask:1};const canvas=document.createElement('canvas');canvas.width=80*scale;canvas.height=48*scale;const ctx=canvas.getContext('2d');ctx.scale(scale,scale);drawRig(ctx,{objects:parent?[sprite,parent,shape]:[sprite,shape]},{objects:{sprite:values},vars},new Map([['sprite',img]]),{});
   const w=canvas.width,h=canvas.height,data=ctx.getImageData(0,0,w,h).data;const alpha=(x,y)=>data[(y*w+x)*4+3];const samples=[];
   // Ignore subpixel edges by requiring a 5x5 opaque/transparent neighbourhood
   // in Chromium. Even these samples are a synthetic reference, not parity.
   for(let y=4;y<h-4;y+=4)for(let x=4;x<w-4;x+=4){const a=alpha(x,y);if(a!==0&&a!==255)continue;let flat=true;for(let dy=-2;dy<=2;dy++)for(let dx=-2;dx<=2;dx++)if(alpha(x+dx,y+dy)!==a)flat=false;if(flat)samples.push([x,y,a]);}
   // Save boundary samples separately. They are diagnostic, not the stable
   // interior reference: WebGL/MSAA and Canvas backends differ across hosts.
   const boundary=[];for(let y=1;y<h-1;y++)for(let x=1;x<w-1;x++){const a=alpha(x,y);if((a>0&&a<255)||Math.abs(a-alpha(x-1,y))>32||Math.abs(a-alpha(x+1,y))>32||Math.abs(a-alpha(x,y-1))>32||Math.abs(a-alpha(x,y+1))>32)boundary.push([x,y,a]);}
   result.push({name:mode.name,scale,shape,parent,vars,samples,boundary});
  }
  return result;
 });
 if(process.argv.includes('--write-reference'))await writeFile(target,JSON.stringify(cases)+'\n');
 else {const saved=JSON.parse(await readFile(target,'utf8'));assert.equal(saved.length,cases.length);for(let i=0;i<cases.length;i++){assert.equal(cases[i].name,saved[i].name);assert.equal(cases[i].scale,saved[i].scale);assert.deepEqual(cases[i].shape,saved[i].shape);assert.deepEqual(cases[i].parent,saved[i].parent);assert.deepEqual(cases[i].vars,saved[i].vars);const current=new Map(cases[i].samples.map(([x,y,a])=>[`${x},${y}`,a]));let compared=0;for(const [x,y,a] of saved[i].samples){if(current.has(`${x},${y}`)){assert.equal(current.get(`${x},${y}`),a,`${cases[i].name} ${x},${y}`);compared++;}}assert.ok(compared>=20,`${cases[i].name}: too few stable samples`);}}
 for(const [a,b] of [['state-zero','state-one'],['parent-neutral','parent-moved']]){const first=cases.find(c=>c.name===a&&c.scale===1);const second=cases.find(c=>c.name===b&&c.scale===1);const map=new Map(first.samples.map(([x,y,v])=>[`${x},${y}`,v]));assert.ok(second.samples.some(([x,y,v])=>map.has(`${x},${y}`)&&map.get(`${x},${y}`)!==v),`${a}/${b} must alter the mask`);}
 console.log(`Chromium mesh-mask reference: ${cases.length} cases, ${cases.reduce((n,c)=>n+c.samples.length,0)} stable interior and ${cases.reduce((n,c)=>n+c.boundary.length,0)} diagnostic boundary samples`);
} finally {if(browser)await browser.close();await vite.close();}

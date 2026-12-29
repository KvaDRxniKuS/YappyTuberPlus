// Headless Chrome pixel readback of the real WebView drawRig, using synthetic
// images only. These are behavioural checks, not native GPU parity tests.
import {createServer} from 'vite';
import {chromium} from 'playwright';
import assert from 'node:assert/strict';
import {readFile,writeFile} from 'node:fs/promises';
const vite=await createServer({server:{host:'127.0.0.1',port:0},configFile:false,optimizeDeps:{noDiscovery:true,include:[]}});
let browser;
try {
  await vite.listen();
  browser=await chromium.launch(process.env.CHROME_EXECUTABLE?{executablePath:process.env.CHROME_EXECUTABLE,headless:true,args:['--no-sandbox']}:{channel:'chrome',headless:true});
  const page=await browser.newPage();await page.goto(`http://127.0.0.1:${vite.httpServer.address().port}/`);
  const pixels=await page.evaluate(async()=>{
    const {drawRig}=await import('/src/render/rigCanvas.ts');
    const imageCanvas=document.createElement('canvas');imageCanvas.width=imageCanvas.height=2;let c=imageCanvas.getContext('2d');c.fillStyle='white';c.fillRect(0,0,2,2);
    const img=new Image();img.src=imageCanvas.toDataURL();await img.decode();
    const fileCanvas=document.createElement('canvas');fileCanvas.width=40;fileCanvas.height=32;const fc=fileCanvas.getContext('2d');fc.fillStyle='white';fc.fillRect(0,0,20,32);const maskImage=new Image();maskImage.src=fileCanvas.toDataURL();await maskImage.decode();
    const points=[{x:0,y:0},{x:20,y:0},{x:20,y:32},{x:0,y:32}];
    function render(feather,invert,strength,scale,baseOpacity=1,kind='points'){
      const canvas=document.createElement('canvas');canvas.width=80*scale;canvas.height=48*scale;const ctx=canvas.getContext('2d');ctx.scale(scale,scale);
      const object={id:'sprite',kind:'sprite',enabled:true,parentId:null,script:'',image:'sprite',width:40,height:32,pivot:{x:0,y:0},base:{x:10,y:4,rotation:0,sizeX:1,sizeY:1,skewX:0,skewY:0,opacity:baseOpacity,visible:1,layer:0},mask:{kind:'points',points,feather,invert}};
      const values={x:0,y:0,rotation:0,sizeX:1,sizeY:1,skewX:0,skewY:0,opacity:1,visible:1,layer:0,mask:strength};
      const source={id:'source',kind:'shape',enabled:false,parentId:null,script:'',width:40,height:32,pivot:{x:0,y:0},base:{...object.base,opacity:1},shape:{draw:false,items:[{kind:'rect',x:0,y:0,width:20,height:32}]}};
      if(kind==='shape'||kind==='shape_inherited')object.mask={kind:'shape',shapeId:'source',feather,invert};
      const objects=[object,source];
      if(kind==='shape_inherited'){
        source.deformParent=true;source.parentId='parent';
        objects.push({id:'parent',kind:'sprite',enabled:false,parentId:null,script:'',width:40,height:32,pivot:{x:0,y:0},base:{...object.base},artMesh:{schema:1,nextId:3,vertices:[{id:'v0',rest:{x:0,y:0},uv:{x:0,y:0}},{id:'v1',rest:{x:40,y:0},uv:{x:1,y:0}},{id:'v2',rest:{x:0,y:32},uv:{x:0,y:1}}],triangles:[['v0','v1','v2']]},artPose:{v0:{x:20,y:0},v1:{x:20,y:0},v2:{x:20,y:0}}});
      }
      if(kind==='file')object.mask={kind:'file',file:'mask',feather,invert};
      if(kind==='media'){object.kind='media';object.media={type:'image',src:'unused',autoplay:false};values.play=0;}
      const options={media:{image:()=>img,video:()=>null}};if(kind!=='shape_inherited')options.preparedMeshes={};
      drawRig(ctx,{objects},{objects:{sprite:values}},new Map([['sprite',img],['mask',maskImage]]),options);
      const data=ctx.getImageData(0,0,canvas.width,canvas.height).data;const y=20*scale;
      return [-8,-4,-1,0,3,7].map(dx=>data[(y*canvas.width+30*scale+dx)*4+3]);
    }
    function meshShapeMask(){
      const canvas=document.createElement('canvas');canvas.width=80;canvas.height=48;const ctx=canvas.getContext('2d');
      const base={x:10,y:4,rotation:0,sizeX:1,sizeY:1,skewX:0,skewY:0,opacity:1,visible:1,layer:0};
      const object={id:'sprite',kind:'sprite',enabled:true,parentId:null,script:'',image:'sprite',width:40,height:32,pivot:{x:0,y:0},base,mask:{kind:'shape',shapeId:'meshshape',feather:0,invert:false}};
      const shape={id:'meshshape',kind:'shape',enabled:false,parentId:null,script:'',width:40,height:32,pivot:{x:0,y:0},base,shape:{draw:false,fill:'transparent',stroke:'red',strokeWidth:9,items:[{kind:'rect',x:0,y:0,width:40,height:32},{kind:'rect',x:10,y:8,width:10,height:10}]},artMesh:{schema:1,nextId:4,vertices:[{id:'v0',rest:{x:0,y:0},uv:{x:0,y:0}},{id:'v1',rest:{x:40,y:0},uv:{x:1,y:0}},{id:'v2',rest:{x:40,y:32},uv:{x:1,y:1}},{id:'v3',rest:{x:0,y:32},uv:{x:0,y:1}}],triangles:[['v0','v1','v2'],['v0','v2','v3']]}};
      const values={x:0,y:0,rotation:0,sizeX:1,sizeY:1,skewX:0,skewY:0,opacity:1,visible:1,layer:0,mask:1};
      drawRig(ctx,{objects:[object,shape]},{objects:{sprite:values}},new Map([['sprite',img]]),{});
      const data=ctx.getImageData(0,0,80,48).data;return [[15,8],[24,16],[45,8],[55,8]].map(([x,y])=>data[(y*80+x)*4+3]);
    }
    const series=[0,0.5,1,2,3,5,8].flatMap(feather=>[1,2].map(scale=>({feather,scale,alpha:render(feather,false,1,scale)})));
    return {hard:render(0,false,1,1),soft:render(3,false,1,1),inverted:render(3,true,1,1),zoom:render(3,false,1,2),partial:render(0,false,.5,1,.5),plain:render(3,false,0,1,.5),shape:render(3,false,1,1,1,'shape'),shape_inherited:render(3,false,1,1,1,'shape_inherited'),meshshape:meshShapeMask(),file:render(3,false,1,1,1,'file'),media:render(0,false,1,1,1,'media'),series};
  });
  console.log('Canvas pixels:',JSON.stringify(pixels));
  const {hard,soft,inverted,zoom,partial,plain,shape,shape_inherited,meshshape,file,media}=pixels;
  assert.ok(meshshape[0]>245 && meshshape[1]<10 && meshshape[2]>245 && meshshape[3]<10,'mesh shape mask keeps evenodd hole');
  assert.ok(hard[0]>245 && hard[5]<10, 'hard edge');
  for(let i=0;i<hard.length;i++)assert.ok(Math.abs(hard[i]-media[i])<=1, 'static image media renders with play zero');
  assert.ok(soft[0]>soft[1] && soft[1]>soft[2] && soft[2]>soft[3] && soft[3]>soft[4] && soft[4]>soft[5], 'blurred edge');
  for(let i=0;i<soft.length;i++)assert.ok(Math.abs(soft[i]+inverted[i]-255)<=3, 'inverted alpha');
  for(let i=0;i<soft.length;i++)assert.ok(Math.abs(soft[i]-zoom[i])<=8, 'feather stays in screen pixels under zoom');
  for(let i=0;i<soft.length;i++){assert.ok(Math.abs(soft[i]-shape[i])<=4, 'hidden shape mask alpha');assert.ok(Math.abs(shape[i]-shape_inherited[i])<=1, 'meshless shape ignores inherited deformation');assert.ok(Math.abs(soft[i]-file[i])<=4, 'file mask alpha');}
  assert.ok(Math.abs(partial[0]-112)<=3 && Math.abs(partial[5]-64)<=3, 'partial strength source-over');
  assert.ok(plain.every(x=>Math.abs(x-128)<=2), 'zero strength bypasses mask');
  const target=new URL('./rig-demo/tests/fixtures/window-mask-blur-reference.json',import.meta.url);
  if(process.argv.includes('--write-reference'))await writeFile(target,JSON.stringify(pixels.series,null,2)+'\n');
  else {const reference=JSON.parse(await readFile(target,'utf8'));assert.equal(reference.length,pixels.series.length);let maxDelta=0;for(const [i,item] of pixels.series.entries()){assert.equal(item.feather,reference[i].feather);assert.equal(item.scale,reference[i].scale);assert.equal(item.alpha.length,reference[i].alpha.length);for(const [j,alpha] of item.alpha.entries()){assert.ok(Number.isInteger(alpha)&&alpha>=0&&alpha<=255);const delta=Math.abs(alpha-reference[i].alpha[j]);if(item.feather===0)assert.ok(delta<=1,`unfiltered window mask scale ${item.scale}, sample ${j}`);else maxDelta=Math.max(maxDelta,delta);}}console.log(`Maximum nonzero-feather delta from saved reference: ${maxDelta}/255`);}
  console.log('Browser Canvas: point, hidden-shape and file masks; feather, inversion, zoom and strength verified');
} finally {if(browser)await browser.close();await vite.close();}

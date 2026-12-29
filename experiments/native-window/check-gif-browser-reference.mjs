// Compare the browser's decoded static GIF and WebView renderer paths against
// the synthetic native fixture. This is not a native GPU or animated GIF test.
import {readFile} from 'node:fs/promises';
import {createServer} from 'vite';
import {chromium} from 'playwright';
import assert from 'node:assert/strict';
const bytes=await readFile(new URL('./rig-demo/tests/fixtures/scene-static.gif',import.meta.url));
const source=`data:image/gif;base64,${bytes.toString('base64')}`;
const vite=await createServer({server:{host:'127.0.0.1',port:0},configFile:false,optimizeDeps:{noDiscovery:true,include:[]}});
let browser;
try {
  await vite.listen();
  browser=await chromium.launch(process.env.CHROME_EXECUTABLE?{executablePath:process.env.CHROME_EXECUTABLE,headless:true,args:['--no-sandbox']}:{channel:'chrome',headless:true});
  const page=await browser.newPage();await page.goto(`http://127.0.0.1:${vite.httpServer.address().port}/`);
  const result=await page.evaluate(async source=>{
    const {drawRig}=await import('/src/render/rigCanvas.ts');
    const gif=new Image();gif.src=source;await gif.decode();
    const whiteCanvas=document.createElement('canvas');whiteCanvas.width=whiteCanvas.height=2;const wc=whiteCanvas.getContext('2d');wc.fillStyle='white';wc.fillRect(0,0,2,2);const white=new Image();white.src=whiteCanvas.toDataURL();await white.decode();
    const object={id:'sprite',kind:'sprite',enabled:true,parentId:null,script:'',image:'gif',width:2,height:2,pivot:{x:0,y:0},base:{x:0,y:0,rotation:0,sizeX:1,sizeY:1,skewX:0,skewY:0,opacity:1,visible:1,layer:0}};
    function render(kind){
      const canvas=document.createElement('canvas');canvas.width=canvas.height=2;const ctx=canvas.getContext('2d');ctx.imageSmoothingEnabled=false;
      if(kind==='decoded')ctx.drawImage(gif,0,0);
      else {
        const o={...object};const assets=new Map([['gif',gif],['white',white]]);
        if(kind==='mask'){o.image='white';o.mask={kind:'file',file:'gif',feather:0,invert:false};}
        if(kind==='media'){o.kind='media';o.media={type:'image',src:'gif',autoplay:false};}
        drawRig(ctx,{objects:[o]},null,assets,{preparedMeshes:{},media:{image:()=>gif,video:()=>null}});
      }
      return [...ctx.getImageData(0,0,2,2).data];
    }
    return {size:[gif.naturalWidth,gif.naturalHeight],decoded:render('decoded'),sprite:render('sprite'),media:render('media'),mask:render('mask')};
  },source);
  assert.deepEqual(result.size,[2,2]);
  const expected=[255,0,0,255,0,255,0,255,0,0,0,0,0,0,255,255];
  for(const kind of ['decoded','sprite','media'])assert.deepEqual(result[kind],expected,kind);
  assert.deepEqual(result.mask.filter((_,i)=>i%4===3),[255,255,0,255]);
  const offsetBytes=await readFile(new URL('./rig-demo/tests/fixtures/scene-offset.gif',import.meta.url));
  const offset=await page.evaluate(async src=>{const image=new Image();image.src=src;await image.decode();const canvas=document.createElement('canvas');canvas.width=4;canvas.height=4;const ctx=canvas.getContext('2d');ctx.drawImage(image,0,0);return {size:[image.naturalWidth,image.naturalHeight],pixels:[...ctx.getImageData(0,0,4,4).data]};},`data:image/gif;base64,${offsetBytes.toString('base64')}`);
  const expectedOffset=Array(4*4*4).fill(0);for(const [x,y,rgba] of [[1,1,[255,0,0,255]],[2,1,[0,255,0,255]],[2,2,[0,0,255,255]]])expectedOffset.splice((y*4+x)*4,4,...rgba);
  assert.deepEqual(offset.size,[4,4]);assert.deepEqual(offset.pixels,expectedOffset,'GIF logical screen and frame offset');
  // Compare independently decoded frames of a synthetic animated GIF with
  // the actual WebView file-mask renderer. This does not measure GIF timing.
  const frameUrls=await Promise.all([0,1].map(async i=>`data:image/png;base64,${(await readFile(new URL(`./rig-demo/tests/fixtures/media-mask-frame-${i}.png`,import.meta.url))).toString('base64')}`));
  const maskFrames=await page.evaluate(async urls=>{
    const {drawRig}=await import('/src/render/rigCanvas.ts');
    async function load(src){const image=new Image();image.src=src;await image.decode();return image;}
    const solid=document.createElement('canvas');solid.width=solid.height=4;const sc=solid.getContext('2d');sc.fillStyle='white';sc.fillRect(0,0,4,4);const white=await load(solid.toDataURL());
    const results=[];for(const url of urls){const mask=await load(url);const canvas=document.createElement('canvas');canvas.width=canvas.height=4;const ctx=canvas.getContext('2d');ctx.imageSmoothingEnabled=false;
      const object={id:'sprite',kind:'sprite',enabled:true,parentId:null,script:'',image:'white',width:4,height:4,pivot:{x:0,y:0},base:{x:0,y:0,rotation:0,sizeX:1,sizeY:1,skewX:0,skewY:0,opacity:1,visible:1,layer:0},mask:{kind:'file',file:'mask',feather:0,invert:false}};
      drawRig(ctx,{objects:[object]},null,new Map([['white',white],['mask',mask]]),{preparedMeshes:{},media:{image:()=>white,video:()=>null}});results.push([...ctx.getImageData(0,0,4,4).data].filter((_,i)=>i%4===3));}
    return results;
  },frameUrls);
  assert.deepEqual(maskFrames[0],Array.from({length:16},(_,i)=>i%4<2?255:0),'first GIF mask frame');
  assert.deepEqual(maskFrames[1],Array.from({length:16},(_,i)=>i%4>=2?255:0),'second GIF mask frame');
  // Compare each independent disposal reference with the WebView sprite path.
  // Animated browser timing is deliberately outside this deterministic test.
  const disposalUrls=await Promise.all([0,1,2,3].map(async i=>`data:image/png;base64,${(await readFile(new URL(`./rig-demo/tests/fixtures/media-disposal-frame-${i}.png`,import.meta.url))).toString('base64')}`));
  const disposal=await page.evaluate(async urls=>{
    const {drawRig}=await import('/src/render/rigCanvas.ts');const output=[];
    for(const src of urls){const image=new Image();image.src=src;await image.decode();
      const direct=document.createElement('canvas');direct.width=6;direct.height=4;direct.getContext('2d').drawImage(image,0,0);
      const canvas=document.createElement('canvas');canvas.width=6;canvas.height=4;const ctx=canvas.getContext('2d');ctx.imageSmoothingEnabled=false;
      const object={id:'sprite',kind:'sprite',enabled:true,parentId:null,script:'',image:'frame',width:6,height:4,pivot:{x:0,y:0},base:{x:0,y:0,rotation:0,sizeX:1,sizeY:1,skewX:0,skewY:0,opacity:1,visible:1,layer:0}};
      drawRig(ctx,{objects:[object]},null,new Map([['frame',image]]),{preparedMeshes:{},media:{image:()=>image,video:()=>null}});
      output.push({direct:[...direct.getContext('2d').getImageData(0,0,6,4).data],sprite:[...ctx.getImageData(0,0,6,4).data]});
    }return output;
  },disposalUrls);
  for(const [i,frame] of disposal.entries())assert.deepEqual(frame.sprite,frame.direct,`disposal reference sprite ${i}`);
  const sample=(frame,x,y)=>disposal[frame].direct.slice((y*6+x)*4,(y*6+x)*4+4);
  assert.deepEqual(sample(1,2,0),[0,255,0,255]);assert.deepEqual(sample(2,2,0),[0,0,0,0]);
  assert.deepEqual(sample(2,4,0),[0,0,255,255]);assert.deepEqual(sample(3,4,0),[0,0,0,0]);
  assert.deepEqual(sample(3,0,0),[255,0,0,255]);assert.deepEqual(sample(3,2,2),[255,255,0,255]);
  console.log('Browser Canvas: GIF reference images, masks and disposal frames match');
} finally {if(browser)await browser.close();await vite.close();}

// Diagnostic only: record GIF presentation in this browser, not a parity
// assertion. Browser, GPU mode, scheduling and page visibility can change the
// result. Run with CHROME_EXECUTABLE set to choose a specific browser.
import {readFile} from 'node:fs/promises';
import {createServer} from 'vite';
import {chromium} from 'playwright';

const bytes=await readFile(new URL('./rig-demo/tests/fixtures/media-loop.gif',import.meta.url));
const source=`data:image/gif;base64,${bytes.toString('base64')}`;
const vite=await createServer({server:{host:'127.0.0.1',port:0},configFile:false,optimizeDeps:{noDiscovery:true,include:[]}});
let browser;
try {
  await vite.listen();
  browser=await chromium.launch(process.env.CHROME_EXECUTABLE?{executablePath:process.env.CHROME_EXECUTABLE,headless:true,args:['--no-sandbox']}:{channel:'chrome',headless:true});
  const page=await browser.newPage({viewport:{width:400,height:300}});
  await page.goto(`http://127.0.0.1:${vite.httpServer.address().port}/`);
  await page.evaluate(async src=>{
    document.body.innerHTML='';document.body.style.margin='0';const image=new Image();image.id='gif';image.style.cssText='width:100px;height:100px;image-rendering:pixelated';document.body.appendChild(image);image.src=src;await image.decode();
    window.probeStart=performance.now();window.probeDrawRig=(await import('/src/render/rigCanvas.ts')).drawRig;
  },source);
  const samples=[];
  for(let i=0;i<12;i++) {
    await page.waitForTimeout(100);
    const screenshot=await page.locator('#gif').screenshot({omitBackground:true});
    const sample=await page.evaluate(async encoded=>{
      const image=document.querySelector('#gif');const shot=new Image();shot.src=`data:image/png;base64,${encoded}`;await shot.decode();
      const read=(ctx,x=0,y=0)=>[...ctx.getImageData(x,y,1,1).data];
      const s=document.createElement('canvas');s.width=shot.width;s.height=shot.height;const sc=s.getContext('2d');sc.drawImage(shot,0,0);
      const direct=document.createElement('canvas');direct.width=direct.height=2;const dc=direct.getContext('2d');dc.drawImage(image,0,0);
      const scene=document.createElement('canvas');scene.width=scene.height=2;const ctx=scene.getContext('2d');ctx.imageSmoothingEnabled=false;
      const object={id:'sprite',kind:'sprite',enabled:true,parentId:null,script:'',image:'gif',width:2,height:2,pivot:{x:0,y:0},base:{x:0,y:0,rotation:0,sizeX:1,sizeY:1,skewX:0,skewY:0,opacity:1,visible:1,layer:0}};
      window.probeDrawRig(ctx,{objects:[object]},null,new Map([['gif',image]]),{preparedMeshes:{},media:{image:()=>image,video:()=>null}});
      return {ms:Math.round(performance.now()-window.probeStart),element:read(sc,10,10),canvas:read(dc),scene:read(ctx)};
    },screenshot.toString('base64'));
    samples.push(sample);
  }
  console.log(JSON.stringify({browser:browser.version(),note:'Diagnostic observations only; element screenshot is sampled just before the Canvas paths.',samples},null,2));
} finally {if(browser)await browser.close();await vite.close();}

// Browser Canvas blur samples for the CPU mask primitive. This
// does not test native GPU rendering, mask UVs, or WebView2 timing.
import {chromium} from 'playwright';
import {readFile,writeFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
const target=new URL('./rig-demo/tests/fixtures/mask-blur-reference.json',import.meta.url);
const patterns=[
  {name:'rectangle',rect:[20,20,20,20],alpha:255,points:[[20,30],[30,30],[36,30],[39,30],[40,30],[41,30],[43,30],[47,30],[50,30],[35,35],[39,39],[40,40],[42,42]]},
  {name:'translucent',rect:[20,20,20,20],alpha:102,points:[[20,30],[30,30],[36,30],[39,30],[40,30],[41,30],[43,30],[47,30],[35,35],[39,39],[40,40],[42,42]]},
  {name:'edge',rect:[0,20,20,20],alpha:255,points:[[0,30],[1,30],[4,30],[10,30],[16,30],[19,30],[20,30],[21,30],[23,30],[27,30],[0,20],[0,19],[19,39],[20,40]]},
  {name:'impulse',rect:[40,40,1,1],alpha:255,points:[[40,40],[41,40],[42,40],[43,40],[45,40],[48,40],[40,41],[41,41],[42,42],[45,45]]}
];
const radii=[0,0.5,1,2,3,5,8];
const browser=await chromium.launch(process.env.CHROME_EXECUTABLE?{executablePath:process.env.CHROME_EXECUTABLE,headless:true,args:['--no-sandbox']}:{channel:'chrome',headless:true});
try {
  const page=await browser.newPage();const cases=await page.evaluate(({patterns,radii})=>patterns.flatMap(pattern=>radii.map(radius=>{
    const src=document.createElement('canvas');src.width=src.height=80;const sc=src.getContext('2d');sc.fillStyle=`rgba(255,255,255,${pattern.alpha/255})`;sc.fillRect(...pattern.rect);
    const dst=document.createElement('canvas');dst.width=dst.height=80;const ctx=dst.getContext('2d');ctx.filter=`blur(${radius}px)`;ctx.drawImage(src,0,0);const pixels=ctx.getImageData(0,0,80,80).data;
    return {...pattern,radius,expected:pattern.points.map(([x,y])=>pixels[(y*80+x)*4+3])};
  })),{patterns,radii});
  if(process.argv.includes('--check')){
    const reference=JSON.parse(await readFile(target,'utf8'));assert.equal(cases.length,reference.length);
    let maxDelta=0;for(let i=0;i<cases.length;i++){const {expected,...metadata}=cases[i];const {expected:want,...known}=reference[i];assert.deepEqual(metadata,known);assert.equal(expected.length,want.length);for(let j=0;j<want.length;j++){assert.ok(Number.isInteger(expected[j])&&expected[j]>=0&&expected[j]<=255);const delta=Math.abs(expected[j]-want[j]);if(metadata.radius===0)assert.ok(delta<=1,`${metadata.name} unfiltered alpha at sample ${j}`);else maxDelta=Math.max(maxDelta,delta);}}
    // Chromium GPU/backend versions differ, notably for subpixel radii.
    // Report the observed difference rather than asserting cross-device parity.
    console.log(`Maximum nonzero-radius delta from saved reference: ${maxDelta}/255`);
  }else await writeFile(target,JSON.stringify(cases,null,2)+'\n');
  console.log(`Browser Canvas blur reference: ${cases.length} cases`);
}finally{await browser.close();}

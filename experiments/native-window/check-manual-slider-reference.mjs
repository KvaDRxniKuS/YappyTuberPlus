// Capture HTML range sanitization used by the existing WebView manual panel.
// This exercises discrete values, not physical pointer geometry or native GUI.
import {chromium} from 'playwright';
import {readFile,writeFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
const path=new URL('./rig-demo/tests/fixtures/manual-slider-reference.json',import.meta.url);
const cases=[{min:0,max:1,step:0.3},{min:-1,max:2,step:0.25},{min:2,max:3,step:0.2},{min:0,max:0.3,step:0.1}];
const fractions=[0,0.1,0.25,0.5,0.75,0.9,1];
const browser=await chromium.launch(process.env.CHROME_EXECUTABLE?{executablePath:process.env.CHROME_EXECUTABLE,headless:true,args:['--no-sandbox']}:{channel:'chrome',headless:true});
try {
  const page=await browser.newPage();const results=await page.evaluate(({cases,fractions})=>cases.flatMap(c=>fractions.map(fraction=>{
    const input=document.createElement('input');input.type='range';input.min=String(c.min);input.max=String(c.max);input.step=String(c.step);input.value=String(c.min+fraction*(c.max-c.min));
    return {...c,fraction,expected:input.valueAsNumber};
  })),{cases,fractions});
  const output=JSON.stringify(results,null,2)+'\n';
  if(process.argv.includes('--check'))assert.deepEqual(results,JSON.parse(await readFile(path,'utf8')),'HTML range reference changed');else await writeFile(path,output);
  console.log(`HTML manual slider reference: ${results.length} cases`);
} finally {await browser.close();}

// Algebraic reference for WebView's two source-over copies at partial mask
// strength. This does not substitute for a GPU/Canvas pixel comparison.
import {readFile,writeFile} from 'node:fs/promises';
const target='experiments/native-window/rig-demo/tests/fixtures/mask_alpha_reference.json';
const cases=[];
for(const base of [0.2,0.5,1])for(const mask of [0,0.25,1])for(const strength of [0,0.5,1])for(const invert of [false,true]){
  const effective=invert?1-mask:mask;const masked=base*strength*effective;const plain=base*(1-strength);
  cases.push({base,mask,strength,invert,expected:plain+masked*(1-plain)});
}
const output=JSON.stringify(cases,null,2)+'\n';
if(process.argv.includes('--check')) {if((await readFile(target,'utf8')).replaceAll('\r\n','\n')!==output)throw Error('mask alpha reference changed');}else await writeFile(target,output);
console.log(`Mask source-over alpha: ${cases.length} algebraic cases`);

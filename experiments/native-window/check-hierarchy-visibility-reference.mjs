// Compare enabled-flag inheritance against the actual WebView resolver.
// This uses synthetic acyclic hierarchies only; no project files are read.
import {createServer} from 'vite';
import {readFile,writeFile} from 'node:fs/promises';
const target='experiments/native-window/rig-demo/tests/fixtures/hierarchy_visibility_reference.json';
const vite=await createServer({server:{middlewareMode:true},appType:'custom',configFile:false,optimizeDeps:{noDiscovery:true,include:[]}});
try {
 const {disabledIds}=await vite.ssrLoadModule('/src/engine/frame.ts');
 const cases=[];
 for(const parents of [[null,0,1,0],[null,null,0,2],[null,0,1,2]])for(let bits=0;bits<16;bits++){
  const objects=parents.map((p,i)=>({id:`node${i}`,parentId:p===null?null:`node${p}`,enabled:!!(bits&(1<<i))}));
  const disabled=disabledIds(objects);cases.push({parents,enabled:objects.map(o=>o.enabled),visible:objects.map(o=>!disabled.has(o.id))});
 }
 const output=JSON.stringify(cases,null,2)+'\n';
 if(process.argv.includes('--check')){if((await readFile(target,'utf8')).replaceAll('\r\n','\n')!==output)throw Error('hierarchy visibility reference changed');}else await writeFile(target,output);
 console.log(`WebView enabled hierarchy: ${cases.length} cases`);
}finally{await vite.close();}

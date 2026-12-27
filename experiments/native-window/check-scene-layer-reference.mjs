// Cross-check synthetic scene layer cases against the actual WebView resolver.
// Does not open or modify user projects. --check requires the checked-in data.
import {createServer} from 'vite';
import {readFile,writeFile} from 'node:fs/promises';
const target='experiments/native-window/rig-demo/tests/fixtures/scene_layer_reference.json';
const vite=await createServer({server:{middlewareMode:true},appType:'custom',configFile:false,optimizeDeps:{noDiscovery:true,include:[]}});
try {
  const {resolveLayer}=await vite.ssrLoadModule('/src/engine/layers.ts');
  const cases=[
    ['base','',5,null,null],['literal','layer = -2.5',5,null,null],
    ['scientific','layer = 1e2',5,null,null],['hex','layer = 0xff',5,null,null],
    ['binary','layer = 0b101',5,null,null],['octal','layer = 0o17',5,null,null],
    ['empty','layer =  ',9,null,null],['formula','layer = 1 + 2',4,null,null],
    ['bound','layer = 3',7,'manual.value',null],['empty binding','layer = 3',7,'',null],
    ['inherit','layer = inherit',7,null,'layer = -2.5'],
    ['inherit formula','layer = inherit',7,null,'layer = time'],
    ['multiple','layer =  \nlayer = 4',7,null,null],
  ].map(([name,script,base,binding,parentScript])=>{
    const parent=parentScript===null?null:{id:'parent',base:{layer:11},script:parentScript,parentId:null};
    const child={id:'child',base:{layer:base},script,parentId:parent?'parent':null,...(binding===null?{}:{baseBindings:{layer:binding}})};
    return {name,script,base,binding,parentScript,expected:resolveLayer(parent?[child,parent]:[child],null,child)};
  });
  const output=JSON.stringify(cases,null,2)+'\n';
  if(process.argv.includes('--check')) {if((await readFile(target,'utf8')).replaceAll('\r\n','\n')!==output)throw Error('WebView layer reference changed');}
  else await writeFile(target,output);
  console.log(`WebView layer resolver: ${cases.length} cases`);
} finally {await vite.close();}

// Synthetic interoperability cases loaded through the *actual* WebView
// normalizer. This never loads a user project or writes a project file.
import { createServer } from 'vite';
import { readFile, writeFile } from 'node:fs/promises';
import { isDeepStrictEqual } from 'node:util';
const target='experiments/native-window/rig-demo/tests/fixtures/copy_webview_reference.json';
const vite=await createServer({server:{middlewareMode:true},appType:'custom',configFile:false});
try {
  const {normalizePreset}=await vite.ssrLoadModule('/src/engine/preset.ts');
  const {createEmptyPreset}=await vite.ssrLoadModule('/src/data/demoPreset.ts');
  const {PRESET_FORMATS_READABLE}=await vite.ssrLoadModule('/src/version.ts');
  const formats=[2,3,4,5,6,7,8,9,10];
  if(!isDeepStrictEqual(PRESET_FORMATS_READABLE,formats))throw Error('Update native copy preflight version guard');
  const original=createEmptyPreset('synthetic copy fixture');
  original.objects=[{id:'obj',name:'object',kind:'sprite',enabled:true,parentId:null,image:'asset:one',width:5,height:7,pivot:{x:.5,y:.5},base:{x:0,y:0,rotation:0,sizeX:1,sizeY:1,skewX:0,skewY:0,opacity:1,visible:1,layer:0},script:'x = 0\ny = 0\nlayer = 0'}];
  const nativeOnly=structuredClone(original);nativeOnly.version=2147483647;nativeOnly.nativeExperimentalCopy={kind:'yappytuber.native-experimental-copy/1',sourceFormat:9};
  if(normalizePreset(nativeOnly)!==null)throw Error('WebView must reject the native-only copy discriminator');
  const clone=v=>structuredClone(v);
  const cases=[];
  const add=(name,change,accept=true,changeOriginal)=>{
    const before=clone(original);if(changeOriginal)changeOriginal(before);
    const after=clone(before);change(after);
    const normalized=normalizePreset(after);
    const object=normalized?.objects[0];
    const source=after.objects[0];
    // Compare exactly what this preflight mutates; wider normalization (e.g.
    // module defaults and metadata) is intentionally not a compatibility proof.
    const survives=!!object&&isDeepStrictEqual(object.base,source.base)&&
      isDeepStrictEqual(object.baseBindings??{},source.baseBindings??{})&&object.script===source.script;
    if(accept&&!survives)throw Error(`${name}: accepted fields do not survive actual WebView loading`);
    if(!accept&&survives)throw Error(`${name}: fixture no longer demonstrates load incompatibility`);
    cases.push({name,original:before,candidate:after,accepted:accept});
  };
  add('numbers',p=>{p.objects[0].base.x=12.5;p.objects[0].base.opacity=.25;});
  add('several sources',p=>{p.objects[0].baseBindings={x:'mouse.x',y:'manual.value'};});
  add('source and number',p=>{p.objects[0].base.x=6;p.objects[0].baseBindings={y:'mouse.x'};});
  add('literal layer',p=>{p.objects[0].base.layer=3;p.objects[0].script=p.objects[0].script.replace('layer = 0','layer = 3');});
  add('formula removed by WebView',p=>{p.objects[0].baseBindings={x:'mouse.x*200'};},false);
  add('zero bound scale rewritten',()=>{},false,p=>{p.objects[0].base.sizeX=0;p.objects[0].baseBindings={sizeX:'mouse.x'};});
  add('unreadable future format',p=>{p.version=999;},false,p=>{p.version=999;});
  add('missing canvas',p=>{delete p.canvas;},false,p=>{delete p.canvas;});
  const output=JSON.stringify({formats,cases},null,2)+'\n';
  if(process.argv.includes('--check')){
    if((await readFile(target,'utf8')).replaceAll('\r\n','\n')!==output)throw Error('WebView copy reference changed');
  } else await writeFile(target,output);
  console.log(`WebView loaded ${cases.length} synthetic copy cases`);
} finally {await vite.close();}
